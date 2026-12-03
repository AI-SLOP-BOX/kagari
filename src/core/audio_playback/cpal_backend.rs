//! Optional CPAL real-time audio device output stream.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, Stream, StreamConfig};

use super::ring::{AudioClockState, AudioConsumer};

pub struct CpalOutputHandle {
    _stream: Stream,
}

pub fn open_default_output(
    consumer: AudioConsumer,
    clock: Arc<AudioClockState>,
) -> Result<Option<CpalOutputHandle>, String> {
    if std::env::var_os("KAGARI_DISABLE_AUDIO_OUTPUT").is_some() {
        return Ok(None);
    }

    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return Ok(None);
    };
    let device_name = device.name().unwrap_or_else(|_| "Default Audio".to_owned());

    let default_cfg = device
        .default_output_config()
        .map_err(|err| format!("failed to query default audio config: {err}"))?;

    let mut chosen_rate = default_cfg.sample_rate().0.clamp(22_050, 96_000);
    let sample_format = default_cfg.sample_format();
    let channels = default_cfg.channels().max(1);

    if let Ok(ranges) = device.supported_output_configs() {
        for range in ranges {
            if range.channels() == channels && range.sample_format() == sample_format {
                let min_r = range.min_sample_rate().0;
                let max_r = range.max_sample_rate().0;
                if (min_r..=max_r).contains(&48_000) {
                    chosen_rate = 48_000;
                    break;
                }
                if (min_r..=max_r).contains(&44_100) {
                    chosen_rate = 44_100;
                    break;
                }
                chosen_rate = chosen_rate.clamp(min_r, max_r);
                break;
            }
        }
    }

    let config = StreamConfig {
        channels,
        sample_rate: cpal::SampleRate(chosen_rate),
        buffer_size: BufferSize::Default,
    };
    clock.sample_rate.store(chosen_rate, Ordering::Relaxed);

    let err_clock = Arc::clone(&clock);
    let err_fn = move |err: cpal::StreamError| {
        log::warn!("kagari audio output stream error: {err}");
        err_clock.hardware_active.store(false, Ordering::Relaxed);
    };

    let ch_usize = usize::from(channels);
    let consumer_cell = Mutex::new(consumer);
    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                if let Ok(mut guard) = consumer_cell.try_lock() {
                    guard.render_interleaved_f32(data, ch_usize, true);
                } else {
                    data.fill(0.0);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                render_converted_i16(&consumer_cell, data, ch_usize);
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                render_converted_u16(&consumer_cell, data, ch_usize);
            },
            err_fn,
            None,
        ),
        other => {
            return Err(format!("unsupported sample format: {other:?}"));
        }
    }
    .map_err(|err| format!("failed to build cpal output stream: {err}"))?;

    stream
        .play()
        .map_err(|err| format!("failed to start cpal output stream: {err}"))?;
    clock.hardware_active.store(true, Ordering::Relaxed);
    log::info!(
        "kagari audio output stream active: {} ({} Hz, {} ch)",
        device_name,
        chosen_rate,
        channels
    );

    Ok(Some(CpalOutputHandle { _stream: stream }))
}

fn render_converted_i16(consumer_cell: &Mutex<AudioConsumer>, data: &mut [i16], channels: usize) {
    let Ok(mut guard) = consumer_cell.try_lock() else {
        data.fill(0);
        return;
    };
    let max_samples = 512 - (512 % channels);
    let mut scratch = [0.0_f32; 512];
    for chunk in data.chunks_mut(max_samples.max(channels)) {
        let len = chunk.len();
        guard.render_interleaved_f32(&mut scratch[..len], channels, true);
        for (dst, &src) in chunk.iter_mut().zip(&scratch[..len]) {
            *dst = (src.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        }
    }
}

fn render_converted_u16(consumer_cell: &Mutex<AudioConsumer>, data: &mut [u16], channels: usize) {
    let Ok(mut guard) = consumer_cell.try_lock() else {
        data.fill(u16::MAX / 2);
        return;
    };
    let max_samples = 512 - (512 % channels);
    let mut scratch = [0.0_f32; 512];
    for chunk in data.chunks_mut(max_samples.max(channels)) {
        let len = chunk.len();
        guard.render_interleaved_f32(&mut scratch[..len], channels, true);
        for (dst, &src) in chunk.iter_mut().zip(&scratch[..len]) {
            *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * f32::from(u16::MAX)) as u16;
        }
    }
}
