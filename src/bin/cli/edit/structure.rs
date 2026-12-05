use super::*;

/// Delete a layer from a composition. References held by other layers
/// (parents, track mattes) are cleared with a warning, mirroring what the
/// Studio does, so the saved project never dangles.
pub(crate) fn cmd_delete_layer(
    project_path: &str,
    layer_ref: &str,
    comp_ref: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;
    let index = comp
        .layers
        .iter()
        .position(|l| l.name == layer_ref || l.id == layer_ref)
        .ok_or_else(|| {
            format!(
                "Layer '{layer_ref}' not found in composition '{}'",
                comp.name
            )
        })?;
    let comp_name = comp.name.clone();
    let (layer_id, layer_name) = {
        let layer = &comp.layers[index];
        (layer.id.clone(), layer.name.clone())
    };

    let mut orphaned_children = Vec::new();
    let mut orphaned_mattes = Vec::new();
    for other in &comp.layers {
        if other.id == layer_id {
            continue;
        }
        if other.parent_id.as_deref() == Some(layer_id.as_str()) {
            orphaned_children.push(other.name.clone());
        }
        if other.track_matte_layer_id.as_deref() == Some(layer_id.as_str()) {
            orphaned_mattes.push(other.name.clone());
        }
    }

    comp.remove_layer_at(index);
    for other in &mut comp.layers {
        if other.parent_id.as_deref() == Some(layer_id.as_str()) {
            other.parent_id = None;
        }
        if other.track_matte_layer_id.as_deref() == Some(layer_id.as_str()) {
            other.track_matte_layer_id = None;
            other.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
        }
    }

    if !orphaned_children.is_empty() {
        eprintln!(
            "Warning: cleared parent reference from: {}",
            orphaned_children.join(", ")
        );
    }
    if !orphaned_mattes.is_empty() {
        eprintln!(
            "Warning: cleared track matte reference from: {}",
            orphaned_mattes.join(", ")
        );
    }

    drop(comp);
    save_project(project_path, &project)?;
    eprintln!("Deleted layer '{layer_name}' from '{comp_name}'");
    Ok(())
}

/// Duplicate a layer in place (AE Ctrl+D): a fresh id, a " copy" name, and
/// cleared parent/track-matte references so the copy is self-contained.
pub(crate) fn cmd_duplicate_layer(
    project_path: &str,
    layer_ref: &str,
    comp_ref: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;
    let comp_name = comp.name.clone();
    let index = comp
        .layers
        .iter()
        .position(|l| l.name == layer_ref || l.id == layer_ref)
        .ok_or_else(|| {
            format!(
                "Layer '{layer_ref}' not found in composition '{}'",
                comp_name
            )
        })?;

    let mut duplicate = comp.layers[index].clone();
    duplicate.id = comp.next_layer_id("layer_copy");
    duplicate.name = format!("{} copy", duplicate.name);
    duplicate.parent_id = None;
    duplicate.track_matte_layer_id = None;
    duplicate.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
    let duplicate_name = duplicate.name.clone();
    comp.layers.insert(index + 1, duplicate);
    drop(comp);

    save_project(project_path, &project)?;
    eprintln!("Duplicated layer '{layer_ref}' as '{duplicate_name}' in '{comp_name}'");
    Ok(())
}

/// Add a timeline marker (AE: `*` on the numpad) to a composition, or to a
/// layer when `--layer` is given.
pub(crate) fn cmd_marker(
    project_path: &str,
    frame: u32,
    comment: &str,
    layer_ref: Option<&str>,
    comp_ref: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    if comment.trim().is_empty() {
        return Err("--comment must not be empty".into());
    }
    let mut project = load_project(project_path)?;
    let comp = find_comp_mut(&mut project, comp_ref)?;
    let comp_name = comp.name.clone();
    let last_frame = comp.duration_frames.saturating_sub(1);
    if frame > last_frame {
        return Err(format!(
            "Marker frame {frame} is outside composition '{comp_name}' (0..={last_frame})"
        )
        .into());
    }
    // AE's classic yellow marker color.
    let marker = kagari_vfx::core::timeline::TimelineMarker {
        frame,
        label: comment.to_string(),
        color: [0.95, 0.75, 0.1],
    };
    if let Some(layer_ref) = layer_ref {
        let (layer, layer_name) = {
            let found = comp
                .layers
                .iter_mut()
                .find(|l| l.name == layer_ref || l.id == layer_ref);
            let name = found.as_ref().map(|l| l.name.clone());
            (found, name)
        };
        let layer = layer
            .ok_or_else(|| format!("Layer '{layer_ref}' not found in composition '{comp_name}'"))?;
        let layer_name = layer_name.unwrap_or_else(|| layer.name.clone());
        layer.markers.push(marker);
        drop(comp);
        save_project(project_path, &project)?;
        eprintln!("Added layer marker at frame {frame} to '{layer_name}' in '{comp_name}'");
    } else {
        comp.markers.push(marker);
        drop(comp);
        save_project(project_path, &project)?;
        eprintln!("Added composition marker at frame {frame} to '{comp_name}'");
    }
    Ok(())
}
