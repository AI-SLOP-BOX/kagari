use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

#[derive(Clone, Debug)]
pub(crate) struct CopiedLayerTransform {
    pub(crate) anchor: [f32; 2],
    pub(crate) position: [f32; 2],
    pub(crate) scale: [f32; 2],
    pub(crate) rotation: f32,
    pub(crate) opacity: f32,
}

impl KagariStudio {
    /// Reverse stacking order of selected layers (or all layers if < 2 selected).
    pub(crate) fn reverse_layer_order(&mut self) -> bool {
        let selected_set = self.align_selected_layer_ids.clone();
        let comp = self.project_model.active_composition_mut();
        if selected_set.len() >= 2 {
            let indices: Vec<usize> = comp
                .layers
                .iter()
                .enumerate()
                .filter(|(_, l)| selected_set.contains(&l.id))
                .map(|(i, _)| i)
                .collect();
            if indices.len() < 2 {
                return false;
            }
            let half = indices.len() / 2;
            for k in 0..half {
                comp.layers.swap(indices[k], indices[indices.len() - 1 - k]);
            }
        } else if comp.layers.len() >= 2 {
            comp.layers.reverse();
        } else {
            return false;
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Deselect all layers and keyframes (AE F2).
    pub(crate) fn deselect_all_layers(&mut self) {
        self.select_layer_for_editing(None);
        self.clear_editor_selection();
        self.sync_selected_layer_controls();
    }

    /// Nudge selected layer (keeping duration & shifting keyframes) by `delta` frames.
    pub(crate) fn nudge_selected_layer(&mut self, delta: i32) -> bool {
        if delta == 0 {
            return false;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
        let max_in = duration.saturating_sub(len);
        let next_in =
            (i64::from(layer.in_frame) + i64::from(delta)).clamp(0, i64::from(max_in)) as u32;
        let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
        if layer.move_timeline_range(next_in, next_out) {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            true
        } else {
            false
        }
    }

    /// Duplicate the selected layer and align the new copy's in_frame to the playhead.
    pub(crate) fn duplicate_selected_layer_at_playhead(&mut self) -> bool {
        let prev_id = self.selected_layer_id.clone();
        self.duplicate_selected_layer();
        if self.selected_layer_id != prev_id && self.selected_layer_id.is_some() {
            self.slide_layer_to_playhead(false);
            true
        } else {
            false
        }
    }

    /// Move layer selection up (`-1`) or down (`+1`) in the composition stack (`Cmd/Ctrl+Up/Down`).
    pub(crate) fn step_selected_layer(&mut self, delta: isize) -> bool {
        let comp = self.project_model.active_composition();
        if comp.layers.is_empty() {
            return false;
        }
        let next_idx = match self
            .selected_layer_id
            .as_deref()
            .and_then(|id| comp.layers.iter().position(|l| l.id == id))
        {
            Some(cur) => (cur as isize + delta).clamp(0, comp.layers.len() as isize - 1) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    comp.layers.len() - 1
                }
            }
        };
        let next_id = comp.layers[next_idx].id.clone();
        self.select_layer_for_editing(Some(next_id.clone()));
        self.align_selected_layer_ids.clear();
        self.align_selected_layer_ids.insert(next_id);
        self.sync_selected_layer_controls();
        true
    }

    /// Select every layer sharing the selected layer's label color (AE Select Label Group).
    pub(crate) fn select_label_group(&mut self) -> usize {
        let Some(selected_id) = self.selected_layer_id.as_deref() else {
            return 0;
        };
        let comp = self.project_model.active_composition();
        let Some(target_label) = comp
            .layers
            .iter()
            .find(|l| l.id == selected_id)
            .map(|l| l.label)
        else {
            return 0;
        };
        let matching: Vec<String> = comp
            .layers
            .iter()
            .filter(|l| l.label == target_label)
            .map(|l| l.id.clone())
            .collect();
        let count = matching.len();
        self.align_selected_layer_ids = matching.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    /// Flip selected layer horizontally (axis 0) or vertically (axis 1) by negating scale.
    pub(crate) fn flip_selected_layer(&mut self, axis: usize) -> bool {
        if axis > 1 {
            return false;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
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
        match &mut layer.transform.scale {
            kagari_vfx::core::property::Animatable::Constant(val) => {
                val[axis] = -val[axis];
            }
            kagari_vfx::core::property::Animatable::Animated(kfs) => {
                for kf in kfs.iter_mut() {
                    kf.value[axis] = -kf.value[axis];
                }
            }
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Lock every layer except the currently selected layer(s).
    pub(crate) fn lock_other_layers(&mut self) -> usize {
        let mut keep: std::collections::HashSet<String> = self.align_selected_layer_ids.clone();
        if let Some(id) = &self.selected_layer_id {
            keep.insert(id.clone());
        }
        if keep.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut locked = 0usize;
        for layer in &mut comp.layers {
            if !keep.contains(&layer.id) && !layer.locked {
                layer.locked = true;
                locked += 1;
            }
        }
        if locked > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        locked
    }

    /// Bake the active graph channel's expression into keyframes across `[in_frame..out_frame)` (AE Convert Expression to Keyframes).
    pub(crate) fn bake_channel_expression_to_keyframes(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let channel = self.graph_channel;
        let fps = self.project_fps.max(1);
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let start = layer.in_frame;
        let end = layer.out_frame.max(start.saturating_add(1));
        let span = (end - start).min(600);
        let baked = match channel {
            GraphChannel::PositionX | GraphChannel::PositionY
                if layer.transform.position_expression.is_some() =>
            {
                let kfs: Vec<Keyframe<[f32; 2]>> = (0..span)
                    .map(|d| {
                        let f = start + d;
                        Keyframe::new(
                            f,
                            layer.transform.eval_position(f, fps),
                            InterpolationType::Linear,
                        )
                    })
                    .collect();
                layer.transform.position = Animatable::new_animated(kfs);
                layer.transform.position_expression = None;
                true
            }
            GraphChannel::ScaleX | GraphChannel::ScaleY
                if layer.transform.scale_expression.is_some() =>
            {
                let kfs: Vec<Keyframe<[f32; 2]>> = (0..span)
                    .map(|d| {
                        let f = start + d;
                        Keyframe::new(
                            f,
                            layer.transform.eval_scale(f, fps),
                            InterpolationType::Linear,
                        )
                    })
                    .collect();
                layer.transform.scale = Animatable::new_animated(kfs);
                layer.transform.scale_expression = None;
                true
            }
            GraphChannel::Rotation if layer.transform.rotation_expression.is_some() => {
                let kfs: Vec<Keyframe<f32>> = (0..span)
                    .map(|d| {
                        let f = start + d;
                        Keyframe::new(
                            f,
                            layer.transform.eval_rotation(f, fps),
                            InterpolationType::Linear,
                        )
                    })
                    .collect();
                layer.transform.rotation = Animatable::new_animated(kfs);
                layer.transform.rotation_expression = None;
                true
            }
            GraphChannel::Opacity if layer.transform.opacity_expression.is_some() => {
                let kfs: Vec<Keyframe<f32>> = (0..span)
                    .map(|d| {
                        let f = start + d;
                        Keyframe::new(
                            f,
                            layer.transform.eval_opacity(f, fps),
                            InterpolationType::Linear,
                        )
                    })
                    .collect();
                layer.transform.opacity = Animatable::new_animated(kfs);
                layer.transform.opacity_expression = None;
                true
            }
            _ => false,
        };
        if baked {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        baked
    }

    /// Stagger selected layers (or all unlocked layers if < 2 selected) by `step_frames` each.
    pub(crate) fn stagger_layers(&mut self, step_frames: u32) -> bool {
        let selected_set = &self.align_selected_layer_ids;
        let use_selected = selected_set.len() >= 2;
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let indices: Vec<usize> = comp
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.locked && (!use_selected || selected_set.contains(&l.id)))
            .map(|(i, _)| i)
            .collect();
        if indices.len() < 2 {
            return false;
        }
        let base_in = comp.layers[indices[0]].in_frame;
        let mut changed = false;
        for (offset_idx, idx) in indices.into_iter().enumerate() {
            let layer = &mut comp.layers[idx];
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let next_in = base_in
                .saturating_add(step_frames.saturating_mul(offset_idx as u32))
                .min(duration.saturating_sub(1));
            let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
            if layer.move_timeline_range(next_in, next_out) {
                changed = true;
            }
        }
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        changed
    }

    /// Copy the selected layer's transform values at the current frame.
    pub(crate) fn copy_layer_transform(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let frame = self.current_frame;
        let fps = self.project_fps.max(1);
        let comp = self.project_model.active_composition();
        let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id) else {
            return false;
        };
        self.copied_layer_transform = Some(CopiedLayerTransform {
            anchor: layer.transform.anchor_point.evaluate(frame),
            position: layer.transform.eval_position(frame, fps),
            scale: layer.transform.eval_scale(frame, fps),
            rotation: layer.transform.eval_rotation(frame, fps),
            opacity: layer.transform.eval_opacity(frame, fps),
        });
        true
    }

    /// Paste copied transform values onto the selected layer at the current frame.
    pub(crate) fn paste_layer_transform(&mut self) -> bool {
        let (Some(layer_id), Some(copied)) = (
            self.selected_layer_id.clone(),
            self.copied_layer_transform.clone(),
        ) else {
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
        set_vec2_at(&mut layer.transform.anchor_point, frame, copied.anchor);
        set_vec2_at(&mut layer.transform.position, frame, copied.position);
        set_vec2_at(&mut layer.transform.scale, frame, copied.scale);
        set_scalar_at(&mut layer.transform.rotation, frame, copied.rotation);
        set_scalar_at(&mut layer.transform.opacity, frame, copied.opacity);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Remove all effects from the selected layer.
    pub(crate) fn clear_selected_layer_effects(&mut self) -> bool {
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
        if layer.effects.is_empty() {
            return false;
        }
        let count = layer.effects.len();
        layer.effects.clear();
        self.selected_effect_id = None;
        self.mark_project_changed();
        self.name_last_history_action("FX を全削除");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "レイヤーのエフェクトを{}件削除しました",
            &[&count.to_string()],
        ));
        self.sync_selected_layer_controls();
        true
    }
}

fn set_scalar_at(prop: &mut Animatable<f32>, frame: u32, value: f32) {
    match prop {
        Animatable::Constant(cur) => *cur = value,
        Animatable::Animated(kfs) => {
            if let Some(kf) = kfs.iter_mut().find(|k| k.frame == frame) {
                kf.value = value;
            } else {
                kfs.push(Keyframe::new(frame, value, InterpolationType::Linear));
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }
}

fn set_vec2_at(prop: &mut Animatable<[f32; 2]>, frame: u32, value: [f32; 2]) {
    match prop {
        Animatable::Constant(cur) => *cur = value,
        Animatable::Animated(kfs) => {
            if let Some(kf) = kfs.iter_mut().find(|k| k.frame == frame) {
                kf.value = value;
            } else {
                kfs.push(Keyframe::new(frame, value, InterpolationType::Linear));
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }
}

#[path = "assistants_part2.rs"]
mod assistants_part2;
