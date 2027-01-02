#![allow(clippy::too_many_arguments)]
use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

#[derive(Clone, Debug)]
pub(crate) struct CopiedGraphKeyframe {
    pub(crate) value: f32,
    pub(crate) interpolation: InterpolationType,
}

/// A copied group of graph keys with frame offsets relative to the earliest key.
#[derive(Clone, Debug)]
pub(crate) struct CopiedGraphKeySet {
    pub(crate) entries: Vec<(u32, CopiedGraphKeyframe)>,
}

pub(crate) fn copy_graph_keyframe_at(
    layer: &kagari_vfx::core::timeline::Layer,
    camera: Option<&kagari_vfx::core::timeline::Camera3D>,
    light: Option<&kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    frame: u32,
) -> Option<CopiedGraphKeyframe> {
    let keys = graph_channel_keys(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
    );
    let (_, value) = keys.into_iter().find(|(f, _)| *f == frame)?;
    let interpolation = graph_interpolation_kind(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
        frame,
    )
    .unwrap_or(InterpolationType::Linear);
    Some(CopiedGraphKeyframe {
        value,
        interpolation,
    })
}

fn upsert_scalar_key(
    anim: &mut Animatable<f32>,
    frame: u32,
    value: f32,
    interpolation: InterpolationType,
) {
    match anim {
        Animatable::Constant(_) => {
            *anim = Animatable::new_animated(vec![Keyframe::new(frame, value, interpolation)]);
        }
        Animatable::Animated(kfs) => {
            if let Some(existing) = kfs.iter_mut().find(|k| k.frame == frame) {
                existing.value = value;
                existing.interpolation = interpolation;
            } else {
                kfs.push(Keyframe::new(frame, value, interpolation));
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }
}

fn upsert_vec_axis_key<const N: usize>(
    anim: &mut Animatable<[f32; N]>,
    axis: usize,
    frame: u32,
    value: f32,
    interpolation: InterpolationType,
) where
    [f32; N]: kagari_vfx::core::property::Interpolate,
{
    let mut vec_val = anim.evaluate(frame);
    vec_val[axis] = value;
    match anim {
        Animatable::Constant(_) => {
            *anim = Animatable::new_animated(vec![Keyframe::new(frame, vec_val, interpolation)]);
        }
        Animatable::Animated(kfs) => {
            if let Some(existing) = kfs.iter_mut().find(|k| k.frame == frame) {
                existing.value[axis] = value;
                existing.interpolation = interpolation;
            } else {
                kfs.push(Keyframe::new(frame, vec_val, interpolation));
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }
}

pub(crate) fn paste_graph_keyframe_at(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    frame: u32,
    copied: &CopiedGraphKeyframe,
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
            upsert_scalar_key(anim, frame, copied.value, copied.interpolation);
        }
        GraphTrackMut::Vec2(anim, axis) => {
            upsert_vec_axis_key(anim, axis, frame, copied.value, copied.interpolation);
        }
        GraphTrackMut::Vec3(anim, axis) => {
            upsert_vec_axis_key(anim, axis, frame, copied.value, copied.interpolation);
        }
        GraphTrackMut::Color(anim, axis) => {
            upsert_vec_axis_key(
                anim,
                axis,
                frame,
                copied.value.clamp(0.0, 1.0),
                copied.interpolation,
            );
        }
    }
    true
}

pub(crate) fn nudge_graph_keyframe(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    frame: u32,
    delta: i32,
    duration_frames: u32,
) -> Option<u32> {
    let max_frame = duration_frames.saturating_sub(1);
    let target_frame = (i64::from(frame) + i64::from(delta)).clamp(0, i64::from(max_frame)) as u32;
    if target_frame == frame {
        return None;
    }
    let track = resolve_graph_track_mut(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
    )?;
    // Nudging stops before a neighbour. Pasting still supports explicit replacement.
    fn nudge<T: kagari_vfx::core::property::Interpolate>(
        track: &mut Animatable<T>,
        frame: u32,
        mut target: u32,
    ) -> Option<u32> {
        let keys = track.keyframes()?;
        let index = keys.binary_search_by_key(&frame, |key| key.frame).ok()?;
        if target > frame {
            if let Some(next) = keys.get(index + 1) {
                target = target.min(next.frame.saturating_sub(1));
            }
        } else if index > 0 {
            target = target.max(keys[index - 1].frame.saturating_add(1));
        }
        track.move_keyframe(frame, target).then_some(target)
    }
    match track {
        GraphTrackMut::Scalar(anim) => nudge(anim, frame, target_frame),
        GraphTrackMut::Vec2(anim, _) => nudge(anim, frame, target_frame),
        GraphTrackMut::Vec3(anim, _) => nudge(anim, frame, target_frame),
        GraphTrackMut::Color(anim, _) => nudge(anim, frame, target_frame),
    }
}

fn reverse_interpolation(interp: InterpolationType) -> InterpolationType {
    match interp {
        InterpolationType::Bezier {
            outgoing,
            incoming,
            custom_bezier,
        } => InterpolationType::Bezier {
            outgoing: incoming,
            incoming: outgoing,
            custom_bezier: custom_bezier
                .map(|[x1, y1, x2, y2]| [1.0 - x2, 1.0 - y2, 1.0 - x1, 1.0 - y1]),
        },
        other => other,
    }
}

fn reverse_anim_keyframes<T: kagari_vfx::core::property::Interpolate>(
    anim: &mut Animatable<T>,
) -> bool {
    let Animatable::Animated(kfs) = anim else {
        return false;
    };
    if kfs.len() < 2 {
        return false;
    }
    kfs.sort_by_key(|k| k.frame);
    let min_f = kfs.first().map(|k| k.frame).unwrap_or(0);
    let max_f = kfs.last().map(|k| k.frame).unwrap_or(0);
    if min_f >= max_f {
        return false;
    }
    for kf in kfs.iter_mut() {
        kf.frame = min_f + max_f - kf.frame;
        kf.interpolation = reverse_interpolation(kf.interpolation);
    }
    kfs.reverse();
    true
}

/// Time-reverse all keyframes on the active graph channel within its [first..=last] span.
pub(crate) fn reverse_graph_keyframes(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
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
        GraphTrackMut::Scalar(anim) => reverse_anim_keyframes(anim),
        GraphTrackMut::Vec2(anim, _) => reverse_anim_keyframes(anim),
        GraphTrackMut::Vec3(anim, _) => reverse_anim_keyframes(anim),
        GraphTrackMut::Color(anim, _) => reverse_anim_keyframes(anim),
    }
}

fn rove_anim_keyframes<T: kagari_vfx::core::property::Interpolate, F: Fn(&T) -> f32>(
    anim: &mut Animatable<T>,
    extract: F,
) -> bool {
    let Animatable::Animated(kfs) = anim else {
        return false;
    };
    if kfs.len() < 3 {
        return false;
    }
    kfs.sort_by_key(|k| k.frame);
    let n = kfs.len();
    let f_start = kfs[0].frame;
    let f_end = kfs[n - 1].frame;
    if f_end.saturating_sub(f_start) < (n as u32 - 1) {
        return false;
    }
    let mut cum_dist = Vec::with_capacity(n);
    cum_dist.push(0.0_f64);
    for i in 1..n {
        let dv = (extract(&kfs[i].value) - extract(&kfs[i - 1].value)).abs();
        cum_dist.push(cum_dist[i - 1] + f64::from(dv));
    }
    let total = cum_dist[n - 1];
    let span = f64::from(f_end - f_start);
    let mut changed = false;
    let mut prev_frame = f_start;
    for i in 1..(n - 1) {
        let ratio = if total > 1e-6 {
            cum_dist[i] / total
        } else {
            i as f64 / (n - 1) as f64
        };
        let remaining_after = (n - 1 - i) as u32;
        let max_allowed = f_end.saturating_sub(remaining_after);
        let min_allowed = prev_frame.saturating_add(1);
        let target = (f64::from(f_start) + span * ratio).round() as u32;
        let clamped = target.clamp(min_allowed, max_allowed);
        if kfs[i].frame != clamped {
            kfs[i].frame = clamped;
            changed = true;
        }
        prev_frame = clamped;
    }
    changed
}

/// Redistribute intermediate keyframes across time (`Rove Across Time`) for constant speed.
pub(crate) fn rove_graph_keyframes(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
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
        GraphTrackMut::Scalar(anim) => rove_anim_keyframes(anim, |v| *v),
        GraphTrackMut::Vec2(anim, axis) => rove_anim_keyframes(anim, |v| v[axis]),
        GraphTrackMut::Vec3(anim, axis) => rove_anim_keyframes(anim, |v| v[axis]),
        GraphTrackMut::Color(anim, axis) => rove_anim_keyframes(anim, |v| v[axis]),
    }
}

fn exponential_scalar(anim: &mut Animatable<f32>) -> bool {
    let Animatable::Animated(kfs) = anim else {
        return false;
    };
    if kfs.len() < 2 {
        return false;
    }
    kfs.sort_by_key(|k| k.frame);
    let f0 = kfs[0].frame;
    let v0 = kfs[0].value;
    let f1 = kfs[kfs.len() - 1].frame;
    let v1 = kfs[kfs.len() - 1].value;
    if f1 <= f0 || v0 <= 0.0 || v1 <= 0.0 {
        return false;
    }
    let steps = (f1 - f0).clamp(2, 24);
    let span = f64::from(f1 - f0);
    let ratio = f64::from(v1 / v0);
    let mut next = Vec::with_capacity(steps as usize + 1);
    for i in 0..=steps {
        let f = f0 + (f1 - f0) * i / steps;
        let u = f64::from(f - f0) / span;
        let val = (f64::from(v0) * ratio.powf(u)) as f32;
        if next.last().is_none_or(|k: &Keyframe<f32>| k.frame != f) {
            next.push(Keyframe::new(f, val, InterpolationType::Linear));
        }
    }
    *kfs = next;
    true
}

fn exponential_vec_axis<const N: usize>(anim: &mut Animatable<[f32; N]>, axis: usize) -> bool
where
    [f32; N]: kagari_vfx::core::property::Interpolate,
{
    let Animatable::Animated(kfs) = anim else {
        return false;
    };
    if kfs.len() < 2 {
        return false;
    }
    kfs.sort_by_key(|k| k.frame);
    let f0 = kfs[0].frame;
    let v0 = kfs[0].value[axis];
    let f1 = kfs[kfs.len() - 1].frame;
    let v1 = kfs[kfs.len() - 1].value[axis];
    if f1 <= f0 || v0 <= 0.0 || v1 <= 0.0 {
        return false;
    }
    let steps = (f1 - f0).clamp(2, 24);
    let span = f64::from(f1 - f0);
    let ratio = f64::from(v1 / v0);
    let mut next = Vec::with_capacity(steps as usize + 1);
    for i in 0..=steps {
        let f = f0 + (f1 - f0) * i / steps;
        let u = f64::from(f - f0) / span;
        let mut vec_val = anim.evaluate(f);
        vec_val[axis] = (f64::from(v0) * ratio.powf(u)) as f32;
        if next
            .last()
            .is_none_or(|k: &Keyframe<[f32; N]>| k.frame != f)
        {
            next.push(Keyframe::new(f, vec_val, InterpolationType::Linear));
        }
    }
    if let Animatable::Animated(dst) = anim {
        *dst = next;
    }
    true
}

/// Convert `[first..=last]` keyframe span into exponential interpolation keyframes (AE Exponential Scale).
pub(crate) fn exponential_scale_graph_keyframes(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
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
        GraphTrackMut::Scalar(anim) => exponential_scalar(anim),
        GraphTrackMut::Vec2(anim, axis) => exponential_vec_axis(anim, axis),
        GraphTrackMut::Vec3(anim, axis) => exponential_vec_axis(anim, axis),
        GraphTrackMut::Color(anim, axis) => exponential_vec_axis(anim, axis),
    }
}

fn clear_anim_keyframes<T: kagari_vfx::core::property::Interpolate>(
    anim: &mut Animatable<T>,
    frame: u32,
) -> bool {
    if matches!(anim, Animatable::Constant(_)) {
        return false;
    }
    let val = anim.evaluate(frame);
    *anim = Animatable::Constant(val);
    true
}

/// Remove all keyframes on the active graph channel, keeping the value at `frame` as a constant.
pub(crate) fn clear_graph_keyframes(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    frame: u32,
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
        GraphTrackMut::Scalar(anim) => clear_anim_keyframes(anim, frame),
        GraphTrackMut::Vec2(anim, _) => clear_anim_keyframes(anim, frame),
        GraphTrackMut::Vec3(anim, _) => clear_anim_keyframes(anim, frame),
        GraphTrackMut::Color(anim, _) => clear_anim_keyframes(anim, frame),
    }
}

impl KagariStudio {}

fn scale_anim_time<T: kagari_vfx::core::property::Interpolate>(
    anim: &mut Animatable<T>,
    factor: f64,
) -> bool {
    let Animatable::Animated(kfs) = anim else {
        return false;
    };
    if kfs.len() < 2 || !factor.is_finite() || factor <= 0.0 {
        return false;
    }
    kfs.sort_by_key(|k| k.frame);
    let f0 = kfs[0].frame;
    let mut prev = f0;
    let mut changed = false;
    for kf in kfs.iter_mut().skip(1) {
        let target = (f64::from(f0) + f64::from(kf.frame - f0) * factor).round() as u32;
        let clamped = target.max(prev.saturating_add(1));
        if kf.frame != clamped {
            kf.frame = clamped;
            changed = true;
        }
        prev = clamped;
    }
    changed
}

pub(crate) fn scale_graph_keyframes_time(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    factor: f64,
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
        GraphTrackMut::Scalar(anim) => scale_anim_time(anim, factor),
        GraphTrackMut::Vec2(anim, _) => scale_anim_time(anim, factor),
        GraphTrackMut::Vec3(anim, _) => scale_anim_time(anim, factor),
        GraphTrackMut::Color(anim, _) => scale_anim_time(anim, factor),
    }
}

fn scale_anim_amplitude<
    T: kagari_vfx::core::property::Interpolate,
    G: Fn(&T) -> f32,
    S: Fn(&mut T, f32),
>(
    anim: &mut Animatable<T>,
    factor: f32,
    get: G,
    set: S,
) -> bool {
    let Animatable::Animated(kfs) = anim else {
        return false;
    };
    if kfs.len() < 2 || !factor.is_finite() {
        return false;
    }
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for kf in kfs.iter() {
        let v = get(&kf.value);
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        return false;
    }
    let center = (min_v + max_v) * 0.5;
    let mut changed = false;
    for kf in kfs.iter_mut() {
        let v = get(&kf.value);
        let next = center + (v - center) * factor;
        if (next - v).abs() > 1e-6 {
            set(&mut kf.value, next);
            changed = true;
        }
    }
    changed
}

pub(crate) fn scale_graph_keyframes_amplitude(
    layer: &mut kagari_vfx::core::timeline::Layer,
    camera: Option<&mut kagari_vfx::core::timeline::Camera3D>,
    light: Option<&mut kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    factor: f32,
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
        GraphTrackMut::Scalar(anim) => scale_anim_amplitude(anim, factor, |v| *v, |v, n| *v = n),
        GraphTrackMut::Vec2(anim, ax) => {
            scale_anim_amplitude(anim, factor, |v| v[ax], |v, n| v[ax] = n)
        }
        GraphTrackMut::Vec3(anim, ax) => {
            scale_anim_amplitude(anim, factor, |v| v[ax], |v, n| v[ax] = n)
        }
        GraphTrackMut::Color(anim, ax) => {
            scale_anim_amplitude(anim, factor, |v| v[ax], |v, n| v[ax] = n.clamp(0.0, 1.0))
        }
    }
}

#[path = "timeline_graph_clipboard_assistants.rs"]
mod timeline_graph_clipboard_assistants;
