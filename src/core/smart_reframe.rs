//! Smart Auto-Reframe: converts 16:9 horizontal compositions into 9:16 vertical,
//! 1:1 square, or 4:5 portrait framing with smoothed subject-tracking pan keyframes.

use crate::core::timeline::{Composition, Layer, LayerType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReframeTargetAspect {
    Vertical9x16,
    Square1x1,
    Portrait4x5,
    Custom(u32, u32),
}

impl ReframeTargetAspect {
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Vertical9x16 => (1080, 1920),
            Self::Square1x1 => (1080, 1080),
            Self::Portrait4x5 => (1080, 1350),
            Self::Custom(w, h) => (w.max(16), h.max(16)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubjectSample {
    pub frame: u32,
    /// Normalized subject X in source composition (`0.0` = left, `1.0` = right).
    pub norm_x: f32,
    /// Normalized subject Y in source composition (`0.0` = top, `1.0` = bottom).
    pub norm_y: f32,
}

fn animatable_pair(
    anim: &crate::core::property::Animatable<[f32; 2]>,
    fallback: [f32; 2],
) -> [f32; 2] {
    match anim {
        crate::core::property::Animatable::Constant(v) => *v,
        crate::core::property::Animatable::Animated(kfs) => {
            kfs.first().map(|k| k.value).unwrap_or(fallback)
        }
    }
}

/// Extracts a per-keyframe subject trajectory from a layer's `trackers` (if present),
/// defaulting to center `(0.5, 0.5)` when no tracker points exist.
pub fn extract_subject_trajectory_from_layer(
    layer: &Layer,
    source_width: u32,
    source_height: u32,
) -> Vec<SubjectSample> {
    let w = source_width.max(1) as f32;
    let h = source_height.max(1) as f32;
    if let Some(tracker) = layer.trackers.first() {
        if let Some(kfs) = tracker.position.keyframes() {
            if !kfs.is_empty() {
                let mut out: Vec<SubjectSample> = kfs
                    .iter()
                    .map(|kf| SubjectSample {
                        frame: kf.frame,
                        norm_x: (kf.value[0] / w).clamp(0.0, 1.0),
                        norm_y: (kf.value[1] / h).clamp(0.0, 1.0),
                    })
                    .collect();
                out.sort_by_key(|s| s.frame);
                return out;
            }
        }
        let pos = animatable_pair(&tracker.position, [w * 0.5, h * 0.5]);
        return vec![SubjectSample {
            frame: layer.in_frame,
            norm_x: (pos[0] / w).clamp(0.0, 1.0),
            norm_y: (pos[1] / h).clamp(0.0, 1.0),
        }];
    }
    vec![SubjectSample {
        frame: layer.in_frame,
        norm_x: 0.5,
        norm_y: 0.5,
    }]
}

/// Temporally smooths a subject trajectory using a triangular moving average
/// so camera reframing pans smoothly without high-frequency jitter.
pub fn smooth_reframe_trajectory(samples: &[SubjectSample], radius: usize) -> Vec<SubjectSample> {
    if samples.len() <= 1 || radius == 0 {
        return samples.to_vec();
    }
    let mut smoothed = Vec::with_capacity(samples.len());
    for i in 0..samples.len() {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(samples.len());
        let mut wx = 0.0f32;
        let mut wy = 0.0f32;
        let mut wsum = 0.0f32;
        for (j, s) in samples.iter().enumerate().take(hi).skip(lo) {
            let dist = i.abs_diff(j) as f32;
            let weight = (radius as f32 + 1.0 - dist).max(1.0);
            wx += s.norm_x * weight;
            wy += s.norm_y * weight;
            wsum += weight;
        }
        smoothed.push(SubjectSample {
            frame: samples[i].frame,
            norm_x: (wx / wsum).clamp(0.0, 1.0),
            norm_y: (wy / wsum).clamp(0.0, 1.0),
        });
    }
    smoothed
}

/// Reframe a composition (e.g. 1920x1080 -> 1080x1920) in place, scaling visual media layers
/// to fill the target aspect ratio and animating horizontal/vertical pan to follow tracked subjects.
/// Returns the number of keyframes applied.
pub fn apply_smart_reframe_to_composition(
    comp: &mut Composition,
    target_aspect: ReframeTargetAspect,
) -> usize {
    let old_w = comp.width.max(1) as f32;
    let old_h = comp.height.max(1) as f32;
    let (new_w_u, new_h_u) = target_aspect.dimensions();
    let new_w = new_w_u as f32;
    let new_h = new_h_u as f32;

    // Cover-fit scale factor so the source frame fills the new aspect ratio with zero black bars
    let cover_scale_ratio = (new_w / old_w).max(new_h / old_h);
    let scaled_src_w = old_w * cover_scale_ratio;
    let scaled_src_h = old_h * cover_scale_ratio;
    let max_pan_x = ((scaled_src_w - new_w) * 0.5).max(0.0);
    let max_pan_y = ((scaled_src_h - new_h) * 0.5).max(0.0);
    let scale_pct = cover_scale_ratio * 100.0;

    let mut total_kfs = 0usize;
    for layer in &mut comp.layers {
        let is_visual_frame = matches!(
            layer.layer_type,
            LayerType::Video { .. }
                | LayerType::Image { .. }
                | LayerType::PreComp { .. }
                | LayerType::Solid { .. }
        );
        if !is_visual_frame {
            // Re-center non-visual overlays (e.g. titles) proportionally
            let cur = animatable_pair(&layer.transform.position, [old_w * 0.5, old_h * 0.5]);
            layer.transform.position = crate::core::property::Animatable::new_constant([
                cur[0] / old_w * new_w,
                cur[1] / old_h * new_h,
            ]);
            continue;
        }

        let raw = extract_subject_trajectory_from_layer(layer, comp.width, comp.height);
        let smooth = smooth_reframe_trajectory(&raw, 2);

        let cur_scale = animatable_pair(&layer.transform.scale, [100.0, 100.0]);
        layer.transform.scale = crate::core::property::Animatable::new_constant([
            (cur_scale[0] * (scale_pct / 100.0)).max(scale_pct),
            (cur_scale[1] * (scale_pct / 100.0)).max(scale_pct),
        ]);

        for sample in smooth {
            let offset_x = ((0.5 - sample.norm_x) * scaled_src_w).clamp(-max_pan_x, max_pan_x);
            let offset_y = ((0.5 - sample.norm_y) * scaled_src_h).clamp(-max_pan_y, max_pan_y);
            let px = new_w * 0.5 + offset_x;
            let py = new_h * 0.5 + offset_y;
            layer
                .transform
                .position
                .set_keyframe(crate::core::keyframe::types::Keyframe::new(
                    sample.frame,
                    [px, py],
                    crate::core::keyframe::types::InterpolationType::Linear,
                ));
            total_kfs += 1;
        }
    }

    comp.width = new_w_u;
    comp.height = new_h_u;
    total_kfs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::TrackerPoint;

    #[test]
    fn smart_reframe_converts_16x9_to_9x16_and_tracks_subject() {
        let mut comp = Composition::new("r".into(), "Reframe".into(), 1920, 1080, 30, 120);
        let mut layer = Layer::new(
            "clip".into(),
            "Clip".into(),
            LayerType::Solid { color: [1.0; 4] },
            120,
        );
        use crate::core::keyframe::types::{InterpolationType, Keyframe};
        let mut tracker = TrackerPoint::new("t1".into(), "Subject".into(), [960.0, 540.0]);
        tracker
            .position
            .set_keyframe(Keyframe::new(0, [300.0, 540.0], InterpolationType::Linear));
        tracker.position.set_keyframe(Keyframe::new(
            60,
            [1600.0, 540.0],
            InterpolationType::Linear,
        ));
        layer.trackers.push(tracker);
        comp.layers.push(layer);

        let kfs = apply_smart_reframe_to_composition(&mut comp, ReframeTargetAspect::Vertical9x16);
        assert_eq!((comp.width, comp.height), (1080, 1920));
        assert_eq!(kfs, 2);
        // Pan at frame 0 (subject on left -> positive x shift) > pan at frame 60 (subject on right)
        let kf_slice = comp.layers[0].transform.position.keyframes().unwrap();
        let kf0 = kf_slice.iter().find(|k| k.frame == 0).unwrap().value;
        let kf60 = kf_slice.iter().find(|k| k.frame == 60).unwrap().value;
        assert!(kf0[0] > kf60[0]);
    }
}
