#[path = "edit/mask.rs"]
mod mask;
pub(crate) use mask::cmd_mask;
#[path = "edit/animate.rs"]
mod animate;
pub(crate) use animate::cmd_animate;
#[path = "edit/structure.rs"]
mod structure;
pub(crate) use structure::{cmd_delete_layer, cmd_duplicate_layer, cmd_marker};

#[path = "edit/transition.rs"]
mod transition;
pub(crate) use transition::cmd_transition;

use super::*;
use kagari_vfx::core::timeline::{Composition, Layer, LayerType, Project};

fn save_project(project_path: &str, project: &Project) -> Result<(), Box<dyn std::error::Error>> {
    kagari_vfx::core::project_migration::save_project_atomic(project, project_path)
        .map_err(|error| format!("Failed to save project '{}': {error}", project_path).into())
}

fn parse_finite_components(
    value: &str,
    description: &str,
) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    value
        .split(',')
        .map(|component| {
            let parsed = component.trim().parse::<f32>().map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("{description} contains an invalid number: '{component}'"),
                )
            })?;
            if !parsed.is_finite() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("{description} values must be finite"),
                )
                .into());
            }
            Ok(parsed)
        })
        .collect()
}

pub(super) fn cmd_init(
    project_path: &str,
    name: &str,
    width: u32,
    height: u32,
    fps: u32,
    duration: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    const MAX_DIMENSION: u32 = kagari_vfx::core::software_renderer::MAX_RENDER_DIMENSION;
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(format!("--width/--height must be between 1 and {MAX_DIMENSION}").into());
    }
    if fps == 0 {
        return Err("--fps must be at least 1".into());
    }
    if duration == 0 {
        return Err("--duration must be at least 1 frame".into());
    }
    if let Some(parent) = std::path::Path::new(project_path).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create project directory: {error}"))?;
    }
    let mut project = Project {
        compositions: vec![Composition::new(
            "comp_0".to_string(),
            name.to_string(),
            width,
            height,
            fps,
            duration,
        )],
        active_composition_idx: 0,
        assets: Vec::new(),
        use_gpu_compute: false,
        active_subcomp_path: Vec::new(),
    };
    // Add default background solid
    let mut bg = Layer::new(
        "bg_solid".to_string(),
        "Background".to_string(),
        LayerType::Solid {
            color: [0.05, 0.05, 0.08, 1.0],
        },
        duration,
    );
    bg.transform.position = kagari_vfx::core::property::Animatable::new_constant([
        width as f32 * 0.5,
        height as f32 * 0.5,
    ]);
    bg.transform.scale =
        kagari_vfx::core::property::Animatable::new_constant([width as f32, height as f32]);
    project.compositions[0].add_layer(bg);

    save_project(project_path, &project)?;
    eprintln!(
        "Created new project: {} ({}x{} @ {}fps, {} frames)",
        project_path, width, height, fps, duration
    );
    Ok(())
}

pub(crate) fn cmd_add_comp(
    project_path: &str,
    name: &str,
    width: u32,
    height: u32,
    fps: u32,
    duration: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    const MAX_DIMENSION: u32 = kagari_vfx::core::software_renderer::MAX_RENDER_DIMENSION;
    if name.trim().is_empty() {
        return Err("--name must not be empty".into());
    }
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(format!("--width/--height must be between 1 and {MAX_DIMENSION}").into());
    }
    if fps == 0 {
        return Err("--fps must be at least 1".into());
    }
    if duration == 0 {
        return Err("--duration must be at least 1 frame".into());
    }
    if kagari_vfx::core::production_document::ProductionDocument::MAX_COMPOSITION_FRAMES < duration
    {
        return Err(format!(
            "--duration exceeds the supported maximum of {} frames",
            kagari_vfx::core::production_document::ProductionDocument::MAX_COMPOSITION_FRAMES
        )
        .into());
    }
    let mut project = load_project(project_path)?;
    if project.compositions.iter().any(|c| c.name == name) {
        return Err(format!("Composition '{name}' already exists").into());
    }
    let mut comp = kagari_vfx::core::timeline::Composition::new(
        project.next_composition_id("comp"),
        name.to_string(),
        width,
        height,
        fps,
        duration,
    );
    comp.background_color = project
        .compositions
        .first()
        .map(|first| first.background_color)
        .unwrap_or([0.05, 0.05, 0.08, 1.0]);
    let index = project.compositions.len();
    project.compositions.push(comp);
    // AE activates the freshly created composition.
    project.active_composition_idx = index;
    save_project(project_path, &project)?;
    eprintln!(
        "Created composition '{name}' (index {index}) in {}: {}x{} @ {}fps, {} frames",
        project_path, width, height, fps, duration
    );
    Ok(())
}

pub(super) fn cmd_add_layer(
    project_path: &str,
    name: &str,
    comp_ref: Option<&str>,
    kind: &str,
    content: Option<&str>,
    in_frame: u32,
    out_frame: Option<u32>,
) -> Result<(), Box<dyn std::error::Error>> {
    // PreComp existence is checked before the mutable comp borrow below.
    // A valid name is rewritten to the target's id: save-time validation only
    // matches ids, and stable ids survive renames (AE behaves the same).
    let is_precomp = kind.eq_ignore_ascii_case("precomp") || kind.eq_ignore_ascii_case("comp");
    let mut project = load_project(project_path)?;
    let mut content_owned = content.map(str::to_owned);
    if is_precomp {
        let target = content_owned
            .clone()
            .ok_or("PreComp layer requires --content <comp_name_or_id>")?;
        // AE と同様に、存在しない precomp 参照は作らせない（validate で後から
        // 見付かるより、作った瞬間に気付けた方が良い）。
        let target_comp = project
            .compositions
            .iter()
            .find(|c| c.id == target || c.name == target)
            .ok_or_else(|| {
                format!("PreComp target '{target}' not found in project compositions")
            })?;
        if Some(target_comp.id.as_str()) == comp_ref {
            return Err("A composition cannot contain a precomp layer of itself".into());
        }
        content_owned = Some(target_comp.id.clone());
    }
    let comp = find_comp_mut(&mut project, comp_ref)?;
    if is_precomp && content_owned.as_deref() == Some(comp.id.as_str()) {
        // comp_ref may have addressed the composition by name.
        return Err("A composition cannot contain a precomp layer of itself".into());
    }
    let dur = out_frame.unwrap_or(comp.duration_frames);
    // Unique even after layers were removed (a bare layers.len() index would
    // collide with existing ids and break parents/precomp targeting).
    let layer_id = comp.next_layer_id("layer");

    let layer_type = match kind.to_lowercase().as_str() {
        "text" => {
            let text_val = content.unwrap_or("New Text");
            LayerType::Text {
                text: text_val.to_string(),
                font_size: 64,
                color: [1.0, 1.0, 1.0, 1.0],
                font_family: "Inter".to_string(),
                tracking: 0.0,
                leading: 1.2,
                align: 1, // Center
                stroke_color: [0.0, 0.0, 0.0, 0.0],
                stroke_width: 0.0,
                text_on_path: false,
                vertical: false,
            }
        }
        "image" => {
            let path_val = content.ok_or("Image layer requires --content <file_path>")?;
            LayerType::Image {
                path: path_val.to_string(),
            }
        }
        "video" => {
            let source_val = content.ok_or("Video layer requires --content <source_file>")?;
            LayerType::Video {
                source: source_val.to_string(),
                frames_dir: String::new(),
                frame_count: dur,
                audio_wav: None,
                audio_volume: kagari_vfx::core::property::Animatable::new_constant(0.0),
                speed: 1.0,
            }
        }
        "solid" => {
            let mut col = [0.2, 0.2, 0.2, 1.0];
            if let Some(c_str) = content {
                let parts = parse_finite_components(c_str, "Solid color")?;
                if !matches!(parts.len(), 3 | 4) {
                    return Err("Solid color requires 'r,g,b' or 'r,g,b,a'".into());
                }
                col[..parts.len()].copy_from_slice(&parts);
            }
            LayerType::Solid { color: col }
        }
        "null" => LayerType::Null,
        "precomp" | "comp" => {
            // Existence validated and name→id rewritten before the borrow.
            LayerType::PreComp {
                comp_id: content_owned
                    .clone()
                    .ok_or("PreComp layer requires --content <comp_name_or_id>")?,
            }
        }
        "audio" => {
            let path_val = content.ok_or("Audio layer requires --content <audio_file_path>")?;
            LayerType::Audio {
                path: path_val.to_string(),
                volume: kagari_vfx::core::property::Animatable::new_constant(1.0),
            }
        }
        other => {
            return Err(format!(
            "Unsupported layer kind '{}'. Use text, image, solid, video, null, precomp, or audio.",
            other
        )
            .into())
        }
    };

    // Keep invariants the document validation enforces on save.
    if out_frame.is_some_and(|out| out > comp.duration_frames) {
        return Err(format!(
            "Out-frame {} is beyond the composition duration ({} frames)",
            out_frame.unwrap(),
            comp.duration_frames
        )
        .into());
    }
    if in_frame >= dur {
        return Err(format!("In-frame {in_frame} must be before out-frame {dur}").into());
    }

    let mut layer = Layer::new(layer_id, name.to_string(), layer_type, dur);
    layer.in_frame = in_frame;
    layer.out_frame = dur;
    layer.transform.position = kagari_vfx::core::property::Animatable::new_constant([
        comp.width as f32 * 0.5,
        comp.height as f32 * 0.5,
    ]);

    // Warn (don't block — offline media is legal) when the referenced media
    // does not exist next to the project or in the current directory.
    let media_path = match &layer.layer_type {
        LayerType::Image { path } | LayerType::Audio { path, .. } => Some(path),
        LayerType::Video { source, .. } => Some(source),
        _ => None,
    };
    if let Some(media_path) = media_path {
        let raw = std::path::Path::new(media_path);
        let resolved = if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            std::path::Path::new(project_path)
                .parent()
                .map(|base| base.join(raw))
                .unwrap_or_else(|| raw.to_path_buf())
        };
        if !resolved.exists() {
            eprintln!("Warning: media file not found: {media_path}");
        }
    }

    let comp_name = comp.name.clone();
    comp.add_layer(layer);

    save_project(project_path, &project)?;
    eprintln!(
        "Added layer '{}' ({}) to '{}' in {}",
        name, kind, comp_name, project_path
    );
    Ok(())
}

pub(crate) fn find_comp_mut<'a>(
    project: &'a mut Project,
    comp_ref: Option<&str>,
) -> Result<&'a mut Composition, Box<dyn std::error::Error>> {
    if let Some(target) = comp_ref {
        if let Ok(idx) = target.parse::<usize>() {
            return project
                .compositions
                .get_mut(idx)
                .ok_or_else(|| format!("Composition index {idx} not found").into());
        }
        return project
            .compositions
            .iter_mut()
            .find(|c| c.name == target || c.id == target)
            .ok_or_else(|| format!("Composition '{target}' not found").into());
    }
    let idx = if project.active_composition_idx < project.compositions.len() {
        project.active_composition_idx
    } else {
        0
    };
    project
        .compositions
        .get_mut(idx)
        .ok_or_else(|| "Project contains no compositions".into())
}

#[allow(clippy::too_many_arguments)]

pub(super) fn cmd_add_effect(
    project_path: &str,
    layer_ref: &str,
    comp_ref: Option<&str>,
    kind: &str,
    param: Option<f32>,
) -> Result<(), Box<dyn std::error::Error>> {
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::{Effect, EffectType};

    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;
    let layer = comp
        .layers
        .iter_mut()
        .find(|l| l.name == layer_ref || l.id == layer_ref)
        .ok_or_else(|| {
            format!(
                "Layer '{layer_ref}' not found in composition '{}'",
                comp.name
            )
        })?;

    let effect_id = format!("eff_{}_{}", layer.effects.len(), kind);
    let val = param.unwrap_or(10.0);
    if !val.is_finite() {
        return Err("--param must be a finite number".into());
    }

    let (name, effect_type) = match kind.to_lowercase().replace(['-', '_'], "").as_str() {
        "blur" | "gaussianblur" => (
            "Gaussian Blur".to_string(),
            EffectType::GaussianBlur {
                // A negative radius is meaningless and can poison the renderer.
                blur_radius: Animatable::new_constant(val.max(0.0)),
            },
        ),
        "glow" => (
            "Glow".to_string(),
            EffectType::Glow {
                threshold: Animatable::new_constant(0.6),
                radius: Animatable::new_constant(val.max(1.0)),
                intensity: Animatable::new_constant(1.5),
                color: Animatable::new_constant([1.0, 1.0, 1.0, 1.0]),
            },
        ),
        "dropshadow" | "shadow" => (
            "Drop Shadow".to_string(),
            EffectType::DropShadow {
                color: Animatable::new_constant([0.0, 0.0, 0.0, 1.0]),
                opacity: Animatable::new_constant(75.0),
                direction: Animatable::new_constant(135.0),
                distance: Animatable::new_constant(val.max(0.0)),
                softness: Animatable::new_constant(10.0),
            },
        ),
        "vignette" => (
            "Vignette".to_string(),
            EffectType::Vignette {
                intensity: Animatable::new_constant(val),
                roundness: Animatable::new_constant(50.0),
                feather: Animatable::new_constant(50.0),
                color: Animatable::new_constant([0.0, 0.0, 0.0, 1.0]),
            },
        ),
        "tint" | "colortint" => (
            "Color Tint".to_string(),
            EffectType::ColorTint {
                color: Animatable::new_constant([1.0, 0.8, 0.4, 1.0]),
                intensity: Animatable::new_constant(val / 100.0),
            },
        ),
        "chromaticaberration" | "aberration" => (
            "Chromatic Aberration".to_string(),
            EffectType::ChromaticAberration {
                shift_r: Animatable::new_constant(val),
                shift_b: Animatable::new_constant(-val),
                edge_falloff: Animatable::new_constant(1.0),
                iris_linked: true,
            },
        ),
        other => {
            return Err(format!("Unknown effect kind '{}'. Valid: blur, glow, shadow, vignette, tint, chromatic_aberration", other).into());
        }
    };

    let effect = Effect {
        id: effect_id,
        name,
        effect_type,
        enabled: true,
    };
    let effect_name = effect.name.clone();
    let layer_name = layer.name.clone();
    layer.effects.push(effect);

    save_project(project_path, &project)?;
    eprintln!(
        "Added effect '{}' ({}) to layer '{}' in {}",
        effect_name, kind, layer_name, project_path
    );
    Ok(())
}

pub(super) fn cmd_trim(
    project_path: &str,
    layer_ref: &str,
    comp_ref: Option<&str>,
    in_frame: Option<u32>,
    out_frame: Option<u32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;
    let layer = comp
        .layers
        .iter_mut()
        .find(|l| l.name == layer_ref || l.id == layer_ref)
        .ok_or_else(|| {
            format!(
                "Layer '{layer_ref}' not found in composition '{}'",
                comp.name
            )
        })?;

    if let Some(inf) = in_frame {
        layer.in_frame = inf;
    }
    if let Some(outf) = out_frame {
        layer.out_frame = outf;
    }

    // Keep invariants the document validation enforces on save, so a bad trim
    // fails here with a clear message instead of bricking the project file.
    if layer.in_frame >= layer.out_frame {
        return Err(format!(
            "Trim would leave an empty span ({}..={}); in-frame must be before out-frame",
            layer.in_frame, layer.out_frame
        )
        .into());
    }
    if layer.out_frame > comp.duration_frames {
        return Err(format!(
            "Out-frame {} is beyond the composition duration ({} frames)",
            layer.out_frame, comp.duration_frames
        )
        .into());
    }

    let layer_name = layer.name.clone();
    let in_f = layer.in_frame;
    let out_f = layer.out_frame;

    save_project(project_path, &project)?;
    eprintln!(
        "Trimmed layer '{}' span to {}..={} in {}",
        layer_name, in_f, out_f, project_path
    );
    Ok(())
}

pub(super) fn cmd_parent(
    project_path: &str,
    child_ref: &str,
    parent_ref: &str,
    comp_ref: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;

    let child_idx = comp
        .layers
        .iter()
        .position(|l| l.name == child_ref || l.id == child_ref)
        .ok_or_else(|| {
            format!(
                "Child layer '{child_ref}' not found in composition '{}'",
                comp.name
            )
        })?;

    let child_name = comp.layers[child_idx].name.clone();

    if parent_ref.eq_ignore_ascii_case("none") {
        comp.layers[child_idx].parent_id = None;
        save_project(project_path, &project)?;
        eprintln!("Unparented layer '{}' in {}", child_name, project_path);
        return Ok(());
    }

    let parent_layer = comp
        .layers
        .iter()
        .find(|l| l.name == parent_ref || l.id == parent_ref)
        .ok_or_else(|| {
            format!(
                "Parent layer '{parent_ref}' not found in composition '{}'",
                comp.name
            )
        })?;

    let parent_id = parent_layer.id.clone();
    let parent_name = parent_layer.name.clone();
    let child_id = comp.layers[child_idx].id.clone();

    if parent_id == child_id {
        return Err("A layer cannot be parented to itself".into());
    }

    // Reject cycles: walking the parent chain from the new parent must never
    // reach the child, otherwise transforms would recurse forever.
    {
        let mut visited = std::collections::HashSet::new();
        let mut current_id = parent_id.clone();
        loop {
            if current_id == child_id {
                return Err(format!(
                    "Parenting '{}' to '{}' would create a parent cycle",
                    child_name, parent_name
                )
                .into());
            }
            if !visited.insert(current_id.clone()) {
                break; // already-cyclic chain in a corrupt project; stop here
            }
            match comp.layers.iter().find(|l| l.id == current_id) {
                Some(layer) => match &layer.parent_id {
                    Some(next) => current_id = next.clone(),
                    None => break,
                },
                None => break,
            }
        }
    }

    comp.layers[child_idx].parent_id = Some(parent_id);
    save_project(project_path, &project)?;
    eprintln!(
        "Parented layer '{}' → '{}' in {}",
        child_name, parent_name, project_path
    );
    Ok(())
}

pub(super) fn cmd_matte(
    project_path: &str,
    layer_ref: &str,
    mode_str: &str,
    source_ref: Option<&str>,
    comp_ref: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    use kagari_vfx::core::timeline::TrackMatteMode;

    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;

    let layer_idx = comp
        .layers
        .iter()
        .position(|l| l.name == layer_ref || l.id == layer_ref)
        .ok_or_else(|| {
            format!(
                "Layer '{layer_ref}' not found in composition '{}'",
                comp.name
            )
        })?;

    let mode = match mode_str.to_lowercase().replace(['-', '_'], "").as_str() {
        "none" => TrackMatteMode::None,
        "alpha" | "alphamatte" => TrackMatteMode::AlphaMatte,
        "alphainv" | "alphamatteinverted" | "alphainverted" => TrackMatteMode::AlphaMatteInverted,
        "luma" | "lumamatte" => TrackMatteMode::LumaMatte,
        "lumainv" | "lumamatteinverted" | "lumainverted" => TrackMatteMode::LumaMatteInverted,
        other => {
            return Err(format!(
                "Unknown matte mode '{other}'. Valid: alpha, alpha-inv, luma, luma-inv, none"
            )
            .into())
        }
    };

    let source_id = if let Some(s) = source_ref {
        let src_layer = comp
            .layers
            .iter()
            .find(|l| l.name == s || l.id == s)
            .ok_or_else(|| {
                format!(
                    "Source matte layer '{s}' not found in composition '{}'",
                    comp.name
                )
            })?;
        Some(src_layer.id.clone())
    } else {
        None
    };

    // Invariants: a matte mode needs a source, and a layer cannot be its own
    // matte source (the renderer would read its own alpha/luma recursively).
    if mode != TrackMatteMode::None && source_id.is_none() {
        return Err(
            "Track matte mode requires --source <layer> (use 'none' to clear the matte)".into(),
        );
    }
    if source_id.as_deref() == Some(comp.layers[layer_idx].id.as_str()) {
        return Err("A layer cannot use itself as its track matte source".into());
    }

    let layer_name = comp.layers[layer_idx].name.clone();
    comp.layers[layer_idx].track_matte = mode;
    comp.layers[layer_idx].track_matte_layer_id = source_id.clone();

    save_project(project_path, &project)?;
    eprintln!(
        "Set Track Matte on '{}': mode={:?}, source={:?} in {}",
        layer_name, mode, source_id, project_path
    );
    Ok(())
}
