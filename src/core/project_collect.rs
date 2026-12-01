//! Collect Project Files packager for portable handoff & Git self-contained repos.

use crate::core::project_migration::save_project_atomic_from;
use crate::core::timeline::{LayerType, Project, ProjectItemType};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectFilesReport {
    pub copied_assets: usize,
    pub missing_assets: usize,
    pub project_file: PathBuf,
}

fn copy_into_footage(
    src: &str,
    footage_dir: &Path,
    copied_map: &mut HashMap<String, String>,
    copied_assets: &mut usize,
    missing_assets: &mut usize,
) -> Option<String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(existing_rel) = copied_map.get(trimmed) {
        return Some(existing_rel.clone());
    }
    let src_path = Path::new(trimmed);
    if !src_path.is_file() {
        *missing_assets += 1;
        return None;
    }
    let file_name = src_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("asset.bin");
    let mut dest_name = file_name.to_owned();
    let mut counter = 1usize;
    while footage_dir.join(&dest_name).exists() {
        let stem = Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("asset");
        let ext = Path::new(file_name)
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        dest_name = format!("{stem}_{counter}{ext}");
        counter += 1;
    }
    let dest_path = footage_dir.join(&dest_name);
    if std::fs::copy(src_path, &dest_path).is_ok() {
        let rel = format!("footage/{dest_name}");
        copied_map.insert(trimmed.to_owned(), rel.clone());
        *copied_assets += 1;
        return Some(rel);
    }
    *missing_assets += 1;
    None
}

pub fn collect_project_files(
    project: &Project,
    source_project_path: Option<&Path>,
    dest_dir: &Path,
    project_filename: &str,
) -> Result<CollectFilesReport, String> {
    let footage_dir = dest_dir.join("footage");
    std::fs::create_dir_all(&footage_dir).map_err(|e| format!("収集フォルダ作成失敗: {e}"))?;

    let mut collected = project.clone();
    let mut copied_map = HashMap::new();
    let mut copied_assets = 0usize;
    let mut missing_assets = 0usize;

    for item in &mut collected.assets {
        match &mut item.item_type {
            ProjectItemType::Image { path, .. }
            | ProjectItemType::Audio { path, .. }
            | ProjectItemType::Video { path, .. }
            | ProjectItemType::Model3D { path, .. } => {
                if let Some(rel) = copy_into_footage(
                    path,
                    &footage_dir,
                    &mut copied_map,
                    &mut copied_assets,
                    &mut missing_assets,
                ) {
                    *path = rel;
                }
            }
            _ => {}
        }
    }

    for comp in &mut collected.compositions {
        for layer in &mut comp.layers {
            match &mut layer.layer_type {
                LayerType::Image { path }
                | LayerType::Audio { path, .. }
                | LayerType::Model3D { path, .. }
                | LayerType::Video { source: path, .. } => {
                    if let Some(rel) = copy_into_footage(
                        path,
                        &footage_dir,
                        &mut copied_map,
                        &mut copied_assets,
                        &mut missing_assets,
                    ) {
                        *path = rel;
                    }
                }
                _ => {}
            }
        }
    }

    let safe_name = if project_filename.trim().is_empty() {
        "project.json"
    } else {
        project_filename.trim()
    };
    let project_file = dest_dir.join(safe_name);
    save_project_atomic_from(&collected, source_project_path, &project_file)?;
    Ok(CollectFilesReport {
        copied_assets,
        missing_assets,
        project_file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::{Animatable, Layer};

    #[test]
    fn collect_project_files_copies_media_and_rewrites_to_relative_footage_paths() {
        let root = std::env::temp_dir().join(format!("kagari_collect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src_dir = root.join("src_media");
        let dest_dir = root.join("collected");
        std::fs::create_dir_all(&src_dir).unwrap();

        let img_path = src_dir.join("hero.png");
        let wav_path = src_dir.join("bgm.wav");
        std::fs::write(&img_path, b"PNG_FAKE_BYTES").unwrap();
        std::fs::write(&wav_path, b"WAV_FAKE_BYTES").unwrap();

        let mut proj = Project::default();
        proj.active_composition_mut().layers.push(Layer::new(
            "l1".to_owned(),
            "Hero".to_owned(),
            LayerType::Image {
                path: img_path.to_string_lossy().into_owned(),
            },
            120,
        ));
        proj.active_composition_mut().layers.push(Layer::new(
            "l2".to_owned(),
            "BGM".to_owned(),
            LayerType::Audio {
                path: wav_path.to_string_lossy().into_owned(),
                volume: Animatable::new_constant(0.0),
            },
            120,
        ));

        let report = collect_project_files(&proj, None, &dest_dir, "bundle.json").unwrap();
        assert!(report.copied_assets >= 2);
        assert!(dest_dir.join("footage/hero.png").exists());
        assert!(dest_dir.join("footage/bgm.wav").exists());
        assert!(report.project_file.exists());

        let saved = crate::core::project_migration::load_project_migrated(
            &std::fs::read_to_string(&report.project_file).unwrap(),
        )
        .unwrap();
        let hero_layer = saved
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == "l1")
            .unwrap();
        match &hero_layer.layer_type {
            LayerType::Image { path } => assert_eq!(path, "footage/hero.png"),
            other => panic!("unexpected layer: {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}
