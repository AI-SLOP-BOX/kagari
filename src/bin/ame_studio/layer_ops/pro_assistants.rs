use super::*;
use kagari_vfx::core::keyframe::{AutoBezierValue, InterpolationType};
use kagari_vfx::core::property::Animatable;

impl KagariStudio {
    /// Toggle `effects_enabled` on the selected unlocked layer (AE `fx` switch).
    pub(crate) fn toggle_selected_layer_effects_enabled(&mut self) -> bool {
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
        let enabled = layer.effects_enabled;
        let name = layer.name.clone();
        layer.effects_enabled = !enabled;
        self.mark_project_changed();
        self.name_last_history_action("FX スイッチ");
        self.coach_text(&crate::ame_studio_rust_i18n::trf(
            if enabled {
                "エフェクトを無効化しました: {}"
            } else {
                "エフェクトを有効化しました: {}"
            },
            &[&name],
        ));
        self.sync_selected_layer_controls();
        true
    }

    /// Toggle `frame_blending` on the selected unlocked layer.
    pub(crate) fn toggle_selected_layer_frame_blending(&mut self) -> bool {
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
        layer.frame_blending = !layer.frame_blending;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Toggle `is_collapsed` (Collapse Transformations / Continuously Rasterize) on the selected unlocked layer.
    pub(crate) fn toggle_selected_layer_collapsed(&mut self) -> bool {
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
        layer.is_collapsed = !layer.is_collapsed;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Convert all keyframes on the active graph channel to Hold, Linear, or Auto Bezier.
    pub(crate) fn set_selected_channel_interpolation(&mut self, mode: &str) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let interp = match mode {
            "hold" => Some(InterpolationType::Hold),
            "linear" => Some(InterpolationType::Linear),
            "bezier" => None,
            _ => return false,
        };
        let fps = self.project_fps.max(1);
        let channel = self.graph_channel;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        else {
            return false;
        };
        macro_rules! apply_mode {
            ($track:expr) => {
                match &interp {
                    Some(interp) => apply_interp($track, interp),
                    None => apply_auto_bezier($track, fps),
                }
            };
        }
        let changed = match channel {
            GraphChannel::PositionX | GraphChannel::PositionY => {
                apply_mode!(&mut layer.transform.position)
            }
            GraphChannel::AnchorX | GraphChannel::AnchorY => {
                apply_mode!(&mut layer.transform.anchor_point)
            }
            GraphChannel::ScaleX | GraphChannel::ScaleY => {
                apply_mode!(&mut layer.transform.scale)
            }
            GraphChannel::Rotation => apply_mode!(&mut layer.transform.rotation),
            GraphChannel::Opacity => apply_mode!(&mut layer.transform.opacity),
            GraphChannel::TimeRemap => layer.time_remap.as_mut().is_some_and(|t| apply_mode!(t)),
            GraphChannel::Position3DX | GraphChannel::Position3DY | GraphChannel::Position3DZ => {
                apply_mode!(&mut layer.transform_3d.position)
            }
            GraphChannel::Rotation3DX | GraphChannel::Rotation3DY | GraphChannel::Rotation3DZ => {
                apply_mode!(&mut layer.transform_3d.rotation)
            }
            GraphChannel::Scale3DX | GraphChannel::Scale3DY | GraphChannel::Scale3DZ => {
                apply_mode!(&mut layer.transform_3d.scale)
            }
            _ => false,
        };
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        changed
    }

    /// Toggle `audio_muted` on the selected unlocked layer.
    pub(crate) fn toggle_selected_layer_audio_muted(&mut self) -> bool {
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
        layer.audio_muted = !layer.audio_muted;
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Select all layers in the active composition that have at least one animated property.
    pub(crate) fn select_animated_layers(&mut self) -> usize {
        let animated: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| layer_has_animation(l))
            .map(|l| l.id.clone())
            .collect();
        if animated.is_empty() {
            return 0;
        }
        let count = animated.len();
        self.select_layer_for_editing(animated.first().cloned());
        self.align_selected_layer_ids = animated.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    /// Select all unparented (root) layers in the active composition.
    pub(crate) fn select_unparented_layers(&mut self) -> usize {
        let roots: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| l.parent_id.is_none())
            .map(|l| l.id.clone())
            .collect();
        if roots.is_empty() {
            return 0;
        }
        let count = roots.len();
        self.select_layer_for_editing(roots.first().cloned());
        self.align_selected_layer_ids = roots.into_iter().collect();
        self.sync_selected_layer_controls();
        count
    }

    /// Solo the selected layer and all of its descendant layers (recursively via `parent_id`).
    pub(crate) fn solo_selected_with_children(&mut self) -> usize {
        let Some(root_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let comp = self.project_model.active_composition_mut();
        let mut group: std::collections::HashSet<String> = [root_id].into_iter().collect();
        loop {
            let mut added = false;
            for layer in &comp.layers {
                if !group.contains(&layer.id)
                    && layer
                        .parent_id
                        .as_deref()
                        .is_some_and(|pid| group.contains(pid))
                {
                    group.insert(layer.id.clone());
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        let mut solo_count = 0usize;
        for layer in &mut comp.layers {
            let should_solo = group.contains(&layer.id);
            layer.solo = should_solo;
            if should_solo {
                solo_count += 1;
            }
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        solo_count
    }

    /// Add a composition marker at the current playhead frame if one does not already exist there.
    pub(crate) fn add_comp_marker_at_playhead(&mut self) -> bool {
        let frame = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        if comp.markers.iter().any(|m| m.frame == frame) {
            return false;
        }
        let idx = comp.markers.len() + 1;
        comp.markers
            .push(kagari_vfx::core::timeline::TimelineMarker {
                frame,
                label: format!("M{idx}"),
                color: [0.28, 0.78, 0.98],
            });
        comp.markers.sort_by_key(|m| m.frame);
        self.mark_project_changed();
        true
    }

    /// Jump playhead to the next (`forward == true`) or previous (`forward == false`) comp marker.
    pub(crate) fn jump_to_comp_marker(&mut self, forward: bool) -> bool {
        let cur = self.current_frame;
        let markers = &self.project_model.active_composition().markers;
        let target = if forward {
            markers
                .iter()
                .filter(|m| m.frame > cur)
                .map(|m| m.frame)
                .min()
        } else {
            markers
                .iter()
                .filter(|m| m.frame < cur)
                .map(|m| m.frame)
                .max()
        };
        let Some(frame) = target else {
            return false;
        };
        self.current_frame = frame;
        self.sync_selected_layer_controls();
        true
    }

    /// Time-stretch the selected unlocked layer by `factor` (0.5 = 2x speed, 2.0 = half speed).
    pub(crate) fn time_stretch_selected_layer(&mut self, factor: f32) -> bool {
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
        layer.time_stretch(factor);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        true
    }

    /// Select the parent layer of the currently selected layer.
    pub(crate) fn select_parent_layer(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let parent_id = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .and_then(|l| l.parent_id.clone());
        let Some(pid) = parent_id else {
            return false;
        };
        self.select_layer_for_editing(Some(pid.clone()));
        self.align_selected_layer_ids = [pid].into_iter().collect();
        self.sync_selected_layer_controls();
        true
    }

    /// Parent all multi-selected unlocked layers to the currently active `selected_layer_id`.
    pub(crate) fn parent_selected_layers_to_active(&mut self) -> usize {
        let Some(active_id) = self.selected_layer_id.clone() else {
            return 0;
        };
        let targets = self.align_selected_layer_ids.clone();
        if targets.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if layer.id != active_id
                && !layer.locked
                && targets.contains(&layer.id)
                && layer.parent_id.as_deref() != Some(active_id.as_str())
            {
                layer.parent_id = Some(active_id.clone());
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Clear `parent_id` on all selected unlocked layers.
    pub(crate) fn unparent_selected_layers(&mut self) -> usize {
        let mut targets = self.align_selected_layer_ids.clone();
        if let Some(id) = &self.selected_layer_id {
            targets.insert(id.clone());
        }
        if targets.is_empty() {
            return 0;
        }
        let comp = self.project_model.active_composition_mut();
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked && targets.contains(&layer.id) && layer.parent_id.is_some() {
                layer.parent_id = None;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Trim all selected unlocked layers' in/out frames to the active composition work area.
    pub(crate) fn trim_selected_layers_to_work_area(&mut self) -> usize {
        let mut targets = self.align_selected_layer_ids.clone();
        if let Some(id) = &self.selected_layer_id {
            targets.insert(id.clone());
        }
        if targets.is_empty() {
            return 0;
        }
        let playback = self.playback_range;
        let comp = self.project_model.active_composition_mut();
        let duration = comp.duration_frames.max(1);
        let (wa_start, wa_end) = playback
            .map(|(s, e)| {
                let s = s.min(duration.saturating_sub(1));
                let e = e.min(duration).max(s + 1);
                (s, e)
            })
            .unwrap_or((0, duration));
        let mut count = 0usize;
        for layer in &mut comp.layers {
            if !layer.locked
                && targets.contains(&layer.id)
                && (layer.in_frame != wa_start || layer.out_frame != wa_end)
            {
                layer.in_frame = wa_start;
                layer.out_frame = wa_end;
                count += 1;
            }
        }
        if count > 0 {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        count
    }

    /// Scale all keyframe timestamps on the selected unlocked layer relative to its earliest keyframe (`Alt+Drag` style).
    pub(crate) fn scale_selected_layer_keyframes_time(&mut self, factor: f64) -> bool {
        if !factor.is_finite() || factor <= 0.01 {
            return false;
        }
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
        let changed = remap_layer_keyframe_times(layer, |min_f, _max_f, f| {
            min_f.saturating_add(((f.saturating_sub(min_f)) as f64 * factor).round() as u32)
        });
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.request_ui_redraw();
        }
        changed
    }

    /// Time-reverse all keyframes across all animated properties on the selected unlocked layer.
    pub(crate) fn reverse_selected_layer_keyframes(&mut self) -> bool {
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
        let changed = remap_layer_keyframe_times(layer, |min_f, max_f, f| {
            min_f.saturating_add(max_f.saturating_sub(f))
        });
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.request_ui_redraw();
        }
        changed
    }
}

fn remap_layer_keyframe_times<F>(layer: &mut kagari_vfx::core::timeline::Layer, map_fn: F) -> bool
where
    F: Fn(u32, u32, u32) -> u32,
{
    fn collect_bounds<T: Clone>(
        track: &Animatable<T>,
        min_f: &mut u32,
        max_f: &mut u32,
        any: &mut bool,
    ) {
        if let Some(kfs) = track.keyframes() {
            for k in kfs {
                *min_f = (*min_f).min(k.frame);
                *max_f = (*max_f).max(k.frame);
                *any = true;
            }
        }
    }
    fn apply_map<T: Clone, F: Fn(u32, u32, u32) -> u32>(
        track: &mut Animatable<T>,
        min_f: u32,
        max_f: u32,
        map_fn: &F,
    ) {
        if let Some(kfs) = track.keyframes_mut() {
            for k in kfs.iter_mut() {
                k.frame = map_fn(min_f, max_f, k.frame);
            }
            kfs.sort_by_key(|k| k.frame);
        }
    }

    let (mut min_f, mut max_f, mut any) = (u32::MAX, 0u32, false);
    collect_bounds(
        &layer.transform.anchor_point,
        &mut min_f,
        &mut max_f,
        &mut any,
    );
    collect_bounds(&layer.transform.position, &mut min_f, &mut max_f, &mut any);
    collect_bounds(&layer.transform.scale, &mut min_f, &mut max_f, &mut any);
    collect_bounds(&layer.transform.rotation, &mut min_f, &mut max_f, &mut any);
    collect_bounds(&layer.transform.opacity, &mut min_f, &mut max_f, &mut any);
    collect_bounds(
        &layer.transform_3d.position,
        &mut min_f,
        &mut max_f,
        &mut any,
    );
    collect_bounds(
        &layer.transform_3d.rotation,
        &mut min_f,
        &mut max_f,
        &mut any,
    );
    collect_bounds(&layer.transform_3d.scale, &mut min_f, &mut max_f, &mut any);
    if let Some(tr) = &layer.time_remap {
        collect_bounds(tr, &mut min_f, &mut max_f, &mut any);
    }
    if !any || max_f <= min_f {
        return false;
    }

    apply_map(&mut layer.transform.anchor_point, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform.position, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform.scale, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform.rotation, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform.opacity, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform_3d.position, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform_3d.rotation, min_f, max_f, &map_fn);
    apply_map(&mut layer.transform_3d.scale, min_f, max_f, &map_fn);
    if let Some(tr) = &mut layer.time_remap {
        apply_map(tr, min_f, max_f, &map_fn);
    }
    true
}

fn layer_has_animation(layer: &kagari_vfx::core::timeline::Layer) -> bool {
    let is_anim = |a: &Animatable<f32>| matches!(a, Animatable::Animated(k) if !k.is_empty());
    let is_anim2 = |a: &Animatable<[f32; 2]>| matches!(a, Animatable::Animated(k) if !k.is_empty());
    let is_anim3 = |a: &Animatable<[f32; 3]>| matches!(a, Animatable::Animated(k) if !k.is_empty());
    is_anim2(&layer.transform.position)
        || is_anim2(&layer.transform.anchor_point)
        || is_anim2(&layer.transform.scale)
        || is_anim(&layer.transform.rotation)
        || is_anim(&layer.transform.opacity)
        || is_anim3(&layer.transform_3d.position)
        || is_anim3(&layer.transform_3d.rotation)
        || is_anim3(&layer.transform_3d.scale)
        || layer.time_remap.as_ref().is_some_and(is_anim)
}

fn apply_auto_bezier<T: Clone + AutoBezierValue>(prop: &mut Animatable<T>, fps: u32) -> bool {
    let Animatable::Animated(kfs) = prop else {
        return false;
    };
    if kfs.is_empty() {
        return false;
    }
    let frames: Vec<u32> = kfs.iter().map(|key| key.frame).collect();
    let mut changed = false;
    for frame in frames {
        changed |= kagari_vfx::core::keyframe::set_keyframe_auto_bezier(kfs, frame, fps);
    }
    changed
}

fn apply_interp<T>(prop: &mut Animatable<T>, interp: &InterpolationType) -> bool {
    let Animatable::Animated(kfs) = prop else {
        return false;
    };
    if kfs.is_empty() {
        return false;
    }
    for kf in kfs.iter_mut() {
        kf.interpolation = *interp;
    }
    true
}

#[path = "pro_assistants_part2.rs"]
mod pro_assistants_part2;
