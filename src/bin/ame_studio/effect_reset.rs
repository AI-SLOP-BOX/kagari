use super::*;
use std::collections::HashMap;
use std::sync::OnceLock;

use kagari_vfx::core::timeline::EffectType;

fn variant_key(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Object(map) if map.len() == 1 => Some(map.keys().next()?.clone()),
        serde_json::Value::String(name) => Some(name.clone()),
        _ => None,
    }
}

fn default_effect_types_by_variant() -> &'static HashMap<String, EffectType> {
    static CACHE: OnceLock<HashMap<String, EffectType>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut map = HashMap::new();
        for (kind, _) in crate::ame_studio_effect_catalog::EFFECT_CATALOG {
            if let Some((_, effect_type)) =
                crate::ame_studio_effect_defaults::default_effect_type(kind)
            {
                if let Ok(value) = serde_json::to_value(&effect_type) {
                    if let Some(key) = variant_key(&value) {
                        map.entry(key).or_insert(effect_type);
                    }
                }
            }
        }
        map
    })
}

pub(crate) fn default_effect_type_for(effect_type: &EffectType) -> Option<EffectType> {
    let value = serde_json::to_value(effect_type).ok()?;
    default_effect_types_by_variant()
        .get(&variant_key(&value)?)
        .cloned()
}

pub(crate) fn effect_is_modified(effect_type: &EffectType, frame: u32) -> bool {
    let Some(default) = default_effect_type_for(effect_type) else {
        return false;
    };
    let defaults = effect_parameter_specs(&default, frame);
    effect_parameter_specs(effect_type, frame)
        .into_iter()
        .any(|(id, _, value, _)| {
            defaults
                .iter()
                .find(|(default_id, _, _, _)| effect_param_id_matches(default_id, id))
                .is_some_and(|(_, _, default_value, _)| {
                    (value - default_value).abs() > 1e-3 * default_value.abs().max(1.0)
                })
        })
}

impl KagariStudio {
    fn selected_effect_mut(&mut self) -> Option<&mut kagari_vfx::core::timeline::Effect> {
        let layer_id = self.selected_layer_id.clone()?;
        let effect_id = self.selected_effect_id.clone()?;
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
    }

    pub(crate) fn reset_selected_effect_parameter(&mut self, parameter_id: &str) -> bool {
        let default_spec = {
            let (Some(layer_id), Some(effect_id)) = (
                self.selected_layer_id.as_deref(),
                self.selected_effect_id.as_deref(),
            ) else {
                return false;
            };
            self.project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == layer_id && !layer.locked)
                .and_then(|layer| {
                    layer
                        .effects
                        .iter()
                        .find(|effect| effect.id == effect_id)
                })
                .and_then(|effect| default_effect_type_for(&effect.effect_type))
                .and_then(|default| {
                    effect_parameter_specs(&default, self.current_frame)
                        .into_iter()
                        .find(|(id, _, _, _)| effect_param_id_matches(id, parameter_id))
                        .map(|(id, _, value, _)| (id.to_owned(), value))
                })
        };
        let Some((id, default_value)) = default_spec else {
            return false;
        };
        if !self.update_selected_effect_parameter(&id, &format!("{default_value:.6}")) {
            return false;
        }
        let label = self.effect_parameter_coach_label(&id);
        self.name_last_history_action("FX パラメータをリセット");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "エフェクトパラメータをリセット: {}",
            &[&label],
        ));
        true
    }

    pub(crate) fn reset_selected_effect_defaults(&mut self) -> bool {
        let default_type = {
            let (Some(layer_id), Some(effect_id)) = (
                self.selected_layer_id.as_deref(),
                self.selected_effect_id.as_deref(),
            ) else {
                return false;
            };
            self.project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == layer_id && !layer.locked)
                .and_then(|layer| {
                    layer
                        .effects
                        .iter()
                        .find(|effect| effect.id == effect_id)
                })
                .and_then(|effect| default_effect_type_for(&effect.effect_type))
        };
        let Some(default_type) = default_type else {
            return false;
        };
        let Some(effect) = self.selected_effect_mut() else {
            return false;
        };
        effect.effect_type = default_type;
        let name = effect.name.clone();
        self.mark_project_changed();
        self.name_last_history_action("FX を既定値にリセット");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "エフェクトを既定値にリセット: {}",
            &[&name],
        ));
        true
    }
}
