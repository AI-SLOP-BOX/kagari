use super::*;

impl KagariStudio {
    pub(crate) fn handle_timeline_marker_action(
        &mut self,
        action_name: &str,
        action_value: Option<ActionValue>,
        selected_row_id: Option<String>,
    ) -> bool {
        match (action_name, action_value) {
            ("timeline_zoom_in", _) => {
                self.set_timeline_zoom(2.0);
                true
            }
            ("timeline_zoom_out", _) => {
                self.set_timeline_zoom(0.5);
                true
            }
            ("timeline_zoom_fit", _) => {
                self.fit_timeline();
                true
            }
            ("timeline_zoom_to_selected", _) => {
                if let Some(id) = self.selected_layer_id.as_deref() {
                    let comp = self.project_model.active_composition();
                    let dur = comp.duration_frames.max(1);
                    if let Some(layer) = comp.layers.iter().find(|l| l.id == id) {
                        let span = layer
                            .out_frame
                            .saturating_sub(layer.in_frame)
                            .saturating_add(1)
                            .max(1);
                        self.timeline_zoom = (f64::from(dur) / f64::from(span)).clamp(1.0, 64.0);
                        self.timeline_start_frame = f64::from(layer.in_frame);
                    }
                }
                true
            }
            ("timeline_center_playhead", _) => {
                let dur = self
                    .project_model
                    .active_composition()
                    .duration_frames
                    .max(1);
                let (_, visible) = self.timeline_window(dur);
                self.timeline_start_frame = (f64::from(self.current_frame) - visible * 0.5)
                    .clamp(0.0, (f64::from(dur) - visible).max(0.0));
                true
            }
            ("toggle_timeline_nle_mode", _) => {
                self.timeline_nle_mode = !self.timeline_nle_mode;
                self.timeline_vertical_scroll = 0.0;
                true
            }
            ("toggle_timeline_height", _) => {
                self.timeline_height_expanded = !self.timeline_height_expanded;
                true
            }
            ("ripple_trim_start", _) => self.ripple_trim_start_to_playhead(),
            ("ripple_trim_end", _) => self.ripple_trim_end_to_playhead(),
            ("ripple_delete_layer", _) => self.ripple_delete_selected_layer(),
            ("close_all_timeline_gaps", _) => self.close_all_timeline_gaps(),
            ("copy_layer_attributes", _) => {
                self.copy_selected_layer_attributes();
                true
            }
            ("paste_layer_attributes", _) => {
                self.paste_selected_layer_attributes();
                true
            }
            ("apply_cross_dissolve_15f", _) => self.apply_cross_dissolve_15f(),
            ("add_power_window", _) => {
                if let Some(selected_id) = self.selected_layer_id.clone() {
                    let comp = self.project_model.active_composition_mut();
                    let cx = (comp.width as f32) * 0.5;
                    let cy = (comp.height as f32) * 0.5;
                    if let Some(layer) = comp.layers.iter_mut().find(|l| l.id == selected_id) {
                        kagari_vfx::core::pro_color_attrs::add_power_window_mask(
                            layer,
                            kagari_vfx::core::pro_color_attrs::PowerWindowShape::Ellipse,
                            cx,
                            cy,
                            cx * 0.35,
                            cy * 0.35,
                            36.0,
                            false,
                        );
                        self.mark_project_changed();
                    }
                }
                true
            }
            ("toggle_motion_path_visible", _) => {
                self.motion_path_visible = !self.motion_path_visible;
                true
            }
            ("toggle_clean_feed", _) => {
                self.clean_feed_enabled = !self.clean_feed_enabled;
                true
            }
            ("toggle_auto_keyframe", _) => {
                self.auto_keyframe_enabled = !self.auto_keyframe_enabled;
                let label = if self.auto_keyframe_enabled {
                    "自動キーフレームを有効にしました"
                } else {
                    "自動キーフレームを無効にしました"
                };
                self.coach_text(label);
                true
            }
            ("auto_silence_cut_selected", _) => {
                if let Some(selected_id) = self.selected_layer_id.clone() {
                    let comp = self.project_model.active_composition();
                    let fps = comp.fps.max(1);
                    let audio_path =
                        comp.layers
                            .iter()
                            .find(|l| l.id == selected_id)
                            .and_then(|l| match &l.layer_type {
                                kagari_vfx::core::timeline::LayerType::Audio { path, .. } => {
                                    Some(path.clone())
                                }
                                kagari_vfx::core::timeline::LayerType::Video {
                                    audio_wav, ..
                                } => audio_wav.clone(),
                                _ => None,
                            });
                    if let Some(path) = audio_path {
                        if let Ok(buf) = kagari_vfx::core::audio_engine::AudioBuffer::load_audio(
                            std::path::Path::new(&path),
                        ) {
                            let spans = kagari_vfx::core::pro_audio_edit::detect_silence_intervals(
                                &buf.samples,
                                buf.sample_rate,
                                buf.channels as usize,
                                -38.0,
                                0.4,
                                fps,
                            );
                            if !spans.is_empty() {
                                let comp_mut = self.project_model.active_composition_mut();
                                kagari_vfx::core::pro_audio_edit::apply_silence_cut_to_layer(
                                    comp_mut,
                                    &selected_id,
                                    &spans,
                                );
                                self.mark_project_changed();
                            }
                        }
                    }
                }
                true
            }
            ("multicam_sync_selected", _) => {
                let comp = self.project_model.active_composition();
                let fps = comp.fps.max(1);
                let mut candidates: Vec<(String, String)> = Vec::new();
                for l in &comp.layers {
                    if let kagari_vfx::core::timeline::LayerType::Video {
                        audio_wav: Some(wav),
                        ..
                    } = &l.layer_type
                    {
                        candidates.push((l.id.clone(), wav.clone()));
                    }
                }
                if candidates.len() >= 2 {
                    if let Ok(ref_buf) = kagari_vfx::core::audio_engine::AudioBuffer::load_audio(
                        std::path::Path::new(&candidates[0].1),
                    ) {
                        let mut offsets = Vec::new();
                        for (id, wav) in candidates.iter().skip(1) {
                            if let Ok(tgt_buf) =
                                kagari_vfx::core::audio_engine::AudioBuffer::load_audio(
                                    std::path::Path::new(wav),
                                )
                            {
                                let lag = kagari_vfx::core::multicam::estimate_audio_offset_frames(
                                    &ref_buf.samples,
                                    &tgt_buf.samples,
                                    ref_buf.sample_rate,
                                    ref_buf.channels as usize,
                                    fps,
                                    10.0,
                                );
                                offsets.push((id.clone(), lag));
                            }
                        }
                        if !offsets.is_empty() {
                            let comp_mut = self.project_model.active_composition_mut();
                            for (id, lag) in offsets {
                                kagari_vfx::core::multicam::apply_multicam_sync_offset(
                                    comp_mut, &id, lag,
                                );
                            }
                            self.mark_project_changed();
                        }
                    }
                }
                true
            }
            ("batch_export_presets_run", _) => {
                self.prepare_batch_export();
                true
            }
            ("batch_export_start", _) => {
                self.start_batch_export();
                true
            }
            ("batch_export_choose_directory", _) => {
                self.choose_batch_export_directory();
                true
            }
            ("beat_markers_from_audio", _) => {
                if let Some(selected_id) = self.selected_layer_id.clone() {
                    let comp = self.project_model.active_composition();
                    let fps = comp.fps.max(1);
                    let audio_path =
                        comp.layers
                            .iter()
                            .find(|l| l.id == selected_id)
                            .and_then(|l| match &l.layer_type {
                                kagari_vfx::core::timeline::LayerType::Audio { path, .. } => {
                                    Some(path.clone())
                                }
                                kagari_vfx::core::timeline::LayerType::Video {
                                    audio_wav, ..
                                } => audio_wav.clone(),
                                _ => None,
                            });
                    if let Some(path) = audio_path {
                        if let Ok(buf) = kagari_vfx::core::audio_engine::AudioBuffer::load_audio(
                            std::path::Path::new(&path),
                        ) {
                            let beats = kagari_vfx::core::pr_showcase::detect_audio_beat_frames(
                                &buf.samples,
                                buf.sample_rate,
                                buf.channels as usize,
                                fps,
                                1.6,
                                (fps / 3).max(4),
                            );
                            if !beats.is_empty() {
                                let comp_mut = self.project_model.active_composition_mut();
                                let added =
                                    kagari_vfx::core::pr_showcase::add_beat_markers_to_composition(
                                        comp_mut, &beats,
                                    );
                                self.save_status = format!("ビートマーカー {} 件を追加", added);
                                self.mark_project_changed();
                            }
                        }
                    }
                }
                true
            }
            ("apply_ui_showcase_zoom", _) => {
                if let Some(selected_id) = self.selected_layer_id.clone() {
                    let start = self.current_frame;
                    let fps = self.project_fps.max(1);
                    let end = start.saturating_add(fps * 2);
                    let comp_mut = self.project_model.active_composition_mut();
                    let cx = (comp_mut.width as f32) * 0.5;
                    let cy = (comp_mut.height as f32) * 0.5;
                    if kagari_vfx::core::pr_showcase::apply_ui_showcase_zoom(
                        comp_mut,
                        &selected_id,
                        start,
                        end,
                        cx,
                        cy,
                        165.0,
                        (fps / 2).max(6),
                    ) {
                        self.mark_project_changed();
                    }
                }
                true
            }
            ("add_kinetic_title", _) => {
                let start = self.current_frame;
                let fps = self.project_fps.max(1);
                let comp_mut = self.project_model.active_composition_mut();
                let id = kagari_vfx::core::pr_showcase::create_kinetic_title_layer(
                    comp_mut,
                    "Built for Speed.",
                    kagari_vfx::core::pr_showcase::KineticTypographyPreset::MaskRevealUp,
                    start,
                    fps * 3,
                );
                self.select_layer_for_editing(Some(id));
                self.mark_project_changed();
                true
            }
            ("toggle_viewport_split_wipe", _) => {
                self.viewport_split_wipe_enabled = !self.viewport_split_wipe_enabled;
                true
            }
            ("apply_look_teal_orange", _)
            | ("apply_look_film_halation", _)
            | ("apply_look_cyberpunk", _)
            | ("apply_look_clean_commercial", _)
            | ("apply_look_electric_arc", _)
            | ("apply_look_analog_glitch", _)
            | ("apply_look_dream_bloom", _) => {
                use kagari_vfx::core::cinematic_looks::{CinematicLookPreset, apply_cinematic_look_to_layer};
                let (preset, label_ja) = match action_name {
                    "apply_look_teal_orange" => (CinematicLookPreset::TealAndOrange, "ティール＆オレンジ"),
                    "apply_look_film_halation" => (CinematicLookPreset::FilmHalation35mm, "フィルムハレーション"),
                    "apply_look_cyberpunk" => (CinematicLookPreset::CyberpunkNeon, "サイバーパンク"),
                    "apply_look_clean_commercial" => (CinematicLookPreset::CleanCommercial, "クリーン商用"),
                    "apply_look_electric_arc" => (CinematicLookPreset::ElectricArc, "エレクトリックアーク"),
                    "apply_look_analog_glitch" => (CinematicLookPreset::AnalogGlitch, "アナロググリッチ"),
                    _ => (CinematicLookPreset::DreamBloom, "ドリームブルーム"),
                };
                if let Some(selected_id) = self.selected_layer_id.clone() {
                    let added = {
                        let comp_mut = self.project_model.active_composition_mut();
                        if let Some(layer) = comp_mut.layers.iter_mut().find(|l| l.id == selected_id) {
                            apply_cinematic_look_to_layer(layer, preset)
                        } else {
                            0
                        }
                    };
                    if added > 0 {
                        self.mark_project_changed();
                        let label = crate::ame_studio_rust_i18n::tr(label_ja);
                        let hist = crate::ame_studio_rust_i18n::trf("ルック適用: {}", &[&label]);
                        self.name_last_history_action(&hist);
                        let coach = crate::ame_studio_rust_i18n::trf(
                            "「{}」ルックを適用しました (+{} エフェクト)",
                            &[&label, &added.to_string()],
                        );
                        self.coach_text(&coach);
                    } else {
                        self.coach_text("ルックを適用するレイヤーを選択してください");
                    }
                }
                true
            }
            ("export_lufs_normalize_changed", Some(ActionValue::Checked(val))) => {
                if !self.export_in_progress() {
                    self.export_lufs_normalize = val;
                }
                true
            }
            ("export_auto_ducking_changed", Some(ActionValue::Checked(val))) => {
                if !self.export_in_progress() {
                    self.export_auto_ducking = val;
                }
                true
            }
            ("export_preset_youtube_4k", _) => {
                if !self.export_in_progress() {
                    self.set_video_export_codec("H.264 · MP4");
                    self.video_export_quality = 92;
                    self.export_lufs_normalize = true;
                    self.render_status =
                        crate::ame_studio_rust_i18n::tr("書き出しプリセットを適用しました。");
                }
                true
            }
            ("export_preset_master_prores", _) => {
                if !self.export_in_progress() {
                    self.set_video_export_codec("ProRes 422 · MOV");
                    self.export_lufs_normalize = true;
                    self.render_status =
                        crate::ame_studio_rust_i18n::tr("書き出しプリセットを適用しました。");
                }
                true
            }
            ("export_preset_shorts_9x16", _) => {
                if !self.export_in_progress() {
                    self.set_video_export_codec("H.264 · MP4");
                    self.video_export_quality = 90;
                    self.export_lufs_normalize = true;
                    self.render_status =
                        crate::ame_studio_rust_i18n::tr("書き出しプリセットを適用しました。");
                }
                true
            }
            ("smart_reframe_9x16", _) | ("smart_reframe_1x1", _) | ("smart_reframe_4x5", _) => {
                if self.export_in_progress() {
                    return true;
                }
                use kagari_vfx::core::smart_reframe::{
                    apply_smart_reframe_to_composition, ReframeTargetAspect,
                };
                let (aspect, label) = match action_name {
                    "smart_reframe_1x1" => (ReframeTargetAspect::Square1x1, "1:1"),
                    "smart_reframe_4x5" => (ReframeTargetAspect::Portrait4x5, "4:5"),
                    _ => (ReframeTargetAspect::Vertical9x16, "9:16"),
                };
                let comp_mut = self.project_model.active_composition_mut();
                let kfs = apply_smart_reframe_to_composition(comp_mut, aspect);
                self.render_status = crate::ame_studio_rust_i18n::trf(
                    "画角変換 {}（{} キーフレーム）",
                    &[label, &kfs.to_string()],
                );
                self.mark_project_changed();
                true
            }
            ("timeline_pan_left", _) => {
                self.pan_timeline(-1.0);
                true
            }
            ("timeline_pan_right", _) => {
                self.pan_timeline(1.0);
                true
            }
            ("add_timeline_marker", _) => {
                let composition = self.project_model.active_composition_mut();
                if let Some(marker) = composition
                    .markers
                    .iter()
                    .find(|marker| marker.frame == self.current_frame)
                {
                    self.selected_marker_frame = Some(marker.frame);
                } else {
                    let label = format!("マーカー {}", composition.markers.len() + 1);
                    composition
                        .markers
                        .push(kagari_vfx::core::timeline::TimelineMarker {
                            frame: self.current_frame,
                            label,
                            color: [1.0, 0.38, 0.08],
                        });
                    self.selected_marker_frame = Some(self.current_frame);
                    self.mark_project_changed();
                };
                true
            }
            ("cycle_timeline_marker_color", _) => {
                if let Some(frame) = self.selected_marker_frame {
                    let (name, color) = {
                        let comp = self.project_model.active_composition_mut();
                        let Some(marker) = comp.markers.iter_mut().find(|m| m.frame == frame) else {
                            return true;
                        };
                        let (name, next) = crate::ame_studio_marker_colors::next_marker_color(marker.color);
                        marker.color = next;
                        (name, next)
                    };
                    self.mark_project_changed();
                    self.name_last_history_action("マーカー色を変更");
                    self.coach_text(&crate::ame_studio_rust_i18n::trf(
                        "マーカー色を変更しました: {}",
                        &[&crate::ame_studio_rust_i18n::tr(name)],
                    ));
                }
                true
            }
            ("cycle_layer_marker_color", _) => {
                if let (Some(layer_id), Some(frame)) =
                    (self.selected_layer_id.clone(), self.selected_layer_marker_frame)
                {
                    let name = {
                        let comp = self.project_model.active_composition_mut();
                        let Some(layer) =
                            comp.layers.iter_mut().find(|l| l.id == layer_id && !l.locked)
                        else {
                            return true;
                        };
                        let Some(marker) = layer.markers.iter_mut().find(|m| m.frame == frame) else {
                            return true;
                        };
                        let (name, next) = crate::ame_studio_marker_colors::next_marker_color(marker.color);
                        marker.color = next;
                        name
                    };
                    self.mark_project_changed();
                    self.name_last_history_action("レイヤーマーカー色を変更");
                    self.coach_text(&crate::ame_studio_rust_i18n::trf(
                        "レイヤーマーカー色を変更しました: {}",
                        &[&crate::ame_studio_rust_i18n::tr(name)],
                    ));
                }
                true
            }
            ("prev_timeline_marker", _) => {
                let comp = self.project_model.active_composition();
                let max_frame = comp.duration_frames.saturating_sub(1);
                if let Some(prev) = comp
                    .markers
                    .iter()
                    .map(|m| m.frame)
                    .filter(|&f| f < self.current_frame)
                    .max()
                {
                    self.selected_marker_frame = Some(prev);
                    self.current_frame = prev.min(max_frame);
                    self.current_time = format_timecode(self.current_frame, self.project_fps);
                }
                true
            }
            ("next_timeline_marker", _) => {
                let comp = self.project_model.active_composition();
                let max_frame = comp.duration_frames.saturating_sub(1);
                if let Some(next) = comp
                    .markers
                    .iter()
                    .map(|m| m.frame)
                    .filter(|&f| f > self.current_frame)
                    .min()
                {
                    self.selected_marker_frame = Some(next);
                    self.current_frame = next.min(max_frame);
                    self.current_time = format_timecode(self.current_frame, self.project_fps);
                }
                true
            }
            ("go_timeline_marker", _) => {
                if let Some(frame) = selected_row_id.and_then(|id| id.parse::<u32>().ok()) {
                    if self
                        .project_model
                        .active_composition()
                        .markers
                        .iter()
                        .any(|marker| marker.frame == frame)
                    {
                        self.selected_marker_frame = Some(frame);
                        self.current_frame = frame.min(
                            self.project_model
                                .active_composition()
                                .duration_frames
                                .saturating_sub(1),
                        );
                        self.current_time = format_timecode(self.current_frame, self.project_fps);
                    }
                };
                true
            }
            ("remove_timeline_marker", _) => {
                if let Some(frame) = self.selected_marker_frame {
                    let composition = self.project_model.active_composition_mut();
                    let old_len = composition.markers.len();
                    composition.markers.retain(|marker| marker.frame != frame);
                    self.selected_marker_frame = None;
                    if composition.markers.len() != old_len {
                        self.mark_project_changed();
                    }
                };
                true
            }
            ("timeline_marker_label_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("timeline_marker_label_changed", "マーカー名を変更");
                if let Some(frame) = self.selected_marker_frame {
                    let label = value.trim().chars().take(128).collect::<String>();
                    if !label.is_empty() {
                        if let Some(marker) = self
                            .project_model
                            .active_composition_mut()
                            .markers
                            .iter_mut()
                            .find(|marker| marker.frame == frame)
                        {
                            if marker.label != label {
                                marker.label = label;
                                self.mark_project_changed();
                            }
                        }
                    }
                };
                true
            }
            ("timeline_marker_frame_changed", Some(ActionValue::Text(value))) => {
                if let (Some(old_frame), Ok(requested_frame)) =
                    (self.selected_marker_frame, value.trim().parse::<u32>())
                {
                    let duration = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .max(1);
                    let new_frame = requested_frame.min(duration - 1);
                    let composition = self.project_model.active_composition_mut();
                    if !composition
                        .markers
                        .iter()
                        .any(|marker| marker.frame == new_frame && marker.frame != old_frame)
                    {
                        if let Some(marker) = composition
                            .markers
                            .iter_mut()
                            .find(|marker| marker.frame == old_frame)
                        {
                            if marker.frame != new_frame {
                                marker.frame = new_frame;
                                self.selected_marker_frame = Some(new_frame);
                                self.mark_project_changed();
                            }
                        }
                    }
                };
                true
            }
            ("add_layer_marker", _) => {
                if let Some(layer_id) = self.selected_layer_id.as_deref() {
                    let frame = self.current_frame;
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        if layer.markers.iter().any(|marker| marker.frame == frame) {
                            self.selected_layer_marker_frame = Some(frame);
                        } else {
                            let label = format!("マーカー {}", layer.markers.len() + 1);
                            layer
                                .markers
                                .push(kagari_vfx::core::timeline::TimelineMarker {
                                    frame,
                                    label,
                                    color: [0.22, 0.72, 0.68],
                                });
                            self.selected_layer_marker_frame = Some(frame);
                            self.mark_project_changed();
                        }
                    }
                };
                true
            }
            ("go_layer_marker", ref val) => {
                let frame_opt = match val {
                    Some(ActionValue::Text(s)) => s.parse::<u32>().ok(),
                    _ => selected_row_id.and_then(|id| id.parse::<u32>().ok()),
                };
                if let (Some(layer_id), Some(frame)) =
                    (self.selected_layer_id.as_deref(), frame_opt)
                {
                    if self
                        .project_model
                        .active_composition()
                        .layers
                        .iter()
                        .find(|layer| layer.id == layer_id)
                        .is_some_and(|layer| {
                            layer.markers.iter().any(|marker| marker.frame == frame)
                        })
                    {
                        self.selected_layer_marker_frame = Some(frame);
                        self.current_frame = frame.min(
                            self.project_model
                                .active_composition()
                                .duration_frames
                                .saturating_sub(1),
                        );
                        self.current_time = format_timecode(self.current_frame, self.project_fps);
                    }
                };
                true
            }
            ("remove_layer_marker", _) => {
                if let (Some(layer_id), Some(frame)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_layer_marker_frame,
                ) {
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        let old_len = layer.markers.len();
                        layer.markers.retain(|marker| marker.frame != frame);
                        if layer.markers.len() != old_len {
                            self.selected_layer_marker_frame = None;
                            self.mark_project_changed();
                        }
                    }
                };
                true
            }
            ("layer_marker_label_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("layer_marker_label_changed", "マーカー名を変更");
                if let (Some(layer_id), Some(frame)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_layer_marker_frame,
                ) {
                    let label = value.trim().chars().take(128).collect::<String>();
                    if !label.is_empty() {
                        if let Some(marker) = self
                            .project_model
                            .active_composition_mut()
                            .layers
                            .iter_mut()
                            .find(|layer| layer.id == layer_id && !layer.locked)
                            .and_then(|layer| {
                                layer
                                    .markers
                                    .iter_mut()
                                    .find(|marker| marker.frame == frame)
                            })
                        {
                            if marker.label != label {
                                marker.label = label;
                                self.mark_project_changed();
                            }
                        }
                    }
                };
                true
            }
            ("layer_marker_frame_changed", Some(ActionValue::Text(value))) => {
                if let (Some(layer_id), Some(old_frame), Ok(requested_frame)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_layer_marker_frame,
                    value.trim().parse::<u32>(),
                ) {
                    let duration = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .max(1);
                    let new_frame = requested_frame.min(duration - 1);
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        if !layer
                            .markers
                            .iter()
                            .any(|marker| marker.frame == new_frame && marker.frame != old_frame)
                        {
                            if let Some(marker) = layer
                                .markers
                                .iter_mut()
                                .find(|marker| marker.frame == old_frame)
                            {
                                if marker.frame != new_frame {
                                    marker.frame = new_frame;
                                    self.selected_layer_marker_frame = Some(new_frame);
                                    self.mark_project_changed();
                                }
                            }
                        }
                    }
                };
                true
            }
            _ => false,
        }
    }
}
