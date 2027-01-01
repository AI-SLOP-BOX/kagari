use super::ame_studio_export::AudioMixFileGuard;
use super::*;

use kagari_vfx::core::timeline::{Composition, LayerType};

#[path = "batch_export.rs"]
pub(crate) mod batch_export;

/// External media, nested compositions and plug-ins can change independently
/// of the editor revision. Only certify self-contained SDR frames.
fn self_contained_sdr(comp: &Composition) -> bool {
    !comp.bit_depth.is_hdr()
        && comp.node_graph.is_none()
        && comp.sub_compositions.is_empty()
        && comp.layers.iter().all(|layer| {
            !layer.proxy.enabled
                && matches!(
                    layer.layer_type,
                    LayerType::Solid { .. }
                        | LayerType::Shape { .. }
                        | LayerType::Text { .. }
                        | LayerType::Null
                        | LayerType::AdjustmentLayer
                )
        })
}

impl ViewportPreviewJob {
    pub(super) fn is_final_quality(&self) -> bool {
        self.key.width == self.composition.width
            && self.key.height == self.composition.height
            && !self.hdr_enabled
            && matches!(self.color_management.as_str(), "project" | "srgb" | "")
            && self.gamma == "2.2"
            && self_contained_sdr(&self.composition)
    }
}

enum EncoderPixels {
    Cached(vello::peniko::ImageData),
    Rendered(Vec<u8>),
}

impl AsRef<[u8]> for EncoderPixels {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Cached(image) => image.data.as_ref(),
            Self::Rendered(bytes) => bytes,
        }
    }
}

fn encoder_pixels(
    cache: &std::collections::HashMap<u32, vello::peniko::ImageData>,
    frame: u32,
    render: impl FnOnce() -> Vec<u8>,
) -> EncoderPixels {
    match cache.get(&frame) {
        Some(image) => EncoderPixels::Cached(image.clone()),
        None => EncoderPixels::Rendered(render()),
    }
}

fn store_video_export_terminal_event(
    slot: &std::sync::Arc<std::sync::Mutex<Option<kagari_vfx::core::ffmpeg_export::ExportEvent>>>,
    event: kagari_vfx::core::ffmpeg_export::ExportEvent,
) {
    if let Ok(mut pending) = slot.lock() {
        *pending = Some(event);
    }
}

impl KagariStudio {
    pub(crate) fn start_video_export(&mut self, overwrite_confirmed: bool) {
        self.start_video_export_with_batch(overwrite_confirmed, None);
    }

    pub(crate) fn start_video_export_with_batch(
        &mut self,
        overwrite_confirmed: bool,
        batch: Option<batch_export::BatchRenderInput>,
    ) {
        if self.export_workers_in_progress() || (batch.is_none() && self.batch_export_is_running())
        {
            return;
        }
        let output_path = batch
            .as_ref()
            .map_or(self.video_output_path.as_str(), |input| input.path.as_str());
        if output_path.trim().is_empty() {
            self.render_status =
                crate::ame_studio_rust_i18n::tr("動画の保存先を指定してください。");
            return;
        }
        let mut path = expand_home_path(output_path.trim());
        let codec_index = batch
            .as_ref()
            .map_or(self.video_export_codec_idx, |input| input.codec_index)
            % 5;
        if matches!(codec_index, 2 | 3) {
            if !path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("mov"))
            {
                path.set_extension("mov");
            }
        } else if !matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("mp4" | "mov" | "m4v")
        ) {
            path.set_extension("mp4");
        }
        if path.exists() && !overwrite_confirmed {
            self.video_overwrite_identity_pending =
                match kagari_vfx::core::ffmpeg_export::snapshot_overwrite_identity(&path, true) {
                    Ok(identity) => Some(identity),
                    Err(error) => {
                        self.render_status = format!("上書き先を確認できません: {error}");
                        return;
                    }
                };
            self.video_overwrite_pending = true;
            self.render_status = crate::ame_studio_rust_i18n::trf(
                "同名ファイルがあります: {}",
                &[&path.display().to_string()],
            );
            return;
        }
        self.video_overwrite_pending = false;
        let overwrite_identity = if overwrite_confirmed {
            match self.video_overwrite_identity_pending.take() {
                Some(identity) => identity,
                None => {
                    self.render_status =
                        "上書き確認が無効になりました。保存先を再確認してください。".to_owned();
                    return;
                }
            }
        } else {
            self.video_overwrite_identity_pending = None;
            None
        };
        let is_batch = batch.is_some();
        let quality = batch
            .as_ref()
            .map_or(self.video_export_quality, |input| input.quality);
        let audio_enabled = batch
            .as_ref()
            .map_or(self.video_export_audio_enabled, |input| input.audio_enabled);
        let lufs_normalize = batch
            .as_ref()
            .map_or(self.export_lufs_normalize, |input| input.normalize);
        let target_lufs = batch.as_ref().map_or(-14.0, |input| input.target_lufs);
        let auto_ducking = batch
            .as_ref()
            .map_or(self.export_auto_ducking, |input| input.ducking);
        let composition = batch.map_or_else(
            || self.project_model.active_composition().clone(),
            |input| input.composition,
        );
        let has_audio = audio_enabled
            && kagari_vfx::core::audio_engine::composition_contains_audio_sources(&composition);
        if matches!(codec_index, 0 | 1 | 4)
            && (!composition.width.is_multiple_of(2) || !composition.height.is_multiple_of(2))
        {
            self.render_status = crate::ame_studio_rust_i18n::tr("H.264 / H.265 の書き出しには幅と高さの偶数指定が必要です。コンポジションサイズを調整するか、ProResを選択してください。").to_owned();
            return;
        }
        let frame_bytes = u64::from(composition.width.max(1))
            .checked_mul(u64::from(composition.height.max(1)))
            .and_then(|pixels| pixels.checked_mul(4));
        if frame_bytes.is_none_or(|bytes| bytes > 256 * 1024 * 1024) {
            self.render_status =
                "1フレームが256 MiBを超えるため書き出せません。コンポジションの解像度を下げてください。"
                    .to_owned();
            return;
        }
        let config = kagari_vfx::core::ffmpeg_export::ExportConfig {
            output_path: path.to_string_lossy().into_owned(),
            width: composition.width.max(1),
            height: composition.height.max(1),
            fps: composition.fps.max(1),
            total_frames: composition.duration_frames.max(1),
            quality,
            audio_bitrate_kbps: 192,
            audio_wav: None,
            codec: match codec_index {
                0 => kagari_vfx::core::ffmpeg_export::VideoCodec::H264,
                1 => kagari_vfx::core::ffmpeg_export::VideoCodec::H265,
                2 => kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes422,
                3 => kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes4444,
                _ => kagari_vfx::core::ffmpeg_export::VideoCodec::H265TenBit,
            },
        };
        let width = config.width;
        let cached_frames =
            if !is_batch && !self.node_graph_live_preview && self_contained_sdr(&composition) {
                self.preview_cache
                    .final_frames(self.preview_revision, width, config.height)
            } else {
                Default::default()
            };
        let height = config.height;
        let (sender, receiver) = std::sync::mpsc::sync_channel(4);
        let terminal_event = std::sync::Arc::new(std::sync::Mutex::new(None));
        let worker_terminal_event = terminal_event.clone();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let spawn_result = std::thread::Builder::new()
            .name("kagari-video-export".to_owned())
            .spawn(move || {
                let audio_wav = if has_audio {
                    let master_dsp = kagari_vfx::core::audio_engine::MasterDspParams::default();
                    let loudness = lufs_normalize.then_some(
                        kagari_vfx::core::audio_engine::LoudnessNormalization {
                            target_lufs,
                            max_true_peak_dbtp: -1.0,
                        },
                    );
                    let ducking = if auto_ducking {
                        find_auto_ducking_sidechain_layer(&composition).map(|sidechain_layer| {
                            kagari_vfx::core::audio_engine::AutoDuckingConfig {
                                sidechain_layer,
                                ..Default::default()
                            }
                        })
                    } else {
                        None
                    };
                    let mix_result = if loudness.is_some() || ducking.is_some() {
                        kagari_vfx::core::audio_engine::mix_composition_to_wav_with_options(
                            &composition,
                            0,
                            config.total_frames,
                            48_000,
                            None,
                            &master_dsp,
                            loudness,
                            ducking.as_ref(),
                            Some(&worker_cancel),
                        )
                        .map(|opt| opt.map(|res| res.path))
                    } else {
                        kagari_vfx::core::audio_engine::mix_composition_to_wav_cancelable(
                            &composition,
                            0,
                            config.total_frames,
                            48_000,
                            None,
                            &master_dsp,
                            &worker_cancel,
                        )
                    };
                    match mix_result {
                        Ok(audio) => audio,
                        Err(error) => {
                            let message = if worker_cancel.load(std::sync::atomic::Ordering::SeqCst)
                            {
                                "Export canceled by user".to_owned()
                            } else {
                                format!("音声を合成できませんでした: {error}")
                            };
                            store_video_export_terminal_event(
                                &worker_terminal_event,
                                kagari_vfx::core::ffmpeg_export::ExportEvent::Error(message),
                            );
                            return;
                        }
                    }
                } else {
                    None
                };
                let _audio_wav_guard = AudioMixFileGuard::new(audio_wav.clone());
                if worker_cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    store_video_export_terminal_event(
                        &worker_terminal_event,
                        kagari_vfx::core::ffmpeg_export::ExportEvent::Error(
                            "Export canceled by user".to_owned(),
                        ),
                    );
                    return;
                }
                let mut config = config;
                config.audio_wav = audio_wav
                    .map(|audio_path| audio_path.to_string_lossy().into_owned());
                if composition.bit_depth.is_hdr()
                    && matches!(
                        config.codec,
                        kagari_vfx::core::ffmpeg_export::VideoCodec::H265
                    )
                {
                    config.codec = kagari_vfx::core::ffmpeg_export::VideoCodec::H265TenBit;
                }
                let use_16bit_pipe = composition.bit_depth.is_hdr()
                    && matches!(
                        config.codec,
                        kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes422
                            | kagari_vfx::core::ffmpeg_export::VideoCodec::ProRes4444
                            | kagari_vfx::core::ffmpeg_export::VideoCodec::H265TenBit
                    );
                let (progress_sender, progress_receiver) = std::sync::mpsc::channel();
                let render_composition = composition;
                let result = if use_16bit_pipe {
                    kagari_vfx::core::ffmpeg_export::start_export_rgba16_cancelable_with_expected_identity_tracked(
                        config,
                        progress_sender,
                        worker_cancel.clone(),
                        overwrite_identity,
                        move |frame| {
                            render_export_hdr_f32_gpu_or_cpu(
                                &render_composition,
                                frame,
                                width,
                                height,
                            )
                            .to_rgba16le(false, 0.0)
                        },
                    )
                } else {
                    kagari_vfx::core::ffmpeg_export::start_export_cancelable_with_expected_identity_tracked(
                        config,
                        progress_sender,
                        worker_cancel.clone(),
                        overwrite_identity,
                        move |frame| {
                            encoder_pixels(&cached_frames,frame,||render_export_pixels_gpu_or_cpu(&render_composition, frame, width, height))
                        },
                    )
                };
                let worker = match result {
                    Ok(worker) => worker,
                    Err(error) => {
                        store_video_export_terminal_event(
                            &worker_terminal_event,
                            kagari_vfx::core::ffmpeg_export::ExportEvent::Error(error),
                        );
                        return;
                    }
                };
                for event in progress_receiver {
                    let terminal = matches!(
                        &event,
                        kagari_vfx::core::ffmpeg_export::ExportEvent::Finished(_)
                            | kagari_vfx::core::ffmpeg_export::ExportEvent::Error(_)
                    );
                    if terminal {
                        store_video_export_terminal_event(&worker_terminal_event, event);
                    } else {
                        // Progress is replaceable; keep a slow UI from retaining
                        // one allocation per encoded frame in an unbounded queue.
                        let _ = sender.try_send(event);
                    }
                    if terminal {
                        break;
                    }
                }
                if worker.join().is_err() {
                    store_video_export_terminal_event(
                        &worker_terminal_event,
                        kagari_vfx::core::ffmpeg_export::ExportEvent::Error(
                            "動画書き出しworkerが異常終了しました。出力を確認してください。"
                                .to_owned(),
                        ),
                    );
                }
            });
        let worker = match spawn_result {
            Ok(worker) => worker,
            Err(error) => {
                self.render_status = format!("動画の書き出しを開始できませんでした: {error}");
                return;
            }
        };
        if is_batch {
            self.active_render_destination = Some(path.to_string_lossy().into_owned());
        } else {
            self.video_output_path = path.to_string_lossy().into_owned();
        }
        self.render_progress = 0;
        self.render_status = if has_audio {
            crate::ame_studio_rust_i18n::tr("音声を準備し、動画を書き出しています…")
        } else {
            crate::ame_studio_rust_i18n::tr("動画を書き出しています…")
        };
        self.render_events = Some(receiver);
        self.render_terminal_event = Some(terminal_event);
        self.render_cancel = Some(cancel);
        self.render_worker = Some(worker);
        self.render_refresh_ticks = 0;
    }

    // GIFs and image sequences share the progress panel, not the movie path.
    pub(crate) fn begin_alternate_export(&mut self, destination: &std::path::Path) {
        self.active_render_destination = Some(destination.to_string_lossy().into_owned());
        self.video_overwrite_pending = false;
        self.video_overwrite_identity_pending = None;
    }

    pub(crate) fn display_video_destination(&self) -> &str {
        self.active_render_destination
            .as_deref()
            .unwrap_or(&self.video_output_path)
    }

    pub(crate) fn export_status_label(status: &str, previous: bool) -> String {
        if previous {
            crate::ame_studio_rust_i18n::trf("前のプロジェクト：{}", &[status])
        } else {
            status.to_owned()
        }
    }

    pub(crate) fn cancel_video_export(&mut self) {
        let batch_running = self.batch_export_is_running();
        if batch_running {
            self.discard_batch_export();
        }
        if let Some(cancel) = &self.render_cancel {
            cancel.store(true, std::sync::atomic::Ordering::SeqCst);
            self.render_status = crate::ame_studio_rust_i18n::tr("書き出しをキャンセルしています…");
        } else if batch_running {
            self.render_status = crate::ame_studio_rust_i18n::tr("書き出しをキャンセルしました。");
        }
    }

    pub(crate) fn receive_video_export_events(&mut self) -> bool {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = &self.render_events {
            loop {
                match receiver.try_recv() {
                    Ok(event) => events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if let Some(slot) = &self.render_terminal_event {
            if let Ok(mut pending) = slot.lock() {
                if let Some(event) = pending.take() {
                    events.push(event);
                }
            }
        }
        let had_events = !events.is_empty();
        let mut finished = disconnected;
        let mut received_terminal_event = false;
        let mut success = false;
        for event in events {
            match event {
                kagari_vfx::core::ffmpeg_export::ExportEvent::Progress(progress, _detail) => {
                    self.render_progress =
                        (f64::from(progress).clamp(0.0, 1.0) * 100.0).round() as i64;
                    self.render_status = crate::ame_studio_rust_i18n::trf(
                        "書き出し中… {}%",
                        &[&self.render_progress.to_string()],
                    );
                }
                kagari_vfx::core::ffmpeg_export::ExportEvent::Finished(_detail) => {
                    success = true;
                    received_terminal_event = true;
                    self.render_progress = 100;
                    self.render_status = crate::ame_studio_rust_i18n::trf(
                        "書き出しが完了しました: {}",
                        &[self.display_video_destination()],
                    );
                    finished = true;
                }
                kagari_vfx::core::ffmpeg_export::ExportEvent::Error(error) => {
                    success = false;
                    received_terminal_event = true;
                    self.render_status = if error == "Export canceled by user" {
                        crate::ame_studio_rust_i18n::tr("書き出しをキャンセルしました。")
                    } else if error.to_ascii_lowercase().contains("cancel")
                        || error.contains("キャンセル")
                    {
                        error
                    } else {
                        crate::ame_studio_rust_i18n::trf("書き出せませんでした: {}", &[&error])
                    };
                    finished = true;
                }
            }
        }
        if disconnected && !received_terminal_event {
            self.render_status = crate::ame_studio_rust_i18n::tr(
                "書き出し処理との接続が終了しました。もう一度お試しください。",
            );
        }
        if finished {
            self.record_batch_export_result(success && received_terminal_event);
            self.render_events = None;
            self.render_terminal_event = None;
            self.render_cancel = None;
            self.render_refresh_ticks = 2;
        }
        had_events || disconnected
    }

    pub(crate) fn reap_finished_export_workers(&mut self) -> bool {
        let mut reaped = false;
        if self
            .render_worker
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
        {
            reaped = true;
            if self
                .render_worker
                .take()
                .is_some_and(|worker| worker.join().is_err())
            {
                self.record_batch_export_result(false);
                self.render_status =
                    "書き出しworkerが異常終了しました。出力を確認してください。".to_owned();
                self.render_events = None;
                self.render_terminal_event = None;
                self.render_cancel = None;
            }
        }
        if self
            .still_export_worker
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
        {
            reaped = true;
            if self
                .still_export_worker
                .take()
                .is_some_and(|worker| worker.join().is_err())
            {
                self.still_status =
                    "PNG書き出しworkerが異常終了しました。出力を確認してください。".to_owned();
                self.still_export_events = None;
                self.still_export_cancel = None;
            }
        }
        reaped
    }
}

pub(crate) fn find_auto_ducking_sidechain_layer(
    composition: &kagari_vfx::core::timeline::Composition,
) -> Option<String> {
    use kagari_vfx::core::timeline::LayerType;

    let audio_layers: Vec<&kagari_vfx::core::timeline::Layer> = composition
        .layers
        .iter()
        .filter(|layer| {
            layer.visible
                && !layer.audio_muted
                && matches!(
                    &layer.layer_type,
                    LayerType::Audio { .. }
                        | LayerType::Video {
                            audio_wav: Some(_),
                            ..
                        }
                )
        })
        .collect();
    if audio_layers.len() < 2 {
        return None;
    }
    let is_voice = |name: &str| {
        let lower = name.to_ascii_lowercase();
        lower.contains("dialogue")
            || lower.contains("voice")
            || lower.contains("narration")
            || lower.contains("vocal")
            || name.contains("ナレーション")
            || name.contains("セリフ")
    };
    if let Some(layer) = audio_layers.iter().find(|layer| is_voice(&layer.name)) {
        return Some(layer.id.clone());
    }
    audio_layers
        .iter()
        .find(|layer| {
            let lower = layer.name.to_ascii_lowercase();
            !lower.contains("bgm") && !lower.contains("music")
        })
        .map(|layer| layer.id.clone())
}

#[cfg(test)]
mod tests {
    use super::find_auto_ducking_sidechain_layer;
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::{Composition, Layer, LayerType};

    #[test]
    fn find_auto_ducking_sidechain_layer_prefers_dialogue_over_bgm() {
        let mut comp = Composition::new("c".into(), "Duck".into(), 64, 64, 30, 30);
        comp.layers.push(Layer::new(
            "bgm".into(),
            "BGM Track".into(),
            LayerType::Audio {
                path: "bgm.wav".into(),
                volume: Animatable::new_constant(0.0),
            },
            30,
        ));
        assert_eq!(find_auto_ducking_sidechain_layer(&comp), None);

        comp.layers.push(Layer::new(
            "dlg".into(),
            "Main Dialogue".into(),
            LayerType::Audio {
                path: "dlg.wav".into(),
                volume: Animatable::new_constant(0.0),
            },
            30,
        ));
        assert_eq!(
            find_auto_ducking_sidechain_layer(&comp).as_deref(),
            Some("dlg")
        );
    }

    #[test]
    fn studio_collect_project_into_dir_bundles_project_and_updates_status() {
        let dir =
            std::env::temp_dir().join(format!("kagari_studio_collect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = crate::KagariStudio::new().unwrap();
        let report = app.collect_project_into_dir(&dir).unwrap();
        assert!(report.project_file.is_file());
        assert!(app.render_status.contains("プロジェクトを収集しました"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn studio_export_hdr_f32_gpu_or_cpu_produces_non_empty_buffer() {
        let mut comp = Composition::new("hdr".into(), "HDR".into(), 16, 16, 30, 5);
        comp.layers.push(Layer::new(
            "s".into(),
            "Solid".into(),
            LayerType::Solid {
                color: [0.5, 0.25, 0.1, 1.0],
            },
            5,
        ));
        let buf = super::render_export_hdr_f32_gpu_or_cpu(&comp, 0, 16, 16);
        assert_eq!(buf.width, 16);
        assert_eq!(buf.height, 16);
        assert_eq!(buf.data.len(), 16 * 16 * 4);
    }
}

#[cfg(test)]
mod final_frame_tests {
    use super::*;
    use kagari_vfx::core::ffmpeg_export::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn only_full_size_ungraded_frames_are_certified() {
        let mut job = ViewportPreviewJob {
            key: ViewportPreviewKey {
                revision: 3,
                media_revision: 0,
                frame: 0,
                width: 64,
                height: 64,
            },
            composition: Box::new(Composition::new("a".into(), "a".into(), 64, 64, 24, 4)),
            cancel: Default::default(),
            color_management: "project".into(),
            gamma: "2.2".into(),
            hdr_enabled: false,
        };
        assert!(job.is_final_quality());
        job.key.width = 32;
        assert!(!job.is_final_quality());
        job.key.width = 64;
        job.gamma = "2.4".into();
        assert!(!job.is_final_quality());
        job.gamma = "2.2".into();
        job.composition
            .layers
            .push(kagari_vfx::core::timeline::Layer::new(
                "file".into(),
                "file".into(),
                LayerType::Image {
                    path: "linked.png".into(),
                },
                4,
            ));
        assert!(!job.is_final_quality());
    }

    #[test]
    fn cached_and_rendered_frames_reach_prores_in_order() {
        if !is_ffmpeg_available() {
            eprintln!("skipping FFmpeg encode");
            return;
        }
        let path = std::env::temp_dir().join(format!(
            "kagari-cache-{}-{}.mov",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = crate::ame_studio_preview_store::PreviewStore::default();
        let pixels = Arc::new([255u8, 0, 0, 255].repeat(64 * 64));
        for frame in [0, 1, 2] {
            let key = (3, 64, 64, frame, 0);
            store.insert(
                key,
                vello::peniko::ImageData {
                    data: vello::peniko::Blob::new(pixels.clone()),
                    width: 64,
                    height: 64,
                    format: vello::peniko::ImageFormat::Rgba8,
                    alpha_type: vello::peniko::ImageAlphaType::Alpha,
                },
            );
            if frame != 1 {
                store.mark_final(key);
            }
        }
        assert!(store.final_frames(4, 64, 64).is_empty());
        assert!(store.final_frames(3, 32, 32).is_empty());
        let cache = store.final_frames(3, 64, 64);
        store.clear();
        let hit = encoder_pixels(&cache, 0, || panic!("unexpected render"));
        assert_eq!(hit.as_ref().as_ptr(), pixels.as_ptr());
        let count = Arc::new(AtomicUsize::new(0));
        let calls = count.clone();
        let config = ExportConfig {
            output_path: path.to_string_lossy().into_owned(),
            width: 64,
            height: 64,
            fps: 24,
            total_frames: 4,
            codec: VideoCodec::ProRes422,
            quality: 90,
            audio_wav: None,
            audio_bitrate_kbps: 192,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = start_export_cancelable_with_expected_identity_tracked(
            config,
            tx,
            Default::default(),
            None,
            move |frame| {
                encoder_pixels(&cache, frame, || {
                    calls.fetch_add(1, Ordering::Relaxed);
                    [0u8, 0, 255, 255].repeat(64 * 64)
                })
            },
        )
        .unwrap();
        worker.join().unwrap();
        let events: Vec<_> = rx.into_iter().collect();
        assert!(
            matches!(events.last(), Some(ExportEvent::Finished(_))),
            "{events:?}"
        );
        assert_eq!(count.load(Ordering::Relaxed), 2);
        let decoded = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&path)
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .output()
            .unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(decoded.status.success());
        assert_eq!(decoded.stdout.len(), 4 * 64 * 64 * 4);
        for (frame, bytes) in decoded
            .stdout
            .as_chunks::<{ 64 * 64 * 4 }>()
            .0
            .iter()
            .enumerate()
        {
            let ch = if frame % 2 == 0 { 0 } else { 2 };
            assert!(bytes
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[ch] > 200 && p[2 - ch] < 50));
        }
    }
}
