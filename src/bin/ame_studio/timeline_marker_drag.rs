use super::*;

impl KagariStudio {
    /// Hit-test the marker pins drawn along the top of the timeline ruler.
    pub(crate) fn begin_timeline_marker_drag(&mut self, pointer_x: f64) -> bool {
        if self.clean_feed_enabled || self.timeline_width <= 0.0 {
            return false;
        }
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (timeline_start, visible_frames) = self.timeline_window(duration);
        let hit = self
            .project_model
            .active_composition()
            .markers
            .iter()
            .enumerate()
            .filter_map(|(index, marker)| {
                let mx = self.timeline_width * (f64::from(marker.frame) - timeline_start)
                    / visible_frames;
                let distance = (pointer_x - mx).abs();
                (distance <= 8.0).then_some((distance, index, marker.frame))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, marker_index, frame)) = hit else {
            return false;
        };
        self.selected_marker_frame = Some(frame);
        self.timeline_marker_drag = Some(TimelineMarkerDrag {
            layer_id: None,
            marker_index,
            original_frame: frame,
            current_frame: frame,
        });
        self.timeline_scrubbing = false;
        self.sync_selected_layer_controls();
        self.sync_bindings_logged();
        true
    }

    /// Grab a layer marker pin on a timeline layer row for direct dragging.
    pub(crate) fn begin_timeline_layer_marker_drag(
        &mut self,
        layer_id: &str,
        pointer_x: f64,
        marker_frame: u32,
    ) -> bool {
        if self.clean_feed_enabled || self.timeline_width <= 0.0 {
            return false;
        }
        let Some(marker_index) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| layer.markers.iter().position(|m| m.frame == marker_frame))
        else {
            return false;
        };
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        self.selected_layer_marker_frame = Some(marker_frame);
        self.timeline_marker_drag = Some(TimelineMarkerDrag {
            layer_id: Some(layer_id.to_owned()),
            marker_index,
            original_frame: marker_frame,
            current_frame: marker_frame,
        });
        self.timeline_scrubbing = false;
        self.current_frame = marker_frame.min(duration.saturating_sub(1));
        self.current_time = format_timecode(self.current_frame, self.project_fps);
        self.sync_selected_layer_controls();
        self.sync_bindings_logged();
        true
    }

    /// Move the grabbed marker to the frame under the pointer (with snapping).
    pub(crate) fn update_timeline_marker_drag(&mut self, pointer_x: f64) {
        if !pointer_x.is_finite() || self.timeline_width <= 0.0 {
            return;
        }
        let Some(drag) = self.timeline_marker_drag.clone() else {
            return;
        };
        self.timeline_snap_frame = None;
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (timeline_start, visible_frames) = self.timeline_window(duration);
        let fraction = (pointer_x / self.timeline_width).clamp(0.0, 1.0);
        let mut target = ((timeline_start + fraction * visible_frames).round() as u32)
            .min(duration.saturating_sub(1));
        if self.timeline_snap_enabled {
            let snap_distance = (8.0 * visible_frames / self.timeline_width)
                .ceil()
                .max(1.0) as u32;
            let composition = self.project_model.active_composition();
            let excluded = (drag.layer_id.as_deref(), drag.marker_index);
            let snap_points = timeline_snap_points(
                composition,
                TimelineSnapOptions {
                    current_frame: Some(self.current_frame),
                    playback_range: self.playback_range,
                    exclude_marker: Some(excluded),
                    ..TimelineSnapOptions::default()
                },
            );
            if let Some(snap_frame) =
                nearest_timeline_snap(&snap_points, target, snap_distance, duration.saturating_sub(1))
            {
                target = snap_frame;
                self.timeline_snap_frame = Some(snap_frame);
            }
        }
        if target == drag.current_frame {
            return;
        }
        let comp = self.project_model.active_composition_mut();
        match drag.layer_id.as_deref() {
            None => {
                if comp.markers.iter().enumerate().any(|(index, m)| {
                    index != drag.marker_index && m.frame == target
                }) {
                    return;
                }
                if let Some(marker) = comp.markers.get_mut(drag.marker_index) {
                    marker.frame = target;
                } else {
                    self.timeline_marker_drag = None;
                    return;
                }
            }
            Some(layer_id) => {
                let Some(layer) = comp
                    .layers
                    .iter_mut()
                    .find(|layer| layer.id == layer_id && !layer.locked)
                else {
                    self.timeline_marker_drag = None;
                    return;
                };
                if layer
                    .markers
                    .iter()
                    .enumerate()
                    .any(|(index, m)| index != drag.marker_index && m.frame == target)
                {
                    return;
                }
                if let Some(marker) = layer.markers.get_mut(drag.marker_index) {
                    marker.frame = target;
                } else {
                    self.timeline_marker_drag = None;
                    return;
                }
            }
        }
        let is_layer_marker = drag.layer_id.is_some();
        let mut drag = drag;
        drag.current_frame = target;
        self.timeline_marker_drag = Some(drag);
        if is_layer_marker {
            self.selected_layer_marker_frame = Some(target);
        } else {
            self.selected_marker_frame = Some(target);
        }
        self.mark_project_changed();
    }

    /// Commit the marker drag as one undo step and coach the destination.
    pub(crate) fn finish_timeline_marker_drag(&mut self) {
        let Some(drag) = self.timeline_marker_drag.take() else {
            return;
        };
        let changed = drag.current_frame != drag.original_frame;
        let comp = self.project_model.active_composition();
        let label = match drag.layer_id.as_deref() {
            None => comp
                .markers
                .get(drag.marker_index)
                .and_then(|marker| {
                    (!marker.label.is_empty())
                        .then(|| marker.label.clone())
                        .or_else(|| Some(format_timecode(drag.current_frame, comp.fps)))
                })
                .unwrap_or_default(),
            Some(layer_id) => comp
                .layers
                .iter()
                .find(|layer| layer.id == layer_id)
                .and_then(|layer| layer.markers.get(drag.marker_index))
                .and_then(|marker| {
                    (!marker.label.is_empty())
                        .then(|| marker.label.clone())
                        .or_else(|| Some(format_timecode(drag.current_frame, comp.fps)))
                })
                .unwrap_or_default(),
        };
        let (history, coach) = if drag.layer_id.is_none() {
            ("マーカーを移動", "マーカーを移動しました: {}")
        } else {
            ("レイヤーマーカーを移動", "レイヤーマーカーを移動しました: {}")
        };
        self.finish_history_interaction(history);
        if changed {
            self.coach_text(&crate::ame_studio_rust_i18n::trf(coach, &[&label]));
        }
        self.sync_bindings_logged();
    }
}
