use super::*;

impl KagariStudio {
    pub(super) fn handle_secondary_action(
        &mut self,
        action_name: &str,
        action_val: Option<ActionValue>,
        selected_row_id: Option<String>,
    ) -> bool {
        match (action_name, action_val) {
            ("import_dropped_file", Some(ActionValue::Drop { payload: path, .. })) => {
                self.import_dropped_file(&path);
            }
            ("audio_volume_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_audio_volume(&value)
            }
            ("keyframe_audio_volume", _) => self.add_selected_audio_volume_keyframe(),
            ("audio_to_keyframes", _) => self.convert_selected_audio_to_keyframes(),
            (name, _) if self.handle_ai_and_audio_plugin_action(name) => {}
            ("audio_track_volume_changed", Some(ActionValue::Text(value))) => {
                if let Some(id) = selected_row_id.as_deref() {
                    self.update_audio_volume_for_layer(id, &value);
                }
            }
            ("audio_track_volume_keyframe", _) => {
                if let Some(id) = selected_row_id.as_deref() {
                    self.add_audio_volume_keyframe_for_layer(id);
                }
            }
            ("video_speed_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_video_speed(&value)
            }
            ("toggle_video_time_remap", _) => self.toggle_selected_video_time_remap(),
            ("toggle_video_posterize", _) => self.toggle_selected_video_posterize(),
            ("toggle_precomp_collapse_transforms", _) => {
                if let Some(layer_id) = self.selected_layer_id.as_deref() {
                    let changed = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| {
                            layer.id == layer_id
                                && !layer.locked
                                && matches!(
                                    &layer.layer_type,
                                    kagari_vfx::core::timeline::LayerType::PreComp { .. }
                                )
                        })
                        .map(|layer| layer.is_collapsed = !layer.is_collapsed)
                        .is_some();
                    if changed {
                        self.mark_project_changed();
                    }
                }
            }
            ("video_posterize_fps_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_video_posterize_fps(&value)
            }
            ("cycle_layer_proxy_resolution", _) => self.cycle_selected_layer_proxy_resolution(),
            ("select_layer_proxy_resolution", Some(ActionValue::Text(label))) => {
                self.set_selected_layer_proxy_resolution(&label);
            }
            ("toggle_layer_proxy", _) => self.toggle_selected_layer_proxy(),
            ("clear_layer_proxy", _) => self.clear_selected_layer_proxy(),
            ("generate_layer_proxy", _) => self.start_selected_layer_proxy_generation(),
            ("cancel_layer_proxy_generation", _) => self.cancel_layer_proxy_generation(),
            ("ease_selected_layer", _) => self.ease_selected_layer_keyframes(),
            ("open_recent_project", _) => {
                if let Some(path) = selected_row_id.and_then(|path| {
                    self.recent_projects
                        .iter()
                        .find(|item| item.path.as_os_str().to_string_lossy() == path)
                        .map(|item| item.path.clone())
                }) {
                    self.active_project_path = Some(path.display().to_string());
                    self.request_project_open(&path);
                }
            }
            ("project_sort_changed", Some(ActionValue::Text(sort))) => {
                self.project_sort = sort;
            }
            ("project_sort_toggle_dir", _) => {
                self.project_sort_desc = !self.project_sort_desc;
            }
            ("project_sort_by_name", _) => {
                if self.project_sort == "name" {
                    self.project_sort_desc = !self.project_sort_desc;
                } else {
                    self.project_sort = "name".to_owned();
                    self.project_sort_desc = false;
                }
            }
            ("project_sort_by_updated", _) => {
                if self.project_sort == "updated" {
                    self.project_sort_desc = !self.project_sort_desc;
                } else {
                    self.project_sort = "updated".to_owned();
                    self.project_sort_desc = true;
                }
            }
            ("project_toggle_select", _) => {
                if let Some(path) = selected_row_id {
                    let key = path.to_owned();
                    if self.selected_project_paths.remove(&key) {
                        self.active_project_path = self.selected_project_paths.first().cloned();
                    } else {
                        self.selected_project_paths.insert(key.clone());
                        self.active_project_path = Some(key);
                    }
                }
            }
            ("project_clear_selection", _) => {
                self.selected_project_paths.clear();
                self.active_project_path = None;
            }
            ("project_open_selected", _) => {
                let target_key = self
                    .active_project_path
                    .clone()
                    .or_else(|| self.selected_project_paths.iter().next().cloned())
                    .or_else(|| {
                        self.recent_projects
                            .first()
                            .map(|item| item.path.display().to_string())
                    });
                if let Some(path) = target_key.and_then(|key| {
                    self.recent_projects
                        .iter()
                        .find(|item| item.path.display().to_string() == key)
                        .map(|item| item.path.clone())
                }) {
                    self.request_project_open(&path);
                }
            }
            ("project_remove_selected", _) => {
                let mut removed = self.selected_project_paths.clone();
                if let Some(key) = selected_row_id {
                    if !removed.contains(&key) {
                        removed.clear();
                        removed.insert(key);
                    }
                } else if removed.is_empty() {
                    removed.extend(self.active_project_path.clone());
                }
                if !removed.is_empty() {
                    match update_recent_paths(|recent| recent.retain(|p| !removed.contains(p))) {
                        Ok(()) => {
                            self.recent_projects.retain(|item| {
                                !removed.contains(item.path.to_string_lossy().as_ref())
                            });
                            self.selected_project_paths
                                .retain(|key| !removed.contains(key));
                            if self
                                .active_project_path
                                .as_ref()
                                .is_some_and(|p| removed.contains(p))
                            {
                                self.active_project_path = None;
                            }
                        }
                        Err(error) => self.set_document(
                            &crate::ame_studio_rust_i18n::tr(
                                "最近のプロジェクトを更新できませんでした",
                            ),
                            &error,
                        ),
                    }
                }
            }
            ("project_reveal_item", _) => {
                if let Some(path) = selected_row_id.and_then(|key| {
                    self.recent_projects
                        .iter()
                        .find(|item| item.path.display().to_string() == key)
                        .map(|item| item.path.clone())
                }) {
                    #[cfg(target_os = "macos")]
                    {
                        let _ = std::process::Command::new("open")
                            .arg("-R")
                            .arg(&path)
                            .spawn();
                    }
                    #[cfg(target_os = "linux")]
                    {
                        if let Some(parent) = path.parent() {
                            let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
                        }
                    }
                    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
                    {
                        let _ = &path;
                    }
                }
            }
            ("project_duplicate_item", _) => {
                if let Some(item) = selected_row_id.and_then(|key| {
                    self.recent_projects
                        .iter()
                        .find(|item| item.path.display().to_string() == key)
                        .cloned()
                }) {
                    let stem = item
                        .path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&item.name);
                    let ext = item
                        .path
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("json");
                    let copy_path = item.path.with_file_name(format!("{stem}_copy.{ext}"));
                    if item.path.exists() {
                        let _ = std::fs::copy(&item.path, &copy_path);
                    }
                    let mut dup = item.clone();
                    dup.name = format!("{} のコピー", item.name);
                    dup.path = copy_path;
                    dup.path_label = format!(".../projects/{}_copy.{ext}", stem);
                    self.recent_projects.insert(0, dup);
                }
            }
            ("request_remove_selected_layer", _) => self.request_remove_selected_layer(),
            ("confirm_remove_selected_layer", _) => {
                self.layer_remove_confirm_open = false;
                self.remove_selected_layer();
            }
            ("cancel_remove_selected_layer", _) => {
                self.layer_remove_confirm_open = false;
            }
            ("move_layer_up", _) => self.move_selected_layer(-1),
            ("move_layer_down", _) => self.move_selected_layer(1),
            ("move_layer_to_start", _) => self.move_selected_layer_to_edge(-1),
            ("move_layer_to_end", _) => self.move_selected_layer_to_edge(1),
            ("move_timeline_layer_up", _) => {
                if let Some(id) = selected_row_id.as_deref() {
                    self.move_layer_by_id(id, -1);
                }
            }
            ("move_timeline_layer_down", _) => {
                if let Some(id) = selected_row_id.as_deref() {
                    self.move_layer_by_id(id, 1);
                }
            }
            ("duplicate_selected_layer", _) => self.duplicate_selected_layer(),
            ("precompose_selected_layers", _) => self.precompose_selected_layers(),
            ("open_selected_precomp", _) => self.open_selected_precomp(),
            ("exit_sub_composition", _) => self.exit_sub_composition(),
            ("git_init_repo", _) => self.git_init_repo(),
            ("git_refresh_status", _) => self.refresh_git_status(),
            ("git_commit_message_changed", Some(ActionValue::Text(value))) => {
                self.git_commit_message = value;
            }
            ("git_commit_checkpoint", _) => self.git_commit_checkpoint(),
            ("git_branch_input_changed", Some(ActionValue::Text(value))) => {
                self.git_branch_input = value;
            }
            ("git_switch_branch", _) => self.git_switch_branch(),
            ("git_restore_commit", _) => {
                if let Some(rev) = selected_row_id.as_deref() {
                    self.git_restore_commit(rev);
                }
            }
            ("collect_project_files", _) => self.collect_project_files_action(),
            ("emitter_rate_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("rate", &value)
            }
            ("emitter_radius_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("radius", &value)
            }
            ("emitter_spread_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("spread", &value)
            }
            ("emitter_speed_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("speed", &value)
            }
            ("emitter_speed_variance_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("speed_variance", &value)
            }
            ("emitter_lifetime_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("lifetime", &value)
            }
            ("emitter_size_start_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("size_start", &value)
            }
            ("emitter_size_end_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("size_end", &value)
            }
            ("emitter_opacity_start_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("opacity_start", &value)
            }
            ("emitter_opacity_end_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("opacity_end", &value)
            }
            ("emitter_gravity_y_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("gravity_y", &value)
            }
            ("emitter_wind_x_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("wind_x", &value)
            }
            ("emitter_turbulence_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("turbulence", &value)
            }
            ("emitter_drag_changed", Some(ActionValue::Text(value))) => {
                self.update_selected_emitter("drag", &value)
            }
            ("emitter_shape_point", _) => self
                .set_selected_emitter_shape(kagari_vfx::core::particle_system::EmitterShape::Point),
            ("emitter_shape_circle_select", _) => self.set_selected_emitter_shape(
                kagari_vfx::core::particle_system::EmitterShape::Circle,
            ),
            ("add_motion_tracker", _) => {
                if let Some(layer_id) = self.selected_layer_id.clone() {
                    let comp = self.project_model.active_composition_mut();
                    if let Some(layer) = comp.layers.iter_mut().find(|l| l.id == layer_id) {
                        let tracker_num = layer.trackers.len() + 1;
                        let tracker_id = format!("tracker_{}_{}", layer.id, tracker_num);
                        let tracker_name = format!("トラッカー {tracker_num}");
                        let initial_pos = layer.transform.position.evaluate(self.current_frame);
                        layer
                            .trackers
                            .push(kagari_vfx::core::timeline::TrackerPoint::new(
                                tracker_id,
                                tracker_name,
                                initial_pos,
                            ));
                        self.selected_tracker_idx = layer.trackers.len().saturating_sub(1);
                        self.tracker_status = crate::ame_studio_rust_i18n::trf("トラッカー {} を作成しました", &[&tracker_num.to_string()]);
                        self.mark_project_changed();
                    }
                }
            }
            ("analyze_motion_track_forward", _) => {
                if let Some(layer_id) = self.selected_layer_id.clone() {
                    let comp = self.project_model.active_composition_mut();
                    if let Some(layer_idx) = comp.layers.iter().position(|l| l.id == layer_id) {
                        let duration = comp.duration_frames;
                        let tracker_idx = self.selected_tracker_idx;
                        let start_frame = self.current_frame;
                        let end_frame = (start_frame + 60).min(duration.saturating_sub(1));
                        kagari_vfx::core::tracker_engine::TrackerEngine::analyze_track(
                            comp,
                            layer_idx,
                            tracker_idx,
                            start_frame,
                            end_frame,
                        );
                        self.tracker_status = crate::ame_studio_rust_i18n::trf("フレーム {}〜{} を解析完了", &[&start_frame.to_string(), &end_frame.to_string()]);
                        self.mark_project_changed();
                    }
                }
            }
            ("apply_motion_track_to_target", _) => {
                if let (Some(source_id), Some(target_id)) = (
                    self.selected_layer_id.clone(),
                    self.selected_tracker_target_id.clone(),
                ) {
                    let comp = self.project_model.active_composition_mut();
                    let source_idx = comp.layers.iter().position(|l| l.id == source_id);
                    let target_idx = comp.layers.iter().position(|l| l.id == target_id);
                    if let (Some(s_idx), Some(t_idx)) = (source_idx, target_idx) {
                        let tracker_idx = self.selected_tracker_idx;
                        kagari_vfx::core::tracker_engine::TrackerEngine::apply_tracker_to_target(
                            comp,
                            s_idx,
                            tracker_idx,
                            t_idx,
                            true,
                            true,
                        );
                        self.tracker_status = crate::ame_studio_rust_i18n::tr("ターゲットに位置・回転を適用しました").to_owned();
                        self.mark_project_changed();
                    }
                } else {
                    self.tracker_status = crate::ame_studio_rust_i18n::tr("適用先ターゲットレイヤーを選択してください").to_owned();
                }
            }
            ("apply_motion_track_stabilize", _) => {
                if let (Some(source_id), Some(target_id)) = (
                    self.selected_layer_id.clone(),
                    self.selected_tracker_target_id.clone(),
                ) {
                    let comp = self.project_model.active_composition_mut();
                    let source_idx = comp.layers.iter().position(|l| l.id == source_id);
                    let target_idx = comp.layers.iter().position(|l| l.id == target_id);
                    if let (Some(s_idx), Some(t_idx)) = (source_idx, target_idx) {
                        let tracker_idx = self.selected_tracker_idx;
                        kagari_vfx::core::tracker_engine::TrackerEngine::apply_stabilize_tracker_to_target(
                            comp,
                            s_idx,
                            tracker_idx,
                            t_idx,
                            true,
                            true,
                        );
                        self.tracker_status =
                            "手ブレ補正（反転スタビライズ）を適用しました".to_owned();
                        self.mark_project_changed();
                    }
                } else if let Some(source_id) = self.selected_layer_id.clone() {
                    let comp = self.project_model.active_composition_mut();
                    if let Some(s_idx) = comp.layers.iter().position(|l| l.id == source_id) {
                        let tracker_idx = self.selected_tracker_idx;
                        kagari_vfx::core::tracker_engine::TrackerEngine::apply_stabilize_to_layer(
                            comp,
                            s_idx,
                            tracker_idx,
                            true,
                            true,
                        );
                        self.tracker_status = crate::ame_studio_rust_i18n::tr("自身に手ブレ補正を適用しました").to_owned();
                        self.mark_project_changed();
                    }
                }
            }
            ("apply_planar_track_corner_pin", _) => {
                if let (Some(source_id), Some(target_id)) = (
                    self.selected_layer_id.clone(),
                    self.selected_tracker_target_id.clone(),
                ) {
                    let comp = self.project_model.active_composition_mut();
                    let source_idx = comp.layers.iter().position(|l| l.id == source_id);
                    let target_idx = comp.layers.iter().position(|l| l.id == target_id);
                    if let (Some(s_idx), Some(t_idx)) = (source_idx, target_idx) {
                        let tracker_count = comp.layers[s_idx].trackers.len();
                        if tracker_count < 4 {
                            self.tracker_status =
                                "4点コーナーピンには4つ以上のトラッカーが必要です".to_owned();
                        } else {
                            let current_frame = self.current_frame;
                            let duration = comp.duration_frames;
                            let end_frame = (current_frame + 60).min(duration.saturating_sub(1));
                            let src_layer = &comp.layers[s_idx];
                            let track = kagari_vfx::core::tracker_engine::QuadTrackData {
                                frames: (current_frame..=end_frame).collect(),
                                corners: (current_frame..=end_frame)
                                    .map(|frame| {
                                        [
                                            src_layer.trackers[0].position.evaluate(frame),
                                            src_layer.trackers[1].position.evaluate(frame),
                                            src_layer.trackers[2].position.evaluate(frame),
                                            src_layer.trackers[3].position.evaluate(frame),
                                        ]
                                    })
                                    .collect(),
                            };
                            let target_layer = &mut comp.layers[t_idx];
                            let applied =
                                kagari_vfx::core::tracker_engine::apply_quad_track_to_corner_pin(
                                    target_layer,
                                    &track,
                                );
                            if applied {
                                self.tracker_status =
                                    "4点プラナー コーナーピンを適用しました".to_owned();
                                self.mark_project_changed();
                            } else {
                                self.tracker_status = crate::ame_studio_rust_i18n::tr("コーナーピンの適用に失敗しました").to_owned();
                            }
                        }
                    }
                } else {
                    self.tracker_status = crate::ame_studio_rust_i18n::tr("適用先ターゲットレイヤーを選択してください").to_owned();
                }
            }
            ("select_motion_tracker", ref val) => {
                let tracker_opt = match val {
                    Some(ActionValue::Text(s)) => Some(s.clone()),
                    _ => selected_row_id,
                };
                if let Some(tracker_id) = tracker_opt.as_deref() {
                    if let Some(layer) = self.selected_layer_id.as_deref().and_then(|id| {
                        self.project_model
                            .active_composition()
                            .layers
                            .iter()
                            .find(|l| l.id == id)
                    }) {
                        if let Some(idx) = layer.trackers.iter().position(|t| t.id == tracker_id) {
                            self.selected_tracker_idx = idx;
                            self.tracker_status =
                                format!("トラッカー「{}」を選択", layer.trackers[idx].name);
                        }
                    }
                }
            }
            ("select_motion_tracker_target", ref val) => {
                let target_opt = match val {
                    Some(ActionValue::Text(s)) => Some(s.clone()),
                    _ => selected_row_id,
                };
                if let Some(target_id) = target_opt.as_deref() {
                    self.selected_tracker_target_id = Some(target_id.to_owned());
                    if let Some(layer) = self
                        .project_model
                        .active_composition()
                        .layers
                        .iter()
                        .find(|l| l.id == target_id)
                    {
                        self.tracker_status = crate::ame_studio_rust_i18n::trf("適用先ターゲット「{}」を選択", &[&layer.name]);
                    }
                }
            }
            ("reload_ame_ui", _) => {
                let _ = self.reload_ame_ui();
            }
            ("duplicate_active_composition", _) => {
                self.duplicate_active_composition();
            }
            ("lift_work_area", _) => {
                self.lift_work_area();
            }
            ("extract_work_area", _) => {
                self.extract_work_area();
            }
            ("sequence_layers_crossfade_15f", _) => {
                self.sequence_layers_with_crossfade(15);
            }
            ("sequence_layers_crossfade_30f", _) => {
                self.sequence_layers_with_crossfade(30);
            }
            ("keyframe_influence_33", _) => {
                self.apply_keyframe_velocity_influence(33.3, 33.3);
            }
            ("keyframe_influence_65", _) => {
                self.apply_keyframe_velocity_influence(65.0, 65.0);
            }
            ("keyframe_influence_85", _) => {
                self.apply_keyframe_velocity_influence(85.0, 85.0);
            }
            ("keyframe_influence_95", _) => {
                self.apply_keyframe_velocity_influence(95.0, 95.0);
            }
            ("apply_overshoot_pop_scale", _) => {
                self.apply_overshoot_pop_scale();
            }
            ("apply_slide_up_snap_in", _) => {
                self.apply_slide_up_snap_in();
            }
            ("rove_position_2d_across_time", _) => {
                self.rove_position_2d_across_time();
            }
            ("apply_gravity_bounce_landing", _) => {
                self.apply_gravity_bounce_landing();
            }
            ("bake_exponential_scale_2d", _) => {
                self.bake_exponential_scale_2d();
            }
            ("align_comp_left", _) => {
                self.align_layers_in_comp(crate::ame_studio_layer_ops::CompAlignEdge::Left);
            }
            ("align_comp_center_h", _) => {
                self.align_layers_in_comp(crate::ame_studio_layer_ops::CompAlignEdge::CenterH);
            }
            ("align_comp_right", _) => {
                self.align_layers_in_comp(crate::ame_studio_layer_ops::CompAlignEdge::Right);
            }
            ("align_comp_top", _) => {
                self.align_layers_in_comp(crate::ame_studio_layer_ops::CompAlignEdge::Top);
            }
            ("align_comp_center_v", _) => {
                self.align_layers_in_comp(crate::ame_studio_layer_ops::CompAlignEdge::CenterV);
            }
            ("align_comp_bottom", _) => {
                self.align_layers_in_comp(crate::ame_studio_layer_ops::CompAlignEdge::Bottom);
            }
            ("time_reverse_transform_keyframes", _) => {
                self.time_reverse_transform_keyframes();
            }
            ("bake_stepped_hold_2f", _) => {
                self.bake_stepped_hold_keyframes(2);
            }
            ("bake_stepped_hold_3f", _) => {
                self.bake_stepped_hold_keyframes(3);
            }
            ("extract_work_area_to_new_comp", _) => {
                self.extract_work_area_to_new_comp();
            }
            ("duplicate_layer_hierarchy", _) => {
                self.duplicate_layer_hierarchy();
            }
            ("stagger_layers_fade_5f", _) => {
                self.stagger_layers_with_fade_in(5, 12);
            }
            ("center_anchor_and_comp", _) => {
                self.center_anchor_and_comp();
            }
            ("shift_layer_keyframes_to_playhead", _) => {
                self.shift_layer_keyframes_to_playhead();
            }
            ("apply_impact_camera_shake", _) => {
                self.apply_impact_camera_shake();
            }
            ("snap_selected_layer_to_nearest_marker", _) => {
                self.snap_selected_layer_to_nearest_marker();
            }
            ("apply_continuous_spin_rotation", _) => {
                self.apply_continuous_spin_rotation();
            }
            ("apply_floating_bob_hover", _) => {
                self.apply_floating_bob_hover();
            }
            ("generate_bpm_markers_120", _) => {
                self.generate_bpm_beat_markers(120.0);
            }
            ("generate_bpm_markers_128", _) => {
                self.generate_bpm_beat_markers(128.0);
            }
            ("create_3d_camera_rig", _) => {
                self.create_3d_camera_rig();
            }
            ("sequence_layers_to_comp_markers", _) => {
                self.sequence_layers_to_comp_markers();
            }
            ("apply_kinetic_pop_in", _) => {
                self.apply_kinetic_pop_in();
            }
            ("apply_glitch_flicker_in", _) => {
                self.apply_glitch_flicker_in();
            }
            ("fit_work_area_to_all_layers", _) => {
                self.fit_work_area_to_all_layers();
            }
            ("move_selected_layer_forward", _) => {
                self.move_selected_layer_step(true);
            }
            ("move_selected_layer_backward", _) => {
                self.move_selected_layer_step(false);
            }
            ("unprecompose_selected_layer", _) => {
                self.unprecompose_selected_layer();
            }
            ("apply_auto_fade_in_out_15f", _) => {
                self.apply_auto_fade_in_out(15);
            }
            ("loop_selected_layer_to_comp", _) => {
                self.loop_selected_layer_to_comp();
            }
            ("create_cinematic_vignette_adjustment", _) => {
                self.create_cinematic_vignette_adjustment();
            }
            ("apply_mask_wipe_reveal_20f", _) => {
                self.apply_mask_wipe_reveal_20f();
            }
            ("apply_slow_push_in_scale", _) => {
                self.apply_slow_push_in_scale();
            }
            ("create_glow_title_preset", _) => {
                self.create_glow_title_preset();
            }
            ("apply_ken_burns_pan_and_zoom", _) => {
                self.apply_ken_burns_pan_and_zoom();
            }
            ("select_layers_with_expressions", _) => {
                self.select_layers_with_expressions();
            }
            ("apply_3d_z_stagger_150", _) => {
                self.apply_3d_z_stagger_depth(150.0);
            }
            ("apply_soft_bloom_effect_stack", _) => {
                self.apply_soft_bloom_effect_stack();
            }
            ("apply_beat_scale_pulse_6f", _) => {
                self.apply_beat_scale_pulse_6f();
            }
            ("enable_typewriter_text_animator", _) => {
                self.enable_typewriter_text_animator();
            }
            ("create_lower_third_rig", _) => {
                self.create_lower_third_rig();
            }
            ("apply_spin_in_16f", _) => {
                self.apply_spin_in_16f();
            }
            _ => return false,
        }
        true
    }
}
