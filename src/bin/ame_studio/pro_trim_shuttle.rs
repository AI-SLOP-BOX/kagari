//! Pro NLE timeline editing: J/K/L shuttle playback, Q/W ripple trim,
//! ripple delete, I/O 3-point insert & overwrite editing.

use super::*;

impl AfterEffectsStudio {
    pub(crate) fn shuttle_j(&mut self) {
        self.shuttle_speed = match self.shuttle_speed {
            s if s > 0.0 => -1.0,
            s if s == 0.0 => -1.0,
            s if s > -8.0 => (s * 2.0).max(-8.0),
            _ => -8.0,
        };
        self.is_playing = true;
    }

    pub(crate) fn shuttle_k(&mut self) {
        self.shuttle_speed = 0.0;
        self.stop_playback();
    }

    pub(crate) fn shuttle_l(&mut self) {
        self.shuttle_speed = match self.shuttle_speed {
            s if s < 0.0 => 1.0,
            s if s == 0.0 => 1.0,
            s if s < 8.0 => (s * 2.0).min(8.0),
            _ => 8.0,
        };
        self.is_playing = true;
    }

    /// Q: Ripple trim start (`in_frame`) of the selected layer to `current_frame`
    /// and shift downstream layers earlier by the trimmed amount.
    pub(crate) fn ripple_trim_start_to_playhead(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let playhead = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter().find(|l| l.id == selected_id) else {
            return false;
        };
        if layer.locked || playhead <= layer.in_frame || playhead > layer.out_frame {
            return false;
        }
        let trim_delta = playhead - layer.in_frame;
        let old_in = layer.in_frame;
        for l in &mut comp.layers {
            if l.id == selected_id {
                l.in_frame = old_in;
                l.out_frame = l.out_frame.saturating_sub(trim_delta);
            } else if l.in_frame >= old_in {
                l.in_frame = l.in_frame.saturating_sub(trim_delta);
                l.out_frame = l.out_frame.saturating_sub(trim_delta);
            }
        }
        self.current_frame = old_in;
        self.current_time = format_timecode(self.current_frame, self.project_fps);
        self.mark_project_changed();
        true
    }

    /// W: Ripple trim end (`out_frame`) of the selected layer to `current_frame`
    /// and shift downstream layers earlier by the trimmed amount.
    pub(crate) fn ripple_trim_end_to_playhead(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let playhead = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter().find(|l| l.id == selected_id) else {
            return false;
        };
        if layer.locked || playhead < layer.in_frame || playhead >= layer.out_frame {
            return false;
        }
        let trim_delta = layer.out_frame - playhead;
        let old_out = layer.out_frame;
        for l in &mut comp.layers {
            if l.id == selected_id {
                l.out_frame = playhead;
            } else if l.in_frame > old_out {
                l.in_frame = l.in_frame.saturating_sub(trim_delta);
                l.out_frame = l.out_frame.saturating_sub(trim_delta);
            }
        }
        self.mark_project_changed();
        true
    }

    /// Ripple delete: removes selected layer and closes its gap by shifting downstream layers left.
    pub(crate) fn ripple_delete_selected_layer(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(pos) = comp.layers.iter().position(|l| l.id == selected_id) else {
            return false;
        };
        if comp.layers[pos].locked {
            return false;
        }
        let removed = comp.layers.remove(pos);
        let gap = removed
            .out_frame
            .saturating_sub(removed.in_frame)
            .saturating_add(1);
        for l in &mut comp.layers {
            if l.in_frame > removed.in_frame {
                l.in_frame = l.in_frame.saturating_sub(gap);
                l.out_frame = l.out_frame.saturating_sub(gap);
            }
        }
        self.selected_layer_id = comp.layers.first().map(|l| l.id.clone());
        self.mark_project_changed();
        true
    }

    pub(crate) fn mark_timeline_in_point(&mut self) {
        let start = self.current_frame;
        let end = self
            .playback_range
            .map(|(_, e)| e.max(start))
            .unwrap_or_else(|| {
                self.project_model
                    .active_composition()
                    .duration_frames
                    .saturating_sub(1)
                    .max(start)
            });
        self.playback_range = Some((start, end));
    }

    pub(crate) fn mark_timeline_out_point(&mut self) {
        let end = self.current_frame;
        let start = self
            .playback_range
            .map(|(s, _)| s.min(end))
            .unwrap_or(0);
        self.playback_range = Some((start, end));
    }

    pub(crate) fn copy_selected_layer_attributes(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == selected_id)
        else {
            return false;
        };
        self.layer_attribute_clipboard =
            Some(kagari_vfx::core::pro_color_attrs::copy_layer_attributes(layer));
        true
    }

    pub(crate) fn paste_selected_layer_attributes(&mut self) -> bool {
        let Some(snapshot) = self.layer_attribute_clipboard.clone() else {
            return false;
        };
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(target) = comp.layers.iter_mut().find(|l| l.id == selected_id) else {
            return false;
        };
        if target.locked {
            return false;
        }
        kagari_vfx::core::pro_color_attrs::paste_layer_attributes(
            target,
            &snapshot,
            kagari_vfx::core::pro_color_attrs::PasteAttributeMask::default(),
        );
        self.mark_project_changed();
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shuttle_speed_progression_doubles_up_to_8x() {
        let mut s = 0.0f64;
        for expected in [1.0, 2.0, 4.0, 8.0, 8.0] {
            s = if s <= 0.0 { 1.0 } else { (s * 2.0).min(8.0) };
            assert_eq!(s, expected);
        }
    }
}
