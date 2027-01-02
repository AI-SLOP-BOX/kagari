use super::*;

impl KagariStudio {
    pub(crate) fn audio_mixer_channels(&self) -> Vec<kagari_vfx::core::audio_types::MixerChannel> {
        use kagari_vfx::core::timeline::LayerType;
        self.project_model
            .active_composition()
            .layers
            .iter()
            .map(|layer| {
                let carries_audio = matches!(
                    layer.layer_type,
                    LayerType::Audio { .. }
                        | LayerType::Video {
                            audio_wav: Some(_),
                            ..
                        }
                        | LayerType::PreComp { .. }
                );
                kagari_vfx::core::audio_types::MixerChannel {
                    gain_db: 0.0,
                    pan: 0.0,
                    mute: layer.audio_muted,
                    solo: carries_audio && layer.solo,
                }
            })
            .collect()
    }

    pub(crate) fn start_audio_stream_at_current_frame(&self) {
        if !self.audio_preview {
            self.audio_playback.stop();
            return;
        }
        let gain = (self.playback_volume / 100.0).clamp(0.0, 1.0) as f32;
        self.audio_playback
            .start(kagari_vfx::core::audio_playback::AudioTransportSpec {
                composition: self.project_model.active_composition().clone(),
                start_frame: self.current_frame,
                playback_range: self.playback_range,
                loop_playback: self.playback_loop,
                gain,
                mixer: self.audio_mixer_channels(),
            });
    }

    fn playback_bounds(&self, last: u32) -> (u32, u32) {
        if let (true, Some((start, end))) = (self.playback_loop, self.playback_range) {
            let start = start.min(last);
            return (start, end.clamp(start, last));
        }
        (0, last)
    }

    pub(crate) fn begin_playback(&mut self) {
        if !self.is_playing {
            let duration = self
                .project_model
                .active_composition()
                .duration_frames
                .max(1);
            let last = duration - 1;
            let (start, end) = self.playback_bounds(last);
            let prior = self.current_frame;
            self.current_frame = if self.playback_start_mode == "beginning"
                || (!self.playback_loop && prior >= last)
            {
                start
            } else {
                prior.clamp(start, end)
            };
            self.current_time = format_timecode(
                self.current_frame,
                self.project_model.active_composition().fps.max(1),
            );
            if self.current_frame != prior {
                self.sync_selected_layer_controls();
            }
            self.playback_anchor = Some((std::time::Instant::now(), self.current_frame));
            self.start_audio_stream_at_current_frame();
        }
        self.is_playing = true;
    }

    pub(crate) fn stop_playback(&mut self) {
        self.is_playing = false;
        self.playback_anchor = None;
        self.audio_playback.stop();
    }

    pub(crate) fn set_playback_range_start(&mut self) {
        self.stop_playback();
        let last = self
            .project_model
            .active_composition()
            .duration_frames
            .saturating_sub(1);
        let frame = self.current_frame.min(last);
        let end = self
            .playback_range
            .map(|(_, end)| end.min(last))
            .unwrap_or(last);
        self.playback_range = Some((frame, frame.max(end)));
        self.report_work_area();
    }

    /// Announce the effective work area after B/N shortcuts so the timeline
    /// range change is confirmed even when the playhead is far from the bars.
    pub(crate) fn report_work_area(&mut self) {
        let (start_frame, end_frame) = self
            .playback_range
            .unwrap_or((0, self.project_model.active_composition().duration_frames));
        let start = start_frame.to_string();
        let end = end_frame.to_string();
        let len = (end_frame.saturating_sub(start_frame) + 1).to_string();
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "作業領域: {start}f – {end}f ({len}f)",
            &[&start, &end, &len],
        );
        self.sync_bindings_logged();
    }

    pub(crate) fn set_playback_range_end(&mut self) {
        self.stop_playback();
        let last = self
            .project_model
            .active_composition()
            .duration_frames
            .saturating_sub(1);
        let frame = self.current_frame.min(last);
        let start = self
            .playback_range
            .map(|(start, _)| start.min(last))
            .unwrap_or(0);
        self.playback_range = Some(if frame < start {
            (frame, frame)
        } else {
            (start, frame)
        });
        self.report_work_area();
    }

    pub(crate) fn trim_comp_to_work_area(&mut self) -> bool {
        self.stop_playback();
        let Some((start, end)) = self.playback_range else {
            self.asset_status = crate::ame_studio_rust_i18n::tr("作業領域を設定してください");
            self.sync_bindings_logged();
            return false;
        };
        let old_duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let start = start.min(old_duration.saturating_sub(1));
        let end = end.clamp(start, old_duration.saturating_sub(1));
        let new_duration = end.saturating_sub(start).saturating_add(1).max(1);
        if start == 0 && new_duration == old_duration {
            return false;
        }
        self.project_model
            .active_composition_mut()
            .trim_work_area(start, new_duration);
        let rebase = |frame: u32| (start..=end).contains(&frame).then(|| frame - start);
        self.selected_marker_frame = self.selected_marker_frame.and_then(rebase);
        self.selected_layer_marker_frame = self.selected_layer_marker_frame.and_then(rebase);
        self.selected_keyframe_frames = std::mem::take(&mut self.selected_keyframe_frames)
            .into_iter()
            .filter_map(|(id, frame)| rebase(frame).map(|frame| (id, frame)))
            .collect();
        self.timeline_start_frame = (self.timeline_start_frame - f64::from(start)).max(0.);
        self.timeline_start_frame = self.timeline_window(new_duration).0;
        self.timeline_snap_frame = None;
        self.playback_range = None;
        self.current_frame = self
            .current_frame
            .saturating_sub(start)
            .min(new_duration.saturating_sub(1));
        self.current_time = format_timecode(self.current_frame, self.project_fps);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.asset_status = crate::ame_studio_rust_i18n::tr("コンポを作業領域にトリムしました");
        self.sync_bindings_logged();
        true
    }

    /// Set playback work area to match the selected layer's `[in_frame..=out_frame]` span.
    pub(crate) fn work_area_to_selected_layer(&mut self) -> bool {
        self.stop_playback();
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("作業領域: レイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        };
        let comp = self.project_model.active_composition();
        let last = comp.duration_frames.saturating_sub(1);
        let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id) else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("作業領域: レイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        };
        if layer.in_frame > last || layer.out_frame <= layer.in_frame {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("作業領域: レイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        }
        let start = layer.in_frame;
        let end = layer.out_frame.saturating_sub(1).max(start).min(last);
        self.playback_range = Some((start, end));
        let start_text = start.to_string();
        let end_text = end.to_string();
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "作業領域をレイヤーに合わせました: {start}f – {end}f",
            &[&start_text, &end_text],
        );
        self.sync_bindings_logged();
        true
    }

    /// Reset playback work area to the full composition duration.
    pub(crate) fn reset_work_area(&mut self) {
        self.stop_playback();
        self.playback_range = None;
        self.asset_status = crate::ame_studio_rust_i18n::tr("作業領域を全フレームに戻しました");
        self.sync_bindings_logged();
    }

    /// Jump playhead to frame 0 (`Home`) or composition end (`End`).
    pub(crate) fn jump_to_comp_edge(&mut self, to_end: bool) {
        self.stop_playback();
        let last = self
            .project_model
            .active_composition()
            .duration_frames
            .saturating_sub(1);
        self.current_frame = if to_end { last } else { 0 };
        self.current_time = format_timecode(self.current_frame, self.project_fps);
    }

    /// Jump playhead to work area start or end (falls back to comp bounds when unset).
    pub(crate) fn jump_to_work_area_edge(&mut self, to_end: bool) {
        self.stop_playback();
        let last = self
            .project_model
            .active_composition()
            .duration_frames
            .saturating_sub(1);
        let (start, end) = self.playback_range.unwrap_or((0, last));
        self.current_frame = if to_end { end } else { start }.min(last);
        self.current_time = format_timecode(self.current_frame, self.project_fps);
    }

    /// Remove all markers in the active composition.
    pub(crate) fn clear_comp_markers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let count = comp.markers.len();
        if count > 0 {
            comp.markers.clear();
            self.mark_project_changed();
        }
        count
    }

    pub(crate) fn update_playback_range_drag(&mut self, pointer_x: f64) {
        let Some(mode) = self.timeline_work_area_drag else {
            return;
        };
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (timeline_start, visible_frames) = self.timeline_window(duration);
        let fraction = (pointer_x / self.timeline_width.max(1.0)).clamp(0.0, 1.0);
        let frame = ((timeline_start + fraction * visible_frames).round() as u32)
            .min(duration.saturating_sub(1));
        let (start, end) = self
            .playback_range
            .unwrap_or((0, duration.saturating_sub(1)));
        self.playback_range = Some(match mode {
            TimelineWorkAreaDragMode::Start if frame <= end => (frame, end),
            TimelineWorkAreaDragMode::Start => (frame, frame),
            TimelineWorkAreaDragMode::End if frame >= start => (start, frame),
            TimelineWorkAreaDragMode::End => (frame, frame),
        });
        // Work area handles and labels are painted on the timeline canvas from
        // host playback_range; header fields use live canvases while dragging.
    }

    pub(crate) fn step_playhead(&mut self, direction: i32) {
        self.stop_playback();
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        self.current_frame = self
            .current_frame
            .saturating_add_signed(direction)
            .min(duration - 1);
        self.current_time = format_timecode(
            self.current_frame,
            self.project_model.active_composition().fps.max(1),
        );
        if self.scrub_audio && self.audio_preview {
            let gain = (self.playback_volume / 100.0).clamp(0.0, 1.0) as f32;
            self.audio_playback.scrub_frame(
                self.project_model.active_composition().clone(),
                self.current_frame,
                gain,
                self.audio_mixer_channels(),
            );
        }
    }

    pub(crate) fn advance_playback(&mut self) {
        let Some((started_at, start_frame)) = self.playback_anchor else {
            return;
        };
        let prior_frame = self.current_frame;
        let composition = self.project_model.active_composition();
        let fps = composition.fps.max(1);
        let frame_count = composition.duration_frames.max(1);
        let elapsed_secs = self
            .audio_playback
            .playback_elapsed_secs()
            .unwrap_or_else(|| started_at.elapsed().as_secs_f64());
        let elapsed_frames = (elapsed_secs * f64::from(fps)).floor() as u64;
        let (start, end) = self.playback_bounds(frame_count - 1);
        let offset =
            u64::from(start_frame.clamp(start, end) - start).saturating_add(elapsed_frames);
        let length = u64::from(end - start) + 1;
        if self.playback_loop {
            self.current_frame = start + (offset % length) as u32;
        } else {
            // The final frame still owns a full frame of audio.
            self.current_frame = offset.min(u64::from(end)) as u32;
            if offset >= length {
                self.stop_playback();
            }
        }
        self.current_time = format_timecode(self.current_frame, fps);
        // Follow the playhead while playing a zoomed timeline so review never
        // loses the playhead off-screen (AE-style auto-scroll).
        if self.is_playing && self.timeline_zoom > 1.0 {
            let (visible_start, visible_frames) = self.timeline_window(frame_count);
            let frame = f64::from(self.current_frame);
            let margin = (visible_frames * 0.08).max(2.0);
            if frame > visible_start + visible_frames - margin
                || frame < visible_start + margin
            {
                let max_start = (f64::from(frame_count) - visible_frames).max(0.0);
                self.timeline_start_frame =
                    (frame - visible_frames * 0.15).clamp(0.0, max_start);
            }
        }
        if self.current_frame != prior_frame || !self.is_playing {
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn handle_playback_action(
        &mut self,
        action_name: &str,
        action_value: Option<&ActionValue>,
    ) -> bool {
        match (action_name, action_value) {
            ("play_toggle", _) => {
                if self.is_playing {
                    self.stop_playback();
                } else {
                    self.begin_playback();
                }
                true
            }
            ("play_start", _) => {
                self.begin_playback();
                true
            }
            ("play_stop", _) => {
                self.stop_playback();
                true
            }
            ("step_ten_frames_backward", _) => {
                self.step_playhead(-10);
                true
            }
            ("step_ten_frames_forward", _) => {
                self.step_playhead(10);
                true
            }
            ("step_frame_backward", _) => {
                self.step_playhead(-1);
                true
            }
            ("step_frame_forward", _) => {
                self.step_playhead(1);
                true
            }
            ("toggle_playback_loop", _) => {
                self.playback_loop = !self.playback_loop;
                if self.is_playing {
                    let last = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .saturating_sub(1);
                    let (start, end) = self.playback_bounds(last);
                    self.current_frame = self.current_frame.clamp(start, end);
                    self.current_time = format_timecode(self.current_frame, self.project_fps);
                    self.sync_selected_layer_controls();
                    self.playback_anchor = Some((std::time::Instant::now(), self.current_frame));
                    self.start_audio_stream_at_current_frame();
                }
                true
            }
            ("set_playback_range_start", _) => {
                self.set_playback_range_start();
                true
            }
            ("set_playback_range_end", _) => {
                self.set_playback_range_end();
                true
            }
            ("work_area_start_frame_changed", Some(ActionValue::Text(value))) => {
                if let Ok(frame) = value.trim().parse::<u32>() {
                    let last = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .saturating_sub(1);
                    let (_, end) = self.playback_range.unwrap_or((0, last));
                    self.stop_playback();
                    self.playback_range = Some((frame.min(last).min(end.min(last)), end.min(last)));
                    self.report_work_area();
                }
                true
            }
            ("work_area_end_frame_changed", Some(ActionValue::Text(value))) => {
                if let Ok(frame) = value.trim().parse::<u32>() {
                    let last = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .saturating_sub(1);
                    let (start, _) = self.playback_range.unwrap_or((0, last));
                    let start = start.min(last);
                    self.stop_playback();
                    self.playback_range = Some((start, frame.min(last).max(start)));
                    self.report_work_area();
                }
                true
            }
            ("clear_playback_range", _) => {
                self.reset_work_area();
                true
            }
            ("play_rewind", _) => {
                self.stop_playback();
                self.current_frame = self
                    .playback_range
                    .map(|(start, _)| start)
                    .unwrap_or(0)
                    .min(
                        self.project_model
                            .active_composition()
                            .duration_frames
                            .saturating_sub(1),
                    );
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                true
            }
            ("play_forward", _) => {
                self.stop_playback();
                let last = self
                    .project_model
                    .active_composition()
                    .duration_frames
                    .saturating_sub(1);
                self.current_frame = self
                    .playback_range
                    .map(|(_, end)| end)
                    .unwrap_or(last)
                    .min(last);
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                true
            }
            ("shuttle_j", _) => {
                self.shuttle_j();
                true
            }
            ("shuttle_k", _) => {
                self.shuttle_k();
                true
            }
            ("shuttle_l", _) => {
                self.shuttle_l();
                true
            }
            ("mark_in_point", _) => {
                self.mark_timeline_in_point();
                true
            }
            ("mark_out_point", _) => {
                self.mark_timeline_out_point();
                true
            }
            ("trim_comp_to_work_area", _) => {
                self.trim_comp_to_work_area();
                true
            }
            ("work_area_to_selected_layer", _) => {
                self.work_area_to_selected_layer();
                true
            }
            ("reset_work_area", _) => {
                self.reset_work_area();
                true
            }
            _ => false,
        }
    }
}
