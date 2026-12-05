use super::*;

struct CliFrameRenderer {
    #[cfg(feature = "cli-gpu")]
    gpu: Option<std::sync::Mutex<kagari_vfx::core::headless_gpu::HeadlessGpuRenderer>>,
}

impl CliFrameRenderer {
    fn new(use_gpu: bool) -> Result<Self, Box<dyn std::error::Error>> {
        #[cfg(feature = "cli-gpu")]
        let gpu = if use_gpu {
            eprintln!("  Using headless WGPU renderer for 8-bit frame export");
            Some(std::sync::Mutex::new(
                kagari_vfx::core::headless_gpu::HeadlessGpuRenderer::new()?,
            ))
        } else {
            None
        };
        #[cfg(not(feature = "cli-gpu"))]
        let _ = use_gpu;
        Ok(Self {
            #[cfg(feature = "cli-gpu")]
            gpu,
        })
    }

    fn render_rgba8(
        &self,
        comp: &Composition,
        frame: u32,
        w: u32,
        h: u32,
        exposure: f32,
        lut: u32,
    ) -> Vec<u8> {
        #[cfg(feature = "cli-gpu")]
        if let Some(gpu_mutex) = &self.gpu {
            if w == comp.width
                && h == comp.height
                && !kagari_vfx::core::render_capability::software_preview_required(comp, frame)
            {
                if let Ok(mut guard) = gpu_mutex.lock() {
                    if let Ok(pixels) = guard.render_rgba8(comp, frame, exposure, lut) {
                        return pixels;
                    }
                }
            }
        }
        render_frame_to_pixels(comp, frame, w, h, exposure, lut)
    }

    fn render_rgba_f32_flat(
        &self,
        comp: &Composition,
        frame: u32,
        w: u32,
        h: u32,
        exposure: f32,
        lut: u32,
    ) -> Vec<f32> {
        #[cfg(feature = "cli-gpu")]
        if let Some(gpu_mutex) = &self.gpu {
            if w == comp.width
                && h == comp.height
                && !kagari_vfx::core::render_capability::software_preview_required(comp, frame)
            {
                if let Ok(mut guard) = gpu_mutex.lock() {
                    if let Ok(pixels) = guard.render_rgba_f32(comp, frame, exposure, lut) {
                        return pixels;
                    }
                }
            }
        }
        let f32_pixels = kagari_vfx::core::software_renderer::render_frame_to_pixels_f32(
            comp, frame, w, h, exposure, lut,
        );
        let mut flat = Vec::with_capacity(f32_pixels.len() * 4);
        for px in f32_pixels {
            flat.extend_from_slice(&px);
        }
        flat
    }

    fn render_hdr_f32(
        &self,
        comp: &Composition,
        frame: u32,
        w: u32,
        h: u32,
        exposure: f32,
        lut: u32,
    ) -> kagari_vfx::core::color_science::HdrF32Buffer {
        #[cfg(feature = "cli-gpu")]
        if let Some(gpu_mutex) = &self.gpu {
            if w == comp.width
                && h == comp.height
                && !kagari_vfx::core::render_capability::software_preview_required(comp, frame)
            {
                if let Ok(mut guard) = gpu_mutex.lock() {
                    if let Ok(data) = guard.render_rgba_f32(comp, frame, exposure, lut) {
                        return kagari_vfx::core::color_science::HdrF32Buffer {
                            width: w,
                            height: h,
                            data,
                        };
                    }
                }
            }
        }
        kagari_vfx::core::software_renderer::render_frame_to_hdr_f32(
            comp, frame, w, h, exposure, lut,
        )
    }
}

pub(super) fn cli_video_codec_for_output(
    output_path: &str,
    is_hdr: bool,
) -> kagari_vfx::core::ffmpeg_export::VideoCodec {
    let ext = std::path::Path::new(output_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if ext == "mov" {
        if is_hdr {
            kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes4444
        } else {
            kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes422
        }
    } else if is_hdr {
        kagari_vfx::core::ffmpeg_export::VideoCodec::H265TenBit
    } else {
        kagari_vfx::core::ffmpeg_export::VideoCodec::H264
    }
}

pub(super) fn render_to_png_sequence_with_bindings(
    document: &kagari_vfx::core::production_document::ProductionDocument,
    composition_index: usize,
    spec: &RenderSpec,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(spec.output)?;
    let frame_renderer = CliFrameRenderer::new(spec.gpu)?;
    let total = spec.frames.len();
    for (idx, &frame) in spec.frames.iter().enumerate() {
        let path = format!("{}/frame_{:05}.png", spec.output, frame);
        if spec.skip_existing
            && existing_frame_is_complete(
                std::path::Path::new(&path),
                image::ImageFormat::Png,
                spec.w,
                spec.h,
            )
        {
            if spec.log_json {
                println!(
                    "{}",
                    serde_json::json!({"event":"skip", "frame":frame, "path":path})
                );
            } else {
                eprintln!("  Skipping existing frame {:05} ({})", frame, path);
            }
            continue;
        }
        let t0 = std::time::Instant::now();
        let comp = document
            .composition_for_frame_with_sources(composition_index, frame, spec.bindings)
            .ok_or("composition index out of range")?;
        let pixels =
            frame_renderer.render_rgba8(&comp, frame, spec.w, spec.h, spec.exposure, spec.lut);
        write_png(&path, &pixels, spec.w, spec.h)?;
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let progress = idx + 1;
        if spec.log_json {
            println!(
                "{}",
                serde_json::json!({"event":"frame_done", "frame":frame, "index":progress, "total":total, "duration_ms":elapsed_ms, "path":path})
            );
        } else if progress % 10 == 0 || progress == total {
            eprint!("\r  Rendered {}/{} frames", progress, total);
        }
    }
    if spec.log_json {
        println!(
            "{}",
            serde_json::json!({"event":"completed", "output":spec.output})
        );
    } else {
        eprintln!("\n  Done! Output: {}/", spec.output);
    }
    Ok(())
}

pub(super) fn render_to_exr_sequence(
    comp: &Composition,
    spec: &RenderSpec,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(spec.output)?;
    let frame_renderer = CliFrameRenderer::new(spec.gpu)?;
    let total = spec.frames.len();
    for (idx, &frame) in spec.frames.iter().enumerate() {
        let path = format!("{}/frame_{:05}.exr", spec.output, frame);
        if spec.skip_existing
            && existing_frame_is_complete(
                std::path::Path::new(&path),
                image::ImageFormat::OpenExr,
                spec.w,
                spec.h,
            )
        {
            if spec.log_json {
                println!(
                    "{}",
                    serde_json::json!({"event":"skip", "frame":frame, "path":path})
                );
            } else {
                eprintln!("  Skipping existing frame {:05} ({})", frame, path);
            }
            continue;
        }
        let t0 = std::time::Instant::now();
        let flat = frame_renderer.render_rgba_f32_flat(
            comp,
            frame,
            spec.w,
            spec.h,
            spec.exposure,
            spec.lut,
        );
        let image = kagari_vfx::core::exr_writer::ExrImage::rgba_f32(spec.w, spec.h, &flat)?;
        kagari_vfx::core::exr_writer::write_exr_file(&path, &image)
            .map_err(|e| format!("EXR write error: {e}"))?;

        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let progress = idx + 1;
        if spec.log_json {
            println!(
                "{}",
                serde_json::json!({"event":"frame_done", "frame":frame, "index":progress, "total":total, "duration_ms":elapsed_ms, "path":path})
            );
        } else if progress % 10 == 0 || progress == total {
            eprint!("\r  Rendered {}/{} frames", progress, total);
        }
    }
    if spec.log_json {
        println!(
            "{}",
            serde_json::json!({"event":"completed", "output":spec.output})
        );
    } else {
        eprintln!("\n  Done! Output: {}/", spec.output);
    }
    Ok(())
}

pub(super) fn render_to_png_sequence(
    comp: &Composition,
    spec: &RenderSpec,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(spec.output)?;
    let frame_renderer = CliFrameRenderer::new(spec.gpu)?;
    let total = spec.frames.len();
    for (idx, &frame) in spec.frames.iter().enumerate() {
        let path = format!("{}/frame_{:05}.png", spec.output, frame);
        if spec.skip_existing
            && existing_frame_is_complete(
                std::path::Path::new(&path),
                image::ImageFormat::Png,
                spec.w,
                spec.h,
            )
        {
            if spec.log_json {
                println!(
                    "{}",
                    serde_json::json!({"event":"skip", "frame":frame, "path":path})
                );
            } else {
                eprintln!("  Skipping existing frame {:05} ({})", frame, path);
            }
            continue;
        }
        let t0 = std::time::Instant::now();
        let pixels =
            frame_renderer.render_rgba8(comp, frame, spec.w, spec.h, spec.exposure, spec.lut);
        write_png(&path, &pixels, spec.w, spec.h)?;

        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let progress = idx + 1;
        if spec.log_json {
            println!(
                "{}",
                serde_json::json!({"event":"frame_done", "frame":frame, "index":progress, "total":total, "duration_ms":elapsed_ms, "path":path})
            );
        } else if progress % 10 == 0 || progress == total {
            eprint!("\r  Rendered {}/{} frames", progress, total);
        }
    }
    if spec.log_json {
        println!(
            "{}",
            serde_json::json!({"event":"completed", "output":spec.output})
        );
    } else {
        eprintln!("\n  Done! Output: {}/", spec.output);
    }
    Ok(())
}

/// Render a single frame as JPEG with quality setting.
#[allow(dead_code)]
pub(super) fn write_jpeg(
    path: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or("pixel buffer size mismatch")?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let file = std::fs::File::create(path)?;
    let mut writer = std::io::BufWriter::new(file);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, quality.min(100));
    rgb.write_with_encoder(encoder)?;
    Ok(())
}

pub(super) fn render_to_mp4(
    comp: &Composition,
    spec: &RenderSpec,
    production: Option<&kagari_vfx::core::production_document::ProductionDocument>,
    composition_index: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    use kagari_vfx::core::ffmpeg_export::{
        is_ffmpeg_available, start_export_cancelable, ExportConfig,
    };
    use std::sync::{atomic::AtomicBool, Arc};

    validate_video_frame_selection(spec)?;

    if !is_ffmpeg_available() {
        return Err("ffmpeg is not installed or not in PATH".into());
    }

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();

    // Composite all audio layers (video audio + dedicated audio layers) into master WAV
    let audio_wav = {
        let master_dsp = kagari_vfx::core::audio_engine::MasterDspParams::default();
        let loudness = spec.normalize_lufs.map(|target_lufs| {
            kagari_vfx::core::audio_engine::LoudnessNormalization {
                target_lufs,
                max_true_peak_dbtp: spec.true_peak_dbtp,
            }
        });
        let ducking = spec.duck_sidechain.as_ref().map(|sidechain_layer| {
            kagari_vfx::core::audio_engine::AutoDuckingConfig {
                sidechain_layer: sidechain_layer.clone(),
                threshold_db: spec.duck_threshold_db,
                reduction_db: spec.duck_reduction_db,
                ..Default::default()
            }
        });
        if loudness.is_some() || ducking.is_some() {
            match kagari_vfx::core::audio_engine::mix_composition_to_wav_with_options(
                comp,
                spec.from,
                spec.to + 1,
                48_000,
                None,
                &master_dsp,
                loudness,
                ducking.as_ref(),
                None,
            ) {
                Ok(Some(res)) => {
                    if let (Some(target_lufs), Some(in_lufs), Some(gain_db)) =
                        (spec.normalize_lufs, res.input_lufs, res.applied_gain_db)
                    {
                        eprintln!(
                            "  Mixed & normalized master audio track: {:?} (input {:.2} LUFS -> {:.2} LUFS, gain {:+.2} dB, peak <= {:.2} dBTP)",
                            res.path, in_lufs, target_lufs, gain_db, spec.true_peak_dbtp
                        );
                    } else {
                        eprintln!(
                            "  Mixed master audio track (auto-ducking enabled): {:?}",
                            res.path
                        );
                    }
                    Some(res.path.to_string_lossy().into_owned())
                }
                Ok(None) => None,
                Err(e) => {
                    return Err(format!(
                        "Audio mix failed; refusing to export a silent video: {e}"
                    )
                    .into());
                }
            }
        } else {
            match kagari_vfx::core::audio_engine::mix_composition_to_wav(
                comp,
                spec.from,
                spec.to + 1,
                48_000,
                None,
                &master_dsp,
            ) {
                Ok(Some(path)) => {
                    eprintln!("  Mixed master audio track: {:?}", path);
                    Some(path.to_string_lossy().into_owned())
                }
                Ok(None) => None,
                Err(e) => {
                    return Err(format!(
                        "Audio mix failed; refusing to export a silent video: {e}"
                    )
                    .into());
                }
            }
        }
    };

    let is_hdr = comp.bit_depth.is_hdr();
    let codec = cli_video_codec_for_output(spec.output, is_hdr);
    let use_16bit_pipe = is_hdr
        && matches!(
            codec,
            kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes422
                | kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes4444
                | kagari_vfx::core::ffmpeg_export::VideoCodec::H265TenBit
        );
    let config = ExportConfig {
        output_path: spec.output.to_string(),
        width: spec.w,
        height: spec.h,
        fps: comp.fps,
        total_frames: spec.to.saturating_sub(spec.from) + 1,
        quality: 85,
        audio_bitrate_kbps: 192,
        audio_wav: audio_wav.clone(),
        codec,
    };

    let (from, _to, w, h, exposure, lut) =
        (spec.from, spec.to, spec.w, spec.h, spec.exposure, spec.lut);
    let comp_clone = comp.clone();
    let production_clone = production.cloned();
    let binding_values = spec.bindings.clone();
    let frame_renderer = CliFrameRenderer::new(spec.gpu)?;
    let worker_result = if use_16bit_pipe {
        kagari_vfx::core::ffmpeg_export::start_export_rgba16_cancelable_with_expected_identity_tracked(
            config,
            tx,
            cancel_flag,
            None,
            move |frame_idx| {
                let actual_frame = from + frame_idx;
                let frame_comp = production_clone.as_ref().and_then(|document| {
                    document.composition_for_frame_with_sources(
                        composition_index,
                        actual_frame,
                        &binding_values,
                    )
                });
                frame_renderer
                    .render_hdr_f32(
                        frame_comp.as_ref().unwrap_or(&comp_clone),
                        actual_frame,
                        w,
                        h,
                        exposure,
                        lut,
                    )
                    .to_rgba16le(false, 0.0)
            },
        )
        .map(|_| ())
    } else {
        start_export_cancelable(config, tx, cancel_flag, move |frame_idx| {
            let actual_frame = from + frame_idx;
            let frame_comp = production_clone.as_ref().and_then(|document| {
                document.composition_for_frame_with_sources(
                    composition_index,
                    actual_frame,
                    &binding_values,
                )
            });
            frame_renderer.render_rgba8(
                frame_comp.as_ref().unwrap_or(&comp_clone),
                actual_frame,
                w,
                h,
                exposure,
                lut,
            )
        })
    };
    let mut event_error = None;

    while let Ok(event) = rx.recv() {
        match event {
            kagari_vfx::ExportEvent::Progress(frac, msg) => {
                let pct = (frac * 100.0) as u32;
                eprint!("\r  Encoding: {}% {}", pct, msg);
            }
            kagari_vfx::ExportEvent::Finished(msg) => {
                eprintln!("\n  {}", msg);
            }
            kagari_vfx::ExportEvent::Error(msg) => {
                eprintln!("\n  Error: {}", msg);
                event_error = Some(msg);
            }
        }
    }

    // Clean up temporary mixed WAV file
    if let Some(ref path) = audio_wav {
        let _ = std::fs::remove_file(path);
    }

    if let Some(error) = event_error {
        return Err(error.into());
    }
    worker_result.map_err(|error| error.into())
}

pub(super) fn render_to_gif(
    comp: &Composition,
    spec: &RenderSpec,
    production: Option<&kagari_vfx::core::production_document::ProductionDocument>,
    composition_index: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    use kagari_vfx::core::ffmpeg_export::{is_ffmpeg_available, start_gif_export, ExportConfig};
    use std::sync::{atomic::AtomicBool, Arc};

    validate_video_frame_selection(spec)?;

    if !is_ffmpeg_available() {
        return Err("ffmpeg is not installed or not in PATH".into());
    }

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();

    let config = ExportConfig {
        output_path: spec.output.to_string(),
        width: spec.w,
        height: spec.h,
        fps: comp.fps,
        total_frames: spec.to.saturating_sub(spec.from) + 1,
        quality: 100,
        audio_bitrate_kbps: 192,
        audio_wav: None,
        codec: kagari_vfx::core::ffmpeg_export::VideoCodec::Gif,
    };

    let (from, w, h, exposure, lut) = (spec.from, spec.w, spec.h, spec.exposure, spec.lut);
    let comp_clone = comp.clone();
    let production_clone = production.cloned();
    let binding_values = spec.bindings.clone();
    let frame_renderer = CliFrameRenderer::new(spec.gpu)?;
    let worker_result = start_gif_export(config, tx, cancel_flag, move |frame_idx| {
        let actual_frame = from + frame_idx;
        let frame_comp = production_clone.as_ref().and_then(|document| {
            document.composition_for_frame_with_sources(
                composition_index,
                actual_frame,
                &binding_values,
            )
        });
        frame_renderer.render_rgba8(
            frame_comp.as_ref().unwrap_or(&comp_clone),
            actual_frame,
            w,
            h,
            exposure,
            lut,
        )
    });
    let mut event_error = None;

    while let Ok(event) = rx.recv() {
        match event {
            kagari_vfx::ExportEvent::Progress(frac, msg) => {
                let pct = (frac * 100.0) as u32;
                eprint!("\r  GIF Encoding: {}% {}", pct, msg);
            }
            kagari_vfx::ExportEvent::Finished(msg) => {
                eprintln!("\n  {}", msg);
            }
            kagari_vfx::ExportEvent::Error(msg) => {
                eprintln!("\n  Error: {}", msg);
                event_error = Some(msg);
            }
        }
    }

    if let Some(error) = event_error {
        return Err(error.into());
    }
    worker_result.map_err(|error| error.into())
}

pub(super) fn validate_video_frame_selection(spec: &RenderSpec<'_>) -> Result<(), String> {
    let expected_count = spec.to.saturating_sub(spec.from).saturating_add(1) as usize;
    let is_contiguous = spec.frames.len() == expected_count
        && spec
            .frames
            .windows(2)
            .all(|frames| frames[0].checked_add(1) == Some(frames[1]));
    if is_contiguous {
        Ok(())
    } else {
        Err("MP4/GIF export requires a contiguous frame range; use PNG or EXR output for stepped or sparse frame selections".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::cli_video_codec_for_output;
    use kagari_vfx::core::ffmpeg_export::VideoCodec;

    #[test]
    fn cli_codec_selects_prores_and_10bit_hevc_by_extension_and_bit_depth() {
        assert!(matches!(
            cli_video_codec_for_output("out.mp4", false),
            VideoCodec::H264
        ));
        assert!(matches!(
            cli_video_codec_for_output("out.mp4", true),
            VideoCodec::H265TenBit
        ));
        assert!(matches!(
            cli_video_codec_for_output("out.mov", false),
            VideoCodec::ProRes422
        ));
        assert!(matches!(
            cli_video_codec_for_output("out.MOV", true),
            VideoCodec::ProRes4444
        ));
    }
}
