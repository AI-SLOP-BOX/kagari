use super::*;

pub(crate) fn load_project(path: &str) -> Result<Project, Box<dyn std::error::Error>> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Failed to stat project file '{}': {}", path, e))?;
    if meta.len() > 100 * 1024 * 1024 {
        return Err(format!(
            "Project file too large ({} MB, limit 100 MB)",
            meta.len() / (1024 * 1024)
        )
        .into());
    }
    let json =
        kagari_vfx::core::project_migration::read_project_json_file(std::path::Path::new(path))
            .map_err(|e| format!("Failed to read project file '{}': {}", path, e))?;
    let (project, _) = kagari_vfx::core::project_migration::load_project_document_or_legacy(&json)
        .map_err(|error| format!("Failed to parse project JSON: {error}"))?;
    Ok(project)
}

pub(crate) fn find_comp<'a>(
    project: &'a Project,
    comp_ref: Option<&str>,
) -> Result<&'a Composition, Box<dyn std::error::Error>> {
    match comp_ref {
        None => {
            if project.compositions.is_empty() {
                return Err("Project has no compositions".into());
            }
            Ok(project.compositions.first().unwrap())
        }
        Some(name) => {
            if let Ok(idx) = name.parse::<usize>() {
                project.compositions.get(idx).ok_or_else(|| {
                    format!(
                        "Composition index {} out of range (project has {})",
                        idx,
                        project.compositions.len()
                    )
                    .into()
                })
            } else {
                project
                    .compositions
                    .iter()
                    .find(|c| c.name == name)
                    .ok_or_else(|| format!("Composition '{}' not found", name).into())
            }
        }
    }
}

pub(crate) fn cmd_collect(
    project_path: &str,
    output_dir: &str,
    project_filename: &str,
    json: bool,
    fail_on_missing: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let project = load_project(project_path)?;
    let report = kagari_vfx::core::project_collect::collect_project_files(
        &project,
        Some(std::path::Path::new(project_path)),
        std::path::Path::new(output_dir),
        project_filename,
    )?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "Collected project → {} ({} asset(s) copied, {} missing)",
            report.project_file.display(),
            report.copied_assets,
            report.missing_assets
        );
    }
    if fail_on_missing && report.missing_assets > 0 {
        return Err(format!(
            "collect found {} missing referenced asset(s)",
            report.missing_assets
        )
        .into());
    }
    Ok(())
}

pub(crate) fn cmd_audio_to_keyframes(
    project_path: &str,
    comp_ref: Option<&str>,
    audio_path: &str,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let comp_idx = match comp_ref {
        None => project
            .active_composition_idx
            .min(project.compositions.len().saturating_sub(1)),
        Some(name) => {
            if let Ok(idx) = name.parse::<usize>() {
                if idx >= project.compositions.len() {
                    return Err(format!(
                        "Composition index {} out of range (project has {})",
                        idx,
                        project.compositions.len()
                    )
                    .into());
                }
                idx
            } else {
                project
                    .compositions
                    .iter()
                    .position(|c| c.name == name)
                    .ok_or_else(|| format!("Composition '{}' not found", name))?
            }
        }
    };
    let comp = project
        .compositions
        .get_mut(comp_idx)
        .ok_or("Project has no compositions")?;
    let comp_name = comp.name.clone();
    let frames = comp.duration_frames;
    let layer_id =
        kagari_vfx::core::audio_to_keyframes::convert_audio_to_keyframes(comp, audio_path)?;
    kagari_vfx::core::project_migration::save_project_atomic_from(
        &project,
        Some(std::path::Path::new(project_path)),
        std::path::Path::new(project_path),
    )?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "composition": comp_name,
                "layer_id": layer_id,
                "frames": frames,
                "audio": audio_path,
            }))?
        );
    } else {
        println!(
            "Baked Audio Amplitude layer '{}' into \"{}\" ({} frames)",
            layer_id, comp_name, frames
        );
    }
    Ok(())
}
