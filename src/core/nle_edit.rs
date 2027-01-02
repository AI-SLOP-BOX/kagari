//! Reusable NLE timeline track-packing and ripple/gap editing operations.

use crate::core::timeline::{Composition, Layer, LayerType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NleTrackKind {
    Video,
    Audio,
    Overlay,
    Scene3D,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NleTrackLane {
    pub id: String,
    pub label: String,
    pub kind: NleTrackKind,
    pub clips: Vec<usize>,
}

pub fn classify_layer_nle_kind(layer: &Layer) -> NleTrackKind {
    if layer.is_adjustment_layer {
        return NleTrackKind::Overlay;
    }
    if layer.scene_object.is_some() {
        return NleTrackKind::Scene3D;
    }
    match &layer.layer_type {
        LayerType::Audio { .. } => NleTrackKind::Audio,
        LayerType::Text { .. } | LayerType::Shape { .. } => NleTrackKind::Overlay,
        LayerType::Model3D { .. } | LayerType::Null => NleTrackKind::Scene3D,
        LayerType::Video { .. }
        | LayerType::Image { .. }
        | LayerType::Solid { .. }
        | LayerType::PreComp { .. } => NleTrackKind::Video,
        _ => NleTrackKind::Overlay,
    }
}

/// Packs timeline layers into non-overlapping horizontal NLE tracks (`V1`, `V2`, `A1`, ...).
pub fn pack_layers_into_nle_tracks(layers: &[Layer]) -> Vec<NleTrackLane> {
    let mut lanes: Vec<NleTrackLane> = Vec::new();
    let mut lane_last_out: Vec<u32> = Vec::new();
    let mut video_count = 0usize;
    let mut audio_count = 0usize;
    let mut overlay_count = 0usize;
    let mut scene3d_count = 0usize;

    for (idx, layer) in layers.iter().enumerate() {
        let kind = classify_layer_nle_kind(layer);
        let in_f = layer.in_frame;
        let out_f = layer.out_frame.max(in_f);

        let mut placed = false;
        for (lane_idx, lane) in lanes.iter_mut().enumerate() {
            if lane.kind == kind && lane_last_out[lane_idx] < in_f {
                lane.clips.push(idx);
                lane_last_out[lane_idx] = out_f;
                placed = true;
                break;
            }
        }
        if !placed {
            let label = match kind {
                NleTrackKind::Video => {
                    video_count += 1;
                    format!("V{}", video_count)
                }
                NleTrackKind::Audio => {
                    audio_count += 1;
                    format!("A{}", audio_count)
                }
                NleTrackKind::Overlay => {
                    overlay_count += 1;
                    format!("G{}", overlay_count)
                }
                NleTrackKind::Scene3D => {
                    scene3d_count += 1;
                    format!("3D{}", scene3d_count)
                }
            };
            lanes.push(NleTrackLane {
                id: format!("nle_{}", label.to_lowercase()),
                label,
                kind,
                clips: vec![idx],
            });
            lane_last_out.push(out_f);
        }
    }

    lanes
}

/// Removes `selected_id` if unlocked and shifts downstream layers left to close the gap.
/// Returns `Some(next_selected_id_or_empty)` if deleted, or `None` if not found/locked.
pub fn ripple_delete_layer(comp: &mut Composition, selected_id: &str) -> Option<String> {
    let pos = comp.layers.iter().position(|l| l.id == selected_id)?;
    if comp.layers[pos].locked {
        return None;
    }
    let removed = comp.layers.remove(pos);
    let gap = removed
        .out_frame
        .saturating_sub(removed.in_frame)
        .saturating_add(1);
    for l in &mut comp.layers {
        if l.in_frame > removed.in_frame {
            l.in_frame = l.in_frame.saturating_sub(gap);
            l.out_frame = l.out_frame.saturating_sub(gap);
        }
    }
    Some(
        comp.layers
            .first()
            .map(|l| l.id.clone())
            .unwrap_or_default(),
    )
}

/// Packs unlocked layers sequentially from frame 0, closing any empty gaps between them.
pub fn close_timeline_gaps(comp: &mut Composition) -> bool {
    let mut order: Vec<usize> = comp
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.locked)
        .map(|(i, _)| i)
        .collect();
    if order.is_empty() {
        return false;
    }
    order.sort_by_key(|&i| comp.layers[i].in_frame);
    let mut cursor = 0u32;
    let mut moved = false;
    for idx in order {
        let layer = &mut comp.layers[idx];
        let span = layer.out_frame.saturating_sub(layer.in_frame);
        if layer.in_frame > cursor {
            layer.in_frame = cursor;
            layer.out_frame = cursor.saturating_add(span);
            moved = true;
        }
        cursor = layer.out_frame.saturating_add(1);
    }
    moved
}

/// Estimates the sample lag `L` such that `target[i - L]` best aligns with `reference[i]`.
/// Positive `L` means `target` starts `L` samples later than `reference` (so shifting
/// `target` forward by `+L` aligns it, or if `target` already contains the delayed event
/// at `t + L`, shifting `target` by `-L` aligns it). Specifically:
/// returns `lag` maximizing `sum_i reference[i + lag] * target[i]`.
pub fn compute_audio_sync_offset_samples(
    reference_mono: &[f32],
    target_mono: &[f32],
    max_lag_samples: usize,
) -> isize {
    if reference_mono.is_empty() || target_mono.is_empty() {
        return 0;
    }
    let max_lag = max_lag_samples
        .min(reference_mono.len().saturating_sub(1))
        .min(target_mono.len().saturating_sub(1)) as isize;
    if max_lag <= 0 {
        return 0;
    }

    // Coarse envelope search when buffers are long (> 8192 samples) for O(N) speed.
    let stride = if reference_mono.len().max(target_mono.len()) > 8192 {
        256
    } else {
        1
    };
    let (coarse_lag, window) = if stride > 1 {
        let env = |buf: &[f32]| -> Vec<f32> {
            buf.chunks(stride)
                .map(|c| c.iter().map(|s| s.abs()).sum::<f32>() / c.len() as f32)
                .collect()
        };
        let r_env = env(reference_mono);
        let t_env = env(target_mono);
        let max_c = (max_lag / stride as isize).max(1);
        let mut best_c = 0isize;
        let mut best_score = f64::NEG_INFINITY;
        for lag in -max_c..=max_c {
            let mut dot = 0.0f64;
            let mut count = 0usize;
            for (ti, &tv) in t_env.iter().enumerate() {
                let ri = ti as isize + lag;
                if ri >= 0 && (ri as usize) < r_env.len() {
                    dot += f64::from(tv) * f64::from(r_env[ri as usize]);
                    count += 1;
                }
            }
            if count > 0 {
                let norm = dot / (count as f64).sqrt();
                if norm > best_score {
                    best_score = norm;
                    best_c = lag;
                }
            }
        }
        (best_c * stride as isize, (stride * 2) as isize)
    } else {
        (0, max_lag)
    };

    let start_lag = (coarse_lag - window).max(-max_lag);
    let end_lag = (coarse_lag + window).min(max_lag);
    let mut best_lag = coarse_lag;
    let mut best_score = f64::NEG_INFINITY;
    for lag in start_lag..=end_lag {
        let mut dot = 0.0f64;
        let mut count = 0usize;
        for (ti, &tv) in target_mono.iter().enumerate() {
            let ri = ti as isize + lag;
            if ri >= 0 && (ri as usize) < reference_mono.len() {
                dot += f64::from(tv) * f64::from(reference_mono[ri as usize]);
                count += 1;
            }
        }
        if count > 0 {
            let score = dot / (count as f64).sqrt();
            if score > best_score {
                best_score = score;
                best_lag = lag;
            }
        }
    }
    best_lag
}

/// Aligns `target_id` layer in `comp` to `ref_id` using audio waveform cross-correlation.
/// Returns the applied frame delta.
pub fn sync_layer_to_reference_by_audio(
    comp: &mut Composition,
    ref_id: &str,
    target_id: &str,
    ref_mono: &[f32],
    target_mono: &[f32],
    sample_rate: u32,
) -> Result<i32, String> {
    if ref_id == target_id {
        return Err("Reference and target layers must differ".to_owned());
    }
    let ref_in = comp
        .layers
        .iter()
        .find(|l| l.id == ref_id)
        .map(|l| l.in_frame)
        .ok_or_else(|| format!("Reference layer '{ref_id}' not found"))?;
    let target_idx = comp
        .layers
        .iter()
        .position(|l| l.id == target_id && !l.locked)
        .ok_or_else(|| format!("Target layer '{target_id}' not found or locked"))?;

    let sr = sample_rate.max(8000);
    let max_lag = (sr as usize).saturating_mul(10); // +/- 10 seconds
    let lag_samples = compute_audio_sync_offset_samples(ref_mono, target_mono, max_lag);
    let lag_frames =
        ((lag_samples as f64) * f64::from(comp.fps.max(1)) / f64::from(sr)).round() as i32;

    let target = &mut comp.layers[target_idx];
    let span = target.out_frame.saturating_sub(target.in_frame);
    let old_in = target.in_frame as i32;
    let new_in = (ref_in as i32 + lag_frames).max(0) as u32;
    target.in_frame = new_in;
    target.out_frame = new_in.saturating_add(span);
    Ok(new_in as i32 - old_in)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_timeline_gaps_packs_sequentially() {
        let mut comp = Composition::new("test".into(), "Test".into(), 1920, 1080, 30, 300);
        let mut l1 = Layer::new(
            "a".into(),
            "A".into(),
            LayerType::Solid { color: [1.0; 4] },
            300,
        );
        l1.in_frame = 10;
        l1.out_frame = 29;
        let mut l2 = Layer::new(
            "b".into(),
            "B".into(),
            LayerType::Solid { color: [1.0; 4] },
            300,
        );
        l2.in_frame = 50;
        l2.out_frame = 69;
        comp.layers.push(l1);
        comp.layers.push(l2);

        assert!(close_timeline_gaps(&mut comp));
        assert_eq!((comp.layers[0].in_frame, comp.layers[0].out_frame), (0, 19));
        assert_eq!(
            (comp.layers[1].in_frame, comp.layers[1].out_frame),
            (20, 39)
        );
    }

    #[test]
    fn packs_three_thousand_cuts_without_quadratic_stall() {
        let mut layers = Vec::with_capacity(3000);
        for i in 0..3000u32 {
            let mut l = Layer::new(
                format!("cut_{i}"),
                format!("Cut {i}"),
                LayerType::Solid { color: [1.0; 4] },
                200_000,
            );
            l.in_frame = i * 30;
            l.out_frame = i * 30 + 28;
            layers.push(l);
        }
        let started = std::time::Instant::now();
        let lanes = pack_layers_into_nle_tracks(&layers);
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].clips.len(), 3000);
        assert!(started.elapsed().as_millis() < 250);
    }

    #[test]
    fn audio_waveform_cross_correlation_aligns_delayed_layer() {
        let mut comp = Composition::new("sync".into(), "Sync".into(), 1920, 1080, 30, 300);
        let mut ref_l = Layer::new(
            "ref".into(),
            "Cam A".into(),
            LayerType::Solid { color: [1.0; 4] },
            300,
        );
        ref_l.in_frame = 10;
        ref_l.out_frame = 110;
        let mut tgt_l = Layer::new(
            "tgt".into(),
            "Cam B".into(),
            LayerType::Solid { color: [1.0; 4] },
            300,
        );
        tgt_l.in_frame = 0;
        tgt_l.out_frame = 100;
        comp.layers.push(ref_l);
        comp.layers.push(tgt_l);

        // 48kHz, 30fps -> 1600 samples/frame; place impulse in ref at +4800 samples (+3 frames)
        let sr = 48_000u32;
        let mut ref_wav = vec![0.0f32; 24_000];
        let mut tgt_wav = vec![0.0f32; 24_000];
        for k in 0..32 {
            ref_wav[8000 + k] = (k as f32 * 0.3).sin();
            tgt_wav[3200 + k] = (k as f32 * 0.3).sin();
        }
        let delta =
            sync_layer_to_reference_by_audio(&mut comp, "ref", "tgt", &ref_wav, &tgt_wav, sr)
                .expect("sync should succeed");
        assert_eq!(comp.layers[1].in_frame, 13);
        assert_eq!(delta, 13);
    }
}
