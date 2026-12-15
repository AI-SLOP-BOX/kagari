use super::*;

impl KagariStudio {
    pub(crate) fn handle_graph_assistant_action(&mut self, action_name: &str) -> bool {
        match action_name {
            "graph_copy_keyframe" => {
                if let Some(layer_id) = self.selected_layer_id.as_deref() {
                    let comp = self.project_model.active_composition();
                    if let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id) {
                        let camera = camera_for_layer(comp, layer);
                        let light = light_for_layer(comp, layer);
                        if let Some(copied) = copy_graph_keyframe_at(
                            layer,
                            camera,
                            light,
                            self.selected_mask_id.as_deref(),
                            self.selected_effect_id.as_deref(),
                            self.graph_effect_parameter_id.as_deref(),
                            self.graph_channel,
                            self.current_frame,
                        ) {
                            self.copied_graph_keyframe = Some(copied);
                        }
                    }
                }
                true
            }
            "graph_paste_keyframe" => {
                if let (Some(layer_id), Some(copied)) = (
                    self.selected_layer_id.as_deref(),
                    self.copied_graph_keyframe.clone(),
                ) {
                    if let Some((layer, camera, light)) =
                        graph_targets_mut(self.project_model.active_composition_mut(), layer_id)
                    {
                        if paste_graph_keyframe_at(
                            layer,
                            camera,
                            light,
                            self.selected_mask_id.as_deref(),
                            self.selected_effect_id.as_deref(),
                            self.graph_effect_parameter_id.as_deref(),
                            self.graph_channel,
                            self.current_frame,
                            &copied,
                        ) {
                            self.mark_project_changed();
                        }
                    }
                }
                true
            }
            "graph_nudge_keyframe_left"
            | "graph_nudge_keyframe_right"
            | "graph_nudge_keyframe_left_10f"
            | "graph_nudge_keyframe_right_10f" => {
                let delta = match action_name {
                    "graph_nudge_keyframe_left" => -1,
                    "graph_nudge_keyframe_right" => 1,
                    "graph_nudge_keyframe_left_10f" => -10,
                    _ => 10,
                };
                if let Some(layer_id) = self.selected_layer_id.as_deref() {
                    let duration = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .max(1);
                    let frame = self.current_frame;
                    if let Some((layer, camera, light)) =
                        graph_targets_mut(self.project_model.active_composition_mut(), layer_id)
                    {
                        if let Some(new_frame) = nudge_graph_keyframe(
                            layer,
                            camera,
                            light,
                            self.selected_mask_id.as_deref(),
                            self.selected_effect_id.as_deref(),
                            self.graph_effect_parameter_id.as_deref(),
                            self.graph_channel,
                            frame,
                            delta,
                            duration,
                        ) {
                            self.current_frame = new_frame;
                            self.current_time = format_timecode(new_frame, self.project_fps);
                            self.mark_project_changed();
                        }
                    }
                }
                true
            }
            "graph_toggle_speed_mode" => {
                self.graph_speed_mode = !self.graph_speed_mode;
                true
            }
            "graph_reverse_keyframes" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    reverse_graph_keyframes(l, c, li, m, e, ep, ch)
                });
                true
            }
            "graph_rove_keyframes" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    rove_graph_keyframes(l, c, li, m, e, ep, ch)
                });
                true
            }
            "graph_exponential_scale" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    exponential_scale_graph_keyframes(l, c, li, m, e, ep, ch)
                });
                true
            }
            "graph_clear_keyframes" => {
                let frame = self.current_frame;
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    clear_graph_keyframes(l, c, li, m, e, ep, ch, frame)
                });
                true
            }
            "sequence_layers" => {
                self.sequence_layers();
                true
            }
            "center_anchor_point" => {
                self.center_anchor_point();
                true
            }
            "fit_to_comp" => {
                self.fit_to_comp();
                true
            }
            "fit_to_comp_width" => {
                self.fit_to_comp_width();
                true
            }
            "fit_to_comp_height" => {
                self.fit_to_comp_height();
                true
            }
            "slide_layer_in_to_playhead" => {
                self.slide_layer_to_playhead(false);
                true
            }
            "slide_layer_out_to_playhead" => {
                self.slide_layer_to_playhead(true);
                true
            }
            "unlock_all_layers" => {
                self.unlock_all_layers();
                true
            }
            "jump_to_layer_in" => {
                self.jump_to_layer_edge(false);
                true
            }
            "jump_to_layer_out" => {
                self.jump_to_layer_edge(true);
                true
            }
            "reset_layer_transform" => {
                self.reset_layer_transform();
                true
            }
            "solo_selected_layer_exclusive" => {
                self.solo_selected_layer_exclusive();
                true
            }
            "unsolo_all_layers" => {
                self.unsolo_all_layers();
                true
            }
            "show_all_layers" => {
                self.show_all_layers();
                true
            }
            "reverse_layer_order" => {
                self.reverse_layer_order();
                true
            }
            "deselect_all_layers" => {
                self.deselect_all_layers();
                true
            }
            "jump_to_comp_start" => {
                self.jump_to_comp_edge(false);
                true
            }
            "jump_to_comp_end" => {
                self.jump_to_comp_edge(true);
                true
            }
            "clear_comp_markers" => {
                self.clear_comp_markers();
                true
            }
            "nudge_layer_left" => {
                self.nudge_selected_layer(-1);
                true
            }
            "nudge_layer_right" => {
                self.nudge_selected_layer(1);
                true
            }
            "nudge_layer_left_10" => {
                self.nudge_selected_layer(-10);
                true
            }
            "nudge_layer_right_10" => {
                self.nudge_selected_layer(10);
                true
            }
            "jump_to_work_area_start" => {
                self.jump_to_work_area_edge(false);
                true
            }
            "jump_to_work_area_end" => {
                self.jump_to_work_area_edge(true);
                true
            }
            "duplicate_layer_at_playhead" => {
                self.duplicate_selected_layer_at_playhead();
                true
            }
            "select_previous_layer" => {
                self.step_selected_layer(-1);
                true
            }
            "select_next_layer" => {
                self.step_selected_layer(1);
                true
            }
            "select_label_group" => {
                self.select_label_group();
                true
            }
            "flip_layer_horizontal" => {
                self.flip_selected_layer(0);
                true
            }
            "flip_layer_vertical" => {
                self.flip_selected_layer(1);
                true
            }
            "lock_other_layers" => {
                self.lock_other_layers();
                true
            }
            "graph_time_scale_half" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    scale_graph_keyframes_time(l, c, li, m, e, ep, ch, 0.5)
                });
                true
            }
            "graph_time_scale_double" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    scale_graph_keyframes_time(l, c, li, m, e, ep, ch, 2.0)
                });
                true
            }
            "graph_amplitude_half" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    scale_graph_keyframes_amplitude(l, c, li, m, e, ep, ch, 0.5)
                });
                true
            }
            "graph_amplitude_double" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    scale_graph_keyframes_amplitude(l, c, li, m, e, ep, ch, 2.0)
                });
                true
            }
            "graph_invert_values" => {
                self.apply_graph_channel_op(|l, c, li, m, e, ep, ch| {
                    scale_graph_keyframes_amplitude(l, c, li, m, e, ep, ch, -1.0)
                });
                true
            }
            "bake_expression_to_keyframes" => {
                self.bake_channel_expression_to_keyframes();
                true
            }
            "stagger_layers_3f" => {
                self.stagger_layers(3);
                true
            }
            "stagger_layers_5f" => {
                self.stagger_layers(5);
                true
            }
            "copy_layer_transform" => {
                self.copy_layer_transform();
                true
            }
            "paste_layer_transform" => {
                self.paste_layer_transform();
                true
            }
            _ => false,
        }
    }

    fn apply_graph_channel_op<F>(&mut self, op: F)
    where
        F: FnOnce(
            &mut kagari_vfx::core::timeline::Layer,
            Option<&mut kagari_vfx::core::timeline::Camera3D>,
            Option<&mut kagari_vfx::core::timeline::Light3D>,
            Option<&str>,
            Option<&str>,
            Option<&str>,
            GraphChannel,
        ) -> bool,
    {
        if let Some(layer_id) = self.selected_layer_id.as_deref() {
            let mask_id = self.selected_mask_id.clone();
            let effect_id = self.selected_effect_id.clone();
            let param_id = self.graph_effect_parameter_id.clone();
            let channel = self.graph_channel;
            if let Some((layer, camera, light)) =
                graph_targets_mut(self.project_model.active_composition_mut(), layer_id)
            {
                if op(
                    layer,
                    camera,
                    light,
                    mask_id.as_deref(),
                    effect_id.as_deref(),
                    param_id.as_deref(),
                    channel,
                ) {
                    self.mark_project_changed();
                }
            }
        }
    }
}
