use super::*;
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::timeline::{Expression, Layer, LayerType};

impl KagariStudio {
    /// Create a new Null at the centroid of the selected layers and parent them to it.
    pub(crate) fn create_null_parent_for_selected_layers(&mut self) -> bool {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return false;
        }
        let frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let mut sum_x = 0.0f32;
        let mut sum_y = 0.0f32;
        let mut count = 0usize;
        let mut top_idx = comp.layers.len();
        for (idx, layer) in comp.layers.iter().enumerate() {
            if target_ids.contains(&layer.id) && !layer.locked {
                let pos = layer.transform.position.evaluate(frame);
                sum_x += pos[0];
                sum_y += pos[1];
                count += 1;
                top_idx = top_idx.min(idx);
            }
        }
        if count == 0 {
            return false;
        }
        let centroid = [sum_x / count as f32, sum_y / count as f32];
        let null_id = format!(
            "ameui_null_parent_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        );
        let mut null_layer = Layer::new(
            null_id.clone(),
            "Null Parent".to_owned(),
            LayerType::Null,
            comp.duration_frames,
        );
        null_layer.transform.position = Animatable::new_constant(centroid);
        for layer in &mut comp.layers {
            if target_ids.contains(&layer.id) && !layer.locked {
                layer.parent_id = Some(null_id.clone());
            }
        }
        comp.layers
            .insert(top_idx.min(comp.layers.len()), null_layer);
        self.select_layer_for_editing(Some(null_id.clone()));
        self.align_selected_layer_ids = [null_id].into_iter().collect();
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Reset Anchor Point to `[0, 0]` as a constant on the selected unlocked layer.
    pub(crate) fn reset_selected_layer_anchor_point(&mut self) -> bool {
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
        layer.transform.anchor_point = Animatable::new_constant([0.0, 0.0]);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Reset Position to comp center as a constant (clearing position keyframes) on selected unlocked layer.
    pub(crate) fn reset_selected_layer_position(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let center = [comp.width as f32 * 0.5, comp.height as f32 * 0.5];
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        layer.transform.position = Animatable::new_constant(center);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Copy all effects from the selected layer into the studio effect clipboard.
    pub(crate) fn copy_selected_layer_effects(&mut self) -> usize {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return 0;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
        else {
            return 0;
        };
        if layer.effects.is_empty() {
            return 0;
        }
        self.copied_layer_effects = layer.effects.clone();
        self.copied_layer_effects.len()
    }

    /// Paste copied effects onto all selected unlocked layers (preserving existing effects).
    pub(crate) fn paste_layer_effects(&mut self) -> usize {
        if self.copied_layer_effects.is_empty() {
            return 0;
        }
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return 0;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let clones = self.copied_layer_effects.clone();
        let comp = self.project_model.active_composition_mut();
        let mut pasted_layers = 0usize;
        for (li, layer) in comp.layers.iter_mut().enumerate() {
            if !target_ids.contains(&layer.id) || layer.locked {
                continue;
            }
            for (ei, eff) in clones.iter().enumerate() {
                let mut copy = eff.clone();
                copy.id = format!("fx_paste_{stamp}_{li}_{ei}");
                layer.effects.push(copy);
            }
            pasted_layers += 1;
        }
        if pasted_layers > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.request_ui_redraw();
        }
        pasted_layers
    }

    /// Select all keyframes at or before (`before == true`) or at/after (`before == false`) playhead.
    pub(crate) fn select_keyframes_relative_to_playhead(&mut self, before: bool) -> usize {
        let cur = self.current_frame;
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let active_only = self.selected_layer_id.is_some();
        let (start, end) = if before {
            (0, cur)
        } else {
            (cur, duration.max(cur))
        };
        self.select_keyframes_in_frame_range(start, end, active_only)
    }

    /// Copy all masks from the selected layer into the studio mask clipboard.
    pub(crate) fn copy_selected_layer_masks(&mut self) -> usize {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return 0;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
        else {
            return 0;
        };
        if layer.masks.is_empty() {
            return 0;
        }
        self.copied_layer_masks = layer.masks.clone();
        self.copied_layer_masks.len()
    }

    /// Paste copied masks onto all selected unlocked layers (preserving existing masks).
    pub(crate) fn paste_layer_masks(&mut self) -> usize {
        if self.copied_layer_masks.is_empty() {
            return 0;
        }
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return 0;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let clones = self.copied_layer_masks.clone();
        let comp = self.project_model.active_composition_mut();
        let mut pasted_layers = 0usize;
        for (li, layer) in comp.layers.iter_mut().enumerate() {
            if !target_ids.contains(&layer.id) || layer.locked {
                continue;
            }
            for (mi, mask) in clones.iter().enumerate() {
                let mut copy = mask.clone();
                copy.id = format!("mask_paste_{stamp}_{li}_{mi}");
                layer.masks.push(copy);
            }
            pasted_layers += 1;
        }
        if pasted_layers > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.request_ui_redraw();
        }
        pasted_layers
    }

    /// Toggle `solo` on the selected layer.
    pub(crate) fn toggle_selected_layer_solo(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter_mut().find(|l| l.id == layer_id) else {
            return false;
        };
        layer.solo = !layer.solo;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Toggle `visible` on all selected layers.
    pub(crate) fn toggle_selected_layer_visible(&mut self) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if target_ids.contains(&layer.id) {
                layer.visible = !layer.visible;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Toggle `locked` on the selected layer.
    pub(crate) fn toggle_selected_layer_locked(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter_mut().find(|l| l.id == layer_id) else {
            return false;
        };
        let locked = !layer.locked;
        let name = layer.name.clone();
        layer.locked = locked;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        if locked {
            self.coach_action("レイヤーをロックしました: {layer_name}", &[&name]);
        } else {
            self.coach_action("レイヤーのロックを解除しました: {layer_name}", &[&name]);
        }
        true
    }

    /// Unmute all layers in the active composition.
    pub(crate) fn unmute_all_layers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if layer.audio_muted {
                layer.audio_muted = false;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Clear the shy flag on all layers in the active composition.
    pub(crate) fn unshy_all_layers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if layer.is_shy {
                layer.is_shy = false;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Toggle the composition-wide "Hide Shy Layers" timeline switch.
    pub(crate) fn toggle_comp_shy_switch(&mut self) -> bool {
        self.hide_shy_layers = !self.hide_shy_layers;
        self.sync_bindings_logged();
        self.request_ui_redraw();
        self.hide_shy_layers
    }

    /// Enable 3D on all currently selected unlocked layers.
    pub(crate) fn enable_3d_selected_layers(&mut self) -> usize {
        let mut target_ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            target_ids.insert(id.clone());
        }
        if target_ids.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked && target_ids.contains(&layer.id) && !layer.is_3d {
                layer.is_3d = true;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Recursively select all descendant layers (`parent_id` chain) of the selected layer.
    pub(crate) fn select_descendant_layers(&mut self) -> usize {
        let Some(root_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let comp = self.project_model.active_composition();
        let mut group: std::collections::HashSet<String> = [root_id.clone()].into_iter().collect();
        loop {
            let mut added = false;
            for layer in &comp.layers {
                if !group.contains(&layer.id)
                    && layer
                        .parent_id
                        .as_deref()
                        .is_some_and(|pid| group.contains(pid))
                {
                    group.insert(layer.id.clone());
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        group.remove(&root_id);
        if group.is_empty() {
            return 0;
        }
        let ordered: Vec<String> = comp
            .layers
            .iter()
            .filter(|l| group.contains(&l.id))
            .map(|l| l.id.clone())
            .collect();
        let count = ordered.len();
        self.select_layer_for_editing(ordered.first().cloned());
        self.align_selected_layer_ids = ordered.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }
}

#[path = "motion_assistants_part2.rs"]
mod motion_assistants_part2;
