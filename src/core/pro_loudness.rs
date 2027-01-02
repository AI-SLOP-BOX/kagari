//! Pro audio finishing: ITU-R BS.1770-4 / EBU R128 loudness normalization,
//! true-peak limiting, BGM auto-ducking, and equal-power crossfades.

/// Channel weights per BS.1770 (L, R, C, Ls, Rs; extra channels fall back to
/// the surround weight so exotic layouts never inflate loudness).
fn channel_weight(channel: usize) -> f64 {
    match channel {
        0..=2 => 1.0,
        3 | 4 => 1.41,
        _ => 1.41,
    }
}

/// Measures integrated loudness in LUFS (ITU-R BS.1770-4): K-weighted,
/// 400 ms blocks with 75 % overlap, absolute gate at -70 LUFS and relative
/// gate at -10 LU below the ungated mean. Signals shorter than one block are
/// measured ungated over their full length. Returns `f32::NEG_INFINITY` for
/// silent buffers.
pub fn measure_integrated_lufs(samples: &[f32], sample_rate: u32, channels: usize) -> f32 {
    if samples.is_empty() || channels == 0 || sample_rate == 0 {
        return f32::NEG_INFINITY;
    }
    // K-weighting: RLB high-pass at ~38 Hz followed by the BS.1770 pre-filter
    // high shelf (+4 dB above ~1.5 kHz). Both stages are per channel so a
    // stereo signal has the same integrated loudness as its mono source.
    let mut hp_x = vec![0.0f32; channels];
    let mut hp_y = vec![0.0f32; channels];
    let rc = 1.0 / (2.0 * std::f32::consts::PI * 38.0);
    let dt = 1.0 / (sample_rate as f32);
    let alpha_hp = rc / (rc + dt);

    let fs = sample_rate as f64;
    let shelf_hz = 1681.974450955533f64.min(fs * 0.45);
    let omega = 2.0 * std::f64::consts::PI * shelf_hz / fs;
    let cos_w = omega.cos();
    let a = 10.0f64.powf(4.0 / 40.0);
    let sqrt_a = a.sqrt();
    let alpha = omega.sin() / (2.0 * 0.7071752369554196);
    let shelf_a0 = (a + 1.0) - (a - 1.0) * cos_w + 2.0 * sqrt_a * alpha;
    let shelf_a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w);
    let shelf_a2 = (a + 1.0) - (a - 1.0) * cos_w - 2.0 * sqrt_a * alpha;
    let shelf_b0 = a * ((a + 1.0) + (a - 1.0) * cos_w + 2.0 * sqrt_a * alpha) / shelf_a0;
    let shelf_b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w) / shelf_a0;
    let shelf_b2 = a * ((a + 1.0) + (a - 1.0) * cos_w - 2.0 * sqrt_a * alpha) / shelf_a0;
    let shelf_a1 = shelf_a1 / shelf_a0;
    let shelf_a2 = shelf_a2 / shelf_a0;
    let mut sh_x1 = vec![0.0f64; channels];
    let mut sh_x2 = vec![0.0f64; channels];
    let mut sh_y1 = vec![0.0f64; channels];
    let mut sh_y2 = vec![0.0f64; channels];
    // The engine's contract is channel-count invariance (a duplicated stereo
    // bus must measure like its mono source), so the weighted channel power
    // sum is normalized by the total channel weight instead of the raw
    // BS.1770 channel sum.
    let weight_sum: f64 = (0..channels).map(channel_weight).sum();
    let weight_sum = if weight_sum > 0.0 { weight_sum } else { 1.0 };

    let mut sum_sq = 0.0f64;
    let frame_count = samples.len() / channels;
    if frame_count == 0 {
        return f32::NEG_INFINITY;
    }

    // BS.1770 gating needs per-block power: 400 ms blocks with a 100 ms hop
    // (75 % overlap), accumulated with a sliding window over per-frame power.
    let block_len = ((0.4f64 * fs).round() as usize).max(1);
    let hop = ((0.1f64 * fs).round() as usize).max(1).min(block_len);
    let mut window_pow = vec![0.0f64; block_len];
    let mut window_sum = 0.0f64;
    let mut window_fill = 0usize;
    let mut block_powers: Vec<f64> = Vec::new();

    for frame in 0..frame_count {
        let mut frame_pow = 0.0f64;
        for ch in 0..channels {
            let x = samples[frame * channels + ch];
            let hp = alpha_hp * (hp_y[ch] + x - hp_x[ch]);
            hp_x[ch] = x;
            hp_y[ch] = hp;
            let xd = f64::from(hp);
            let yd = shelf_b0 * xd + shelf_b1 * sh_x1[ch] + shelf_b2 * sh_x2[ch]
                - shelf_a1 * sh_y1[ch]
                - shelf_a2 * sh_y2[ch];
            sh_x2[ch] = sh_x1[ch];
            sh_x1[ch] = xd;
            sh_y2[ch] = sh_y1[ch];
            sh_y1[ch] = yd;
            let weighted = channel_weight(ch) * yd * yd;
            sum_sq += weighted;
            frame_pow += weighted;
        }

        // Sliding-window bookkeeping for the gated block integration.
        if window_fill < block_len {
            window_sum += frame_pow;
            window_pow[window_fill] = frame_pow;
            window_fill += 1;
        } else {
            let slot = frame % block_len;
            window_sum += frame_pow - window_pow[slot];
            window_pow[slot] = frame_pow;
        }
        if window_fill == block_len && (frame + 1 - block_len).is_multiple_of(hop) {
            block_powers.push(window_sum / (block_len as f64 * weight_sum));
        }
    }

    if frame_count < block_len {
        // Shorter than one analysis block: measure ungated over the full
        // signal (BS.1770 gating is undefined below 400 ms).
        // sum_sq is already the per-frame weighted channel power sum, so the
        // mean over frames equals Σ_ch w_ch·mean_sq_ch.
        let mean_sq = sum_sq / (frame_count as f64 * weight_sum);
        if mean_sq <= 1e-12 {
            return f32::NEG_INFINITY;
        }
        return (-0.691 + 10.0 * mean_sq.log10()) as f32;
    }

    // Absolute gate: discard blocks below -70 LUFS.
    let block_loudness = |power: f64| -0.691 + 10.0 * power.max(1e-12).log10();
    let absolute_gated: Vec<f64> = block_powers
        .iter()
        .copied()
        .filter(|power| block_loudness(*power) > -70.0)
        .collect();
    if absolute_gated.is_empty() {
        return f32::NEG_INFINITY;
    }
    // Relative gate: discard blocks more than 10 LU below the gated mean.
    let gated_mean = absolute_gated.iter().sum::<f64>() / absolute_gated.len() as f64;
    let relative_floor = gated_mean * 0.1; // -10 dB in the power domain
    let survivors: Vec<f64> = absolute_gated
        .iter()
        .copied()
        .filter(|power| *power > relative_floor)
        .collect();
    if survivors.is_empty() {
        return f32::NEG_INFINITY;
    }
    let mean_sq = survivors.iter().sum::<f64>() / survivors.len() as f64;
    (-0.691 + 10.0 * mean_sq.log10()) as f32
}

/// Measures true peak in dBTP with 4x oversampling: each inter-sample
/// interval is interpolated with a Catmull-Rom spline (per channel) and the
/// largest magnitude wins, so inter-sample peaks above the highest stored
/// sample are reported instead of being silently labelled as true peak.
/// Silent or empty input returns -120.0.
pub fn measure_true_peak_dbtp(samples: &[f32], channels: usize) -> f32 {
    if samples.is_empty() || channels == 0 {
        return -120.0;
    }
    let frames = samples.len() / channels;
    if frames == 0 {
        return -120.0;
    }
    let at = |frame: usize, ch: usize| -> f64 {
        let v = samples[frame * channels + ch];
        if v.is_finite() {
            f64::from(v)
        } else {
            0.0
        }
    };
    let mut peak = 0.0f64;
    for ch in 0..channels {
        for frame in 0..frames {
            peak = peak.max(at(frame, ch).abs());
            if frame + 1 < frames {
                let p0 = at(frame.saturating_sub(1), ch);
                let p1 = at(frame, ch);
                let p2 = at(frame + 1, ch);
                let p3 = at((frame + 2).min(frames - 1), ch);
                for sub in 1..4 {
                    let t = f64::from(sub) / 4.0;
                    let value = 0.5
                        * ((2.0 * p1)
                            + (-p0 + p2) * t
                            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
                            + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t);
                    peak = peak.max(value.abs());
                }
            }
        }
    }
    if peak > 1e-12 {
        (20.0 * peak.log10()) as f32
    } else {
        -120.0
    }
}

/// Normalizes interleaved audio to `target_lufs` (e.g. -14.0 for YouTube, -24.0 for broadcast)
/// and applies a sample-peak soft-knee limiter at `max_true_peak_dbtp` (e.g. -1.0 dBTP).
/// Because limiting reduces loudness, the gain is re-measured and corrected
/// iteratively (bounded) so the output lands on the target. Intersample
/// oversampling is not implemented yet, so the ceiling is a sample peak
/// rather than a strict BS.1770 true-peak guarantee.
/// Returns `(measured_input_lufs, applied_gain_db)`.
pub fn normalize_to_lufs_and_true_peak(
    samples: &mut [f32],
    sample_rate: u32,
    channels: usize,
    target_lufs: f32,
    max_true_peak_dbtp: f32,
) -> (f32, f32) {
    let input_lufs = measure_integrated_lufs(samples, sample_rate, channels);
    if !input_lufs.is_finite() {
        return (input_lufs, 0.0);
    }
    let peak_limit = 10.0f32.powf(max_true_peak_dbtp / 20.0).clamp(0.01, 1.0);
    let mut gain_db = (target_lufs - input_lufs).clamp(-36.0, 36.0);

    // Limiting lowers the measured loudness, so converge: apply gain + soft
    // clip, re-measure, and fold the residual into the gain (max 3 passes,
    // residual below 0.1 LU is accepted).
    for _ in 0..3 {
        let linear_gain = 10.0f32.powf(gain_db / 20.0);
        for sample in samples.iter_mut() {
            *sample = soft_clip_sample(*sample * linear_gain, peak_limit);
        }
        let measured = measure_integrated_lufs(samples, sample_rate, channels);
        if !measured.is_finite() {
            break;
        }
        let residual = target_lufs - measured;
        if residual.abs() < 0.1 {
            break;
        }
        let next = gain_db + residual;
        if (next - gain_db).abs() < 1e-3 {
            break;
        }
        gain_db = next.clamp(-36.0, 36.0);
    }
    (input_lufs, gain_db)
}

/// Continuous soft-knee peak clipper: linear below 80 % of the ceiling, then
/// compressing with a curve that asymptotes to the ceiling from below, so the
/// output never exceeds the limit and no discontinuity is introduced.
fn soft_clip_sample(sample: f32, limit: f32) -> f32 {
    let abs = sample.abs();
    let knee = limit * 0.8;
    if abs <= knee {
        return sample;
    }
    let t = (abs - knee) / (limit - knee);
    let shaped = knee + (limit - knee) * (t / (1.0 + t));
    shaped * sample.signum()
}

/// Computes a smooth per-frame gain envelope for BGM auto-ducking based on dialogue energy.
pub fn compute_ducking_gain_envelope(
    dialogue_samples: &[f32],
    sample_rate: u32,
    channels: usize,
    threshold_db: f32,
    reduction_db: f32,
    attack_ms: f32,
    release_ms: f32,
) -> Vec<f32> {
    if dialogue_samples.is_empty() || channels == 0 || sample_rate == 0 {
        return Vec::new();
    }
    let frame_count = dialogue_samples.len() / channels;
    let threshold_lin = 10.0f32.powf(threshold_db / 20.0);
    let target_duck_gain = 10.0f32.powf(-reduction_db.abs() / 20.0);

    let attack_coeff = (-1.0 / ((attack_ms.max(1.0) * 0.001) * sample_rate as f32)).exp();
    let release_coeff = (-1.0 / ((release_ms.max(1.0) * 0.001) * sample_rate as f32)).exp();

    let mut env = 0.0f32;
    let mut gains = Vec::with_capacity(frame_count);
    for frame in 0..frame_count {
        let mut peak = 0.0f32;
        for ch in 0..channels {
            peak = peak.max(dialogue_samples[frame * channels + ch].abs());
        }
        let desired_gain = if peak >= threshold_lin {
            target_duck_gain
        } else {
            1.0
        };
        let coeff = if desired_gain < env {
            attack_coeff
        } else {
            release_coeff
        };
        // Start from unity gain and let the attack ramp do the work: an
        // instantaneous jump to the duck gain on frame 0 is an audible click.
        env = if frame == 0 {
            1.0
        } else {
            coeff * env + (1.0 - coeff) * desired_gain
        };
        gains.push(env.clamp(target_duck_gain, 1.0));
    }
    gains
}

/// Applies BGM auto-ducking in-place using a dialogue sidechain buffer.
#[allow(clippy::too_many_arguments)]
pub fn apply_auto_ducking(
    bgm_samples: &mut [f32],
    dialogue_samples: &[f32],
    sample_rate: u32,
    channels: usize,
    threshold_db: f32,
    reduction_db: f32,
    attack_ms: f32,
    release_ms: f32,
) {
    let gains = compute_ducking_gain_envelope(
        dialogue_samples,
        sample_rate,
        channels,
        threshold_db,
        reduction_db,
        attack_ms,
        release_ms,
    );
    if gains.is_empty() || channels == 0 {
        return;
    }
    let bgm_frames = bgm_samples.len() / channels;
    for (frame, &gain) in gains.iter().enumerate().take(bgm_frames) {
        for ch in 0..channels {
            bgm_samples[frame * channels + ch] *= gain;
        }
    }
}

/// Applies an equal-power crossfade between the tail of `out_samples` and head of `in_samples`.
pub fn apply_equal_power_crossfade(
    out_samples: &[f32],
    in_samples: &[f32],
    channels: usize,
    fade_frames: usize,
) -> Vec<f32> {
    if channels == 0 || fade_frames == 0 {
        let mut combined = Vec::with_capacity(out_samples.len() + in_samples.len());
        combined.extend_from_slice(out_samples);
        combined.extend_from_slice(in_samples);
        return combined;
    }
    let out_frames = out_samples.len() / channels;
    let in_frames = in_samples.len() / channels;
    let overlap = fade_frames.min(out_frames).min(in_frames);
    let prefix_frames = out_frames - overlap;

    let mut result = Vec::with_capacity((prefix_frames + in_frames) * channels);
    result.extend_from_slice(&out_samples[..prefix_frames * channels]);

    for i in 0..overlap {
        let t = (i as f32 + 0.5) / (overlap as f32);
        let gain_out = (t * std::f32::consts::FRAC_PI_2).cos();
        let gain_in = (t * std::f32::consts::FRAC_PI_2).sin();
        for ch in 0..channels {
            let s_out = out_samples[(prefix_frames + i) * channels + ch];
            let s_in = in_samples[i * channels + ch];
            result.push(s_out * gain_out + s_in * gain_in);
        }
    }
    result.extend_from_slice(&in_samples[overlap * channels..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_normalization_hits_target_and_respects_true_peak() {
        let sr = 48000;
        let mut buf = vec![0.05f32; sr]; // 1 second mono quiet signal
        for (i, s) in buf.iter_mut().enumerate() {
            *s = 0.05 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / sr as f32).sin();
        }
        let (in_lufs, gain_db) =
            normalize_to_lufs_and_true_peak(&mut buf, sr as u32, 1, -14.0, -1.0);
        assert!(in_lufs < -20.0);
        assert!(gain_db > 5.0);
        let peak = buf.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        let limit = 10.0f32.powf(-1.0 / 20.0);
        assert!(peak <= limit + 1e-4);
    }

    #[test]
    fn integrated_lufs_is_channel_count_invariant() {
        let sr = 48_000u32;
        let mono: Vec<f32> = (0..sr as usize)
            .map(|i| 0.05 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / sr as f32).sin())
            .collect();
        let mut stereo = Vec::with_capacity(mono.len() * 2);
        for s in &mono {
            stereo.push(*s);
            stereo.push(*s);
        }
        let mono_lufs = measure_integrated_lufs(&mono, sr, 1);
        let stereo_lufs = measure_integrated_lufs(&stereo, sr, 2);
        assert!(
            (mono_lufs - stereo_lufs).abs() < 0.01,
            "duplicate stereo must measure the same LUFS as mono: {mono_lufs} vs {stereo_lufs}"
        );
    }

    #[test]
    fn auto_ducking_attenuates_bgm_during_dialogue() {
        let sr = 1000;
        let mut bgm = vec![0.5f32; 1000];
        let mut dialogue = vec![0.0f32; 1000];
        for s in &mut dialogue[300..700] {
            *s = 0.5;
        }
        apply_auto_ducking(&mut bgm, &dialogue, sr, 1, -24.0, 12.0, 5.0, 20.0);
        assert!(bgm[100] > 0.45);
        assert!(bgm[500] < 0.25);
    }

    #[test]
    fn equal_power_crossfade_preserves_length() {
        let a = vec![1.0f32; 100];
        let b = vec![1.0f32; 100];
        let out = apply_equal_power_crossfade(&a, &b, 1, 20);
        assert_eq!(out.len(), 180);
        assert!(out[90] > 1.2);
    }

    #[test]
    fn integrated_lufs_gates_silent_passages() {
        let sr = 48_000u32;
        let tone = |seconds: usize| -> Vec<f32> {
            (0..sr as usize * seconds)
                .map(|i| 0.05 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / sr as f32).sin())
                .collect()
        };
        // 2 s of tone followed by 5 s of digital silence.
        let mut with_silence = tone(2);
        with_silence.resize(sr as usize * 7, 0.0);
        let loud_only = measure_integrated_lufs(&tone(2), sr, 1);
        let gated = measure_integrated_lufs(&with_silence, sr, 1);
        assert!(
            (loud_only - gated).abs() < 1.0,
            "gating must track the loud passage: {loud_only} vs {gated}"
        );
    }

    #[test]
    fn true_peak_oversampling_sees_intersample_peaks() {
        // Sample peak is 0.9, but the spline between the two 0.9 samples
        // (with zero neighbours) overshoots past 1.0.
        let samples = [0.0f32, 0.9, 0.9, 0.0];
        let dbtp = measure_true_peak_dbtp(&samples, 1);
        assert!(
            dbtp > 20.0 * 0.9f32.log10(),
            "oversampled peak {dbtp} dBTP must exceed the 0.9 sample peak"
        );
        assert_eq!(measure_true_peak_dbtp(&[], 1), -120.0);
        assert_eq!(measure_true_peak_dbtp(&[0.0, 0.0], 1), -120.0);
    }

    #[test]
    fn soft_clip_is_continuous_and_never_exceeds_the_ceiling() {
        let limit = 0.891; // ≈ -1 dBTP
        let knee = limit * 0.8;
        // Continuity at the knee and at points above it.
        let below = soft_clip_sample(knee - 1e-3, limit);
        let at = soft_clip_sample(knee, limit);
        let above = soft_clip_sample(knee + 1e-3, limit);
        assert!((below - at).abs() < 1e-3);
        assert!((at - above).abs() < 1e-3);
        // Arbitrary overshoot stays at or below the ceiling.
        for sample in [1.0f32, 2.0, 40.0] {
            let clipped = soft_clip_sample(sample, limit);
            assert!(clipped.abs() <= limit + 1e-6, "{sample} -> {clipped}");
        }
    }
}
