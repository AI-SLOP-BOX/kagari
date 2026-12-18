use super::*;

impl KagariStudio {
    pub(crate) fn remove_selected_layer(&mut self) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == id)
        else {
            self.selected_layer_id = None;
            return;
        };
        if layer.locked {
            self.asset_status = "ロック中のレイヤーは削除できません。".to_owned();
            return;
        }
        self.align_selected_layer_ids.remove(&id);
        self.selected_layer_id = None;
        let composition = self.project_model.active_composition_mut();
        let Some(index) = composition.layers.iter().position(|layer| layer.id == id) else {
            self.selected_layer_id = None;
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
        self.selected_layer_id = self
            .project_model
            .active_composition()
            .layers
            .last()
            .map(|layer| layer.id.clone());
        self.sync_selected_layer_controls();
        self.mark_project_changed();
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
                return false;
            }
            self.copied_layer = layers.first().cloned();
            self.copied_layers = layers;
            return true;
        }
        let Some(id) = self.selected_layer_id.as_deref() else {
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
            return false;
        };
        self.copied_layer = Some(layer.clone());
        self.copied_layers = vec![layer];
        true
    }

    pub(crate) fn paste_copied_layer(&mut self) -> bool {
        let sources = if !self.copied_layers.is_empty() {
            self.copied_layers.clone()
        } else if let Some(single) = self.copied_layer.clone() {
            vec![single]
        } else {
            return false;
        };
        let composition = self.project_model.active_composition_mut();
        let insert_idx = self
            .selected_layer_id
            .as_deref()
            .and_then(|sel| composition.layers.iter().position(|l| l.id == sel))
            .map(|i| i + 1)
            .unwrap_or(composition.layers.len());
        let mut new_ids = Vec::with_capacity(sources.len());
        for (offset, mut cloned) in sources.into_iter().enumerate() {
            let new_id = composition.next_layer_id("layer_paste");
            cloned.id = new_id.clone();
            cloned.name = format!("{} copy", cloned.name);
            cloned.parent_id = None;
            cloned.track_matte_layer_id = None;
            cloned.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
            composition.layers.insert(insert_idx + offset, cloned);
            new_ids.push(new_id);
        }
        self.selected_layer_id = new_ids.last().cloned();
        if new_ids.len() > 1 {
            self.align_selected_layer_ids = new_ids.into_iter().collect();
        } else {
            self.align_selected_layer_ids.clear();
        }
        self.selected_effect_id = None;
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        true
    }

    pub(crate) fn remove_selected_layers_or_current(&mut self) {
        if self.align_selected_layer_ids.len() > 1 {
            let targets: Vec<String> = self.align_selected_layer_ids.drain().collect();
            let composition = self.project_model.active_composition_mut();
            let mut removed_any = false;
            composition.layers.retain(|l| {
                if !l.locked && targets.contains(&l.id) {
                    removed_any = true;
                    false
                } else {
                    true
                }
            });
            if removed_any {
                self.selected_layer_id = composition.layers.last().map(|l| l.id.clone());
                self.sync_selected_layer_controls();
                self.mark_project_changed();
            }
            return;
        }
        self.remove_selected_layer();
    }

    pub(crate) fn remove_selected_keyframes_or_layers(&mut self) {
        if !self.selected_keyframe_frames.is_empty() {
            let targets = std::mem::take(&mut self.selected_keyframe_frames);
            let composition = self.project_model.active_composition_mut();
            let mut changed = false;
            for (layer_id, frame) in targets {
                let Some(layer) = composition
                    .layers
                    .iter_mut()
                    .find(|l| l.id == layer_id && !l.locked)
                else {
                    continue;
                };
                changed |= layer.transform.position.remove_keyframe_at(frame);
                changed |= layer.transform.anchor_point.remove_keyframe_at(frame);
                changed |= layer.transform.scale.remove_keyframe_at(frame);
                changed |= layer.transform.rotation.remove_keyframe_at(frame);
                changed |= layer.transform.opacity.remove_keyframe_at(frame);
                if layer.is_3d {
                    changed |= layer.transform_3d.position.remove_keyframe_at(frame);
                    changed |= layer.transform_3d.rotation.remove_keyframe_at(frame);
                    changed |= layer.transform_3d.scale.remove_keyframe_at(frame);
                }
                if let Some(track) = &mut layer.time_remap {
                    changed |= track.remove_keyframe_at(frame);
                }
                for effect in &mut layer.effects {
                    for (_, parameter) in effect.effect_type.animatable_params() {
                        use kagari_vfx::core::effect_params::ParamRef;
                        match parameter {
                            ParamRef::Scalar(t) => changed |= t.remove_keyframe_at(frame),
                            ParamRef::Vec2(t) => changed |= t.remove_keyframe_at(frame),
                            ParamRef::Vec3(t) => changed |= t.remove_keyframe_at(frame),
                            ParamRef::Vec4Color(t) => changed |= t.remove_keyframe_at(frame),
                        }
                    }
                }
            }
            if changed {
                self.sync_selected_layer_controls();
                self.mark_project_changed();
                self.sync_bindings_logged();
            }
            return;
        }
        self.remove_selected_layers_or_current();
    }

    pub(crate) fn request_remove_selected_layer(&mut self) {
        if self.selected_layer_id.as_deref().is_some_and(|id| {
            self.project_model
                .active_composition()
                .layers
                .iter()
                .any(|layer| layer.id == id && !layer.locked)
        }) {
            self.layer_remove_confirm_open = true;
        }
    }

    pub(crate) fn move_selected_layer(&mut self, direction: isize) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        self.move_layer_by_id(&id, direction);
    }

    pub(crate) fn move_selected_layer_to_edge(&mut self, direction: isize) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|layer| layer.id == id && layer.locked)
        {
            self.asset_status = "ロック中のレイヤーは並べ替えできません。".to_owned();
            return;
        }

        let moved = {
            let layers = &mut self.project_model.active_composition_mut().layers;
            let Some(mut index) = layers.iter().position(|layer| layer.id == id) else {
                return;
            };
            let mut moved = false;
            if direction < 0 {
                while index > 0 && !layers[index - 1].locked {
                    layers.swap(index, index - 1);
                    index -= 1;
                    moved = true;
                }
            } else {
                while index + 1 < layers.len() && !layers[index + 1].locked {
                    layers.swap(index, index + 1);
                    index += 1;
                    moved = true;
                }
            }
            moved
        };

        if moved {
            self.selected_layer_id = Some(id);
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn move_layer_by_id(&mut self, id: &str, direction: isize) {
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|layer| layer.id == id && layer.locked)
        {
            self.asset_status = "ロック中のレイヤーは並べ替えできません。".to_owned();
            return;
        }
        let layers = &mut self.project_model.active_composition_mut().layers;
        let Some(index) = layers.iter().position(|layer| layer.id == id) else {
            return;
        };
        let next = (index as isize + direction).clamp(0, layers.len() as isize - 1) as usize;
        if index != next && layers[next].locked {
            self.asset_status = "ロック中のレイヤーをまたいで並べ替えできません。".to_owned();
            return;
        }
        if index != next {
            layers.swap(index, next);
            self.selected_layer_id = Some(id.to_owned());
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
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
                self.selected_layer_id = new_ids.last().cloned();
                self.align_selected_layer_ids = new_ids.into_iter().collect();
                self.selected_effect_id = None;
                self.sync_selected_layer_controls();
                self.mark_project_changed();
            }
            return;
        }
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|layer| layer.id == id && layer.locked)
        {
            self.asset_status = "ロック中のレイヤーは複製できません。".to_owned();
            return;
        }
        let composition = self.project_model.active_composition_mut();
        let Some(index) = composition.layers.iter().position(|layer| layer.id == id) else {
            return;
        };
        let new_id = composition.next_layer_id("layer_copy");
        let mut duplicate = composition.layers[index].clone();
        duplicate.id = new_id.clone();
        duplicate.name = format!("{} copy", duplicate.name);
        duplicate.parent_id = None;
        duplicate.track_matte_layer_id = None;
        duplicate.track_matte = kagari_vfx::core::timeline::TrackMatteMode::None;
        composition.layers.insert(index + 1, duplicate);
        self.selected_layer_id = Some(new_id);
        self.selected_effect_id = None;
        self.sync_selected_layer_controls();
        self.mark_project_changed();
    }

    pub(crate) fn split_selected_layer_at_playhead(&mut self) {
        if self.align_selected_layer_ids.len() > 1 {
            let selected = self.align_selected_layer_ids.clone();
            let frame = self.current_frame;
            let composition = self.project_model.active_composition_mut();
            let mut new_ids = Vec::new();
            let mut idx = 0;
            while idx < composition.layers.len() {
                let layer = &composition.layers[idx];
                if selected.contains(&layer.id)
                    && !layer.locked
                    && layer.scene_object.is_none()
                    && frame > layer.in_frame
                    && frame <= layer.out_frame
                {
                    let original = layer.clone();
                    let new_id = composition.next_layer_id("split");
                    let mut second = original.clone();
                    composition.layers[idx].out_frame = frame - 1;
                    second.id = new_id.clone();
                    second.name = format!("{} · 分割", original.name);
                    second.in_frame = frame;
                    second.out_frame = original.out_frame;
                    composition.layers.insert(idx + 1, second);
                    new_ids.push(new_id);
                    idx += 2;
                } else {
                    idx += 1;
                }
            }
            if !new_ids.is_empty() {
                let count = new_ids.len();
                self.selected_layer_id = new_ids.last().cloned();
                self.align_selected_layer_ids = new_ids.into_iter().collect();
                self.sync_selected_layer_controls();
                self.asset_status = format!("{count} レイヤーを {frame} フレームで分割しました。");
                self.mark_project_changed();
                self.sync_bindings_logged();
            } else {
                self.asset_status =
                    "再生位置を分割対象レイヤーの範囲内に置いてください。".to_owned();
            }
            return;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            self.asset_status = "分割するレイヤーを選択してください。".to_owned();
            return;
        };
        let frame = self.current_frame;
        let composition = self.project_model.active_composition_mut();
        let Some(index) = composition
            .layers
            .iter()
            .position(|layer| layer.id == layer_id)
        else {
            return;
        };
        let original = composition.layers[index].clone();
        if original.locked {
            self.asset_status = "ロック中のレイヤーは分割できません。".to_owned();
            return;
        }
        if original.scene_object.is_some() {
            self.asset_status = "カメラ・ライトレイヤーは分割できません。".to_owned();
            return;
        }
        if frame <= original.in_frame || frame > original.out_frame {
            self.asset_status = "再生位置をレイヤーの範囲内に置いてください。".to_owned();
            return;
        }
        let new_id = composition.next_layer_id("split");
        let mut second = original.clone();
        let original_out = original.out_frame;
        let original_name = original.name.clone();
        composition.layers[index].out_frame = frame - 1;
        second.id = new_id.clone();
        second.name = format!("{} · 分割", original_name);
        second.in_frame = frame;
        second.out_frame = original_out;
        composition.layers.insert(index + 1, second);
        self.selected_layer_id = Some(new_id);
        self.sync_selected_layer_controls();
        self.asset_status = format!("{original_name} を {frame} フレームで分割しました。");
        self.mark_project_changed();
        self.sync_bindings_logged();
    }

    pub(crate) fn set_selected_layer_in_to_playhead(&mut self) {
        let frame = self.current_frame;
        if self.align_selected_layer_ids.len() > 1 {
            let selected = self.align_selected_layer_ids.clone();
            let mut changed = false;
            for layer in &mut self.project_model.active_composition_mut().layers {
                if selected.contains(&layer.id) && !layer.locked && frame < layer.out_frame {
                    layer.in_frame = frame;
                    changed = true;
                }
            }
            if changed {
                self.preview_revision = self.preview_revision.wrapping_add(1);
                self.mark_project_changed();
                self.sync_bindings_logged();
            }
            return;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let composition = self.project_model.active_composition_mut();
        let Some(layer) = composition
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return;
        };
        if frame < layer.out_frame {
            layer.in_frame = frame;
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn set_selected_layer_out_to_playhead(&mut self) {
        let frame = self.current_frame;
        if self.align_selected_layer_ids.len() > 1 {
            let selected = self.align_selected_layer_ids.clone();
            let mut changed = false;
            for layer in &mut self.project_model.active_composition_mut().layers {
                if selected.contains(&layer.id) && !layer.locked && frame > layer.in_frame {
                    layer.out_frame = frame;
                    changed = true;
                }
            }
            if changed {
                self.preview_revision = self.preview_revision.wrapping_add(1);
                self.mark_project_changed();
                self.sync_bindings_logged();
            }
            return;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let composition = self.project_model.active_composition_mut();
        let Some(layer) = composition
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return;
        };
        if frame > layer.in_frame {
            layer.out_frame = frame;
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn toggle_scene_group(&mut self, layer_id: &str) {
        let has_children = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|layer| layer.parent_id.as_deref() == Some(layer_id));
        if !has_children {
            return;
        }
        if !self.collapsed_scene_layers.remove(layer_id) {
            self.collapsed_scene_layers.insert(layer_id.to_owned());
        }
        self.sync_bindings_logged();
    }

    pub(crate) fn set_all_scene_layer_visibility(&mut self, visible: bool) {
        let changed = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .fold(false, |changed, layer| {
                let layer_changed = layer.visible != visible;
                layer.visible = visible;
                changed || layer_changed
            });
        if changed {
            self.mark_project_changed();
        }
    }

    pub(crate) fn parent_selected_layer(&mut self) {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return;
        };
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == selected_id)
            .is_none_or(|layer| layer.locked)
        {
            return;
        }
        let layers = &self.project_model.active_composition().layers;
        let query = self.search.trim().to_lowercase();
        let layer_by_id = layers
            .iter()
            .map(|layer| (layer.id.as_str(), layer))
            .collect::<std::collections::HashMap<_, _>>();
        let search_visible = scene_search_visible_layer_ids(layers, &layer_by_id, &query);
        let visible_ids = layers
            .iter()
            .filter(|layer| search_visible.contains(&layer.id))
            .filter(|layer| {
                !query.is_empty()
                    || !scene_layer_hidden_by_collapse(
                        &layer_by_id,
                        layer,
                        &self.collapsed_scene_layers,
                    )
            })
            .map(|layer| layer.id.as_str())
            .collect::<Vec<_>>();
        let Some(index) = visible_ids.iter().position(|id| *id == selected_id) else {
            return;
        };
        let Some(parent_id) = index
            .checked_sub(1)
            .and_then(|previous| visible_ids.get(previous))
            .map(|layer_id| (*layer_id).to_owned())
        else {
            return;
        };
        let changed = self
            .project_model
            .active_composition_mut()
            .set_layer_parent(&selected_id, Some(parent_id.clone()));
        if changed {
            self.collapsed_scene_layers.remove(&parent_id);
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn set_selected_layer_parent(&mut self, parent_id: Option<&str>) {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return;
        };
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == selected_id)
            .is_none_or(|layer| layer.locked)
        {
            return;
        }
        let parent_id = parent_id.map(str::to_owned);
        let changed = self
            .project_model
            .active_composition_mut()
            .set_layer_parent(&selected_id, parent_id.clone());
        if changed {
            if let Some(parent_id) = parent_id {
                self.collapsed_scene_layers.remove(&parent_id);
            }
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn unparent_selected_layer(&mut self) {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return;
        };
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == selected_id)
            .is_none_or(|layer| layer.locked)
        {
            return;
        }
        let changed = self
            .project_model
            .active_composition_mut()
            .set_layer_parent(&selected_id, None);
        if changed {
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn precompose_selected_layers(&mut self) {
        let mut target_ids: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| {
                !l.locked
                    && (self.align_selected_layer_ids.contains(&l.id)
                        || (self.align_selected_layer_ids.is_empty()
                            && self.selected_layer_id.as_deref() == Some(l.id.as_str())))
            })
            .map(|l| l.id.clone())
            .collect();
        if target_ids.is_empty() {
            if let Some(id) = self.selected_layer_id.clone() {
                if self
                    .project_model
                    .active_composition()
                    .layers
                    .iter()
                    .any(|l| l.id == id && !l.locked)
                {
                    target_ids.push(id);
                }
            }
        }
        if target_ids.is_empty() {
            self.asset_status =
                "プリコンポするロック解除済みレイヤーを選択してください。".to_owned();
            return;
        }
        let new_comp_id = self.project_model.next_composition_id("precomp");
        let sub_idx = self
            .project_model
            .active_composition()
            .sub_compositions
            .len()
            + 1;
        let new_comp_name = format!("プリコンポ {sub_idx}");
        let count = target_ids.len();
        let created = self
            .project_model
            .active_composition_mut()
            .precompose_layers(
                &target_ids,
                new_comp_id.clone(),
                new_comp_name.clone(),
                kagari_vfx::core::timeline::PrecompAttributesMode::MoveToNewComp,
            );
        if created.is_some() {
            self.align_selected_layer_ids.clear();
            self.selected_layer_id = Some(format!("layer_precomp_{new_comp_id}"));
            self.selected_effect_id = None;
            self.asset_status =
                format!("{count} レイヤーを「{new_comp_name}」にプリコンポしました。");
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn open_selected_precomp(&mut self) {
        let Some(selected_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let comp_id = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == selected_id)
            .and_then(|l| match &l.layer_type {
                kagari_vfx::core::timeline::LayerType::PreComp { comp_id } => Some(comp_id.clone()),
                _ => None,
            });
        let Some(comp_id) = comp_id else {
            self.asset_status = "プリコンポレイヤーを選択してください。".to_owned();
            return;
        };
        if self.project_model.enter_sub_composition(&comp_id) {
            self.align_selected_layer_ids.clear();
            self.selected_layer_id = self
                .project_model
                .active_composition()
                .layers
                .first()
                .map(|l| l.id.clone());
            self.selected_effect_id = None;
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.reset_active_composition_view_state();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn exit_sub_composition(&mut self) {
        if self.project_model.exit_sub_composition() {
            self.align_selected_layer_ids.clear();
            self.selected_layer_id = self
                .project_model
                .active_composition()
                .layers
                .first()
                .map(|l| l.id.clone());
            self.selected_effect_id = None;
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.reset_active_composition_view_state();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn select_all_layers(&mut self) {
        let ids: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .map(|l| l.id.clone())
            .collect();
        if let Some(first) = ids.first().cloned() {
            self.selected_layer_id = Some(first);
            self.align_selected_layer_ids = ids.into_iter().collect();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn clear_editor_selection(&mut self) {
        let had = !self.align_selected_layer_ids.is_empty()
            || !self.selected_keyframe_frames.is_empty()
            || self.timeline_marquee.is_some();
        self.align_selected_layer_ids.clear();
        self.selected_keyframe_frames.clear();
        self.timeline_marquee = None;
        if had {
            self.sync_bindings_logged();
        }
    }
}
