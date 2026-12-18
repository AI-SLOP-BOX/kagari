//! Resolve relative media paths inside a [`Project`] against a base directory.
//!
//! The image cache, WAV decoder and LUT reader all open media with the raw
//! string stored in the project, i.e. relative to the *process CWD*. Projects
//! written by Collect Files (and hand-edited projects) instead use paths that
//! are relative to the *project file*. Hydrating those to absolute paths right
//! after loading makes rendering/QC/export behave the same no matter where the
//! CLI is invoked from, while leaving absolute paths — and relative paths that
//! only resolve against the CWD — untouched, so no existing workflow regresses.
//!
//! Only read-only, media-consuming commands should hydrate. Commands that save
//! the project back must not, otherwise Collect Files' portable relative
//! layouts would be rewritten to absolute paths.

use crate::core::timeline::{EffectType, LayerType, Project, ProjectItemType};
use std::path::Path;

/// Rewrite `value` to an absolute path anchored at `base_dir` when it is a
/// relative path that actually exists there. Values that are absolute, empty,
/// contain `..` traversal (audio path validation rejects those anyway) or do
/// not resolve under `base_dir` are left untouched.
fn hydrate(value: &mut String, base_dir: &Path) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return;
    }
    let raw = Path::new(trimmed);
    if raw.is_absolute() {
        return;
    }
    if raw
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return;
    }
    let candidate = base_dir.join(raw);
    if candidate.exists() {
        *value = candidate.to_string_lossy().into_owned();
    }
}

fn hydrate_composition(comp: &mut crate::core::timeline::Composition, base_dir: &Path) {
    for layer in &mut comp.layers {
        match &mut layer.layer_type {
            LayerType::Image { path } | LayerType::Audio { path, .. } => {
                hydrate(path, base_dir);
            }
            LayerType::Model3D { path } => hydrate(path, base_dir),
            LayerType::Video {
                source,
                frames_dir,
                audio_wav,
                ..
            } => {
                hydrate(source, base_dir);
                hydrate(frames_dir, base_dir);
                if let Some(wav) = audio_wav {
                    hydrate(wav, base_dir);
                }
            }
            _ => {}
        }
        for effect in &mut layer.effects {
            if let EffectType::ColorGradeLUT { lut_path, .. } = &mut effect.effect_type {
                hydrate(lut_path, base_dir);
            }
        }
    }
    for child in &mut comp.sub_compositions {
        hydrate_composition(child, base_dir);
    }
}

/// Resolve every relative media path in `project` against `base_dir` (the
/// project file's directory). Idempotent: already-absolute paths are kept.
pub fn resolve_relative_media_paths(project: &mut Project, base_dir: &Path) {
    for comp in &mut project.compositions {
        hydrate_composition(comp, base_dir);
    }
    for asset in &mut project.assets {
        match &mut asset.item_type {
            ProjectItemType::Image { path, .. }
            | ProjectItemType::Model3D { path }
            | ProjectItemType::Video { path, .. }
            | ProjectItemType::Audio { path, .. } => hydrate(path, base_dir),
            _ => {}
        }
    }
}

/// Rewrite absolute media paths that live under `base_dir` to project-relative
/// form so saved projects stay portable. Paths outside `base_dir` (and any
/// relative form that would need `..`) are kept as-is. Inverse of
/// [`resolve_relative_media_paths`]; used by the Studio save path.
pub fn relativize_media_paths_under(project: &mut Project, base_dir: &Path) {
    let base = match base_dir.canonicalize() {
        Ok(base) => base,
        Err(_) => return,
    };
    let mut rewrite = |value: &mut String| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return;
        }
        let raw = Path::new(trimmed);
        let absolute = match raw.canonicalize() {
            Ok(absolute) => absolute,
            // Non-existent media cannot be canonicalized; try a lexical join
            // with the base so newly created files still relativize.
            Err(_) => {
                if raw.is_absolute() {
                    raw.to_path_buf()
                } else {
                    return; // already relative
                }
            }
        };
        if let Ok(relative) = absolute.strip_prefix(&base) {
            let relative = relative.to_string_lossy().into_owned();
            if !relative.is_empty() {
                *value = relative;
            }
        }
    };
    for comp in &mut project.compositions {
        relativize_composition(comp, &mut rewrite);
    }
    for asset in &mut project.assets {
        match &mut asset.item_type {
            ProjectItemType::Image { path, .. }
            | ProjectItemType::Model3D { path }
            | ProjectItemType::Video { path, .. }
            | ProjectItemType::Audio { path, .. } => rewrite(path),
            _ => {}
        }
    }
}

fn relativize_composition(
    comp: &mut crate::core::timeline::Composition,
    rewrite: &mut dyn FnMut(&mut String),
) {
    for layer in &mut comp.layers {
        match &mut layer.layer_type {
            LayerType::Image { path } | LayerType::Audio { path, .. } => rewrite(path),
            LayerType::Model3D { path } => rewrite(path),
            LayerType::Video {
                source,
                frames_dir,
                audio_wav,
                ..
            } => {
                rewrite(source);
                rewrite(frames_dir);
                if let Some(wav) = audio_wav {
                    rewrite(wav);
                }
            }
            _ => {}
        }
        for effect in &mut layer.effects {
            if let EffectType::ColorGradeLUT { lut_path, .. } = &mut effect.effect_type {
                rewrite(lut_path);
            }
        }
    }
    for child in &mut comp.sub_compositions {
        relativize_composition(child, rewrite);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::{Composition, Layer};

    fn project_with_image(path: &str) -> Project {
        let mut comp = Composition::new("c".into(), "C".into(), 16, 16, 30, 1);
        comp.layers.push(Layer::new(
            "img".into(),
            "Img".into(),
            LayerType::Image {
                path: path.to_owned(),
            },
            1,
        ));
        Project {
            compositions: vec![comp],
            ..Default::default()
        }
    }

    #[test]
    fn relative_media_paths_hydrate_against_the_project_dir() {
        let dir = std::env::temp_dir().join(format!("kagari_media_paths_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bg.png"), b"stub").unwrap();

        let mut project = project_with_image("bg.png");
        resolve_relative_media_paths(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, &dir.join("bg.png").to_string_lossy().into_owned());

        // Absolute and unresolvable relative paths stay untouched.
        let absolute = dir.join("bg.png").to_string_lossy().into_owned();
        let mut project = project_with_image(&absolute);
        resolve_relative_media_paths(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, &absolute);

        let mut project = project_with_image("does_not_exist.png");
        resolve_relative_media_paths(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, "does_not_exist.png");

        let mut project = project_with_image("../bg.png");
        resolve_relative_media_paths(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, "../bg.png");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn absolute_media_paths_inside_the_project_dir_relativize_on_save() {
        let dir = std::env::temp_dir().join(format!("kagari_media_rel_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bg.png"), b"stub").unwrap();
        let outside = std::env::temp_dir().join("kagari_media_outside.png");
        std::fs::write(&outside, b"stub").unwrap();

        let inside = dir.join("bg.png").to_string_lossy().into_owned();
        let mut project = project_with_image(&inside);
        resolve_relative_media_paths(&mut project, &dir); // already absolute
        relativize_media_paths_under(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, "bg.png");

        // Media outside the project dir stays absolute.
        let mut project = project_with_image(&outside.to_string_lossy());
        relativize_media_paths_under(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, &outside.to_string_lossy().into_owned());

        // Relative input stays relative.
        let mut project = project_with_image("assets/bg.png");
        relativize_media_paths_under(&mut project, &dir);
        let LayerType::Image { path } = &project.compositions[0].layers[0].layer_type else {
            panic!("expected image layer");
        };
        assert_eq!(path, "assets/bg.png");

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(&outside);
    }
}
