//! Real-time audio output & A/V clock bridge layered over [`crate::core::audio_engine`].

use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::core::audio_engine::{
    mix_audio_sources_for_frame_with_state, MasterDspParams, MasterDspState,
};
use crate::core::audio_types::MixerChannel;
use crate::core::timeline::Composition;

#[cfg(feature = "audio-output")]
#[path = "audio_playback/cpal_backend.rs"]
mod cpal_backend;
#[path = "audio_playback/ring.rs"]
pub mod ring;

pub use ring::{AudioClockState, AudioConsumer, SpscAudioRing};

#[derive(Debug, Clone)]
pub struct AudioTransportSpec {
    pub composition: Composition,
    pub start_frame: u32,
    pub playback_range: Option<(u32, u32)>,
    pub loop_playback: bool,
    pub gain: f32,
    pub mixer: Vec<MixerChannel>,
}

enum AudioCommand {
    Start(Box<AudioTransportSpec>),
    Stop,
    Scrub {
        composition: Box<Composition>,
        frame: u32,
        gain: f32,
        mixer: Vec<MixerChannel>,
    },
    Shutdown,
}

/// Asynchronous multi-track audio producer paired with a lock-free real-time output stream.
pub struct AudioPlaybackEngine {
    tx: Sender<AudioCommand>,
    ring: Arc<SpscAudioRing>,
    clock: Arc<AudioClockState>,
    backend_name: &'static str,
    #[cfg(feature = "audio-output")]
    _output_handle: Option<cpal_backend::CpalOutputHandle>,
    test_consumer: Option<Mutex<AudioConsumer>>,
    worker: Option<JoinHandle<()>>,
}

impl AudioPlaybackEngine {
    /// Opens the system default audio device (when compiled with `audio-output`), or falls back
    /// cleanly to silent headless operation when running without audio hardware.
    pub fn new() -> Self {
        Self::create(true, 48_000)
    }

    /// Creates a deterministic headless engine without opening OS audio hardware (ideal for tests).
    pub fn new_headless(sample_rate: u32) -> Self {
        Self::create(false, sample_rate.max(8_000))
    }

    fn create(try_hardware: bool, default_rate: u32) -> Self {
        // ~1.3s capacity at 48 kHz stereo -> next power of two is 131_072 f32 samples.
        let ring = Arc::new(SpscAudioRing::new(128 * 1024));
        let clock = Arc::new(AudioClockState::new(default_rate));

        #[cfg(feature = "audio-output")]
        let (output_handle, test_consumer, backend_name) = if try_hardware {
            let consumer = AudioConsumer::new(Arc::clone(&ring), Arc::clone(&clock));
            match cpal_backend::open_default_output(consumer, Arc::clone(&clock)) {
                Ok(Some(handle)) => (Some(handle), None, "cpal"),
                Ok(None) => (
                    None,
                    Some(Mutex::new(AudioConsumer::new(
                        Arc::clone(&ring),
                        Arc::clone(&clock),
                    ))),
                    "headless",
                ),
                Err(err) => {
                    log::warn!("kagari audio output unavailable, continuing headless: {err}");
                    (
                        None,
                        Some(Mutex::new(AudioConsumer::new(
                            Arc::clone(&ring),
                            Arc::clone(&clock),
                        ))),
                        "headless",
                    )
                }
            }
        } else {
            (
                None,
                Some(Mutex::new(AudioConsumer::new(
                    Arc::clone(&ring),
                    Arc::clone(&clock),
                ))),
                "headless",
            )
        };

        #[cfg(not(feature = "audio-output"))]
        let (test_consumer, backend_name) = {
            let _ = try_hardware;
            (
                Some(Mutex::new(AudioConsumer::new(
                    Arc::clone(&ring),
                    Arc::clone(&clock),
                ))),
                "headless",
            )
        };

        let (tx, rx) = mpsc::channel();
        let worker_ring = Arc::clone(&ring);
        let worker_clock = Arc::clone(&clock);
        let worker = std::thread::Builder::new()
            .name("kagari-audio-producer".to_owned())
            .spawn(move || producer_loop(rx, worker_ring, worker_clock))
            .ok();

        Self {
            tx,
            ring,
            clock,
            backend_name,
            #[cfg(feature = "audio-output")]
            _output_handle: output_handle,
            test_consumer,
            worker,
        }
    }

    pub fn start(&self, spec: AudioTransportSpec) {
        self.clock.playing.store(false, Ordering::Relaxed);
        self.clock.set_target_gain(spec.gain);
        self.clock.played_frames.store(0, Ordering::Relaxed);
        self.ring.request_flush();
        let _ = self.tx.send(AudioCommand::Start(Box::new(spec)));
    }

    pub fn stop(&self) {
        self.clock.playing.store(false, Ordering::Relaxed);
        self.ring.request_flush();
        let _ = self.tx.send(AudioCommand::Stop);
    }

    pub fn scrub_frame(
        &self,
        composition: Composition,
        frame: u32,
        gain: f32,
        mixer: Vec<MixerChannel>,
    ) {
        self.clock.playing.store(false, Ordering::Relaxed);
        self.clock.set_target_gain(gain);
        let _ = self.tx.send(AudioCommand::Scrub {
            composition: Box::new(composition),
            frame,
            gain,
            mixer,
        });
    }

    pub fn set_gain(&self, gain: f32) {
        self.clock.set_target_gain(gain);
    }

    /// Returns sample-accurate elapsed playback time in seconds when real audio hardware is active.
    pub fn playback_elapsed_secs(&self) -> Option<f64> {
        if !self.clock.playing.load(Ordering::Relaxed)
            || !self.clock.hardware_active.load(Ordering::Relaxed)
        {
            return None;
        }
        let frames = self.clock.played_frames.load(Ordering::Relaxed);
        if frames == 0 {
            return None;
        }
        let rate = self.clock.sample_rate.load(Ordering::Relaxed).max(1);
        Some(frames as f64 / f64::from(rate))
    }

    pub fn is_playing(&self) -> bool {
        self.clock.playing.load(Ordering::Relaxed)
    }

    pub fn hardware_active(&self) -> bool {
        self.clock.hardware_active.load(Ordering::Relaxed)
    }

    pub fn sample_rate(&self) -> u32 {
        self.clock.sample_rate.load(Ordering::Relaxed)
    }

    pub fn live_peaks(&self) -> (f32, f32) {
        (
            f32::from_bits(self.clock.peak_l_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.clock.peak_r_bits.load(Ordering::Relaxed)),
        )
    }

    pub fn underrun_count(&self) -> u64 {
        self.clock.underrun_count.load(Ordering::Relaxed)
    }

    pub fn backend_name(&self) -> &'static str {
        self.backend_name
    }

    /// Pulls `frames` interleaved stereo samples through the real-time consumer in headless mode.
    pub fn pull_for_test(&self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0_f32; frames * 2];
        if let Some(cell) = &self.test_consumer {
            if let Ok(mut consumer) = cell.lock() {
                consumer.render_interleaved_f32(&mut out, 2, true);
            }
        }
        out
    }
}

impl Default for AudioPlaybackEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AudioPlaybackEngine {
    fn drop(&mut self) {
        self.stop();
        let _ = self.tx.send(AudioCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct ProducerPlayback {
    spec: AudioTransportSpec,
    cursor_frame: u32,
    sample_residual: f64,
    dsp_state: MasterDspState,
    finished: bool,
}

fn producer_loop(
    rx: mpsc::Receiver<AudioCommand>,
    ring: Arc<SpscAudioRing>,
    clock: Arc<AudioClockState>,
) {
    let mut active: Option<ProducerPlayback> = None;
    let dsp = MasterDspParams::default();

    loop {
        let msg = if active.is_some() {
            match rx.recv_timeout(Duration::from_millis(8)) {
                Ok(cmd) => Some(cmd),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        };

        if let Some(cmd) = msg {
            match cmd {
                AudioCommand::Shutdown => break,
                AudioCommand::Stop => {
                    active = None;
                    clock.playing.store(false, Ordering::Relaxed);
                    ring.request_flush();
                }
                AudioCommand::Start(spec) => {
                    let duration = spec.composition.duration_frames.max(1);
                    let start_frame = spec.start_frame.min(duration.saturating_sub(1));
                    clock.set_target_gain(spec.gain);
                    clock.played_frames.store(0, Ordering::Relaxed);
                    ring.request_flush();
                    let mut state = ProducerPlayback {
                        spec: *spec,
                        cursor_frame: start_frame,
                        sample_residual: 0.0,
                        dsp_state: MasterDspState::default(),
                        finished: false,
                    };
                    fill_ring_window(&mut state, &ring, &clock, &dsp);
                    clock.playing.store(true, Ordering::Relaxed);
                    active = Some(state);
                }
                AudioCommand::Scrub {
                    composition,
                    frame,
                    gain,
                    mixer,
                } => {
                    active = None;
                    clock.playing.store(false, Ordering::Relaxed);
                    clock.set_target_gain(gain);
                    let sample_rate = clock.sample_rate.load(Ordering::Relaxed).max(8_000);
                    let burst_frames = ((sample_rate as usize) * 60 / 1000).clamp(512, 4096);
                    let target_frame = frame.min(composition.duration_frames.saturating_sub(1));
                    let mut scrub_state = MasterDspState::default();
                    let (mut pcm, _) = mix_audio_sources_for_frame_with_state(
                        &composition,
                        target_frame,
                        sample_rate,
                        burst_frames,
                        Some(&mixer),
                        &dsp,
                        &mut scrub_state,
                    );
                    apply_hann_window(&mut pcm);
                    ring.request_flush();
                    let _ = ring.push_slice(&pcm);
                }
            }
        }

        if let Some(state) = active.as_mut() {
            fill_ring_window(state, &ring, &clock, &dsp);
            if state.finished && ring.available_read() == 0 {
                active = None;
                clock.playing.store(false, Ordering::Relaxed);
            }
        }
    }
}

fn fill_ring_window(
    state: &mut ProducerPlayback,
    ring: &SpscAudioRing,
    clock: &AudioClockState,
    dsp: &MasterDspParams,
) {
    if state.finished {
        return;
    }
    let sample_rate = clock.sample_rate.load(Ordering::Relaxed).max(8_000);
    // Maintain ~180 ms of buffered stereo PCM (~2 * 0.18 * sample_rate floats).
    let target_buffered_samples = ((sample_rate as usize) * 18 / 100).clamp(4096, 32_768) * 2;
    let fps = state.spec.composition.fps.max(1);
    let exact_per_frame = f64::from(sample_rate) / f64::from(fps);

    while ring.available_read() < target_buffered_samples && !state.finished {
        let wanted_f = state.sample_residual + exact_per_frame;
        let frame_samples = (wanted_f.floor() as usize).max(1);
        let needed_floats = frame_samples * 2;
        if ring.available_write() < needed_floats {
            break;
        }
        state.sample_residual = wanted_f - frame_samples as f64;

        let (pcm, _) = mix_audio_sources_for_frame_with_state(
            &state.spec.composition,
            state.cursor_frame,
            sample_rate,
            frame_samples,
            Some(&state.spec.mixer),
            dsp,
            &mut state.dsp_state,
        );
        let pushed = ring.push_slice(&pcm);
        if pushed < pcm.len() {
            break;
        }
        advance_cursor(state);
    }
}

fn advance_cursor(state: &mut ProducerPlayback) {
    let frame_count = state.spec.composition.duration_frames.max(1);
    let last = frame_count.saturating_sub(1);
    if state.spec.loop_playback {
        if let Some((start, end)) = state.spec.playback_range {
            let start = start.min(last);
            let end = end.min(last).max(start);
            if state.cursor_frame >= end {
                state.cursor_frame = start;
            } else {
                state.cursor_frame += 1;
            }
        } else if state.cursor_frame >= last {
            state.cursor_frame = 0;
        } else {
            state.cursor_frame += 1;
        }
    } else if state.cursor_frame >= last {
        state.finished = true;
    } else {
        state.cursor_frame += 1;
    }
}

fn apply_hann_window(stereo_pcm: &mut [f32]) {
    let frames = stereo_pcm.len() / 2;
    if frames <= 1 {
        return;
    }
    let denom = (frames - 1) as f32;
    for i in 0..frames {
        let w = 0.5 * (1.0 - (std::f32::consts::TAU * (i as f32) / denom).cos());
        stereo_pcm[i * 2] *= w;
        stereo_pcm[i * 2 + 1] *= w;
    }
}

#[cfg(test)]
#[path = "audio_playback/tests.rs"]
mod tests;
