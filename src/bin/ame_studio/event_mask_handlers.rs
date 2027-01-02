use super::*;

impl KagariStudio {
    /// Row actions carry the clicked row's mask id; make it the selection
    /// (when it exists on the selected layer) so follow-up actions that
    /// operate on `selected_mask_id` cannot hit a stale mask.
    fn sync_selected_mask_to_row(&mut self, mask_id: &str) {
        let exists = self
            .selected_layer_id
            .as_deref()
            .and_then(|layer_id| {
                self.project_model
                    .active_composition()
                    .layers
                    .iter()
                    .find(|layer| layer.id == layer_id)
            })
            .is_some_and(|layer| layer.masks.iter().any(|mask| mask.id == mask_id));
        if exists {
            self.selected_mask_id = Some(mask_id.to_owned());
        }
    }

    pub(crate) fn handle_mask_action(
        &mut self,
        action_name: &str,
        action_value: Option<ActionValue>,
        selected_row_id: Option<String>,
    ) -> bool {
        match (action_name, action_value) {
            ("add_rect_mask", _) => {
                self.add_mask_shape(false);
                true
            }
            ("add_ellipse_mask", _) => {
                self.add_mask_shape(true);
                true
            }
            ("auto_trace_mask", _) => {
                self.auto_trace_selected_layer_mask();
                true
            }
            ("content_aware_fill_mask", _) => {
                self.content_aware_fill_selected_layer();
                true
            }
            ("mask_auto_trace_threshold_changed", Some(ActionValue::Number(value))) => {
                if value.is_finite() {
                    self.mask_auto_trace_threshold = value.clamp(0.05, 0.95);
                }
                true
            }
            ("select_mask_caf_mode", Some(ActionValue::Text(mode))) => {
                if matches!(mode.as_str(), "オブジェクト" | "表面" | "エッジブレンド")
                {
                    self.mask_caf_mode = mode;
                }
                true
            }
            ("select_mask", _) => {
                if let Some(id) = selected_row_id {
                    self.selected_mask_id = Some(id);
                };
                true
            }
            ("toggle_mask_enabled", _) => {
                if let Some(mask_id) = selected_row_id.as_deref() {
                    self.sync_selected_mask_to_row(mask_id);
                }
                if let (Some(layer_id), Some(mask_id)) = (
                    self.selected_layer_id.as_deref(),
                    selected_row_id.as_deref(),
                ) {
                    if let Some(mask) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                        .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == mask_id))
                    {
                        mask.enabled = !mask.enabled;
                        self.mark_project_changed();
                    }
                };
                true
            }
            ("cycle_mask_mode", _) => {
                if let Some(mask_id) = selected_row_id.as_deref() {
                    self.sync_selected_mask_to_row(mask_id);
                }
                if let (Some(layer_id), Some(mask_id)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_mask_id.as_deref(),
                ) {
                    if let Some(mask) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                        .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == mask_id))
                    {
                        use kagari_vfx::core::mask::MaskMode;
                        const MODES: [MaskMode; 7] = [
                            MaskMode::Add,
                            MaskMode::Subtract,
                            MaskMode::Intersect,
                            MaskMode::Lighten,
                            MaskMode::Darken,
                            MaskMode::Difference,
                            MaskMode::None,
                        ];
                        let index = MODES
                            .iter()
                            .position(|mode| *mode == mask.mode)
                            .unwrap_or(0);
                        mask.mode = MODES[(index + 1) % MODES.len()];
                        self.mark_project_changed();
                    }
                };
                true
            }
            ("select_mask_mode", Some(ActionValue::Text(label))) => {
                if let Some(mask_id) = selected_row_id.as_deref() {
                    self.sync_selected_mask_to_row(mask_id);
                }
                if let (Some(layer_id), Some(mask_id)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_mask_id.as_deref(),
                ) {
                    use kagari_vfx::core::mask::MaskMode;
                    let next = match label.as_str() {
                        "加算" => Some(MaskMode::Add),
                        "減算" => Some(MaskMode::Subtract),
                        "交差" => Some(MaskMode::Intersect),
                        "明るく" => Some(MaskMode::Lighten),
                        "暗く" => Some(MaskMode::Darken),
                        "差分" => Some(MaskMode::Difference),
                        "なし" => Some(MaskMode::None),
                        _ => None,
                    };
                    if let Some(next) = next {
                        if let Some(mask) = self
                            .project_model
                            .active_composition_mut()
                            .layers
                            .iter_mut()
                            .find(|layer| layer.id == layer_id && !layer.locked)
                            .and_then(|layer| {
                                layer.masks.iter_mut().find(|mask| mask.id == mask_id)
                            })
                        {
                            if mask.mode != next {
                                mask.mode = next;
                                self.mark_project_changed();
                            }
                        }
                    }
                };
                true
            }
            ("toggle_mask_inverted", _) => {
                if let Some(mask_id) = selected_row_id.as_deref() {
                    self.sync_selected_mask_to_row(mask_id);
                }
                if let (Some(layer_id), Some(mask_id)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_mask_id.as_deref(),
                ) {
                    if let Some(mask) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                        .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == mask_id))
                    {
                        mask.inverted = !mask.inverted;
                        self.mark_project_changed();
                    }
                };
                true
            }
            ("remove_mask", _) => {
                if let (Some(layer_id), Some(mask_id)) = (
                    self.selected_layer_id.as_deref(),
                    selected_row_id.as_deref(),
                ) {
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        let before = layer.masks.len();
                        let removed_selected = self.selected_mask_id.as_deref() == Some(mask_id);
                        layer.masks.retain(|mask| mask.id != mask_id);
                        if layer.masks.len() != before {
                            // Only reselect when the removed mask was the
                            // selected one (or the selection no longer
                            // exists); deleting another row must not jump
                            // the selection to the first mask.
                            let selection_alive = self
                                .selected_mask_id
                                .as_deref()
                                .is_some_and(|id| layer.masks.iter().any(|m| m.id == id));
                            if removed_selected || !selection_alive {
                                self.selected_mask_id =
                                    layer.masks.first().map(|mask| mask.id.clone());
                            }
                            self.mark_project_changed();
                        }
                    }
                };
                true
            }
            ("mask_name_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("mask_name_changed", "マスク名を変更");
                if let Some(mask_id) = selected_row_id.as_deref() {
                    self.sync_selected_mask_to_row(mask_id);
                }
                if let (Some(layer_id), Some(mask_id)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_mask_id.as_deref(),
                ) {
                    if let Some(mask) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                        .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == mask_id))
                    {
                        if mask.name != value {
                            mask.name = value;
                            self.mark_project_changed();
                        }
                    }
                };
                true
            }
            ("mask_feather_changed", Some(ActionValue::Number(value))) => {
                self.update_selected_mask_value(&value.to_string(), MaskValueChannel::Feather);
                true
            }
            ("mask_feather_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("mask_feather_changed", "マスク値を変更");
                self.update_selected_mask_value(&value, MaskValueChannel::Feather);
                true
            }
            ("mask_opacity_changed", Some(ActionValue::Number(value))) => {
                self.update_selected_mask_value(&value.to_string(), MaskValueChannel::Opacity);
                true
            }
            ("mask_opacity_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("mask_opacity_changed", "マスク値を変更");
                self.update_selected_mask_value(&value, MaskValueChannel::Opacity);
                true
            }
            ("mask_expansion_changed", Some(ActionValue::Number(value))) => {
                self.update_selected_mask_value(&value.to_string(), MaskValueChannel::Expansion);
                true
            }
            ("mask_expansion_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("mask_expansion_changed", "マスク値を変更");
                self.update_selected_mask_value(&value, MaskValueChannel::Expansion);
                true
            }
            ("mask_path_keyframe", _) => {
                self.add_selected_mask_keyframe("path");
                true
            }
            ("mask_feather_keyframe", _) => {
                self.add_selected_mask_keyframe("feather");
                true
            }
            ("mask_opacity_keyframe", _) => {
                self.add_selected_mask_keyframe("opacity");
                true
            }
            ("mask_expansion_keyframe", _) => {
                self.add_selected_mask_keyframe("expansion");
                true
            }
            _ => false,
        }
    }
}
