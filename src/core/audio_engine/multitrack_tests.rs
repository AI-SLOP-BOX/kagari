use super::*;
use crate::core::keyframe::Keyframe;
use crate::core::property::Animatable;
use crate::core::timeline::{Composition, Layer, LayerType};

fn write_wav(path: &std::path::Path, samples: &[f32], rate: u32) {
    use std::io::Write;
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
    for s in samples {
        f.write_all(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
            .unwrap();
    }
}

#[test]
fn test_multitrack_mix_sums_two_wavs() {
    let dir = std::env::temp_dir().join(format!("kagari_mix_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let rate = 48000u32;
    let wav_a = dir.join("a.wav");
    let wav_b = dir.join("b.wav");
    // Track A: constant 0.5, Track B: constant 0.25
    let samples_a: Vec<f32> = vec![0.5; rate as usize];
    let samples_b: Vec<f32> = vec![0.25; rate as usize];
    write_wav(&wav_a, &samples_a, rate);
    write_wav(&wav_b, &samples_b, rate);

    let mut comp = Composition::new("c".into(), "Mix".into(), 64, 64, 30, 30);
    let mut la = Layer::new(
        "a".into(),
        "TrackA".into(),
        LayerType::Video {
            source: "a".into(),
            frames_dir: "/tmp/na".into(),
            frame_count: 10,
            audio_wav: Some(wav_a.to_string_lossy().to_string()),
            audio_volume: crate::core::property::Animatable::new_constant(0.0),
            speed: 1.0,
        },
        30,
    );
    la.in_frame = 0;
    la.out_frame = 30;
    let mut lb = Layer::new(
        "b".into(),
        "TrackB".into(),
        LayerType::Video {
            source: "b".into(),
            frames_dir: "/tmp/nb".into(),
            frame_count: 10,
            audio_wav: Some(wav_b.to_string_lossy().to_string()),
            audio_volume: crate::core::property::Animatable::new_constant(0.0),
            speed: 1.0,
        },
        30,
    );
    lb.in_frame = 0;
    lb.out_frame = 30;
    comp.layers.push(la);
    comp.layers.push(lb);

    let bypass_dsp = MasterDspParams {
        eq_highpass: 0.0,
        eq_lowpass: 24000.0,
        eq_mid_gain: 0.0,
        eq_mid_freq: 1000.0,
        comp_threshold: 0.0,
        comp_ratio: 1.0,
        comp_attack: 0.1,
        comp_release: 10.0,
        comp_makeup: 0.0,
        ..MasterDspParams::bypass()
    };
    let (mix, meter) = mix_audio_sources_for_frame(&comp, 0, rate, 480, None, &bypass_dsp);
    // Sum of 0.5 + 0.25 at sample 0 ≈ 0.75
    assert!((mix[0] - 0.75).abs() < 0.01, "mix[0] = {}", mix[0]);
    // Meter reflects the combined level
    assert!(meter.peak_db_left > -5.0, "peak {} dB", meter.peak_db_left);
    assert_eq!(meter.track_peaks.len(), 2);
    assert!((meter.track_peaks[0].0 - 0.5).abs() < 0.01);
    assert!((meter.track_peaks[1].0 - 0.25).abs() < 0.01);
    let _ = Animatable::<f32>::new_constant;
    let _ = Keyframe::new(0, 0.0f32, crate::core::keyframe::InterpolationType::Linear);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mixed_wav_uses_composition_fps_for_audio_duration() {
    let dir = std::env::temp_dir().join(format!("kagari_mix_duration_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.wav");
    write_wav(&source, &vec![0.25; 48_000], 48_000);
    let mut comp = Composition::new("c".into(), "Duration".into(), 64, 64, 30, 30);
    comp.layers.push(Layer::new(
        "audio".into(),
        "Audio".into(),
        LayerType::Audio {
            path: source.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(1.0),
        },
        30,
    ));
    let path = mix_composition_to_wav(&comp, 0, 30, 48_000, None, &MasterDspParams::bypass())
        .expect("audio mix should succeed")
        .expect("composition audio should produce a mixed WAV");
    let audio = AudioBuffer::load_wav(&path).expect("mixed WAV must be readable");
    assert_eq!(audio.sample_rate, 48_000);
    assert_eq!(audio.samples.len(), 30 * 1_600 * 2);
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn empty_composition_does_not_emit_a_silent_mix_file() {
    let comp = Composition::new("c".into(), "Empty".into(), 64, 64, 30, 30);
    assert!(
        mix_composition_to_wav(&comp, 0, 30, 48_000, None, &MasterDspParams::bypass())
            .expect("empty mix request is valid")
            .is_none()
    );
}

#[test]
fn concurrent_mixes_receive_distinct_output_paths() {
    let dir = std::env::temp_dir().join(format!("kagari_mix_concurrent_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.wav");
    write_wav(&source, &vec![0.25; 48_000], 48_000);
    let mut comp = Composition::new("c".into(), "Concurrent mix".into(), 64, 64, 30, 2);
    comp.layers.push(Layer::new(
        "audio".into(),
        "Audio".into(),
        LayerType::Audio {
            path: source.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(1.0),
        },
        2,
    ));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let comp = comp.clone();
            std::thread::spawn(move || {
                mix_composition_to_wav(&comp, 0, 2, 48_000, None, &MasterDspParams::bypass())
                    .expect("concurrent mix should succeed")
                    .expect("concurrent mix must produce a WAV")
            })
        })
        .collect();
    let paths: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().expect("mix worker must not panic"))
        .collect();

    assert_ne!(paths[0], paths[1]);
    for path in paths {
        assert!(path.is_file());
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn standalone_audio_layer_is_included_in_mix() {
    let dir = std::env::temp_dir().join(format!("kagari_audio_layer_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav = dir.join("voice.wav");
    write_wav(&wav, &vec![0.4; 48_000], 48_000);

    let mut comp = Composition::new("c".into(), "Audio layer".into(), 64, 64, 30, 30);
    let mut layer = Layer::new(
        "voice".into(),
        "Voice".into(),
        LayerType::Audio {
            path: wav.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(0.0),
        },
        30,
    );
    layer.in_frame = 0;
    layer.out_frame = 30;
    comp.layers.push(layer);

    let (mix, _) =
        mix_audio_sources_for_frame(&comp, 0, 48_000, 1_600, None, &MasterDspParams::bypass());
    assert!((mix[0] - 0.4).abs() < 0.01, "mix[0] = {}", mix[0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn video_audio_follows_positive_playback_speed() {
    let dir = std::env::temp_dir().join(format!("kagari_audio_speed_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav = dir.join("speed.wav");
    let samples: Vec<f32> = (0..1_000).map(|index| index as f32 / 1_000.0).collect();
    write_wav(&wav, &samples, 1_000);

    let mut comp = Composition::new("c".into(), "Audio speed".into(), 64, 64, 10, 10);
    let mut layer = Layer::new(
        "video".into(),
        "Video with audio".into(),
        LayerType::Video {
            source: "video".into(),
            frames_dir: dir.to_string_lossy().into_owned(),
            frame_count: 10,
            audio_wav: Some(wav.to_string_lossy().into_owned()),
            audio_volume: crate::core::property::Animatable::new_constant(0.0),
            speed: 2.0,
        },
        10,
    );
    layer.in_frame = 0;
    layer.out_frame = 10;
    comp.layers.push(layer);

    let (mix, _) =
        mix_audio_sources_for_frame(&comp, 1, 1_000, 1, None, &MasterDspParams::bypass());
    assert!(
        (mix[0] - 0.2).abs() < 0.02,
        "speed-adjusted sample = {}",
        mix[0]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mix_composition_to_wav_normalized_hits_target_lufs_and_peak_ceiling() {
    let dir = std::env::temp_dir().join(format!("kagari_mix_norm_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("quiet_sine.wav");
    let sr = 48_000usize;
    let samples: Vec<f32> = (0..sr)
        .map(|i| 0.02 * (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / (sr as f32)).sin())
        .collect();
    write_wav(&wav, &samples, sr as u32);

    let mut comp = Composition::new("c".into(), "Normalized".into(), 64, 64, 30, 30);
    comp.layers.push(Layer::new(
        "audio".into(),
        "Audio".into(),
        LayerType::Audio {
            path: wav.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(0.0),
        },
        30,
    ));

    let norm = crate::core::audio_engine::LoudnessNormalization {
        target_lufs: -14.0,
        max_true_peak_dbtp: -1.0,
    };
    let exported = crate::core::audio_engine::mix_composition_to_wav_normalized(
        &comp,
        0,
        30,
        48_000,
        None,
        &MasterDspParams::bypass(),
        norm,
        None,
    )
    .expect("normalized mix should succeed")
    .expect("normalized mix must produce a WAV");

    let in_lufs = exported.input_lufs.expect("input LUFS recorded");
    let gain_db = exported.applied_gain_db.expect("applied gain recorded");
    assert!(in_lufs < -20.0, "expected quiet input, got {in_lufs}");
    assert!(
        gain_db > 5.0,
        "expected positive makeup gain, got {gain_db}"
    );

    let out_audio = AudioBuffer::load_wav(&exported.path).expect("normalized WAV readable");
    let out_lufs = crate::core::pro_loudness::measure_integrated_lufs(
        &out_audio.samples,
        out_audio.sample_rate,
        usize::from(out_audio.channels),
    );
    assert!(
        (out_lufs - (-14.0)).abs() < 0.6,
        "expected output near -14.0 LUFS, got {out_lufs}"
    );
    let max_peak = out_audio
        .samples
        .iter()
        .fold(0.0f32, |acc, &s| acc.max(s.abs()));
    let ceiling = 10.0f32.powf(-1.0 / 20.0);
    assert!(
        max_peak <= ceiling + 0.01,
        "peak {max_peak} exceeded ceiling {ceiling}"
    );

    let _ = std::fs::remove_file(&exported.path);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mix_composition_to_wav_with_options_ducks_bgm_under_sidechain() {
    let dir = std::env::temp_dir().join(format!("kagari_mix_duck_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dialogue_wav = dir.join("dialogue.wav");
    let bgm_wav = dir.join("bgm.wav");
    let sr = 48_000usize;
    let dialogue_samples: Vec<f32> = (0..sr)
        .map(|i| {
            if i < sr / 2 {
                0.5 * (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / (sr as f32)).sin()
            } else {
                0.0
            }
        })
        .collect();
    let bgm_samples: Vec<f32> = (0..sr)
        .map(|i| 0.4 * (2.0 * std::f32::consts::PI * 220.0 * (i as f32) / (sr as f32)).sin())
        .collect();
    write_wav(&dialogue_wav, &dialogue_samples, sr as u32);
    write_wav(&bgm_wav, &bgm_samples, sr as u32);

    let mut comp = Composition::new("c".into(), "Ducking".into(), 64, 64, 30, 30);
    comp.layers.push(Layer::new(
        "dlg".into(),
        "Dialogue".into(),
        LayerType::Audio {
            path: dialogue_wav.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(0.0),
        },
        30,
    ));
    comp.layers.push(Layer::new(
        "bgm".into(),
        "BGM".into(),
        LayerType::Audio {
            path: bgm_wav.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(0.0),
        },
        30,
    ));

    let raw_path = mix_composition_to_wav(&comp, 0, 30, 48_000, None, &MasterDspParams::bypass())
        .expect("raw mix should succeed")
        .expect("raw mix must produce a WAV");
    let duck = crate::core::audio_engine::AutoDuckingConfig {
        sidechain_layer: "Dialogue".to_string(),
        threshold_db: -24.0,
        reduction_db: 12.0,
        attack_ms: 5.0,
        release_ms: 20.0,
    };
    let ducked = crate::core::audio_engine::mix_composition_to_wav_with_options(
        &comp,
        0,
        30,
        48_000,
        None,
        &MasterDspParams::bypass(),
        None,
        Some(&duck),
        None,
    )
    .expect("ducked mix should succeed")
    .expect("ducked mix must produce a WAV");

    let raw_audio = AudioBuffer::load_wav(&raw_path).expect("raw WAV readable");
    let ducked_audio = AudioBuffer::load_wav(&ducked.path).expect("ducked WAV readable");
    let rms = |slice: &[f32]| -> f32 {
        (slice.iter().map(|&s| s * s).sum::<f32>() / slice.len().max(1) as f32).sqrt()
    };

    // Stereo samples: 48_000 * 2 = 96_000. First half steady state: 8_000..40_000; tail: 64_000..96_000.
    let raw_first = rms(&raw_audio.samples[8_000..40_000]);
    let ducked_first = rms(&ducked_audio.samples[8_000..40_000]);
    let raw_tail = rms(&raw_audio.samples[64_000..96_000]);
    let ducked_tail = rms(&ducked_audio.samples[64_000..96_000]);

    assert!(
        ducked_first < raw_first * 0.9,
        "expected ducked first half ({ducked_first}) < raw ({raw_first})"
    );
    assert!(
        (ducked_tail - raw_tail).abs() < 0.02,
        "expected released tail ({ducked_tail}) to recover near raw ({raw_tail})"
    );

    let _ = std::fs::remove_file(&raw_path);
    let _ = std::fs::remove_file(&ducked.path);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn trimmed_audio_preserves_source_samples_when_moved_in_either_direction() {
    let path = std::env::temp_dir().join(format!("kagari-trim-{}.wav", std::process::id()));
    let samples = (0..48_000)
        .map(|i| (i / 1600) as f32 / 32.)
        .collect::<Vec<_>>();
    write_wav(&path, &samples, 48_000);
    let mut comp = Composition::new("c".into(), "Trim".into(), 64, 64, 30, 60);
    let mut layer = Layer::new(
        "audio".into(),
        "Audio".into(),
        LayerType::Audio {
            path: path.to_string_lossy().into_owned(),
            volume: Animatable::new_constant(0.0),
        },
        30,
    );
    layer.in_frame = 4;
    comp.layers.push(layer);
    let mix = |c: &Composition, frame| {
        mix_audio_sources_for_frame(c, frame, 48_000, 480, None, &MasterDspParams::bypass()).0
    };
    let original = mix(&comp, 12);
    assert!(original[0] > 0.2);
    comp.trim_work_area(10, 40);
    assert_eq!(mix(&comp, 2), original);
    for start in [8, 3, 0] {
        comp.layers[0].move_timeline_range(start, start + 20);
        let moved = mix(&comp, start + 2);
        assert!(
            (moved[0] - original[0]).abs() < 0.001,
            "start={start}, sample={}",
            moved[0]
        );
        assert_eq!(moved, original);
    }
    std::fs::remove_file(path).unwrap();
}
