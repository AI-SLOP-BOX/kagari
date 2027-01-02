use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::timeline::{Layer, LayerType};

use super::super::*;

impl KagariStudio {
    /// Create a 3D Camera parented to a new 3D Null Controller (AE Pro Camera Rig).
    pub(crate) fn create_3d_camera_rig(&mut self) -> bool {
        self.add_scene_camera();
        let Some(cam_layer_id) = self.selected_layer_id.clone() else {
            return false;
        };

        let comp = self.project_model.active_composition_mut();
        let null_id = comp.next_layer_id("cam_rig_null");
        let mut null_layer = Layer::new(
            null_id.clone(),
            "Camera Rig Null".to_owned(),
            LayerType::Null,
            comp.duration_frames,
        );
        null_layer.is_3d = true;
        null_layer.transform.position =
            Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);

        if let Some(cam) = comp.layers.iter_mut().find(|l| l.id == cam_layer_id) {
            cam.parent_id = Some(null_id.clone());
        }
        let cam_pos = comp
            .layers
            .iter()
            .position(|l| l.id == cam_layer_id)
            .unwrap_or(0);
        comp.layers.insert(cam_pos, null_layer);

        self.select_layer_for_editing(Some(null_id));
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "3D カメラ＋Null コントローラーリグを作成しました".to_owned();
        true
    }

    /// Snap unlocked layers sequentially onto composition markers (beat-synced auto montage).
    pub(crate) fn sequence_layers_to_comp_markers(&mut self) -> usize {
        let comp = self.project_model.active_composition_mut();
        if comp.markers.is_empty() {
            return 0;
        }
        let mut marker_frames: Vec<u32> = comp.markers.iter().map(|m| m.frame).collect();
        marker_frames.sort_unstable();
        marker_frames.dedup();

        let mut placed = 0usize;
        for layer in &mut comp.layers {
            if layer.locked {
                continue;
            }
            if placed >= marker_frames.len() {
                break;
            }
            let new_in = marker_frames[placed];
            let next_out = marker_frames
                .get(placed + 1)
                .copied()
                .unwrap_or(comp.duration_frames)
                .max(new_in + 1);
            let delta = new_in as i64 - layer.in_frame as i64;
            layer.in_frame = new_in;
            layer.out_frame = next_out;
            if delta != 0 {
                let shift_vec2 = |track: &mut Animatable<[f32; 2]>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = (kf.frame as i64 + delta).max(0) as u32;
                        }
                    }
                };
                let shift_f32 = |track: &mut Animatable<f32>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = (kf.frame as i64 + delta).max(0) as u32;
                        }
                    }
                };
                shift_vec2(&mut layer.transform.position);
                shift_vec2(&mut layer.transform.scale);
                shift_vec2(&mut layer.transform.anchor_point);
                shift_f32(&mut layer.transform.rotation);
                shift_f32(&mut layer.transform.opacity);
            }
            placed += 1;
        }
        if placed > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status =
                format!("{} レイヤーをビートマーカーへ音ハメ配置しました", placed);
        }
        placed
    }

    /// Bake a 12F kinetic pop-in (Scale 75%->104%->100%, Position +28px->0, Opacity 0%->100%).
    pub(crate) fn apply_kinetic_pop_in(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let snap = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.25,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.85,
                speed: 0.0,
            },
            custom_bezier: Some([0.25, 0.0, 0.15, 1.0]),
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base_pos = layer.transform.position.evaluate(t0);
        let base_scale = layer.transform.scale.evaluate(t0);
        let target_op = layer.transform.opacity.evaluate(t0).max(1.0);

        layer.transform.scale = Animatable::new_animated(vec![
            Keyframe::new(t0, [base_scale[0] * 0.75, base_scale[1] * 0.75], snap),
            Keyframe::new(t0 + 8, [base_scale[0] * 1.04, base_scale[1] * 1.04], snap),
            Keyframe::new(t0 + 12, base_scale, snap),
        ]);
        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(t0, [base_pos[0], base_pos[1] + 28.0], snap),
            Keyframe::new(t0 + 12, base_pos, snap),
        ]);
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(t0, 0.0, snap),
            Keyframe::new(t0 + 8, target_op, snap),
        ]);

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "キネティック・ポップイン (12F) を適用しました".to_owned();
        true
    }

    /// Bake a 12F cyberpunk glitch-flicker reveal (stepped Opacity flicker + horizontal Position jitter).
    pub(crate) fn apply_glitch_flicker_in(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base_pos = layer.transform.position.evaluate(t0);
        let target_op = layer.transform.opacity.evaluate(t0).max(1.0);

        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(t0, 0.0, InterpolationType::Hold),
            Keyframe::new(t0 + 2, target_op, InterpolationType::Hold),
            Keyframe::new(t0 + 4, target_op * 0.15, InterpolationType::Hold),
            Keyframe::new(t0 + 6, target_op, InterpolationType::Hold),
            Keyframe::new(t0 + 8, target_op * 0.3, InterpolationType::Hold),
            Keyframe::new(t0 + 10, target_op, InterpolationType::Hold),
        ]);
        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(
                t0,
                [base_pos[0] + 18.0, base_pos[1]],
                InterpolationType::Hold,
            ),
            Keyframe::new(
                t0 + 3,
                [base_pos[0] - 12.0, base_pos[1]],
                InterpolationType::Hold,
            ),
            Keyframe::new(
                t0 + 6,
                [base_pos[0] + 6.0, base_pos[1]],
                InterpolationType::Hold,
            ),
            Keyframe::new(t0 + 9, base_pos, InterpolationType::Hold),
        ]);

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "グリッチ・フリッカーイン (12F) を適用しました".to_owned();
        true
    }

    /// Fit work area to the bounding span of all layers in the active composition.
    pub(crate) fn fit_work_area_to_all_layers(&mut self) -> Option<(u32, u32)> {
        let comp = self.project_model.active_composition();
        if comp.layers.is_empty() {
            return None;
        }
        let min_in = comp.layers.iter().map(|l| l.in_frame).min()?;
        let max_out = comp
            .layers
            .iter()
            .map(|l| l.out_frame)
            .max()?
            .min(comp.duration_frames);
        if max_out <= min_in {
            return None;
        }
        self.playback_range = Some((min_in, max_out));
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = format!(
            "ワークエリアを全レイヤー範囲 ({}..{}) に合わせました",
            min_in, max_out
        );
        Some((min_in, max_out))
    }

    /// Move selected layer one slot forward (up in AE stack, earlier index) or backward.
    pub(crate) fn move_selected_layer_step(&mut self, forward: bool) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(idx) = comp.layers.iter().position(|l| l.id == layer_id) else {
            return false;
        };
        if forward {
            if idx == 0 {
                return false;
            }
            comp.layers.swap(idx, idx - 1);
        } else {
            if idx + 1 >= comp.layers.len() {
                return false;
            }
            comp.layers.swap(idx, idx + 1);
        }
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = if forward {
            "レイヤーを 1 つ前面へ移動しました".to_owned()
        } else {
            "レイヤーを 1 つ背面へ移動しました".to_owned()
        };
        true
    }

    /// Un-precompose (extract) a selected PreComp layer's inner layers back into the parent comp.
    pub(crate) fn unprecompose_selected_layer(&mut self) -> usize {
        use std::collections::HashMap;

        let Some(selected_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(pre_idx) = comp.layers.iter().position(|l| l.id == selected_id) else {
            return 0;
        };
        let (comp_id, pre_in, pre_parent) = match &comp.layers[pre_idx].layer_type {
            LayerType::PreComp { comp_id } => (
                comp_id.clone(),
                comp.layers[pre_idx].in_frame,
                comp.layers[pre_idx].parent_id.clone(),
            ),
            _ => return 0,
        };
        let Some(sub_pos) = comp.sub_compositions.iter().position(|c| c.id == comp_id) else {
            return 0;
        };
        let sub_comp = comp.sub_compositions.remove(sub_pos);
        if sub_comp.layers.is_empty() {
            comp.layers.remove(pre_idx);
            let next_id = comp.layers.first().map(|l| l.id.clone());
            self.select_layer_for_editing(next_id);
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            return 0;
        }

        let mut id_map: HashMap<String, String> = HashMap::with_capacity(sub_comp.layers.len());
        for l in &sub_comp.layers {
            id_map.insert(l.id.clone(), comp.next_layer_id("unpre"));
        }

        let mut extracted = Vec::with_capacity(sub_comp.layers.len());
        for mut l in sub_comp.layers {
            l.id = id_map.get(&l.id).cloned().unwrap_or(l.id);
            l.in_frame = l.in_frame.saturating_add(pre_in);
            l.out_frame = l.out_frame.saturating_add(pre_in);
            if pre_in > 0 {
                let shift_vec2 = |track: &mut Animatable<[f32; 2]>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = kf.frame.saturating_add(pre_in);
                        }
                    }
                };
                let shift_f32 = |track: &mut Animatable<f32>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = kf.frame.saturating_add(pre_in);
                        }
                    }
                };
                shift_vec2(&mut l.transform.position);
                shift_vec2(&mut l.transform.scale);
                shift_vec2(&mut l.transform.anchor_point);
                shift_f32(&mut l.transform.rotation);
                shift_f32(&mut l.transform.opacity);
            }
            l.parent_id = match l.parent_id {
                Some(pid) => id_map.get(&pid).cloned().or(pre_parent.clone()),
                None => pre_parent.clone(),
            };
            extracted.push(l);
        }

        let count = extracted.len();
        let first_id = extracted.first().map(|l| l.id.clone());
        comp.layers.remove(pre_idx);
        for (offset, l) in extracted.into_iter().enumerate() {
            comp.layers.insert(pre_idx + offset, l);
        }
        self.select_layer_for_editing(first_id);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            format!("プリコンポーズを展開しました ({} レイヤー)", count);
        count
    }

    /// Apply symmetric fade-in and fade-out opacity ramps (15F) at the selected layer's in/out points.
    pub(crate) fn apply_auto_fade_in_out(&mut self, fade_frames: u32) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let ease = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.35,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.65,
                speed: 0.0,
            },
            custom_bezier: Some([0.35, 0.0, 0.35, 1.0]),
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let in_f = layer.in_frame;
        let out_f = layer.out_frame;
        let span = out_f.saturating_sub(in_f);
        if span < 2 {
            return false;
        }
        let d = fade_frames.min(span / 2).max(1);
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(in_f, 0.0, ease),
            Keyframe::new(in_f + d, 100.0, ease),
            Keyframe::new(out_f - d, 100.0, ease),
            Keyframe::new(out_f, 0.0, ease),
        ]);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            format!("両端フェードイン・アウト ({}F) を適用しました", d);
        true
    }

    /// Extend selected layer out_frame to comp duration and attach LoopOut to animated channels.
    pub(crate) fn loop_selected_layer_to_comp(&mut self) -> bool {
        use kagari_vfx::core::timeline::Expression;

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let comp_dur = comp.duration_frames;
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        if layer.out_frame < comp_dur {
            layer.out_frame = comp_dur;
        }
        if layer.transform.position.keyframes().is_some() {
            layer.transform.position_expression = Some(Expression::LoopOut);
        }
        if layer.transform.scale.keyframes().is_some() {
            layer.transform.scale_expression = Some(Expression::LoopOut);
        }
        if layer.transform.rotation.keyframes().is_some() {
            layer.transform.rotation_expression = Some(Expression::LoopOut);
        }
        if layer.transform.opacity.keyframes().is_some() {
            layer.transform.opacity_expression = Some(Expression::LoopOut);
        }
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "レイヤーをコンポ終端まで延長し、アニメを無限ループ化しました".to_owned();
        true
    }

    /// Create a top-level Adjustment Layer with Vignette effect attached (one-click cinematic finish).
    pub(crate) fn create_cinematic_vignette_adjustment(&mut self) -> bool {
        let comp = self.project_model.active_composition_mut();
        let id = comp.next_layer_id("adj_vignette");
        let mut adj = Layer::new(
            id.clone(),
            "Cinematic Vignette".to_owned(),
            LayerType::AdjustmentLayer,
            comp.duration_frames,
        );
        adj.is_adjustment_layer = true;
        adj.transform.position =
            Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);
        comp.layers.insert(0, adj);
        self.select_layer_for_editing(Some(id));
        self.add_effect("vignette");
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "シネマティック・ビネット調整レイヤーを作成しました".to_owned();
        true
    }

    /// Add a feathered rectangular reveal mask with a 20F expansion wipe-in on the selected layer.
    pub(crate) fn apply_mask_wipe_reveal_20f(&mut self) -> bool {
        use kagari_vfx::core::mask::Mask;

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let ease = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.30,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.80,
                speed: 0.0,
            },
            custom_bezier: Some([0.30, 0.0, 0.20, 1.0]),
        };
        let comp = self.project_model.active_composition_mut();
        let (w, h) = (comp.width as f32, comp.height as f32);
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let mask_id = format!("wipe_mask_{}", layer.masks.len() + 1);
        let mut mask = Mask::new_rect(mask_id, "Wipe Reveal".to_owned(), 0.0, 0.0, w, h);
        mask.feather = Animatable::new_constant(24.0);
        mask.expansion = Animatable::new_animated(vec![
            Keyframe::new(t0, -(w.max(h) * 0.55), ease),
            Keyframe::new(t0 + 20, 0.0, ease),
        ]);
        layer.masks.push(mask);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "フェザー付きマスク・ワイプリビール (20F) を追加しました".to_owned();
        true
    }

    /// Bake a smooth 60F cinematic slow push-in (100% -> 108% Scale) from playhead.
    pub(crate) fn apply_slow_push_in_scale(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let span = comp.fps.max(30);
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base = layer.transform.scale.evaluate(t0);
        let end_frame = (t0 + span).max(t0 + 30);
        layer.transform.scale = Animatable::new_animated(vec![
            Keyframe::new(t0, base, InterpolationType::Linear),
            Keyframe::new(
                end_frame,
                [base[0] * 1.08, base[1] * 1.08],
                InterpolationType::Linear,
            ),
        ]);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "スロー・プッシュイン (100% → 108% Scale) を適用しました".to_owned();
        true
    }
}
