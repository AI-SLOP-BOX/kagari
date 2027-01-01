use super::*;

impl KagariStudio {
    pub(crate) fn handle_timeline_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        match event.phase {
            CanvasPointerPhase::Cancelled | CanvasPointerPhase::Leave => {
                self.timeline_hover_pos = None;
            }
            CanvasPointerPhase::Down
            | CanvasPointerPhase::Moved
            | CanvasPointerPhase::Up
            | CanvasPointerPhase::Enter => {
                self.timeline_hover_pos = Some([event.x, event.y]);
            }
        }
        if self.timeline_width <= 0.0 {
            return false;
        }
        if let Some(consumed) = self.handle_timeline_scrollbar_pointer(&event) {
            return consumed;
        }
        match event.phase {
            CanvasPointerPhase::Down => {
                self.stop_playback();
                self.timeline_clip_drag = None;
                self.timeline_layer_reorder = None;
                self.timeline_marker_drag = None;
                self.timeline_work_area_drag = None;
                self.timeline_snap_frame = None;
                self.timeline_prop_drag = None;
                self.timeline_pan_drag = None;
                if event.button == Some(ame_ui::event::PointerButton::Middle) || event.space_pressed
                {
                    self.timeline_pan_drag = Some((
                        self.timeline_start_frame,
                        self.timeline_vertical_scroll,
                        event.x,
                        event.y,
                    ));
                    return true;
                }
                if event.y <= 12.0 && self.begin_timeline_marker_drag(event.x) {
                    return true;
                }
                if event.y <= 12.0 {
                    if let Some((start_frame, end_frame)) = self.playback_range {
                        let duration = self.project_model.active_composition().duration_frames.max(1);
                        let (timeline_start, visible_frames) = self.timeline_window(duration);
                        let start_x = self.timeline_width
                            * (f64::from(start_frame) - timeline_start)
                            / visible_frames;
                        let end_x = self.timeline_width
                            * (f64::from(end_frame.saturating_add(1)) - timeline_start)
                            / visible_frames;
                        let start_distance = (event.x - start_x).abs();
                        let end_distance = (event.x - end_x).abs();
                        if start_distance.min(end_distance) <= 10.0 {
                            self.gesture_start_range = Some(match self.playback_range {
                                Some((s, e)) => (true, s, e),
                                None => (false, 0, 0),
                            });
                            self.timeline_work_area_drag =
                                Some(if start_distance <= end_distance {
                                    TimelineWorkAreaDragMode::Start
                                } else {
                                    TimelineWorkAreaDragMode::End
                                });
                            self.timeline_scrubbing = false;
                            let _ = self.ui.set_binding(
                                "timeline_work_area_dragging",
                                Value::Bool(true),
                            );
                            return true;
                        }
                    }
                }
                if event.y <= 12.0 && event.click_count >= 2 {
                    let duration = self.project_model.active_composition().duration_frames.max(1);
                    let (timeline_start, visible_frames) = self.timeline_window(duration);
                    let fraction = (event.x / self.timeline_width).clamp(0.0, 1.0);
                    let frame = ((timeline_start + fraction * visible_frames).round() as u32)
                        .min(duration.saturating_sub(1));
                    self.current_frame = frame;
                    self.current_time = format_timecode(frame, self.project_fps);
                    self.timeline_scrubbing = false;
                    self.handle_timeline_marker_action("add_timeline_marker", None, None);
                    self.sync_selected_layer_controls();
                    self.sync_bindings_logged();
                    return true;
                }
                // Select from the same row geometry used by the timeline display rows.
                let content_y = event.y - 22.0 + self.timeline_vertical_scroll;
                let layers_snapshot = self.timeline_layers();
                if self.timeline_nle_mode && content_y >= 0.0 {
                    let duration = self.project_model.active_composition().duration_frames.max(1);
                    let (timeline_start, visible_frames) = self.timeline_window(duration);
                    let frame_at_x =
                        timeline_start + (event.x / self.timeline_width.max(1.0)) * visible_frames;
                    let lanes = pack_layers_into_nle_tracks(&layers_snapshot);
                    if let Some(layer_idx) =
                        hit_test_nle_track_clip(&layers_snapshot, &lanes, content_y, frame_at_x)
                    {
                        if let Some(layer) = layers_snapshot.get(layer_idx) {
                            self.select_layer_for_editing(Some(layer.id.clone()));
                            if !layer.locked {
                                let clip_start = self.timeline_width
                                    * (f64::from(layer.in_frame) - timeline_start)
                                    / visible_frames;
                                let clip_end = self.timeline_width
                                    * (f64::from(layer.out_frame) - timeline_start)
                                    / visible_frames;
                                let edge_tolerance = 8.0;
                                let mode = if (event.x - clip_start).abs() <= edge_tolerance {
                                    TimelineClipDragMode::TrimStart
                                } else if (event.x - clip_end).abs() <= edge_tolerance {
                                    TimelineClipDragMode::TrimEnd
                                } else {
                                    TimelineClipDragMode::Move
                                };
                                self.timeline_clip_drag = Some(TimelineClipDrag {
                                    layer_id: layer.id.clone(),
                                    start_x: event.x,
                                    initial_in: layer.in_frame,
                                    initial_out: layer.out_frame,
                                    keyframe_source: None,
                                    keyframe_current: None,
                                    companions: Vec::new(),
                                    mode,
                                });
                            }
                            self.timeline_scrubbing = false;
                            self.sync_selected_layer_controls();
                            self.sync_bindings_logged();
                            return true;
                        }
                    }
                }
                let display_rows = build_timeline_display_rows_filtered(
                    &layers_snapshot,
                    &self.expanded_timeline_layers,
                    self.timeline_prop_filter,
                );
                let matched_row = if content_y >= 0.0 {
                    display_rows.into_iter().find(|row| {
                        let (y_top, h) = match row {
                            TimelineDisplayRow::Layer { y_top, height, .. }
                            | TimelineDisplayRow::Property { y_top, height, .. } => {
                                (*y_top, *height)
                            }
                        };
                        content_y >= y_top && content_y < y_top + h
                    })
                } else {
                    None
                };
                if let Some(TimelineDisplayRow::Property {
                    layer_id,
                    prop,
                    keyframes,
                    ..
                }) = matched_row
                {
                    let duration = self.project_model.active_composition().duration_frames.max(1);
                    let (timeline_start, visible_frames) = self.timeline_window(duration);
                    if event.modifiers.shift {
                        self.selected_layer_id = Some(layer_id.clone());
                    } else {
                        self.select_layer_for_editing(Some(layer_id.clone()));
                    }
                    if event.button == Some(ame_ui::event::PointerButton::Secondary) {
                        if let Some(kf) = keyframes.iter().copied().find(|kf| {
                            let kx = self.timeline_width * (f64::from(*kf) - timeline_start)
                                / visible_frames;
                            (event.x - kx).abs() <= 9.0
                        }) {
                            let locked = layers_snapshot
                                .iter()
                                .find(|l| l.id == layer_id)
                                .is_some_and(|l| l.locked);
                            if !locked
                                && crate::ame_studio_timeline_key_hover::cycle_timeline_prop_interpolation(
                                    self.project_model.active_composition_mut(),
                                    &layer_id,
                                    prop,
                                    kf,
                                    self.project_fps.max(1),
                                )
                            {
                                self.mark_project_changed();
                                self.sync_selected_layer_controls();
                                self.sync_bindings_logged();
                            }
                        }
                        return true;
                    }
                    if let Some(kf) = keyframes.into_iter().find(|kf| {
                        let kx = self.timeline_width * (f64::from(*kf) - timeline_start)
                            / visible_frames;
                        (event.x - kx).abs() <= 7.0
                    }) {
                        let key = (layer_id.clone(), kf);
                        if event.modifiers.shift {
                            if !self.selected_keyframe_frames.remove(&key) {
                                self.selected_keyframe_frames.insert(key);
                            }
                        } else if !self.selected_keyframe_frames.contains(&key) {
                            self.selected_keyframe_frames.clear();
                            self.selected_keyframe_frames.insert(key);
                        }
                        self.timeline_scrubbing = false;
                        self.gesture_start_frame = Some(self.current_frame);
                        self.current_frame = kf.min(duration.saturating_sub(1));
                        self.current_time = format_timecode(self.current_frame, self.project_fps);
                        self.timeline_prop_drag = Some((layer_id, prop, kf));
                        self.sync_selected_layer_controls();
                        self.sync_bindings_logged();
                        return true;
                    }
                    if event.x <= 20.0 {
                        self.toggle_property_keyframe_at_current(&layer_id, prop);
                        self.timeline_scrubbing = false;
                        return true;
                    }
                    self.timeline_scrubbing = false;
                    self.timeline_marquee = Some((event.x, event.y, event.x, event.y));
                    return true;
                } else if let Some(TimelineDisplayRow::Layer {
                    layer_idx, y_top, ..
                }) = matched_row
                {
                    let layer_data = layers_snapshot.get(layer_idx).map(|layer| {
                        (
                            layer.id.clone(),
                            layer.in_frame,
                            layer.out_frame,
                            layer.locked,
                            self.project_model
                                .active_composition()
                                .layers
                                .iter()
                                .find(|source| source.id == layer.id)
                                .map(|source| {
                                    layer_keyframe_frames_for_composition(
                                        self.project_model.active_composition(),
                                        source,
                                    )
                                })
                                .unwrap_or_else(|| layer_keyframe_frames(layer)),
                            layer
                                .markers
                                .iter()
                                .map(|marker| marker.frame)
                                .collect::<Vec<_>>(),
                        )
                    });
                    if let Some((layer_id, in_frame, out_frame, locked, keyframes, marker_frames)) =
                        layer_data
                    {
                        if event.modifiers.alt && !locked {
                            self.begin_timeline_layer_reorder(&layer_id, event.y);
                            return true;
                        }
                        self.select_timeline_layer_row(
                            &layer_id,
                            event.modifiers.shift,
                            event.modifiers.is_primary(),
                        );
                        if event.x <= 16.0 {
                            self.toggle_timeline_layer_expanded(&layer_id);
                            self.timeline_scrubbing = false;
                            self.sync_selected_layer_controls();
                            self.sync_bindings_logged();
                            return true;
                        }
                        if event.click_count >= 2 && !event.modifiers.shift {
                            let kind = self
                                .project_model
                                .active_composition()
                                .layers
                                .iter()
                                .find(|l| l.id == layer_id)
                                .map(|l| {
                                    (
                                        matches!(
                                            l.layer_type,
                                            kagari_vfx::core::timeline::LayerType::PreComp { .. }
                                        ),
                                        l.locked,
                                    )
                                });
                            if let Some((true, _)) = kind {
                                self.open_selected_precomp();
                                return true;
                            }
                            if let Some((false, false)) = kind {
                                self.open_layer_rename_modal(&layer_id);
                                return true;
                            }
                        }
                        self.sync_selected_layer_controls();
                        let duration = self.project_model.active_composition().duration_frames.max(1);
                        let (timeline_start, visible_frames) = self.timeline_window(duration);
                        let clip_start = self.timeline_width
                            * (f64::from(in_frame) - timeline_start)
                            / visible_frames;
                        let clip_end = self.timeline_width
                            * (f64::from(out_frame) - timeline_start)
                            / visible_frames;
                        let row_top = 22.0 + y_top - self.timeline_vertical_scroll;
                        let clicked_layer_marker =
                            if event.y >= row_top + 1.0 && event.y <= row_top + 12.0 {
                                marker_frames.into_iter().find(|marker_frame| {
                                    let marker_x = self.timeline_width
                                        * (f64::from(*marker_frame) - timeline_start)
                                        / visible_frames;
                                    (event.x - marker_x).abs() <= 7.0
                                })
                            } else {
                                None
                            };
                        if let Some(marker_frame) = clicked_layer_marker {
                            if self.begin_timeline_layer_marker_drag(&layer_id, event.x, marker_frame) {
                                return true;
                            }
                            self.timeline_scrubbing = false;
                            self.selected_layer_marker_frame = Some(marker_frame);
                            self.current_frame = marker_frame.min(duration.saturating_sub(1));
                            self.current_time =
                                format_timecode(self.current_frame, self.project_fps);
                            self.sync_selected_layer_controls();
                            self.sync_bindings_logged();
                            return true;
                        }
                        let row_center_y = row_top + 14.0;
                        let clicked_keyframe = if (event.y - row_center_y).abs() <= 9.0 {
                            keyframes.into_iter().find(|keyframe| {
                                let keyframe_x = self.timeline_width
                                    * (f64::from(*keyframe) - timeline_start)
                                    / visible_frames;
                                (event.x - keyframe_x).abs() <= 7.0
                            })
                        } else {
                            None
                        };
                        if let Some(keyframe) = clicked_keyframe {
                            if event.modifiers.shift {
                                let key = (layer_id.clone(), keyframe);
                                if !self.selected_keyframe_frames.remove(&key) {
                                    self.selected_keyframe_frames.insert(key);
                                }
                            } else if !self
                                .selected_keyframe_frames
                                .contains(&(layer_id.clone(), keyframe))
                            {
                                self.selected_keyframe_frames.clear();
                                self.selected_keyframe_frames
                                    .insert((layer_id.clone(), keyframe));
                            }
                            self.timeline_scrubbing = false;
                            self.current_frame = keyframe.min(duration.saturating_sub(1));
                            self.current_time =
                                format_timecode(self.current_frame, self.project_fps);
                            if !locked {
                                self.timeline_clip_drag = Some(TimelineClipDrag {
                                    layer_id,
                                    start_x: event.x,
                                    initial_in: in_frame,
                                    initial_out: out_frame,
                                    keyframe_source: Some(keyframe),
                                    keyframe_current: Some(keyframe),
                                    companions: Vec::new(),
                                    mode: TimelineClipDragMode::Keyframe,
                                });
                            }
                            self.sync_selected_layer_controls();
                            self.sync_bindings_logged();
                            return true;
                        }
                        if event.x >= clip_start && event.x <= clip_end && !locked {
                            let edge_tolerance = 8.0;
                            let mode = if (event.x - clip_start).abs() <= edge_tolerance {
                                TimelineClipDragMode::TrimStart
                            } else if (event.x - clip_end).abs() <= edge_tolerance {
                                TimelineClipDragMode::TrimEnd
                            } else {
                                TimelineClipDragMode::Move
                            };
                            let companions = if self.align_selected_layer_ids.len() > 1
                                && self.align_selected_layer_ids.contains(&layer_id)
                            {
                                self.project_model
                                    .active_composition()
                                    .layers
                                    .iter()
                                    .filter(|l| {
                                        l.id != layer_id
                                            && !l.locked
                                            && self.align_selected_layer_ids.contains(&l.id)
                                    })
                                    .map(|l| (l.id.clone(), l.in_frame, l.out_frame))
                                    .collect()
                            } else {
                                Vec::new()
                            };
                            self.timeline_clip_drag = Some(TimelineClipDrag {
                                layer_id,
                                start_x: event.x,
                                initial_in: in_frame,
                                initial_out: out_frame,
                                keyframe_source: None,
                                keyframe_current: None,
                                companions,
                                mode,
                            });
                            self.timeline_scrubbing = false;
                            self.sync_bindings_logged();
                            return true;
                        }
                    }
                }
                if event.y > 22.0 && event.modifiers.shift {
                    self.timeline_marquee = Some((event.x, event.y, event.x, event.y));
                    self.timeline_scrubbing = false;
                    return true;
                }
                self.timeline_scrubbing = true;
                self.gesture_start_frame = Some(self.current_frame);
                let _ = self.ui.set_binding("scrub_active", Value::Bool(true));
                self.scrub_last_move_at = None;
                let prior_frame = self.current_frame;
                let duration = self.project_model.active_composition().duration_frames.max(1);
                let (timeline_start, visible_frames) = self.timeline_window(duration);
                let fraction = (event.x / self.timeline_width).clamp(0.0, 1.0);
                let raw_frame = ((timeline_start + fraction * visible_frames).round() as u32)
                    .min(duration.saturating_sub(1));
                let snapped = event
                    .modifiers
                    .shift
                    .then(|| self.snap_playhead_frame_to_timeline(raw_frame))
                    .flatten();
                self.timeline_snap_frame = snapped;
                self.current_frame = snapped.unwrap_or(raw_frame);
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                if self.current_frame != prior_frame && self.scrub_audio && self.audio_preview {
                    let gain = (self.playback_volume / 100.0).clamp(0.0, 1.0) as f32;
                    self.audio_playback.scrub_frame(
                        self.project_model.active_composition().clone(),
                        self.current_frame,
                        gain,
                        self.audio_mixer_channels(),
                    );
                }
                self.sync_selected_layer_controls();
                self.sync_bindings_logged();
                true
            }
            CanvasPointerPhase::Moved if self.timeline_layer_reorder.is_some() => {
                self.update_timeline_layer_reorder_drag(event.y);
                true
            }
            CanvasPointerPhase::Moved if self.timeline_marker_drag.is_some() => {
                self.update_timeline_marker_drag(event.x);
                true
            }
            CanvasPointerPhase::Moved if self.timeline_marquee.is_some() => {
                if let Some((sx, sy, _, _)) = self.timeline_marquee {
                    self.timeline_marquee = Some((sx, sy, event.x, event.y));
                }
                true
            }
            CanvasPointerPhase::Moved if self.timeline_pan_drag.is_some() => {
                if let Some((start_frame, start_vscroll, start_x, start_y)) = self.timeline_pan_drag
                {
                    let duration = self.project_model.active_composition().duration_frames.max(1);
                    let total = f64::from(duration);
                    let (_, visible_frames) = self.timeline_window(duration);
                    let max_start = (total - visible_frames).max(0.0);
                    self.timeline_start_frame = (start_frame
                        - (event.x - start_x) * visible_frames / self.timeline_width.max(1.0))
                    .clamp(0.0, max_start);
                    let visible_layers = self.timeline_layers().len();
                    let max_scroll = (visible_layers as f64 * 28.0
                        - (self.timeline_canvas_height - 22.0).max(0.0))
                    .max(0.0);
                    self.timeline_vertical_scroll =
                        (start_vscroll - (event.y - start_y)).clamp(0.0, max_scroll);
                    self.sync_bindings_logged();
                    return true;
                }
                false
            }
            CanvasPointerPhase::Moved if self.timeline_prop_drag.is_some() => {
                if let Some((layer_id, prop, from_frame)) = self.timeline_prop_drag.clone() {
                    let duration = self.project_model.active_composition().duration_frames.max(1);
                    let (timeline_start, visible_frames) = self.timeline_window(duration);
                    let fraction = (event.x / self.timeline_width).clamp(0.0, 1.0);
                    let target_frame = ((timeline_start + fraction * visible_frames).round()
                        as u32)
                        .min(duration.saturating_sub(1));
                    let multi_selected = self.selected_keyframe_frames.len() > 1
                        && self
                            .selected_keyframe_frames
                            .contains(&(layer_id.clone(), from_frame));
                    let moved = if multi_selected && event.modifiers.alt {
                        let min_f = self
                            .selected_keyframe_frames
                            .iter()
                            .map(|(_, f)| *f)
                            .min()
                            .unwrap_or(from_frame);
                        let max_f = self
                            .selected_keyframe_frames
                            .iter()
                            .map(|(_, f)| *f)
                            .max()
                            .unwrap_or(from_frame);
                        let anchor_f = if from_frame > min_f { min_f } else { max_f };
                        if from_frame != anchor_f && target_frame != anchor_f {
                            let factor = (f64::from(target_frame) - f64::from(anchor_f))
                                / (f64::from(from_frame) - f64::from(anchor_f));
                            self.scale_selected_keyframes_around(anchor_f, factor)
                        } else {
                            false
                        }
                    } else if multi_selected {
                        let delta = i64::from(target_frame) - i64::from(from_frame);
                        self.nudge_selected_keyframes_by(delta) > 0
                    } else {
                        let single_ok =
                            self.move_property_keyframe(&layer_id, prop, from_frame, target_frame);
                        if single_ok {
                            self.selected_keyframe_frames
                                .remove(&(layer_id.clone(), from_frame));
                            self.selected_keyframe_frames
                                .insert((layer_id.clone(), target_frame));
                        }
                        single_ok
                    };
                    if moved {
                        self.timeline_prop_drag = Some((layer_id, prop, target_frame));
                        self.current_frame = target_frame;
                        self.current_time = format_timecode(target_frame, self.project_fps);
                    }
                }
                true
            }
            CanvasPointerPhase::Moved if self.timeline_work_area_drag.is_some() => {
                self.update_playback_range_drag(event.x);
                true
            }
            CanvasPointerPhase::Moved if self.timeline_clip_drag.is_some() => {
                self.update_timeline_clip_drag(event.x);
                true
            }
            CanvasPointerPhase::Moved if self.timeline_scrubbing => {
                self.stop_playback();
                let prior_frame = self.current_frame;
                let duration = self.project_model.active_composition().duration_frames.max(1);
                let (timeline_start, visible_frames) = self.timeline_window(duration);
                let fraction = (event.x / self.timeline_width).clamp(0.0, 1.0);
                let raw_frame = ((timeline_start + fraction * visible_frames).round() as u32)
                    .min(duration.saturating_sub(1));
                let snapped = if event.modifiers.shift {
                    self.snap_playhead_frame_to_timeline(raw_frame)
                } else {
                    None
                };
                self.timeline_snap_frame = snapped;
                self.current_frame = snapped.unwrap_or(raw_frame);
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                if self.current_frame != prior_frame && self.scrub_audio && self.audio_preview {
                    let gain = (self.playback_volume / 100.0).clamp(0.0, 1.0) as f32;
                    self.audio_playback.scrub_frame(
                        self.project_model.active_composition().clone(),
                        self.current_frame,
                        gain,
                        self.audio_mixer_channels(),
                    );
                }
                self.sync_selected_layer_controls();
                // Leaf binding writes rebuild the whole .ame view tree (~5ms),
                // so a drag never writes them per move. The timecode fields
                // stay live through the cached scrub canvas; the host tick
                // catches the bindings up once the pointer rests.
                self.scrub_last_move_at = Some(std::time::Instant::now());
                true
            }
            CanvasPointerPhase::Moved => false,
            CanvasPointerPhase::Up => {
                if let Some((mx0, my0, mx1, my1)) = self.timeline_marquee.take() {
                    self.apply_timeline_marquee_selection(mx0, my0, mx1, my1);
                }
                self.timeline_scrubbing = false;
                self.scrub_last_move_at = None;
                self.gesture_start_frame = None;
                self.gesture_start_range = None;
                self.sync_scrub_bindings();
                let reorder_layer_id = self.timeline_layer_reorder.take().map(|d| d.layer_id);
                let had_marker_drag = self.timeline_marker_drag.is_some();
                let had_clip_drag = self.timeline_clip_drag.is_some();
                let had_work_area_drag = self.timeline_work_area_drag.is_some();
                let had_clip_snapshot = self.history_interaction_snapshot.is_some();
                self.timeline_clip_drag = None;
                self.timeline_work_area_drag = None;
                self.timeline_snap_frame = None;
                self.timeline_prop_drag = None;
                self.timeline_pan_drag = None;
                self.finish_timeline_marker_drag();
                self.finish_timeline_layer_reorder(reorder_layer_id.clone(), had_clip_snapshot);
                let _ = self.ui.set_binding("timeline_work_area_dragging", Value::Bool(false));
                if (had_clip_drag || had_work_area_drag || reorder_layer_id.is_some() || had_marker_drag) && !had_clip_snapshot { self.sync_bindings_logged(); }
                true
            }
            CanvasPointerPhase::Cancelled => {
                self.timeline_marquee = None;
                self.timeline_scrubbing = false;
                self.scrub_last_move_at = None;
                self.gesture_start_frame = None;
                self.gesture_start_range = None;
                self.sync_scrub_bindings();
                let reorder_layer_id = self.timeline_layer_reorder.take().map(|d| d.layer_id);
                let had_marker_drag = self.timeline_marker_drag.is_some();
                let had_clip_drag = self.timeline_clip_drag.is_some();
                let had_work_area_drag = self.timeline_work_area_drag.is_some();
                let had_clip_snapshot = self.history_interaction_snapshot.is_some();
                self.timeline_clip_drag = None;
                self.timeline_work_area_drag = None;
                self.timeline_snap_frame = None;
                self.timeline_prop_drag = None;
                self.timeline_pan_drag = None;
                self.finish_timeline_marker_drag();
                self.finish_timeline_layer_reorder(reorder_layer_id.clone(), had_clip_snapshot);
                let _ = self.ui.set_binding("timeline_work_area_dragging", Value::Bool(false));
                if (had_clip_drag || had_work_area_drag || reorder_layer_id.is_some() || had_marker_drag) && !had_clip_snapshot { self.sync_bindings_logged(); }
                false
            }
            // Enter/Leave only update hover tracking above; they never start or end a drag.
            CanvasPointerPhase::Enter | CanvasPointerPhase::Leave => false,
        }
    }

    pub(crate) fn handle_flowchart_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        let composition = self.project_model.active_composition();
        let graph =
            kagari_vfx::core::flow_graph_model::FlowGraphModel::build_structure(composition);
        let zoom = self.flowchart_zoom.clamp(0.5, 2.5);
        let node_w = 150.0 * zoom;
        let node_h = 38.0 * zoom;
        let col_spacing = 180.0 * zoom;
        let row_spacing = 52.0 * zoom;
        let origin_x = 24.0 + self.flowchart_pan[0];
        let origin_y = 20.0 + self.flowchart_pan[1];
        let positions = graph.positions_f64(origin_x, origin_y, col_spacing, row_spacing);
        let hover = if matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        ) {
            None
        } else {
            self.flowchart_hit_local(event.x, event.y)
        };
        self.flowchart_hover = hover;

        match event.phase {
            CanvasPointerPhase::Down => {
                self.flowchart_pan_drag = None;
                if event.button == Some(ame_ui::event::PointerButton::Middle) || event.space_pressed
                {
                    self.flowchart_pan_drag = Some((self.flowchart_pan, [event.x, event.y]));
                    return true;
                }
                // Check if clicked near output pin (top: Parent, bottom: Matte)
                for (idx, (nx, ny)) in positions.iter().enumerate() {
                    let parent_pin_center = (nx + node_w, ny + 12.0 * zoom);
                    let matte_pin_center = (nx + node_w, ny + node_h - 12.0 * zoom);

                    let p_dist_sq = (event.x - parent_pin_center.0).powi(2)
                        + (event.y - parent_pin_center.1).powi(2);
                    let m_dist_sq = (event.x - matte_pin_center.0).powi(2)
                        + (event.y - matte_pin_center.1).powi(2);

                    if p_dist_sq <= 100.0 {
                        if let Some(layer) = composition.layers.get(idx) {
                            self.flowchart_wire_drag = Some(FlowchartWireDrag {
                                source_layer_id: layer.id.clone(),
                                kind: FlowchartWireKind::Parent,
                                start_pos: parent_pin_center,
                                current_pos: (event.x, event.y),
                            });
                            return true;
                        }
                    } else if m_dist_sq <= 100.0 {
                        if let Some(layer) = composition.layers.get(idx) {
                            self.flowchart_wire_drag = Some(FlowchartWireDrag {
                                source_layer_id: layer.id.clone(),
                                kind: FlowchartWireKind::Matte,
                                start_pos: matte_pin_center,
                                current_pos: (event.x, event.y),
                            });
                            return true;
                        }
                    }
                }

                // Otherwise, hit-test nodes to select layer
                for (idx, (nx, ny)) in positions.into_iter().enumerate() {
                    if event.x >= nx
                        && event.x <= nx + node_w
                        && event.y >= ny
                        && event.y <= ny + node_h
                    {
                        if let Some(layer) = composition.layers.get(idx) {
                            self.select_layer_for_editing(Some(layer.id.clone()));
                            self.sync_selected_layer_controls();
                            self.sync_bindings_logged();
                            return true;
                        }
                    }
                }
                self.flowchart_pan_drag = Some((self.flowchart_pan, [event.x, event.y]));
                return true;
            }
            CanvasPointerPhase::Moved => {
                if let Some((start_pan, start_pt)) = self.flowchart_pan_drag {
                    self.flowchart_pan = [
                        start_pan[0] + (event.x - start_pt[0]),
                        start_pan[1] + (event.y - start_pt[1]),
                    ];
                    return true;
                }
                if let Some(ref mut drag) = self.flowchart_wire_drag {
                    drag.current_pos = (event.x, event.y);
                    return true;
                }
            }
            CanvasPointerPhase::Up => {
                self.flowchart_pan_drag = None;
                if let Some(drag) = self.flowchart_wire_drag.take() {
                    // Check if dropped onto an input pin of another node (or inside the node)
                    for (idx, (nx, ny)) in positions.iter().enumerate() {
                        let in_pin_center = (*nx, ny + node_h * 0.5);
                        let dist_sq = (event.x - in_pin_center.0).powi(2)
                            + (event.y - in_pin_center.1).powi(2);
                        let inside_node = event.x >= *nx
                            && event.x <= nx + node_w
                            && event.y >= *ny
                            && event.y <= ny + node_h;
                        if dist_sq <= 144.0 || inside_node {
                            if let Some(target_layer) = composition.layers.get(idx) {
                                if target_layer.id != drag.source_layer_id {
                                    let target_id = target_layer.id.clone();
                                    let source_id = drag.source_layer_id.clone();
                                    let comp = self.project_model.active_composition_mut();
                                    if let Some(target) =
                                        comp.layers.iter_mut().find(|l| l.id == target_id)
                                    {
                                        match drag.kind {
                                            FlowchartWireKind::Parent => {
                                                target.parent_id = Some(source_id);
                                            }
                                            FlowchartWireKind::Matte => {
                                                target.track_matte_layer_id = Some(source_id);
                                                if target.track_matte == kagari_vfx::core::timeline::TrackMatteMode::None {
                                                        target.track_matte = kagari_vfx::core::timeline::TrackMatteMode::AlphaMatte;
                                                    }
                                            }
                                        }
                                    }
                                    self.mark_project_changed();
                                    self.sync_bindings_logged();
                                    return true;
                                }
                            }
                        }
                    }
                    return true;
                }
            }
            CanvasPointerPhase::Cancelled => {
                self.flowchart_wire_drag = None;
                self.flowchart_pan_drag = None;
            }
            // Enter/Leave do not alter wire-drag state.
            CanvasPointerPhase::Enter | CanvasPointerPhase::Leave => {}
        }
        true
    }
}
