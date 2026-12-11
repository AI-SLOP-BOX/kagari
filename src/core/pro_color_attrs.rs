//! Pro color & attribute tools: Paste Attributes, Power Windows (tracked masks),
//! and Camera Log-to-Rec.709 3D LUT presets (Sony S-Log3, Canon Log3, Apple Log, BMD Film, ARRI LogC4).

use crate::core::mask::Mask;
use crate::core::ocio_color::Lut3D;
use crate::core::timeline::{BlendMode, Effect, Layer, Transform2D};

#[derive(Debug, Clone)]
pub struct LayerAttributeSnapshot {
    pub transform: Transform2D,
    pub effects: Vec<Effect>,
    pub blend_mode: BlendMode,
}

#[derive(Debug, Clone, Copy)]
pub struct PasteAttributeMask {
    pub transform: bool,
    pub effects: bool,
    pub blend_mode: bool,
}

impl Default for PasteAttributeMask {
    fn default() -> Self {
        Self {
            transform: true,
            effects: true,
            blend_mode: true,
        }
    }
}

pub fn copy_layer_attributes(layer: &Layer) -> LayerAttributeSnapshot {
    LayerAttributeSnapshot {
        transform: layer.transform.clone(),
        effects: layer.effects.clone(),
        blend_mode: layer.blend_mode,
    }
}

pub fn paste_layer_attributes(
    target: &mut Layer,
    snapshot: &LayerAttributeSnapshot,
    mask: PasteAttributeMask,
) {
    if mask.transform {
        target.transform = snapshot.transform.clone();
    }
    if mask.effects {
        target.effects = snapshot.effects.clone();
    }
    if mask.blend_mode {
        target.blend_mode = snapshot.blend_mode;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerWindowShape {
    Ellipse,
    Rect,
}

/// Attaches a Power Window mask with soft feathering (for face/subject isolation or vignette grading).
#[allow(clippy::too_many_arguments)]
pub fn add_power_window_mask(
    layer: &mut Layer,
    shape: PowerWindowShape,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    feather: f32,
    inverted: bool,
) -> String {
    let idx = layer.masks.len() + 1;
    let id = format!("pw_{}_{}", layer.id, idx);
    let name = format!("Power Window {}", idx);
    let mut mask = match shape {
        PowerWindowShape::Ellipse => Mask::new_ellipse(id.clone(), name, cx, cy, rx, ry),
        PowerWindowShape::Rect => {
            Mask::new_rect(id.clone(), name, cx - rx, cy - ry, rx * 2.0, ry * 2.0)
        }
    };
    mask.feather = crate::core::property::Animatable::new_constant(feather.max(0.0));
    mask.inverted = inverted;
    layer.masks.push(mask);
    id
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraLogProfile {
    SonySLog3,
    CanonLog3,
    AppleLog,
    BlackmagicFilmGen5,
    ArriLogC4,
}

fn log_to_rec709_curve(profile: CameraLogProfile, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    // Approximate Log-to-linear + Rec.709 tone-map roll-off tailored per camera log curve
    let lin = match profile {
        CameraLogProfile::SonySLog3 => ((x - 0.0928).max(0.0) / 0.9072).powf(2.4),
        CameraLogProfile::CanonLog3 => ((x - 0.0730).max(0.0) / 0.9270).powf(2.25),
        CameraLogProfile::AppleLog => ((x - 0.0950).max(0.0) / 0.9050).powf(2.35),
        CameraLogProfile::BlackmagicFilmGen5 => ((x - 0.0800).max(0.0) / 0.9200).powf(2.3),
        CameraLogProfile::ArriLogC4 => ((x - 0.0920).max(0.0) / 0.9080).powf(2.45),
    };
    // Filmic shoulder roll-off into Rec.709 display
    let mapped = (lin * 1.45) / (1.0 + lin * 0.45);
    mapped.powf(1.0 / 2.2).clamp(0.0, 1.0)
}

/// Generates a `size x size x size` 3D LUT converting a camera Log profile to Rec.709.
pub fn generate_camera_log_lut3d(profile: CameraLogProfile, size: usize) -> Lut3D {
    let n = size.clamp(4, 33);
    let mut data = Vec::with_capacity(n * n * n * 3);
    let denom = (n - 1) as f32;
    for b in 0..n {
        let bf = log_to_rec709_curve(profile, b as f32 / denom);
        for g in 0..n {
            let gf = log_to_rec709_curve(profile, g as f32 / denom);
            for r in 0..n {
                let rf = log_to_rec709_curve(profile, r as f32 / denom);
                data.push(rf);
                data.push(gf);
                data.push(bf);
            }
        }
    }
    Lut3D { size: n, data }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::LayerType;

    #[test]
    fn paste_attributes_copies_selected_fields_only() {
        let mut src = Layer::new(
            "src".into(),
            "Src".into(),
            LayerType::Solid { color: [1.0; 4] },
            60,
        );
        src.blend_mode = BlendMode::Add;
        src.transform.position = crate::core::property::Animatable::new_constant([320.0, 240.0]);
        let snap = copy_layer_attributes(&src);

        let mut dst = Layer::new(
            "dst".into(),
            "Dst".into(),
            LayerType::Solid { color: [0.0; 4] },
            60,
        );
        paste_layer_attributes(
            &mut dst,
            &snap,
            PasteAttributeMask {
                transform: false,
                effects: true,
                blend_mode: true,
            },
        );
        assert_eq!(dst.blend_mode, BlendMode::Add);
        assert_ne!(
            dst.transform.position,
            crate::core::property::Animatable::new_constant([320.0, 240.0])
        );
    }

    #[test]
    fn power_window_and_camera_lut_generate_valid_data() {
        let mut layer = Layer::new(
            "v".into(),
            "V".into(),
            LayerType::Solid { color: [1.0; 4] },
            60,
        );
        let id = add_power_window_mask(
            &mut layer,
            PowerWindowShape::Ellipse,
            960.0,
            540.0,
            200.0,
            150.0,
            40.0,
            false,
        );
        assert!(!id.is_empty());
        assert_eq!(layer.masks.len(), 1);

        let lut = generate_camera_log_lut3d(CameraLogProfile::SonySLog3, 17);
        assert_eq!(lut.size, 17);
        assert_eq!(lut.data.len(), 17 * 17 * 17 * 3);
    }
}
