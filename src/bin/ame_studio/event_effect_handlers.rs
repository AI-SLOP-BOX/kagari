use super::*;

impl KagariStudio {
    pub(crate) fn handle_effect_action(
        &mut self,
        action_name: &str,
        action_value: Option<ActionValue>,
        selected_row_id: Option<String>,
    ) -> bool {
        match (action_name, action_value) {
            ("effect_browser_toggle", _) => {
                self.effect_browser_expanded = !self.effect_browser_expanded;
                true
            }
            ("effect_browser_open", _) => {
                self.effect_browser_expanded = true;
                self.effect_category = "all";
                self.effect_search.clear();
                self.effect_catalog_expanded = false;
                true
            }
            ("effect_search_changed", Some(ActionValue::Text(value))) => {
                self.effect_search = value;
                self.effect_catalog_expanded = false;
                true
            }
            ("effect_search_clear", _) => {
                self.effect_search.clear();
                self.effect_catalog_expanded = false;
                true
            }
            ("effect_parameter_search_changed", Some(ActionValue::Text(value))) => {
                self.effect_parameter_search = value;
                let _ = self.sync_effect_bindings();
                true
            }
            ("effect_parameter_search_clear", _) => {
                self.effect_parameter_search.clear();
                let _ = self.sync_effect_bindings();
                true
            }
            ("effect_parameter_animated_filter_toggle", _) => {
                self.effect_parameter_animated_only = !self.effect_parameter_animated_only;
                let _ = self.sync_effect_bindings();
                true
            }
            ("effect_parameter_modified_filter_toggle", _) => {
                self.effect_parameter_modified_only = !self.effect_parameter_modified_only;
                let _ = self.sync_effect_bindings();
                true
            }
            ("effect_parameter_filters_clear", _) => {
                self.effect_parameter_search.clear();
                self.effect_parameter_animated_only = false;
                self.effect_parameter_modified_only = false;
                let _ = self.sync_effect_bindings();
                true
            }
            ("effect_name_changed", Some(ActionValue::Text(value))) => {
                self.begin_text_edit("effect_name_changed", "エフェクト名を変更");
                let name = value.trim().chars().take(128).collect::<String>();
                if !name.is_empty() {
                    if let (Some(layer_id), Some(effect_id)) = (
                        self.selected_layer_id.clone(),
                        self.selected_effect_id.clone(),
                    ) {
                        if let Some(effect) = self
                            .project_model
                            .active_composition_mut()
                            .layers
                            .iter_mut()
                            .find(|layer| layer.id == layer_id && !layer.locked)
                            .and_then(|layer| {
                                layer.effects.iter_mut().find(|effect| effect.id == effect_id)
                            })
                        {
                            if effect.name != name {
                                effect.name = name;
                                self.mark_project_changed();
                            }
                        }
                    }
                }
                true
            }
            ("effect_favorite_toggle", _) => {
                if let Some(effect_id) = selected_row_id.as_deref() {
                    if self
                        .favorite_effect_ids
                        .iter()
                        .any(|favorite| favorite == effect_id)
                    {
                        self.favorite_effect_ids
                            .retain(|favorite| favorite != effect_id);
                    } else if !effect_id.is_empty() && effect_id.len() <= 64 {
                        self.favorite_effect_ids.push(effect_id.to_owned());
                    }
                    if let Err(error) = write_preference(
                        "favorite_effects",
                        serde_json::json!(&self.favorite_effect_ids),
                    ) {
                        log::warn!("Could not save favorite effects: {error}");
                    }
                }
                true
            }
            ("effect_catalog_toggle_expand", _) => {
                self.effect_catalog_expanded = !self.effect_catalog_expanded;
                true
            }
            ("animation_preset_search_changed", Some(ActionValue::Text(value))) => {
                self.animation_preset_search = value;
                true
            }
            ("animation_preset_search_clear", _) => {
                self.animation_preset_search.clear();
                true
            }
            ("apply_animation_preset", _) => {
                if let Some(preset_id) = selected_row_id.as_deref() {
                    self.apply_animation_preset(preset_id);
                };
                true
            }
            ("add_effect_catalog", _) => {
                if let Some(effect_id) = selected_row_id.as_deref() {
                    let previous_effect = self.selected_effect_id.clone();
                    self.add_effect(effect_id);
                    if self.selected_effect_id != previous_effect {
                        self.effect_search.clear();
                        self.effect_catalog_expanded = false;
                        self.effect_browser_expanded = false;
                    }
                };
                true
            }
            ("add_gaussian_blur", _) => {
                self.add_effect("blur");
                true
            }
            ("add_color_tint", _) => {
                self.add_effect("tint");
                true
            }
            ("add_drop_shadow", _) => {
                self.add_effect("shadow");
                true
            }
            ("add_glow", _) => {
                self.add_effect("glow");
                true
            }
            ("add_vignette", _) => {
                self.add_effect("vignette");
                true
            }
            ("add_hue_saturation", _) => {
                self.add_effect("hue_saturation");
                true
            }
            ("add_levels", _) => {
                self.add_effect("levels");
                true
            }
            ("add_motion_blur", _) => {
                self.add_effect("motion_blur");
                true
            }
            ("add_film_grain", _) => {
                self.add_effect("film_grain");
                true
            }
            ("add_posterize", _) => {
                self.add_effect("posterize");
                true
            }
            ("add_directional_blur", _) => {
                self.add_effect("directional_blur");
                true
            }
            ("add_radial_blur", _) => {
                self.add_effect("radial_blur");
                true
            }
            ("add_sharpen", _) => {
                self.add_effect("sharpen");
                true
            }
            ("add_chroma_key", _) => {
                self.add_effect("chroma_key");
                true
            }
            ("add_curves", _) => {
                self.add_effect("curves");
                true
            }
            ("add_chromatic_aberration", _) => {
                self.add_effect("chromatic_aberration");
                true
            }
            ("add_lens_correction", _) => {
                self.add_effect("lens_correction");
                true
            }
            ("add_fractal_noise", _) => {
                self.add_effect("fractal_noise");
                true
            }
            ("add_glitch_displacement", _) => {
                self.add_effect("glitch_displacement");
                true
            }
            ("add_glow_pro", _) => {
                self.add_effect("glow_pro");
                true
            }
            ("add_white_balance", _) => {
                self.add_effect("white_balance");
                true
            }
            ("add_turbulent_displace", _) => {
                self.add_effect("turbulent_displace");
                true
            }
            ("add_cc_lens", _) => {
                self.add_effect("cc_lens");
                true
            }
            ("add_vortex", _) => {
                self.add_effect("vortex");
                true
            }
            ("add_light_sweep", _) => {
                self.add_effect("light_sweep");
                true
            }
            ("add_luma_key_range", _) => {
                self.add_effect("luma_key_range");
                true
            }
            ("add_tritone", _) => {
                self.add_effect("tritone");
                true
            }
            ("add_displacement_map", _) => {
                self.add_effect("displacement_map");
                true
            }
            ("add_compound_blur", _) => {
                self.add_effect("compound_blur");
                true
            }
            ("add_crt_scanlines", _) => {
                self.add_effect("crt_scanlines");
                true
            }
            ("add_polar_coordinates", _) => {
                self.add_effect("polar_coordinates");
                true
            }
            ("add_wave_warp", _) => {
                self.add_effect("wave_warp");
                true
            }
            ("add_mosaic", _) => {
                self.add_effect("mosaic");
                true
            }
            ("add_emboss", _) => {
                self.add_effect("emboss");
                true
            }
            ("add_bevel_alpha", _) => {
                self.add_effect("bevel_alpha");
                true
            }
            ("add_median_filter", _) => {
                self.add_effect("median_filter");
                true
            }
            ("add_sobel_edges", _) => {
                self.add_effect("sobel_edges");
                true
            }
            ("add_corner_pin", _) => {
                self.add_effect("corner_pin");
                true
            }
            ("add_colorama", _) => {
                self.add_effect("colorama");
                true
            }
            ("select_effect", _) => {
                self.selected_effect_id = selected_row_id;
                true
            }
            ("toggle_effect", _) => {
                if let Some(effect_id) = selected_row_id.or_else(|| self.selected_effect_id.clone())
                {
                    let layer_id = self.selected_layer_id.clone();
                    let toggled = layer_id
                        .as_deref()
                        .and_then(|layer_id| {
                            self.project_model
                                .active_composition_mut()
                                .layers
                                .iter_mut()
                                .find(|layer| layer.id == layer_id)
                        })
                        .and_then(|layer| {
                            layer
                                .effects
                                .iter_mut()
                                .find(|effect| effect.id == effect_id)
                        })
                        .map(|effect| {
                            effect.enabled = !effect.enabled;
                            (effect.name.clone(), effect.enabled)
                        });
                    if let Some((effect_name, enabled)) = toggled {
                        self.mark_project_changed();
                        self.name_last_history_action("FX 切り替え");
                        self.coach_text(&crate::ame_studio_rust_i18n::trf(
                            if enabled {
                                "エフェクトをオンにしました: {}"
                            } else {
                                "エフェクトをオフにしました: {}"
                            },
                            &[&effect_name],
                        ));
                    }
                };
                true
            }
            ("effect_row_drag_started", Some(ActionValue::Text(effect_id))) => {
                self.selected_effect_id = Some(effect_id);
                true
            }
            ("effect_catalog_drag_started", _) => true,
            ("effect_copied_to_layer", Some(ActionValue::Drop { payload, .. })) => {
                self.copy_effect_to_layer(&payload, selected_row_id.as_deref());
                true
            }
            ("effect_row_dropped", Some(ActionValue::Drop { payload, position })) => {
                if let Some(kind) = payload.strip_prefix("catalog:") {
                    self.insert_effect_catalog_at(kind, selected_row_id.as_deref(), position);
                } else {
                    self.reorder_effect_by_drop(&payload, selected_row_id.as_deref(), position);
                }
                true
            }
            ("move_effect_up", _) => {
                if let Some(effect_id) = selected_row_id.or(self.selected_effect_id.clone()) {
                    self.move_effect(&effect_id, -1);
                };
                true
            }
            ("move_effect_down", _) => {
                if let Some(effect_id) = selected_row_id.or(self.selected_effect_id.clone()) {
                    self.move_effect(&effect_id, 1);
                };
                true
            }
            ("remove_effect", _) => {
                if let (Some(layer_id), Some(effect_id)) = (
                    self.selected_layer_id.clone(),
                    selected_row_id.or(self.selected_effect_id.clone()),
                ) {
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        if let Some(index) = layer
                            .effects
                            .iter()
                            .position(|effect| effect.id == effect_id)
                        {
                            let removed_name = layer.effects[index].name.clone();
                            layer.effects.remove(index);
                            if self.selected_effect_id.as_deref() == Some(effect_id.as_str()) {
                                self.selected_effect_id = layer
                                    .effects
                                    .get(index.min(layer.effects.len().saturating_sub(1)))
                                    .map(|effect| effect.id.clone());
                            }
                            self.mark_project_changed();
                            self.name_last_history_action("FX を削除");
                            self.coach_text(&crate::ame_studio_rust_i18n::trf(
                                "エフェクトを削除しました: {}",
                                &[&removed_name],
                            ));
                        }
                    }
                };
                true
            }
            ("copy_selected_effect", _) => {
                if let (Some(layer_id), Some(effect_id)) = (
                    self.selected_layer_id.as_deref(),
                    self.selected_effect_id.as_deref(),
                ) {
                    if let Some(effect) = self
                        .project_model
                        .active_composition()
                        .layers
                        .iter()
                        .find(|layer| layer.id == layer_id)
                        .and_then(|layer| layer.effects.iter().find(|e| e.id == effect_id))
                    {
                        self.effect_clipboard = Some(effect.clone());
                        self.coach_text(&crate::ame_studio_rust_i18n::trf(
                            "エフェクトをコピーしました: {}",
                            &[&effect.name],
                        ));
                    }
                }
                true
            }
            ("paste_effect_to_layer", _) => {
                if let (Some(layer_id), Some(template)) = (
                    self.selected_layer_id.clone(),
                    self.effect_clipboard.clone(),
                ) {
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        let mut cloned = template;
                        let mut suffix = layer.effects.len() + 1;
                        let base_id = cloned.id.clone();
                        while layer.effects.iter().any(|e| e.id == cloned.id) {
                            cloned.id = format!("{base_id}-paste-{suffix}");
                            suffix += 1;
                        }
                        let new_id = cloned.id.clone();
                        let name = cloned.name.clone();
                        layer.effects.push(cloned);
                        self.selected_effect_id = Some(new_id);
                        self.mark_project_changed();
                        self.name_last_history_action("FX を貼り付け");
                        self.coach_text(&crate::ame_studio_rust_i18n::trf(
                            "エフェクトを貼り付けました: {}",
                            &[&name],
                        ));
                    }
                }
                true
            }
            ("duplicate_selected_effect", _) => {
                if let (Some(layer_id), Some(effect_id)) = (
                    self.selected_layer_id.clone(),
                    self.selected_effect_id.clone(),
                ) {
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|layer| layer.id == layer_id && !layer.locked)
                    {
                        if let Some(pos) = layer.effects.iter().position(|e| e.id == effect_id) {
                            let mut cloned = layer.effects[pos].clone();
                            let mut suffix = layer.effects.len() + 1;
                            let base_id = cloned.id.clone();
                            while layer.effects.iter().any(|e| e.id == cloned.id) {
                                cloned.id = format!("{base_id}-dup-{suffix}");
                                suffix += 1;
                            }
                            let new_id = cloned.id.clone();
                            let name = cloned.name.clone();
                            layer.effects.insert(pos + 1, cloned);
                            self.selected_effect_id = Some(new_id);
                            self.mark_project_changed();
                            self.name_last_history_action("FX を複製");
                            self.coach_text(&crate::ame_studio_rust_i18n::trf(
                                "エフェクトを複製しました: {}",
                                &[&name],
                            ));
                        }
                    }
                }
                true
            }
            ("effect_parameter_changed", Some(ActionValue::Text(value))) => {
                if let Some(parameter_id) = selected_row_id {
                    if self.update_selected_effect_parameter(&parameter_id, &value) {
                        self.coach_effect_parameter_edit(&parameter_id);
                    }
                };
                true
            }
            ("effect_parameter_slider_changed", Some(ActionValue::Number(norm))) => {
                if let Some(parameter_id) = selected_row_id {
                    let range = self
                        .selected_layer_id
                        .as_deref()
                        .and_then(|layer_id| {
                            self.project_model
                                .active_composition()
                                .layers
                                .iter()
                                .find(|layer| layer.id == layer_id)
                        })
                        .and_then(|layer| {
                            self.selected_effect_id.as_deref().and_then(|effect_id| {
                                layer.effects.iter().find(|effect| effect.id == effect_id)
                            })
                        })
                        .map(|effect| effect_parameter_range(&effect.effect_type, &parameter_id))
                        .unwrap_or((0.0, 100.0));
                    let actual = range.0 + (norm.clamp(0.0, 1.0) as f32) * (range.1 - range.0);
                    let label = self.effect_parameter_coach_label(&parameter_id);
                    self.begin_param_slider_edit(&crate::ame_studio_rust_i18n::trf("FX パラメータ: {}", &[&label]));
                    if self.update_selected_effect_parameter(&parameter_id, &format!("{actual:.3}")) {
                        let value = actual.to_string();
                        self.coach_text(&crate::ame_studio_rust_i18n::trf(
                            "エフェクトパラメータを変更: {} = {}",
                            &[&label, &value],
                        ));
                    }
                }
                true
            }
            ("effect_parameter_keyframe", _) => {
                if let Some(parameter_id) = selected_row_id.as_deref() {
                    self.keyframe_selected_effect_parameter(parameter_id);
                };
                true
            }
            ("effect_parameter_reset", _) => {
                if let Some(parameter_id) = selected_row_id.as_deref() {
                    self.reset_selected_effect_parameter(parameter_id);
                };
                true
            }
            ("effect_reset_defaults", _) => {
                self.reset_selected_effect_defaults();
                true
            }
            ("effect_color_changed", Some(ActionValue::Text(value))) => {
                if self.update_selected_effect_color(&value) {
                    self.name_last_history_action("FX カラー");
                }
                true
            }
            ("effect_color_parameter_changed", Some(ActionValue::Text(value))) => {
                if let Some(parameter_id) = selected_row_id.as_deref() {
                    if self.update_selected_effect_color_parameter(parameter_id, &value) {
                        self.name_last_history_action("FX カラー");
                    }
                }
                true
            }
            ("effect_color_picker_toggle", _) => {
                if let Some(parameter_id) = selected_row_id.as_deref() {
                    let is_open = matches!(
                        self.ui.binding("active_effect_color_picker"),
                        Some(Value::String(active_id)) if active_id == parameter_id
                    );
                    let next_id = if is_open {
                        String::new()
                    } else {
                        parameter_id.to_owned()
                    };
                    let _ = self
                        .ui
                        .set_binding("active_effect_color_picker", Value::String(next_id));
                }
                true
            }
            ("color_scope_parade", _) => {
                self.color_scope_mode = ColorScopeMode::Parade;
                true
            }
            ("color_scope_waveform", _) => {
                self.color_scope_mode = ColorScopeMode::Waveform;
                true
            }
            ("color_scope_vectorscope", _) => {
                self.color_scope_mode = ColorScopeMode::Vectorscope;
                true
            }
            ("color_scope_histogram", _) => {
                self.color_scope_mode = ColorScopeMode::Histogram;
                true
            }
            ("reset_color_wheels", _) => {
                self.reset_color_wheels();
                true
            }
            _ => false,
        }
    }
}
