use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

use super::super::*;

impl KagariStudio {
    /// Create a styled Text layer with Glow effect and 12F Kinetic Pop-In animation.
    pub(crate) fn create_glow_title_preset(&mut self) -> bool {
        self.add_text_layer();
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id)
        {
            layer.name = "Glow Title".to_owned();
        }
        self.add_effect("glow");
        self.apply_kinetic_pop_in();
        self.composition_settings_status =
            "ネオン・グロウタイトル (Glow + Kinetic Pop) を作成しました".to_owned();
        true
    }

    /// Bake a Ken Burns pan (+60px X) & zoom (100% -> 110%) across the layer's in..=out span.
    pub(crate) fn apply_ken_burns_pan_and_zoom(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let t0 = layer.in_frame;
        let t1 = layer.out_frame.max(t0 + 1);
        let base_pos = layer.transform.position.evaluate(t0);
        let base_scale = layer.transform.scale.evaluate(t0);

        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(
                t0,
                [base_pos[0] - 30.0, base_pos[1]],
                InterpolationType::Linear,
            ),
            Keyframe::new(
                t1,
                [base_pos[0] + 30.0, base_pos[1]],
                InterpolationType::Linear,
            ),
        ]);
        layer.transform.scale = Animatable::new_animated(vec![
            Keyframe::new(t0, base_scale, InterpolationType::Linear),
            Keyframe::new(
                t1,
                [base_scale[0] * 1.10, base_scale[1] * 1.10],
                InterpolationType::Linear,
            ),
        ]);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "Ken Burns パン＆ズーム (全尺) を適用しました".to_owned();
        true
    }

    /// Select all layers in the active composition that have at least one expression attached.
    pub(crate) fn select_layers_with_expressions(&mut self) -> usize {
        let comp = self.project_model.active_composition();
        let matched: Vec<String> = comp
            .layers
            .iter()
            .filter(|l| {
                l.transform.position_expression.is_some()
                    || l.transform.scale_expression.is_some()
                    || l.transform.rotation_expression.is_some()
                    || l.transform.opacity_expression.is_some()
                    || l.transform.anchor_point_expression.is_some()
            })
            .map(|l| l.id.clone())
            .collect();

        self.align_selected_layer_ids = matched.iter().cloned().collect();
        self.select_layer_for_editing(matched.first().cloned());
        let count = matched.len();
        self.sync_selected_layer_controls();
        self.composition_settings_status =
            format!("エクスプレッション付きレイヤーを {} 件選択しました", count);
        count
    }

    /// Enable 3D on unlocked layers and distribute them along Z-depth (-150px steps) for parallax.
    pub(crate) fn apply_3d_z_stagger_depth(&mut self, step_z: f32) -> usize {
        let t0 = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let mut idx = 0usize;
        for layer in &mut comp.layers {
            if layer.locked {
                continue;
            }
            layer.is_3d = true;
            let mut p3 = layer.transform_3d.position.evaluate(t0);
            p3[2] = -(idx as f32) * step_z;
            layer.transform_3d.position = Animatable::new_constant(p3);
            idx += 1;
        }
        if idx > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status = format!(
                "{} レイヤーを Z 軸 (-{}px 間隔) で 3D 配置しました",
                idx, step_z
            );
        }
        idx
    }

    /// Attach a Soft Bloom stack (Gaussian Blur + Glow) onto the selected layer.
    pub(crate) fn apply_soft_bloom_effect_stack(&mut self) -> bool {
        if self.selected_layer_id.is_none() {
            return false;
        }
        self.add_effect("blur");
        self.add_effect("glow");
        self.composition_settings_status = crate::ame_studio_rust_i18n::tr("ソフトブルーム (Blur + Glow) を適用しました").to_owned();
        true
    }

    /// Insert a 6F beat-sync scale punch (100% -> 118% -> 100%) at playhead without clearing existing keys.
    pub(crate) fn apply_beat_scale_pulse_6f(&mut self) -> bool {
        use kagari_vfx::core::keyframe::BezierControlPoint;

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let ease = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.25,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.80,
                speed: 0.0,
            },
            custom_bezier: Some([0.25, 0.0, 0.20, 1.0]),
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base = layer.transform.scale.evaluate(t0);
        layer
            .transform
            .scale
            .set_keyframe(Keyframe::new(t0, base, ease));
        layer.transform.scale.set_keyframe(Keyframe::new(
            t0 + 2,
            [base[0] * 1.18, base[1] * 1.18],
            ease,
        ));
        layer
            .transform
            .scale
            .set_keyframe(Keyframe::new(t0 + 6, base, ease));

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "ビート・スケールパルス (6F, +18%) を挿入しました".to_owned();
        true
    }

    /// Enable AE-style per-character Text Animator typewriter/fade-up reveal on active Text layer.
    pub(crate) fn enable_typewriter_text_animator(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter_mut().find(|l| {
            l.id == layer_id
                && !l.locked
                && matches!(
                    l.layer_type,
                    kagari_vfx::core::timeline::LayerType::Text { .. }
                )
        }) else {
            return false;
        };
        let animator = layer.text_animator.get_or_insert_with(Default::default);
        animator.enabled = true;
        animator.opacity = -100.0;
        animator.position_offset = [0.0, 24.0];
        animator.selector.start = 0.0;
        animator.selector.end = 100.0;
        animator.selector.expression = Some("linear(time, 0, 1.2, 0, 100)".to_owned());

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "文字アニメーター (タイプライター＆文字フェード登場) を適用しました".to_owned();
        true
    }

    /// Create a Lower Third telop rig (backplate Solid + parented Text layer with 16F slide-in).
    pub(crate) fn create_lower_third_rig(&mut self) -> bool {
        self.add_solid_layer();
        let Some(plate_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let (comp_w, comp_h) = {
            let comp = self.project_model.active_composition_mut();
            let (w, h) = (comp.width as f32, comp.height as f32);
            if let Some(plate) = comp.layers.iter_mut().find(|l| l.id == plate_id) {
                plate.name = "Lower Third Plate".to_owned();
                plate.transform.scale = Animatable::new_constant([42.0, 11.0]);
                plate.transform.position = Animatable::new_constant([w * 0.28, h * 0.82]);
            }
            (w, h)
        };
        self.apply_slide_up_snap_in();

        self.add_text_layer();
        let Some(text_id) = self.selected_layer_id.clone() else {
            return false;
        };
        if let Some(text) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == text_id)
        {
            text.name = "Lower Third Title".to_owned();
            text.parent_id = Some(plate_id);
            text.transform.position = Animatable::new_constant([0.0, 0.0]);
        }
        let _ = (t0, comp_w, comp_h);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "ローワーサード・テロップリグ (プレート＋文字親子付け) を作成しました".to_owned();
        true
    }

    /// Bake a 16F rotational spin-in (-90 deg -> 0 deg + 0% -> 100% scale & opacity) at playhead.
    pub(crate) fn apply_spin_in_16f(&mut self) -> bool {
        use kagari_vfx::core::keyframe::BezierControlPoint;

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let t1 = t0 + 16;
        let ease = InterpolationType::Bezier {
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
        let base_rot = layer.transform.rotation.evaluate(t0);
        let base_scale = layer.transform.scale.evaluate(t0);
        let target_op = layer.transform.opacity.evaluate(t0).max(1.0);

        layer.transform.rotation = Animatable::new_animated(vec![
            Keyframe::new(t0, base_rot - 90.0, ease),
            Keyframe::new(t1, base_rot, ease),
        ]);
        layer.transform.scale = Animatable::new_animated(vec![
            Keyframe::new(t0, [0.0, 0.0], ease),
            Keyframe::new(t1, base_scale, ease),
        ]);
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(t0, 0.0, ease),
            Keyframe::new(t1, target_op, ease),
        ]);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = crate::ame_studio_rust_i18n::tr("スピンイン登場 (16F, -90°) を適用しました").to_owned();
        true
    }
}
