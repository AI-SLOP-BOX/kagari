use super::*;

impl KagariStudio {
    pub(crate) fn export_color_wheel_cube_lut(&mut self) {
        let Some(layer) = self.selected_layer_id.as_deref().and_then(|layer_id| {
            self.project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == layer_id)
        }) else {
            return;
        };
        let layer_name = layer.name.trim().replace(['/', '\\', ':'], "_");
        let lut_title = if layer_name.is_empty() {
            "Kagari Look"
        } else {
            layer_name.as_str()
        };
        let default_name = if layer_name.is_empty() {
            "Kagari Look.cube".to_owned()
        } else {
            format!("{layer_name}.cube")
        };
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter("3D LUT", &["cube"])
            .set_file_name(default_name)
            .save_file()
        else {
            return;
        };
        if !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("cube"))
        {
            path.set_extension("cube");
        }

        let (lift, gamma, gain, hue_shift) = self.current_color_wheel_values();
        let cube = kagari_vfx::core::color_qualifier_lut::export_film_emulation_to_cube_lut(
            lift, gamma, gain, hue_shift, 33, lut_title,
        );
        let result = kagari_vfx::core::atomic_file::write_atomic(&path, cube.as_bytes());
        self.render_status = match result {
            Ok(()) => crate::ame_studio_rust_i18n::trf(
                "3D LUT を保存しました: {}",
                &[&path.display().to_string()],
            ),
            Err(error) => crate::ame_studio_rust_i18n::trf(
                "3D LUT を保存できませんでした: {}",
                &[&error.to_string()],
            ),
        };
    }

    pub(crate) fn export_mogrt(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Kagari Motion Template", &["kgtpl"])
            .set_file_name(format!(
                "{}.kgtpl",
                self.project_name.trim().replace(['/', '\\', ':'], "_")
            ))
            .save_file()
        else {
            return;
        };
        let project_json = match serde_json::to_string(&self.project_model) {
            Ok(json) => json,
            Err(error) => {
                self.render_status = tr_msgf(
                    "プロジェクトを保存できませんでした: {}",
                    &[&error.to_string()],
                );
                return;
            }
        };
        let composition = self.project_model.active_composition();
        let properties = composition
            .layers
            .iter()
            .filter_map(|layer| match &layer.layer_type {
                kagari_vfx::core::timeline::LayerType::Text { text, .. } => {
                    Some(kagari_vfx::core::mogrt_engine::EssentialProperty {
                        id: layer.id.clone(),
                        name: layer.name.clone(),
                        comment: Some(tr_msg("テキストレイヤーの内容")),
                        target_layer_id: layer.id.clone(),
                        target_property_path: "text.content".to_owned(),
                        property_type:
                            kagari_vfx::core::mogrt_engine::EssentialPropertyType::Text {
                                text: text.clone(),
                            },
                    })
                }
                _ => None,
            })
            .collect();
        let name = self.project_name.trim().to_owned();
        let author = std::env::var("USER").unwrap_or_else(|_| "Kagari".to_owned());
        let manifest = kagari_vfx::core::mogrt_engine::create_mogrt_manifest(
            composition,
            name.clone(),
            author,
            properties,
        );
        match kagari_vfx::core::mogrt_engine::MogrtPackage::new(manifest, project_json).to_json() {
            Ok(json) => match write_text_file_atomically(&path, &json) {
                Ok(()) => {
                    self.render_status = tr_msgf(
                        "Kagari テンプレートを保存しました: {}",
                        &[&path.display().to_string()],
                    )
                }
                Err(error) => {
                    self.render_status = tr_msgf(
                        "Kagari テンプレートを保存できませんでした: {}",
                        &[&error.to_string()],
                    )
                }
            },
            Err(error) => {
                self.render_status = tr_msgf(
                    "Kagari テンプレートを生成できませんでした: {}",
                    &[&error.to_string()],
                )
            }
        }
    }

    pub(crate) fn export_lottie(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Lottie Animation", &["json"])
            .set_file_name(format!(
                "{}.json",
                self.project_name.trim().replace(['/', '\\', ':'], "_")
            ))
            .save_file()
        else {
            return;
        };
        match kagari_vfx::core::lottie_exporter::export_project_to_json(&self.project_model) {
            Ok(json) => match write_text_file_atomically(&path, &json) {
                Ok(()) => {
                    self.render_status =
                        tr_msgf("Lottie を保存しました: {}", &[&path.display().to_string()])
                }
                Err(error) => {
                    self.render_status =
                        tr_msgf("Lottie を保存できませんでした: {}", &[&error.to_string()])
                }
            },
            Err(error) => {
                self.render_status = tr_msgf("Lottie を書き出せません: {}", &[&error.to_string()])
            }
        }
    }

    pub(crate) fn export_mlt(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("MLT XML", &["mlt"])
            .set_file_name(format!(
                "{}.mlt",
                self.project_name.trim().replace(['/', '\\', ':'], "_")
            ))
            .save_file()
        else {
            return;
        };
        let composition = self.project_model.active_composition();
        match kagari_vfx::core::mlt_export::MltExporter::export_to_xml(composition) {
            Ok(xml) => match write_text_file_atomically(&path, &xml) {
                Ok(()) => {
                    self.render_status =
                        tr_msgf("MLT を保存しました: {}", &[&path.display().to_string()])
                }
                Err(error) => {
                    self.render_status =
                        tr_msgf("MLT を保存できませんでした: {}", &[&error.to_string()])
                }
            },
            Err(error) => {
                self.render_status = tr_msgf("MLT を書き出せません: {}", &[&error.to_string()])
            }
        }
    }

    pub(crate) fn export_subtitles(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(tr_msg("SubRip 字幕"), &["srt"])
            .set_file_name(format!(
                "{}.srt",
                self.project_name.trim().replace(['/', '\\', ':'], "_")
            ))
            .save_file()
        else {
            return;
        };
        let composition = self.project_model.active_composition();
        let srt =
            kagari_vfx::core::subtitles::layers_to_srt(&composition.layers, composition.fps.max(1));
        let export_path = if path.extension().is_some_and(|extension| extension == "vtt") {
            kagari_vfx::core::subtitles::layers_to_vtt(&composition.layers, composition.fps.max(1))
        } else {
            srt
        };
        match write_text_file_atomically(&path, &export_path) {
            Ok(()) => {
                self.render_status =
                    tr_msgf("字幕を保存しました: {}", &[&path.display().to_string()])
            }
            Err(error) => {
                self.render_status =
                    tr_msgf("字幕を保存できませんでした: {}", &[&error.to_string()])
            }
        }
    }

    pub(crate) fn collect_project_into_dir(
        &mut self,
        dest_dir: &std::path::Path,
    ) -> Result<kagari_vfx::core::project_collect::CollectFilesReport, String> {
        let filename = format!(
            "{}.json",
            self.project_name
                .trim()
                .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_")
        );
        let report = kagari_vfx::core::project_collect::collect_project_files(
            &self.project_model,
            self.project_file_path.as_deref(),
            dest_dir,
            &filename,
        )?;
        self.render_status = tr_msgf(
            "プロジェクトを収集しました: {} (素材 {} 件コピー, 欠損 {} 件)",
            &[
                &report.project_file.display().to_string(),
                &report.copied_assets.to_string(),
                &report.missing_assets.to_string(),
            ],
        );
        Ok(report)
    }

    pub(crate) fn export_collect_project(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title(tr_msg("プロジェクト収集先のフォルダを選択"))
            .pick_folder()
        else {
            return;
        };
        if let Err(error) = self.collect_project_into_dir(&folder) {
            self.render_status = tr_msgf(
                "プロジェクトを収集できませんでした: {}",
                &[&error.to_string()],
            );
        }
    }

    pub(crate) fn export_gif(&mut self) {
        if self.export_in_progress() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("GIF Animation", &["gif"])
            .set_file_name(format!(
                "{}.gif",
                self.project_name.trim().replace(['/', '\\', ':'], "_")
            ))
            .save_file()
        else {
            return;
        };
        if !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("gif"))
        {
            self.render_status = tr_msg("GIF の拡張子は .gif にしてください。");
            return;
        }
        if path.exists() {
            self.render_status = tr_msgf(
                "同名ファイルがあります: {}。別の保存先を選んでください。",
                &[&path.display().to_string()],
            );
            return;
        }
        let composition = self.project_model.active_composition().clone();
        let frame_bytes = u64::from(composition.width.max(1))
            .checked_mul(u64::from(composition.height.max(1)))
            .and_then(|pixels| pixels.checked_mul(4));
        if frame_bytes.is_none_or(|bytes| bytes > 256 * 1024 * 1024) {
            self.render_status = tr_msg("1フレームが256 MiBを超えるため書き出せません。コンポジションの解像度を下げてください。");
            return;
        }
        let config = kagari_vfx::core::ffmpeg_export::ExportConfig {
            output_path: path.to_string_lossy().into_owned(),
            width: composition.width.max(1),
            height: composition.height.max(1),
            fps: composition.fps.max(1),
            total_frames: composition.duration_frames.max(1),
            quality: 85,
            audio_bitrate_kbps: 192,
            audio_wav: None,
            codec: kagari_vfx::core::ffmpeg_export::VideoCodec::Gif,
        };
        let width = config.width;
        let height = config.height;
        let (sender, receiver) = std::sync::mpsc::channel();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let spawn_result = std::thread::Builder::new()
            .name("kagari-gif-export".to_owned())
            .spawn(move || {
                let (progress_sender, progress_receiver) = std::sync::mpsc::channel();
                let render_composition = composition.clone();
                let result =
                    kagari_vfx::core::ffmpeg_export::start_gif_export_with_overwrite_tracked(
                        config,
                        progress_sender,
                        worker_cancel.clone(),
                        false,
                        move |frame| {
                            render_export_pixels_gpu_or_cpu(
                                &render_composition,
                                frame,
                                width,
                                height,
                            )
                        },
                    );
                let worker = match result {
                    Ok(worker) => worker,
                    Err(error) => {
                        let _ =
                            sender.send(kagari_vfx::core::ffmpeg_export::ExportEvent::Error(error));
                        return;
                    }
                };
                for event in progress_receiver {
                    let terminal = matches!(
                        &event,
                        kagari_vfx::core::ffmpeg_export::ExportEvent::Finished(_)
                            | kagari_vfx::core::ffmpeg_export::ExportEvent::Error(_)
                    );
                    let _ = sender.send(event);
                    if terminal {
                        break;
                    }
                }
                if worker.join().is_err() {
                    let _ = sender.send(kagari_vfx::core::ffmpeg_export::ExportEvent::Error(
                        tr_msg("GIF書き出しworkerが異常終了しました。出力を確認してください。"),
                    ));
                }
            });
        let worker = match spawn_result {
            Ok(worker) => worker,
            Err(error) => {
                self.render_status = tr_msgf(
                    "GIF 書き出しを開始できませんでした: {}",
                    &[&error.to_string()],
                );
                return;
            }
        };
        self.begin_alternate_export(&path);
        self.render_progress = 0;
        self.render_status = tr_msg("GIF を書き出しています…");
        self.render_events = Some(receiver);
        self.render_cancel = Some(cancel);
        self.render_worker = Some(worker);
        self.render_refresh_ticks = 0;
    }
}
