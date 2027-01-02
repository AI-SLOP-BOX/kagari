use super::*;

impl KagariStudio {
    /// Open the inline layer rename modal for an unlocked layer, prefilled
    /// with its current name (double-click on a timeline layer row).
    pub(crate) fn open_layer_rename_modal(&mut self, layer_id: &str) {
        let Some(name) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .map(|layer| layer.name.clone())
        else {
            return;
        };
        self.select_layer_for_editing(Some(layer_id.to_owned()));
        self.layer_rename_draft = name;
        self.layer_rename_open = true;
        self.sync_bindings_logged();
        self.request_ui_redraw();
    }

    pub(crate) fn confirm_layer_rename_modal(&mut self) {
        if !self.layer_rename_open {
            return;
        }
        self.layer_rename_open = false;
        let name = self
            .layer_rename_draft
            .trim()
            .chars()
            .take(128)
            .collect::<String>();
        let Some(id) = self.selected_layer_id.clone() else {
            self.sync_bindings_logged();
            return;
        };
        let changed = if name.is_empty() {
            false
        } else {
            self.project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == id && !layer.locked)
                .is_some_and(|layer| {
                    if layer.name == name {
                        false
                    } else {
                        layer.name = name.clone();
                        true
                    }
                })
        };
        if changed {
            self.layer_name = name.clone();
            self.mark_project_changed();
            self.name_last_history_action("レイヤー名を変更");
            self.coach_text(&crate::ame_studio_rust_i18n::trf(
                "レイヤー名を変更しました: {}",
                &[&name],
            ));
        }
        self.sync_bindings_logged();
        self.request_ui_redraw();
    }

    pub(crate) fn cancel_layer_rename_modal(&mut self) {
        if !self.layer_rename_open {
            return;
        }
        self.layer_rename_open = false;
        self.layer_rename_draft.clear();
        self.sync_bindings_logged();
        self.request_ui_redraw();
    }
}
