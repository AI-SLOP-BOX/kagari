//! Collect Project Files packager for portable handoff & Git self-contained repos.

use crate::core::project_migration::save_project_atomic_from;
use crate::core::timeline::{Composition, EffectType, LayerType, Project, ProjectItemType};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CollectFilesReport {
    pub copied_assets: usize,
    pub missing_assets: usize,
    pub project_file: PathBuf,
}

fn copy_into_footage(
    src: &str,
    source_base_dir: Option<&Path>,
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
    let raw_path = Path::new(trimmed);
    let resolved_path = if raw_path.is_relative() {
        if let Some(base) = source_base_dir {
            let candidate = base.join(raw_path);
            if candidate.is_file() {
                candidate
            } else {
                raw_path.to_path_buf()
            }
        } else {
            raw_path.to_path_buf()
        }
    } else {
        raw_path.to_path_buf()
    };
    if !resolved_path.is_file() {
        *missing_assets += 1;
        return None;
    }
    let file_name = resolved_path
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
    if std::fs::copy(&resolved_path, &dest_path).is_ok() {
        let rel = format!("footage/{dest_name}");
        copied_map.insert(trimmed.to_owned(), rel.clone());
        *copied_assets += 1;
        return Some(rel);
    }
    *missing_assets += 1;
    None
}

/// Copies a directory tree (typically a pre-extracted frame cache) into `dest`.
fn copy_dir_tree(src: &Path, dest: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(src) else {
        return 0;
    };
    let mut copied = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            let child = dest.join(&name);
            if std::fs::create_dir_all(&child).is_ok() {
                copied += copy_dir_tree(&path, &child);
            }
        } else if path.is_file() && std::fs::copy(&path, dest.join(&name)).is_ok() {
            copied += 1;
        }
    }
    copied
}

fn collect_composition(
    composition: &mut Composition,
    source_base_dir: Option<&Path>,
    footage_dir: &Path,
    copied_map: &mut HashMap<String, String>,
    copied_assets: &mut usize,
    missing_assets: &mut usize,
    depth: usize,
) {
    if depth > 32 {
        *missing_assets += 1;
        return;
    }
    for layer in &mut composition.layers {
        match &mut layer.layer_type {
            LayerType::Image { path }
            | LayerType::Audio { path, .. }
            | LayerType::Model3D { path, .. } => {
                if let Some(rel) = copy_into_footage(
                    path,
                    source_base_dir,
                    footage_dir,
                    copied_map,
                    copied_assets,
                    missing_assets,
                ) {
                    *path = rel;
                }
            }
            LayerType::Video {
                source,
                frames_dir,
                audio_wav,
                ..
            } => {
                if let Some(rel) = copy_into_footage(
                    source,
                    source_base_dir,
                    footage_dir,
                    copied_map,
                    copied_assets,
                    missing_assets,
                ) {
                    *source = rel;
                }
                if let Some(wav) = audio_wav {
                    if let Some(rel) = copy_into_footage(
                        wav,
                        source_base_dir,
                        footage_dir,
                        copied_map,
                        copied_assets,
                        missing_assets,
                    ) {
                        *wav = rel;
                    }
                }
                // The renderer samples frames_dir, not source; carry the cache.
                let trimmed = frames_dir.trim();
                if !trimmed.is_empty() {
                    let raw = Path::new(trimmed);
                    let resolved = if raw.is_relative() {
                        source_base_dir
                            .map(|base| base.join(raw))
                            .unwrap_or_else(|| raw.to_path_buf())
                    } else {
                        raw.to_path_buf()
                    };
                    if resolved.is_dir() {
                        let name = resolved
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("frames")
                            .to_owned();
                        let mut dest_name = name.clone();
                        let mut counter = 1usize;
                        while footage_dir.join(&dest_name).exists() {
                            dest_name = format!("{name}_{counter}");
                            counter += 1;
                        }
                        let dest = footage_dir.join(&dest_name);
                        if std::fs::create_dir_all(&dest).is_ok() {
                            *copied_assets += copy_dir_tree(&resolved, &dest);
                            *frames_dir = format!("footage/{dest_name}");
                        }
                    }
                }
            }
            _ => {}
        }
        for effect in &mut layer.effects {
            if let EffectType::ColorGradeLUT { lut_path, .. } = &mut effect.effect_type {
                if let Some(rel) = copy_into_footage(
                    lut_path,
                    source_base_dir,
                    footage_dir,
                    copied_map,
                    copied_assets,
                    missing_assets,
                ) {
                    *lut_path = rel;
                }
            }
        }
    }
    for child in &mut composition.sub_compositions {
        collect_composition(
            child,
            source_base_dir,
            footage_dir,
            copied_map,
            copied_assets,
            missing_assets,
            depth + 1,
        );
    }
}

pub fn collect_project_files(
    project: &Project,
    source_project_path: Option<&Path>,
    dest_dir: &Path,
    project_filename: &str,
) -> Result<CollectFilesReport, String> {
    let footage_dir = dest_dir.join("footage");
    std::fs::create_dir_all(&footage_dir).map_err(|e| format!("収集フォルダ作成失敗: {e}"))?;

    let source_base_dir = source_project_path.and_then(Path::parent);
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
                    source_base_dir,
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
        collect_composition(
            comp,
            source_base_dir,
            &footage_dir,
            &mut copied_map,
            &mut copied_assets,
            &mut missing_assets,
            0,
        );
    }

    let safe_name = Path::new(project_filename.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("project.json");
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

    #[test]
    fn collect_project_files_copies_lut_video_audio_and_resolves_relative_paths() {
        use crate::core::timeline::Effect;

        let root = std::env::temp_dir().join(format!("kagari_collect_ext_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src_dir = root.join("src_proj");
        let dest_dir = root.join("collected");
        std::fs::create_dir_all(src_dir.join("luts")).unwrap();

        let lut_file = src_dir.join("luts/grade.clf");
        let audio_file = src_dir.join("voice.wav");
        let video_file = src_dir.join("clip.mp4");
        std::fs::write(&lut_file, b"<ProcessList/>").unwrap();
        std::fs::write(&audio_file, b"WAV").unwrap();
        std::fs::write(&video_file, b"MP4").unwrap();
        let frames_src = src_dir.join("frames");
        std::fs::create_dir_all(&frames_src).unwrap();
        std::fs::write(frames_src.join("frame_00000.webp"), b"WEBP").unwrap();
        let precomp_image = src_dir.join("precomp.png");
        std::fs::write(&precomp_image, b"PNG").unwrap();

        let proj_path = src_dir.join("project.json");
        let mut proj = Project::default();
        let mut layer = Layer::new(
            "v1".to_owned(),
            "Video".to_owned(),
            LayerType::Video {
                source: "clip.mp4".to_owned(),
                frames_dir: "frames".to_owned(),
                frame_count: 10,
                audio_wav: Some("voice.wav".to_owned()),
                audio_volume: Animatable::new_constant(0.0),
                speed: 1.0,
            },
            10,
        );
        layer.effects.push(Effect {
            id: "lut1".to_owned(),
            name: "LUT".to_owned(),
            effect_type: EffectType::ColorGradeLUT {
                lut_path: "luts/grade.clf".to_owned(),
                intensity: Animatable::new_constant(1.0),
            },
            enabled: true,
        });
        proj.active_composition_mut().layers.push(layer);
        let mut precomp = Composition::new(
            "precomp1".to_owned(),
            "PreComp 1".to_owned(),
            proj.active_composition().width,
            proj.active_composition().height,
            proj.active_composition().fps.max(1),
            10,
        );
        precomp.layers.push(Layer::new(
            "pc1".to_owned(),
            "Precomp image".to_owned(),
            LayerType::Image {
                path: precomp_image.to_string_lossy().into_owned(),
            },
            10,
        ));
        proj.active_composition_mut().sub_compositions.push(precomp);

        let report =
            collect_project_files(&proj, Some(&proj_path), &dest_dir, "bundle.json").unwrap();
        assert!(report.copied_assets >= 5);
        assert_eq!(report.missing_assets, 0);
        assert!(dest_dir.join("footage/clip.mp4").exists());
        assert!(dest_dir.join("footage/grade.clf").exists());
        assert!(dest_dir.join("footage/voice.wav").exists());
        assert!(dest_dir.join("footage/frames/frame_00000.webp").exists());
        assert!(dest_dir.join("footage/precomp.png").exists());

        let saved = crate::core::project_migration::load_project_migrated(
            &std::fs::read_to_string(&report.project_file).unwrap(),
        )
        .unwrap();
        let l = saved
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == "v1")
            .unwrap();
        if let LayerType::Video {
            source,
            frames_dir,
            audio_wav,
            ..
        } = &l.layer_type
        {
            assert_eq!(source, "footage/clip.mp4");
            assert_eq!(frames_dir, "footage/frames");
            assert_eq!(audio_wav.as_deref(), Some("footage/voice.wav"));
        } else {
            panic!("expected Video layer");
        }
        let precomp = &saved.active_composition().sub_compositions[0];
        match &precomp.layers[0].layer_type {
            LayerType::Image { path } => assert_eq!(path, "footage/precomp.png"),
            other => panic!("unexpected precomp layer: {other:?}"),
        }
        if let EffectType::ColorGradeLUT { lut_path, .. } = &l.effects[0].effect_type {
            assert_eq!(lut_path, "footage/grade.clf");
        } else {
            panic!("expected ColorGradeLUT effect");
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}
