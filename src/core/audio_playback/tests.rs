use super::*;
use crate::core::property::Animatable;
use crate::core::timeline::{Composition, Layer, LayerType};
use std::io::Write;
use std::time::{Duration, Instant};

fn write_stereo_tone_wav(
    path: &std::path::Path,
    sample_rate: u32,
    duration_secs: f32,
    freq_hz: f32,
) {
    let frames = (sample_rate as f32 * duration_secs) as usize;
    let data_bytes = (frames * 2 * 2) as u32;
    let mut file = std::fs::File::create(path).expect("create test wav");
    file.write_all(b"RIFF").unwrap();
    file.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    file.write_all(b"WAVE").unwrap();
    file.write_all(b"fmt ").unwrap();
    file.write_all(&16u32.to_le_bytes()).unwrap();
    file.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
    file.write_all(&2u16.to_le_bytes()).unwrap(); // stereo
    file.write_all(&sample_rate.to_le_bytes()).unwrap();
    file.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
    file.write_all(&4u16.to_le_bytes()).unwrap();
    file.write_all(&16u16.to_le_bytes()).unwrap();
    file.write_all(b"data").unwrap();
    file.write_all(&data_bytes.to_le_bytes()).unwrap();
    for i in 0..frames {
        let s = (std::f32::consts::TAU * freq_hz * (i as f32 / sample_rate as f32)).sin() * 0.5;
        let sample_i16 = (s * 32_767.0) as i16;
        let bytes = sample_i16.to_le_bytes();
        file.write_all(&bytes).unwrap();
        file.write_all(&bytes).unwrap();
    }
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

#[test]
fn spsc_ring_wraparound_and_flush_are_lossless() {
    let ring = SpscAudioRing::new(1024);
    assert_eq!(ring.capacity(), 1024);

    let first: Vec<f32> = (0..700).map(|i| i as f32 * 0.001).collect();
    assert_eq!(ring.push_slice(&first), 700);
    let mut dst = vec![0.0_f32; 500];
    assert_eq!(ring.pop_into(&mut dst), 500);
    assert!((dst[499] - 0.499).abs() < 1e-6);

    // Push past wraparound boundary
    let second: Vec<f32> = (0..600).map(|i| (i + 1) as f32 * 0.001).collect();
    assert_eq!(ring.push_slice(&second), 600);
    assert_eq!(ring.available_read(), 800);

    // Flush old content, then push fresh payload without losing post-flush data
    ring.request_flush();
    assert_eq!(ring.push_slice(&[0.75, -0.75]), 2);
    assert!(ring.apply_pending_flush());
    let mut fresh = [0.0_f32; 4];
    assert_eq!(ring.pop_into(&mut fresh), 2);
    assert_eq!(&fresh[..2], &[0.75, -0.75]);
}

#[test]
fn producer_streams_real_wav_audio_with_gain_and_loop() {
    let dir = std::env::temp_dir().join(format!("kagari_audio_playback_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("tone.wav");
    write_stereo_tone_wav(&wav_path, 48_000, 1.0, 440.0);

    let mut comp = Composition::new("comp_a".into(), "AudioComp".into(), 640, 360, 30, 15);
    let mut layer = Layer::new(
        "aud1".into(),
        "Tone".into(),
        LayerType::Audio {
            path: wav_path.to_string_lossy().to_string(),
            volume: Animatable::new_constant(0.0),
        },
        15,
    );
    layer.in_frame = 0;
    layer.out_frame = 15;
    comp.layers.push(layer);

    let engine = AudioPlaybackEngine::new_headless(48_000);
    assert_eq!(engine.backend_name(), "headless");
    engine.start(AudioTransportSpec {
        composition: comp,
        start_frame: 0,
        playback_range: None,
        loop_playback: true,
        gain: 1.0,
        mixer: vec![MixerChannel::default()],
    });

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut streamed = Vec::new();
    while Instant::now() < deadline {
        let chunk = engine.pull_for_test(1024);
        if rms(&chunk) > 0.02 {
            streamed = chunk;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        rms(&streamed) > 0.02,
        "expected audible streamed PCM from WAV layer, got rms {}",
        rms(&streamed)
    );
    let (pl, pr) = engine.live_peaks();
    assert!(pl > 0.05 && pr > 0.05);

    engine.set_gain(0.0);
    for _ in 0..20 {
        let _ = engine.pull_for_test(256);
    }
    let muted = engine.pull_for_test(512);
    assert!(rms(&muted) < 1e-3, "gain=0.0 must mute smoothly");

    engine.stop();
    let stopped = engine.pull_for_test(512);
    assert!(rms(&stopped) < 1e-4, "stop() must silence audio output");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scrub_frame_emits_hann_windowed_burst() {
    let dir = std::env::temp_dir().join(format!("kagari_audio_scrub_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("scrub.wav");
    write_stereo_tone_wav(&wav_path, 48_000, 1.0, 440.0);

    let mut comp = Composition::new("comp_s".into(), "ScrubComp".into(), 640, 360, 30, 30);
    let mut layer = Layer::new(
        "aud_s".into(),
        "ScrubTone".into(),
        LayerType::Audio {
            path: wav_path.to_string_lossy().to_string(),
            volume: Animatable::new_constant(0.0),
        },
        30,
    );
    layer.in_frame = 0;
    layer.out_frame = 30;
    comp.layers.push(layer);

    let engine = AudioPlaybackEngine::new_headless(48_000);
    engine.scrub_frame(comp, 5, 1.0, vec![MixerChannel::default()]);

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut burst = Vec::new();
    while Instant::now() < deadline {
        let chunk = engine.pull_for_test(2880);
        if rms(&chunk) > 0.02 {
            burst = chunk;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(rms(&burst) > 0.02, "expected non-empty scrub burst");
    assert!(
        burst[0].abs() < 1e-3,
        "Hann window start must taper to zero"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
