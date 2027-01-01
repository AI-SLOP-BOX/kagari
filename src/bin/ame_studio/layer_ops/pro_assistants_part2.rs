use super::*;

impl KagariStudio {
    /// Remove all transform keyframes on the selected unlocked layer, keeping evaluated values at playhead.
    pub(crate) fn clear_selected_layer_keyframes(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let mut cleared = false;
        fn clear_track<T: Clone + kagari_vfx::core::property::Interpolate>(
            track: &mut Animatable<T>,
            frame: u32,
            cleared: &mut bool,
        ) {
            if matches!(track, Animatable::Animated(kfs) if !kfs.is_empty()) {
                let val = track.evaluate(frame);
                *track = Animatable::Constant(val);
                *cleared = true;
            }
        }
        clear_track(&mut layer.transform.anchor_point, frame, &mut cleared);
        clear_track(&mut layer.transform.position, frame, &mut cleared);
        clear_track(&mut layer.transform.scale, frame, &mut cleared);
        clear_track(&mut layer.transform.rotation, frame, &mut cleared);
        clear_track(&mut layer.transform.opacity, frame, &mut cleared);
        clear_track(&mut layer.transform_3d.position, frame, &mut cleared);
        clear_track(&mut layer.transform_3d.rotation, frame, &mut cleared);
        clear_track(&mut layer.transform_3d.scale, frame, &mut cleared);
        if cleared {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.request_ui_redraw();
        }
        cleared
    }

    /// Select all layers in the active composition whose `[in_frame, out_frame)` span covers the playhead.
    pub(crate) fn select_layers_at_playhead(&mut self) -> usize {
        let frame = self.current_frame;
        let hits: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| {
                if l.out_frame > l.in_frame {
                    frame >= l.in_frame && frame < l.out_frame
                } else {
                    frame == l.in_frame
                }
            })
            .map(|l| l.id.clone())
            .collect();
        if hits.is_empty() {
            return 0;
        }
        let count = hits.len();
        self.select_layer_for_editing(hits.first().cloned());
        self.align_selected_layer_ids = hits.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    pub(crate) fn select_layers_where(
        &mut self,
        predicate: impl Fn(&kagari_vfx::core::timeline::Layer) -> bool,
    ) -> usize {
        let hits: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| predicate(l))
            .map(|l| l.id.clone())
            .collect();
        if hits.is_empty() {
            return 0;
        }
        let count = hits.len();
        self.select_layer_for_editing(hits.first().cloned());
        self.align_selected_layer_ids = hits.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    /// Reset 3D position, rotation, and scale on the selected unlocked layer to defaults.
    pub(crate) fn reset_selected_layer_3d_transform(&mut self) -> bool {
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
        layer.transform_3d = kagari_vfx::core::timeline::Transform3D::default();
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Clear track mattes on all unlocked layers in the active composition.
    pub(crate) fn clear_all_track_mattes(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked
                && (layer.track_matte != kagari_vfx::core::timeline::TrackMatteMode::None
                    || layer.track_matte_layer_id.is_some())
            {
                layer.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
                layer.track_matte_layer_id = None;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Select all layers that have at least one mask.
    pub(crate) fn select_masked_layers(&mut self) -> usize {
        self.select_layers_where(|l| !l.masks.is_empty())
    }

    /// Select all layers that have at least one effect.
    pub(crate) fn select_effected_layers(&mut self) -> usize {
        self.select_layers_where(|l| !l.effects.is_empty())
    }

    /// Select all 3D layers in the active composition.
    pub(crate) fn select_3d_layers(&mut self) -> usize {
        self.select_layers_where(|l| l.is_3d)
    }

    /// Snap the playhead to the nearest keyframe across all animated properties of the selected layer.
    pub(crate) fn snap_playhead_to_nearest_keyframe(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let cur = self.current_frame;
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
        else {
            return false;
        };
        let mut best: Option<(u32, u32)> = None;
        let mut consider = |frames: &[u32]| {
            for &f in frames {
                let dist = f.abs_diff(cur);
                if best.is_none_or(|(bd, bf)| dist < bd || (dist == bd && f < bf)) {
                    best = Some((dist, f));
                }
            }
        };
        for prop in TimelinePropKind::ALL {
            let kfs = layer_prop_keyframes(layer, prop);
            consider(&kfs);
        }
        if let Some(tr) = &layer.time_remap {
            if let Some(kfs) = tr.keyframes() {
                let frames: Vec<u32> = kfs.iter().map(|k| k.frame).collect();
                consider(&frames);
            }
        }
        let Some((_, target)) = best else {
            return false;
        };
        self.current_frame = target;
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Dispatch studio layer/timeline/keyframe assistant actions.
    pub(crate) fn handle_pro_assistant_action(&mut self, action_name: &str) -> bool {
        match action_name {
            "clear_selected_layer_effects" => {
                self.clear_selected_layer_effects();
            }
            "invert_selected_layer_masks" => {
                self.invert_selected_layer_masks();
            }
            "clear_selected_layer_masks" => {
                self.clear_selected_layer_masks();
            }
            "bring_layer_to_front" => {
                self.move_selected_layer_extreme(true);
            }
            "send_layer_to_back" => {
                self.move_selected_layer_extreme(false);
            }
            "freeze_frame_at_playhead" => {
                self.freeze_frame_at_playhead();
            }
            "time_reverse_selected_layer" => {
                self.time_reverse_selected_layer();
            }
            "reset_selected_layer_timing" => {
                self.reset_selected_layer_timing();
            }
            "invert_layer_selection" => {
                self.invert_layer_selection();
            }
            "select_layer_children" => {
                self.select_layer_children();
            }
            "shy_unselected_layers" => {
                self.shy_unselected_layers();
            }
            "align_layers_to_playhead" => {
                self.align_selected_layers_to_playhead();
            }
            "distribute_layers_evenly" => {
                self.distribute_selected_layers_evenly();
            }
            "toggle_selected_layer_adjustment" => {
                self.toggle_selected_layer_adjustment();
            }
            "toggle_selected_layer_guide" => {
                self.toggle_selected_layer_guide();
            }
            "toggle_selected_layer_3d" => {
                self.toggle_selected_layer_3d();
            }
            "enable_motion_blur_all_layers" => {
                self.enable_motion_blur_all_layers();
            }
            "toggle_selected_layer_effects_enabled" => {
                self.toggle_selected_layer_effects_enabled();
            }
            "toggle_selected_layer_frame_blending" => {
                self.toggle_selected_layer_frame_blending();
            }
            "toggle_selected_layer_collapsed" => {
                self.toggle_selected_layer_collapsed();
            }
            "graph_set_hold_keyframes" => {
                self.set_selected_channel_interpolation("hold");
            }
            "graph_set_linear_keyframes" => {
                self.set_selected_channel_interpolation("linear");
            }
            "graph_set_bezier_keyframes" => {
                self.set_selected_channel_interpolation("bezier");
            }
            "toggle_selected_layer_audio_muted" => {
                self.toggle_selected_layer_audio_muted();
            }
            "select_animated_layers" => {
                self.select_animated_layers();
            }
            "select_unparented_layers" => {
                self.select_unparented_layers();
            }
            "solo_selected_with_children" => {
                self.solo_selected_with_children();
            }
            "add_comp_marker_at_playhead" => {
                self.add_comp_marker_at_playhead();
            }
            "jump_to_next_comp_marker" => {
                self.jump_to_comp_marker(true);
            }
            "jump_to_prev_comp_marker" => {
                self.jump_to_comp_marker(false);
            }
            "time_stretch_selected_layer_half" => {
                self.time_stretch_selected_layer(0.5);
            }
            "time_stretch_selected_layer_double" => {
                self.time_stretch_selected_layer(2.0);
            }
            "select_parent_layer" => {
                self.select_parent_layer();
            }
            "parent_selected_layers_to_active" => {
                self.parent_selected_layers_to_active();
            }
            "unparent_selected_layers" => {
                self.unparent_selected_layers();
            }
            "trim_selected_layers_to_work_area" => {
                self.trim_selected_layers_to_work_area();
            }
            "expand_all_timeline_layers" => {
                self.expand_all_timeline_layers();
            }
            "collapse_all_timeline_layers" => {
                self.collapse_all_timeline_layers();
            }
            "reveal_animated_timeline_layers" => {
                self.reveal_animated_timeline_layers();
            }
            "shift_layer_keyframes_left_1f" => {
                self.shift_selected_layer_keyframes_by(-1);
            }
            "shift_layer_keyframes_right_1f" => {
                self.shift_selected_layer_keyframes_by(1);
            }
            "shift_layer_keyframes_left_10f" => {
                self.shift_selected_layer_keyframes_by(-10);
            }
            "shift_layer_keyframes_right_10f" => {
                self.shift_selected_layer_keyframes_by(10);
            }
            "scale_layer_keyframes_half" => {
                self.scale_selected_layer_keyframes_time(0.5);
            }
            "scale_layer_keyframes_double" => {
                self.scale_selected_layer_keyframes_time(2.0);
            }
            "reverse_layer_keyframes" => {
                self.reverse_selected_layer_keyframes();
            }
            "clear_layer_keyframes" => {
                self.clear_selected_layer_keyframes();
            }
            "select_layers_at_playhead" => {
                self.select_layers_at_playhead();
            }
            "reset_selected_layer_3d_transform" => {
                self.reset_selected_layer_3d_transform();
            }
            "clear_all_track_mattes" => {
                self.clear_all_track_mattes();
            }
            "select_masked_layers" => {
                self.select_masked_layers();
            }
            "select_effected_layers" => {
                self.select_effected_layers();
            }
            "select_3d_layers" => {
                self.select_3d_layers();
            }
            "snap_playhead_to_nearest_keyframe" => {
                self.snap_playhead_to_nearest_keyframe();
            }
            _ => return false,
        }
        true
    }
}
