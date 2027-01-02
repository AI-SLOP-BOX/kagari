use super::*;
impl KagariStudio {
    pub(crate) fn add_effect(&mut self, kind: &str) {
        self.add_effect_at(kind, None);
    }
    pub(crate) fn add_effect_at(&mut self, kind: &str, insert_index: Option<usize>) {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let Some((default_name, effect_type)) =
            crate::ame_studio_effect_defaults::default_effect_type(kind)
        else {
            return;
        };
        let name = crate::ame_studio_rust_i18n::tr(&default_name);
        let id = format!(
            "ameui_effect_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        );
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return;
        };
        let index = insert_index
            .unwrap_or(layer.effects.len())
            .min(layer.effects.len());
        layer.effects.insert(index, kagari_vfx::core::timeline::Effect {
            id: id.clone(),
            name: name.to_owned(),
            effect_type,
            enabled: true,
        });
        self.recent_effect_ids.retain(|recent_id| recent_id != kind);
        self.recent_effect_ids.insert(0, kind.to_owned());
        self.recent_effect_ids.truncate(4);
        if let Err(error) =
            write_preference("recent_effects", serde_json::json!(&self.recent_effect_ids))
        {
            log::warn!("Could not save recent effects: {error}");
        }
        self.selected_effect_id = Some(id);
        self.mark_project_changed();
        self.name_last_history_action("FX を追加");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            "エフェクトを追加しました: {}",
            &[&name],
        ));
    }
}
