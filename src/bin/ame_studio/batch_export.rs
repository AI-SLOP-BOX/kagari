use super::*;
use kagari_vfx::core::{
    batch_export_presets::{build_batch_export_jobs, BatchExportJob, BatchExportPreset},
    timeline::Composition,
};
use std::path::Path;

pub(crate) struct BatchRenderInput {
    pub composition: Composition,
    pub path: String,
    pub codec_index: usize,
    pub quality: u8,
    pub audio_enabled: bool,
    pub normalize: bool,
    pub target_lufs: f32,
    pub ducking: bool,
}

pub(crate) struct BatchExportState {
    composition: Composition,
    jobs: Vec<BatchExportJob>,
    next: usize,
    running: bool,
    last_success: Option<bool>,
    audio_enabled: bool,
    ducking: bool,
    revision: u64,
    generation: u64,
}

impl KagariStudio {
    pub(crate) fn batch_export_is_running(&self) -> bool {
        self.batch_export_state
            .as_ref()
            .is_some_and(|state| state.running)
    }

    pub(crate) fn batch_preview_text(&self) -> String {
        self.batch_export_state
            .as_ref()
            .filter(|state| !state.running)
            .map(|state| {
                state
                    .jobs
                    .iter()
                    .map(|job| {
                        format!(
                            "{} × {} · {} LUFS · {}",
                            job.width,
                            job.height,
                            job.target_lufs,
                            job.output_path.display()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    }

    pub(crate) fn batch_progress_label(&self) -> String {
        self.batch_export_state
            .as_ref()
            .filter(|state| state.running)
            .map(|state| {
                crate::ame_studio_rust_i18n::trf(
                    "バッチ書き出し {}/{}",
                    &[&state.next.to_string(), &state.jobs.len().to_string()],
                )
            })
            .unwrap_or_default()
    }

    pub(crate) fn prepare_batch_export(&mut self) {
        let directory = expand_home_path(&self.project_dir);
        self.prepare_batch_export_in(directory);
    }

    pub(crate) fn choose_batch_export_directory(&mut self) {
        if self.export_in_progress() {
            return;
        }
        let directory = self
            .batch_export_state
            .as_ref()
            .and_then(|state| state.jobs.first())
            .and_then(|job| job.output_path.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| expand_home_path(&self.project_dir));
        if let Some(directory) = rfd::FileDialog::new()
            .set_directory(directory)
            .pick_folder()
        {
            self.prepare_batch_export_in(directory);
        }
    }

    fn prepare_batch_export_in(&mut self, directory: std::path::PathBuf) {
        if self.export_in_progress() {
            return;
        }
        let composition = self.project_model.active_composition().clone();
        let jobs = build_batch_export_jobs(
            &composition,
            &directory,
            &[
                BatchExportPreset::WebMp416x9,
                BatchExportPreset::MasterProRes422,
                BatchExportPreset::ShortsVertical9x16,
            ],
        );
        self.batch_export_state = Some(BatchExportState {
            composition,
            jobs,
            next: 0,
            running: false,
            last_success: None,
            audio_enabled: self.video_export_audio_enabled,
            ducking: self.export_auto_ducking,
            revision: self.preview_revision,
            generation: self.project_generation,
        });
        self.render_status = crate::ame_studio_rust_i18n::tr("バッチ出力を確認してください。");
    }

    pub(crate) fn start_batch_export(&mut self) {
        if self.export_in_progress() {
            return;
        }
        let Some(state) = self
            .batch_export_state
            .as_mut()
            .filter(|state| !state.running)
        else {
            return;
        };
        if state.revision != self.preview_revision || state.generation != self.project_generation {
            self.batch_export_state = None;
            self.render_status = crate::ame_studio_rust_i18n::tr(
                "コンポジションが変更されました。バッチを再プレビューしてください。",
            );
            return;
        }
        // Batch exports never overwrite existing files. Check every destination
        // before starting so a conflict cannot leave a partially started batch.
        if let Some(path) = state
            .jobs
            .iter()
            .map(|job| &job.output_path)
            .find(|path| path.exists() || !path.parent().is_some_and(Path::is_dir))
        {
            self.render_status = crate::ame_studio_rust_i18n::trf(
                "出力先が存在するか、保存先が無効です: {}",
                &[&path.display().to_string()],
            );
            return;
        }
        state.running = true;
        self.launch_next_batch_export();
    }

    fn launch_next_batch_export(&mut self) {
        let Some(state) = self.batch_export_state.as_mut() else {
            return;
        };
        let Some(job) = state.jobs.get(state.next) else {
            return;
        };
        let mut composition = state.composition.clone();
        if (composition.width, composition.height) != (job.width, job.height) {
            kagari_vfx::core::smart_reframe::apply_smart_reframe_to_composition(
                &mut composition,
                kagari_vfx::core::smart_reframe::ReframeTargetAspect::Custom(job.width, job.height),
            );
        }
        let input = BatchRenderInput {
            composition,
            path: job.output_path.to_string_lossy().into_owned(),
            codec_index: if job.codec == "prores_422" { 2 } else { 0 },
            quality: 92,
            audio_enabled: state.audio_enabled,
            normalize: true,
            target_lufs: job.target_lufs as f32,
            ducking: state.ducking,
        };
        state.next += 1;
        state.last_success = None;
        self.start_video_export_with_batch(false, Some(input));
        if self.render_events.is_none() {
            self.video_overwrite_pending = false;
            self.video_overwrite_identity_pending = None;
            self.batch_export_state = None;
        }
    }

    pub(crate) fn record_batch_export_result(&mut self, success: bool) {
        if let Some(state) = self
            .batch_export_state
            .as_mut()
            .filter(|state| state.running)
        {
            state.last_success = Some(success);
        }
    }

    pub(crate) fn advance_batch_export(&mut self) -> bool {
        if !self.batch_export_is_running()
            || self.render_events.is_some()
            || self.render_worker.is_some()
        {
            return false;
        }
        let state = self.batch_export_state.as_ref().unwrap();
        if state.last_success != Some(true) {
            let completed = state.next.saturating_sub(1);
            let total = state.jobs.len();
            self.batch_export_state = None;
            self.render_status = crate::ame_studio_rust_i18n::trf(
                "バッチ停止（完了 {}/{}）: {}",
                &[
                    &completed.to_string(),
                    &total.to_string(),
                    &self.render_status,
                ],
            );
        } else if state.next == state.jobs.len() {
            self.batch_export_state = None;
            self.render_status = crate::ame_studio_rust_i18n::tr("バッチ書き出しが完了しました。");
        } else {
            self.launch_next_batch_export();
        }
        true
    }

    pub(crate) fn discard_batch_export(&mut self) {
        self.batch_export_state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    struct TestDirectory(std::path::PathBuf);

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn batch_preflight_and_sequential_render_preserve_the_editor() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let dir = TestDirectory(std::env::temp_dir().join(format!(
                "kagari-batch-test-{}-{}", std::process::id(),
                SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
            )));
                std::fs::create_dir(&dir.0).unwrap();
                let mut app = KagariStudio::new().unwrap();
                app.project_dir = dir.0.to_string_lossy().into_owned();
                app.handle_action(HostAction {
                    name: "batch_export_presets_run".to_owned(),
                    value: None,
                    target: None,
                })
                .unwrap();
                assert!(!app.batch_preview_text().is_empty());
                app.preview_revision = app.preview_revision.wrapping_add(1);
                app.start_batch_export();
                assert!(app.batch_export_state.is_none());

                app.prepare_batch_export();
                let conflict = app.batch_export_state.as_ref().unwrap().jobs[0]
                    .output_path
                    .clone();
                std::fs::write(&conflict, b"existing").unwrap();
                app.start_batch_export();
                assert!(!app.batch_export_is_running());
                assert_eq!(std::fs::read(&conflict).unwrap(), b"existing");
                std::fs::remove_file(&conflict).unwrap();

                let encoders = std::process::Command::new("ffmpeg")
                    .args(["-hide_banner", "-encoders"])
                    .output()
                    .ok()
                    .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
                    .unwrap_or_default();
                if !(encoders.contains("libx264") || encoders.contains("libopenh264"))
                    || !encoders.contains("prores_ks")
                {
                    return;
                }
                let state = app.batch_export_state.as_mut().unwrap();
                state.composition.layers.clear();
                state.composition.width = 32;
                state.composition.height = 32;
                state.composition.fps = 24;
                state.composition.duration_frames = 2;
                state.jobs.truncate(2);
                for job in &mut state.jobs {
                    job.width = 32;
                    job.height = if job.codec == "prores_422" { 48 } else { 32 };
                }
                let paths: Vec<_> = state
                    .jobs
                    .iter()
                    .map(|job| job.output_path.clone())
                    .collect();
                let original_output = app.video_output_path.clone();
                let original_size = (
                    app.project_model.active_composition().width,
                    app.project_model.active_composition().height,
                );
                app.start_batch_export();
                let deadline = Instant::now() + Duration::from_secs(90);
                while app.batch_export_is_running() && Instant::now() < deadline {
                    app.receive_video_export_events();
                    app.reap_finished_export_workers();
                    app.advance_batch_export();
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(!app.batch_export_is_running(), "batch timed out");
                assert!(
                    paths
                        .iter()
                        .all(|path| path.metadata().is_ok_and(|m| m.len() > 0)),
                    "batch failed: {}",
                    app.render_status
                );
                assert_eq!(app.video_output_path, original_output);
                assert_eq!(
                    (
                        app.project_model.active_composition().width,
                        app.project_model.active_composition().height
                    ),
                    original_size
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
