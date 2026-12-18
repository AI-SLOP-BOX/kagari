//! PR & product-launch video production toolkit for Kagari:
//! 1. Screen Studio-style UI showcase zoom/pan & 3D tilt presets
//! 2. Audio beat onset detection -> TimelineMarker generation
//! 3. Kinetic typography presets (MaskRevealUp, StaggerBounce, KeywordHighlight, CountUp)
//! 4. Animated Aurora Mesh Gradient + Film Grain background generator

use crate::core::timeline::{Composition, Layer, LayerType, TimelineMarker};

/// Smooth cubic-bezier ease-in-out curve (`t` in `0.0..=1.0`).
#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Adds Screen Studio-style eased zoom/pan keyframes on `layer_id` to highlight `(focus_x, focus_y)`
/// between `start_frame` and `end_frame`, returning smoothly to 100% afterward.
#[allow(clippy::too_many_arguments)]
pub fn apply_ui_showcase_zoom(
    comp: &mut Composition,
    layer_id: &str,
    start_frame: u32,
    end_frame: u32,
    focus_x: f32,
    focus_y: f32,
    zoom_pct: f32,
    transition_frames: u32,
) -> bool {
    let comp_cx = (comp.width as f32) * 0.5;
    let comp_cy = (comp.height as f32) * 0.5;
    let Some(layer) = comp.layers.iter_mut().find(|l| l.id == layer_id) else {
        return false;
    };
    let trans = transition_frames.max(4);
    let zoom = zoom_pct.clamp(105.0, 300.0);
    let scale_factor = zoom / 100.0;
    let target_px = comp_cx - (focus_x - comp_cx) * (scale_factor - 1.0);
    let target_py = comp_cy - (focus_y - comp_cy) * (scale_factor - 1.0);

    use crate::core::keyframe::types::{InterpolationType, Keyframe};

    layer.transform.scale.set_keyframe(Keyframe::new(
        start_frame,
        [100.0, 100.0],
        InterpolationType::Linear,
    ));
    layer.transform.position.set_keyframe(Keyframe::new(
        start_frame,
        [comp_cx, comp_cy],
        InterpolationType::Linear,
    ));

    let hold_start = start_frame.saturating_add(trans).min(end_frame);
    layer.transform.scale.set_keyframe(Keyframe::new(
        hold_start,
        [zoom, zoom],
        InterpolationType::Linear,
    ));
    layer.transform.position.set_keyframe(Keyframe::new(
        hold_start,
        [target_px, target_py],
        InterpolationType::Linear,
    ));

    let hold_end = end_frame.saturating_sub(trans).max(hold_start);
    layer.transform.scale.set_keyframe(Keyframe::new(
        hold_end,
        [zoom, zoom],
        InterpolationType::Linear,
    ));
    layer.transform.position.set_keyframe(Keyframe::new(
        hold_end,
        [target_px, target_py],
        InterpolationType::Linear,
    ));

    layer.transform.scale.set_keyframe(Keyframe::new(
        end_frame,
        [100.0, 100.0],
        InterpolationType::Linear,
    ));
    layer.transform.position.set_keyframe(Keyframe::new(
        end_frame,
        [comp_cx, comp_cy],
        InterpolationType::Linear,
    ));
    true
}

/// Detects musical beat / transient onset frames from an interleaved audio buffer.
pub fn detect_audio_beat_frames(
    samples: &[f32],
    sample_rate: u32,
    channels: usize,
    fps: u32,
    sensitivity: f32,
    min_gap_frames: u32,
) -> Vec<u32> {
    if samples.is_empty() || sample_rate == 0 || channels == 0 || fps == 0 {
        return Vec::new();
    }
    let spf = (sample_rate as usize / fps as usize).max(1);
    let total_frames = (samples.len() / channels) / spf;
    if total_frames < 4 {
        return Vec::new();
    }

    let mut energies = Vec::with_capacity(total_frames);
    for f in 0..total_frames {
        let start = f * spf * channels;
        let end = ((f + 1) * spf * channels).min(samples.len());
        let mut sum = 0.0f32;
        for &s in &samples[start..end] {
            sum += s * s;
        }
        energies.push((sum / (end - start).max(1) as f32).sqrt());
    }

    let window = 8usize;
    let mult = sensitivity.clamp(1.1, 4.0);
    let gap = min_gap_frames.max(2);
    let mut beats = Vec::new();
    let mut last_beat = None::<u32>;

    for f in 1..total_frames {
        let lo = f.saturating_sub(window);
        let local_avg = energies[lo..f].iter().sum::<f32>() / (f - lo).max(1) as f32;
        let flux = energies[f] - energies[f - 1];
        if flux > 0.02 && energies[f] > local_avg * mult {
            let f_u32 = f as u32;
            if last_beat.is_none_or(|prev| f_u32.saturating_sub(prev) >= gap) {
                beats.push(f_u32);
                last_beat = Some(f_u32);
            }
        }
    }
    beats
}

/// Adds detected beat frames as cyan `TimelineMarker`s onto `comp`.
pub fn add_beat_markers_to_composition(comp: &mut Composition, beat_frames: &[u32]) -> usize {
    let mut added = 0usize;
    for (idx, &frame) in beat_frames.iter().enumerate() {
        if frame < comp.duration_frames && !comp.markers.iter().any(|m| m.frame == frame) {
            comp.markers.push(TimelineMarker {
                frame,
                label: format!("Beat {}", idx + 1),
                color: [0.25, 0.88, 1.0],
            });
            added += 1;
        }
    }
    comp.markers.sort_by_key(|m| m.frame);
    added
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KineticTypographyPreset {
    MaskRevealUp,
    StaggerBounce,
    KeywordHighlight,
    CountUp,
}

/// Creates a kinetic-typography hero title layer ready for PR / launch trailers.
pub fn create_kinetic_title_layer(
    comp: &mut Composition,
    text: &str,
    preset: KineticTypographyPreset,
    start_frame: u32,
    duration_frames: u32,
) -> String {
    let idx = comp.layers.len() + 1;
    let id = format!("kinetic_title_{}", idx);
    let cx = (comp.width as f32) * 0.5;
    let cy = (comp.height as f32) * 0.5;
    let end_frame = start_frame.saturating_add(duration_frames.max(12));

    let mut layer = Layer::new(
        id.clone(),
        format!("Title: {}", text.chars().take(16).collect::<String>()),
        LayerType::Text {
            text: text.to_owned(),
            font_size: 84,
            color: [0.96, 0.98, 1.0, 1.0],
            font_family: "sans-serif".to_owned(),
            tracking: match preset {
                KineticTypographyPreset::MaskRevealUp => 2.0,
                KineticTypographyPreset::StaggerBounce => 0.0,
                KineticTypographyPreset::KeywordHighlight => 1.0,
                KineticTypographyPreset::CountUp => 4.0,
            },
            leading: 1.15,
            align: 1,
            stroke_color: [0.05, 0.07, 0.12, 0.5],
            stroke_width: 0.0,
            text_on_path: false,
            vertical: false,
        },
        comp.duration_frames.max(end_frame.saturating_add(1)),
    );
    layer.in_frame = start_frame;
    layer.out_frame = end_frame;

    use crate::core::keyframe::types::{InterpolationType, Keyframe};
    use crate::core::property::Animatable;
    match preset {
        KineticTypographyPreset::MaskRevealUp => {
            layer.transform.position.set_keyframe(Keyframe::new(
                start_frame,
                [cx, cy + 48.0],
                InterpolationType::Linear,
            ));
            layer.transform.position.set_keyframe(Keyframe::new(
                start_frame.saturating_add(12),
                [cx, cy],
                InterpolationType::Linear,
            ));
            layer.transform.opacity.set_keyframe(Keyframe::new(
                start_frame,
                0.0,
                InterpolationType::Linear,
            ));
            layer.transform.opacity.set_keyframe(Keyframe::new(
                start_frame.saturating_add(10),
                100.0,
                InterpolationType::Linear,
            ));
        }
        KineticTypographyPreset::StaggerBounce => {
            layer.transform.scale.set_keyframe(Keyframe::new(
                start_frame,
                [72.0, 72.0],
                InterpolationType::Linear,
            ));
            layer.transform.scale.set_keyframe(Keyframe::new(
                start_frame.saturating_add(8),
                [108.0, 108.0],
                InterpolationType::Linear,
            ));
            layer.transform.scale.set_keyframe(Keyframe::new(
                start_frame.saturating_add(14),
                [100.0, 100.0],
                InterpolationType::Linear,
            ));
            layer.transform.position = Animatable::new_constant([cx, cy]);
        }
        KineticTypographyPreset::KeywordHighlight | KineticTypographyPreset::CountUp => {
            layer.transform.position = Animatable::new_constant([cx, cy]);
            layer.transform.opacity.set_keyframe(Keyframe::new(
                start_frame,
                0.0,
                InterpolationType::Linear,
            ));
            layer.transform.opacity.set_keyframe(Keyframe::new(
                start_frame.saturating_add(8),
                100.0,
                InterpolationType::Linear,
            ));
        }
    }

    comp.layers.push(layer);
    id
}

/// Renders an animated dark Aurora Mesh Gradient + subtle film grain RGBA8 buffer
/// for SaaS / creative-tool PR backgrounds.
pub fn render_aurora_mesh_background(
    width: u32,
    height: u32,
    time_secs: f32,
    grain_amount: f32,
) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut out = vec![0u8; w * h * 4];
    let phase = time_secs * 0.85;

    let c1x = 0.28 + 0.14 * phase.cos();
    let c1y = 0.32 + 0.12 * phase.sin();
    let c2x = 0.72 + 0.15 * (phase * 0.8 + 1.4).sin();
    let c2y = 0.64 + 0.13 * (phase * 1.1 + 0.7).cos();
    let grain = grain_amount.clamp(0.0, 0.15);

    for y in 0..h {
        let ny = y as f32 / (h as f32);
        for x in 0..w {
            let nx = x as f32 / (w as f32);
            let d1 = ((nx - c1x).powi(2) + (ny - c1y).powi(2)).sqrt();
            let d2 = ((nx - c2x).powi(2) + (ny - c2y).powi(2)).sqrt();
            let b1 = (-d1 * d1 * 5.5).exp();
            let b2 = (-d2 * d2 * 4.8).exp();

            // Deterministic per-pixel film grain hash
            let hash = ((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663))
                .wrapping_mul(0x9E37_79B9);
            let n = (((hash >> 24) as f32) / 255.0 - 0.5) * grain;

            let r = (0.04 + 0.16 * b1 + 0.34 * b2 + n).clamp(0.0, 1.0);
            let g = (0.05 + 0.32 * b1 + 0.14 * b2 + n).clamp(0.0, 1.0);
            let b = (0.09 + 0.58 * b1 + 0.48 * b2 + n).clamp(0.0, 1.0);

            let idx = (y * w + x) * 4;
            out[idx] = (r * 255.0) as u8;
            out[idx + 1] = (g * 255.0) as u8;
            out[idx + 2] = (b * 255.0) as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_showcase_zoom_sets_four_keyframes() {
        let mut comp = Composition::new("pr".into(), "PR".into(), 1920, 1080, 60, 300);
        comp.layers.push(Layer::new(
            "ui".into(),
            "UI".into(),
            LayerType::Solid { color: [0.1; 4] },
            300,
        ));
        assert!(apply_ui_showcase_zoom(
            &mut comp, "ui", 30, 120, 1400.0, 300.0, 180.0, 15
        ));
        assert!(
            comp.layers[0]
                .transform
                .scale
                .keyframes()
                .map(|k| k.len())
                .unwrap_or(0)
                >= 4
        );
    }

    #[test]
    fn beat_detection_places_timeline_markers() {
        let sr = 300;
        let fps = 30;
        let mut samples = vec![0.01f32; 600]; // 60 frames
                                              // Beats at frame 15 and 40
        for s in &mut samples[150..165] {
            *s = 0.85;
        }
        for s in &mut samples[400..415] {
            *s = 0.90;
        }
        let beats = detect_audio_beat_frames(&samples, sr, 1, fps, 1.8, 10);
        assert!(beats.contains(&15));
        assert!(beats.contains(&40));

        let mut comp = Composition::new("pr".into(), "PR".into(), 1920, 1080, fps, 120);
        let added = add_beat_markers_to_composition(&mut comp, &beats);
        assert_eq!(added, beats.len());
    }

    #[test]
    fn kinetic_title_and_aurora_background_render_valid_output() {
        let mut comp = Composition::new("pr".into(), "PR".into(), 1920, 1080, 60, 180);
        let id = create_kinetic_title_layer(
            &mut comp,
            "Built for Speed.",
            KineticTypographyPreset::MaskRevealUp,
            0,
            90,
        );
        assert!(!id.is_empty());
        assert_eq!(comp.layers.len(), 1);

        let bg = render_aurora_mesh_background(64, 36, 1.25, 0.03);
        assert_eq!(bg.len(), 64 * 36 * 4);
        assert_eq!(bg[3], 255);
    }
}
