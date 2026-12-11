use super::*;

/// Optional EBU R128 / ITU-R BS.1770-4 loudness normalization target for WAV export.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessNormalization {
    pub target_lufs: f32,
    pub max_true_peak_dbtp: f32,
}

/// Optional sidechain BGM auto-ducking configuration for WAV export.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoDuckingConfig {
    pub sidechain_layer: String,
    pub threshold_db: f32,
    pub reduction_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

impl Default for AutoDuckingConfig {
    fn default() -> Self {
        Self {
            sidechain_layer: String::new(),
            threshold_db: -24.0,
            reduction_db: 10.0,
            attack_ms: 15.0,
            release_ms: 250.0,
        }
    }
}

/// Metadata returned when mixing a composition to a temporary WAV file.
#[derive(Debug, Clone, PartialEq)]
pub struct WavExportResult {
    pub path: std::path::PathBuf,
    pub input_lufs: Option<f32>,
    pub applied_gain_db: Option<f32>,
}

/// Mix all audio sources in the composition for the given frame range and write
/// to a temporary WAV file. Returns the path to the mixed WAV.
pub fn mix_composition_to_wav(
    comp: &Composition,
    start_frame: u32,
    end_frame: u32,
    sample_rate: u32,
    mixer: Option<&[crate::core::audio_types::MixerChannel]>,
    dsp: &MasterDspParams,
) -> std::io::Result<Option<std::path::PathBuf>> {
    mix_composition_to_wav_inner(
        comp,
        start_frame,
        end_frame,
        sample_rate,
        mixer,
        dsp,
        None,
        None,
        None,
    )
    .map(|opt| opt.map(|res| res.path))
}

/// Mix a composition to a temporary WAV while allowing the caller to cancel
/// between video frames. The temporary file is removed when cancellation is
/// observed.
pub fn mix_composition_to_wav_cancelable(
    comp: &Composition,
    start_frame: u32,
    end_frame: u32,
    sample_rate: u32,
    mixer: Option<&[crate::core::audio_types::MixerChannel]>,
    dsp: &MasterDspParams,
    cancel_flag: &std::sync::atomic::AtomicBool,
) -> std::io::Result<Option<std::path::PathBuf>> {
    mix_composition_to_wav_inner(
        comp,
        start_frame,
        end_frame,
        sample_rate,
        mixer,
        dsp,
        Some(cancel_flag),
        None,
        None,
    )
    .map(|opt| opt.map(|res| res.path))
}

/// Mix all audio sources in the composition and apply EBU R128 loudness
/// normalization + true-peak limiting before writing the temporary WAV file.
#[allow(clippy::too_many_arguments)]
pub fn mix_composition_to_wav_normalized(
    comp: &Composition,
    start_frame: u32,
    end_frame: u32,
    sample_rate: u32,
    mixer: Option<&[crate::core::audio_types::MixerChannel]>,
    dsp: &MasterDspParams,
    loudness: LoudnessNormalization,
    cancel_flag: Option<&std::sync::atomic::AtomicBool>,
) -> std::io::Result<Option<WavExportResult>> {
    mix_composition_to_wav_inner(
        comp,
        start_frame,
        end_frame,
        sample_rate,
        mixer,
        dsp,
        cancel_flag,
        Some(loudness),
        None,
    )
}

/// Mix all audio sources in the composition with optional sidechain BGM
/// auto-ducking and optional EBU R128 loudness normalization.
#[allow(clippy::too_many_arguments)]
pub fn mix_composition_to_wav_with_options(
    comp: &Composition,
    start_frame: u32,
    end_frame: u32,
    sample_rate: u32,
    mixer: Option<&[crate::core::audio_types::MixerChannel]>,
    dsp: &MasterDspParams,
    loudness: Option<LoudnessNormalization>,
    ducking: Option<&AutoDuckingConfig>,
    cancel_flag: Option<&std::sync::atomic::AtomicBool>,
) -> std::io::Result<Option<WavExportResult>> {
    mix_composition_to_wav_inner(
        comp,
        start_frame,
        end_frame,
        sample_rate,
        mixer,
        dsp,
        cancel_flag,
        loudness,
        ducking,
    )
}

fn write_wav_header<W: std::io::Write>(
    writer: &mut W,
    sample_rate: u32,
    byte_rate: u32,
    riff_size: u32,
    data_len: u32,
) -> std::io::Result<()> {
    writer.write_all(b"RIFF")?;
    writer.write_all(&riff_size.to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&2u16.to_le_bytes())?;
    writer.write_all(&sample_rate.to_le_bytes())?;
    writer.write_all(&byte_rate.to_le_bytes())?;
    writer.write_all(&4u16.to_le_bytes())?;
    writer.write_all(&16u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&data_len.to_le_bytes())
}

fn encode_pcm_i16_le(samples: &[f32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(samples.len().saturating_mul(2));
    for &sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
}

#[allow(clippy::too_many_arguments)]
fn mix_frame_checked(
    comp: &Composition,
    frame: u32,
    sample_rate: u32,
    frame_samples: usize,
    mixer: Option<&[crate::core::audio_types::MixerChannel]>,
    dsp: &MasterDspParams,
    dsp_state: &mut MasterDspState,
    has_loaded_source: &mut bool,
) -> std::io::Result<Vec<f32>> {
    let (stereo_buf, meter) = mix_audio_sources_for_frame_with_state(
        comp,
        frame,
        sample_rate,
        frame_samples,
        mixer,
        dsp,
        dsp_state,
    );
    *has_loaded_source |= meter.loaded_sources > 0;
    if !meter.source_errors.is_empty() {
        let details = meter
            .source_errors
            .iter()
            .map(|issue| format!("{} ({}): {}", issue.layer, issue.path, issue.reason))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("audio mix has unreadable source(s): {details}"),
        ));
    }
    Ok(stereo_buf)
}

fn split_sidechain_and_bgm_comps(
    comp: &Composition,
    sidechain_layer: &str,
) -> Result<(Composition, Composition), std::io::Error> {
    let is_sidechain = |layer: &crate::core::timeline::Layer| -> bool {
        layer.id == sidechain_layer || layer.name.eq_ignore_ascii_case(sidechain_layer)
    };
    if !comp.layers.iter().any(is_sidechain) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("auto-ducking sidechain layer '{sidechain_layer}' not found in composition"),
        ));
    }
    let mut sidechain_comp = comp.clone();
    let mut bgm_comp = comp.clone();
    for layer in &mut sidechain_comp.layers {
        if !is_sidechain(layer) {
            layer.audio_muted = true;
        }
    }
    for layer in &mut bgm_comp.layers {
        if is_sidechain(layer) {
            layer.audio_muted = true;
        }
    }
    Ok((sidechain_comp, bgm_comp))
}

#[allow(clippy::too_many_arguments)]
fn mix_composition_to_wav_inner(
    comp: &Composition,
    start_frame: u32,
    end_frame: u32,
    sample_rate: u32,
    mixer: Option<&[crate::core::audio_types::MixerChannel]>,
    dsp: &MasterDspParams,
    cancel_flag: Option<&std::sync::atomic::AtomicBool>,
    loudness: Option<LoudnessNormalization>,
    ducking: Option<&AutoDuckingConfig>,
) -> std::io::Result<Option<WavExportResult>> {
    use std::io::{BufWriter, Error, ErrorKind, Write};

    if let Some(norm) = loudness {
        if !norm.target_lufs.is_finite() || !norm.max_true_peak_dbtp.is_finite() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "loudness normalization parameters must be finite",
            ));
        }
    }
    let split_ducking = if let Some(duck) = ducking {
        if !duck.threshold_db.is_finite()
            || !duck.reduction_db.is_finite()
            || !duck.attack_ms.is_finite()
            || !duck.release_ms.is_finite()
            || duck.attack_ms <= 0.0
            || duck.release_ms <= 0.0
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "auto-ducking parameters must be finite with positive attack/release",
            ));
        }
        Some((
            duck,
            split_sidechain_and_bgm_comps(comp, &duck.sidechain_layer)?,
        ))
    } else {
        None
    };

    let fps = comp.fps.max(1);
    if end_frame <= start_frame {
        return Ok(None);
    }
    if sample_rate == 0 || sample_rate > 384_000 {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "audio sample rate must be between 1 and 384000 Hz",
        ));
    }
    let sample_boundary =
        |frame: u32| -> u64 { u64::from(frame) * u64::from(sample_rate) / u64::from(fps) };
    let sample_count = sample_boundary(end_frame).saturating_sub(sample_boundary(start_frame));
    let data_len = sample_count
        .checked_mul(4)
        .and_then(|bytes| u32::try_from(bytes).ok())
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "mixed WAV exceeds RIFF size limit"))?;
    let riff_size = 36u32
        .checked_add(data_len)
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "mixed WAV exceeds RIFF size limit"))?;
    let byte_rate = sample_rate
        .checked_mul(4)
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "audio sample rate is too large"))?;

    static MIX_FILE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = MIX_FILE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "kagari_mix_{}_{}.wav",
        std::process::id(),
        sequence
    ));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let f = options.open(&path)?;
    let mut has_loaded_source = false;
    let mut input_lufs_out = None;
    let mut applied_gain_out = None;
    let buffer_full_mix = loudness.is_some() || split_ducking.is_some();
    let result = (|| -> std::io::Result<()> {
        let mut writer = BufWriter::new(f);
        if !buffer_full_mix {
            write_wav_header(&mut writer, sample_rate, byte_rate, riff_size, data_len)?;
        }

        let mut encoded = Vec::new();
        let mut buffered_samples = if buffer_full_mix {
            Vec::with_capacity((sample_count as usize).saturating_mul(2))
        } else {
            Vec::new()
        };

        if let Some((duck, (sidechain_comp, bgm_comp))) = &split_ducking {
            let mut sidechain_dsp_state = MasterDspState::default();
            let mut bgm_dsp_state = MasterDspState::default();
            let mut sidechain_samples =
                Vec::with_capacity((sample_count as usize).saturating_mul(2));
            let mut bgm_samples = Vec::with_capacity((sample_count as usize).saturating_mul(2));
            for frame in start_frame..end_frame {
                if cancel_flag.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::SeqCst)) {
                    return Err(Error::new(ErrorKind::Interrupted, "audio mix canceled"));
                }
                let frame_samples =
                    sample_boundary(frame + 1).saturating_sub(sample_boundary(frame));
                let frame_samples = usize::try_from(frame_samples)
                    .map_err(|_| Error::new(ErrorKind::InvalidInput, "audio frame is too large"))?;
                let sc_buf = mix_frame_checked(
                    sidechain_comp,
                    frame,
                    sample_rate,
                    frame_samples,
                    mixer,
                    dsp,
                    &mut sidechain_dsp_state,
                    &mut has_loaded_source,
                )?;
                let bgm_buf = mix_frame_checked(
                    bgm_comp,
                    frame,
                    sample_rate,
                    frame_samples,
                    mixer,
                    dsp,
                    &mut bgm_dsp_state,
                    &mut has_loaded_source,
                )?;
                sidechain_samples.extend_from_slice(&sc_buf);
                bgm_samples.extend_from_slice(&bgm_buf);
            }
            if has_loaded_source {
                crate::core::pro_loudness::apply_auto_ducking(
                    &mut bgm_samples,
                    &sidechain_samples,
                    sample_rate,
                    2,
                    duck.threshold_db,
                    duck.reduction_db,
                    duck.attack_ms,
                    duck.release_ms,
                );
                buffered_samples.extend(
                    sidechain_samples
                        .iter()
                        .zip(bgm_samples.iter())
                        .map(|(&sc, &bgm)| sc + bgm),
                );
            }
        } else {
            let mut dsp_state = MasterDspState::default();
            for frame in start_frame..end_frame {
                if cancel_flag.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::SeqCst)) {
                    return Err(Error::new(ErrorKind::Interrupted, "audio mix canceled"));
                }
                let frame_samples =
                    sample_boundary(frame + 1).saturating_sub(sample_boundary(frame));
                let frame_samples = usize::try_from(frame_samples)
                    .map_err(|_| Error::new(ErrorKind::InvalidInput, "audio frame is too large"))?;
                let stereo_buf = mix_frame_checked(
                    comp,
                    frame,
                    sample_rate,
                    frame_samples,
                    mixer,
                    dsp,
                    &mut dsp_state,
                    &mut has_loaded_source,
                )?;
                if buffer_full_mix {
                    buffered_samples.extend_from_slice(&stereo_buf);
                } else {
                    encode_pcm_i16_le(&stereo_buf, &mut encoded);
                    writer.write_all(&encoded)?;
                }
            }
        }
        if cancel_flag.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::SeqCst)) {
            return Err(Error::new(ErrorKind::Interrupted, "audio mix canceled"));
        }
        if buffer_full_mix && has_loaded_source {
            if let Some(norm) = loudness {
                let (in_lufs, gain_db) = crate::core::pro_loudness::normalize_to_lufs_and_true_peak(
                    &mut buffered_samples,
                    sample_rate,
                    2,
                    norm.target_lufs,
                    norm.max_true_peak_dbtp,
                );
                input_lufs_out = Some(in_lufs);
                applied_gain_out = Some(gain_db);
            }
            write_wav_header(&mut writer, sample_rate, byte_rate, riff_size, data_len)?;
            encode_pcm_i16_le(&buffered_samples, &mut encoded);
            writer.write_all(&encoded)?;
        }
        writer.flush()
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }

    // A valid export range without any active, readable audio source should
    // not produce a silent WAV that callers mistake for a prepared mix.
    if !has_loaded_source {
        let _ = std::fs::remove_file(&path);
        return Ok(None);
    }

    Ok(Some(WavExportResult {
        path,
        input_lufs: input_lufs_out,
        applied_gain_db: applied_gain_out,
    }))
}
