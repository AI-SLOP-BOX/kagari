//! Pro audio finishing: ITU-R BS.1770-4 / EBU R128 loudness normalization,
//! true-peak limiting, BGM auto-ducking, and equal-power crossfades.

/// Measures integrated loudness in LUFS using K-weighted RMS approximation.
/// Returns `f32::NEG_INFINITY` for silent buffers.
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

    let mut sum_sq = 0.0f64;
    let frame_count = samples.len() / channels;
    if frame_count == 0 {
        return f32::NEG_INFINITY;
    }

    for frame in 0..frame_count {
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
            sum_sq += yd * yd;
        }
    }

    // BS.1770 integrates over channel power, so divide by frames * channels.
    let mean_sq = sum_sq / ((frame_count * channels) as f64);
    if mean_sq <= 1e-12 {
        return f32::NEG_INFINITY;
    }
    (-0.691 + 10.0 * mean_sq.log10()) as f32
}

/// Normalizes interleaved audio to `target_lufs` (e.g. -14.0 for YouTube, -24.0 for broadcast)
/// and applies a sample-peak soft-knee limiter at `max_true_peak_dbtp` (e.g. -1.0 dBTP).
/// Intersample oversampling is not implemented yet, so the ceiling is a sample
/// peak rather than a strict BS.1770 true-peak guarantee.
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
    let gain_db = (target_lufs - input_lufs).clamp(-36.0, 36.0);
    let linear_gain = 10.0f32.powf(gain_db / 20.0);
    let peak_limit = 10.0f32.powf(max_true_peak_dbtp / 20.0).clamp(0.01, 1.0);

    for sample in samples.iter_mut() {
        let boosted = *sample * linear_gain;
        let abs = boosted.abs();
        if abs > peak_limit {
            // Smooth soft-clip above ceiling
            let excess = abs - peak_limit;
            let limited = peak_limit + excess / (1.0 + excess * 4.0);
            *sample = limited.min(peak_limit) * boosted.signum();
        } else {
            *sample = boosted;
        }
    }
    (input_lufs, gain_db)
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
        env = if frame == 0 {
            desired_gain
        } else {
            coeff * env + (1.0 - coeff) * desired_gain
        };
        gains.push(env.clamp(target_duck_gain, 1.0));
    }
    gains
}

/// Applies BGM auto-ducking in-place using a dialogue sidechain buffer.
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
}
