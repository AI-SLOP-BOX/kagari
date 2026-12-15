use super::*;

impl KagariStudio {
    pub(crate) fn handle_graph_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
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
                if let Some((frame, _)) = nearest.filter(|key| {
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
                            ) {
                                self.mark_project_changed();
                                self.sync_selected_layer_controls();
                                self.sync_bindings_logged();
                                return true;
                            }
                        }
                    }

                    let mut snap_points = Vec::new();
                    let composition = self.project_model.active_composition();
                    snap_points.extend(
                        composition
                            .markers
                            .iter()
                            .map(|marker| marker.frame.min(duration.saturating_sub(1))),
                    );
                    snap_points.push(self.current_frame.min(duration.saturating_sub(1)));
                    for l in &composition.layers {
                        if l.id != layer_id {
                            snap_points.push(l.in_frame.min(duration.saturating_sub(1)));
                            snap_points.push(l.out_frame.min(duration.saturating_sub(1)));
                        }
                        snap_points.extend(layer_keyframe_frames_for_composition(composition, l));
                    }
                    for camera in &composition.cameras {
                        snap_points.extend(camera_keyframe_frames(camera));
                    }
                    snap_points.sort_unstable();
                    snap_points.dedup();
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
                    });
                } else {
                    let fraction =
                        ((event.x - plot_left) / (plot_right - plot_left)).clamp(0.0, 1.0);
                    self.current_frame = ((timeline_start + fraction * visible_frames).round()
                        as u32)
                        .min(duration.saturating_sub(1));
                    self.current_time = format_timecode(self.current_frame, self.project_fps);
                    self.graph_scrubbing = true;
                }
                self.sync_selected_layer_controls();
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
            CanvasPointerPhase::Moved if self.graph_key_drag.is_some() => {
                let Some(drag) = self.graph_key_drag.clone() else {
                    return false;
                };
                let plot_height = plot_bottom - plot_top;
                let value_fraction = ((plot_bottom - event.y) / plot_height).clamp(0.0, 1.0);
                let value =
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
                let comp = self.project_model.active_composition();
                let target_is_unlocked = comp
                    .layers
                    .iter()
                    .any(|l| l.id == drag.layer_id && !l.locked);
                if target_is_unlocked {
                    if let Some((layer, camera, light)) = graph_targets_mut(
                        self.project_model.active_composition_mut(),
                        &drag.layer_id,
                    ) {
                        if update_graph_keyframe(
                            layer,
                            camera,
                            light,
                            drag.mask_id.as_deref(),
                            drag.effect_id.as_deref(),
                            drag.effect_parameter_id.as_deref(),
                            drag.channel,
                            drag.current_frame,
                            target_frame,
                            value,
                        ) {
                            self.graph_key_drag = Some(GraphKeyDrag {
                                current_frame: target_frame,
                                ..drag
                            });
                            self.current_frame = target_frame;
                            self.current_time = format_timecode(target_frame, self.project_fps);
                            self.mark_project_changed();
                            self.sync_selected_layer_controls();
                            self.sync_bindings_logged();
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
                self.sync_bindings_logged();
                true
            }
            CanvasPointerPhase::Moved => false,
            CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled => {
                let label = if self.graph_bezier_drag.take().is_some() {
                    "グラフベジェハンドルを調整"
                } else {
                    "グラフキーを移動"
                };
                self.graph_key_drag = None;
                self.graph_pan_drag = None;
                self.graph_scrubbing = false;
                self.timeline_snap_frame = None;
                self.finish_history_interaction(label);
                true
            }
            CanvasPointerPhase::Enter | CanvasPointerPhase::Leave => false,
        }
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
