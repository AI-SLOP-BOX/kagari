//! Convert Audio to Keyframes (AE Keyframe Assistant Parity).
//!
//! Analyzes an audio stream or layer's WAV samples frame-by-frame and produces
//! an "Audio Amplitude" Null layer equipped with animatable Slider Controls
//! ("Left Channel", "Right Channel", "Both Channels").

use crate::core::audio_engine::AudioBuffer;
use crate::core::keyframe::{InterpolationType, Keyframe};
use crate::core::property::Animatable;
use crate::core::timeline::{Composition, Effect, EffectType, Layer};
use std::path::Path;

/// RMS for the left and right channels of an interleaved PCM slice.
fn channel_rms(samples: &[f32], channels: usize, start: usize, end: usize) -> (f32, f32) {
    let (mut sum_sq_l, mut sum_sq_r) = (0.0f64, 0.0f64);
    let count = end.saturating_sub(start).max(1) as f64;
    for sample_frame in start..end {
        let base = sample_frame * channels;
        let left = samples[base];
        let right = if channels >= 2 {
            samples[base + 1]
        } else {
            left
        };
        if left.is_finite() {
            sum_sq_l += f64::from(left) * f64::from(left);
        }
        if right.is_finite() {
            sum_sq_r += f64::from(right) * f64::from(right);
        }
    }
    (
        ((sum_sq_l / count).sqrt() * 50.0) as f32,
        ((sum_sq_r / count).sqrt() * 50.0) as f32,
    )
}

/// Convert audio file samples into an "Audio Amplitude" layer in the composition.
pub fn convert_audio_to_keyframes(
    comp: &mut Composition,
    audio_path: &str,
) -> Result<String, String> {
    let buf = AudioBuffer::load_audio(Path::new(audio_path))
        .map_err(|e| format!("Failed to decode audio: {}", e))?;

    let fps = comp.fps.max(1);
    let total_frames = comp.duration_frames;
    let sample_rate = buf.sample_rate.max(1);
    let channels = buf.channels.max(1) as usize;
    let samples_per_frame = (sample_rate as f32 / fps as f32).max(1.0) as usize;
    let available_frames = buf.samples.len() / channels;

    let mut left_kfs = Vec::with_capacity(total_frames as usize);
    let mut right_kfs = Vec::with_capacity(total_frames as usize);
    let mut both_kfs = Vec::with_capacity(total_frames as usize);

    for f in 0..total_frames {
        let Some(start_sample) = (f as usize).checked_mul(samples_per_frame) else {
            break;
        };
        let end_sample = start_sample
            .saturating_add(samples_per_frame)
            .min(available_frames);

        let (rms_l, rms_r) = channel_rms(&buf.samples, channels, start_sample, end_sample);
        let rms_both = (rms_l + rms_r) * 0.5;

        left_kfs.push(Keyframe::new(f, rms_l, InterpolationType::Linear));
        right_kfs.push(Keyframe::new(f, rms_r, InterpolationType::Linear));
        both_kfs.push(Keyframe::new(f, rms_both, InterpolationType::Linear));
    }

    let mut amp_layer = Layer::new_null(
        comp.next_layer_id("audio_amp"),
        "Audio Amplitude".to_string(),
        total_frames,
    );

    // Add Slider Controls for Left, Right, Both
    amp_layer.effects.push(Effect {
        id: "slider_left".to_string(),
        name: "Left Channel".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(left_kfs),
        },
        enabled: true,
    });

    amp_layer.effects.push(Effect {
        id: "slider_right".to_string(),
        name: "Right Channel".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(right_kfs),
        },
        enabled: true,
    });

    amp_layer.effects.push(Effect {
        id: "slider_both".to_string(),
        name: "Both Channels".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(both_kfs),
        },
        enabled: true,
    });

    comp.add_layer(amp_layer);
    Ok("Audio Amplitude".to_string())
}

/// Convert audio file samples into an "Audio Multi-Band Amplitude" Null layer (Master, Bass, Mid, Treble).
pub fn convert_multiband_audio_to_keyframes(
    comp: &mut Composition,
    audio_path: &str,
    options: Option<crate::core::audio_dsp::AudioKeyframeOptions>,
) -> Result<String, String> {
    let buf = AudioBuffer::load_audio(Path::new(audio_path))
        .map_err(|e| format!("Failed to decode audio: {}", e))?;

    let fps = comp.fps.max(1);
    let total_frames = comp.duration_frames;
    let sample_rate = buf.sample_rate.max(1);

    let opt = options.unwrap_or_default();
    let multiband = crate::core::audio_dsp::extract_multiband_audio_keyframes(
        &buf.samples,
        sample_rate,
        fps,
        total_frames,
        &opt,
    );

    let mut amp_layer = Layer::new_null(
        comp.next_layer_id("audio_multiband_amp"),
        "Audio Multi-Band Amplitude".to_string(),
        total_frames,
    );

    amp_layer.effects.push(Effect {
        id: "slider_master".to_string(),
        name: "Master Amplitude".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(multiband.master),
        },
        enabled: true,
    });

    amp_layer.effects.push(Effect {
        id: "slider_bass".to_string(),
        name: "Bass (Low)".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(multiband.bass),
        },
        enabled: true,
    });

    amp_layer.effects.push(Effect {
        id: "slider_mid".to_string(),
        name: "Mid Frequencies".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(multiband.mid),
        },
        enabled: true,
    });

    amp_layer.effects.push(Effect {
        id: "slider_treble".to_string(),
        name: "Treble (High)".to_string(),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(multiband.treble),
        },
        enabled: true,
    });

    comp.add_layer(amp_layer);
    Ok("Audio Multi-Band Amplitude".to_string())
}

/// Convert one selected frequency band into a single animatable Slider Control.
/// This is used by the mixer when the user wants a focused reactive channel
/// instead of the four-channel assistant layer.
pub fn convert_selected_band_to_keyframes(
    comp: &mut Composition,
    audio_path: &str,
    band: crate::core::audio_dsp::AudioExtractBand,
) -> Result<String, String> {
    let buf = AudioBuffer::load_audio(Path::new(audio_path))
        .map_err(|e| format!("Failed to decode audio: {}", e))?;
    let fps = comp.fps.max(1);
    let multiband = crate::core::audio_dsp::extract_multiband_audio_keyframes(
        &buf.samples,
        buf.sample_rate.max(1),
        fps,
        comp.duration_frames,
        &crate::core::audio_dsp::AudioKeyframeOptions {
            band,
            ..Default::default()
        },
    );
    let (label, keyframes) = match band {
        crate::core::audio_dsp::AudioExtractBand::Master => ("Master", multiband.master),
        crate::core::audio_dsp::AudioExtractBand::Bass => ("Bass", multiband.bass),
        crate::core::audio_dsp::AudioExtractBand::Mid => ("Mid", multiband.mid),
        crate::core::audio_dsp::AudioExtractBand::Treble => ("High", multiband.treble),
    };
    if keyframes.is_empty() {
        return Err("Audio analysis produced no frames".to_string());
    }

    let layer_name = format!("Audio {label} Amplitude");
    let mut amp_layer = Layer::new_null(
        format!(
            "audio_{}_{}",
            label.to_ascii_lowercase(),
            comp.layers.len() + 1
        ),
        layer_name.clone(),
        comp.duration_frames,
    );
    amp_layer.effects.push(Effect {
        id: format!("slider_{}", label.to_ascii_lowercase()),
        name: format!("{label} Amplitude"),
        effect_type: EffectType::SliderControl {
            value: Animatable::Animated(keyframes),
        },
        enabled: true,
    });
    comp.add_layer(amp_layer);
    Ok(layer_name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioTargetProperty {
    Scale,
    Opacity,
    Rotation,
    PositionY,
}

/// Automatically binds an audio keyframe channel (e.g. Bass or Master) to modulate a layer's transform property.
pub fn bind_audio_amplitude_to_layer_transform(
    layer: &mut Layer,
    keyframes: &[Keyframe<f32>],
    target: AudioTargetProperty,
    base_value: f32,
    multiplier: f32,
) {
    if keyframes.is_empty() {
        return;
    }

    let base_value = if base_value.is_finite() {
        base_value
    } else {
        0.0
    };
    let multiplier = if multiplier.is_finite() {
        multiplier
    } else {
        0.0
    };

    match target {
        AudioTargetProperty::Scale => {
            let mut scale_kfs = Vec::with_capacity(keyframes.len());
            for kf in keyframes {
                let s = modulated_value(base_value, kf.value, multiplier);
                scale_kfs.push(Keyframe::new(kf.frame, [s, s], InterpolationType::Linear));
            }
            layer.transform.scale = Animatable::Animated(scale_kfs);
        }
        AudioTargetProperty::Opacity => {
            let mut opac_kfs = Vec::with_capacity(keyframes.len());
            for kf in keyframes {
                let op = modulated_value(base_value, kf.value, multiplier).clamp(0.0, 100.0);
                opac_kfs.push(Keyframe::new(kf.frame, op, InterpolationType::Linear));
            }
            layer.transform.opacity = Animatable::Animated(opac_kfs);
        }
        AudioTargetProperty::Rotation => {
            let mut rot_kfs = Vec::with_capacity(keyframes.len());
            for kf in keyframes {
                let r = modulated_value(base_value, kf.value, multiplier);
                rot_kfs.push(Keyframe::new(kf.frame, r, InterpolationType::Linear));
            }
            layer.transform.rotation = Animatable::Animated(rot_kfs);
        }
        AudioTargetProperty::PositionY => {
            let mut pos_kfs = Vec::with_capacity(keyframes.len());
            let current_pos = layer.transform.position.evaluate(0).map(|value| {
                if value.is_finite() {
                    value
                } else {
                    0.0
                }
            });
            for kf in keyframes {
                let y = current_pos[1] + modulated_value(0.0, kf.value, multiplier);
                pos_kfs.push(Keyframe::new(
                    kf.frame,
                    [current_pos[0], y],
                    InterpolationType::Linear,
                ));
            }
            layer.transform.position = Animatable::Animated(pos_kfs);
        }
    }
}

fn modulated_value(base: f32, value: f32, multiplier: f32) -> f32 {
    if !value.is_finite() {
        return base;
    }
    let result = f64::from(base) + f64::from(value) * f64::from(multiplier);
    if result.is_finite() {
        result.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
    } else {
        base
    }
}

/// Generates composition beat markers at transient peaks in the audio stream.
pub fn generate_beat_markers_from_audio(
    comp: &mut Composition,
    keyframes: &[Keyframe<f32>],
    threshold: f32,
) {
    if keyframes.len() < 3 {
        return;
    }

    for i in 1..keyframes.len() - 1 {
        let prev = keyframes[i - 1].value;
        let curr = keyframes[i].value;
        let next = keyframes[i + 1].value;

        // Local peak above threshold
        if curr > threshold && curr >= prev && curr >= next {
            comp.markers.push(crate::core::timeline::TimelineMarker {
                frame: keyframes[i].frame,
                label: "Beat".to_string(),
                color: [0.9, 0.2, 0.2],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::LayerType;

    #[test]
    fn test_audio_to_keyframes_generates_three_sliders() {
        let mut comp = Composition::new("test".into(), "Test".into(), 1920, 1080, 30, 60);
        // Non-existent path returns error gracefully
        let res = convert_audio_to_keyframes(&mut comp, "/invalid/path.wav");
        assert!(res.is_err());

        // Valid tone WAV produces an Audio Amplitude layer with 3 sliders.
        let path =
            std::env::temp_dir().join(format!("kagari_slider_test_{}.wav", std::process::id()));
        write_tone_wav(&path);
        let before = comp.layers.len();
        let name = convert_audio_to_keyframes(&mut comp, &path.to_string_lossy())
            .expect("tone wav must convert");
        assert_eq!(name, "Audio Amplitude");
        assert_eq!(comp.layers.len(), before + 1);
        let amp = comp.layers.last().unwrap();
        assert_eq!(amp.effects.len(), 3);
        for (want, fx) in ["Left Channel", "Right Channel", "Both Channels"]
            .iter()
            .zip(amp.effects.iter())
        {
            assert_eq!(&fx.name, want);
            match &fx.effect_type {
                crate::core::timeline::EffectType::SliderControl { value } => {
                    let kfs = value.keyframes().expect("sliders must be animated");
                    assert_eq!(kfs.len(), 60, "one keyframe per frame");
                    assert!(
                        kfs.iter().all(|k| k.value.is_finite()),
                        "slider values must be finite"
                    );
                    assert!(
                        kfs.iter().any(|k| k.value > 0.0),
                        "tone must produce nonzero amplitude"
                    );
                }
                other => panic!("expected SliderControl, got {:?}", other),
            }
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_selected_band_conversion_generates_animated_slider() {
        let path = std::env::temp_dir().join(format!(
            "kagari_selected_band_test_{}.wav",
            std::process::id()
        ));
        write_tone_wav(&path);
        let mut comp = Composition::new("test".into(), "Test".into(), 1920, 1080, 30, 24);
        let name = convert_selected_band_to_keyframes(
            &mut comp,
            &path.to_string_lossy(),
            crate::core::audio_dsp::AudioExtractBand::Bass,
        )
        .expect("selected band must convert");
        assert_eq!(name, "Audio Bass Amplitude");
        let layer = comp.layers.last().expect("controller layer must exist");
        assert_eq!(layer.effects.len(), 1);
        match &layer.effects[0].effect_type {
            EffectType::SliderControl { value } => {
                let keyframes = value.keyframes().expect("slider must be animated");
                assert_eq!(keyframes.len(), 24);
                assert!(keyframes.iter().all(|kf| kf.value.is_finite()));
            }
            other => panic!("expected SliderControl, got {:?}", other),
        }
        let _ = std::fs::remove_file(path);
    }

    /// Minimal 16-bit PCM mono WAV writer (1s 440Hz tone) for tests.
    fn write_tone_wav(path: &std::path::Path) {
        use std::io::Write;
        let rate = 48000u32;
        let samples: Vec<f32> = (0..rate as usize)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin())
            .collect();
        let mut f = std::fs::File::create(path).unwrap();
        let data_len = (samples.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_len).to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&rate.to_le_bytes()).unwrap();
        f.write_all(&(rate * 2).to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_len.to_le_bytes()).unwrap();
        for s in &samples {
            let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            f.write_all(&v.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn test_bind_audio_amplitude_to_layer_transform_scale() {
        let mut layer = Layer::new(
            "s1".into(),
            "Solid".into(),
            LayerType::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            },
            60,
        );
        let kfs = vec![
            Keyframe::new(0, 0.0f32, InterpolationType::Linear),
            Keyframe::new(10, 10.0f32, InterpolationType::Linear),
        ];

        bind_audio_amplitude_to_layer_transform(
            &mut layer,
            &kfs,
            AudioTargetProperty::Scale,
            100.0,
            2.0,
        );

        let scale_0 = layer.transform.scale.evaluate(0);
        let scale_10 = layer.transform.scale.evaluate(10);
        assert_eq!(scale_0, [100.0, 100.0]);
        assert_eq!(scale_10, [120.0, 120.0]);
    }

    #[test]
    fn channel_rms_reads_interleaved_stereo_independently() {
        // 4 stereo frames: constant L=0.5, R=0.1.
        let mut samples = Vec::new();
        for _ in 0..4 {
            samples.push(0.5);
            samples.push(0.1);
        }
        let (rms_l, rms_r) = channel_rms(&samples, 2, 0, 4);
        assert!((rms_l - 25.0).abs() < 1e-3, "left RMS {rms_l}");
        assert!((rms_r - 5.0).abs() < 1e-3, "right RMS {rms_r}");
        // Mono: both channels fall back to the single channel.
        let (mono_l, mono_r) = channel_rms(&[0.5, 0.5], 1, 0, 2);
        assert!((mono_l - mono_r).abs() < 1e-6);
    }

    #[test]
    fn test_generate_beat_markers_from_audio() {
        let mut comp = Composition::new("test".into(), "Test".into(), 1920, 1080, 30, 60);
        let kfs = vec![
            Keyframe::new(0, 2.0f32, InterpolationType::Linear),
            Keyframe::new(1, 15.0f32, InterpolationType::Linear), // Peak > 10.0
            Keyframe::new(2, 4.0f32, InterpolationType::Linear),
            Keyframe::new(3, 5.0f32, InterpolationType::Linear),
        ];

        generate_beat_markers_from_audio(&mut comp, &kfs, 10.0);
        assert_eq!(comp.markers.len(), 1);
        assert_eq!(comp.markers[0].frame, 1);
    }

    #[test]
    fn test_audio_binding_sanitizes_nonfinite_values() {
        let mut layer = Layer::new_null("null".into(), "Null".into(), 10);
        let keyframes = vec![
            Keyframe::new(0, f32::NAN, InterpolationType::Linear),
            Keyframe::new(1, f32::INFINITY, InterpolationType::Linear),
        ];
        bind_audio_amplitude_to_layer_transform(
            &mut layer,
            &keyframes,
            AudioTargetProperty::Opacity,
            f32::NAN,
            f32::INFINITY,
        );
        for frame in 0..=1 {
            assert!(layer.transform.opacity.evaluate(frame).is_finite());
        }
    }
}
