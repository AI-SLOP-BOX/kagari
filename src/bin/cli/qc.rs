use super::*;

#[derive(Debug, serde::Serialize)]
pub(super) struct QcReport {
    pub(super) composition: String,
    pub(super) frame: u32,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) shadow_clipping_percent: f32,
    pub(super) highlight_clipping_percent: f32,
    pub(super) sharpness_score: f32,
    pub(super) warnings: Vec<String>,
}

#[derive(Debug, serde::Serialize)]
pub(super) struct QcBatchReport {
    pub(super) schema_version: u32,
    pub(super) composition: String,
    pub(super) from_frame: u32,
    pub(super) to_frame: u32,
    pub(super) analyzed_frames: usize,
    pub(super) warning_frames: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) audio_lufs: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) audio_true_peak_dbtp: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) audio_warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) missing_assets: Vec<String>,
    pub(super) frames: Vec<QcReport>,
}

pub(super) struct QcArgs {
    pub(super) project_path: String,
    pub(super) comp_ref: Option<String>,
    pub(super) frame: Option<u32>,
    pub(super) from: u32,
    pub(super) to: Option<u32>,
    pub(super) json: bool,
    pub(super) output: Option<String>,
    pub(super) fail_on_warnings: bool,
    pub(super) target_lufs: Option<f32>,
    pub(super) loudness_tolerance: f32,
    pub(super) gpu: bool,
}

pub(super) fn cmd_qc(args: QcArgs) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(feature = "cli-gpu"))]
    if args.gpu {
        return Err(
            "--gpu requires the optional cli-gpu feature; rebuild with --features cli-gpu".into(),
        );
    }
    if let Some(target_lufs) = args.target_lufs {
        if !target_lufs.is_finite() || !(-60.0..=-1.0).contains(&target_lufs) {
            return Err("--target-lufs must be a finite value between -60.0 and -1.0 LUFS".into());
        }
    }
    if !args.loudness_tolerance.is_finite() || !(0.1..=24.0).contains(&args.loudness_tolerance) {
        return Err("--loudness-tolerance must be a finite value between 0.1 and 24.0 LU".into());
    }
    if let Some(path) = args.output.as_deref() {
        super::frame::ensure_output_does_not_replace_source(&args.project_path, path)?;
        super::frame::ensure_output_parent_dir(path)?;
    }
    // Media-consuming read-only command: anchor relative media paths at the
    // project file so QC agrees with the render pass regardless of CWD.
    let mut project = load_project(&args.project_path)?;
    if let Some(base) = std::path::Path::new(&args.project_path).parent() {
        kagari_vfx::core::media_paths::resolve_relative_media_paths(&mut project, base);
    }
    let comp = find_comp(&project, args.comp_ref.as_deref())?;
    if comp.duration_frames == 0 {
        return Err(format!("Composition '{}' has no frames", comp.name).into());
    }
    if comp.width == 0 || comp.height == 0 {
        return Err(format!(
            "Composition '{}' has invalid dimensions {}x{}",
            comp.name, comp.width, comp.height
        )
        .into());
    }
    let (from, to) = match args.frame {
        Some(frame) => (frame, frame),
        None => (args.from, args.to.unwrap_or(comp.duration_frames - 1)),
    };
    if from > to {
        return Err(format!("Invalid QC range: from {from} is after to {to}").into());
    }
    if to >= comp.duration_frames {
        return Err(format!(
            "Frame {} is outside composition '{}' (0..{})",
            to,
            comp.name,
            comp.duration_frames.saturating_sub(1)
        )
        .into());
    }
    let frame_count = to.saturating_sub(from) as usize + 1;
    if frame_count > 1_000_000 {
        return Err("QC range exceeds the 1,000,000 frame safety limit".into());
    }
    let mut reports = Vec::with_capacity(frame_count);
    #[cfg(feature = "cli-gpu")]
    let mut gpu_renderer = if args.gpu {
        eprintln!("Using headless WGPU renderer for QC analysis");
        Some(kagari_vfx::core::headless_gpu::HeadlessGpuRenderer::new()?)
    } else {
        None
    };
    for current in from..=to {
        #[cfg(feature = "cli-gpu")]
        let pixels = if let Some(gpu) = gpu_renderer.as_mut() {
            if !kagari_vfx::core::render_capability::software_preview_required(comp, current) {
                gpu.render_rgba8(comp, current, 0.0, 0).unwrap_or_else(|_| {
                    render_frame_to_pixels(comp, current, comp.width, comp.height, 0.0, 0)
                })
            } else {
                render_frame_to_pixels(comp, current, comp.width, comp.height, 0.0, 0)
            }
        } else {
            render_frame_to_pixels(comp, current, comp.width, comp.height, 0.0, 0)
        };
        #[cfg(not(feature = "cli-gpu"))]
        let pixels = render_frame_to_pixels(comp, current, comp.width, comp.height, 0.0, 0);
        reports.push(build_qc_report(comp, current, &pixels)?);
        if frame_count > 1 && (reports.len() % 10 == 0 || current == to) {
            eprint!("\rQC analyzed {}/{} frames", reports.len(), frame_count);
        }
    }
    if frame_count > 1 {
        eprintln!();
    }
    let warning_frames = reports
        .iter()
        .filter(|report| !report.warnings.is_empty())
        .count();
    let (audio_lufs, audio_true_peak_dbtp, audio_warnings) =
        analyze_composition_audio_qc(comp, from, to, args.target_lufs, args.loudness_tolerance);
    let project_dir = std::path::Path::new(&args.project_path).parent();
    let missing_assets = collect_missing_composition_assets(comp, project_dir);
    let batch = QcBatchReport {
        schema_version: 1,
        composition: comp.name.clone(),
        from_frame: from,
        to_frame: to,
        analyzed_frames: reports.len(),
        warning_frames,
        audio_lufs,
        audio_true_peak_dbtp,
        audio_warnings: audio_warnings.clone(),
        missing_assets: missing_assets.clone(),
        frames: reports,
    };
    let rendered = if args.json {
        serde_json::to_string_pretty(&batch)?
    } else {
        format_qc_batch_report(&batch)
    };
    if let Some(path) = args.output.as_deref() {
        super::frame::write_bytes_atomically(path, format!("{rendered}\n").as_bytes())?;
        eprintln!("QC report saved → {path}");
    } else {
        println!("{rendered}");
    }
    if args.fail_on_warnings
        && (warning_frames > 0 || !audio_warnings.is_empty() || !missing_assets.is_empty())
    {
        return Err(format!(
            "QC found warnings ({warning_frames} frame(s), {} audio warning(s), {} missing asset(s))",
            audio_warnings.len(),
            missing_assets.len()
        )
        .into());
    }
    Ok(())
}

pub(super) fn collect_missing_composition_assets(
    comp: &Composition,
    base_dir: Option<&std::path::Path>,
) -> Vec<String> {
    use kagari_vfx::core::timeline::{EffectType, LayerType};
    use std::path::Path;

    fn collect(
        comp: &Composition,
        missing: &mut Vec<String>,
        depth: usize,
        base_dir: Option<&std::path::Path>,
    ) {
        let resolve = |value: &str| {
            let raw = Path::new(value);
            if raw.is_absolute() {
                raw.to_path_buf()
            } else {
                base_dir
                    .map(|base| base.join(raw))
                    .unwrap_or_else(|| raw.to_path_buf())
            }
        };
        if depth > 32 {
            missing.push(format!("{}: precomp nesting too deep", comp.name));
            return;
        }
        for layer in &comp.layers {
            match &layer.layer_type {
                LayerType::Image { path } | LayerType::Audio { path, .. } if !path.is_empty() => {
                    if !resolve(path).exists() {
                        missing.push(format!("{}: {path}", layer.name));
                    }
                }
                LayerType::Video {
                    frames_dir,
                    audio_wav,
                    ..
                } => {
                    if !frames_dir.is_empty() && !resolve(frames_dir).exists() {
                        missing.push(format!("{}: {frames_dir}", layer.name));
                    }
                    if let Some(wav) = audio_wav {
                        if !wav.is_empty() && !resolve(wav).exists() {
                            missing.push(format!("{} (audio): {wav}", layer.name));
                        }
                    }
                }
                _ => {}
            }
            for effect in &layer.effects {
                if let EffectType::ColorGradeLUT { lut_path, .. } = &effect.effect_type {
                    if !lut_path.is_empty() {
                        if !resolve(lut_path).exists() {
                            missing.push(format!("{} (LUT): {lut_path}", layer.name));
                        } else if let Err(err) =
                            kagari_vfx::core::ocio_color::Lut3D::load_lut_file(&resolve(lut_path))
                        {
                            missing
                                .push(format!("{} (invalid LUT): {lut_path} ({err})", layer.name));
                        }
                    }
                }
            }
        }
        for child in &comp.sub_compositions {
            collect(child, missing, depth + 1, base_dir);
        }
    }

    let mut missing = Vec::new();
    collect(comp, &mut missing, 0, base_dir);
    missing
}

pub(super) fn analyze_composition_audio_qc(
    comp: &Composition,
    from: u32,
    to: u32,
    target_lufs: Option<f32>,
    loudness_tolerance: f32,
) -> (Option<f32>, Option<f32>, Vec<String>) {
    use kagari_vfx::core::audio_engine::{
        composition_contains_audio_sources, mix_audio_for_frame, MasterDspParams,
    };
    use kagari_vfx::core::pro_loudness::{measure_integrated_lufs, measure_true_peak_dbtp};

    if !composition_contains_audio_sources(comp) {
        return (None, None, Vec::new());
    }
    const SAMPLE_RATE: u32 = 48_000;
    let samples_per_frame = (SAMPLE_RATE as usize / comp.fps.max(1) as usize).max(1);
    let dsp = MasterDspParams::bypass();
    let mut all_samples = Vec::new();
    // The composition mixer always emits interleaved stereo frames.
    let channels = 2usize;

    for current in from..=to {
        let (buf, _) = mix_audio_for_frame(comp, current, SAMPLE_RATE, samples_per_frame, &dsp);
        all_samples.extend_from_slice(&buf);
    }

    if all_samples.is_empty() {
        return (None, None, Vec::new());
    }
    let lufs = measure_integrated_lufs(&all_samples, SAMPLE_RATE, channels);
    // 4x-oversampled true peak, not a plain sample peak relabelled.
    let true_peak_dbtp = measure_true_peak_dbtp(&all_samples, channels);
    let mut warnings = Vec::new();
    if true_peak_dbtp > -1.0 {
        warnings.push(format!(
            "Audio true peak (4x oversampled) exceeds -1.0 dBTP ({true_peak_dbtp:.2} dBTP)"
        ));
    }
    if lufs.is_finite() {
        if let Some(target) = target_lufs {
            if (lufs - target).abs() > loudness_tolerance {
                warnings.push(format!(
                    "Audio loudness {lufs:.1} LUFS deviates from target {target:.1} +/- {loudness_tolerance:.1} LUFS"
                ));
            }
        } else if lufs > -9.0 {
            warnings.push(format!(
                "Audio loudness is too hot ({lufs:.1} LUFS > -9.0 LUFS)"
            ));
        } else if lufs < -30.0 {
            warnings.push(format!(
                "Audio loudness is very quiet ({lufs:.1} LUFS < -30.0 LUFS)"
            ));
        }
    }
    (
        lufs.is_finite().then_some(lufs),
        Some(true_peak_dbtp),
        warnings,
    )
}

pub(super) fn build_qc_report(
    comp: &Composition,
    frame: u32,
    pixels: &[u8],
) -> Result<QcReport, Box<dyn std::error::Error>> {
    use kagari_vfx::core::editor_assist::{analyze_exposure_clipping, sharpness_score};

    let exposure = analyze_exposure_clipping(pixels, comp.width, comp.height, 4, 250)
        .ok_or("Rendered frame has an invalid pixel buffer")?;
    let sharpness = sharpness_score(pixels, comp.width, comp.height).unwrap_or(0.0);
    let shadow_percent = exposure.shadow_clipped_fraction * 100.0;
    let highlight_percent = exposure.highlight_clipped_fraction * 100.0;
    let mut warnings = Vec::new();
    if shadow_percent > 2.0 {
        warnings.push(format!("Shadow clipping is high ({shadow_percent:.2}%)"));
    }
    if highlight_percent > 2.0 {
        warnings.push(format!(
            "Highlight clipping is high ({highlight_percent:.2}%)"
        ));
    }
    if sharpness < 20.0 {
        warnings.push(format!(
            "Possible soft-focus frame (sharpness {sharpness:.1})"
        ));
    }
    Ok(QcReport {
        composition: comp.name.clone(),
        frame,
        width: comp.width,
        height: comp.height,
        shadow_clipping_percent: shadow_percent,
        highlight_clipping_percent: highlight_percent,
        sharpness_score: sharpness,
        warnings,
    })
}

fn format_qc_report(report: &QcReport) -> String {
    let status = if report.warnings.is_empty() {
        "PASS"
    } else {
        "WARN"
    };
    let mut lines = vec![
        format!(
            "QC {status} — {} frame {}",
            report.composition, report.frame
        ),
        format!("Size: {}x{}", report.width, report.height),
        format!("Shadow clipping: {:.2}%", report.shadow_clipping_percent),
        format!(
            "Highlight clipping: {:.2}%",
            report.highlight_clipping_percent
        ),
        format!("Sharpness: {:.1}", report.sharpness_score),
    ];
    lines.extend(report.warnings.iter().map(|warning| format!("⚠ {warning}")));
    lines.join("\n")
}

fn format_qc_batch_report(batch: &QcBatchReport) -> String {
    let status = if batch.warning_frames == 0
        && batch.audio_warnings.is_empty()
        && batch.missing_assets.is_empty()
    {
        "PASS"
    } else {
        "WARN"
    };
    let mut lines = vec![format!(
        "QC {status} — {} frames {}..{} ({} analyzed, {} with warnings)",
        batch.composition,
        batch.from_frame,
        batch.to_frame,
        batch.analyzed_frames,
        batch.warning_frames
    )];
    if let (Some(lufs), Some(peak)) = (batch.audio_lufs, batch.audio_true_peak_dbtp) {
        lines.push(format!("Audio: {lufs:.1} LUFS, True Peak {peak:.2} dBTP"));
    }
    lines.extend(batch.audio_warnings.iter().map(|w| format!("⚠ {w}")));
    lines.extend(
        batch
            .missing_assets
            .iter()
            .map(|asset| format!("⚠ Missing asset: {asset}")),
    );
    for report in &batch.frames {
        lines.push(String::new());
        lines.push(format_qc_report(report));
    }
    lines.join("\n")
}
