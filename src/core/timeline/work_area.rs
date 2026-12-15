use super::{Composition, Layer, LayerType};
use crate::core::keyframe::{solve_bezier_eased_time, InterpolationType};
use crate::core::property::{Animatable, Interpolate};

impl Composition {
    /// Rebase scene tracks in the parent timeline. Nested compositions retain their own clocks.
    pub fn trim_work_area(&mut self, start: u32, duration: u32) {
        let start = start.min(self.duration_frames.saturating_sub(1));
        let duration = duration
            .min(self.duration_frames.saturating_sub(start))
            .max(1);
        self.duration_frames = duration;
        for layer in &mut self.layers {
            layer.trim_for_work_area(start, duration);
        }
        self.markers
            .retain(|m| (start..start + duration).contains(&m.frame));
        for marker in &mut self.markers {
            marker.frame -= start;
        }
        if start == 0 {
            return;
        }
        let delta = -i64::from(start);
        for camera in std::iter::once(&mut self.active_camera).chain(&mut self.cameras) {
            shift_track_frames(&mut camera.transform.position, delta, true);
            shift_track_frames(&mut camera.transform.rotation, delta, true);
            shift_track_frames(&mut camera.transform.scale, delta, true);
            for track in [
                &mut camera.fov_animation,
                &mut camera.focus_distance_animation,
                &mut camera.aperture_animation,
                &mut camera.dof_max_blur_animation,
                &mut camera.dof_enabled_animation,
            ]
            .into_iter()
            .flatten()
            {
                shift_track_frames(track, delta, true);
            }
        }
        for light in &mut self.lights {
            shift_track_frames(&mut light.position, delta, true);
            if let Some(track) = &mut light.intensity_animation {
                shift_track_frames(track, delta, true);
            }
        }
    }
}

impl Layer {
    /// The WAV mixer subtracts the current in-point from remapped composition time.
    /// Keep that difference invariant when rebasing or moving an audio clip.
    pub(super) fn offset_audio_remap(&mut self, delta: i64) {
        if !matches!(self.layer_type, LayerType::Audio { .. }) {
            return;
        }
        match &mut self.time_remap {
            Some(Animatable::Constant(value)) => *value += delta as f32,
            Some(Animatable::Animated(keys)) => {
                for key in keys {
                    key.value += delta as f32;
                }
            }
            None => {}
        }
    }

    pub(super) fn prepare_trim_source(&mut self, start: u32) {
        match self.layer_type {
            LayerType::Video { .. } | LayerType::PreComp { .. } => self.enable_time_remapping(),
            LayerType::Audio { .. } if (start > self.in_frame || self.time_remap.is_some()) => {
                // Standalone WAV playback subtracts the layer in-point after remapping.
                self.enable_time_remapping();
                self.offset_audio_remap(-i64::from(self.in_frame.min(start)));
            }
            _ => {}
        }
    }
}

pub(super) fn shift_track_frames<T: Interpolate>(
    track: &mut Animatable<T>,
    delta: i64,
    trim: bool,
) {
    if trim {
        let cut = (-delta) as u32;
        if let Animatable::Animated(keys) = track {
            let n = keys.partition_point(|k| k.frame < cut);
            if n > 0 {
                if keys.get(n).is_some_and(|k| k.frame == cut) {
                    keys.drain(..n);
                } else {
                    // Keep one boundary key, including the remaining part of its easing curve.
                    let value = track.value_at(cut);
                    let keys = track.keyframes_mut().unwrap();
                    keys.drain(..n - 1);
                    if let Some(next) = keys.get(1) {
                        let t = (cut - keys[0].frame) as f32 / (next.frame - keys[0].frame) as f32;
                        trim_easing(&mut keys[0].interpolation, t);
                    }
                    keys[0].frame = cut;
                    keys[0].value = value;
                }
            }
        }
    }
    if let Some(keys) = track.keyframes_mut() {
        for key in keys.iter_mut() {
            key.frame = i64::from(key.frame)
                .saturating_add(delta)
                .clamp(0, i64::from(u32::MAX)) as u32;
        }
        keys.sort_by_key(|key| key.frame);
    }
}

fn trim_easing(interpolation: &mut InterpolationType, x: f32) {
    let InterpolationType::Bezier {
        outgoing,
        incoming,
        custom_bezier,
    } = interpolation
    else {
        return;
    };
    let [x1, y1, x2, y2] = custom_bezier.unwrap_or_else(|| {
        if outgoing.speed.abs() <= f32::EPSILON && incoming.speed.abs() <= f32::EPSILON {
            [
                outgoing.influence.clamp(0., 1.),
                0.,
                1. - incoming.influence.clamp(0., 1.),
                1.,
            ]
        } else {
            [0.25, 0.1, 0.25, 1.]
        }
    });
    // Linear Y control points make the easing solver return the curve parameter.
    let t = solve_bezier_eased_time(x, x1, 1. / 3., x2, 2. / 3.);
    let right = |a: f32, b: f32| {
        let lerp = |u: f32, v: f32| u + (v - u) * t;
        let last = lerp(b, 1.);
        let first = lerp(lerp(a, b), last);
        let origin = lerp(lerp(lerp(0., a), lerp(a, b)), first);
        [
            (first - origin) / (1. - origin),
            (last - origin) / (1. - origin),
        ]
    };
    let [a, c] = right(x1.clamp(0., 1.), x2.clamp(0., 1.));
    let [b, d] = right(y1, y2);
    let controls = [a, b, c, d];
    if controls.iter().all(|v| v.is_finite()) {
        *custom_bezier = Some(controls);
    }
}
