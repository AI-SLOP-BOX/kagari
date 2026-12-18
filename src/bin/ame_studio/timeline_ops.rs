use super::*;

impl KagariStudio {
    pub(crate) fn timeline_window(&self, duration_frames: u32) -> (f64, f64) {
        let total = f64::from(duration_frames.max(1));
        let visible = (total / self.timeline_zoom.clamp(1.0, 64.0)).clamp(1.0, total);
        let start = self
            .timeline_start_frame
            .clamp(0.0, (total - visible).max(0.0));
        (start, visible)
    }

    pub(crate) fn adjust_composition_zoom(&mut self, multiplier: f64) {
        let current = self
            .zoom
            .trim()
            .trim_end_matches('%')
            .parse::<f64>()
            .unwrap_or(100.0);
        let next = (current * multiplier).round().clamp(10.0, 800.0) as u32;
        self.zoom = format!("{next}%");
        self.zoom_manually_adjusted = true;
    }

    pub(crate) fn set_timeline_zoom(&mut self, multiplier: f64) {
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (old_start, old_span) = self.timeline_window(duration);
        let anchor_fraction =
            ((f64::from(self.current_frame) - old_start) / old_span).clamp(0.0, 1.0);
        self.timeline_zoom = (self.timeline_zoom * multiplier).clamp(1.0, 64.0);
        let (_, new_span) = self.timeline_window(duration);
        let total = f64::from(duration);
        self.timeline_start_frame = (f64::from(self.current_frame) - anchor_fraction * new_span)
            .clamp(0.0, (total - new_span).max(0.0));
    }

    pub(crate) fn pan_timeline(&mut self, direction: f64) {
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (_, visible) = self.timeline_window(duration);
        let total = f64::from(duration);
        self.timeline_start_frame = (self.timeline_start_frame + direction * visible * 0.5)
            .clamp(0.0, (total - visible).max(0.0));
    }

    pub(crate) fn fit_timeline(&mut self) {
        self.timeline_zoom = 1.0;
        self.timeline_start_frame = 0.0;
    }

    pub(crate) fn timeline_layers(&self) -> Vec<kagari_vfx::core::timeline::Layer> {
        use kagari_vfx::core::timeline::LayerType;
        let composition = self.project_model.active_composition();
        let marker_view = self.timeline_view == TimelineView::Markers;
        let query = self.timeline_search.trim().to_lowercase();
        let layer_by_id = composition
            .layers
            .iter()
            .map(|layer| (layer.id.as_str(), layer))
            .collect::<std::collections::HashMap<_, _>>();
        let search_visible =
            scene_search_visible_layer_ids(&composition.layers, &layer_by_id, &query);
        let mut hidden_layers = std::collections::HashSet::new();
        if query.is_empty() && !marker_view && !self.collapsed_scene_layers.is_empty() {
            let mut children_by_parent: std::collections::HashMap<&str, Vec<&str>> =
                std::collections::HashMap::with_capacity(composition.layers.len());
            for layer in &composition.layers {
                if let Some(parent_id) = layer.parent_id.as_deref() {
                    children_by_parent
                        .entry(parent_id)
                        .or_default()
                        .push(layer.id.as_str());
                }
            }
            let mut pending: Vec<&str> = composition
                .layers
                .iter()
                .filter(|layer| {
                    layer
                        .parent_id
                        .as_deref()
                        .is_some_and(|parent_id| self.collapsed_scene_layers.contains(parent_id))
                })
                .map(|layer| layer.id.as_str())
                .collect();
            while let Some(layer_id) = pending.pop() {
                if !hidden_layers.insert(layer_id) {
                    continue;
                }
                if let Some(children) = children_by_parent.get(layer_id) {
                    pending.extend(children.iter().copied());
                }
            }
        }

        composition
            .layers
            .iter()
            .filter(|layer| {
                search_visible.contains(layer.id.as_str())
                    && !hidden_layers.contains(layer.id.as_str())
                    && (marker_view || !self.hide_shy_layers || !layer.is_shy)
                    && match self.timeline_view {
                        TimelineView::All => true,
                        TimelineView::Animation => {
                            !layer_keyframe_frames_for_composition(composition, layer).is_empty()
                        }
                        TimelineView::CurrentKeyframes => {
                            layer_keyframe_frames_for_composition(composition, layer)
                                .contains(&self.current_frame.min(composition.duration_frames))
                        }
                        TimelineView::Audio => match &layer.layer_type {
                            LayerType::Audio { .. } => true,
                            LayerType::Video { audio_wav, .. } => audio_wav.is_some(),
                            _ => false,
                        },
                        TimelineView::Media => matches!(
                            &layer.layer_type,
                            LayerType::Image { .. }
                                | LayerType::Video { .. }
                                | LayerType::Model3D { .. }
                                | LayerType::PreComp { .. }
                        ),
                        TimelineView::Text => matches!(&layer.layer_type, LayerType::Text { .. }),
                        TimelineView::Shapes => matches!(
                            &layer.layer_type,
                            LayerType::Shape { .. }
                                | LayerType::Solid { .. }
                                | LayerType::Particle { .. }
                        ),
                        TimelineView::ThreeD => layer.is_3d,
                        TimelineView::Cameras => matches!(
                            layer.scene_object.as_ref(),
                            Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { .. })
                        ),
                        TimelineView::Lights => matches!(
                            layer.scene_object.as_ref(),
                            Some(kagari_vfx::core::timeline::SceneObjectRef::Light { .. })
                        ),
                        TimelineView::Markers => true,
                        TimelineView::Graph | TimelineView::Flowchart => false,
                    }
            })
            .cloned()
            .collect()
    }

    pub(crate) fn update_timeline_clip_drag(&mut self, pointer_x: f64) {
        if !pointer_x.is_finite() || self.timeline_width <= 0.0 {
            return;
        }
        let Some(drag) = self.timeline_clip_drag.clone() else {
            return;
        };
        self.timeline_snap_frame = None;
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let (_, visible_frames) = self.timeline_window(duration);
        let delta =
            ((pointer_x - drag.start_x) * visible_frames / self.timeline_width).round() as i64;
        if matches!(drag.mode, TimelineClipDragMode::Keyframe) {
            let (Some(source), Some(current)) = (drag.keyframe_source, drag.keyframe_current)
            else {
                return;
            };
            let minimum = drag.initial_in.min(duration.saturating_sub(1));
            let maximum = drag
                .initial_out
                .min(duration)
                .max(minimum.saturating_add(1));
            let mut target =
                (i64::from(source) + delta).clamp(i64::from(minimum), i64::from(maximum)) as u32;
            if self.timeline_snap_enabled && self.timeline_width > 0.0 {
                let snap_distance =
                    (8.0 * visible_frames / self.timeline_width).ceil().max(1.0) as u32;
                let composition = self.project_model.active_composition();
                let mut candidates = composition.markers.iter().map(|marker| marker.frame);
                let mut snap_points = candidates.by_ref().collect::<Vec<_>>();
                snap_points.push(self.current_frame);
                for layer in composition
                    .layers
                    .iter()
                    .filter(|layer| layer.id != drag.layer_id)
                {
                    snap_points.push(layer.in_frame);
                    snap_points.push(layer.out_frame);
                    snap_points.extend(layer_keyframe_frames_for_composition(composition, layer));
                }
                for camera in &composition.cameras {
                    snap_points.extend(camera_keyframe_frames(camera));
                }
                if let Some((snap_frame, _)) = snap_points
                    .into_iter()
                    .filter(|candidate| *candidate >= minimum && *candidate <= maximum)
                    .map(|candidate| (candidate, target.abs_diff(candidate)))
                    .filter(|(_, distance)| *distance <= snap_distance)
                    .min_by_key(|(_, distance)| *distance)
                {
                    target = snap_frame;
                    self.timeline_snap_frame = Some(snap_frame);
                }
            }
            if target == current {
                return;
            }
            let step = i64::from(target) - i64::from(current);
            let multi_kfs = if self.selected_keyframe_frames.len() > 1
                && self
                    .selected_keyframe_frames
                    .contains(&(drag.layer_id.clone(), current))
            {
                self.selected_keyframe_frames
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            let mut changed = false;
            let mut updated_kfs = std::collections::BTreeSet::new();
            let composition = self.project_model.active_composition_mut();
            if !multi_kfs.is_empty() {
                for (kf_layer_id, kf_frame) in multi_kfs {
                    let new_frame = (i64::from(kf_frame) + step)
                        .clamp(0, i64::from(duration.saturating_sub(1)))
                        as u32;
                    let camera_id = composition
                        .layers
                        .iter()
                        .find(|l| l.id == kf_layer_id && !l.locked)
                        .and_then(|l| match l.scene_object.as_ref() {
                            Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { id }) => {
                                Some(id.clone())
                            }
                            _ => None,
                        });
                    let (layers, cameras) = (&mut composition.layers, &mut composition.cameras);
                    let mut item_changed = layers
                        .iter_mut()
                        .find(|l| l.id == kf_layer_id && !l.locked)
                        .is_some_and(|l| move_layer_keyframes_at_frame(l, kf_frame, new_frame));
                    if let Some(camera_id) = camera_id {
                        if let Some(camera) = cameras.iter_mut().find(|c| c.id == camera_id) {
                            item_changed |=
                                move_camera_keyframes_at_frame(camera, kf_frame, new_frame);
                        }
                    }
                    if item_changed {
                        changed = true;
                        updated_kfs.insert((kf_layer_id, new_frame));
                    } else {
                        updated_kfs.insert((kf_layer_id, kf_frame));
                    }
                }
            } else {
                let camera_id = composition
                    .layers
                    .iter()
                    .find(|layer| layer.id == drag.layer_id && !layer.locked)
                    .and_then(|layer| match layer.scene_object.as_ref() {
                        Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { id }) => {
                            Some(id.clone())
                        }
                        _ => None,
                    });
                let (layers, cameras) = (&mut composition.layers, &mut composition.cameras);
                changed = layers
                    .iter_mut()
                    .find(|layer| layer.id == drag.layer_id && !layer.locked)
                    .is_some_and(|layer| move_layer_keyframes_at_frame(layer, current, target));
                if let Some(camera_id) = camera_id {
                    if let Some(camera) = cameras.iter_mut().find(|camera| camera.id == camera_id) {
                        changed |= move_camera_keyframes_at_frame(camera, current, target);
                    }
                }
            }
            if changed {
                if !updated_kfs.is_empty() {
                    self.selected_keyframe_frames = updated_kfs;
                }
                if let Some(active_drag) = self.timeline_clip_drag.as_mut() {
                    active_drag.keyframe_current = Some(target);
                }
                self.current_frame = target;
                self.current_time = format_timecode(target, self.project_fps);
                self.sync_selected_layer_controls();
                self.mark_project_changed();
                self.sync_bindings_logged();
            }
            return;
        }
        let original_in = drag.initial_in.min(duration.saturating_sub(1));
        let original_out = drag
            .initial_out
            .min(duration)
            .max(original_in.saturating_add(1));
        let clip_length = original_out.saturating_sub(original_in).max(1);
        let (mut next_in, mut next_out) = match drag.mode {
            TimelineClipDragMode::Move => {
                let max_start = duration.saturating_sub(clip_length);
                let next_in =
                    (i64::from(original_in) + delta).clamp(0, i64::from(max_start)) as u32;
                (next_in, next_in.saturating_add(clip_length).min(duration))
            }
            TimelineClipDragMode::TrimStart => {
                let next_in = (i64::from(original_in) + delta)
                    .clamp(0, i64::from(original_out.saturating_sub(1)))
                    as u32;
                (next_in, original_out)
            }
            TimelineClipDragMode::TrimEnd => {
                let next_out = (i64::from(original_out) + delta).clamp(
                    i64::from(original_in.saturating_add(1)),
                    i64::from(duration),
                ) as u32;
                (original_in, next_out)
            }
            TimelineClipDragMode::Keyframe => return,
        };
        if self.timeline_snap_enabled && self.timeline_width > 0.0 {
            let snap_distance = (8.0 * visible_frames / self.timeline_width).ceil().max(1.0) as u32;
            let composition = self.project_model.active_composition();
            let mut candidates = composition
                .markers
                .iter()
                .map(|marker| marker.frame.min(duration))
                .chain(std::iter::once(self.current_frame.min(duration)))
                .collect::<Vec<_>>();
            for layer in composition
                .layers
                .iter()
                .filter(|layer| layer.id != drag.layer_id)
            {
                candidates.extend([layer.in_frame.min(duration), layer.out_frame.min(duration)]);
                candidates.extend(
                    layer_keyframe_frames_for_composition(composition, layer)
                        .into_iter()
                        .map(|frame| frame.min(duration)),
                );
            }
            let nearest_snap = |frame: u32| {
                candidates
                    .iter()
                    .map(|candidate| (*candidate, frame.abs_diff(*candidate)))
                    .filter(|(_, distance)| *distance <= snap_distance)
                    .min_by_key(|(_, distance)| *distance)
                    .map(|(candidate, _)| candidate)
            };
            match drag.mode {
                TimelineClipDragMode::Move => {
                    let start_snap =
                        nearest_snap(next_in).map(|target| (target, next_in.abs_diff(target)));
                    let end_snap =
                        nearest_snap(next_out).map(|target| (target, next_out.abs_diff(target)));
                    let (snap_delta, snap_frame) = match (start_snap, end_snap) {
                        (Some((_target, distance)), Some((end_target, end_distance)))
                            if end_distance < distance =>
                        {
                            (
                                Some(i64::from(end_target) - i64::from(next_out)),
                                Some(end_target),
                            )
                        }
                        (Some((target, _)), _) => {
                            (Some(i64::from(target) - i64::from(next_in)), Some(target))
                        }
                        (_, Some((target, _))) => {
                            (Some(i64::from(target) - i64::from(next_out)), Some(target))
                        }
                        _ => (None, None),
                    };
                    if let Some(delta) = snap_delta {
                        self.timeline_snap_frame = snap_frame;
                        let clip_length = next_out.saturating_sub(next_in).max(1);
                        next_in = (i64::from(next_in) + delta)
                            .clamp(0, i64::from(duration.saturating_sub(clip_length)))
                            as u32;
                        next_out = next_in.saturating_add(clip_length).min(duration);
                    }
                }
                TimelineClipDragMode::TrimStart => {
                    if let Some(target) = nearest_snap(next_in) {
                        self.timeline_snap_frame = Some(target);
                        next_in = target.min(next_out.saturating_sub(1));
                    }
                }
                TimelineClipDragMode::TrimEnd => {
                    if let Some(target) = nearest_snap(next_out) {
                        self.timeline_snap_frame = Some(target);
                        next_out = target.clamp(next_in.saturating_add(1), duration);
                    }
                }
                TimelineClipDragMode::Keyframe => {}
            }
        }
        let composition = self.project_model.active_composition_mut();
        let layer_index = composition
            .layers
            .iter()
            .position(|layer| layer.id == drag.layer_id && !layer.locked);
        let scene_object =
            layer_index.and_then(|index| composition.layers[index].scene_object.clone());
        let mut changed = layer_index
            .map(|index| {
                let layer = &mut composition.layers[index];
                if matches!(drag.mode, TimelineClipDragMode::Move) {
                    layer.move_timeline_range(next_in, next_out)
                } else if layer.in_frame == next_in && layer.out_frame == next_out {
                    false
                } else {
                    layer.in_frame = next_in;
                    layer.out_frame = next_out;
                    true
                }
            })
            .unwrap_or(false);
        if !drag.companions.is_empty() {
            let delta_in = i64::from(next_in) - i64::from(drag.initial_in);
            let delta_out = i64::from(next_out) - i64::from(drag.initial_out);
            for (comp_id, orig_in, orig_out) in &drag.companions {
                let Some(layer) = composition
                    .layers
                    .iter_mut()
                    .find(|l| l.id == *comp_id && !l.locked)
                else {
                    continue;
                };
                match drag.mode {
                    TimelineClipDragMode::Move => {
                        let len = orig_out.saturating_sub(*orig_in).max(1);
                        let c_in = (i64::from(*orig_in) + delta_in)
                            .clamp(0, i64::from(duration.saturating_sub(len)))
                            as u32;
                        let c_out = c_in.saturating_add(len).min(duration);
                        if layer.move_timeline_range(c_in, c_out) {
                            changed = true;
                        }
                    }
                    TimelineClipDragMode::TrimStart => {
                        let c_in = (i64::from(*orig_in) + delta_in)
                            .clamp(0, i64::from(orig_out.saturating_sub(1)))
                            as u32;
                        if layer.in_frame != c_in {
                            layer.in_frame = c_in;
                            changed = true;
                        }
                    }
                    TimelineClipDragMode::TrimEnd => {
                        let c_out = (i64::from(*orig_out) + delta_out)
                            .clamp(i64::from(orig_in.saturating_add(1)), i64::from(duration))
                            as u32;
                        if layer.out_frame != c_out {
                            layer.out_frame = c_out;
                            changed = true;
                        }
                    }
                    TimelineClipDragMode::Keyframe => {}
                }
            }
        }
        if changed && matches!(drag.mode, TimelineClipDragMode::Move) {
            if let Some(scene_object) = scene_object {
                let shift = i64::from(next_in) - i64::from(drag.initial_in);
                let ref_count = composition
                    .layers
                    .iter()
                    .filter(|layer| layer.scene_object.as_ref() == Some(&scene_object))
                    .count();
                // A scene object can be shared by multiple layers. Its own tracks
                // belong to the object, so only move them with an unambiguous owner.
                if ref_count == 1 {
                    match scene_object {
                        kagari_vfx::core::timeline::SceneObjectRef::Camera { id } => {
                            if let Some(camera) =
                                composition.cameras.iter_mut().find(|c| c.id == id)
                            {
                                for track in [
                                    &mut camera.fov_animation,
                                    &mut camera.focus_distance_animation,
                                    &mut camera.aperture_animation,
                                    &mut camera.dof_max_blur_animation,
                                    &mut camera.dof_enabled_animation,
                                ] {
                                    shift_optional_track_frames(track, shift);
                                }
                            }
                        }
                        kagari_vfx::core::timeline::SceneObjectRef::Light { id } => {
                            if let Some(light) = composition.lights.iter_mut().find(|l| l.id == id)
                            {
                                shift_optional_track_frames(&mut light.intensity_animation, shift);
                            }
                        }
                    }
                }
            }
        }
        if changed {
            self.mark_project_changed();
            self.sync_bindings_logged();
        }
    }

    pub(crate) fn apply_timeline_marquee_selection(
        &mut self,
        mx0: f64,
        my0: f64,
        mx1: f64,
        my1: f64,
    ) {
        if self.timeline_width <= 0.0 {
            return;
        }
        let min_x = mx0.min(mx1);
        let max_x = mx0.max(mx1);
        let min_y = my0.min(my1);
        let max_y = my0.max(my1);
        let composition = self.project_model.active_composition();
        let duration = composition.duration_frames.max(1);
        let (timeline_start, visible_frames) = self.timeline_window(duration);
        let layers = self.timeline_layers();
        let display_rows = build_timeline_display_rows_filtered(
            &layers,
            &self.expanded_timeline_layers,
            self.timeline_prop_filter,
        );

        let mut hit_kfs = Vec::new();
        let mut hit_layers = Vec::new();
        for drow in &display_rows {
            if let TimelineDisplayRow::Layer {
                layer_idx, y_top, ..
            } = drow
            {
                let layer = &layers[*layer_idx];
                let row_top = 22.0 + y_top - self.timeline_vertical_scroll;
                let row_bottom = row_top + 28.0;
                if row_bottom < min_y || row_top > max_y {
                    continue;
                }
                let clip_start = self.timeline_width * (f64::from(layer.in_frame) - timeline_start)
                    / visible_frames;
                let clip_end = self.timeline_width * (f64::from(layer.out_frame) - timeline_start)
                    / visible_frames;
                if clip_end >= min_x && clip_start <= max_x {
                    hit_layers.push(layer.id.clone());
                }
                let row_center_y = row_top + 14.0;
                if row_center_y >= min_y && row_center_y <= max_y {
                    for kf in layer_keyframe_frames_for_composition(composition, layer) {
                        let kx =
                            self.timeline_width * (f64::from(kf) - timeline_start) / visible_frames;
                        if kx >= min_x && kx <= max_x {
                            hit_kfs.push((layer.id.clone(), kf));
                        }
                    }
                }
            } else if let TimelineDisplayRow::Property {
                layer_id,
                keyframes,
                y_top,
                height,
                ..
            } = drow
            {
                let row_center_y = 22.0 + y_top + height * 0.5 - self.timeline_vertical_scroll;
                if row_center_y >= min_y && row_center_y <= max_y {
                    for &kf in keyframes {
                        let kx =
                            self.timeline_width * (f64::from(kf) - timeline_start) / visible_frames;
                        if kx >= min_x && kx <= max_x {
                            hit_kfs.push((layer_id.clone(), kf));
                        }
                    }
                }
            }
        }
        if !hit_kfs.is_empty() {
            for k in hit_kfs {
                self.selected_keyframe_frames.insert(k);
            }
        } else if !hit_layers.is_empty() {
            self.selected_layer_id = hit_layers.first().cloned();
            self.align_selected_layer_ids = hit_layers.into_iter().collect();
            self.sync_selected_layer_controls();
        }
        self.sync_bindings_logged();
    }

    /// Sequence selected layers (or all layers if < 2 selected) end-to-end along the timeline.
    pub(crate) fn sequence_layers(&mut self) -> bool {
        let selected_set = &self.align_selected_layer_ids;
        let use_selected = selected_set.len() >= 2;
        let composition = self.project_model.active_composition_mut();
        let duration = composition.duration_frames.max(1);
        let indices: Vec<usize> = composition
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.locked && (!use_selected || selected_set.contains(&l.id)))
            .map(|(i, _)| i)
            .collect();
        if indices.len() < 2 {
            return false;
        }
        let mut cursor = composition.layers[indices[0]].in_frame;
        let mut changed = false;
        for idx in indices {
            let layer = &mut composition.layers[idx];
            let len = layer.out_frame.saturating_sub(layer.in_frame).max(1);
            let next_in = cursor.min(duration.saturating_sub(1));
            let next_out = next_in.saturating_add(len).min(duration).max(next_in + 1);
            if layer.move_timeline_range(next_in, next_out) {
                changed = true;
            }
            cursor = next_out;
        }
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        changed
    }

    pub(crate) fn snap_playhead_frame_to_timeline(&self, raw_frame: u32) -> Option<u32> {
        let composition = self.project_model.active_composition();
        let duration = composition.duration_frames.max(1);
        let (_, visible_frames) = self.timeline_window(duration);
        let snap_distance = (8.0 * visible_frames / self.timeline_width.max(1.0))
            .ceil()
            .max(1.0) as u32;
        let mut snap_points: Vec<u32> = composition.markers.iter().map(|m| m.frame).collect();
        if let Some((wa_start, wa_end)) = self.playback_range {
            snap_points.push(wa_start);
            snap_points.push(wa_end);
        }
        for layer in &composition.layers {
            snap_points.push(layer.in_frame);
            snap_points.push(layer.out_frame);
            snap_points.extend(layer_keyframe_frames_for_composition(composition, layer));
        }
        for camera in &composition.cameras {
            snap_points.extend(camera_keyframe_frames(camera));
        }
        snap_points
            .into_iter()
            .filter(|candidate| *candidate < duration)
            .map(|candidate| (candidate, raw_frame.abs_diff(candidate)))
            .filter(|(_, distance)| *distance <= snap_distance)
            .min_by_key(|(_, distance)| *distance)
            .map(|(candidate, _)| candidate)
    }
}

fn shift_optional_track_frames<T: Clone>(
    track: &mut Option<kagari_vfx::core::property::Animatable<T>>,
    shift: i64,
) {
    if let Some(keyframes) = track.as_mut().and_then(|track| track.keyframes_mut()) {
        for keyframe in keyframes.iter_mut() {
            keyframe.frame =
                (i64::from(keyframe.frame) + shift).clamp(0, i64::from(u32::MAX)) as u32;
        }
        keyframes.sort_by_key(|keyframe| keyframe.frame);
    }
}
