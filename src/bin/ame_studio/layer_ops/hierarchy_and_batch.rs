use std::collections::{HashMap, HashSet};

use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

use super::super::*;

impl KagariStudio {
    /// Duplicate the selected layer and all of its descendants, remapping parent_id links.
    pub(crate) fn duplicate_layer_hierarchy(&mut self) -> usize {
        let Some(root_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let comp = self.project_model.active_composition_mut();
        if !comp.layers.iter().any(|l| l.id == root_id) {
            return 0;
        }

        // Collect root + all descendants via BFS
        let mut group_ids: HashSet<String> = [root_id.clone()].into_iter().collect();
        loop {
            let mut added = false;
            for l in &comp.layers {
                if !group_ids.contains(&l.id) {
                    if let Some(pid) = &l.parent_id {
                        if group_ids.contains(pid) {
                            group_ids.insert(l.id.clone());
                            added = true;
                        }
                    }
                }
            }
            if !added {
                break;
            }
        }

        let mut id_map: HashMap<String, String> = HashMap::with_capacity(group_ids.len());
        for l in &comp.layers {
            if group_ids.contains(&l.id) {
                id_map.insert(l.id.clone(), comp.next_layer_id("hier_dup"));
            }
        }

        let mut clones = Vec::with_capacity(id_map.len());
        for l in &comp.layers {
            if let Some(new_id) = id_map.get(&l.id) {
                let mut cloned = l.clone();
                cloned.id = new_id.clone();
                cloned.name = format!("{} Copy", cloned.name);
                if let Some(old_pid) = &cloned.parent_id {
                    if let Some(new_pid) = id_map.get(old_pid) {
                        cloned.parent_id = Some(new_pid.clone());
                    }
                }
                clones.push(cloned);
            }
        }

        let count = clones.len();
        let new_root_id = id_map.get(&root_id).cloned();
        let insert_pos = comp
            .layers
            .iter()
            .position(|l| l.id == root_id)
            .unwrap_or(0);
        for (offset, clone) in clones.into_iter().enumerate() {
            comp.layers.insert(insert_pos + offset, clone);
        }

        if let Some(nid) = new_root_id {
            self.select_layer_for_editing(Some(nid));
        }
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            format!("階層ごとレイヤーを複製しました ({} レイヤー)", count);
        count
    }

    /// Stagger unlocked layers by `step_frames` and apply a 12F opacity fade-in to each.
    pub(crate) fn stagger_layers_with_fade_in(
        &mut self,
        step_frames: u32,
        fade_frames: u32,
    ) -> usize {
        let ease = InterpolationType::Bezier {
            outgoing: BezierControlPoint {
                influence: 0.35,
                speed: 0.0,
            },
            incoming: BezierControlPoint {
                influence: 0.75,
                speed: 0.0,
            },
            custom_bezier: Some([0.35, 0.0, 0.25, 1.0]),
        };
        let t_base = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let mut idx_unlocked = 0u32;
        for layer in &mut comp.layers {
            if layer.locked {
                continue;
            }
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let new_in = t_base + idx_unlocked * step_frames;
            let new_out = new_in + len;
            let shift = new_in as i64 - layer.in_frame as i64;
            if shift != 0 {
                let shift_vec2 = |track: &mut Animatable<[f32; 2]>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = (kf.frame as i64 + shift).max(0) as u32;
                        }
                    }
                };
                let shift_f32 = |track: &mut Animatable<f32>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = (kf.frame as i64 + shift).max(0) as u32;
                        }
                    }
                };
                shift_vec2(&mut layer.transform.position);
                shift_vec2(&mut layer.transform.scale);
                shift_vec2(&mut layer.transform.anchor_point);
                shift_f32(&mut layer.transform.rotation);
            }
            layer.in_frame = new_in;
            layer.out_frame = new_out;
            let fade_end = (new_in + fade_frames).min(new_out);
            layer.transform.opacity = Animatable::new_animated(vec![
                Keyframe::new(new_in, 0.0, ease),
                Keyframe::new(fade_end, 100.0, ease),
            ]);
            idx_unlocked += 1;
        }
        if idx_unlocked > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status = format!(
                "{} レイヤーを {}F スタッガー＋{}F フェードイン配置しました",
                idx_unlocked, step_frames, fade_frames
            );
        }
        idx_unlocked as usize
    }

    /// Center anchor point in layer bounds and center position in composition (AE Ctrl+Alt+Home -> Ctrl+Home).
    pub(crate) fn center_anchor_and_comp(&mut self) -> bool {
        if self.selected_layer_id.is_none() {
            return false;
        }
        let _ = self.handle_action(HostAction {
            name: "center_anchor_point".to_owned(),
            value: None,
            target: None,
        });
        let _ = self.handle_action(HostAction {
            name: "center_selected_layer_in_comp".to_owned(),
            value: None,
            target: None,
        });
        self.composition_settings_status =
            "アンカーポイントを中央化し、コンポ中央へ配置しました".to_owned();
        true
    }

    /// Shift all transform keyframes on the selected layer so the earliest keyframe starts at playhead.
    pub(crate) fn shift_layer_keyframes_to_playhead(&mut self) -> i64 {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let target_frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return 0;
        };

        let mut min_frame: Option<u32> = None;
        let mut scan = |f: u32| {
            min_frame = Some(min_frame.map_or(f, |m| m.min(f)));
        };
        if let Some(kfs) = layer.transform.position.keyframes() {
            for k in kfs {
                scan(k.frame);
            }
        }
        if let Some(kfs) = layer.transform.scale.keyframes() {
            for k in kfs {
                scan(k.frame);
            }
        }
        if let Some(kfs) = layer.transform.anchor_point.keyframes() {
            for k in kfs {
                scan(k.frame);
            }
        }
        if let Some(kfs) = layer.transform.rotation.keyframes() {
            for k in kfs {
                scan(k.frame);
            }
        }
        if let Some(kfs) = layer.transform.opacity.keyframes() {
            for k in kfs {
                scan(k.frame);
            }
        }

        let Some(earliest) = min_frame else {
            return 0;
        };
        let delta = target_frame as i64 - earliest as i64;
        if delta == 0 {
            return 0;
        }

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

        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = format!(
            "キーフレーム先頭をプレイヘッドへ移動しました ({:+}F)",
            delta
        );
        delta
    }

    /// Bake a decaying 12F impact camera-shake onto Position starting at playhead.
    pub(crate) fn apply_impact_camera_shake(&mut self) -> bool {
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
        let base = layer.transform.position.evaluate(t0);
        let offsets: [(u32, [f32; 2]); 7] = [
            (0, [0.0, 0.0]),
            (2, [28.0, -18.0]),
            (4, [-22.0, 15.0]),
            (6, [14.0, -10.0]),
            (8, [-8.0, 6.0]),
            (10, [4.0, -3.0]),
            (12, [0.0, 0.0]),
        ];
        let keys = offsets
            .iter()
            .map(|(dt, d)| {
                Keyframe::new(
                    t0 + dt,
                    [base[0] + d[0], base[1] + d[1]],
                    InterpolationType::Linear,
                )
            })
            .collect();
        layer.transform.position = Animatable::new_animated(keys);
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status =
            "インパクト・カメラシェイク (12F) を適用しました".to_owned();
        true
    }

    /// Snap the selected layer's in_frame (and keyframes) to the nearest composition marker.
    pub(crate) fn snap_selected_layer_to_nearest_marker(&mut self) -> Option<u32> {
        let layer_id = self.selected_layer_id.clone()?;
        let comp = self.project_model.active_composition_mut();
        if comp.markers.is_empty() {
            return None;
        }
        let layer = comp.layers.iter().find(|l| l.id == layer_id && !l.locked)?;
        let cur_in = layer.in_frame;
        let target_marker = comp
            .markers
            .iter()
            .min_by_key(|m| m.frame.abs_diff(cur_in))?
            .frame;

        let delta = target_marker as i64 - cur_in as i64;
        let layer = comp.layers.iter_mut().find(|l| l.id == layer_id)?;
        let len = layer.out_frame.saturating_sub(layer.in_frame);
        layer.in_frame = target_marker;
        layer.out_frame = target_marker + len;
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
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = format!(
            "レイヤー開始位置を最寄りマーカー ({}F) にスナップしました",
            target_marker
        );
        Some(target_marker)
    }
}
