//! Batch multi-format / multi-aspect export presets (16:9 MP4, ProRes Master, 9:16 Shorts, 1:1 Square).

use crate::core::timeline::Composition;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchExportPreset {
    WebMp416x9,
    MasterProRes422,
    ShortsVertical9x16,
    SocialSquare1x1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchExportJob {
    pub preset: BatchExportPreset,
    pub label: String,
    pub output_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub fps: u32,
    pub target_lufs: i32,
}

pub fn build_batch_export_jobs(
    comp: &Composition,
    output_dir: &Path,
    presets: &[BatchExportPreset],
) -> Vec<BatchExportJob> {
    let safe_name: String = comp
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let base = if safe_name.is_empty() {
        "kagari_export"
    } else {
        safe_name.as_str()
    };
    let fps = comp.fps.max(1);
    let comp_w = comp.width.max(16);
    let comp_h = comp.height.max(16);

    presets
        .iter()
        .map(|&preset| match preset {
            BatchExportPreset::WebMp416x9 => BatchExportJob {
                preset,
                label: "Web MP4 (16:9)".to_owned(),
                output_path: output_dir.join(format!("{}_16x9.mp4", base)),
                width: comp_w,
                height: comp_h,
                codec: "h264".to_owned(),
                fps,
                target_lufs: -14,
            },
            BatchExportPreset::MasterProRes422 => BatchExportJob {
                preset,
                label: "Master ProRes 422".to_owned(),
                output_path: output_dir.join(format!("{}_master.mov", base)),
                width: comp_w,
                height: comp_h,
                codec: "prores_422".to_owned(),
                fps,
                target_lufs: -24,
            },
            BatchExportPreset::ShortsVertical9x16 => BatchExportJob {
                preset,
                label: "Shorts / Reels (9:16)".to_owned(),
                output_path: output_dir.join(format!("{}_9x16.mp4", base)),
                width: 1080,
                height: 1920,
                codec: "h264".to_owned(),
                fps,
                target_lufs: -14,
            },
            BatchExportPreset::SocialSquare1x1 => BatchExportJob {
                preset,
                label: "Square (1:1)".to_owned(),
                output_path: output_dir.join(format!("{}_1x1.mp4", base)),
                width: 1080,
                height: 1080,
                codec: "h264".to_owned(),
                fps,
                target_lufs: -14,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_export_builds_all_aspect_variants() {
        let comp = Composition::new("c1".into(), "Launch MV".into(), 1920, 1080, 30, 300);
        let jobs = build_batch_export_jobs(
            &comp,
            Path::new("/tmp/out"),
            &[
                BatchExportPreset::WebMp416x9,
                BatchExportPreset::MasterProRes422,
                BatchExportPreset::ShortsVertical9x16,
                BatchExportPreset::SocialSquare1x1,
            ],
        );
        assert_eq!(jobs.len(), 4);
        assert_eq!((jobs[2].width, jobs[2].height), (1080, 1920));
        assert_eq!(jobs[1].codec, "prores_422");
        assert_eq!(jobs[0].target_lufs, -14);
    }
}
