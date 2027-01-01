use super::*;

impl KagariStudio {
    pub(crate) fn handle_graph_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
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
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (timeline_start, visible_frames) = self.timeline_window(duration);
        let plot_left = 14.0;
        let plot_right = (self.graph_canvas_width - 14.0).max(plot_left + 1.0);
        let plot_top = 12.0;
        let plot_bottom = (self.graph_canvas_height - 12.0).max(plot_top + 1.0);
        match event.phase {
            CanvasPointerPhase::Down => {
                self.timeline_snap_frame = None;
                self.graph_scrubbing = false;
                self.graph_pan_drag = None;
                self.graph_bezier_drag = None;
                self.graph_key_drag = None;
                self.graph_marquee = None;
                self.graph_marquee_additive = false;
                self.graph_marquee_selection_before = None;
                if event.button == Some(ame_ui::event::PointerButton::Middle) || event.space_pressed
                {
                    self.graph_pan_drag = Some((self.timeline_start_frame, event.x));
                    return true;
                }
                let plot_bounds = (plot_left, plot_right, plot_top, plot_bottom);
                if self.try_begin_graph_bezier_drag(
                    &event,
                    timeline_start,
                    visible_frames,
                    plot_bounds,
                ) {
                    return true;
                }
                let Some(layer_id) = self.selected_layer_id.as_deref() else {
                    return true;
                };
                let (layer_locked, keys) = {
                    let composition = self.project_model.active_composition();
                    let Some(layer) = composition.layers.iter().find(|layer| layer.id == layer_id)
                    else {
                        return true;
                    };
                    let camera = camera_for_layer(composition, layer);
                    let light = light_for_layer(composition, layer);
                    let keys = graph_channel_keys(
                        layer,
                        camera,
                        light,
                        self.selected_mask_id.as_deref(),
                        self.selected_effect_id.as_deref(),
                        self.graph_effect_parameter_id.as_deref(),
                        self.graph_channel,
                    );
                    (layer.locked, keys)
                };
                let (min_value, max_value) = graph_value_range(&keys);
                let plot_height = plot_bottom - plot_top;
                let nearest = keys.iter().min_by(|a, b| {
                    let distance = |key: &(u32, f32)| {
                        let px = plot_left
                            + (f64::from(key.0) - timeline_start) / visible_frames
                                * (plot_right - plot_left);
                        let py = plot_bottom
                            - (f64::from(key.1) - f64::from(min_value))
                                / f64::from((max_value - min_value).max(f32::EPSILON))
                                * plot_height;
                        (event.x - px).hypot(event.y - py)
                    };
                    distance(a).total_cmp(&distance(b))
                });
                if let Some((frame, anchor_value)) = nearest.filter(|key| {
                    let px = plot_left
                        + (f64::from(key.0) - timeline_start) / visible_frames
                            * (plot_right - plot_left);
                    let py = plot_bottom
                        - (f64::from(key.1) - f64::from(min_value))
                            / f64::from((max_value - min_value).max(f32::EPSILON))
                            * plot_height;
                    (event.x - px).hypot(event.y - py) <= 12.0
                }) {
                    self.current_frame = (*frame).min(duration.saturating_sub(1));
                    self.current_time = format_timecode(self.current_frame, self.project_fps);

                    // If right-clicked on keyframe, cycle interpolation (Linear -> Bezier Easing -> Hold)
                    if event.button == Some(ame_ui::event::PointerButton::Secondary)
                        && !layer_locked
                    {
                        let comp = self.project_model.active_composition_mut();
                        if let Some((target_layer, target_camera, target_light)) =
                            graph_targets_mut(comp, layer_id)
                        {
                            if cycle_graph_interpolation(
                                target_layer,
                                target_camera,
                                target_light,
                                self.selected_mask_id.as_deref(),
                                self.selected_effect_id.as_deref(),
                                self.graph_effect_parameter_id.as_deref(),
                                self.graph_channel,
                                *frame,
                                self.project_fps.max(1),
                            ) {
                                self.mark_project_changed();
                                self.sync_selected_layer_controls();
                                self.sync_bindings_logged();
                                return true;
                            }
                        }
                    }

                    let composition = self.project_model.active_composition();
                    let snap_points = timeline_snap_points(
                        composition,
                        TimelineSnapOptions {
                            current_frame: Some(self.current_frame),
                            playback_range: self.playback_range,
                            exclude_layer_edges: Some(layer_id),
                            ..TimelineSnapOptions::default()
                        },
                    );
                    if event.button == Some(ame_ui::event::PointerButton::Primary)
                        && event.modifiers.shift
                    {
                        let key = (layer_id.to_owned(), *frame);
                        if !self.selected_keyframe_frames.remove(&key) {
                            self.selected_keyframe_frames.insert(key);
                        }
                        self.sync_bindings_logged();
                        return true;
                    }
                    let selected_keys: Vec<(u32, f32)> = if event.button
                        == Some(ame_ui::event::PointerButton::Primary)
                        && self.selected_keyframe_frames.contains(&(layer_id.to_owned(), *frame))
                    {
                        keys.iter()
                            .copied()
                            .filter(|(f, _)| {
                                self.selected_keyframe_frames
                                    .contains(&(layer_id.to_owned(), *f))
                            })
                            .collect()
                    } else {
                        if event.button == Some(ame_ui::event::PointerButton::Primary) {
                            self.selected_keyframe_frames.clear();
                            self.selected_keyframe_frames.insert((layer_id.to_owned(), *frame));
                        }
                        vec![(*frame, *anchor_value)]
                    };
                    let selected_keys = if selected_keys.is_empty() {
                        vec![(*frame, *anchor_value)]
                    } else {
                        selected_keys
                    };
                    self.graph_key_drag = (!layer_locked).then(|| GraphKeyDrag {
                        layer_id: layer_id.to_owned(),
                        channel: self.graph_channel,
                        current_frame: *frame,
                        frame_bounds: graph_drag_bounds(&keys, *frame),
                        min_value,
                        max_value,
                        mask_id: self.selected_mask_id.clone(),
                        effect_id: self.selected_effect_id.clone(),
                        effect_parameter_id: self.graph_effect_parameter_id.clone(),
                        snap_points,
                        selected_keys,
                        anchor_frame: *frame,
                        anchor_value: *anchor_value,
                    });
                } else if event.button == Some(ame_ui::event::PointerButton::Primary)
                    && (event.modifiers.shift || event.modifiers.alt)
                {
                    // Shift: additive marquee select, Alt: replace selection.
                    self.graph_marquee_additive = event.modifiers.shift;
                    self.graph_marquee_selection_before =
                        Some(self.selected_keyframe_frames.clone());
                    self.graph_marquee = Some((event.x, event.y, event.x, event.y));
                } else {
                    self.gesture_start_frame = Some(self.current_frame);
                    let fraction =
                        ((event.x - plot_left) / (plot_right - plot_left)).clamp(0.0, 1.0);
                    self.current_frame = ((timeline_start + fraction * visible_frames).round()
                        as u32)
                        .min(duration.saturating_sub(1));
                    self.current_time = format_timecode(self.current_frame, self.project_fps);
                    self.graph_scrubbing = true;
                }
                self.sync_selected_layer_controls();
                if self.timecode_overlay_active() {
                    let _ = self.ui.set_binding("scrub_active", Value::Bool(true));
                }
                self.sync_bindings_logged();
                true
            }
            CanvasPointerPhase::Moved if self.graph_bezier_drag.is_some() => {
                let plot_bounds = (plot_left, plot_right, plot_top, plot_bottom);
                self.update_graph_bezier_drag(
                    event.x,
                    event.y,
                    timeline_start,
                    visible_frames,
                    plot_bounds,
                )
            }
            CanvasPointerPhase::Moved if self.graph_marquee.is_some() => {
                if let Some((x0, y0, _, _)) = self.graph_marquee {
                    self.graph_marquee = Some((x0, y0, event.x, event.y));
                    self.update_graph_marquee_selection(
                        timeline_start,
                        visible_frames,
                        (plot_left, plot_right, plot_top, plot_bottom),
                    );
                }
                true
            }
            CanvasPointerPhase::Moved if self.graph_key_drag.is_some() => {
                let Some(drag) = self.graph_key_drag.clone() else {
                    return false;
                };
                let plot_height = plot_bottom - plot_top;
                let value_fraction = ((plot_bottom - event.y) / plot_height).clamp(0.0, 1.0);
                let target_value =
                    drag.min_value + (drag.max_value - drag.min_value) * value_fraction as f32;
                let time_fraction =
                    ((event.x - plot_left) / (plot_right - plot_left)).clamp(0.0, 1.0);
                let mut target_frame = ((timeline_start + time_fraction * visible_frames).round()
                    as u32)
                    .min(duration.saturating_sub(1));
                self.timeline_snap_frame = None;
                if self.timeline_snap_enabled {
                    let snap_distance = (8.0 * visible_frames / self.graph_canvas_width.max(1.0))
                        .ceil()
                        .max(1.0) as u32;
                    if let Some((snap_frame, _)) = drag
                        .snap_points
                        .iter()
                        .copied()
                        .filter(|candidate| *candidate != drag.current_frame)
                        .map(|candidate| (candidate, target_frame.abs_diff(candidate)))
                        .filter(|(_, distance)| *distance <= snap_distance)
                        .min_by_key(|(_, distance)| *distance)
                    {
                        target_frame = snap_frame;
                        self.timeline_snap_frame = Some(snap_frame);
                    }
                }
                let bounded = target_frame.clamp(drag.frame_bounds.0, drag.frame_bounds.1);
                if bounded != target_frame {
                    self.timeline_snap_frame = None;
                    target_frame = bounded;
                }
                let mut delta_frame = target_frame as i64 - drag.anchor_frame as i64;
                // Clamp collective movement so every selected key stays inside the composition.
                if let (Some(min_f), Some(max_f)) = (
                    drag.selected_keys.iter().map(|(f, _)| *f).min(),
                    drag.selected_keys.iter().map(|(f, _)| *f).max(),
                ) {
                    let last_frame = duration.saturating_sub(1) as i64;
                    delta_frame = delta_frame.min(last_frame - max_f as i64).max(-(min_f as i64));
                }
                let anchor_frame = (drag.anchor_frame as i64 + delta_frame).max(0) as u32;
                if anchor_frame != target_frame {
                    self.timeline_snap_frame = None;
                }
                let delta_value = target_value - drag.anchor_value;
                let comp = self.project_model.active_composition();
                let target_is_unlocked = comp
                    .layers
                    .iter()
                    .any(|l| l.id == drag.layer_id && !l.locked);
                if target_is_unlocked {
                    if let Some((layer, mut camera, mut light)) = graph_targets_mut(
                        self.project_model.active_composition_mut(),
                        &drag.layer_id,
                    ) {
                        let mut ordered = drag.selected_keys.clone();
                        // Move keys away from the direction of travel first so no key
                        // collides with a selected key that has not moved yet.
                        if delta_frame > 0 {
                            ordered.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        } else if delta_frame < 0 {
                            ordered.sort_unstable_by_key(|key| key.0);
                        }
                        let mut moved_frames = Vec::new();
                        for (orig_frame, orig_value) in ordered {
                            let new_frame = (orig_frame as i64 + delta_frame).max(0) as u32;
                            if update_graph_keyframe(
                                layer,
                                camera.as_deref_mut(),
                                light.as_deref_mut(),
                                drag.mask_id.as_deref(),
                                drag.effect_id.as_deref(),
                                drag.effect_parameter_id.as_deref(),
                                drag.channel,
                                orig_frame,
                                new_frame,
                                orig_value + delta_value,
                            ) {
                                moved_frames.push(new_frame);
                            }
                        }
                        if !moved_frames.is_empty() {
                            let originals: Vec<u32> =
                                drag.selected_keys.iter().map(|(f, _)| *f).collect();
                            self.selected_keyframe_frames.retain(|(id, f)| {
                                !(id == &drag.layer_id && originals.contains(f))
                            });
                            for f in moved_frames {
                                self.selected_keyframe_frames.insert((drag.layer_id.clone(), f));
                            }
                            self.graph_key_drag = Some(GraphKeyDrag {
                                current_frame: anchor_frame,
                                ..drag
                            });
                            self.current_frame = anchor_frame;
                            self.current_time = format_timecode(anchor_frame, self.project_fps);
                            self.mark_project_changed();
                            self.sync_selected_layer_controls();
                            // Graph curves and transform readout canvases read host state directly.
                        }
                    }
                }
                true
            }
            CanvasPointerPhase::Moved if self.graph_pan_drag.is_some() => {
                let Some((start_frame, start_x)) = self.graph_pan_drag else {
                    return false;
                };
                let plot_w = (plot_right - plot_left).max(1.0);
                let max_start = (f64::from(duration) - visible_frames).max(0.0);
                self.timeline_start_frame = (start_frame
                    - (event.x - start_x) * visible_frames / plot_w)
                    .clamp(0.0, max_start);
                self.sync_bindings_logged();
                true
            }
            CanvasPointerPhase::Moved if self.graph_scrubbing => {
                let fraction = ((event.x - plot_left) / (plot_right - plot_left)).clamp(0.0, 1.0);
                self.current_frame = ((timeline_start + fraction * visible_frames).round() as u32)
                    .min(duration.saturating_sub(1));
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                self.sync_selected_layer_controls();
                // Timecode and transform readout canvases read host state directly.
                true
            }
            CanvasPointerPhase::Moved => false,
            CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled => {
                if let Some((x0, y0, x1, y1)) = self.graph_marquee.take() {
                    self.graph_marquee_additive = false;
                    if event.phase == CanvasPointerPhase::Cancelled {
                        if let Some(before) = self.graph_marquee_selection_before.take() {
                            self.selected_keyframe_frames = before;
                        }
                        self.sync_bindings_logged();
                        return true;
                    }
                    self.graph_marquee_selection_before = None;
                    if event.phase == CanvasPointerPhase::Up
                        && (x1 - x0).abs() >= 4.0
                        && (y1 - y0).abs() >= 4.0
                    {
                        self.update_graph_marquee_selection(
                            timeline_start,
                            visible_frames,
                            (plot_left, plot_right, plot_top, plot_bottom),
                        );
                    }
                    let count = self.selected_keyframe_frames.len();
                    self.asset_status = crate::ame_studio_rust_i18n::trf(
                        "{} 個のグラフキーを選択しました",
                        &[&count.to_string()],
                    );
                    self.sync_bindings_logged();
                    return true;
                }
                let multi_key = self
                    .graph_key_drag
                    .as_ref()
                    .is_some_and(|drag| drag.selected_keys.len() > 1);
                let label = if self.graph_bezier_drag.take().is_some() {
                    "グラフベジェハンドルを調整"
                } else if multi_key {
                    "複数のグラフキーを移動"
                } else {
                    "グラフキーを移動"
                };
                self.graph_key_drag = None;
                self.graph_pan_drag = None;
                self.graph_scrubbing = false;
                self.gesture_start_frame = None;
                self.timeline_snap_frame = None;
                self.finish_history_interaction(label);
                self.sync_scrub_bindings();
                self.sync_bindings_logged();
                true
            }
            CanvasPointerPhase::Enter | CanvasPointerPhase::Leave => false,
        }
    }
}

impl KagariStudio {
    /// Update `selected_keyframe_frames` from the active graph marquee rectangle
    /// (canvas-local coordinates) without resyncing bindings on every move.
    fn update_graph_marquee_selection(
        &mut self,
        timeline_start: f64,
        visible_frames: f64,
        (plot_left, plot_right, plot_top, plot_bottom): (f64, f64, f64, f64),
    ) {
        let Some((x0, y0, x1, y1)) = self.graph_marquee else {
            return;
        };
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let keys = {
            let composition = self.project_model.active_composition();
            let Some(layer) = composition.layers.iter().find(|l| l.id == layer_id) else {
                return;
            };
            let camera = camera_for_layer(composition, layer);
            let light = light_for_layer(composition, layer);
            graph_channel_keys(
                layer,
                camera,
                light,
                self.selected_mask_id.as_deref(),
                self.selected_effect_id.as_deref(),
                self.graph_effect_parameter_id.as_deref(),
                self.graph_channel,
            )
        };
        let (min_value, max_value) = graph_value_range(&keys);
        let value_span = f64::from((max_value - min_value).max(f32::EPSILON));
        let plot_height = plot_bottom - plot_top;
        let plot_width = plot_right - plot_left;
        let (left, right) = (x0.min(x1), x0.max(x1));
        let (top, bottom) = (y0.min(y1), y0.max(y1));
        let mut hits = if self.graph_marquee_additive {
            self.selected_keyframe_frames.clone()
        } else {
            std::collections::BTreeSet::new()
        };
        for (frame, value) in keys {
            let px = plot_left
                + (f64::from(frame) - timeline_start) / visible_frames.max(1.0) * plot_width;
            let py = plot_bottom
                - (f64::from(value) - f64::from(min_value)) / value_span * plot_height;
            if px >= left && px <= right && py >= top && py <= bottom {
                hits.insert((layer_id.clone(), frame));
            }
        }
        self.selected_keyframe_frames = hits;
    }
}

impl KagariStudio {
    /// Nearest selected-layer graph key within 12px of a local canvas point.
    /// Mirrors the click hit test so the cursor changes exactly where a press
    /// would grab a key.
    pub(crate) fn graph_key_near(&self, x: f64, y: f64) -> Option<u32> {
        let layer_id = self.selected_layer_id.as_deref()?;
        let composition = self.project_model.active_composition();
        let layer = composition.layers.iter().find(|l| l.id == layer_id)?;
        let camera = camera_for_layer(composition, layer);
        let light = light_for_layer(composition, layer);
        let keys = graph_channel_keys(
            layer,
            camera,
            light,
            self.selected_mask_id.as_deref(),
            self.selected_effect_id.as_deref(),
            self.graph_effect_parameter_id.as_deref(),
            self.graph_channel,
        );
        if keys.is_empty() {
            return None;
        }
        let duration = composition.duration_frames.max(1);
        let (timeline_start, visible_frames) = self.timeline_window(duration);
        let plot_left = 14.0;
        let plot_right = (self.graph_canvas_width - 14.0).max(plot_left + 1.0);
        let plot_top = 12.0;
        let plot_bottom = (self.graph_canvas_height - 12.0).max(plot_top + 1.0);
        let (min_value, max_value) = graph_value_range(&keys);
        let plot_height = plot_bottom - plot_top;
        keys.iter().find_map(|(frame, value)| {
            let px = plot_left
                + (f64::from(*frame) - timeline_start) / visible_frames
                    * (plot_right - plot_left);
            let py = plot_bottom
                - (f64::from(*value) - f64::from(min_value))
                    / f64::from((max_value - min_value).max(f32::EPSILON))
                    * plot_height;
            ((x - px).hypot(y - py) <= 12.0).then_some(*frame)
        })
    }
}

#[path = "app_canvas_pointer_viewport.rs"]
mod app_canvas_pointer_viewport;

// Freeze bounds on pointer down so snapping cannot replace a neighbouring key.
fn graph_drag_bounds(keys: &[(u32, f32)], frame: u32) -> (u32, u32) {
    let mut bounds = (0, u32::MAX);
    for &(f, _) in keys {
        if f < frame {
            bounds.0 = bounds.0.max(f + 1);
        }
        if f > frame {
            bounds.1 = bounds.1.min(f - 1);
        }
    }
    bounds
}

#[test]
fn graph_drag_stops_before_adjacent_keys() {
    let keys = [(12, 1.), (0, 0.), (8, 2.), (7, 3.)];
    assert_eq!(graph_drag_bounds(&keys, 8), (8, 11));
    assert_eq!(graph_drag_bounds(&keys, 0), (0, 6));
    assert_eq!(graph_drag_bounds(&keys, 12), (9, u32::MAX));
}
