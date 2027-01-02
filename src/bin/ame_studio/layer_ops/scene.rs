use super::*;

impl KagariStudio {
    pub(crate) fn toggle_selected_layer_flag(&mut self, toggle: LayerToggle) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        {
            let flag = match toggle {
                LayerToggle::FrameBlending => &mut layer.frame_blending,
                LayerToggle::MotionBlur => &mut layer.motion_blur,
                LayerToggle::PreserveTransparency => &mut layer.preserve_transparency,
                LayerToggle::Guide => &mut layer.is_guide_layer,
                LayerToggle::Shy => &mut layer.is_shy,
                LayerToggle::Effects => &mut layer.effects_enabled,
            };
            *flag = !*flag;
            self.mark_project_changed();
        }
    }

    pub(crate) fn cycle_selected_auto_orient(&mut self) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let comp_center = {
            let composition = self.project_model.active_composition();
            [
                composition.width as f32 * 0.5,
                composition.height as f32 * 0.5,
            ]
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        {
            layer.auto_orient = match layer.auto_orient {
                kagari_vfx::core::auto_orient::AutoOrientMode::Off => {
                    kagari_vfx::core::auto_orient::AutoOrientMode::OrientAlongPath
                }
                kagari_vfx::core::auto_orient::AutoOrientMode::OrientAlongPath => {
                    kagari_vfx::core::auto_orient::AutoOrientMode::OrientTowardsPoint {
                        target_point: comp_center,
                    }
                }
                kagari_vfx::core::auto_orient::AutoOrientMode::OrientTowardsPoint { .. } => {
                    kagari_vfx::core::auto_orient::AutoOrientMode::Off
                }
            };
            self.mark_project_changed();
        }
    }

    pub(crate) fn update_auto_orient_target(&mut self, input: &str, axis: usize) {
        let Ok(value) = input.trim().parse::<f32>() else {
            return;
        };
        if !value.is_finite() {
            return;
        }
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        {
            if let kagari_vfx::core::auto_orient::AutoOrientMode::OrientTowardsPoint {
                target_point,
            } = &mut layer.auto_orient
            {
                target_point[axis] = value.clamp(-100000.0, 100000.0);
                self.mark_project_changed();
            }
        }
    }

    pub(crate) fn cycle_selected_layer_constraint(&mut self, horizontal: bool) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return;
        };
        if horizontal {
            use kagari_vfx::core::layer_constraints::HorizontalPin;
            const PINS: [HorizontalPin; 4] = [
                HorizontalPin::Left,
                HorizontalPin::Center,
                HorizontalPin::Right,
                HorizontalPin::Scale,
            ];
            let index = PINS
                .iter()
                .position(|pin| *pin == layer.constraints.horizontal)
                .unwrap_or(0);
            layer.constraints.horizontal = PINS[(index + 1) % PINS.len()];
        } else {
            use kagari_vfx::core::layer_constraints::VerticalPin;
            const PINS: [VerticalPin; 4] = [
                VerticalPin::Top,
                VerticalPin::Center,
                VerticalPin::Bottom,
                VerticalPin::Scale,
            ];
            let index = PINS
                .iter()
                .position(|pin| *pin == layer.constraints.vertical)
                .unwrap_or(0);
            layer.constraints.vertical = PINS[(index + 1) % PINS.len()];
        }
        self.mark_project_changed();
    }

    pub(crate) fn set_selected_layer_constraint(&mut self, horizontal: bool, label: &str) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return;
        };
        if horizontal {
            use kagari_vfx::core::layer_constraints::HorizontalPin;
            let next = match label {
                "左固定" => HorizontalPin::Left,
                "中央固定" => HorizontalPin::Center,
                "右固定" => HorizontalPin::Right,
                "幅に比例" => HorizontalPin::Scale,
                _ => return,
            };
            if layer.constraints.horizontal != next {
                layer.constraints.horizontal = next;
                self.mark_project_changed();
            }
        } else {
            use kagari_vfx::core::layer_constraints::VerticalPin;
            let next = match label {
                "上固定" => VerticalPin::Top,
                "中央固定" => VerticalPin::Center,
                "下固定" => VerticalPin::Bottom,
                "高さに比例" => VerticalPin::Scale,
                _ => return,
            };
            if layer.constraints.vertical != next {
                layer.constraints.vertical = next;
                self.mark_project_changed();
            }
        }
    }

    pub(crate) fn toggle_alignment_layer_selection(&mut self, layer_id: &str) {
        if self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|layer| layer.id == layer_id)
            && !self.align_selected_layer_ids.remove(layer_id)
        {
            self.align_selected_layer_ids.insert(layer_id.to_owned());
        }
    }

    pub(crate) fn align_scene_layers(&mut self, mode: kagari_vfx::core::layer_align::AlignMode) {
        use kagari_vfx::core::layer_align::{apply_to_composition, AlignOperation};

        let selected_ids = if self.align_selected_layer_ids.is_empty() {
            self.selected_layer_id.iter().cloned().collect::<Vec<_>>()
        } else {
            self.align_selected_layer_ids
                .iter()
                .cloned()
                .collect::<Vec<_>>()
        };
        if selected_ids.is_empty() {
            return;
        }
        let indices = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .enumerate()
            .filter_map(|(index, layer)| {
                (selected_ids.contains(&layer.id) && !layer.locked).then_some(index)
            })
            .collect::<Vec<_>>();
        let changed = apply_to_composition(
            self.project_model.active_composition_mut(),
            &indices,
            self.current_frame,
            AlignOperation::Align(mode),
            self.align_to_composition,
        );
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
    }

    pub(crate) fn distribute_scene_layers(
        &mut self,
        mode: kagari_vfx::core::layer_align::DistributeMode,
    ) {
        use kagari_vfx::core::layer_align::{apply_to_composition, AlignOperation};

        let selected_ids = if self.align_selected_layer_ids.is_empty() {
            self.selected_layer_id.iter().cloned().collect::<Vec<_>>()
        } else {
            self.align_selected_layer_ids
                .iter()
                .cloned()
                .collect::<Vec<_>>()
        };
        if selected_ids.len() < 3 {
            return;
        }
        let indices = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .enumerate()
            .filter_map(|(index, layer)| {
                (selected_ids.contains(&layer.id) && !layer.locked).then_some(index)
            })
            .collect::<Vec<_>>();
        let changed = apply_to_composition(
            self.project_model.active_composition_mut(),
            &indices,
            self.current_frame,
            AlignOperation::Distribute(mode),
            self.align_to_composition,
        );
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
    }

    pub(crate) fn cycle_layer_label_color_for(&mut self, layer_id: &str) {
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id)
        {
            if layer.locked {
                self.asset_status = crate::ame_studio_rust_i18n::trf(
                    "「{}」はロック中のためラベル色を変更できません。",
                    &[&layer.name],
                );
                return;
            }
            let colors = kagari_vfx::core::timeline::LabelColor::ALL;
            let index = colors
                .iter()
                .position(|color| *color == layer.label)
                .unwrap_or(0);
            layer.label = colors[(index + 1) % colors.len()];
            self.mark_project_changed();
        }
    }

    pub(crate) fn set_selected_auto_orient(&mut self, label: &str) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let comp_center = {
            let composition = self.project_model.active_composition();
            [
                composition.width as f32 * 0.5,
                composition.height as f32 * 0.5,
            ]
        };
        let next = match label {
            "なし" => kagari_vfx::core::auto_orient::AutoOrientMode::Off,
            "パスに沿う" => kagari_vfx::core::auto_orient::AutoOrientMode::OrientAlongPath,
            "点を向く" => kagari_vfx::core::auto_orient::AutoOrientMode::OrientTowardsPoint {
                target_point: comp_center,
            },
            _ => return,
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        {
            layer.auto_orient = next;
            self.mark_project_changed();
        }
    }

    pub(crate) fn set_layer_label_color_for(&mut self, layer_id: &str, label: &str) {
        let Some(&next) = kagari_vfx::core::timeline::LabelColor::ALL
            .iter()
            .find(|color| layer_label_color_label(**color) == label)
        else {
            return;
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id)
        {
            if layer.locked {
                self.asset_status = crate::ame_studio_rust_i18n::trf(
                    "「{}」はロック中のためラベル色を変更できません。",
                    &[&layer.name],
                );
                return;
            }
            if layer.label != next {
                layer.label = next;
                self.mark_project_changed();
            }
        }
    }

    /// Move anchor point to content center while preserving visual screen position (AE Ctrl+Alt+Home).
    pub(crate) fn center_anchor_point(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            self.asset_status = crate::ame_studio_rust_i18n::tr(
                "アンカーポイントを中心にするレイヤーを選択してください",
            );
            self.sync_bindings_logged();
            return false;
        };
        let frame = self.current_frame;
        let ((layer_w, layer_h), centered_origin, layer_name) = {
            let comp = self.project_model.active_composition();
            let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id && !l.locked) else {
                self.asset_status = crate::ame_studio_rust_i18n::tr(
                    "アンカーポイントを中心にするレイヤーを選択してください",
                );
                self.sync_bindings_logged();
                return false;
            };
            let dims = layer_gizmo_dimensions(comp, layer, frame);
            (dims.0, dims.1, layer.name.clone())
        };
        let target_anc = if centered_origin {
            [0.0_f32, 0.0_f32]
        } else {
            [layer_w as f32 * 0.5, layer_h as f32 * 0.5]
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let old_anc = layer.transform.anchor_point.evaluate(frame);
        let old_pos = layer.transform.position.evaluate(frame);
        let rot = layer.transform.rotation.evaluate(frame);
        let scale = layer.transform.scale.evaluate(frame);
        let dx = (target_anc[0] - old_anc[0]) * (scale[0] / 100.0);
        let dy = (target_anc[1] - old_anc[1]) * (scale[1] / 100.0);
        let (sin_r, cos_r) = rot.to_radians().sin_cos();
        let new_pos = [
            old_pos[0] + dx * cos_r - dy * sin_r,
            old_pos[1] + dx * sin_r + dy * cos_r,
        ];
        set_vec2_prop(&mut layer.transform.anchor_point, frame, target_anc);
        set_vec2_prop(&mut layer.transform.position, frame, new_pos);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "アンカーポイントを中心にしました: {layer_name}",
            &[&layer_name],
        );
        self.sync_bindings_logged();
        true
    }

    /// Scale and center the selected layer to fit the active composition bounds (AE Ctrl+Alt+F).
    pub(crate) fn fit_to_comp(&mut self) -> bool {
        self.fit_to_comp_mode(FitToCompMode::Both)
    }

    pub(crate) fn fit_to_comp_width(&mut self) -> bool {
        self.fit_to_comp_mode(FitToCompMode::Width)
    }

    pub(crate) fn fit_to_comp_height(&mut self) -> bool {
        self.fit_to_comp_mode(FitToCompMode::Height)
    }

    fn fit_to_comp_mode(&mut self, mode: FitToCompMode) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let frame = self.current_frame;
        let (comp_w, comp_h, (layer_w, layer_h), centered_origin) = {
            let comp = self.project_model.active_composition();
            let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id && !l.locked) else {
                return false;
            };
            let (dims, centered) = layer_gizmo_dimensions(comp, layer, frame);
            (comp.width.max(1), comp.height.max(1), dims, centered)
        };
        let target_anc = if centered_origin {
            [0.0_f32, 0.0_f32]
        } else {
            [layer_w as f32 * 0.5, layer_h as f32 * 0.5]
        };
        let sx = (f64::from(comp_w) / layer_w.max(1.0) * 100.0) as f32;
        let sy = (f64::from(comp_h) / layer_h.max(1.0) * 100.0) as f32;
        let scale = match mode {
            FitToCompMode::Both => [sx, sy],
            FitToCompMode::Width => [sx, sx],
            FitToCompMode::Height => [sy, sy],
        };
        let center_pos = [comp_w as f32 * 0.5, comp_h as f32 * 0.5];
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        set_vec2_prop(&mut layer.transform.anchor_point, frame, target_anc);
        set_vec2_prop(&mut layer.transform.position, frame, center_pos);
        set_vec2_prop(&mut layer.transform.scale, frame, scale);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Slide the selected layer (keeping duration & shifting keyframes) so its in or out aligns with playhead.
    pub(crate) fn slide_layer_to_playhead(&mut self, align_out: bool) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let frame = self.current_frame;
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
        let next_in = if align_out {
            frame.saturating_sub(len).min(duration.saturating_sub(1))
        } else {
            frame.min(duration.saturating_sub(1))
        };
        let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
        if layer.move_timeline_range(next_in, next_out) {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            true
        } else {
            false
        }
    }

    /// Unlock all layers in the active composition.
    pub(crate) fn unlock_all_layers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let mut unlocked = 0usize;
        for layer in &mut comp.layers {
            if layer.locked {
                layer.locked = false;
                unlocked += 1;
            }
        }
        if unlocked > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        unlocked
    }

    /// Reset the selected layer's transform (anchor, position, scale, rotation, opacity) to comp defaults.
    pub(crate) fn reset_layer_transform(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let frame = self.current_frame;
        let (comp_w, comp_h, (layer_w, layer_h), centered_origin) = {
            let comp = self.project_model.active_composition();
            let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id && !l.locked) else {
                return false;
            };
            let (dims, centered) = layer_gizmo_dimensions(comp, layer, frame);
            (comp.width.max(1), comp.height.max(1), dims, centered)
        };
        let target_anc = if centered_origin {
            [0.0_f32, 0.0_f32]
        } else {
            [layer_w as f32 * 0.5, layer_h as f32 * 0.5]
        };
        let center_pos = [comp_w as f32 * 0.5, comp_h as f32 * 0.5];
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        set_vec2_prop(&mut layer.transform.anchor_point, frame, target_anc);
        set_vec2_prop(&mut layer.transform.position, frame, center_pos);
        set_vec2_prop(&mut layer.transform.scale, frame, [100.0, 100.0]);
        set_scalar_prop(&mut layer.transform.rotation, frame, 0.0);
        set_scalar_prop(&mut layer.transform.opacity, frame, 100.0);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Solo only the selected layer (AE Alt+Solo); if already exclusively soloed, unsolo all.
    pub(crate) fn solo_selected_layer_exclusive(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        if !comp.layers.iter().any(|l| l.id == layer_id) {
            return false;
        }
        let already_exclusive =
            comp.layers
                .iter()
                .all(|l| if l.id == layer_id { l.solo } else { !l.solo });
        for layer in &mut comp.layers {
            layer.solo = !already_exclusive && layer.id == layer_id;
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Clear `solo` on every layer in the active composition.
    pub(crate) fn unsolo_all_layers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if layer.solo {
                layer.solo = false;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Restore `visible = true` on every layer in the active composition.
    pub(crate) fn show_all_layers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.visible {
                layer.visible = true;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Move playhead to the selected layer's in_frame (`I`) or out_frame (`O`).
    pub(crate) fn jump_to_layer_edge(&mut self, to_out: bool) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let comp = self.project_model.active_composition();
        let last = comp.duration_frames.saturating_sub(1);
        let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id) else {
            return false;
        };
        let target = if to_out {
            layer.out_frame
        } else {
            layer.in_frame
        }
        .min(last);
        self.current_frame = target;
        self.current_time = format_timecode(target, self.project_fps);
        true
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FitToCompMode {
    Both,
    Width,
    Height,
}

fn set_scalar_prop(prop: &mut kagari_vfx::core::property::Animatable<f32>, frame: u32, value: f32) {
    match prop {
        kagari_vfx::core::property::Animatable::Constant(cur) => {
            *cur = value;
        }
        kagari_vfx::core::property::Animatable::Animated(kfs) => {
            if let Some(kf) = kfs.iter_mut().find(|k| k.frame == frame) {
                kf.value = value;
            } else {
                kfs.push(kagari_vfx::core::keyframe::Keyframe::new(
                    frame,
                    value,
                    kagari_vfx::core::keyframe::InterpolationType::Linear,
                ));
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }
}

fn set_vec2_prop(
    prop: &mut kagari_vfx::core::property::Animatable<[f32; 2]>,
    frame: u32,
    value: [f32; 2],
) {
    match prop {
        kagari_vfx::core::property::Animatable::Constant(cur) => {
            *cur = value;
        }
        kagari_vfx::core::property::Animatable::Animated(kfs) => {
            if let Some(kf) = kfs.iter_mut().find(|k| k.frame == frame) {
                kf.value = value;
            } else {
                kfs.push(kagari_vfx::core::keyframe::Keyframe::new(
                    frame,
                    value,
                    kagari_vfx::core::keyframe::InterpolationType::Linear,
                ));
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }
}
