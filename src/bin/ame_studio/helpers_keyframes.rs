use crate::TimelinePropKind;

pub(crate) fn move_layer_keyframes_at_frame(
    layer: &mut kagari_vfx::core::timeline::Layer,
    from_frame: u32,
    to_frame: u32,
) -> bool {
    let mut changed = layer.transform.position.move_keyframe(from_frame, to_frame);
    changed |= layer
        .transform
        .anchor_point
        .move_keyframe(from_frame, to_frame);
    changed |= layer.transform.scale.move_keyframe(from_frame, to_frame);
    changed |= layer.transform.rotation.move_keyframe(from_frame, to_frame);
    changed |= layer.transform.opacity.move_keyframe(from_frame, to_frame);
    if layer.is_3d {
        changed |= layer
            .transform_3d
            .position
            .move_keyframe(from_frame, to_frame);
        changed |= layer
            .transform_3d
            .rotation
            .move_keyframe(from_frame, to_frame);
        changed |= layer.transform_3d.scale.move_keyframe(from_frame, to_frame);
    }
    if let Some(time_remap) = &mut layer.time_remap {
        changed |= time_remap.move_keyframe(from_frame, to_frame);
    }
    match &mut layer.layer_type {
        kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
            changed |= volume.move_keyframe(from_frame, to_frame);
        }
        kagari_vfx::core::timeline::LayerType::Shape { shape_type, .. } => match shape_type {
            kagari_vfx::core::timeline::ShapeType::Rectangle {
                width,
                height,
                corner_radius,
            } => {
                changed |= width.move_keyframe(from_frame, to_frame);
                changed |= height.move_keyframe(from_frame, to_frame);
                changed |= corner_radius.move_keyframe(from_frame, to_frame);
            }
            kagari_vfx::core::timeline::ShapeType::Ellipse { width, height } => {
                changed |= width.move_keyframe(from_frame, to_frame);
                changed |= height.move_keyframe(from_frame, to_frame);
            }
            _ => {}
        },
        _ => {}
    }
    for effect in &mut layer.effects {
        for (_, parameter) in effect.effect_type.animatable_params() {
            use kagari_vfx::core::effect_params::ParamRef;
            changed |= match parameter {
                ParamRef::Scalar(track) => track.move_keyframe(from_frame, to_frame),
                ParamRef::Vec2(track) => track.move_keyframe(from_frame, to_frame),
                ParamRef::Vec3(track) => track.move_keyframe(from_frame, to_frame),
                ParamRef::Vec4Color(track) => track.move_keyframe(from_frame, to_frame),
            };
        }
    }
    for mask in &mut layer.masks {
        changed |= mask.path.vertices.move_keyframe(from_frame, to_frame);
        changed |= mask.feather.move_keyframe(from_frame, to_frame);
        changed |= mask.opacity.move_keyframe(from_frame, to_frame);
        changed |= mask.expansion.move_keyframe(from_frame, to_frame);
    }
    changed
}

pub(crate) fn move_camera_keyframes_at_frame(
    camera: &mut kagari_vfx::core::timeline::Camera3D,
    from_frame: u32,
    to_frame: u32,
) -> bool {
    let mut changed = false;
    for track in [
        camera.fov_animation.as_mut(),
        camera.focus_distance_animation.as_mut(),
        camera.aperture_animation.as_mut(),
        camera.dof_max_blur_animation.as_mut(),
        camera.dof_enabled_animation.as_mut(),
    ]
    .into_iter()
    .flatten()
    {
        changed |= track.move_keyframe(from_frame, to_frame);
    }
    changed
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimelineKeyframeShape {
    Linear,
    Hold,
    Bezier,
}

fn interp_to_shape(
    interp: &kagari_vfx::core::keyframe::InterpolationType,
) -> TimelineKeyframeShape {
    match interp {
        kagari_vfx::core::keyframe::InterpolationType::Linear => TimelineKeyframeShape::Linear,
        kagari_vfx::core::keyframe::InterpolationType::Hold => TimelineKeyframeShape::Hold,
        kagari_vfx::core::keyframe::InterpolationType::Bezier { .. } => {
            TimelineKeyframeShape::Bezier
        }
    }
}

pub(crate) fn layer_prop_keyframe_shape(
    layer: &kagari_vfx::core::timeline::Layer,
    prop: TimelinePropKind,
    frame: u32,
) -> TimelineKeyframeShape {
    macro_rules! find_shape {
        ($track:expr) => {
            $track
                .keyframes()
                .and_then(|kfs| kfs.iter().find(|k| k.frame == frame))
                .map(|k| interp_to_shape(&k.interpolation))
                .unwrap_or(TimelineKeyframeShape::Linear)
        };
    }
    match prop {
        TimelinePropKind::Position => find_shape!(layer.transform.position),
        TimelinePropKind::Anchor => find_shape!(layer.transform.anchor_point),
        TimelinePropKind::Scale => find_shape!(layer.transform.scale),
        TimelinePropKind::Rotation => find_shape!(layer.transform.rotation),
        TimelinePropKind::Opacity => find_shape!(layer.transform.opacity),
    }
}

pub(crate) fn layer_keyframe_shapes(
    layer: &kagari_vfx::core::timeline::Layer,
) -> Vec<(u32, TimelineKeyframeShape)> {
    let mut map: std::collections::BTreeMap<u32, TimelineKeyframeShape> =
        std::collections::BTreeMap::new();
    let rank = |shape: TimelineKeyframeShape| -> u8 {
        match shape {
            TimelineKeyframeShape::Linear => 0,
            TimelineKeyframeShape::Hold => 1,
            TimelineKeyframeShape::Bezier => 2,
        }
    };
    macro_rules! record_track {
        ($track:expr) => {
            if let Some(keyframes) = $track.keyframes() {
                for kf in keyframes {
                    let shape = match kf.interpolation {
                        kagari_vfx::core::keyframe::InterpolationType::Linear => {
                            TimelineKeyframeShape::Linear
                        }
                        kagari_vfx::core::keyframe::InterpolationType::Hold => {
                            TimelineKeyframeShape::Hold
                        }
                        kagari_vfx::core::keyframe::InterpolationType::Bezier { .. } => {
                            TimelineKeyframeShape::Bezier
                        }
                    };
                    map.entry(kf.frame)
                        .and_modify(|cur| {
                            if rank(shape) > rank(*cur) {
                                *cur = shape;
                            }
                        })
                        .or_insert(shape);
                }
            }
        };
    }

    record_track!(layer.transform.anchor_point);
    record_track!(layer.transform.position);
    record_track!(layer.transform.scale);
    record_track!(layer.transform.rotation);
    record_track!(layer.transform.opacity);
    if layer.is_3d {
        record_track!(layer.transform_3d.position);
        record_track!(layer.transform_3d.rotation);
        record_track!(layer.transform_3d.scale);
    }
    if let Some(time_remap) = &layer.time_remap {
        record_track!(time_remap);
    }
    for effect in &layer.effects {
        for (_, parameter) in effect.effect_type.animatable_params_ref() {
            match parameter {
                kagari_vfx::core::effect_params::ParamRefRef::Scalar(track) => record_track!(track),
                kagari_vfx::core::effect_params::ParamRefRef::Vec2(track) => record_track!(track),
                kagari_vfx::core::effect_params::ParamRefRef::Vec3(track) => record_track!(track),
                kagari_vfx::core::effect_params::ParamRefRef::Vec4Color(track) => {
                    record_track!(track)
                }
            }
        }
    }
    for mask in &layer.masks {
        record_track!(mask.path.vertices);
        record_track!(mask.feather);
        record_track!(mask.opacity);
        record_track!(mask.expansion);
    }
    if let Some(trim) = &layer.trim_paths {
        record_track!(trim.start);
        record_track!(trim.end);
        record_track!(trim.offset);
    }
    if let Some(track) = layer
        .text_animator
        .as_ref()
        .and_then(|animator| animator.selector.offset_anim.as_ref())
    {
        record_track!(track);
    }
    if let Some(stack) = &layer.text_animator_stack {
        for track in stack
            .animators
            .iter()
            .filter_map(|animator| animator.selector.offset_anim.as_ref())
        {
            record_track!(track);
        }
    }
    if let kagari_vfx::core::timeline::LayerType::Video {
        audio_wav: Some(_),
        audio_volume,
        ..
    } = &layer.layer_type
    {
        record_track!(audio_volume);
    }
    map.into_iter().collect()
}

pub(crate) fn layer_keyframe_frames(layer: &kagari_vfx::core::timeline::Layer) -> Vec<u32> {
    let mut frames = Vec::new();
    macro_rules! add_track_frames {
        ($track:expr) => {
            if let Some(keyframes) = $track.keyframes() {
                frames.extend(keyframes.iter().map(|keyframe| keyframe.frame));
            }
        };
    }

    add_track_frames!(layer.transform.anchor_point);
    add_track_frames!(layer.transform.position);
    add_track_frames!(layer.transform.scale);
    add_track_frames!(layer.transform.rotation);
    add_track_frames!(layer.transform.opacity);
    if layer.is_3d {
        add_track_frames!(layer.transform_3d.position);
        add_track_frames!(layer.transform_3d.rotation);
        add_track_frames!(layer.transform_3d.scale);
    }
    if let Some(time_remap) = &layer.time_remap {
        add_track_frames!(time_remap);
    }
    for effect in &layer.effects {
        for (_, parameter) in effect.effect_type.animatable_params_ref() {
            match parameter {
                kagari_vfx::core::effect_params::ParamRefRef::Scalar(track) => {
                    add_track_frames!(track);
                }
                kagari_vfx::core::effect_params::ParamRefRef::Vec2(track) => {
                    add_track_frames!(track);
                }
                kagari_vfx::core::effect_params::ParamRefRef::Vec3(track) => {
                    add_track_frames!(track);
                }
                kagari_vfx::core::effect_params::ParamRefRef::Vec4Color(track) => {
                    add_track_frames!(track);
                }
            }
        }
    }
    for mask in &layer.masks {
        add_track_frames!(mask.path.vertices);
        add_track_frames!(mask.feather);
        add_track_frames!(mask.opacity);
        add_track_frames!(mask.expansion);
    }
    if let Some(trim) = &layer.trim_paths {
        add_track_frames!(trim.start);
        add_track_frames!(trim.end);
        add_track_frames!(trim.offset);
    }
    if let Some(track) = layer
        .text_animator
        .as_ref()
        .and_then(|animator| animator.selector.offset_anim.as_ref())
    {
        add_track_frames!(track);
    }
    if let Some(stack) = &layer.text_animator_stack {
        for track in stack
            .animators
            .iter()
            .filter_map(|animator| animator.selector.offset_anim.as_ref())
        {
            add_track_frames!(track);
        }
    }
    match &layer.layer_type {
        kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
            add_track_frames!(volume);
        }
        kagari_vfx::core::timeline::LayerType::Video {
            audio_wav: Some(_),
            audio_volume,
            ..
        } => {
            add_track_frames!(audio_volume);
        }
        kagari_vfx::core::timeline::LayerType::Shape { shape_type, .. } => match shape_type {
            kagari_vfx::core::timeline::ShapeType::Rectangle {
                width,
                height,
                corner_radius,
            } => {
                add_track_frames!(width);
                add_track_frames!(height);
                add_track_frames!(corner_radius);
            }
            kagari_vfx::core::timeline::ShapeType::Ellipse { width, height } => {
                add_track_frames!(width);
                add_track_frames!(height);
            }
            kagari_vfx::core::timeline::ShapeType::Star {
                points,
                inner_radius,
                outer_radius,
            } => {
                add_track_frames!(points);
                add_track_frames!(inner_radius);
                add_track_frames!(outer_radius);
            }
            kagari_vfx::core::timeline::ShapeType::Polygon { sides, radius } => {
                add_track_frames!(sides);
                add_track_frames!(radius);
            }
            kagari_vfx::core::timeline::ShapeType::FreeformBezier { .. } => {}
        },
        _ => {}
    }
    frames.sort_unstable();
    frames.dedup();
    frames
}

pub(crate) fn layer_keyframe_frames_for_composition(
    composition: &kagari_vfx::core::timeline::Composition,
    layer: &kagari_vfx::core::timeline::Layer,
) -> Vec<u32> {
    let mut frames = layer_keyframe_frames(layer);
    let camera_id = layer
        .scene_object
        .as_ref()
        .and_then(|scene_object| match scene_object {
            kagari_vfx::core::timeline::SceneObjectRef::Camera { id } => Some(id.as_str()),
            _ => None,
        });
    if let Some(camera) =
        camera_id.and_then(|id| composition.cameras.iter().find(|camera| camera.id == id))
    {
        frames.extend(camera_keyframe_frames(camera));
    }
    let light_id = layer
        .scene_object
        .as_ref()
        .and_then(|scene_object| match scene_object {
            kagari_vfx::core::timeline::SceneObjectRef::Light { id } => Some(id.as_str()),
            _ => None,
        });
    if let Some(track) = light_id
        .and_then(|id| composition.lights.iter().find(|light| light.id == id))
        .and_then(|light| light.intensity_animation.as_ref())
        .and_then(|track| track.keyframes())
    {
        frames.extend(track.iter().map(|key| key.frame));
    }
    frames.sort_unstable();
    frames.dedup();
    frames
}

pub(crate) fn camera_keyframe_frames(camera: &kagari_vfx::core::timeline::Camera3D) -> Vec<u32> {
    let mut frames = Vec::new();
    for track in [
        camera.fov_animation.as_ref(),
        camera.focus_distance_animation.as_ref(),
        camera.aperture_animation.as_ref(),
        camera.dof_max_blur_animation.as_ref(),
        camera.dof_enabled_animation.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(keyframes) = track.keyframes() {
            frames.extend(keyframes.iter().map(|keyframe| keyframe.frame));
        }
    }
    frames.sort_unstable();
    frames.dedup();
    frames
}

pub(crate) fn camera_for_layer<'a>(
    composition: &'a kagari_vfx::core::timeline::Composition,
    layer: &kagari_vfx::core::timeline::Layer,
) -> Option<&'a kagari_vfx::core::timeline::Camera3D> {
    let kagari_vfx::core::timeline::SceneObjectRef::Camera { id } = layer.scene_object.as_ref()?
    else {
        return None;
    };
    composition.cameras.iter().find(|camera| camera.id == *id)
}

pub(crate) fn light_for_layer<'a>(
    composition: &'a kagari_vfx::core::timeline::Composition,
    layer: &kagari_vfx::core::timeline::Layer,
) -> Option<&'a kagari_vfx::core::timeline::Light3D> {
    let light_id = match layer.scene_object.as_ref()? {
        kagari_vfx::core::timeline::SceneObjectRef::Light { id } => id,
        _ => return None,
    };
    composition
        .lights
        .iter()
        .find(|light| light.id == *light_id)
}

pub(crate) fn camera_id_for_layer(layer: &kagari_vfx::core::timeline::Layer) -> Option<String> {
    match layer.scene_object.as_ref()? {
        kagari_vfx::core::timeline::SceneObjectRef::Camera { id } => Some(id.clone()),
        _ => None,
    }
}

pub(crate) fn graph_targets_mut<'a>(
    composition: &'a mut kagari_vfx::core::timeline::Composition,
    layer_id: &str,
) -> Option<(
    &'a mut kagari_vfx::core::timeline::Layer,
    Option<&'a mut kagari_vfx::core::timeline::Camera3D>,
    Option<&'a mut kagari_vfx::core::timeline::Light3D>,
)> {
    let camera_id = composition
        .layers
        .iter()
        .find(|layer| layer.id == layer_id && !layer.locked)
        .and_then(camera_id_for_layer);
    let light_id = composition
        .layers
        .iter()
        .find(|layer| layer.id == layer_id && !layer.locked)
        .and_then(light_id_for_layer);
    let (layers, cameras, lights) = (
        &mut composition.layers,
        &mut composition.cameras,
        &mut composition.lights,
    );
    let layer = layers
        .iter_mut()
        .find(|layer| layer.id == layer_id && !layer.locked)?;
    let camera = camera_id.and_then(|id| cameras.iter_mut().find(|camera| camera.id == id));
    let light = light_id.and_then(|id| lights.iter_mut().find(|light| light.id == id));
    Some((layer, camera, light))
}

pub(crate) fn light_id_for_layer(layer: &kagari_vfx::core::timeline::Layer) -> Option<String> {
    match layer.scene_object.as_ref()? {
        kagari_vfx::core::timeline::SceneObjectRef::Light { id } => Some(id.clone()),
        _ => None,
    }
}

/// 0 = constant, 1 = animated (no key at current frame), 2 = key at current frame.
pub(crate) fn effect_param_key_state(
    effect_type: &kagari_vfx::core::timeline::EffectType,
    parameter_id: &str,
    frame: u32,
) -> i64 {
    fn state<T: Clone>(track: &kagari_vfx::core::property::Animatable<T>, frame: u32) -> i64 {
        match track.keyframes() {
            Some(kfs) if kfs.iter().any(|k| k.frame == frame) => 2,
            Some(_) => 1,
            None => 0,
        }
    }
    use kagari_vfx::core::effect_params::ParamRefRef;
    effect_type
        .animatable_params_ref()
        .into_iter()
        .find(|(id, _)| super::ame_studio_helpers_effects::effect_param_id_matches(id, parameter_id))
        .map(|(_, param)| match param {
            ParamRefRef::Scalar(track) => state(track, frame),
            ParamRefRef::Vec2(track) => state(track, frame),
            ParamRefRef::Vec3(track) => state(track, frame),
            ParamRefRef::Vec4Color(track) => state(track, frame),
        })
        .unwrap_or(0)
}
