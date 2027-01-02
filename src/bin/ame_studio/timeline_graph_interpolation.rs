#![allow(clippy::too_many_arguments)]
use super::*;
use kagari_vfx::core::keyframe::AutoBezierValue;

pub(crate) fn cycle_track_interpolation<T: Clone + AutoBezierValue>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
    fps: u32,
) -> bool {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType};
    let Some(current) = track
        .keyframes()
        .and_then(|keys| keys.iter().find(|key| key.frame == frame))
        .map(|key| key.interpolation)
    else {
        return false;
    };
    // Linear -> Auto Bezier. The helper smooths both sides of the key and
    // respects a Hold on the arriving segment.
    if matches!(current, InterpolationType::Linear)
        && track.keyframes_mut().is_some_and(|keys| {
            kagari_vfx::core::keyframe::set_keyframe_auto_bezier(keys, frame, fps)
        })
    {
        return true;
    }
    let Some(key) = track
        .keyframes_mut()
        .and_then(|keys| keys.iter_mut().find(|key| key.frame == frame))
    else {
        return false;
    };
    key.interpolation = match current {
        InterpolationType::Linear => InterpolationType::Bezier {
            outgoing: BezierControlPoint::default(),
            incoming: BezierControlPoint::default(),
            custom_bezier: None,
        },
        InterpolationType::Bezier { .. } => InterpolationType::Hold,
        InterpolationType::Hold => InterpolationType::Linear,
    };
    true
}

/// Normalized cubic Bezier coordinates equivalent to the key's current
/// interpolation. Linear and Hold segments use the cubic that traces a
/// straight line so that easing one side leaves the other side visually
/// unchanged.
fn canonical_bezier_points(interp: &kagari_vfx::core::keyframe::InterpolationType) -> [f32; 4] {
    use kagari_vfx::core::keyframe::InterpolationType;
    match interp {
        InterpolationType::Linear | InterpolationType::Hold => {
            [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0]
        }
        InterpolationType::Bezier {
            outgoing,
            incoming,
            custom_bezier,
        } => custom_bezier.unwrap_or_else(|| {
            if outgoing.speed.abs() <= f32::EPSILON && incoming.speed.abs() <= f32::EPSILON {
                [
                    outgoing.influence.clamp(0.0, 1.0),
                    0.0,
                    1.0 - incoming.influence.clamp(0.0, 1.0),
                    1.0,
                ]
            } else {
                [0.25, 0.1, 0.25, 1.0]
            }
        }),
    }
}

fn interpolation_with_side_ease(
    previous: &kagari_vfx::core::keyframe::InterpolationType,
    mut points: [f32; 4],
    ease_incoming: bool,
) -> kagari_vfx::core::keyframe::InterpolationType {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType};
    let (mut outgoing, mut incoming) = match previous {
        InterpolationType::Bezier {
            outgoing, incoming, ..
        } => (outgoing.clone(), incoming.clone()),
        _ => (
            BezierControlPoint {
                influence: points[0],
                speed: points[1],
            },
            BezierControlPoint {
                influence: 1.0 - points[2],
                speed: points[3] - 1.0,
            },
        ),
    };
    if ease_incoming {
        points[2] = 2.0 / 3.0;
        points[3] = 1.0;
        incoming = BezierControlPoint {
            influence: 1.0 / 3.0,
            speed: 0.0,
        };
    } else {
        points[0] = 1.0 / 3.0;
        points[1] = 0.0;
        outgoing = BezierControlPoint {
            influence: 1.0 / 3.0,
            speed: 0.0,
        };
    }
    InterpolationType::Bezier {
        outgoing,
        incoming,
        custom_bezier: Some(points),
    }
}

/// Match After Effects' Easy Ease In/Out: ease only the segment arriving at
/// the key (Shift+F9) or only the segment leaving it (Ctrl+Shift+F9). The
/// incoming handle of a key is stored on the previous key in Kagari's
/// segment-oriented keyframe model, so an incoming ease edits that neighbour.
fn ease_track_side<T: Clone>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
    ease_incoming: bool,
) -> bool {
    let Some(keys) = track.keyframes_mut() else {
        return false;
    };
    let Some(index) = keys.iter().position(|key| key.frame == frame) else {
        return false;
    };
    let target = if ease_incoming {
        if index == 0 {
            return false;
        }
        index - 1
    } else {
        index
    };
    let points = canonical_bezier_points(&keys[target].interpolation);
    keys[target].interpolation =
        interpolation_with_side_ease(&keys[target].interpolation, points, ease_incoming);
    true
}

pub(crate) fn set_track_interpolation_preset<T: Clone + AutoBezierValue>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
    preset: &str,
    fps: u32,
) -> bool {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType};
    if preset == "auto_bezier" {
        return track.keyframes_mut().is_some_and(|keys| {
            kagari_vfx::core::keyframe::set_keyframe_auto_bezier(keys, frame, fps)
        });
    }
    if preset == "ease_in" {
        return ease_track_side(track, frame, true);
    }
    if preset == "ease_out" {
        return ease_track_side(track, frame, false);
    }
    if preset == "easy_ease" {
        // F9 is Easy Ease on both sides of the selected key. In Kagari the
        // incoming side lives on the preceding segment, so edit both.
        let incoming = ease_track_side(track, frame, true);
        let outgoing = ease_track_side(track, frame, false);
        return incoming || outgoing;
    }
    let Some(key) = track
        .keyframes_mut()
        .and_then(|keys| keys.iter_mut().find(|key| key.frame == frame))
    else {
        return false;
    };
    key.interpolation = match preset {
        "linear" => InterpolationType::Linear,
        "hold" => InterpolationType::Hold,
        "overshoot" => InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.68,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.265,
                speed: 0.0,
            },
            custom_bezier: Some([0.68, -0.4, 0.265, 1.4]),
        },
        "bounce" => InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.5,
                speed: 0.3,
            },
            incoming: BezierControlPoint {
                influence: 0.7,
                speed: 0.1,
            },
            custom_bezier: Some([0.5, 0.3, 0.7, 0.1]),
        },
        "sine" => InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.37,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.63,
                speed: 0.0,
            },
            custom_bezier: Some([0.37, 0.0, 0.63, 1.0]),
        },
        _ => return false,
    };
    true
}

pub(crate) fn set_graph_interpolation_preset(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    frame: u32,
    preset: &str,
    fps: u32,
) -> bool {
    match channel {
        GraphChannel::PositionX | GraphChannel::PositionY => {
            set_track_interpolation_preset(&mut layer.transform.position, frame, preset, fps)
        }
        GraphChannel::AnchorX | GraphChannel::AnchorY => {
            set_track_interpolation_preset(&mut layer.transform.anchor_point, frame, preset, fps)
        }
        GraphChannel::ScaleX | GraphChannel::ScaleY => {
            set_track_interpolation_preset(&mut layer.transform.scale, frame, preset, fps)
        }
        GraphChannel::Rotation => {
            set_track_interpolation_preset(&mut layer.transform.rotation, frame, preset, fps)
        }
        GraphChannel::Opacity => {
            set_track_interpolation_preset(&mut layer.transform.opacity, frame, preset, fps)
        }
        GraphChannel::Position3DX | GraphChannel::Position3DY | GraphChannel::Position3DZ => {
            set_track_interpolation_preset(&mut layer.transform_3d.position, frame, preset, fps)
        }
        GraphChannel::Rotation3DX | GraphChannel::Rotation3DY | GraphChannel::Rotation3DZ => {
            set_track_interpolation_preset(&mut layer.transform_3d.rotation, frame, preset, fps)
        }
        GraphChannel::Scale3DX | GraphChannel::Scale3DY | GraphChannel::Scale3DZ => {
            set_track_interpolation_preset(&mut layer.transform_3d.scale, frame, preset, fps)
        }
        GraphChannel::AudioVolume => match &mut layer.layer_type {
            kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
                set_track_interpolation_preset(volume, frame, preset, fps)
            }
            kagari_vfx::core::timeline::LayerType::Video {
                audio_wav: Some(_),
                audio_volume,
                ..
            } => set_track_interpolation_preset(audio_volume, frame, preset, fps),
            _ => false,
        },
        GraphChannel::TimeRemap => layer
            .time_remap
            .as_mut()
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::CameraFov => camera
            .and_then(|camera| camera.fov_animation.as_mut())
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::CameraFocus => camera
            .and_then(|camera| camera.focus_distance_animation.as_mut())
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::CameraAperture => camera
            .and_then(|camera| camera.aperture_animation.as_mut())
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::CameraDofBlur => camera
            .and_then(|camera| camera.dof_max_blur_animation.as_mut())
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::CameraDofEnabled => camera
            .and_then(|camera| camera.dof_enabled_animation.as_mut())
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::LightIntensity => light
            .and_then(|light| light.intensity_animation.as_mut())
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::MaskFeather => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|mask| mask.id == id))
            .is_some_and(|mask| {
                set_track_interpolation_preset(&mut mask.feather, frame, preset, fps)
            }),
        GraphChannel::MaskOpacity => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|mask| mask.id == id))
            .is_some_and(|mask| {
                set_track_interpolation_preset(&mut mask.opacity, frame, preset, fps)
            }),
        GraphChannel::MaskExpansion => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|mask| mask.id == id))
            .is_some_and(|mask| {
                set_track_interpolation_preset(&mut mask.expansion, frame, preset, fps)
            }),
        GraphChannel::ShapeWidth
        | GraphChannel::ShapeHeight
        | GraphChannel::ShapeCornerRadius
        | GraphChannel::ShapePoints
        | GraphChannel::ShapeInnerRadius
        | GraphChannel::ShapeOuterRadius
        | GraphChannel::ShapeSides
        | GraphChannel::ShapeRadius => shape_parameter_track_mut(layer, channel)
            .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps)),
        GraphChannel::EffectParameter => {
            scalar_effect_track_mut(layer, effect_id, effect_parameter_id)
                .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps))
        }
        GraphChannel::EffectColorRed
        | GraphChannel::EffectColorGreen
        | GraphChannel::EffectColorBlue
        | GraphChannel::EffectColorAlpha => {
            effect_color_track_mut(layer, effect_id, effect_parameter_id)
                .is_some_and(|track| set_track_interpolation_preset(track, frame, preset, fps))
        }
    }
}

pub(crate) fn cycle_graph_interpolation(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    frame: u32,
    fps: u32,
) -> bool {
    match channel {
        GraphChannel::PositionX | GraphChannel::PositionY => {
            cycle_track_interpolation(&mut layer.transform.position, frame, fps)
        }
        GraphChannel::AnchorX | GraphChannel::AnchorY => {
            cycle_track_interpolation(&mut layer.transform.anchor_point, frame, fps)
        }
        GraphChannel::ScaleX | GraphChannel::ScaleY => {
            cycle_track_interpolation(&mut layer.transform.scale, frame, fps)
        }
        GraphChannel::Rotation => {
            cycle_track_interpolation(&mut layer.transform.rotation, frame, fps)
        }
        GraphChannel::Opacity => {
            cycle_track_interpolation(&mut layer.transform.opacity, frame, fps)
        }
        GraphChannel::Position3DX | GraphChannel::Position3DY | GraphChannel::Position3DZ => {
            cycle_track_interpolation(&mut layer.transform_3d.position, frame, fps)
        }
        GraphChannel::Rotation3DX | GraphChannel::Rotation3DY | GraphChannel::Rotation3DZ => {
            cycle_track_interpolation(&mut layer.transform_3d.rotation, frame, fps)
        }
        GraphChannel::Scale3DX | GraphChannel::Scale3DY | GraphChannel::Scale3DZ => {
            cycle_track_interpolation(&mut layer.transform_3d.scale, frame, fps)
        }
        GraphChannel::AudioVolume => match &mut layer.layer_type {
            kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
                cycle_track_interpolation(volume, frame, fps)
            }
            kagari_vfx::core::timeline::LayerType::Video {
                audio_wav: Some(_),
                audio_volume,
                ..
            } => cycle_track_interpolation(audio_volume, frame, fps),
            _ => false,
        },
        GraphChannel::TimeRemap => layer
            .time_remap
            .as_mut()
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::CameraFov => camera
            .and_then(|camera| camera.fov_animation.as_mut())
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::CameraFocus => camera
            .and_then(|camera| camera.focus_distance_animation.as_mut())
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::CameraAperture => camera
            .and_then(|camera| camera.aperture_animation.as_mut())
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::CameraDofBlur => camera
            .and_then(|camera| camera.dof_max_blur_animation.as_mut())
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::CameraDofEnabled => camera
            .and_then(|camera| camera.dof_enabled_animation.as_mut())
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::LightIntensity => light
            .and_then(|light| light.intensity_animation.as_mut())
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::MaskFeather => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|mask| mask.id == id))
            .is_some_and(|mask| cycle_track_interpolation(&mut mask.feather, frame, fps)),
        GraphChannel::MaskOpacity => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|mask| mask.id == id))
            .is_some_and(|mask| cycle_track_interpolation(&mut mask.opacity, frame, fps)),
        GraphChannel::MaskExpansion => mask_id
            .and_then(|id| layer.masks.iter_mut().find(|mask| mask.id == id))
            .is_some_and(|mask| cycle_track_interpolation(&mut mask.expansion, frame, fps)),
        GraphChannel::ShapeWidth
        | GraphChannel::ShapeHeight
        | GraphChannel::ShapeCornerRadius
        | GraphChannel::ShapePoints
        | GraphChannel::ShapeInnerRadius
        | GraphChannel::ShapeOuterRadius
        | GraphChannel::ShapeSides
        | GraphChannel::ShapeRadius => shape_parameter_track_mut(layer, channel)
            .is_some_and(|track| cycle_track_interpolation(track, frame, fps)),
        GraphChannel::EffectParameter => {
            scalar_effect_track_mut(layer, effect_id, effect_parameter_id)
                .is_some_and(|track| cycle_track_interpolation(track, frame, fps))
        }
        GraphChannel::EffectColorRed
        | GraphChannel::EffectColorGreen
        | GraphChannel::EffectColorBlue
        | GraphChannel::EffectColorAlpha => {
            effect_color_track_mut(layer, effect_id, effect_parameter_id)
                .is_some_and(|track| cycle_track_interpolation(track, frame, fps))
        }
    }
}
