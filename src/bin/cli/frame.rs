use super::*;

pub(super) fn cmd_frame(
    project_path: &str,
    frame: u32,
    output: &str,
    width: Option<u32>,
    height: Option<u32>,
    gpu: bool,
    scopes: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    ensure_output_does_not_replace_source(project_path, output)?;
    ensure_output_parent_dir(output)?;

    #[cfg(not(feature = "cli-gpu"))]
    if gpu {
        return Err(
            "--gpu requires the optional cli-gpu feature; rebuild with --features cli-gpu".into(),
        );
    }

    let meta = std::fs::metadata(project_path)
        .map_err(|e| format!("Failed to stat project file '{}': {}", project_path, e))?;
    if meta.len() > 100 * 1024 * 1024 {
        return Err(format!(
            "Project file too large ({} MB, limit 100 MB)",
            meta.len() / (1024 * 1024)
        )
        .into());
    }
    let json = kagari_vfx::core::project_migration::read_project_json_file(std::path::Path::new(
        project_path,
    ))
    .map_err(|e| format!("Failed to read project file '{}': {}", project_path, e))?;
    let (mut project, document) =
        kagari_vfx::core::project_migration::load_project_document_or_legacy(&json)?;
    // Read-only media-consuming command: anchor relative media paths at the
    // project file so a single frame renders identically from any CWD.
    if let Some(base) = std::path::Path::new(project_path).parent() {
        kagari_vfx::core::media_paths::resolve_relative_media_paths(&mut project, base);
    }

    let comp_idx = project
        .active_composition_idx
        .min(project.compositions.len().saturating_sub(1));
    let comp = if let Some(doc) = document.as_ref() {
        doc.composition_for_frame(comp_idx, frame)
            .ok_or("Composition index out of range")?
    } else {
        project
            .compositions
            .get(comp_idx)
            .cloned()
            .ok_or("Project has no compositions")?
    };

    let w = width.unwrap_or(comp.width);
    let h = height.unwrap_or(comp.height);

    #[cfg(feature = "cli-gpu")]
    if gpu && (w != comp.width || h != comp.height) {
        return Err("--gpu currently renders at the composition's native resolution".into());
    }

    eprintln!(
        "Rendering frame {} from \"{}\" ({}x{})",
        frame, comp.name, w, h
    );

    #[cfg(feature = "cli-gpu")]
    let mut gpu_renderer = if gpu {
        if kagari_vfx::core::render_capability::software_preview_required(&comp, frame) {
            eprintln!("Composition uses effects or features unsupported by GPU; falling back to software renderer");
            None
        } else {
            eprintln!("Using the experimental WGPU preview renderer");
            Some(kagari_vfx::core::headless_gpu::HeadlessGpuRenderer::new()?)
        }
    } else {
        None
    };

    #[cfg(feature = "cli-gpu")]
    let render_f32_flat = |gpu_opt: &mut Option<
        &mut kagari_vfx::core::headless_gpu::HeadlessGpuRenderer,
    >|
     -> Result<Vec<f32>, Box<dyn std::error::Error>> {
        if let Some(renderer) = gpu_opt.as_deref_mut() {
            return Ok(renderer.render_rgba_f32(&comp, frame, 0.0, 0)?);
        }
        Ok(software_f32_flat(&comp, frame, w, h))
    };
    #[cfg(not(feature = "cli-gpu"))]
    let render_f32_flat = |_: &mut Option<()>| -> Result<Vec<f32>, Box<dyn std::error::Error>> {
        Ok(software_f32_flat(&comp, frame, w, h))
    };

    if output.to_lowercase().ends_with(".exr") {
        #[cfg(feature = "cli-gpu")]
        let flat = render_f32_flat(&mut gpu_renderer.as_mut())?;
        #[cfg(not(feature = "cli-gpu"))]
        let flat = render_f32_flat(&mut None)?;
        let image = kagari_vfx::core::exr_writer::ExrImage::rgba_f32(w, h, &flat)?;
        kagari_vfx::core::exr_writer::write_exr_file(output, &image)
            .map_err(|e| format!("EXR write error: {e}"))?;
    } else {
        #[cfg(feature = "cli-gpu")]
        let pixels = if let Some(renderer) = gpu_renderer.as_mut() {
            renderer.render_rgba8(&comp, frame, 0.0, 0)?
        } else {
            render_frame_to_pixels(&comp, frame, w, h, 0.0, 0)
        };
        #[cfg(not(feature = "cli-gpu"))]
        let pixels = render_frame_to_pixels(&comp, frame, w, h, 0.0, 0);
        write_png(output, &pixels, w, h)?;
    }

    eprintln!("Saved: {}", output);
    if scopes {
        #[cfg(feature = "cli-gpu")]
        let flat = render_f32_flat(&mut gpu_renderer.as_mut())?;
        #[cfg(not(feature = "cli-gpu"))]
        let flat = render_f32_flat(&mut None)?;
        let mut hdr_over_white = 0usize;
        let mut peak_luma = 0.0f32;
        for px in flat.as_chunks::<4>().0 {
            if px[0] > 1.0 || px[1] > 1.0 || px[2] > 1.0 {
                hdr_over_white += 1;
            }
            let luma = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
            peak_luma = peak_luma.max(luma);
        }
        let picked =
            kagari_vfx::core::color_scopes::pick_hdr_color_region(&flat, w, h, w / 2, h / 2, 16);
        let waveform = kagari_vfx::core::color_scopes::compute_waveform_monitor(&flat, w, h, 16, 8);
        let waveform_peak = waveform.into_iter().max().unwrap_or(0);
        let hdr_fraction = hdr_over_white as f32 / (flat.len() / 4).max(1) as f32;
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "frame": frame,
                "width": w,
                "height": h,
                "peak_luma_709": peak_luma,
                "hdr_over_white_fraction": hdr_fraction,
                "waveform_peak_density": waveform_peak,
                "center_linear_rgba": picked.map(|p| p.linear_rgba),
                "center_luma_709": picked.map(|p| p.luma_709),
                "center_stops_over_midgray": picked.map(|p| p.stops_over_midgray),
            }))?
        );
    }
    Ok(())
}

fn software_f32_flat(comp: &Composition, frame: u32, w: u32, h: u32) -> Vec<f32> {
    let f32_pixels =
        kagari_vfx::core::software_renderer::render_frame_to_pixels_f32(comp, frame, w, h, 0.0, 0);
    let mut flat = Vec::with_capacity(f32_pixels.len() * 4);
    for px in f32_pixels {
        flat.extend_from_slice(&px);
    }
    flat
}

pub(super) fn cmd_lottie(
    project_path: &str,
    output: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    ensure_output_does_not_replace_source(project_path, output)?;
    ensure_output_parent_dir(output)?;
    let mut project = load_project(project_path)?;
    // Read-only export: anchor relative media paths at the project file.
    if let Some(base) = std::path::Path::new(project_path).parent() {
        kagari_vfx::core::media_paths::resolve_relative_media_paths(&mut project, base);
    }
    let json = kagari_vfx::core::lottie_exporter::export_project_to_json(&project)?;

    let effect_count: usize = project
        .compositions
        .iter()
        .flat_map(|c| c.layers.iter())
        .map(|l| l.effects.iter().filter(|e| e.enabled).count())
        .sum();

    write_text_atomically(output, &json)?;
    eprintln!("Lottie exported → {} ({} bytes)", output, json.len());
    if effect_count > 0 {
        eprintln!(
            "Warning: {} enabled effect(s) are NOT part of Lottie output (format limitation)",
            effect_count
        );
    }
    Ok(())
}

pub(super) fn cmd_otio(
    project_path: &str,
    comp_ref: Option<&str>,
    output: &str,
    import: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;

    if import {
        let json = std::fs::read_to_string(output)?;
        let otio = kagari_vfx::core::integration::OtioTimeline::from_json(&json)?;
        let imported_comp = otio.to_composition()?;
        let comp_name = imported_comp.name.clone();
        project.compositions.push(imported_comp);
        project.active_composition_idx = project.compositions.len() - 1;
        kagari_vfx::core::project_migration::save_project_atomic(&project, project_path)
            .map_err(|error| format!("Failed to save project after OTIO import: {error}"))?;
        eprintln!(
            "Imported OTIO timeline '{}' from {} into {} (active comp index: {})",
            comp_name, output, project_path, project.active_composition_idx
        );
        return Ok(());
    }
    // Export path: anchor relative media paths at the project file so
    // timeline references resolve the same way render/QC resolve them
    // (they become absolute file:// URLs etc.).
    if let Some(base) = std::path::Path::new(project_path).parent() {
        kagari_vfx::core::media_paths::resolve_relative_media_paths(&mut project, base);
    }

    let comp = if let Some(ref_name) = comp_ref {
        if let Ok(idx) = ref_name.parse::<usize>() {
            project
                .compositions
                .get(idx)
                .cloned()
                .ok_or_else(|| format!("Composition index {idx} not found"))?
        } else {
            project
                .compositions
                .iter()
                .find(|c| c.name == ref_name || c.id == ref_name)
                .cloned()
                .ok_or_else(|| format!("Composition '{ref_name}' not found"))?
        }
    } else {
        let idx = project
            .active_composition_idx
            .min(project.compositions.len().saturating_sub(1));
        project
            .compositions
            .get(idx)
            .cloned()
            .ok_or("No compositions in project")?
    };

    let otio = kagari_vfx::core::integration::OtioTimeline::from_composition(&comp);
    let json = otio.to_json()?;
    ensure_output_does_not_replace_source(project_path, output)?;
    ensure_output_parent_dir(output)?;
    write_text_atomically(output, &json)?;
    eprintln!(
        "OpenTimelineIO exported: \"{}\" → {} ({} bytes)",
        comp.name,
        output,
        json.len()
    );
    Ok(())
}

pub(super) fn cmd_edl(
    project_path: &str,
    comp_ref: Option<&str>,
    output: &str,
    import: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;

    if import {
        let edl_text = std::fs::read_to_string(output)?;
        let (fps, w, h) = project
            .compositions
            .get(project.active_composition_idx)
            .map(|c| (c.fps, c.width, c.height))
            .unwrap_or((30, 1920, 1080));
        let imported_comp = kagari_vfx::core::edl::import_edl_to_composition(&edl_text, fps, w, h)?;
        let comp_name = imported_comp.name.clone();
        project.compositions.push(imported_comp);
        project.active_composition_idx = project.compositions.len() - 1;
        kagari_vfx::core::project_migration::save_project_atomic(&project, project_path)
            .map_err(|error| format!("Failed to save project after EDL import: {error}"))?;
        eprintln!(
            "Imported CMX 3600 EDL '{}' from {} into {} (active comp index: {})",
            comp_name, output, project_path, project.active_composition_idx
        );
        return Ok(());
    }
    // Export path: anchor relative media paths at the project file so
    // timeline references resolve the same way render/QC resolve them
    // (they become absolute file:// URLs etc.).
    if let Some(base) = std::path::Path::new(project_path).parent() {
        kagari_vfx::core::media_paths::resolve_relative_media_paths(&mut project, base);
    }

    let comp = if let Some(ref_name) = comp_ref {
        if let Ok(idx) = ref_name.parse::<usize>() {
            project
                .compositions
                .get(idx)
                .cloned()
                .ok_or_else(|| format!("Composition index {idx} not found"))?
        } else {
            project
                .compositions
                .iter()
                .find(|c| c.name == ref_name || c.id == ref_name)
                .cloned()
                .ok_or_else(|| format!("Composition '{ref_name}' not found"))?
        }
    } else {
        let idx = project
            .active_composition_idx
            .min(project.compositions.len().saturating_sub(1));
        project
            .compositions
            .get(idx)
            .cloned()
            .ok_or("No compositions in project")?
    };

    let edl = kagari_vfx::core::edl::export_composition_to_edl(&comp);
    ensure_output_does_not_replace_source(project_path, output)?;
    ensure_output_parent_dir(output)?;
    write_text_atomically(output, &edl)?;
    eprintln!(
        "CMX 3600 EDL exported: \"{}\" → {} ({} bytes)",
        comp.name,
        output,
        edl.len()
    );
    Ok(())
}

pub(super) fn cmd_fcpxml(
    project_path: &str,
    comp_ref: Option<&str>,
    output: &str,
    import: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    if import {
        let xml = std::fs::read_to_string(output)?;
        let imported_comp = kagari_vfx::core::fcpxml::import_fcpxml_to_composition(&xml)?;
        let comp_name = imported_comp.name.clone();
        project.compositions.push(imported_comp);
        project.active_composition_idx = project.compositions.len() - 1;
        kagari_vfx::core::project_migration::save_project_atomic(&project, project_path)
            .map_err(|error| format!("Failed to save project after FCPXML import: {error}"))?;
        eprintln!(
            "Imported FCPXML '{}' from {} into {} (active comp index: {})",
            comp_name, output, project_path, project.active_composition_idx
        );
        return Ok(());
    }
    // Export path: anchor relative media paths at the project file so
    // timeline references resolve the same way render/QC resolve them
    // (they become absolute file:// URLs etc.).
    if let Some(base) = std::path::Path::new(project_path).parent() {
        kagari_vfx::core::media_paths::resolve_relative_media_paths(&mut project, base);
    }
    let comp = if let Some(ref_name) = comp_ref {
        if let Ok(idx) = ref_name.parse::<usize>() {
            project
                .compositions
                .get(idx)
                .cloned()
                .ok_or_else(|| format!("Composition index {idx} not found"))?
        } else {
            project
                .compositions
                .iter()
                .find(|c| c.name == ref_name || c.id == ref_name)
                .cloned()
                .ok_or_else(|| format!("Composition '{ref_name}' not found"))?
        }
    } else {
        let idx = project
            .active_composition_idx
            .min(project.compositions.len().saturating_sub(1));
        project
            .compositions
            .get(idx)
            .cloned()
            .ok_or("No compositions in project")?
    };
    let xml = kagari_vfx::core::fcpxml::export_composition_to_fcpxml(&comp);
    ensure_output_does_not_replace_source(project_path, output)?;
    write_text_atomically(output, &xml)?;
    eprintln!(
        "FCPXML exported: \"{}\" → {} ({} bytes)",
        comp.name,
        output,
        xml.len()
    );
    Ok(())
}

pub(super) fn cmd_lottie_import(
    project_path: &str,
    input_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let json = std::fs::read_to_string(input_path)?;
    let imported_comp = kagari_vfx::core::lottie_importer::import_lottie_json(&json)?;
    let comp_name = imported_comp.name.clone();
    project.compositions.push(imported_comp);
    project.active_composition_idx = project.compositions.len() - 1;
    kagari_vfx::core::project_migration::save_project_atomic(&project, project_path)
        .map_err(|error| format!("Failed to save project after Lottie import: {error}"))?;
    eprintln!("Imported Lottie '{}' into {}", comp_name, project_path);
    Ok(())
}

pub(super) fn cmd_usda_import(
    project_path: &str,
    input_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let text = std::fs::read_to_string(input_path)?;
    let (w, h) = project
        .compositions
        .get(project.active_composition_idx)
        .map(|c| (c.width, c.height))
        .unwrap_or((1920, 1080));
    let imported_comp = kagari_vfx::core::usda_loader::import_usda_to_composition(&text, w, h)?;
    let comp_name = imported_comp.name.clone();
    project.compositions.push(imported_comp);
    project.active_composition_idx = project.compositions.len() - 1;
    kagari_vfx::core::project_migration::save_project_atomic(&project, project_path)
        .map_err(|error| format!("Failed to save project after USDA import: {error}"))?;
    eprintln!("Imported USDA '{}' into {}", comp_name, project_path);
    Ok(())
}

pub(super) fn ensure_output_does_not_replace_source(
    source: &str,
    output: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    ensure_output_does_not_replace_sources(output, &[std::path::Path::new(source).canonicalize()?])
}

pub(super) fn ensure_output_does_not_replace_sources(
    output: &str,
    sources: &[std::path::PathBuf],
) -> Result<(), Box<dyn std::error::Error>> {
    let output_path = std::path::Path::new(output);
    let output_identity = if output_path.exists() {
        output_path.canonicalize()?
    } else {
        let file_name = output_path
            .file_name()
            .ok_or("output path has no filename")?;
        let parent = output_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        // The parent may not exist yet (auto-created later); canonicalize only
        // what is actually on disk so this guard never blocks fresh paths.
        let parent_identity = if parent.exists() {
            parent.canonicalize()?
        } else {
            std::path::absolute(parent)?
        };
        parent_identity.join(file_name)
    };
    if sources.iter().any(|source| source == &output_identity) {
        return Err("output path resolves to an input file; choose a different file".into());
    }
    Ok(())
}

/// Create the parent directory of an output path when missing (AE-style:
/// renders into freshly typed folder paths just work). Fails before any
/// heavy work when creation is impossible.
pub(super) fn ensure_output_parent_dir(output: &str) -> Result<(), Box<dyn std::error::Error>> {
    let Some(parent) = std::path::Path::new(output).parent() else {
        return Ok(());
    };
    if !parent.as_os_str().is_empty() && !parent.exists() {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Failed to create output directory '{}': {e}",
                parent.display()
            )
        })?;
    }
    Ok(())
}

fn write_text_atomically(path: &str, text: &str) -> Result<(), Box<dyn std::error::Error>> {
    write_bytes_atomically(path, text.as_bytes())
}

pub(super) fn write_bytes_atomically(
    path: &str,
    bytes: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let target = std::path::Path::new(path);
    kagari_vfx::core::atomic_file::write_atomic(target, bytes)?;
    Ok(())
}

pub(super) fn write_png(
    path: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    let expected_bytes = kagari_vfx::core::software_renderer::rgba_buffer_size(width, height)
        .ok_or("invalid PNG dimensions")?;
    if rgba.len() != expected_bytes {
        return Err(format!(
            "PNG pixel data mismatch: expected {expected_bytes} bytes, got {}",
            rgba.len()
        )
        .into());
    }
    let target = std::path::Path::new(path);
    let file_name = target
        .file_name()
        .ok_or("PNG output path has no filename")?;
    let parent = target.parent().unwrap_or_else(|| std::path::Path::new("."));
    let temporary = parent.join(format!(
        ".{}.kagari-cli-tmp-{}-{}",
        file_name.to_string_lossy(),
        std::process::id(),
        TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));

    let mut owns_temporary = false;
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(&temporary)?;
        owns_temporary = true;
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
        writer.finish()?;
        let staged = std::fs::OpenOptions::new().write(true).open(&temporary)?;
        #[cfg(unix)]
        match std::fs::metadata(target) {
            Ok(metadata) => staged.set_permissions(metadata.permissions())?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        staged.sync_all()?;
        kagari_vfx::core::atomic_file::replace_file(&temporary, target)?;
        owns_temporary = false;
        if let Ok(directory) = std::fs::File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(())
    })();

    if result.is_err() && owns_temporary {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}
