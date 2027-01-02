//! Pixar Universal Scene Description ASCII (`.usda`) loader.
//!
//! Parses `#usda 1.0` headers, `metersPerUnit`, `upAxis`, `def Camera` (`focalLength`,
//! `horizontalAperture`), `def Mesh` (`points`, `faceVertexCounts`, `faceVertexIndices`),
//! `xformOp:translate` / `xformOp:rotateXYZ` / `xformOp:scale` (including `.timeSamples`),
//! and converts them into Kagari 3D layers / camera rigs.

use crate::core::property::Animatable;
use crate::core::timeline::{Camera3D, Composition, Layer, LayerType, SceneObjectRef, Transform3D};

#[derive(Debug, Clone, PartialEq)]
pub struct UsdaTimeSample {
    pub frame: f64,
    pub value: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsdaXform {
    pub translate: [f32; 3],
    pub rotate_xyz: [f32; 3],
    pub scale: [f32; 3],
    pub translate_samples: Vec<UsdaTimeSample>,
}

impl Default for UsdaXform {
    fn default() -> Self {
        Self {
            translate: [0.0, 0.0, 0.0],
            rotate_xyz: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            translate_samples: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UsdaPrimKind {
    Camera {
        focal_length_mm: f32,
        horizontal_aperture_mm: f32,
    },
    Mesh {
        points: Vec<[f32; 3]>,
        face_vertex_counts: Vec<u32>,
        face_vertex_indices: Vec<u32>,
    },
    Xform,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsdaPrim {
    pub name: String,
    pub kind: UsdaPrimKind,
    pub xform: UsdaXform,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsdaScene {
    pub frames_per_second: u32,
    pub start_time_code: f64,
    pub end_time_code: f64,
    pub meters_per_unit: f32,
    pub up_axis: String,
    pub prims: Vec<UsdaPrim>,
}

fn parse_vec3_brackets(raw: &str) -> Option<[f32; 3]> {
    let s = raw.trim().trim_start_matches('(').trim_end_matches(')');
    let nums: Vec<f32> = s
        .split(',')
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .collect();
    if nums.len() >= 3 {
        Some([nums[0], nums[1], nums[2]])
    } else {
        None
    }
}

fn parse_tuple_list(raw: &str) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    let mut i = 0;
    let bytes = raw.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'(' {
            if let Some(rel) = raw[i + 1..].find(')') {
                if let Some(v) = parse_vec3_brackets(&raw[i..=i + 1 + rel]) {
                    out.push(v);
                }
                i += rel + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn parse_int_list(raw: &str) -> Vec<u32> {
    let s = raw.trim().trim_start_matches('[').trim_end_matches(']');
    s.split(',')
        .filter_map(|p| p.trim().parse::<u32>().ok())
        .collect()
}

/// Parse a `#usda` text scene into [`UsdaScene`].
pub fn parse_usda(text: &str) -> Result<UsdaScene, String> {
    if !text.trim_start().starts_with("#usda") {
        return Err("missing '#usda' header".to_owned());
    }

    let mut scene = UsdaScene {
        frames_per_second: 24,
        start_time_code: 0.0,
        end_time_code: 120.0,
        meters_per_unit: 0.01,
        up_axis: "Y".to_owned(),
        prims: Vec::new(),
    };

    let mut current: Option<UsdaPrim> = None;
    let mut depth = 0i32;
    let mut in_translate_samples = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if depth == 0 {
            if let Some(rest) = line.strip_prefix("framesPerSecond =") {
                if let Ok(v) = rest.trim().parse::<f64>() {
                    scene.frames_per_second = v.round().max(1.0) as u32;
                }
            } else if let Some(rest) = line.strip_prefix("startTimeCode =") {
                if let Ok(v) = rest.trim().parse::<f64>() {
                    scene.start_time_code = v;
                }
            } else if let Some(rest) = line.strip_prefix("endTimeCode =") {
                if let Ok(v) = rest.trim().parse::<f64>() {
                    scene.end_time_code = v;
                }
            } else if let Some(rest) = line.strip_prefix("metersPerUnit =") {
                if let Ok(v) = rest.trim().parse::<f32>() {
                    scene.meters_per_unit = v;
                }
            } else if let Some(rest) = line.strip_prefix("upAxis =") {
                scene.up_axis = rest.trim().trim_matches('"').to_owned();
            }
        }

        if line.starts_with("def ") {
            if let Some(prev) = current.take() {
                scene.prims.push(prev);
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            let prim_type = parts.get(1).copied().unwrap_or("Xform");
            let name = line.split('"').nth(1).unwrap_or("Prim").to_owned();
            let kind = match prim_type {
                "Camera" => UsdaPrimKind::Camera {
                    focal_length_mm: 50.0,
                    horizontal_aperture_mm: 36.0,
                },
                "Mesh" => UsdaPrimKind::Mesh {
                    points: Vec::new(),
                    face_vertex_counts: Vec::new(),
                    face_vertex_indices: Vec::new(),
                },
                _ => UsdaPrimKind::Xform,
            };
            current = Some(UsdaPrim {
                name,
                kind,
                xform: UsdaXform::default(),
            });
        }

        if let Some(prim) = current.as_mut() {
            if line.starts_with("double3 xformOp:translate.timeSamples =") {
                in_translate_samples = true;
            } else if in_translate_samples {
                if line.starts_with('}') {
                    in_translate_samples = false;
                } else if let Some((frame_s, val_s)) = line.split_once(':') {
                    if let (Ok(frame), Some(value)) = (
                        frame_s.trim().parse::<f64>(),
                        parse_vec3_brackets(val_s.trim().trim_end_matches(',')),
                    ) {
                        prim.xform
                            .translate_samples
                            .push(UsdaTimeSample { frame, value });
                    }
                }
            } else if let Some(rest) = line.strip_prefix("double3 xformOp:translate =") {
                if let Some(v) = parse_vec3_brackets(rest) {
                    prim.xform.translate = v;
                }
            } else if let Some(rest) = line.strip_prefix("float3 xformOp:rotateXYZ =") {
                if let Some(v) = parse_vec3_brackets(rest) {
                    prim.xform.rotate_xyz = v;
                }
            } else if let Some(rest) = line.strip_prefix("float3 xformOp:scale =") {
                if let Some(v) = parse_vec3_brackets(rest) {
                    prim.xform.scale = v;
                }
            } else if let Some(rest) = line.strip_prefix("float focalLength =") {
                if let (
                    UsdaPrimKind::Camera {
                        focal_length_mm, ..
                    },
                    Ok(v),
                ) = (&mut prim.kind, rest.trim().parse::<f32>())
                {
                    *focal_length_mm = v;
                }
            } else if let Some(rest) = line.strip_prefix("float horizontalAperture =") {
                if let (
                    UsdaPrimKind::Camera {
                        horizontal_aperture_mm,
                        ..
                    },
                    Ok(v),
                ) = (&mut prim.kind, rest.trim().parse::<f32>())
                {
                    *horizontal_aperture_mm = v;
                }
            } else if let Some(rest) = line.strip_prefix("point3f[] points =") {
                if let UsdaPrimKind::Mesh { points, .. } = &mut prim.kind {
                    *points = parse_tuple_list(rest);
                }
            } else if let Some(rest) = line.strip_prefix("int[] faceVertexCounts =") {
                if let UsdaPrimKind::Mesh {
                    face_vertex_counts, ..
                } = &mut prim.kind
                {
                    *face_vertex_counts = parse_int_list(rest);
                }
            } else if let Some(rest) = line.strip_prefix("int[] faceVertexIndices =") {
                if let UsdaPrimKind::Mesh {
                    face_vertex_indices,
                    ..
                } = &mut prim.kind
                {
                    *face_vertex_indices = parse_int_list(rest);
                }
            }
        }

        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth = (depth - 1).max(0);
            }
        }
    }

    if let Some(last) = current.take() {
        scene.prims.push(last);
    }

    Ok(scene)
}

/// Convert a parsed [`UsdaScene`] into a Kagari 3D [`Composition`].
pub fn import_usda_to_composition(
    usda_text: &str,
    width: u32,
    height: u32,
) -> Result<Composition, String> {
    let scene = parse_usda(usda_text)?;
    let duration_frames = (scene.end_time_code - scene.start_time_code)
        .round()
        .max(1.0) as u32;
    let mut comp = Composition::new(
        "usda_import".to_owned(),
        "USDA Shot".to_owned(),
        width.max(1),
        height.max(1),
        scene.frames_per_second,
        duration_frames,
    );

    for (idx, prim) in scene.prims.iter().enumerate() {
        let id = format!("usda_prim_{:03}", idx + 1);
        let mut layer = match &prim.kind {
            UsdaPrimKind::Camera {
                focal_length_mm,
                horizontal_aperture_mm,
            } => {
                let fov_deg = (2.0
                    * ((horizontal_aperture_mm / (2.0 * focal_length_mm.max(1.0)))
                        .atan()
                        .to_degrees()))
                .clamp(5.0, 175.0);
                let cam_id = format!("cam_{}", idx + 1);
                let mut pos_3d = Animatable::new_constant(prim.xform.translate);
                for sample in &prim.xform.translate_samples {
                    pos_3d.set_keyframe(crate::core::keyframe::types::Keyframe::new(
                        sample.frame.round().max(0.0) as u32,
                        sample.value,
                        crate::core::keyframe::types::InterpolationType::Linear,
                    ));
                }
                comp.cameras.push(Camera3D {
                    id: cam_id.clone(),
                    name: prim.name.clone(),
                    active: comp.cameras.is_empty(),
                    fov_degrees: fov_deg,
                    focus_distance: 1000.0,
                    aperture: 35.0,
                    fov_animation: None,
                    focus_distance_animation: None,
                    aperture_animation: None,
                    dof_max_blur_animation: None,
                    transform: Transform3D {
                        position: pos_3d,
                        rotation: Animatable::new_constant(prim.xform.rotate_xyz),
                        scale: Animatable::new_constant([
                            prim.xform.scale[0] * 100.0,
                            prim.xform.scale[1] * 100.0,
                            prim.xform.scale[2] * 100.0,
                        ]),
                    },
                    dof_enabled: false,
                    dof_enabled_animation: None,
                    dof_max_blur: 12.0,
                    dof_iris_sides: 0,
                });
                let mut l = Layer::new(id, prim.name.clone(), LayerType::Null, duration_frames);
                l.is_3d = true;
                l.scene_object = Some(SceneObjectRef::Camera { id: cam_id });
                l
            }
            UsdaPrimKind::Mesh { .. } => {
                let mut l = Layer::new(
                    id,
                    prim.name.clone(),
                    LayerType::Solid {
                        color: [0.35, 0.45, 0.62, 1.0],
                    },
                    duration_frames,
                );
                l.is_3d = true;
                l
            }
            UsdaPrimKind::Xform => {
                let mut l = Layer::new(id, prim.name.clone(), LayerType::Null, duration_frames);
                l.is_3d = true;
                l
            }
        };

        layer.transform.position =
            Animatable::new_constant([prim.xform.translate[0], prim.xform.translate[1]]);
        layer.transform.rotation = Animatable::new_constant(prim.xform.rotate_xyz[2]);
        layer.transform.scale =
            Animatable::new_constant([prim.xform.scale[0] * 100.0, prim.xform.scale[1] * 100.0]);
        if !prim.xform.translate_samples.is_empty() {
            for sample in &prim.xform.translate_samples {
                let frame = sample.frame.round().max(0.0) as u32;
                layer
                    .transform
                    .position
                    .set_keyframe(crate::core::keyframe::types::Keyframe::new(
                        frame,
                        [sample.value[0], sample.value[1]],
                        crate::core::keyframe::types::InterpolationType::Linear,
                    ));
            }
        }
        comp.layers.push(layer);
    }

    Ok(comp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usda_parses_camera_mesh_and_time_samples() {
        let usda = r#"#usda 1.0
(
    framesPerSecond = 24
    startTimeCode = 0
    endTimeCode = 120
    metersPerUnit = 1
    upAxis = "Y"
)

def Camera "MainCam"
{
    float focalLength = 35
    float horizontalAperture = 36
    double3 xformOp:translate.timeSamples = {
        0: (0, 10, 500),
        48: (120, 15, 400),
    }
    float3 xformOp:rotateXYZ = (-5, 12, 0)
}

def Mesh "HeroCube"
{
    point3f[] points = [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)]
    int[] faceVertexCounts = [4]
    int[] faceVertexIndices = [0, 1, 2, 3]
    double3 xformOp:translate = (0, 0, 0)
    float3 xformOp:scale = (2, 2, 2)
}
"#;
        let scene = parse_usda(usda).unwrap();
        assert_eq!(scene.frames_per_second, 24);
        assert_eq!(scene.prims.len(), 2);
        assert_eq!(scene.prims[0].xform.translate_samples.len(), 2);
        if let UsdaPrimKind::Mesh { points, .. } = &scene.prims[1].kind {
            assert_eq!(points.len(), 4);
        } else {
            panic!("expected Mesh prim");
        }

        let comp = import_usda_to_composition(usda, 1920, 1080).unwrap();
        assert_eq!(comp.layers.len(), 2);
        assert!(comp.layers[0].is_3d);
        assert_eq!(
            comp.cameras[0].transform.position.evaluate(48),
            [120.0, 15.0, 400.0]
        );
    }
}
