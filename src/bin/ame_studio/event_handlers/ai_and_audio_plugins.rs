use super::*;

impl KagariStudio {
    pub(super) fn handle_ai_and_audio_plugin_action(&mut self, action_name: &str) -> bool {
        match action_name {
            "scan_hirari_audio_plugins" => {
                let found =
                    kagari_vfx::core::hirari_plugin_bridge::discover_installed_audio_plugins();
                let worker_ok =
                    kagari_vfx::core::hirari_plugin_bridge::find_hirari_worker_binary().is_some();
                let clap_n = found
                    .iter()
                    .filter(|p| {
                        p.format == kagari_vfx::core::hirari_plugin_bridge::AudioPluginFormat::Clap
                    })
                    .count();
                let vst3_n = found
                    .iter()
                    .filter(|p| {
                        p.format == kagari_vfx::core::hirari_plugin_bridge::AudioPluginFormat::Vst3
                    })
                    .count();
                let au_n = found
                    .iter()
                    .filter(|p| {
                        p.format
                            == kagari_vfx::core::hirari_plugin_bridge::AudioPluginFormat::AudioUnit
                    })
                    .count();
                self.audio_plugin_status = format!(
                    "Plugins: {} (CLAP {}, VST3 {}, AU {}) · Hirari Worker: {}",
                    found.len(),
                    clap_n,
                    vst3_n,
                    au_n,
                    if worker_ok { "Ready" } else { "Standby" }
                );
                self.detected_audio_plugins = found;
                self.sync_bindings_logged();
                true
            }
            "scan_local_ai_models" => {
                let report = kagari_vfx::core::local_ai_models::diagnose_local_ai();
                if report.discovered_models.is_empty() {
                    self.local_ai_status = report.summary_line();
                } else {
                    let preview = report
                        .discovered_models
                        .iter()
                        .take(3)
                        .map(|m| format!("{} [{}]", m.name, m.task.label()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let runner = report.runner_label.as_deref().unwrap_or("Runner Missing");
                    self.local_ai_status = format!(
                        "Local AI: {} ({}) · {}",
                        report.discovered_models.len(),
                        preview,
                        runner
                    );
                }
                self.local_ai_models = report.discovered_models;
                self.sync_bindings_logged();
                true
            }
            "setup_local_ai_env" => {
                match kagari_vfx::core::local_ai_models::setup_local_ai_environment() {
                    Ok(res) => {
                        self.local_ai_status = res.message;
                        self.local_ai_models =
                            kagari_vfx::core::local_ai_models::discover_local_ai_models();
                    }
                    Err(err) => {
                        self.local_ai_status = format!("Local AI setup: {err}");
                    }
                }
                self.sync_bindings_logged();
                true
            }
            "run_local_ai_model" => {
                if self.local_ai_models.is_empty() {
                    self.local_ai_models =
                        kagari_vfx::core::local_ai_models::discover_local_ai_models();
                }
                let Some(model) = self.local_ai_models.first().cloned() else {
                    self.local_ai_status = "Local AI: 0 models (~/.kagari/models)".to_owned();
                    self.sync_bindings_logged();
                    return true;
                };
                let Some(layer_id) = self.selected_layer_id.clone() else {
                    self.local_ai_status = "Local AI: レイヤーを選択してください".to_owned();
                    self.sync_bindings_logged();
                    return true;
                };
                let (w, h, frame, layer_idx) = {
                    let comp = self.project_model.active_composition();
                    let Some(idx) = comp.layers.iter().position(|l| l.id == layer_id) else {
                        return true;
                    };
                    (
                        comp.width.max(1),
                        comp.height.max(1),
                        self.current_frame,
                        idx,
                    )
                };
                let rgba_in = kagari_vfx::core::software_renderer::render_frame_to_pixels_filtered(
                    self.project_model.active_composition(),
                    frame,
                    w,
                    h,
                    0.0,
                    0,
                    Some(layer_idx),
                );
                match kagari_vfx::core::local_ai_models::run_local_ai_image_model(
                    &model, w, h, &rgba_in,
                ) {
                    Ok(rgba_out) => {
                        let Some(img) = image::RgbaImage::from_raw(w, h, rgba_out) else {
                            self.local_ai_status = "Local AI: 出力バッファ変換に失敗".to_owned();
                            self.sync_bindings_logged();
                            return true;
                        };
                        let cache_dir = std::env::temp_dir().join("kagari_local_ai");
                        let _ = std::fs::create_dir_all(&cache_dir);
                        let stamp = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_nanos())
                            .unwrap_or_default();
                        let out_png = cache_dir.join(format!("ai_{}_{stamp}.png", model.name));
                        if let Err(err) = img.save(&out_png) {
                            self.local_ai_status = format!("Local AI save error: {err}");
                        } else {
                            let source_path = out_png.display().to_string();
                            let label = format!("AI: {} ({})", model.name, model.task.label());
                            self.register_project_asset(
                                label.clone(),
                                kagari_vfx::core::timeline::ProjectItemType::Image {
                                    path: source_path.clone(),
                                    width: w,
                                    height: h,
                                },
                            );
                            self.add_canvas_layer(
                                label,
                                kagari_vfx::core::timeline::LayerType::Image { path: source_path },
                                [f64::from(w) * 0.5, f64::from(h) * 0.5],
                            );
                            self.local_ai_status =
                                format!("Local AI 完了: {} [{}]", model.name, model.task.label());
                        }
                    }
                    Err(err) => {
                        self.local_ai_status = format!("Local AI error: {err}");
                    }
                }
                self.sync_bindings_logged();
                true
            }
            "attach_hirari_audio_plugin" => {
                if let Some(layer_id) = self.selected_layer_id.clone() {
                    use kagari_vfx::core::hirari_plugin_bridge::{
                        compute_plugin_state_checksum, AudioPluginFormat, AudioPluginSlot,
                    };
                    let detected = self.detected_audio_plugins.clone();
                    let attached_msg = if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|l| l.id == layer_id && !l.locked)
                    {
                        let next_idx = layer.audio_plugins.len();
                        let (name, format, path) = if let Some(p) = detected.get(next_idx) {
                            (p.name.clone(), p.format, p.path.clone())
                        } else {
                            (
                                format!("Hirari Limiter {}", next_idx + 1),
                                AudioPluginFormat::Clap,
                                std::path::PathBuf::from("builtin://hirari-limiter.clap"),
                            )
                        };
                        let sum = compute_plugin_state_checksum(name.as_bytes());
                        layer.audio_plugins.push(AudioPluginSlot {
                            id: format!("fx_{}", next_idx + 1),
                            name: name.clone(),
                            format,
                            path,
                            bypassed: false,
                            state_checksum: sum,
                        });
                        Some(format!("FX追加: {name} ({})", format.label()))
                    } else {
                        None
                    };
                    if let Some(msg) = attached_msg {
                        self.audio_plugin_status = msg;
                        self.mark_project_changed();
                        self.sync_bindings_logged();
                    }
                }
                true
            }
            "toggle_hirari_audio_plugin_bypass" => {
                if let Some(layer_id) = self.selected_layer_id.clone() {
                    let toggled_msg = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|l| l.id == layer_id && !l.locked)
                        .and_then(|layer| {
                            layer.audio_plugins.last_mut().map(|last| {
                                last.bypassed = !last.bypassed;
                                if last.bypassed {
                                    format!("FXバイパス: {}", last.name)
                                } else {
                                    format!("FX有効: {}", last.name)
                                }
                            })
                        });
                    if let Some(msg) = toggled_msg {
                        self.audio_plugin_status = msg;
                        self.mark_project_changed();
                        self.sync_bindings_logged();
                    }
                }
                true
            }
            "export_color_wheel_cube_lut" => {
                let params = self
                    .compositor_graph
                    .nodes
                    .values()
                    .find_map(|n| match n.kind {
                        kagari_vfx::core::compositor_node_graph::NodeKind::ColorWheelGrade(p) => {
                            Some(p)
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                let title = if self.project_name.trim().is_empty() {
                    "Kagari Look"
                } else {
                    self.project_name.trim()
                };
                let cube = kagari_vfx::core::color_qualifier_lut::export_color_wheel_to_cube_lut(
                    &params, 33, title,
                );
                let out_path = std::env::temp_dir().join("kagari_grade_33.cube");
                match std::fs::write(&out_path, cube) {
                    Ok(()) => {
                        self.node_graph_status =
                            format!("3D LUT書き出し完了: {}", out_path.display());
                    }
                    Err(err) => {
                        self.node_graph_status = format!("3D LUT書き出し失敗: {err}");
                    }
                }
                self.sync_bindings_logged();
                true
            }
            "auto_sync_audio_layers" => {
                let Some(target_id) = self.selected_layer_id.clone() else {
                    self.audio_plugin_status = "同期対象レイヤーを選択してください".to_owned();
                    self.sync_bindings_logged();
                    return true;
                };
                let audio_path_of = |l: &kagari_vfx::core::timeline::Layer| -> Option<String> {
                    match &l.layer_type {
                        kagari_vfx::core::timeline::LayerType::Audio { path, .. } => {
                            Some(path.clone())
                        }
                        kagari_vfx::core::timeline::LayerType::Video { source, .. } => {
                            Some(source.clone())
                        }
                        _ => None,
                    }
                };
                let (ref_id, ref_path, target_path) = {
                    let comp = self.project_model.active_composition();
                    let Some(t_layer) = comp.layers.iter().find(|l| l.id == target_id) else {
                        return true;
                    };
                    let Some(t_path) = audio_path_of(t_layer) else {
                        self.audio_plugin_status =
                            "選択レイヤーに音声/動画パスがありません".to_owned();
                        self.sync_bindings_logged();
                        return true;
                    };
                    let Some((r_id, r_path)) = comp
                        .layers
                        .iter()
                        .filter(|l| l.id != target_id)
                        .find_map(|l| audio_path_of(l).map(|p| (l.id.clone(), p)))
                    else {
                        self.audio_plugin_status =
                            "基準となる別の音声/動画レイヤーが見つかりません".to_owned();
                        self.sync_bindings_logged();
                        return true;
                    };
                    (r_id, r_path, t_path)
                };
                let to_mono = |buf: kagari_vfx::core::audio_engine::AudioBuffer| -> Vec<f32> {
                    buf.samples
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| 0.5 * (c[0] + c[1]))
                        .collect()
                };
                match (
                    kagari_vfx::core::audio_engine::AudioBuffer::load_audio(std::path::Path::new(
                        &ref_path,
                    )),
                    kagari_vfx::core::audio_engine::AudioBuffer::load_audio(std::path::Path::new(
                        &target_path,
                    )),
                ) {
                    (Ok(ref_buf), Ok(tgt_buf)) => {
                        let sr = ref_buf.sample_rate.max(8000);
                        let ref_mono = to_mono(ref_buf);
                        let tgt_mono = to_mono(tgt_buf);
                        match kagari_vfx::core::nle_edit::sync_layer_to_reference_by_audio(
                            self.project_model.active_composition_mut(),
                            &ref_id,
                            &target_id,
                            &ref_mono,
                            &tgt_mono,
                            sr,
                        ) {
                            Ok(delta) => {
                                self.audio_plugin_status =
                                    format!("波形自動同期完了: {delta:+} frames");
                                self.mark_project_changed();
                            }
                            Err(err) => {
                                self.audio_plugin_status = format!("波形自動同期エラー: {err}");
                            }
                        }
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        self.audio_plugin_status = format!("音声読込エラー: {e}");
                    }
                }
                self.sync_bindings_logged();
                true
            }
            _ => false,
        }
    }
}
