use super::*;

impl KagariStudio {
    /// Slide all selected unlocked layers (preserving duration & shifting keyframes) to work area start/end.
    pub(crate) fn slide_selected_layers_to_work_area_edge(&mut self, to_end: bool) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return 0;
        }
        let playback = self.playback_range;
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let (wa_start, wa_end) = playback
            .map(|(s, e)| {
                let s = s.min(duration.saturating_sub(1));
                let e = e.min(duration).max(s + 1);
                (s, e)
            })
            .unwrap_or((0, duration));
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if layer.locked || !target_ids.contains(&layer.id) {
                continue;
            }
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let next_in = if to_end {
                wa_end.saturating_sub(len).min(duration.saturating_sub(1))
            } else {
                wa_start.min(duration.saturating_sub(1))
            };
            let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
            if layer.move_timeline_range(next_in, next_out) {
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Set `MaskMode` (`Add`, `Subtract`, `Intersect`) on all masks of the selected unlocked layer.
    pub(crate) fn set_selected_layer_masks_mode(
        &mut self,
        mode: kagari_vfx::core::mask::MaskMode,
    ) -> usize {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return 0;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return 0;
        };
        let mut count = 0usize;
        for mask in &mut layer.masks {
            if mask.mode != mode {
                mask.mode = mode;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Select all locked layers in the active composition.
    pub(crate) fn select_locked_layers(&mut self) -> usize {
        self.select_layers_where(|l| l.locked)
    }

    /// Select all hidden (`!visible`) layers in the active composition.
    pub(crate) fn select_hidden_layers(&mut self) -> usize {
        self.select_layers_where(|l| !l.visible)
    }

    /// Select all soloed layers in the active composition.
    pub(crate) fn select_solo_layers(&mut self) -> usize {
        self.select_layers_where(|l| l.solo)
    }

    /// Select all adjustment layers in the active composition.
    pub(crate) fn select_adjustment_layers(&mut self) -> usize {
        self.select_layers_where(|l| l.is_adjustment_layer)
    }

    /// Select all guide layers in the active composition.
    pub(crate) fn select_guide_layers(&mut self) -> usize {
        self.select_layers_where(|l| l.is_guide_layer)
    }

    /// Select all layers with time remapping enabled.
    pub(crate) fn select_time_remapped_layers(&mut self) -> usize {
        self.select_layers_where(|l| l.time_remap.is_some())
    }

    /// Unlock all currently selected layers.
    pub(crate) fn unlock_selected_layers(&mut self) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if target_ids.contains(&layer.id) && layer.locked {
                layer.locked = false;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Show (`visible = true`) all currently selected layers.
    pub(crate) fn show_selected_layers(&mut self) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if target_ids.contains(&layer.id) && !layer.visible {
                layer.visible = true;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Reset timeline zoom and scroll so the entire composition fits in view.
    pub(crate) fn zoom_timeline_fit(&mut self) {
        self.timeline_zoom = 1.0;
        self.timeline_start_frame = 0.0;
        self.sync_bindings_logged();
        self.request_ui_redraw();
    }

    fn target_layer_ids_batch(&self) -> std::collections::HashSet<String> {
        let mut ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            ids.insert(id.clone());
        }
        ids
    }

    /// Set `solo` on all currently selected layers.
    pub(crate) fn set_selected_layers_solo(&mut self, solo: bool) -> usize {
        let targets = self.target_layer_ids_batch();
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if targets.contains(&layer.id) && layer.solo != solo {
                layer.solo = solo;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Set `audio_muted` on all currently selected unlocked layers.
    pub(crate) fn set_selected_layers_muted(&mut self, muted: bool) -> usize {
        let targets = self.target_layer_ids_batch();
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked && targets.contains(&layer.id) && layer.audio_muted != muted {
                layer.audio_muted = muted;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Extend all selected unlocked layers to span `[0, comp.duration_frames]`.
    pub(crate) fn expand_selected_layers_to_comp(&mut self) -> usize {
        let targets = self.target_layer_ids_batch();
        let comp = self.project_model.active_composition_mut();
        let total = comp.duration_frames.max(1);
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked
                && targets.contains(&layer.id)
                && (layer.in_frame != 0 || layer.out_frame != total)
            {
                layer.in_frame = 0;
                layer.out_frame = total;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Slide all selected unlocked layers (preserving duration & shifting keyframes) so their out-points align to playhead.
    pub(crate) fn align_selected_layers_out_to_playhead(&mut self) -> usize {
        let targets = self.target_layer_ids_batch();
        let frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if layer.locked || !targets.contains(&layer.id) {
                continue;
            }
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let next_in = frame.saturating_sub(len).min(duration.saturating_sub(1));
            let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
            if layer.move_timeline_range(next_in, next_out) {
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Dispatch motion-graphics rigging & reset assistant actions.
    pub(crate) fn handle_motion_assistant_action(&mut self, action_name: &str) -> bool {
        use kagari_vfx::core::mask::MaskMode;
        match action_name {
            "create_null_parent_for_selected_layers" => {
                self.create_null_parent_for_selected_layers();
            }
            "reset_selected_layer_anchor_point" => {
                self.reset_selected_layer_anchor_point();
            }
            "reset_selected_layer_position" => {
                self.reset_selected_layer_position();
            }
            "apply_time_driver_expression" => {
                self.apply_expression_to_active_channel(Expression::TimeDriver {
                    multiplier: 360.0,
                    offset: 0.0,
                });
            }
            "copy_selected_layer_effects" => {
                self.copy_selected_layer_effects();
            }
            "paste_layer_effects" => {
                self.paste_layer_effects();
            }
            "select_keyframes_before_playhead" => {
                self.select_keyframes_relative_to_playhead(true);
            }
            "select_keyframes_after_playhead" => {
                self.select_keyframes_relative_to_playhead(false);
            }
            "copy_selected_layer_masks" => {
                self.copy_selected_layer_masks();
            }
            "paste_layer_masks" => {
                self.paste_layer_masks();
            }
            "toggle_selected_layer_solo" => {
                self.toggle_selected_layer_solo();
            }
            "toggle_selected_layer_visible" => {
                self.toggle_selected_layer_visible();
            }
            "toggle_selected_layer_locked" => {
                self.toggle_selected_layer_locked();
            }
            "unmute_all_layers" => {
                self.unmute_all_layers();
            }
            "unshy_all_layers" => {
                self.unshy_all_layers();
            }
            "toggle_comp_shy_switch" => {
                self.toggle_comp_shy_switch();
            }
            "enable_3d_selected_layers" => {
                self.enable_3d_selected_layers();
            }
            "select_descendant_layers" => {
                self.select_descendant_layers();
            }
            "slide_selected_layers_to_work_area_start" => {
                self.slide_selected_layers_to_work_area_edge(false);
            }
            "slide_selected_layers_to_work_area_end" => {
                self.slide_selected_layers_to_work_area_edge(true);
            }
            "timeline_filter_all" => {
                self.set_timeline_prop_filter(TimelinePropFilter::All);
            }
            "timeline_filter_animated" => {
                self.set_timeline_prop_filter(TimelinePropFilter::AnimatedOnly);
            }
            "timeline_solo_prop_position" => {
                self.set_timeline_prop_filter(TimelinePropFilter::Single(
                    TimelinePropKind::Position,
                ));
            }
            "timeline_solo_prop_anchor" => {
                self.set_timeline_prop_filter(TimelinePropFilter::Single(TimelinePropKind::Anchor));
            }
            "timeline_solo_prop_scale" => {
                self.set_timeline_prop_filter(TimelinePropFilter::Single(TimelinePropKind::Scale));
            }
            "timeline_solo_prop_rotation" => {
                self.set_timeline_prop_filter(TimelinePropFilter::Single(
                    TimelinePropKind::Rotation,
                ));
            }
            "timeline_solo_prop_opacity" => {
                self.set_timeline_prop_filter(TimelinePropFilter::Single(
                    TimelinePropKind::Opacity,
                ));
            }
            "set_all_masks_add" => {
                self.set_selected_layer_masks_mode(MaskMode::Add);
            }
            "set_all_masks_subtract" => {
                self.set_selected_layer_masks_mode(MaskMode::Subtract);
            }
            "set_all_masks_intersect" => {
                self.set_selected_layer_masks_mode(MaskMode::Intersect);
            }
            "select_locked_layers" => {
                self.select_locked_layers();
            }
            "select_hidden_layers" => {
                self.select_hidden_layers();
            }
            "select_solo_layers" => {
                self.select_solo_layers();
            }
            "select_adjustment_layers" => {
                self.select_adjustment_layers();
            }
            "select_guide_layers" => {
                self.select_guide_layers();
            }
            "select_time_remapped_layers" => {
                self.select_time_remapped_layers();
            }
            "unlock_selected_layers" => {
                self.unlock_selected_layers();
            }
            "show_selected_layers" => {
                self.show_selected_layers();
            }
            "zoom_timeline_in" => {
                self.set_timeline_zoom(1.5);
            }
            "zoom_timeline_out" => {
                self.set_timeline_zoom(1.0 / 1.5);
            }
            "zoom_timeline_fit" => {
                self.zoom_timeline_fit();
            }
            "solo_selected_layers_batch" => {
                self.set_selected_layers_solo(true);
            }
            "unsolo_selected_layers" => {
                self.set_selected_layers_solo(false);
            }
            "mute_selected_layers" => {
                self.set_selected_layers_muted(true);
            }
            "unmute_selected_layers" => {
                self.set_selected_layers_muted(false);
            }
            "expand_selected_layers_to_comp" => {
                self.expand_selected_layers_to_comp();
            }
            "align_layers_out_to_playhead" => {
                self.align_selected_layers_out_to_playhead();
            }
            _ => return false,
        }
        true
    }
}
