use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

use super::super::*;

fn make_bezier(in_inf: f32, out_inf: f32) -> InterpolationType {
    let in_clamped = in_inf.clamp(0.01, 1.0);
    let out_clamped = out_inf.clamp(0.01, 1.0);
    InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: out_clamped,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            influence: in_clamped,
            speed: 0.0,
        },
        custom_bezier: Some([out_clamped, 0.0, 1.0 - in_clamped, 1.0]),
    }
}

fn update_track_influence<T: Clone>(
    track: &mut Animatable<T>,
    layer_id: &str,
    selected_frames: &std::collections::BTreeSet<(String, u32)>,
    only_selected: bool,
    interp: InterpolationType,
) -> usize {
    let Some(kfs) = track.keyframes_mut() else {
        return 0;
    };
    let mut updated = 0usize;
    for kf in kfs.iter_mut() {
        if !only_selected || selected_frames.contains(&(layer_id.to_owned(), kf.frame)) {
            kf.interpolation = interp;
            updated += 1;
        }
    }
    updated
}

impl KagariStudio {
    /// Apply AE-style Keyframe Velocity influence (%) to selected keyframes (or all on selected layer).
    pub(crate) fn apply_keyframe_velocity_influence(
        &mut self,
        incoming_pct: f32,
        outgoing_pct: f32,
    ) -> usize {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let only_selected = !self.selected_keyframe_frames.is_empty();
        let selected_frames = self.selected_keyframe_frames.clone();
        let interp = make_bezier(incoming_pct / 100.0, outgoing_pct / 100.0);

        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return 0;
        };

        let mut updated = 0usize;
        updated += update_track_influence(
            &mut layer.transform.position,
            &layer_id,
            &selected_frames,
            only_selected,
            interp,
        );
        updated += update_track_influence(
            &mut layer.transform.scale,
            &layer_id,
            &selected_frames,
            only_selected,
            interp,
        );
        updated += update_track_influence(
            &mut layer.transform.anchor_point,
            &layer_id,
            &selected_frames,
            only_selected,
            interp,
        );
        updated += update_track_influence(
            &mut layer.transform.rotation,
            &layer_id,
            &selected_frames,
            only_selected,
            interp,
        );
        updated += update_track_influence(
            &mut layer.transform.opacity,
            &layer_id,
            &selected_frames,
            only_selected,
            interp,
        );

        if updated > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status = format!(
                "キーフレーム影響度を設定しました (In {}% / Out {}%, {} 件)",
                incoming_pct.round() as i32,
                outgoing_pct.round() as i32,
                updated
            );
        }
        updated
    }

    /// Bake a snappy AE overshoot pop-in scale animation (0% -> 112% -> 96% -> 100%) at playhead.
    pub(crate) fn apply_overshoot_pop_scale(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let ease = make_bezier(0.75, 0.75);
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base = layer.transform.scale.evaluate(t0);
        let keys = vec![
            Keyframe::new(t0, [0.0, 0.0], ease),
            Keyframe::new(t0 + 10, [base[0] * 1.12, base[1] * 1.12], ease),
            Keyframe::new(t0 + 15, [base[0] * 0.96, base[1] * 0.96], ease),
            Keyframe::new(t0 + 20, base, ease),
        ];
        layer.transform.scale = Animatable::new_animated(keys);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "オーバースート・ポップ (Scale) を適用しました".to_owned();
        true
    }

    /// Bake a snappy title slide-up + opacity fade-in (16F, 85% influence) at playhead.
    pub(crate) fn apply_slide_up_snap_in(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let t1 = t0 + 16;
        let snap = make_bezier(0.85, 0.25);
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let target_pos = layer.transform.position.evaluate(t0);
        let target_op = layer.transform.opacity.evaluate(t0).max(1.0);
        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(t0, [target_pos[0], target_pos[1] + 80.0], snap),
            Keyframe::new(t1, target_pos, snap),
        ]);
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(t0, 0.0, snap),
            Keyframe::new(t1, target_op, snap),
        ]);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "スライドアップ・スナップイン (16F) を適用しました".to_owned();
        true
    }

    /// Redistribute intermediate 2D Position keyframes by Euclidean arc length (AE Rove Across Time).
    pub(crate) fn rove_position_2d_across_time(&mut self) -> bool {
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
        let Some(kfs) = layer.transform.position.keyframes_mut() else {
            return false;
        };
        if kfs.len() < 3 {
            return false;
        }
        kfs.sort_by_key(|k| k.frame);
        let t_start = kfs[0].frame;
        let t_end = kfs[kfs.len() - 1].frame;
        if t_end <= t_start {
            return false;
        }

        let mut cumulative = Vec::with_capacity(kfs.len());
        cumulative.push(0.0f64);
        for i in 1..kfs.len() {
            let dx = (kfs[i].value[0] - kfs[i - 1].value[0]) as f64;
            let dy = (kfs[i].value[1] - kfs[i - 1].value[1]) as f64;
            let dist = dx.hypot(dy);
            cumulative.push(cumulative[i - 1] + dist);
        }
        let total_len = *cumulative.last().unwrap_or(&0.0);
        if total_len <= 1e-6 {
            return false;
        }
        let span = (t_end - t_start) as f64;
        for i in 1..(kfs.len() - 1) {
            let ratio = cumulative[i] / total_len;
            kfs[i].frame = t_start + (ratio * span).round() as u32;
        }
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "Position キーフレームを 2D 弧長で時間ロービングしました".to_owned();
        true
    }

    /// Bake a gravity drop + 2-bounce landing animation onto Position at playhead (30F).
    pub(crate) fn apply_gravity_bounce_landing(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let accel = make_bezier(0.15, 0.70);
        let decel = make_bezier(0.75, 0.25);
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let ground = layer.transform.position.evaluate(t0);
        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(t0, [ground[0], ground[1] - 240.0], accel),
            Keyframe::new(t0 + 12, ground, decel),
            Keyframe::new(t0 + 18, [ground[0], ground[1] - 54.0], accel),
            Keyframe::new(t0 + 24, ground, decel),
            Keyframe::new(t0 + 27, [ground[0], ground[1] - 14.0], accel),
            Keyframe::new(t0 + 30, ground, decel),
        ]);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "重力バウンス着地 (Position 30F) を適用しました".to_owned();
        true
    }
}
