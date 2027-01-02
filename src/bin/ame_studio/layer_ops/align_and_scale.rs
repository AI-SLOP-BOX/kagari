use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

use super::super::*;

#[derive(Clone, Copy)]
pub(crate) enum CompAlignEdge {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
}

impl KagariStudio {
    /// Align selected layers (or active layer) to a composition edge or center axis (AE Align panel).
    pub(crate) fn align_layers_in_comp(&mut self, edge: CompAlignEdge) -> usize {
        let mut target_ids: Vec<String> = self.align_selected_layer_ids.iter().cloned().collect();
        if target_ids.is_empty() {
            if let Some(id) = self.selected_layer_id.clone() {
                target_ids.push(id);
            }
        }
        if target_ids.is_empty() {
            return 0;
        }
        let t0 = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let w = comp.width as f32;
        let h = comp.height as f32;
        let mut count = 0usize;

        for layer in &mut comp.layers {
            if layer.locked || !target_ids.iter().any(|id| id == &layer.id) {
                continue;
            }
            let cur = layer.transform.position.evaluate(t0);
            let next = match edge {
                CompAlignEdge::Left => [0.0, cur[1]],
                CompAlignEdge::CenterH => [w * 0.5, cur[1]],
                CompAlignEdge::Right => [w, cur[1]],
                CompAlignEdge::Top => [cur[0], 0.0],
                CompAlignEdge::CenterV => [cur[0], h * 0.5],
                CompAlignEdge::Bottom => [cur[0], h],
            };
            if layer.transform.position.keyframes().is_some() {
                layer.transform.position.set_keyframe(Keyframe::new(
                    t0,
                    next,
                    InterpolationType::Linear,
                ));
            } else {
                layer.transform.position = Animatable::new_constant(next);
            }
            count += 1;
        }
        if count > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status =
                format!("{} レイヤーをコンポ基準で整列しました", count);
        }
        count
    }

    /// Bake perceptually uniform Exponential Scale across 2D scale keyframes (AE Exponential Scale).
    pub(crate) fn bake_exponential_scale_2d(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t_cur = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };

        let (t0, t1, s0, s1) = match layer.transform.scale.keyframes() {
            Some(kfs) if kfs.len() >= 2 => {
                let first = &kfs[0];
                let last = &kfs[kfs.len() - 1];
                (first.frame, last.frame, first.value, last.value)
            }
            _ => {
                let cur = layer.transform.scale.evaluate(t_cur);
                let sx = cur[0].max(1.0);
                let sy = cur[1].max(1.0);
                (t_cur, t_cur + 30, [sx, sy], [sx * 4.0, sy * 4.0])
            }
        };
        if t1 <= t0 || s0[0] <= 0.0 || s0[1] <= 0.0 || s1[0] <= 0.0 || s1[1] <= 0.0 {
            return false;
        }

        let span = t1 - t0;
        let step = 2u32;
        let mut baked = Vec::new();
        let mut f = t0;
        while f < t1 {
            let u = (f - t0) as f32 / span as f32;
            let sx = s0[0] * (s1[0] / s0[0]).powf(u);
            let sy = s0[1] * (s1[1] / s0[1]).powf(u);
            baked.push(Keyframe::new(f, [sx, sy], InterpolationType::Linear));
            f += step;
        }
        baked.push(Keyframe::new(t1, s1, InterpolationType::Linear));
        layer.transform.scale = Animatable::new_animated(baked);

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "Exponential Scale (対数ズーム) をベイクしました".to_owned();
        true
    }

    /// Time-reverse all transform keyframes on the selected layer within their min..=max frame span.
    pub(crate) fn time_reverse_transform_keyframes(&mut self) -> usize {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return 0;
        };

        fn reverse_track<T: Clone>(track: &mut Animatable<T>) -> usize {
            let Some(kfs) = track.keyframes_mut() else {
                return 0;
            };
            if kfs.len() < 2 {
                return 0;
            }
            kfs.sort_by_key(|k| k.frame);
            let t_min = kfs[0].frame;
            let t_max = kfs[kfs.len() - 1].frame;
            for kf in kfs.iter_mut() {
                kf.frame = t_min + (t_max - kf.frame);
            }
            kfs.sort_by_key(|k| k.frame);
            kfs.len()
        }

        let mut total = 0usize;
        total += reverse_track(&mut layer.transform.position);
        total += reverse_track(&mut layer.transform.scale);
        total += reverse_track(&mut layer.transform.anchor_point);
        total += reverse_track(&mut layer.transform.rotation);
        total += reverse_track(&mut layer.transform.opacity);

        if total > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status =
                format!("キーフレームを時間反転しました ({} 件)", total);
        }
        total
    }

    /// Resample animated transform properties into stepped Hold keyframes (2F or 3F anime/posterize look).
    pub(crate) fn bake_stepped_hold_keyframes(&mut self, step_frames: u32) -> usize {
        let step = step_frames.max(1);
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return 0;
        };

        fn resample_hold<T: kagari_vfx::core::property::Interpolate + Clone>(
            track: &mut Animatable<T>,
            step: u32,
        ) -> usize {
            let Some((t0, t1)) = track.keyframes().and_then(|kfs| {
                if kfs.len() < 2 {
                    None
                } else {
                    let min_f = kfs.iter().map(|k| k.frame).min().unwrap_or(0);
                    let max_f = kfs.iter().map(|k| k.frame).max().unwrap_or(0);
                    (max_f > min_f).then_some((min_f, max_f))
                }
            }) else {
                return 0;
            };
            let mut baked = Vec::new();
            let mut f = t0;
            while f < t1 {
                baked.push(Keyframe::new(f, track.evaluate(f), InterpolationType::Hold));
                f += step;
            }
            baked.push(Keyframe::new(
                t1,
                track.evaluate(t1),
                InterpolationType::Hold,
            ));
            let n = baked.len();
            *track = Animatable::new_animated(baked);
            n
        }

        let mut total = 0usize;
        total += resample_hold(&mut layer.transform.position, step);
        total += resample_hold(&mut layer.transform.scale, step);
        total += resample_hold(&mut layer.transform.anchor_point, step);
        total += resample_hold(&mut layer.transform.rotation, step);
        total += resample_hold(&mut layer.transform.opacity, step);

        if total > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status =
                format!("{}F コマ打ち (Hold) へベイクしました ({} 件)", step, total);
        }
        total
    }

    /// Create a new independent composition trimmed non-destructively to the current work area.
    pub(crate) fn extract_work_area_to_new_comp(&mut self) -> bool {
        let new_id = self.project_model.next_composition_id("comp");
        let mut sub = self.project_model.active_composition().clone();
        let (wa_start, wa_end) = self
            .playback_range
            .map(|(s, e)| (s, e.min(sub.duration_frames)))
            .unwrap_or((0, sub.duration_frames));
        if wa_end <= wa_start {
            return false;
        }
        let span = wa_end - wa_start;
        sub.id = new_id;
        sub.name = format!("{} [WorkArea {}..{}]", sub.name, wa_start, wa_end);
        sub.duration_frames = span;

        let shift_vec2 = |track: &mut Animatable<[f32; 2]>| {
            if let Some(kfs) = track.keyframes_mut() {
                for kf in kfs.iter_mut() {
                    kf.frame = kf.frame.saturating_sub(wa_start);
                }
            }
        };
        let shift_f32 = |track: &mut Animatable<f32>| {
            if let Some(kfs) = track.keyframes_mut() {
                for kf in kfs.iter_mut() {
                    kf.frame = kf.frame.saturating_sub(wa_start);
                }
            }
        };

        sub.layers
            .retain(|l| l.out_frame > wa_start && l.in_frame < wa_end);
        for layer in &mut sub.layers {
            layer.in_frame = layer.in_frame.saturating_sub(wa_start);
            layer.out_frame = (layer.out_frame - wa_start).min(span);
            shift_vec2(&mut layer.transform.position);
            shift_vec2(&mut layer.transform.scale);
            shift_vec2(&mut layer.transform.anchor_point);
            shift_f32(&mut layer.transform.rotation);
            shift_f32(&mut layer.transform.opacity);
        }
        sub.markers
            .retain(|m| m.frame >= wa_start && m.frame <= wa_end);
        for marker in &mut sub.markers {
            marker.frame -= wa_start;
        }

        let new_name = sub.name.clone();
        self.project_model.compositions.push(sub);
        let new_idx = self.project_model.compositions.len() - 1;
        self.activate_composition(new_idx);
        self.playback_range = None;
        self.current_frame = 0;
        self.composition_settings_status =
            format!("ワークエリアから新規コンポを作成しました: {}", new_name);
        self.mark_project_changed();
        true
    }

    /// Bake a 1-second 360-degree linear rotation + LoopOut expression for infinite continuous spin.
    pub(crate) fn apply_continuous_spin_rotation(&mut self) -> bool {
        use kagari_vfx::core::timeline::Expression;

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let one_sec = comp.fps.max(1);
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base_rot = layer.transform.rotation.evaluate(t0);
        layer.transform.rotation = Animatable::new_animated(vec![
            Keyframe::new(t0, base_rot, InterpolationType::Linear),
            Keyframe::new(t0 + one_sec, base_rot + 360.0, InterpolationType::Linear),
        ]);
        layer.transform.rotation_expression = Some(Expression::LoopOut);

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = format!(
            "無限コンティニュアス・スピン (360°/{}F + loopOut) を適用しました",
            one_sec
        );
        true
    }

    /// Bake a smooth vertical floating-bob cycle + LoopOut expression onto Position.
    pub(crate) fn apply_floating_bob_hover(&mut self) -> bool {
        use kagari_vfx::core::keyframe::BezierControlPoint;
        use kagari_vfx::core::timeline::Expression;

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let t0 = self.current_frame;
        let ease = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.45,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.45,
                speed: 0.0,
            },
            custom_bezier: Some([0.45, 0.0, 0.55, 1.0]),
        };
        let comp = self.project_model.active_composition_mut();
        let half = comp.fps.max(2) / 2;
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        let base = layer.transform.position.evaluate(t0);
        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(t0, base, ease),
            Keyframe::new(t0 + half, [base[0], base[1] - 14.0], ease),
            Keyframe::new(t0 + half * 2, base, ease),
        ]);
        layer.transform.position_expression = Some(Expression::LoopOut);

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "フローティング・ホバー (loopOut) を適用しました".to_owned();
        true
    }

    /// Generate evenly spaced beat markers across the composition for a given BPM.
    pub(crate) fn generate_bpm_beat_markers(&mut self, bpm: f32) -> usize {
        use kagari_vfx::core::timeline::TimelineMarker;

        if bpm <= 0.0 {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let fps = comp.fps.max(1) as f32;
        let frames_per_beat = (fps * 60.0) / bpm;
        if frames_per_beat < 1.0 {
            return 0;
        }
        comp.markers.clear();
        let mut beat = 0usize;
        loop {
            let frame = (beat as f32 * frames_per_beat).round() as u32;
            if frame >= comp.duration_frames {
                break;
            }
            let is_downbeat = beat.is_multiple_of(4);
            comp.markers.push(TimelineMarker {
                frame,
                label: format!("Beat {}", beat + 1),
                color: if is_downbeat {
                    [1.0, 0.38, 0.08]
                } else {
                    [0.28, 0.72, 1.0]
                },
            });
            beat += 1;
        }
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            format!("{} BPM でビートマーカーを {} 個生成しました", bpm, beat);
        beat
    }
}
