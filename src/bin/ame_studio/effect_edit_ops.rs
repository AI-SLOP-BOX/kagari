use super::*;

impl KagariStudio {
    /// Copy an effect dragged from the effect stack onto another layer row in
    /// the Scene panel (AE-style cross-layer effect drag-copy).
    pub(crate) fn copy_effect_to_layer(
        &mut self,
        effect_id: &str,
        target_layer_id: Option<&str>,
    ) {
        let (Some(source_id), Some(target_id)) =
            (self.selected_layer_id.clone(), target_layer_id.map(str::to_owned))
        else {
            return;
        };
        if source_id == target_id {
            return;
        }
        let (mut copied, effect_name, target_name) = {
            let comp = self.project_model.active_composition();
            let Some(source) = comp.layers.iter().find(|layer| layer.id == source_id) else {
                return;
            };
            let Some(target) = comp.layers.iter().find(|layer| layer.id == target_id && !layer.locked)
            else {
                return;
            };
            let Some(effect) = source.effects.iter().find(|effect| effect.id == effect_id) else {
                return;
            };
            (effect.clone(), effect.name.clone(), target.name.clone())
        };
        copied.id = format!(
            "ameui_effect_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        );
        self.project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == target_id)
            .expect("target layer")
            .effects
            .push(copied);
        self.mark_project_changed();
        self.name_last_history_action("FX をコピー");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "エフェクトをコピーしました: {} → {}",
            &[&effect_name, &target_name],
        ));
        self.sync_bindings_logged();
    }

    /// Insert an effect dragged from the catalog into the applied stack at the
    /// drop position, as a single undo step.
    pub(crate) fn insert_effect_catalog_at(
        &mut self,
        kind: &str,
        target_id: Option<&str>,
        position: DropPosition,
    ) {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let insert_index = {
            let Some(layer) = self
                .project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == layer_id && !layer.locked)
            else {
                return;
            };
            let len = layer.effects.len();
            let target = target_id
                .and_then(|id| layer.effects.iter().position(|effect| effect.id == id))
                .unwrap_or(len);
            match position {
                DropPosition::After => (target + 1).min(len),
                DropPosition::Before | DropPosition::Inside | _ => target.min(len),
            }
        };
        self.add_effect_at(kind, Some(insert_index));
        self.sync_bindings_logged();
    }

    /// Reorder an effect stack row after an internal AmeUI drag-and-drop.
    /// `position` comes from the target row's insertion-marker zone.
    pub(crate) fn reorder_effect_by_drop(
        &mut self,
        dragged_id: &str,
        target_id: Option<&str>,
        position: DropPosition,
    ) {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let Some(target_id) = target_id else {
            return;
        };
        let (from, mut insert_at, effect_name) = {
            let Some(layer) = self
                .project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == layer_id && !layer.locked)
            else {
                return;
            };
            let Some(from) = layer.effects.iter().position(|effect| effect.id == dragged_id) else {
                return;
            };
            let Some(target) = layer.effects.iter().position(|effect| effect.id == target_id) else {
                return;
            };
            let insert_at = match position {
                DropPosition::After => target + 1,
                DropPosition::Before | DropPosition::Inside | _ => target,
            };
            (from, insert_at, layer.effects[from].name.clone())
        };
        if from == insert_at || from + 1 == insert_at {
            return;
        }
        if insert_at > from {
            insert_at -= 1;
        }
        let layer = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id)
            .expect("layer");
        let effect = layer.effects.remove(from);
        layer.effects.insert(insert_at, effect);
        self.selected_effect_id = Some(dragged_id.to_owned());
        self.mark_project_changed();
        self.name_last_history_action("エフェクト順を変更");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "エフェクト順を変更しました: {}",
            &[&effect_name],
        ));
        self.sync_bindings_logged();
    }

    pub(crate) fn move_effect(&mut self, effect_id: &str, direction: isize) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let composition = self.project_model.active_composition_mut();
        let Some(layer) = composition
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return;
        };
        if layer.locked {
            return;
        }
        let Some(index) = layer
            .effects
            .iter()
            .position(|effect| effect.id == effect_id)
        else {
            return;
        };
        let next = (index as isize + direction).clamp(0, layer.effects.len() as isize - 1) as usize;
        if index == next {
            return;
        }
        let effect_name = layer.effects[index].name.clone();
        layer.effects.swap(index, next);
        self.selected_effect_id = Some(effect_id.to_owned());
        self.mark_project_changed();
        self.name_last_history_action("エフェクト順を変更");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            if direction < 0 {
                "エフェクトを上へ移動: {}"
            } else {
                "エフェクトを下へ移動: {}"
            },
            &[&effect_name],
        ));
        self.sync_bindings_logged();
    }

    pub(crate) fn update_selected_effect_parameter(&mut self, parameter: &str, input: &str) -> bool {
        let Some(value) = input
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
        else {
            return false;
        };
        let (Some(layer_id), Some(effect_id)) = (
            self.selected_layer_id.clone(),
            self.selected_effect_id.clone(),
        ) else {
            return false;
        };
        let frame = self.current_frame;
        let source_layer_max = self
            .project_model
            .active_composition()
            .layers
            .len()
            .saturating_sub(1) as f32;
        let changed =
            self.project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == layer_id && !layer.locked)
                .and_then(|layer| {
                    layer
                        .effects
                        .iter_mut()
                        .find(|effect| effect.id == effect_id)
                })
                .and_then(|effect| {
                    let discrete_value = matches!(
                        effect_parameter_choice_kind(&effect.effect_type, parameter),
                        Some("integer" | "seed")
                    );
                    let (parameter_min, parameter_max) = if parameter == "source_layer_idx" {
                        (0.0, source_layer_max)
                    } else {
                        effect_parameter_range(&effect.effect_type, parameter)
                    };
                    let explicit = match &mut effect.effect_type {
                        kagari_vfx::core::timeline::EffectType::Levels {
                            input_black,
                            input_white,
                            output_black,
                            output_white,
                            ..
                        } => match parameter {
                            "input_black" => {
                                let upper = input_white
                                    .evaluate(frame)
                                    .clamp(parameter_min, parameter_max);
                                Some(set_animatable_at_frame(
                                    input_black,
                                    frame,
                                    value.clamp(parameter_min, upper),
                                ))
                            }
                            "input_white" => {
                                let lower = input_black
                                    .evaluate(frame)
                                    .clamp(parameter_min, parameter_max);
                                Some(set_animatable_at_frame(
                                    input_white,
                                    frame,
                                    value.clamp(lower, parameter_max),
                                ))
                            }
                            "output_black" => {
                                let upper = output_white
                                    .evaluate(frame)
                                    .clamp(parameter_min, parameter_max);
                                Some(set_animatable_at_frame(
                                    output_black,
                                    frame,
                                    value.clamp(parameter_min, upper),
                                ))
                            }
                            "output_white" => {
                                let lower = output_black
                                    .evaluate(frame)
                                    .clamp(parameter_min, parameter_max);
                                Some(set_animatable_at_frame(
                                    output_white,
                                    frame,
                                    value.clamp(lower, parameter_max),
                                ))
                            }
                            _ => None,
                        },
                        kagari_vfx::core::timeline::EffectType::MatteChoker {
                            gray_level, ..
                        } if parameter == "gray_level" => Some(set_animatable_at_frame(
                            gray_level,
                            frame,
                            value.clamp(parameter_min, parameter_max) / 100.0,
                        )),
                        kagari_vfx::core::timeline::EffectType::MatteChokeSpread {
                            expand, ..
                        } if parameter == "expand" => {
                            let next = value >= 0.5;
                            let changed = *expand != next;
                            *expand = next;
                            Some(changed)
                        }
                        kagari_vfx::core::timeline::EffectType::AlphaFromLuminance { invert }
                        | kagari_vfx::core::timeline::EffectType::SobelEdges { invert }
                        | kagari_vfx::core::timeline::EffectType::FindEdges { invert }
                            if parameter == "invert" =>
                        {
                            let next = value >= 0.5;
                            let changed = *invert != next;
                            *invert = next;
                            Some(changed)
                        }
                        _ => None,
                    };
                    explicit.or_else(|| {
                        use kagari_vfx::core::effect_params::ParamRef;
                        effect.effect_type.animatable_params().into_iter().find_map(
                            |(id, param_ref)| {
                                if !effect_param_id_matches(id, parameter) {
                                    return None;
                                }
                                match param_ref {
                                    ParamRef::Scalar(track) => {
                                        let next = if discrete_value {
                                            value.round().clamp(parameter_min, parameter_max)
                                        } else {
                                            value.clamp(parameter_min, parameter_max)
                                        };
                                        Some(set_animatable_at_frame(track, frame, next))
                                    }
                                    _ => None,
                                }
                            },
                        )
                    })
                })
                .unwrap_or(false);
        if changed {
            self.mark_project_changed();
        }
        changed
    }

    /// Human-readable `Effect · Parameter` label for coaching messages.
    pub(crate) fn effect_parameter_coach_label(&self, parameter_id: &str) -> String {
        let (Some(layer_id), Some(effect_id)) = (
            self.selected_layer_id.as_deref(),
            self.selected_effect_id.as_deref(),
        ) else {
            return parameter_id.to_owned();
        };
        self.project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == layer_id)
            .and_then(|layer| {
                layer.effects.iter().find(|effect| effect.id == effect_id).and_then(|effect| {
                    effect_parameter_specs(&effect.effect_type, self.current_frame)
                        .into_iter()
                        .find(|(id, _, _, _)| effect_param_id_matches(id, parameter_id))
                        .map(|(_, label, _, _)| {
                            format!("{} · {}", effect.name, crate::ame_studio_rust_i18n::tr(label))
                        })
                })
            })
            .unwrap_or_else(|| parameter_id.to_owned())
    }

    pub(crate) fn coach_effect_parameter_edit(&mut self, parameter_id: &str) {
        let label = self.effect_parameter_coach_label(parameter_id);
        self.name_last_history_action("FX パラメータ");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "エフェクトパラメータを変更: {}",
            &[&label],
        ));
    }

    pub(crate) fn update_selected_effect_color(&mut self, input: &str) -> bool {
        let parameter_id = self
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
            .and_then(|effect| {
                effect_panel_color_specs(&effect.effect_type, self.current_frame)
                    .first()
                    .map(|(id, _, _)| *id)
            });
        if let Some(parameter_id) = parameter_id {
            self.update_selected_effect_color_parameter(parameter_id, input)
        } else {
            false
        }
    }

    pub(crate) fn update_selected_effect_color_parameter(
        &mut self,
        parameter_id: &str,
        input: &str,
    ) -> bool {
        let (Some(layer_id), Some(effect_id)) = (
            self.selected_layer_id.clone(),
            self.selected_effect_id.clone(),
        ) else {
            return false;
        };
        let frame = self.current_frame;
        let changed = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| {
                layer
                    .effects
                    .iter_mut()
                    .find(|effect| effect.id == effect_id)
            })
            .and_then(|effect| {
                use kagari_vfx::core::effect_params::ParamRef;
                let parameter = effect
                    .effect_type
                    .animatable_params()
                    .into_iter()
                    .find_map(|(id, parameter)| {
                        effect_param_id_matches(id, parameter_id).then_some(parameter)
                    })?;
                match parameter {
                    ParamRef::Vec4Color(track) => {
                        let current = track.evaluate(frame);
                        let next = parse_hex_rgb(input, current[3])?;
                        (current != next).then(|| set_animatable_at_frame(track, frame, next))
                    }
                    ParamRef::Vec3(track) => {
                        let current = track.evaluate(frame);
                        let rgba = parse_hex_rgb(input, 1.0)?;
                        let next = [rgba[0], rgba[1], rgba[2]];
                        (current != next).then(|| set_animatable_at_frame(track, frame, next))
                    }
                    _ => None,
                }
            })
            .unwrap_or(false);
        if changed {
            self.mark_project_changed();
        }
        changed
    }

    pub(crate) fn keyframe_selected_effect_parameter(&mut self, parameter_id: &str) {
        let (Some(layer_id), Some(effect_id)) = (
            self.selected_layer_id.as_deref(),
            self.selected_effect_id.as_deref(),
        ) else {
            return;
        };
        let frame = self.current_frame;
        let label = self.effect_parameter_coach_label(parameter_id);
        let changed = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| {
                layer
                    .effects
                    .iter_mut()
                    .find(|effect| effect.id == effect_id)
            })
            .is_some_and(|effect| {
                use kagari_vfx::core::effect_params::ParamRef;
                let interpolation =
                    if effect_parameter_choice_kind(&effect.effect_type, parameter_id).is_some() {
                        kagari_vfx::core::keyframe::InterpolationType::Hold
                    } else {
                        kagari_vfx::core::keyframe::InterpolationType::Linear
                    };
                let Some((_, parameter)) = effect
                    .effect_type
                    .animatable_params()
                    .into_iter()
                    .find(|(id, _)| effect_param_id_matches(id, parameter_id))
                else {
                    return false;
                };
                match parameter {
                    ParamRef::Scalar(track) => {
                        add_current_keyframe_with_interpolation(track, frame, interpolation)
                    }
                    ParamRef::Vec2(track) => add_current_keyframe(track, frame),
                    ParamRef::Vec3(track) => add_current_keyframe(track, frame),
                    ParamRef::Vec4Color(track) => add_current_keyframe(track, frame),
                }
                true
            });
        if changed {
            self.mark_project_changed();
            self.name_last_history_action("FX キーフレーム");
            self.coach_text(&crate::ame_studio_rust_i18n::trf(
                "エフェクトにキーフレームを追加: {}",
                &[&label],
            ));
        }
    }
}
