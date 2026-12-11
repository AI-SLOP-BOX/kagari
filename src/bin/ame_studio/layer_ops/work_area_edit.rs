use super::super::*;

impl KagariStudio {
    fn work_area_bounds(&self) -> (u32, u32) {
        let comp = self.project_model.active_composition();
        self.playback_range
            .map(|(s, e)| (s, e.min(comp.duration_frames)))
            .unwrap_or((0, comp.duration_frames))
    }

    /// Lift (remove without closing the gap) all unlocked layer spans inside the work area.
    pub(crate) fn lift_work_area(&mut self) -> usize {
        let (wa_start, wa_end) = self.work_area_bounds();
        if wa_end <= wa_start {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let old_layers = std::mem::take(&mut comp.layers);
        let mut new_layers = Vec::with_capacity(old_layers.len());
        let mut affected = 0usize;

        for mut layer in old_layers {
            if layer.locked || layer.out_frame <= wa_start || layer.in_frame >= wa_end {
                new_layers.push(layer);
                continue;
            }
            affected += 1;
            if layer.in_frame < wa_start && layer.out_frame > wa_end {
                let mut right = layer.clone();
                right.id = comp.next_layer_id("lift_split");
                right.name = format!("{} [2]", layer.name);
                right.in_frame = wa_end;
                layer.out_frame = wa_start;
                new_layers.push(layer);
                new_layers.push(right);
            } else if layer.in_frame < wa_start {
                layer.out_frame = wa_start;
                new_layers.push(layer);
            } else if layer.out_frame > wa_end {
                layer.in_frame = wa_end;
                new_layers.push(layer);
            }
        }
        comp.layers = new_layers;
        if affected > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status =
                format!("ワークエリアをリフトしました ({} レイヤー)", affected);
        }
        affected
    }

    /// Extract (remove and ripple-shift following layers/markers left) the work area span.
    pub(crate) fn extract_work_area(&mut self) -> usize {
        let (wa_start, wa_end) = self.work_area_bounds();
        if wa_end <= wa_start {
            return 0;
        }
        let delta = wa_end - wa_start;
        let affected = self.lift_work_area();
        let comp = self.project_model.active_composition_mut();
        let mut shifted = 0usize;
        for layer in &mut comp.layers {
            if layer.locked {
                continue;
            }
            if layer.in_frame >= wa_end {
                layer.in_frame = layer.in_frame.saturating_sub(delta);
                layer.out_frame = layer.out_frame.saturating_sub(delta);
                if let Some(kfs) = layer.transform.position.keyframes_mut() {
                    for kf in kfs {
                        kf.frame = kf.frame.saturating_sub(delta);
                    }
                }
                if let Some(kfs) = layer.transform.scale.keyframes_mut() {
                    for kf in kfs {
                        kf.frame = kf.frame.saturating_sub(delta);
                    }
                }
                if let Some(kfs) = layer.transform.rotation.keyframes_mut() {
                    for kf in kfs {
                        kf.frame = kf.frame.saturating_sub(delta);
                    }
                }
                if let Some(kfs) = layer.transform.opacity.keyframes_mut() {
                    for kf in kfs {
                        kf.frame = kf.frame.saturating_sub(delta);
                    }
                }
                if let Some(kfs) = layer.transform.anchor_point.keyframes_mut() {
                    for kf in kfs {
                        kf.frame = kf.frame.saturating_sub(delta);
                    }
                }
                shifted += 1;
            }
        }
        for marker in &mut comp.markers {
            if marker.frame >= wa_end {
                marker.frame = marker.frame.saturating_sub(delta);
            }
        }
        if comp.duration_frames > delta + 1 {
            comp.duration_frames -= delta;
        }
        self.current_frame = wa_start.min(comp.duration_frames.saturating_sub(1));
        self.playback_range = None;
        self.sync_selected_layer_controls();
        self.mark_project_changed();
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.composition_settings_status = format!(
            "ワークエリアを抽出しました (-{}F, {} レイヤー移動)",
            delta, shifted
        );
        affected + shifted
    }

    /// Sequence unlocked layers end-to-end with an overlap and automatic opacity cross-dissolve.
    pub(crate) fn sequence_layers_with_crossfade(&mut self, overlap_frames: u32) -> usize {
        use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
        use kagari_vfx::core::property::Animatable;

        let comp = self.project_model.active_composition_mut();
        let mut cursor: Option<u32> = None;
        let mut count = 0usize;

        for idx in 0..comp.layers.len() {
            if comp.layers[idx].locked {
                continue;
            }
            let len = comp.layers[idx]
                .out_frame
                .saturating_sub(comp.layers[idx].in_frame)
                .max(1);
            let old_in = comp.layers[idx].in_frame;
            let eff_overlap = overlap_frames.min(len.saturating_sub(1));

            let new_in = match cursor {
                None => old_in,
                Some(prev_out) => prev_out.saturating_sub(eff_overlap),
            };
            let new_out = new_in + len;
            let shift = new_in as i64 - old_in as i64;
            if shift != 0 {
                let shift_track_f32 = |track: &mut Animatable<f32>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = (kf.frame as i64 + shift).max(0) as u32;
                        }
                    }
                };
                let shift_track_vec2 = |track: &mut Animatable<[f32; 2]>| {
                    if let Some(kfs) = track.keyframes_mut() {
                        for kf in kfs {
                            kf.frame = (kf.frame as i64 + shift).max(0) as u32;
                        }
                    }
                };
                shift_track_vec2(&mut comp.layers[idx].transform.position);
                shift_track_vec2(&mut comp.layers[idx].transform.scale);
                shift_track_vec2(&mut comp.layers[idx].transform.anchor_point);
                shift_track_f32(&mut comp.layers[idx].transform.rotation);
                shift_track_f32(&mut comp.layers[idx].transform.opacity);
            }
            comp.layers[idx].in_frame = new_in;
            comp.layers[idx].out_frame = new_out;

            if let Some(prev_out) = cursor {
                if eff_overlap > 0 && prev_out > new_in {
                    // Fade in current layer across [new_in, prev_out]
                    let kfs = comp.layers[idx].transform.opacity.keyframes_mut();
                    match kfs {
                        Some(vec) => {
                            vec.retain(|k| k.frame < new_in || k.frame > prev_out);
                            vec.push(Keyframe::new(new_in, 0.0, InterpolationType::Linear));
                            vec.push(Keyframe::new(prev_out, 100.0, InterpolationType::Linear));
                            vec.sort_by_key(|k| k.frame);
                        }
                        None => {
                            comp.layers[idx].transform.opacity = Animatable::new_animated(vec![
                                Keyframe::new(new_in, 0.0, InterpolationType::Linear),
                                Keyframe::new(prev_out, 100.0, InterpolationType::Linear),
                            ]);
                        }
                    }
                    // Fade out previous unlocked layer across [new_in, prev_out]
                    if let Some(prev) = comp.layers[..idx].iter_mut().rev().find(|l| !l.locked) {
                        match prev.transform.opacity.keyframes_mut() {
                            Some(vec) => {
                                vec.retain(|k| k.frame < new_in || k.frame > prev_out);
                                vec.push(Keyframe::new(new_in, 100.0, InterpolationType::Linear));
                                vec.push(Keyframe::new(prev_out, 0.0, InterpolationType::Linear));
                                vec.sort_by_key(|k| k.frame);
                            }
                            None => {
                                prev.transform.opacity = Animatable::new_animated(vec![
                                    Keyframe::new(new_in, 100.0, InterpolationType::Linear),
                                    Keyframe::new(prev_out, 0.0, InterpolationType::Linear),
                                ]);
                            }
                        }
                    }
                }
            }
            cursor = Some(new_out);
            count += 1;
        }
        if count > 0 {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.preview_revision = self.preview_revision.wrapping_add(1);
            self.composition_settings_status = format!(
                "{} レイヤーを {}F クロスフェードでシーケンス配置しました",
                count, overlap_frames
            );
        }
        count
    }
}
