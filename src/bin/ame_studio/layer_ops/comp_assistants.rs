use super::*;
use kagari_vfx::core::auto_orient::AutoOrientMode;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::timeline::BlendMode;

impl KagariStudio {
    fn selected_target_id_set(&self) -> std::collections::HashSet<String> {
        let mut ids: std::collections::HashSet<String> =
            self.align_selected_layer_ids.iter().cloned().collect();
        if let Some(id) = &self.selected_layer_id {
            ids.insert(id.clone());
        }
        ids
    }

    /// Add a 15-frame opacity fade-in (`0% -> 100%`) at the selected unlocked layer's in-point.
    pub(crate) fn fade_in_selected_layer_opacity(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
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
        let start = layer.in_frame;
        let end = start.saturating_add(15).min(layer.out_frame.max(start + 1));
        if matches!(
            layer.transform.opacity,
            kagari_vfx::core::property::Animatable::Constant(_)
        ) {
            layer.transform.opacity = kagari_vfx::core::property::Animatable::new_animated(vec![
                Keyframe::new(start, 0.0, InterpolationType::Linear),
                Keyframe::new(end, 100.0, InterpolationType::Linear),
            ]);
        } else {
            layer.transform.opacity.set_keyframe(Keyframe::new(
                start,
                0.0,
                InterpolationType::Linear,
            ));
            layer.transform.opacity.set_keyframe(Keyframe::new(
                end,
                100.0,
                InterpolationType::Linear,
            ));
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Add a 15-frame opacity fade-out (`100% -> 0%`) at the selected unlocked layer's out-point.
    pub(crate) fn fade_out_selected_layer_opacity(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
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
        let end = layer.out_frame;
        let start = end.saturating_sub(15).max(layer.in_frame);
        let start = if start >= end {
            end.saturating_sub(1)
        } else {
            start
        };
        if let kagari_vfx::core::property::Animatable::Constant(cur) = layer.transform.opacity {
            layer.transform.opacity = kagari_vfx::core::property::Animatable::new_animated(vec![
                Keyframe::new(start, cur, InterpolationType::Linear),
                Keyframe::new(end, 0.0, InterpolationType::Linear),
            ]);
        } else {
            layer.transform.opacity.set_keyframe(Keyframe::new(
                start,
                100.0,
                InterpolationType::Linear,
            ));
            layer.transform.opacity.set_keyframe(Keyframe::new(
                end,
                0.0,
                InterpolationType::Linear,
            ));
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Reset blend mode to `Normal` on all selected unlocked layers.
    pub(crate) fn reset_selected_layer_blend_mode(&mut self) -> usize {
        let targets = self.selected_target_id_set();
        if targets.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked && targets.contains(&layer.id) && layer.blend_mode != BlendMode::Normal
            {
                layer.blend_mode = BlendMode::Normal;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Toggle Auto-Orient between `Off` and `OrientAlongPath` on the selected unlocked layer.
    pub(crate) fn toggle_auto_orient_along_path(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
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
        layer.auto_orient = match layer.auto_orient {
            AutoOrientMode::Off => AutoOrientMode::OrientAlongPath,
            _ => AutoOrientMode::Off,
        };
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Hide all currently selected layers (`visible = false`).
    pub(crate) fn hide_selected_layers(&mut self) -> usize {
        let targets = self.selected_target_id_set();
        if targets.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if targets.contains(&layer.id) && layer.visible {
                layer.visible = false;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Lock all currently selected layers (`locked = true`).
    pub(crate) fn lock_selected_layers(&mut self) -> usize {
        let targets = self.selected_target_id_set();
        if targets.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if targets.contains(&layer.id) && !layer.locked {
                layer.locked = true;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Select all keyframes across all animated properties on the selected layer.
    pub(crate) fn select_all_layer_keyframes(&mut self) -> usize {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
        else {
            return 0;
        };
        let mut frames = Vec::new();
        for prop in TimelinePropKind::ALL {
            frames.extend(layer_prop_keyframes(layer, prop));
        }
        if let Some(tr) = &layer.time_remap {
            if let Some(kfs) = tr.keyframes() {
                frames.extend(kfs.iter().map(|k| k.frame));
            }
        }
        self.selected_keyframe_frames.clear();
        for f in frames {
            self.selected_keyframe_frames.insert((layer_id.clone(), f));
        }
        self.request_ui_redraw();
        self.selected_keyframe_frames.len()
    }

    /// Clear the timeline multi-keyframe selection.
    pub(crate) fn deselect_all_keyframes(&mut self) -> usize {
        let count = self.selected_keyframe_frames.len();
        if count > 0 {
            self.selected_keyframe_frames.clear();
            self.request_ui_redraw();
        }
        count
    }

    /// Nudge all selected timeline keyframes (`selected_keyframe_frames`) by `delta` frames.
    pub(crate) fn nudge_selected_keyframes_by(&mut self, delta: i64) -> usize {
        if delta == 0 || self.selected_keyframe_frames.is_empty() {
            return 0;
        }
        let targets = self.selected_keyframe_frames.clone();
        let moved_frames =
            remap_selected_keyframes(self.project_model.active_composition_mut(), &targets, |f| {
                (i64::from(f) + delta).clamp(0, i64::from(u32::MAX)) as u32
            });
        if moved_frames.is_empty() {
            return 0;
        }
        self.selected_keyframe_frames = moved_frames.into_iter().collect();
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        self.selected_keyframe_frames.len()
    }

    /// Scale timing of selected timeline keyframes relative to the earliest selected frame.
    pub(crate) fn scale_selected_keyframes_time(&mut self, factor: f64) -> bool {
        if !factor.is_finite() || factor <= 0.01 || self.selected_keyframe_frames.len() < 2 {
            return false;
        }
        let Some(min_f) = self.selected_keyframe_frames.iter().map(|(_, f)| *f).min() else {
            return false;
        };
        let Some(max_f) = self.selected_keyframe_frames.iter().map(|(_, f)| *f).max() else {
            return false;
        };
        if max_f <= min_f {
            return false;
        }
        self.scale_selected_keyframes_around(min_f, factor)
    }

    /// Scale selected timeline keyframes around an arbitrary `anchor_f` (supports `Alt+Drag` from either end).
    pub(crate) fn scale_selected_keyframes_around(&mut self, anchor_f: u32, factor: f64) -> bool {
        if !factor.is_finite() || factor <= 0.05 || self.selected_keyframe_frames.len() < 2 {
            return false;
        }
        let targets = self.selected_keyframe_frames.clone();
        let moved_frames =
            remap_selected_keyframes(self.project_model.active_composition_mut(), &targets, |f| {
                let offset = (f64::from(f) - f64::from(anchor_f)) * factor;
                (f64::from(anchor_f) + offset).round().max(0.0) as u32
            });
        if moved_frames.is_empty() {
            return false;
        }
        self.selected_keyframe_frames = moved_frames.into_iter().collect();
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Time-reverse only the currently selected timeline keyframes (`selected_keyframe_frames`).
    pub(crate) fn reverse_selected_keyframes(&mut self) -> bool {
        if self.selected_keyframe_frames.len() < 2 {
            return false;
        }
        let Some(min_f) = self.selected_keyframe_frames.iter().map(|(_, f)| *f).min() else {
            return false;
        };
        let Some(max_f) = self.selected_keyframe_frames.iter().map(|(_, f)| *f).max() else {
            return false;
        };
        if max_f <= min_f {
            return false;
        }
        let targets = self.selected_keyframe_frames.clone();
        let moved_frames =
            remap_selected_keyframes(self.project_model.active_composition_mut(), &targets, |f| {
                min_f.saturating_add(max_f.saturating_sub(f))
            });
        if moved_frames.is_empty() {
            return false;
        }
        self.selected_keyframe_frames = moved_frames.into_iter().collect();
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Set interpolation (`hold`, `linear`, `bezier`) on all selected timeline keyframes.
    pub(crate) fn set_selected_keyframes_interpolation(&mut self, mode: &str) -> usize {
        if self.selected_keyframe_frames.is_empty() {
            return 0;
        }
        let interp = match mode {
            "hold" => InterpolationType::Hold,
            "linear" => InterpolationType::Linear,
            "bezier" => InterpolationType::Bezier {
                outgoing: Default::default(),
                incoming: Default::default(),
                custom_bezier: Some([0.22, 1.0, 0.36, 1.0]),
            },
            "ease_in" => InterpolationType::Bezier {
                outgoing: Default::default(),
                incoming: Default::default(),
                custom_bezier: Some([0.42, 0.0, 1.0, 1.0]),
            },
            "ease_out" => InterpolationType::Bezier {
                outgoing: Default::default(),
                incoming: Default::default(),
                custom_bezier: Some([0.0, 0.0, 0.58, 1.0]),
            },
            _ => return 0,
        };
        let targets = &self.selected_keyframe_frames;
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        fn set_track<T: Clone>(
            track: &mut kagari_vfx::core::property::Animatable<T>,
            layer_id: &str,
            targets: &std::collections::BTreeSet<(String, u32)>,
            interp: &InterpolationType,
            count: &mut usize,
        ) {
            if let Some(kfs) = track.keyframes_mut() {
                for k in kfs.iter_mut() {
                    if targets.contains(&(layer_id.to_owned(), k.frame)) {
                        k.interpolation = *interp;
                        *count += 1;
                    }
                }
            }
        }
        for layer in &mut comp.layers {
            if layer.locked {
                continue;
            }
            let id = layer.id.clone();
            set_track(
                &mut layer.transform.anchor_point,
                &id,
                targets,
                &interp,
                &mut count,
            );
            set_track(
                &mut layer.transform.position,
                &id,
                targets,
                &interp,
                &mut count,
            );
            set_track(
                &mut layer.transform.scale,
                &id,
                targets,
                &interp,
                &mut count,
            );
            set_track(
                &mut layer.transform.rotation,
                &id,
                targets,
                &interp,
                &mut count,
            );
            set_track(
                &mut layer.transform.opacity,
                &id,
                targets,
                &interp,
                &mut count,
            );
            if layer.is_3d {
                set_track(
                    &mut layer.transform_3d.position,
                    &id,
                    targets,
                    &interp,
                    &mut count,
                );
                set_track(
                    &mut layer.transform_3d.rotation,
                    &id,
                    targets,
                    &interp,
                    &mut count,
                );
                set_track(
                    &mut layer.transform_3d.scale,
                    &id,
                    targets,
                    &interp,
                    &mut count,
                );
            }
            if let Some(tr) = &mut layer.time_remap {
                set_track(tr, &id, targets, &interp, &mut count);
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.request_ui_redraw();
        }
        count
    }

    /// Duplicate all selected timeline keyframes (`selected_keyframe_frames`) to start at `current_frame`.
    pub(crate) fn duplicate_selected_keyframes_at_playhead(&mut self) -> usize {
        if self.selected_keyframe_frames.is_empty() {
            return 0;
        }
        let Some(min_f) = self.selected_keyframe_frames.iter().map(|(_, f)| *f).min() else {
            return 0;
        };
        let delta = i64::from(self.current_frame) - i64::from(min_f);
        let targets = self.selected_keyframe_frames.clone();
        let comp = self.project_model.active_composition_mut();
        let mut created = Vec::new();
        fn dup_track<T: Clone + PartialEq>(
            track: &mut kagari_vfx::core::property::Animatable<T>,
            layer_id: &str,
            targets: &std::collections::BTreeSet<(String, u32)>,
            delta: i64,
            created: &mut Vec<(String, u32)>,
        ) {
            let Some(kfs) = track.keyframes() else {
                return;
            };
            let clones: Vec<_> = kfs
                .iter()
                .filter(|k| targets.contains(&(layer_id.to_owned(), k.frame)))
                .map(|k| {
                    let mut copy = k.clone();
                    copy.frame = (i64::from(k.frame) + delta).clamp(0, i64::from(u32::MAX)) as u32;
                    copy
                })
                .collect();
            for c in clones {
                created.push((layer_id.to_owned(), c.frame));
                track.set_keyframe(c);
            }
        }
        for layer in &mut comp.layers {
            if layer.locked {
                continue;
            }
            let id = layer.id.clone();
            dup_track(
                &mut layer.transform.anchor_point,
                &id,
                &targets,
                delta,
                &mut created,
            );
            dup_track(
                &mut layer.transform.position,
                &id,
                &targets,
                delta,
                &mut created,
            );
            dup_track(
                &mut layer.transform.scale,
                &id,
                &targets,
                delta,
                &mut created,
            );
            dup_track(
                &mut layer.transform.rotation,
                &id,
                &targets,
                delta,
                &mut created,
            );
            dup_track(
                &mut layer.transform.opacity,
                &id,
                &targets,
                delta,
                &mut created,
            );
            if layer.is_3d {
                dup_track(
                    &mut layer.transform_3d.position,
                    &id,
                    &targets,
                    delta,
                    &mut created,
                );
                dup_track(
                    &mut layer.transform_3d.rotation,
                    &id,
                    &targets,
                    delta,
                    &mut created,
                );
                dup_track(
                    &mut layer.transform_3d.scale,
                    &id,
                    &targets,
                    delta,
                    &mut created,
                );
            }
            if let Some(tr) = &mut layer.time_remap {
                dup_track(tr, &id, &targets, delta, &mut created);
            }
        }
        if created.is_empty() {
            return 0;
        }
        self.selected_keyframe_frames = created.into_iter().collect();
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        self.selected_keyframe_frames.len()
    }
}

fn remap_selected_keyframes<F>(
    comp: &mut kagari_vfx::core::timeline::Composition,
    targets: &std::collections::BTreeSet<(String, u32)>,
    map_fn: F,
) -> Vec<(String, u32)>
where
    F: Fn(u32) -> u32,
{
    fn remap_track<T: Clone, F: Fn(u32) -> u32>(
        track: &mut kagari_vfx::core::property::Animatable<T>,
        layer_id: &str,
        targets: &std::collections::BTreeSet<(String, u32)>,
        map_fn: &F,
        out: &mut Vec<(String, u32)>,
    ) {
        if let Some(kfs) = track.keyframes_mut() {
            let mut touched = false;
            for k in kfs.iter_mut() {
                if targets.contains(&(layer_id.to_owned(), k.frame)) {
                    k.frame = map_fn(k.frame);
                    out.push((layer_id.to_owned(), k.frame));
                    touched = true;
                }
            }
            if touched {
                kfs.sort_by_key(|k| k.frame);
            }
        }
    }

    let mut moved = Vec::new();
    for layer in &mut comp.layers {
        if layer.locked {
            continue;
        }
        let id = layer.id.clone();
        remap_track(
            &mut layer.transform.anchor_point,
            &id,
            targets,
            &map_fn,
            &mut moved,
        );
        remap_track(
            &mut layer.transform.position,
            &id,
            targets,
            &map_fn,
            &mut moved,
        );
        remap_track(
            &mut layer.transform.scale,
            &id,
            targets,
            &map_fn,
            &mut moved,
        );
        remap_track(
            &mut layer.transform.rotation,
            &id,
            targets,
            &map_fn,
            &mut moved,
        );
        remap_track(
            &mut layer.transform.opacity,
            &id,
            targets,
            &map_fn,
            &mut moved,
        );
        if layer.is_3d {
            remap_track(
                &mut layer.transform_3d.position,
                &id,
                targets,
                &map_fn,
                &mut moved,
            );
            remap_track(
                &mut layer.transform_3d.rotation,
                &id,
                targets,
                &map_fn,
                &mut moved,
            );
            remap_track(
                &mut layer.transform_3d.scale,
                &id,
                targets,
                &map_fn,
                &mut moved,
            );
        }
        if let Some(tr) = &mut layer.time_remap {
            remap_track(tr, &id, targets, &map_fn, &mut moved);
        }
    }
    moved
}

#[path = "comp_assistants_range.rs"]
mod comp_assistants_range;
