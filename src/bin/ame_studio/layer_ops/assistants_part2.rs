use super::*;

impl KagariStudio {
    /// Invert every mask on the selected layer (AE Mask Inverted toggle).
    pub(crate) fn invert_selected_layer_masks(&mut self) -> bool {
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
        if layer.masks.is_empty() {
            return false;
        }
        for mask in &mut layer.masks {
            mask.inverted = !mask.inverted;
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Remove all masks from the selected layer.
    pub(crate) fn clear_selected_layer_masks(&mut self) -> bool {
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
        if layer.masks.is_empty() {
            return false;
        }
        layer.masks.clear();
        self.selected_mask_id = None;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Move the selected layer to the top (index 0) or bottom (last) of the stack (`Ctrl+Shift+]` / `[`).
    pub(crate) fn move_selected_layer_extreme(&mut self, to_front: bool) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        if comp.layers.len() < 2 {
            return false;
        }
        let Some(idx) = comp.layers.iter().position(|l| l.id == layer_id) else {
            return false;
        };
        let target = if to_front { 0 } else { comp.layers.len() - 1 };
        if idx == target {
            return false;
        }
        let layer = comp.layers.remove(idx);
        comp.layers.insert(target, layer);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Freeze the selected layer at the current playhead frame via Time Remap (AE Freeze Frame).
    pub(crate) fn freeze_frame_at_playhead(&mut self) -> bool {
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
        let source_frame = layer
            .time_remap
            .as_ref()
            .map(|t| t.evaluate(frame))
            .unwrap_or(frame as f32);
        layer.time_remap = Some(Animatable::Animated(vec![Keyframe::new(
            frame,
            source_frame,
            InterpolationType::Hold,
        )]));
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Time-reverse the selected layer's time remapping across its in/out range (AE Ctrl+Alt+R).
    pub(crate) fn time_reverse_selected_layer(&mut self) -> bool {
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
        layer.enable_time_remapping();
        if let Some(Animatable::Animated(kfs)) = layer.time_remap.as_mut() {
            if kfs.len() >= 2 {
                let min_f = kfs.iter().map(|k| k.frame).min().unwrap_or(layer.in_frame);
                let max_f = kfs.iter().map(|k| k.frame).max().unwrap_or(layer.out_frame);
                for kf in kfs.iter_mut() {
                    kf.frame = min_f + (max_f.saturating_sub(kf.frame));
                }
                kfs.sort_by_key(|k| k.frame);
            }
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Reset selected layer's in/out points to span the full composition duration.
    pub(crate) fn reset_selected_layer_timing(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let total = comp.duration_frames.max(1);
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        if layer.in_frame == 0 && layer.out_frame == total {
            return false;
        }
        layer.in_frame = 0;
        layer.out_frame = total;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Invert the current layer selection within the active composition.
    pub(crate) fn invert_layer_selection(&mut self) -> usize {
        let mut current: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            current.insert(id.clone());
        }
        let inverted: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| !current.contains(&l.id))
            .map(|l| l.id.clone())
            .collect();
        let count = inverted.len();
        self.select_layer_for_editing(inverted.first().cloned());
        self.align_selected_layer_ids = inverted.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    /// Select all child layers whose parent is the currently selected layer.
    pub(crate) fn select_layer_children(&mut self) -> usize {
        let Some(parent_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let children: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| l.parent_id.as_deref() == Some(parent_id.as_str()))
            .map(|l| l.id.clone())
            .collect();
        if children.is_empty() {
            return 0;
        }
        let count = children.len();
        self.select_layer_for_editing(children.first().cloned());
        self.align_selected_layer_ids = children.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    /// Mark all unselected layers as shy so they can be hidden with the comp shy switch.
    pub(crate) fn shy_unselected_layers(&mut self) -> usize {
        let mut keep: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            keep.insert(id.clone());
        }
        if keep.is_empty() {
            return 0;
        }
        let mut count = 0usize;
        let comp = self.project_model.active_composition_mut();
        for layer in &mut comp.layers {
            if !keep.contains(&layer.id) && !layer.is_shy {
                layer.is_shy = true;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Align all selected unlocked layers' in-points to the current playhead frame.
    pub(crate) fn align_selected_layers_to_playhead(&mut self) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return 0;
        }
        let frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !target_ids.contains(&layer.id) || layer.locked {
                continue;
            }
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let next_in = frame.min(duration.saturating_sub(1));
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

    /// Evenly distribute selected unlocked layers' in-points between the earliest and latest in-point.
    pub(crate) fn distribute_selected_layers_evenly(&mut self) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let mut indices: Vec<usize> = comp
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| target_ids.contains(&l.id) && !l.locked)
            .map(|(i, _)| i)
            .collect();
        if indices.len() < 2 {
            return 0;
        }
        indices.sort_by_key(|&i| comp.layers[i].in_frame);
        let min_in = comp.layers[indices[0]].in_frame;
        let max_in = comp.layers[*indices.last().unwrap()].in_frame;
        if max_in <= min_in {
            return 0;
        }
        let span = (max_in - min_in) as f64;
        let steps = (indices.len() - 1) as f64;
        let mut moved = 0usize;
        for (pos, idx) in indices.into_iter().enumerate() {
            let layer = &mut comp.layers[idx];
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let next_in = min_in + ((span * pos as f64) / steps).round() as u32;
            let next_in = next_in.min(duration.saturating_sub(1));
            let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
            if layer.move_timeline_range(next_in, next_out) {
                moved += 1;
            }
        }
        if moved > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        moved
    }

    /// Toggle Adjustment Layer flag on the selected unlocked layer.
    pub(crate) fn toggle_selected_layer_adjustment(&mut self) -> bool {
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
        layer.is_adjustment_layer = !layer.is_adjustment_layer;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Toggle Guide Layer flag on the selected unlocked layer.
    pub(crate) fn toggle_selected_layer_guide(&mut self) -> bool {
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
        layer.is_guide_layer = !layer.is_guide_layer;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Toggle 3D Layer flag on the selected unlocked layer.
    pub(crate) fn toggle_selected_layer_3d(&mut self) -> bool {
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
        layer.is_3d = !layer.is_3d;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Enable motion blur on all unlocked layers in the active composition.
    pub(crate) fn enable_motion_blur_all_layers(&mut self) -> usize {
        let mut count = 0usize;
        let comp = self.project_model.active_composition_mut();
        for layer in &mut comp.layers {
            if !layer.locked && !layer.motion_blur {
                layer.motion_blur = true;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }
}
