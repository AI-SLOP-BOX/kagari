use super::*;

impl KagariStudio {
    pub(crate) fn select_keyframes_in_frame_range(
        &mut self,
        start: u32,
        end: u32,
        active_layer_only: bool,
    ) -> usize {
        let selected_id = self.selected_layer_id.clone();
        let comp = self.project_model.active_composition();
        let mut hits = std::collections::BTreeSet::new();
        for layer in &comp.layers {
            if active_layer_only && selected_id.as_deref() != Some(layer.id.as_str()) {
                continue;
            }
            for prop in TimelinePropKind::ALL {
                for f in layer_prop_keyframes(layer, prop) {
                    if f >= start && f <= end {
                        hits.insert((layer.id.clone(), f));
                    }
                }
            }
            if let Some(tr) = &layer.time_remap {
                if let Some(kfs) = tr.keyframes() {
                    for k in kfs {
                        if k.frame >= start && k.frame <= end {
                            hits.insert((layer.id.clone(), k.frame));
                        }
                    }
                }
            }
        }
        self.selected_keyframe_frames = hits;
        self.request_ui_redraw();
        self.selected_keyframe_frames.len()
    }

    /// Select all keyframes within the active composition's work area (on selected layer if any, else all).
    pub(crate) fn select_keyframes_in_work_area(&mut self) -> usize {
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (start, end) = self
            .playback_range
            .unwrap_or((0, duration.saturating_sub(1)));
        let active_only = self.selected_layer_id.is_some();
        self.select_keyframes_in_frame_range(start, end, active_only)
    }

    /// Select all keyframes at the current playhead frame across the active composition.
    pub(crate) fn select_keyframes_at_playhead(&mut self) -> usize {
        let cur = self.current_frame;
        self.select_keyframes_in_frame_range(cur, cur, false)
    }

    /// Delete only currently selected timeline keyframes (never deletes layers).
    pub(crate) fn delete_selected_keyframes(&mut self) -> usize {
        let count = self.selected_keyframe_frames.len();
        if count > 0 {
            self.remove_selected_keyframes_or_layers();
        }
        count
    }

    /// Jump playhead to the earliest (`to_last == false`) or latest (`to_last == true`) keyframe on selected layer.
    pub(crate) fn jump_to_layer_keyframe_extreme(&mut self, to_last: bool) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
        else {
            return false;
        };
        let mut all_frames = Vec::new();
        for prop in TimelinePropKind::ALL {
            all_frames.extend(layer_prop_keyframes(layer, prop));
        }
        if let Some(tr) = &layer.time_remap {
            if let Some(kfs) = tr.keyframes() {
                all_frames.extend(kfs.iter().map(|k| k.frame));
            }
        }
        let target = if to_last {
            all_frames.into_iter().max()
        } else {
            all_frames.into_iter().min()
        };
        let Some(frame) = target else {
            return false;
        };
        self.current_frame = frame;
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Center the selected unlocked layer's position at `(comp.width / 2, comp.height / 2)`.
    pub(crate) fn center_selected_layer_in_comp(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let center = [comp.width as f32 * 0.5, comp.height as f32 * 0.5];
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        match &mut layer.transform.position {
            kagari_vfx::core::property::Animatable::Constant(v) => *v = center,
            kagari_vfx::core::property::Animatable::Animated(_) => {
                layer.transform.position.set_keyframe(Keyframe::new(
                    frame,
                    center,
                    InterpolationType::Linear,
                ));
            }
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Reset a single Transform2D property (`"scale"`, `"rotation"`, `"opacity"`) to its default constant.
    pub(crate) fn reset_selected_layer_property(&mut self, prop: &str) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        match prop {
            "scale" => {
                layer.transform.scale =
                    kagari_vfx::core::property::Animatable::new_constant([100.0, 100.0]);
            }
            "rotation" => {
                layer.transform.rotation =
                    kagari_vfx::core::property::Animatable::new_constant(0.0);
            }
            "opacity" => {
                layer.transform.opacity =
                    kagari_vfx::core::property::Animatable::new_constant(100.0);
            }
            _ => return false,
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Apply a built-in `Expression` (`LoopOut`, `PingPong`, `Wiggle`) to the active `graph_channel`.
    pub(crate) fn apply_expression_to_active_channel(
        &mut self,
        expr: kagari_vfx::core::timeline::Expression,
    ) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let channel = self.graph_channel;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        match channel {
            GraphChannel::PositionX | GraphChannel::PositionY => {
                layer.transform.position_expression = Some(expr);
            }
            GraphChannel::AnchorX | GraphChannel::AnchorY => {
                layer.transform.anchor_point_expression = Some(expr);
            }
            GraphChannel::ScaleX | GraphChannel::ScaleY => {
                layer.transform.scale_expression = Some(expr);
            }
            GraphChannel::Rotation => {
                layer.transform.rotation_expression = Some(expr);
            }
            GraphChannel::Opacity => {
                layer.transform.opacity_expression = Some(expr);
            }
            _ => return false,
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Clear all transform expressions on the selected unlocked layer.
    pub(crate) fn clear_selected_layer_expressions(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let t = &mut layer.transform;
        let any = t.anchor_point_expression.is_some()
            || t.position_expression.is_some()
            || t.scale_expression.is_some()
            || t.rotation_expression.is_some()
            || t.opacity_expression.is_some();
        if !any {
            return false;
        }
        t.anchor_point_expression = None;
        t.position_expression = None;
        t.scale_expression = None;
        t.rotation_expression = None;
        t.opacity_expression = None;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Dispatch comp/animation/batch-layer assistant actions.
    pub(crate) fn handle_comp_assistant_action(&mut self, action_name: &str) -> bool {
        use kagari_vfx::core::timeline::Expression;
        match action_name {
            "fade_in_selected_layer_opacity" => {
                self.fade_in_selected_layer_opacity();
            }
            "fade_out_selected_layer_opacity" => {
                self.fade_out_selected_layer_opacity();
            }
            "reset_selected_layer_blend_mode" => {
                self.reset_selected_layer_blend_mode();
            }
            "toggle_auto_orient_along_path" => {
                self.toggle_auto_orient_along_path();
            }
            "hide_selected_layers" => {
                self.hide_selected_layers();
            }
            "lock_selected_layers" => {
                self.lock_selected_layers();
            }
            "select_all_layer_keyframes" => {
                self.select_all_layer_keyframes();
            }
            "deselect_all_keyframes" => {
                self.deselect_all_keyframes();
            }
            "nudge_selected_keyframes_left_1f" => {
                self.nudge_selected_keyframes_by(-1);
            }
            "nudge_selected_keyframes_right_1f" => {
                self.nudge_selected_keyframes_by(1);
            }
            "nudge_selected_keyframes_left_10f" => {
                self.nudge_selected_keyframes_by(-10);
            }
            "nudge_selected_keyframes_right_10f" => {
                self.nudge_selected_keyframes_by(10);
            }
            "scale_selected_keyframes_half" => {
                self.scale_selected_keyframes_time(0.5);
            }
            "scale_selected_keyframes_double" => {
                self.scale_selected_keyframes_time(2.0);
            }
            "reverse_selected_keyframes" => {
                self.reverse_selected_keyframes();
            }
            "set_selected_keyframes_hold" => {
                self.set_selected_keyframes_interpolation("hold");
            }
            "set_selected_keyframes_linear" => {
                self.set_selected_keyframes_interpolation("linear");
            }
            "set_selected_keyframes_bezier" => {
                self.set_selected_keyframes_interpolation("bezier");
            }
            "set_selected_keyframes_ease_in" => {
                self.set_selected_keyframes_interpolation("ease_in");
            }
            "set_selected_keyframes_ease_out" => {
                self.set_selected_keyframes_interpolation("ease_out");
            }
            "duplicate_selected_keyframes_at_playhead" => {
                self.duplicate_selected_keyframes_at_playhead();
            }
            "select_keyframes_in_work_area" => {
                self.select_keyframes_in_work_area();
            }
            "select_keyframes_at_playhead" => {
                self.select_keyframes_at_playhead();
            }
            "delete_selected_keyframes" => {
                self.delete_selected_keyframes();
            }
            "jump_to_first_keyframe" => {
                self.jump_to_layer_keyframe_extreme(false);
            }
            "jump_to_last_keyframe" => {
                self.jump_to_layer_keyframe_extreme(true);
            }
            "center_selected_layer_in_comp" => {
                self.center_selected_layer_in_comp();
            }
            "reset_selected_layer_scale" => {
                self.reset_selected_layer_property("scale");
            }
            "reset_selected_layer_rotation" => {
                self.reset_selected_layer_property("rotation");
            }
            "reset_selected_layer_opacity" => {
                self.reset_selected_layer_property("opacity");
            }
            "apply_loop_out_expression" => {
                self.apply_expression_to_active_channel(Expression::LoopOut);
            }
            "apply_pingpong_expression" => {
                self.apply_expression_to_active_channel(Expression::PingPong);
            }
            "apply_wiggle_expression" => {
                self.apply_expression_to_active_channel(Expression::Wiggle {
                    frequency: 2.0,
                    amplitude: 20.0,
                });
            }
            "clear_selected_layer_expressions" => {
                self.clear_selected_layer_expressions();
            }
            _ => return false,
        }
        true
    }
}
