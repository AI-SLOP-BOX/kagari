//! Core layer editing actions (copy / paste / delete / duplicate) with
//! contextual status-bar coaching so every shortcut confirms its effect.

use super::*;

impl KagariStudio {
    pub(crate) fn remove_selected_layer(&mut self) {
        let Some(id) = self.selected_layer_id.clone() else {
            self.coach_text("削除するレイヤーを選択してください");
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == id)
        else {
            self.select_layer_for_editing(None);
            self.coach_text("削除するレイヤーを選択してください");
            return;
        };
        if layer.locked {
            self.coach_text("ロック中のレイヤーは削除できません。");
            return;
        }
        let name = layer.name.clone();
        self.align_selected_layer_ids.remove(&id);
        self.select_layer_for_editing(None);
        let composition = self.project_model.active_composition_mut();
        let Some(index) = composition.layers.iter().position(|layer| layer.id == id) else {
            self.select_layer_for_editing(None);
            self.coach_text("削除するレイヤーを選択してください");
            return;
        };
        composition.remove_layer_at(index);
        for layer in &mut composition.layers {
            if layer.parent_id.as_deref() == Some(id.as_str()) {
                layer.parent_id = None;
            }
            if layer.track_matte_layer_id.as_deref() == Some(id.as_str()) {
                layer.track_matte_layer_id = None;
                layer.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
            }
        }
        self.collapsed_scene_layers.remove(&id);
        self.select_layer_for_editing(
            self.project_model
                .active_composition()
                .layers
                .last()
                .map(|layer| layer.id.clone()),
        );
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.name_last_history_action("レイヤーを削除");
        self.coach_action("レイヤーを削除しました: {layer_name}", &[&name]);
    }

    pub(crate) fn copy_selected_layer(&mut self) -> bool {
        if self.align_selected_layer_ids.len() > 1 {
            let layers: Vec<_> = self
                .project_model
                .active_composition()
                .layers
                .iter()
                .filter(|l| self.align_selected_layer_ids.contains(&l.id))
                .cloned()
                .collect();
            if layers.is_empty() {
                self.coach_text("コピーするレイヤーを選択してください");
                return false;
            }
            let count = layers.len().to_string();
            self.copied_layer = layers.first().cloned();
            self.copied_layers = layers;
            self.coach_action("{count} レイヤーをコピーしました", &[&count]);
            return true;
        }
        let Some(id) = self.selected_layer_id.as_deref() else {
            self.coach_text("コピーするレイヤーを選択してください");
            return false;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == id)
            .cloned()
        else {
            self.coach_text("コピーするレイヤーを選択してください");
            return false;
        };
        let name = layer.name.clone();
        self.copied_layer = Some(layer.clone());
        self.copied_layers = vec![layer];
        self.coach_action("レイヤーをコピーしました: {layer_name}", &[&name]);
        true
    }

    pub(crate) fn paste_copied_layer(&mut self) -> bool {
        let sources = if !self.copied_layers.is_empty() {
            self.copied_layers.clone()
        } else if let Some(single) = self.copied_layer.clone() {
            vec![single]
        } else {
            self.coach_text("貼り付けるレイヤーがありません (C でコピー)");
            return false;
        };
        let count = sources.len();
        let composition = self.project_model.active_composition_mut();
        let insert_idx = self
            .selected_layer_id
            .as_deref()
            .and_then(|sel| composition.layers.iter().position(|l| l.id == sel))
            .map(|i| i + 1)
            .unwrap_or(composition.layers.len());
        let mut new_ids = Vec::with_capacity(count);
        let mut last_name = String::new();
        for (offset, mut cloned) in sources.into_iter().enumerate() {
            let new_id = composition.next_layer_id("layer_paste");
            cloned.id = new_id.clone();
            cloned.name = format!("{} copy", cloned.name);
            last_name = cloned.name.clone();
            cloned.parent_id = None;
            cloned.track_matte_layer_id = None;
            cloned.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
            composition.layers.insert(insert_idx + offset, cloned);
            new_ids.push(new_id);
        }
        self.select_layer_for_editing(new_ids.last().cloned());
        if count > 1 {
            self.align_selected_layer_ids = new_ids.into_iter().collect();
        } else {
            self.align_selected_layer_ids.clear();
        }
        self.selected_effect_id = None;
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.name_last_history_action("レイヤーを貼り付け");
        if count > 1 {
            let count = count.to_string();
            self.coach_action("{count} レイヤーを貼り付けました", &[&count]);
        } else {
            self.coach_action("レイヤーを貼り付けました: {layer_name}", &[&last_name]);
        }
        true
    }

    pub(crate) fn duplicate_selected_layer(&mut self) {
        if self.align_selected_layer_ids.len() > 1 {
            let selected = self.align_selected_layer_ids.clone();
            let composition = self.project_model.active_composition_mut();
            let mut new_ids = Vec::new();
            let mut idx = 0;
            while idx < composition.layers.len() {
                let layer = &composition.layers[idx];
                if selected.contains(&layer.id) && !layer.locked {
                    let mut duplicate = layer.clone();
                    let new_id = composition.next_layer_id("layer_copy");
                    duplicate.id = new_id.clone();
                    duplicate.name = format!("{} copy", duplicate.name);
                    duplicate.parent_id = None;
                    duplicate.track_matte_layer_id = None;
                    duplicate.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
                    composition.layers.insert(idx + 1, duplicate);
                    new_ids.push(new_id);
                    idx += 2;
                } else {
                    idx += 1;
                }
            }
            if !new_ids.is_empty() {
                let count = new_ids.len().to_string();
                self.select_layer_for_editing(new_ids.last().cloned());
                self.align_selected_layer_ids = new_ids.into_iter().collect();
                self.selected_effect_id = None;
                self.sync_selected_layer_controls();
                self.mark_project_changed();
                self.name_last_history_action("レイヤーを複製");
                self.coach_action("{count} レイヤーを複製しました", &[&count]);
            } else {
                self.coach_text("複製できるレイヤーを選択してください");
            }
            return;
        }
        let Some(id) = self.selected_layer_id.clone() else {
            self.coach_text("複製するレイヤーを選択してください");
            return;
        };
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|layer| layer.id == id && layer.locked)
        {
            self.coach_text("ロック中のレイヤーは複製できません。");
            return;
        }
        let composition = self.project_model.active_composition_mut();
        let Some(index) = composition.layers.iter().position(|layer| layer.id == id) else {
            self.coach_text("複製するレイヤーを選択してください");
            return;
        };
        let new_id = composition.next_layer_id("layer_copy");
        let mut duplicate = composition.layers[index].clone();
        duplicate.id = new_id.clone();
        duplicate.name = format!("{} copy", duplicate.name);
        let name = duplicate.name.clone();
        duplicate.parent_id = None;
        duplicate.track_matte_layer_id = None;
        duplicate.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
        composition.layers.insert(index + 1, duplicate);
        self.select_layer_for_editing(Some(new_id));
        self.selected_effect_id = None;
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.name_last_history_action("レイヤーを複製");
        self.coach_action("レイヤーを複製しました: {layer_name}", &[&name]);
    }
}
