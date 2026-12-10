//! Lock-free SPSC ring buffer and real-time audio clock/consumer state (no `unsafe`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// Single-producer single-consumer lock-free ring buffer storing interleaved `f32` audio samples.
pub struct SpscAudioRing {
    buffer: Box<[AtomicU32]>,
    mask: usize,
    read_pos: AtomicUsize,
    write_pos: AtomicUsize,
    flush_pending: AtomicBool,
    flush_target: AtomicUsize,
}

impl SpscAudioRing {
    /// Creates a ring buffer whose capacity (in `f32` samples) is rounded up to a power of two.
    pub fn new(min_samples: usize) -> Self {
        let cap = min_samples.max(1024).next_power_of_two();
        let mut vec = Vec::with_capacity(cap);
        for _ in 0..cap {
            vec.push(AtomicU32::new(0));
        }
        Self {
            buffer: vec.into_boxed_slice(),
            mask: cap - 1,
            read_pos: AtomicUsize::new(0),
            write_pos: AtomicUsize::new(0),
            flush_pending: AtomicBool::new(false),
            flush_target: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    pub fn available_read(&self) -> usize {
        let write = self.write_pos.load(Ordering::Acquire);
        let read = self.read_pos.load(Ordering::Acquire);
        write.wrapping_sub(read)
    }

    pub fn available_write(&self) -> usize {
        self.capacity().saturating_sub(self.available_read())
    }

    /// Discards all previously written samples before the current write cursor without blocking.
    pub fn request_flush(&self) {
        let write = self.write_pos.load(Ordering::Relaxed);
        self.flush_target.store(write, Ordering::Release);
        self.flush_pending.store(true, Ordering::Release);
    }

    /// Producer-only: pushes as many interleaved samples as currently fit; returns count pushed.
    pub fn push_slice(&self, samples: &[f32]) -> usize {
        let write = self.write_pos.load(Ordering::Relaxed);
        let read = self.read_pos.load(Ordering::Acquire);
        let free = self.capacity().saturating_sub(write.wrapping_sub(read));
        let count = samples.len().min(free);
        for (idx, &sample) in samples.iter().take(count).enumerate() {
            let slot = write.wrapping_add(idx) & self.mask;
            self.buffer[slot].store(sample.to_bits(), Ordering::Relaxed);
        }
        self.write_pos
            .store(write.wrapping_add(count), Ordering::Release);
        count
    }

    /// Consumer-only: applies any pending producer flush cleanly, preserving post-flush writes.
    pub fn apply_pending_flush(&self) -> bool {
        if !self.flush_pending.swap(false, Ordering::AcqRel) {
            return false;
        }
        let target = self.flush_target.load(Ordering::Acquire);
        let read = self.read_pos.load(Ordering::Relaxed);
        let write = self.write_pos.load(Ordering::Acquire);
        if target != read && target.wrapping_sub(read) <= write.wrapping_sub(read) {
            self.read_pos.store(target, Ordering::Release);
            true
        } else {
            false
        }
    }

    /// Consumer-only: pops up to `dst.len()` samples into `dst`; returns count read.
    pub fn pop_into(&self, dst: &mut [f32]) -> usize {
        let read = self.read_pos.load(Ordering::Relaxed);
        let write = self.write_pos.load(Ordering::Acquire);
        let avail = write.wrapping_sub(read);
        let count = dst.len().min(avail);
        for (idx, out) in dst.iter_mut().take(count).enumerate() {
            let slot = read.wrapping_add(idx) & self.mask;
            *out = f32::from_bits(self.buffer[slot].load(Ordering::Relaxed));
        }
        self.read_pos
            .store(read.wrapping_add(count), Ordering::Release);
        count
    }
}

/// Lock-free telemetry and master transport state shared with the audio thread.
pub struct AudioClockState {
    pub sample_rate: AtomicU32,
    pub playing: AtomicBool,
    pub hardware_active: AtomicBool,
    pub played_frames: AtomicU64,
    pub target_gain_bits: AtomicU32,
    pub underrun_count: AtomicU64,
    pub peak_l_bits: AtomicU32,
    pub peak_r_bits: AtomicU32,
}

impl AudioClockState {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: AtomicU32::new(sample_rate.max(8_000)),
            playing: AtomicBool::new(false),
            hardware_active: AtomicBool::new(false),
            played_frames: AtomicU64::new(0),
            target_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
            underrun_count: AtomicU64::new(0),
            peak_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            peak_r_bits: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    pub fn target_gain(&self) -> f32 {
        let g = f32::from_bits(self.target_gain_bits.load(Ordering::Relaxed));
        if g.is_finite() {
            g.clamp(0.0, 2.0)
        } else {
            1.0
        }
    }

    pub fn set_target_gain(&self, gain: f32) {
        let g = if gain.is_finite() {
            gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.target_gain_bits.store(g.to_bits(), Ordering::Relaxed);
    }
}

/// Real-time safe stereo consumer invoked directly by the OS audio callback (or tests).
pub struct AudioConsumer {
    ring: Arc<SpscAudioRing>,
    clock: Arc<AudioClockState>,
    current_gain: f32,
    last_l: f32,
    last_r: f32,
    fade_out_remaining: usize,
}

impl AudioConsumer {
    pub fn new(ring: Arc<SpscAudioRing>, clock: Arc<AudioClockState>) -> Self {
        Self {
            ring,
            clock,
            current_gain: 1.0,
            last_l: 0.0,
            last_r: 0.0,
            fade_out_remaining: 0,
        }
    }

    /// Renders `out.len() / channels` frames into interleaved `f32` output with zero allocations.
    pub fn render_interleaved_f32(
        &mut self,
        out: &mut [f32],
        channels: usize,
        advance_clock: bool,
    ) {
        let channels = channels.max(1);
        let total_frames = out.len() / channels;
        if self.ring.apply_pending_flush() {
            self.fade_out_remaining = 64;
        }
        let target_gain = self.clock.target_gain();
        let is_playing = self.clock.playing.load(Ordering::Relaxed);
        let gain_step = 0.015_f32;
        let mut max_l = 0.0_f32;
        let mut max_r = 0.0_f32;
        let mut popped_frames = 0u64;
        let mut underrun = false;

        for frame_idx in 0..total_frames {
            self.current_gain += (target_gain - self.current_gain) * gain_step;
            let mut lr = [0.0_f32; 2];
            let got = self.ring.pop_into(&mut lr);
            let (l, r) = if got == 2 {
                popped_frames += 1;
                let s_l = (lr[0] * self.current_gain).clamp(-1.0, 1.0);
                let s_r = (lr[1] * self.current_gain).clamp(-1.0, 1.0);
                self.last_l = s_l;
                self.last_r = s_r;
                self.fade_out_remaining = 0;
                (s_l, s_r)
            } else {
                if is_playing {
                    underrun = true;
                }
                if self.fade_out_remaining > 0 {
                    let frac = self.fade_out_remaining as f32 / 64.0;
                    self.fade_out_remaining -= 1;
                    (self.last_l * frac, self.last_r * frac)
                } else {
                    self.last_l = 0.0;
                    self.last_r = 0.0;
                    (0.0, 0.0)
                }
            };

            max_l = max_l.max(l.abs());
            max_r = max_r.max(r.abs());

            let base = frame_idx * channels;
            match channels {
                1 => out[base] = (l + r) * 0.5,
                _ => {
                    out[base] = l;
                    out[base + 1] = r;
                    for extra in 2..channels {
                        out[base + extra] = 0.0;
                    }
                }
            }
        }

        if underrun {
            self.clock.underrun_count.fetch_add(1, Ordering::Relaxed);
        }
        if advance_clock && is_playing && popped_frames > 0 {
            self.clock
                .played_frames
                .fetch_add(popped_frames, Ordering::Relaxed);
        }
        self.clock
            .peak_l_bits
            .store(max_l.to_bits(), Ordering::Relaxed);
        self.clock
            .peak_r_bits
            .store(max_r.to_bits(), Ordering::Relaxed);
    }
}
