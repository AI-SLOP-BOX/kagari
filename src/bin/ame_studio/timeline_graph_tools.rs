#![allow(clippy::too_many_arguments)]
use super::*;
use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::the_smoother::{simplify_rdp_scalar, simplify_rdp_vec2};
use kagari_vfx::core::the_wiggler::{generate_wiggle_scalar_additive, WiggleNoiseType};

pub(crate) enum GraphTrackMut<'a> {
    Scalar(&'a mut Animatable<f32>),
    Vec2(&'a mut Animatable<[f32; 2]>, usize),
    Vec3(&'a mut Animatable<[f32; 3]>, usize),
    Color(&'a mut Animatable<[f32; 4]>, usize),
}

/// Keep a frame if any component of a multi-component channel moves there.
/// Simplifying only the selected axis deletes animation on other axes.
fn simplify_kept_frames<const N: usize>(
    keyframes: &[Keyframe<[f32; N]>],
    tolerance: f32,
) -> std::collections::HashSet<u32> {
    let mut kept = std::collections::HashSet::new();
    for axis in 0..N {
        let scalar: Vec<Keyframe<f32>> = keyframes
            .iter()
            .map(|k| Keyframe::new(k.frame, k.value[axis], k.interpolation))
            .collect();
        kept.extend(
            simplify_rdp_scalar(&scalar, tolerance)
                .iter()
                .map(|k| k.frame),
        );
    }
    kept
}

pub(crate) fn resolve_graph_track_mut<'a>(
    layer: &'a mut kagari_vfx::core::timeline::Layer,
    camera: Option<&'a mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&'a mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
) -> Option<GraphTrackMut<'a>> {
    match channel {
        GraphChannel::PositionX => Some(GraphTrackMut::Vec2(&mut layer.transform.position, 0)),
        GraphChannel::PositionY => Some(GraphTrackMut::Vec2(&mut layer.transform.position, 1)),
        GraphChannel::AnchorX => Some(GraphTrackMut::Vec2(&mut layer.transform.anchor_point, 0)),
        GraphChannel::AnchorY => Some(GraphTrackMut::Vec2(&mut layer.transform.anchor_point, 1)),
        GraphChannel::ScaleX => Some(GraphTrackMut::Vec2(&mut layer.transform.scale, 0)),
        GraphChannel::ScaleY => Some(GraphTrackMut::Vec2(&mut layer.transform.scale, 1)),
        GraphChannel::Rotation => Some(GraphTrackMut::Scalar(&mut layer.transform.rotation)),
        GraphChannel::Opacity => Some(GraphTrackMut::Scalar(&mut layer.transform.opacity)),
        GraphChannel::Position3DX => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.position, 0)),
        GraphChannel::Position3DY => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.position, 1)),
        GraphChannel::Position3DZ => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.position, 2)),
        GraphChannel::Rotation3DX => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.rotation, 0)),
        GraphChannel::Rotation3DY => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.rotation, 1)),
        GraphChannel::Rotation3DZ => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.rotation, 2)),
        GraphChannel::Scale3DX => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.scale, 0)),
        GraphChannel::Scale3DY => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.scale, 1)),
        GraphChannel::Scale3DZ => Some(GraphTrackMut::Vec3(&mut layer.transform_3d.scale, 2)),
        GraphChannel::AudioVolume => match &mut layer.layer_type {
            kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
                Some(GraphTrackMut::Scalar(volume))
            }
            kagari_vfx::core::timeline::LayerType::Video {
                audio_wav: Some(_),
                audio_volume,
                ..
            } => Some(GraphTrackMut::Scalar(audio_volume)),
            _ => None,
        },
        GraphChannel::TimeRemap => layer.time_remap.as_mut().map(GraphTrackMut::Scalar),
        GraphChannel::CameraFov => camera
            .and_then(|c| c.fov_animation.as_mut())
            .map(GraphTrackMut::Scalar),
        GraphChannel::CameraFocus => camera
            .and_then(|c| c.focus_distance_animation.as_mut())
            .map(GraphTrackMut::Scalar),
        GraphChannel::CameraAperture => camera
            .and_then(|c| c.aperture_animation.as_mut())
            .map(GraphTrackMut::Scalar),
        GraphChannel::CameraDofBlur => camera
            .and_then(|c| c.dof_max_blur_animation.as_mut())
            .map(GraphTrackMut::Scalar),
        GraphChannel::CameraDofEnabled => camera
            .and_then(|c| c.dof_enabled_animation.as_mut())
            .map(GraphTrackMut::Scalar),
        GraphChannel::LightIntensity => light
            .and_then(|l| l.intensity_animation.as_mut())
            .map(GraphTrackMut::Scalar),
        GraphChannel::MaskFeather => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|m| m.id == id))
            .map(|m| GraphTrackMut::Scalar(&mut m.feather)),
        GraphChannel::MaskOpacity => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|m| m.id == id))
            .map(|m| GraphTrackMut::Scalar(&mut m.opacity)),
        GraphChannel::MaskExpansion => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|m| m.id == id))
            .map(|m| GraphTrackMut::Scalar(&mut m.expansion)),
        GraphChannel::ShapeWidth
        | GraphChannel::ShapeHeight
        | GraphChannel::ShapeCornerRadius
        | GraphChannel::ShapePoints
        | GraphChannel::ShapeInnerRadius
        | GraphChannel::ShapeOuterRadius
        | GraphChannel::ShapeSides
        | GraphChannel::ShapeRadius => {
            shape_parameter_track_mut(layer, channel).map(GraphTrackMut::Scalar)
        }
        GraphChannel::EffectParameter => {
            scalar_effect_track_mut(layer, effect_id, effect_parameter_id)
                .map(GraphTrackMut::Scalar)
        }
        GraphChannel::EffectColorRed => {
            effect_color_track_mut(layer, effect_id, effect_parameter_id)
                .map(|t| GraphTrackMut::Color(t, 0))
        }
        GraphChannel::EffectColorGreen => {
            effect_color_track_mut(layer, effect_id, effect_parameter_id)
                .map(|t| GraphTrackMut::Color(t, 1))
        }
        GraphChannel::EffectColorBlue => {
            effect_color_track_mut(layer, effect_id, effect_parameter_id)
                .map(|t| GraphTrackMut::Color(t, 2))
        }
        GraphChannel::EffectColorAlpha => {
            effect_color_track_mut(layer, effect_id, effect_parameter_id)
                .map(|t| GraphTrackMut::Color(t, 3))
        }
    }
}

fn channel_smoother_tolerance(channel: GraphChannel) -> f32 {
    match channel {
        GraphChannel::PositionX
        | GraphChannel::PositionY
        | GraphChannel::AnchorX
        | GraphChannel::AnchorY
        | GraphChannel::Position3DX
        | GraphChannel::Position3DY
        | GraphChannel::Position3DZ => 2.0,
        GraphChannel::TimeRemap => 0.05,
        GraphChannel::EffectColorRed
        | GraphChannel::EffectColorGreen
        | GraphChannel::EffectColorBlue
        | GraphChannel::EffectColorAlpha => 0.02,
        _ => 0.5,
    }
}

fn channel_wiggle_params(channel: GraphChannel) -> (f32, f32) {
    match channel {
        GraphChannel::PositionX
        | GraphChannel::PositionY
        | GraphChannel::AnchorX
        | GraphChannel::AnchorY
        | GraphChannel::Position3DX
        | GraphChannel::Position3DY
        | GraphChannel::Position3DZ => (2.5, 18.0),
        GraphChannel::ScaleX
        | GraphChannel::ScaleY
        | GraphChannel::Scale3DX
        | GraphChannel::Scale3DY
        | GraphChannel::Scale3DZ => (2.0, 8.0),
        GraphChannel::Rotation
        | GraphChannel::Rotation3DX
        | GraphChannel::Rotation3DY
        | GraphChannel::Rotation3DZ => (2.0, 12.0),
        GraphChannel::Opacity | GraphChannel::MaskOpacity => (3.0, 15.0),
        GraphChannel::TimeRemap => (2.0, 0.25),
        GraphChannel::EffectColorRed
        | GraphChannel::EffectColorGreen
        | GraphChannel::EffectColorBlue
        | GraphChannel::EffectColorAlpha => (2.5, 0.25),
        _ => (2.5, 10.0),
    }
}

fn smooth_bezier_interp() -> InterpolationType {
    InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 0.333,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            influence: 0.333,
            speed: 0.0,
        },
        custom_bezier: Some([0.333, 0.0, 0.333, 1.0]),
    }
}

/// Apply The Smoother (spatio-temporal RDP simplification) to the active graph channel.
pub(crate) fn smooth_graph_channel(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    tolerance_override: Option<f32>,
) -> Option<(usize, usize)> {
    let tolerance = tolerance_override
        .filter(|v| v.is_finite() && *v >= 0.01)
        .unwrap_or_else(|| channel_smoother_tolerance(channel));
    let track = resolve_graph_track_mut(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
    )?;
    match track {
        GraphTrackMut::Scalar(anim) => {
            let kfs = anim.keyframes()?;
            if kfs.len() <= 2 {
                return None;
            }
            let before = kfs.len();
            let simplified = simplify_rdp_scalar(kfs, tolerance);
            let after = simplified.len();
            *anim = Animatable::new_animated(simplified);
            Some((before, after))
        }
        GraphTrackMut::Vec2(anim, _axis) => {
            let kfs = anim.keyframes()?;
            if kfs.len() <= 2 {
                return None;
            }
            let before = kfs.len();
            let simplified = simplify_rdp_vec2(kfs, tolerance);
            let after = simplified.len();
            *anim = Animatable::new_animated(simplified);
            Some((before, after))
        }
        GraphTrackMut::Vec3(anim, _axis) => {
            let kfs = anim.keyframes()?;
            if kfs.len() <= 2 {
                return None;
            }
            let before = kfs.len();
            let kept_frames = simplify_kept_frames(kfs, tolerance);
            let interp = smooth_bezier_interp();
            let simplified: Vec<Keyframe<[f32; 3]>> = kfs
                .iter()
                .filter(|k| kept_frames.contains(&k.frame))
                .map(|k| Keyframe::new(k.frame, k.value, interp))
                .collect();
            let after = simplified.len();
            *anim = Animatable::new_animated(simplified);
            Some((before, after))
        }
        GraphTrackMut::Color(anim, _axis) => {
            let kfs = anim.keyframes()?;
            if kfs.len() <= 2 {
                return None;
            }
            let before = kfs.len();
            let kept_frames = simplify_kept_frames(kfs, tolerance);
            let interp = smooth_bezier_interp();
            let simplified: Vec<Keyframe<[f32; 4]>> = kfs
                .iter()
                .filter(|k| kept_frames.contains(&k.frame))
                .map(|k| Keyframe::new(k.frame, k.value, interp))
                .collect();
            let after = simplified.len();
            *anim = Animatable::new_animated(simplified);
            Some((before, after))
        }
    }
}

/// Apply The Wiggler (additive Perlin noise keyframes) to the active graph channel.
pub(crate) fn wiggle_graph_channel(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    start_frame: u32,
    end_frame: u32,
    fps: u32,
    seed: u32,
    frequency_override: Option<f32>,
    magnitude_override: Option<f32>,
) -> Option<usize> {
    let (default_freq, default_mag) = channel_wiggle_params(channel);
    let frequency = frequency_override
        .filter(|v| v.is_finite() && *v > 0.05)
        .unwrap_or(default_freq);
    let magnitude = magnitude_override
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(default_mag);
    let end_frame = end_frame.max(start_frame.saturating_add(1));
    let fps = fps.max(1);
    let track = resolve_graph_track_mut(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
    )?;
    match track {
        GraphTrackMut::Scalar(anim) => {
            let wiggled = generate_wiggle_scalar_additive(
                |f| anim.evaluate(f),
                start_frame,
                end_frame,
                fps,
                frequency,
                magnitude,
                WiggleNoiseType::Smooth,
                seed,
            );
            let count = wiggled.len();
            *anim = Animatable::new_animated(wiggled);
            Some(count)
        }
        GraphTrackMut::Vec2(anim, axis) => {
            // Wiggle only the selected axis (e.g. Position X must not move
            // Y); the other component keeps its existing animation.
            let wiggled_axis = generate_wiggle_scalar_additive(
                |f| anim.evaluate(f)[axis],
                start_frame,
                end_frame,
                fps,
                frequency,
                magnitude,
                WiggleNoiseType::Smooth,
                seed,
            );
            let combined: Vec<Keyframe<[f32; 2]>> = wiggled_axis
                .into_iter()
                .map(|k| {
                    let mut v = anim.evaluate(k.frame);
                    v[axis] = k.value;
                    Keyframe::new(k.frame, v, k.interpolation)
                })
                .collect();
            let count = combined.len();
            *anim = Animatable::new_animated(combined);
            Some(count)
        }
        GraphTrackMut::Vec3(anim, axis) => {
            let wiggled_axis = generate_wiggle_scalar_additive(
                |f| anim.evaluate(f)[axis],
                start_frame,
                end_frame,
                fps,
                frequency,
                magnitude,
                WiggleNoiseType::Smooth,
                seed,
            );
            let combined: Vec<Keyframe<[f32; 3]>> = wiggled_axis
                .into_iter()
                .map(|k| {
                    let mut v = anim.evaluate(k.frame);
                    v[axis] = k.value;
                    Keyframe::new(k.frame, v, k.interpolation)
                })
                .collect();
            let count = combined.len();
            *anim = Animatable::new_animated(combined);
            Some(count)
        }
        GraphTrackMut::Color(anim, axis) => {
            let wiggled_axis = generate_wiggle_scalar_additive(
                |f| anim.evaluate(f)[axis],
                start_frame,
                end_frame,
                fps,
                frequency,
                magnitude,
                WiggleNoiseType::Smooth,
                seed,
            );
            let combined: Vec<Keyframe<[f32; 4]>> = wiggled_axis
                .into_iter()
                .map(|k| {
                    let mut v = anim.evaluate(k.frame);
                    v[axis] = k.value.clamp(0.0, 1.0);
                    Keyframe::new(k.frame, v, k.interpolation)
                })
                .collect();
            let count = combined.len();
            *anim = Animatable::new_animated(combined);
            Some(count)
        }
    }
}

pub(crate) struct GraphBezierHandlePos {
    pub(crate) segment_start_frame: u32,
    pub(crate) start_frame: u32,
    pub(crate) end_frame: u32,
    pub(crate) start_val: f32,
    pub(crate) end_val: f32,
    pub(crate) is_outgoing: bool,
    pub(crate) anchor_xy: (f64, f64),
    pub(crate) handle_xy: (f64, f64),
}

pub(crate) fn bezier_coords_from_interp(interp: &InterpolationType) -> Option<[f32; 4]> {
    let InterpolationType::Bezier {
        outgoing,
        incoming,
        custom_bezier,
    } = interp
    else {
        return None;
    };
    Some(custom_bezier.unwrap_or_else(|| {
        if outgoing.speed.abs() <= f32::EPSILON && incoming.speed.abs() <= f32::EPSILON {
            [
                outgoing.influence.clamp(0.05, 0.95),
                0.0,
                1.0 - incoming.influence.clamp(0.05, 0.95),
                1.0,
            ]
        } else {
            [0.25, 0.1, 0.25, 1.0]
        }
    }))
}

pub(crate) fn compute_graph_bezier_handles(
    keys: &[(u32, f32)],
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    timeline_start: f64,
    visible_frames: f64,
    min_value: f32,
    max_value: f32,
    get_interp: impl Fn(u32) -> Option<InterpolationType>,
) -> Vec<GraphBezierHandlePos> {
    let plot_width = (right - left).max(1.0);
    let plot_height = (bottom - top).max(1.0);
    let value_span = f64::from((max_value - min_value).max(f32::EPSILON));
    let frames_span = visible_frames.max(1.0);
    let to_screen = |frame_f: f64, val_f: f64| -> (f64, f64) {
        let sx = left + (frame_f - timeline_start) / frames_span * plot_width;
        let sy = bottom - (val_f - f64::from(min_value)) / value_span * plot_height;
        (sx, sy)
    };

    let mut handles = Vec::new();
    for pair in keys.windows(2) {
        let (f0, v0) = pair[0];
        let (f1, v1) = pair[1];
        if f1 <= f0 {
            continue;
        }
        let Some(interp) = get_interp(f0) else {
            continue;
        };
        let Some([x1, y1, x2, y2]) = bezier_coords_from_interp(&interp) else {
            continue;
        };
        let df = f64::from(f1 - f0);
        let dv = f64::from(v1 - v0);
        let a0 = to_screen(f64::from(f0), f64::from(v0));
        let h_out = to_screen(
            f64::from(f0) + f64::from(x1) * df,
            f64::from(v0) + f64::from(y1) * dv,
        );
        handles.push(GraphBezierHandlePos {
            segment_start_frame: f0,
            start_frame: f0,
            end_frame: f1,
            start_val: v0,
            end_val: v1,
            is_outgoing: true,
            anchor_xy: a0,
            handle_xy: h_out,
        });

        let a1 = to_screen(f64::from(f1), f64::from(v1));
        let h_in = to_screen(
            f64::from(f0) + f64::from(x2) * df,
            f64::from(v0) + f64::from(y2) * dv,
        );
        handles.push(GraphBezierHandlePos {
            segment_start_frame: f0,
            start_frame: f0,
            end_frame: f1,
            start_val: v0,
            end_val: v1,
            is_outgoing: false,
            anchor_xy: a1,
            handle_xy: h_in,
        });
    }
    handles
}

fn update_keyframe_bezier<T: Clone>(
    anim: &mut Animatable<T>,
    segment_start_frame: u32,
    is_outgoing: bool,
    nx: f32,
    ny: f32,
) -> bool {
    let Some(kfs) = anim.keyframes_mut() else {
        return false;
    };
    let Some(kf) = kfs.iter_mut().find(|k| k.frame == segment_start_frame) else {
        return false;
    };
    let [mut x1, mut y1, mut x2, mut y2] =
        bezier_coords_from_interp(&kf.interpolation).unwrap_or([0.333, 0.0, 0.667, 1.0]);
    if is_outgoing {
        x1 = nx.clamp(0.02, 0.98);
        y1 = ny.clamp(-1.5, 2.5);
    } else {
        x2 = nx.clamp(0.02, 0.98);
        y2 = ny.clamp(-1.5, 2.5);
    }
    kf.interpolation = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: x1,
            speed: y1,
        },
        incoming: BezierControlPoint {
            influence: 1.0 - x2,
            speed: y2 - 1.0,
        },
        custom_bezier: Some([x1, y1, x2, y2]),
    };
    true
}

pub(crate) fn set_graph_bezier_handle(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    segment_start_frame: u32,
    is_outgoing: bool,
    nx: f32,
    ny: f32,
) -> bool {
    let Some(track) = resolve_graph_track_mut(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
    ) else {
        return false;
    };
    match track {
        GraphTrackMut::Scalar(anim) => {
            update_keyframe_bezier(anim, segment_start_frame, is_outgoing, nx, ny)
        }
        GraphTrackMut::Vec2(anim, _) => {
            update_keyframe_bezier(anim, segment_start_frame, is_outgoing, nx, ny)
        }
        GraphTrackMut::Vec3(anim, _) => {
            update_keyframe_bezier(anim, segment_start_frame, is_outgoing, nx, ny)
        }
        GraphTrackMut::Color(anim, _) => {
            update_keyframe_bezier(anim, segment_start_frame, is_outgoing, nx, ny)
        }
    }
}

impl KagariStudio {
    pub(crate) fn try_begin_graph_bezier_drag(
        &mut self,
        event: &CanvasPointerEvent,
        timeline_start: f64,
        visible_frames: f64,
        (plot_left, plot_right, plot_top, plot_bottom): (f64, f64, f64, f64),
    ) -> bool {
        if event.button == Some(ame_ui::event::PointerButton::Secondary) {
            return false;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let (min_value, max_value, hit) = {
            let comp = self.project_model.active_composition();
            let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id && !l.locked) else {
                return false;
            };
            let camera = camera_for_layer(comp, layer);
            let light = light_for_layer(comp, layer);
            let keys = graph_channel_keys(
                layer,
                camera,
                light,
                self.selected_mask_id.as_deref(),
                self.selected_effect_id.as_deref(),
                self.graph_effect_parameter_id.as_deref(),
                self.graph_channel,
            );
            let (min_v, max_v) = graph_value_range(&keys);
            let handles = compute_graph_bezier_handles(
                &keys,
                plot_left,
                plot_right,
                plot_top,
                plot_bottom,
                timeline_start,
                visible_frames,
                min_v,
                max_v,
                |key_frame| {
                    graph_interpolation_kind(
                        layer,
                        camera,
                        light,
                        self.selected_mask_id.as_deref(),
                        self.selected_effect_id.as_deref(),
                        self.graph_effect_parameter_id.as_deref(),
                        self.graph_channel,
                        key_frame,
                    )
                },
            );
            let best = handles
                .into_iter()
                .map(|h| {
                    let d = (event.x - h.handle_xy.0).hypot(event.y - h.handle_xy.1);
                    (d, h)
                })
                .filter(|(d, _)| *d <= 10.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, h)| h);
            (min_v, max_v, best)
        };
        let Some(handle) = hit else {
            return false;
        };
        self.graph_bezier_drag = Some(GraphBezierDrag {
            layer_id,
            channel: self.graph_channel,
            segment_start_frame: handle.segment_start_frame,
            is_outgoing: handle.is_outgoing,
            start_frame: handle.start_frame,
            end_frame: handle.end_frame,
            start_val: handle.start_val,
            end_val: handle.end_val,
            min_value,
            max_value,
            mask_id: self.selected_mask_id.clone(),
            effect_id: self.selected_effect_id.clone(),
            effect_parameter_id: self.graph_effect_parameter_id.clone(),
        });
        true
    }

    pub(crate) fn update_graph_bezier_drag(
        &mut self,
        event_x: f64,
        event_y: f64,
        timeline_start: f64,
        visible_frames: f64,
        (plot_left, plot_right, plot_top, plot_bottom): (f64, f64, f64, f64),
    ) -> bool {
        let Some(drag) = self.graph_bezier_drag.clone() else {
            return false;
        };
        let plot_w = (plot_right - plot_left).max(1.0);
        let plot_h = (plot_bottom - plot_top).max(1.0);
        let time_frac = ((event_x - plot_left) / plot_w).clamp(0.0, 1.0);
        let val_frac = ((plot_bottom - event_y) / plot_h).clamp(-0.5, 1.5);
        let frame_f = timeline_start + time_frac * visible_frames.max(1.0);
        let val_f = drag.min_value + (drag.max_value - drag.min_value) * val_frac as f32;
        let df = f64::from((drag.end_frame - drag.start_frame).max(1));
        let nx = ((frame_f - f64::from(drag.start_frame)) / df) as f32;
        let dv = drag.end_val - drag.start_val;
        let ny = if dv.abs() > 1e-4 {
            (val_f - drag.start_val) / dv
        } else if drag.is_outgoing {
            0.0
        } else {
            1.0
        };
        if let Some((layer, camera, light)) =
            graph_targets_mut(self.project_model.active_composition_mut(), &drag.layer_id)
        {
            if set_graph_bezier_handle(
                layer,
                camera,
                light,
                drag.mask_id.as_deref(),
                drag.effect_id.as_deref(),
                drag.effect_parameter_id.as_deref(),
                drag.channel,
                drag.segment_start_frame,
                drag.is_outgoing,
                nx,
                ny,
            ) {
                self.mark_project_changed();
                self.sync_selected_layer_controls();
                self.sync_bindings_logged();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiggling_position_x_does_not_move_y() {
        let mut layer = kagari_vfx::core::timeline::Layer::new_null(
            "wiggle_axis_test".to_owned(),
            "Wiggle Axis Test".to_owned(),
            60,
        );
        layer.transform.position = Animatable::new_constant([10.0, 20.0]);
        let count = wiggle_graph_channel(
            &mut layer,
            None,
            None,
            None,
            None,
            None,
            GraphChannel::PositionX,
            0,
            30,
            30,
            42,
            // Non-divisor frequency: keyframe times do not land exactly on
            // Perlin lattice points (where the noise is identically zero).
            Some(2.2),
            None,
        );
        assert!(count.is_some_and(|n| n > 1));
        let mut x_moved = false;
        for frame in 0..=30 {
            let pos = layer.transform.position.evaluate(frame);
            assert_eq!(pos[1], 20.0, "Position Y must stay put at frame {frame}");
            x_moved |= pos[0] != 10.0;
        }
        assert!(x_moved, "Position X should have been wiggled");
    }
}
