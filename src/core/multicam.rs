//! Multicam audio-waveform synchronization and live angle switching.

use crate::core::timeline::Composition;

/// Computes downsampled RMS envelopes (one value per frame) for fast cross-correlation sync.
pub fn frame_rms_envelope(
    samples: &[f32],
    sample_rate: u32,
    channels: usize,
    fps: u32,
) -> Vec<f32> {
    if samples.is_empty() || sample_rate == 0 || channels == 0 || fps == 0 {
        return Vec::new();
    }
    let spf = (sample_rate as usize / fps as usize).max(1);
    let total_frames = (samples.len() / channels) / spf;
    let mut env = Vec::with_capacity(total_frames);
    for f in 0..total_frames {
        let start = f * spf * channels;
        let end = ((f + 1) * spf * channels).min(samples.len());
        let mut sum = 0.0f32;
        let count = (end - start).max(1) as f32;
        for &s in &samples[start..end] {
            sum += s * s;
        }
        env.push((sum / count).sqrt());
    }
    env
}

/// Estimates the frame offset `lag` to add to `target` so it aligns with `reference`.
/// Positive offset means `target` starts later than `reference`.
pub fn estimate_audio_offset_frames(
    reference_samples: &[f32],
    target_samples: &[f32],
    sample_rate: u32,
    channels: usize,
    fps: u32,
    max_search_secs: f32,
) -> i32 {
    let ref_env = frame_rms_envelope(reference_samples, sample_rate, channels, fps);
    let tgt_env = frame_rms_envelope(target_samples, sample_rate, channels, fps);
    if ref_env.is_empty() || tgt_env.is_empty() {
        return 0;
    }
    let max_lag = ((max_search_secs.max(0.5)) * fps as f32).round() as i32;
    let mut best_lag = 0i32;
    let mut best_corr = f64::NEG_INFINITY;

    for lag in -max_lag..=max_lag {
        let mut sum = 0.0f64;
        let mut overlap = 0usize;
        for (i, &r) in ref_env.iter().enumerate() {
            let j = i as i32 - lag;
            if j >= 0 && (j as usize) < tgt_env.len() {
                sum += f64::from(r) * f64::from(tgt_env[j as usize]);
                overlap += 1;
            }
        }
        if overlap >= 3 {
            let norm = sum / (overlap as f64);
            if norm > best_corr {
                best_corr = norm;
                best_lag = lag;
            }
        }
    }
    best_lag
}

/// Aligns `target_layer_id` in time by shifting its `in_frame` and `out_frame` by `offset_frames`.
pub fn apply_multicam_sync_offset(
    comp: &mut Composition,
    target_layer_id: &str,
    offset_frames: i32,
) -> bool {
    let Some(layer) = comp.layers.iter_mut().find(|l| l.id == target_layer_id) else {
        return false;
    };
    let len = layer.out_frame.saturating_sub(layer.in_frame);
    let new_in = (i64::from(layer.in_frame) + i64::from(offset_frames)).max(0) as u32;
    layer.in_frame = new_in;
    layer.out_frame = new_in.saturating_add(len);
    true
}

/// Switches visibility across a group of multicam angle layer IDs so only `active_angle_idx`
/// is visible from `switch_frame` onward (or globally when `active_angle_idx < angle_layer_ids.len()`).
pub fn switch_multicam_angle(
    comp: &mut Composition,
    angle_layer_ids: &[String],
    active_angle_idx: usize,
) -> bool {
    if active_angle_idx >= angle_layer_ids.len() {
        return false;
    }
    let mut changed = false;
    for (idx, id) in angle_layer_ids.iter().enumerate() {
        if let Some(layer) = comp.layers.iter_mut().find(|l| l.id == *id) {
            layer.visible = idx == active_angle_idx;
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::{Layer, LayerType};

    #[test]
    fn audio_offset_estimation_recovers_known_frame_shift() {
        let sr = 300;
        let fps = 30;
        let mut ref_buf = vec![0.0f32; 600]; // 60 frames
        let mut tgt_buf = vec![0.0f32; 600];
        // Clap spike at frame 20 in reference, frame 12 in target -> lag = +8 frames
        for s in &mut ref_buf[200..220] {
            *s = 0.9;
        }
        for s in &mut tgt_buf[120..140] {
            *s = 0.9;
        }
        let lag = estimate_audio_offset_frames(&ref_buf, &tgt_buf, sr, 1, fps, 2.0);
        assert_eq!(lag, 8);
    }

    #[test]
    fn multicam_angle_switch_toggles_visibility() {
        let mut comp = Composition::new("mc".into(), "MC".into(), 1920, 1080, 30, 120);
        comp.layers.push(Layer::new(
            "cam1".into(),
            "Cam 1".into(),
            LayerType::Solid { color: [1.0; 4] },
            120,
        ));
        comp.layers.push(Layer::new(
            "cam2".into(),
            "Cam 2".into(),
            LayerType::Solid { color: [0.5; 4] },
            120,
        ));
        let ids = vec!["cam1".to_owned(), "cam2".to_owned()];
        assert!(switch_multicam_angle(&mut comp, &ids, 1));
        assert!(!comp.layers[0].visible);
        assert!(comp.layers[1].visible);
    }
}
