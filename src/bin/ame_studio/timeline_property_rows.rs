//! Expandable per-layer Transform property rows & keyframe retiming on the timeline.

use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::timeline::Layer;

pub(crate) const TIMELINE_LAYER_ROW_HEIGHT: f64 = 28.0;
pub(crate) const TIMELINE_PROP_ROW_HEIGHT: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TimelinePropKind {
    Position,
    Anchor,
    Scale,
    Rotation,
    Opacity,
}

impl TimelinePropKind {
    pub const ALL: [Self; 5] = [
        Self::Position,
        Self::Anchor,
        Self::Scale,
        Self::Rotation,
        Self::Opacity,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub(crate) enum TimelinePropFilter {
    #[default]
    All,
    AnimatedOnly,
    Single(TimelinePropKind),
}

#[derive(Debug, Clone)]
pub(crate) enum TimelineDisplayRow {
    Layer {
        layer_idx: usize,
        y_top: f64,
        height: f64,
    },
    Property {
        layer_id: String,
        prop: TimelinePropKind,
        keyframes: Vec<u32>,
        y_top: f64,
        height: f64,
    },
}

pub(crate) fn layer_prop_keyframes(layer: &Layer, prop: TimelinePropKind) -> Vec<u32> {
    let mut frames: Vec<u32> = match prop {
        TimelinePropKind::Position => layer
            .transform
            .position
            .keyframes()
            .map(|kfs| kfs.iter().map(|k| k.frame).collect())
            .unwrap_or_default(),
        TimelinePropKind::Anchor => layer
            .transform
            .anchor_point
            .keyframes()
            .map(|kfs| kfs.iter().map(|k| k.frame).collect())
            .unwrap_or_default(),
        TimelinePropKind::Scale => layer
            .transform
            .scale
            .keyframes()
            .map(|kfs| kfs.iter().map(|k| k.frame).collect())
            .unwrap_or_default(),
        TimelinePropKind::Rotation => layer
            .transform
            .rotation
            .keyframes()
            .map(|kfs| kfs.iter().map(|k| k.frame).collect())
            .unwrap_or_default(),
        TimelinePropKind::Opacity => layer
            .transform
            .opacity
            .keyframes()
            .map(|kfs| kfs.iter().map(|k| k.frame).collect())
            .unwrap_or_default(),
    };
    frames.sort_unstable();
    frames.dedup();
    frames
}

pub(crate) fn build_timeline_display_rows_filtered(
    layers: &[Layer],
    expanded: &std::collections::HashSet<String>,
    filter: TimelinePropFilter,
) -> Vec<TimelineDisplayRow> {
    let mut rows = Vec::with_capacity(layers.len());
    let mut y = 0.0;
    for (layer_idx, layer) in layers.iter().enumerate() {
        rows.push(TimelineDisplayRow::Layer {
            layer_idx,
            y_top: y,
            height: TIMELINE_LAYER_ROW_HEIGHT,
        });
        y += TIMELINE_LAYER_ROW_HEIGHT;
        if expanded.contains(&layer.id) {
            for prop in TimelinePropKind::ALL {
                let keyframes = layer_prop_keyframes(layer, prop);
                let visible = match filter {
                    TimelinePropFilter::All => true,
                    TimelinePropFilter::AnimatedOnly => !keyframes.is_empty(),
                    TimelinePropFilter::Single(target) => prop == target,
                };
                if visible {
                    rows.push(TimelineDisplayRow::Property {
                        layer_id: layer.id.clone(),
                        prop,
                        keyframes,
                        y_top: y,
                        height: TIMELINE_PROP_ROW_HEIGHT,
                    });
                    y += TIMELINE_PROP_ROW_HEIGHT;
                }
            }
        }
    }
    rows
}

fn move_anim_keyframe<T: Clone + PartialEq>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    from_frame: u32,
    to_frame: u32,
) -> bool {
    if from_frame == to_frame {
        return false;
    }
    let Some(existing) = track
        .keyframes()
        .and_then(|kfs| kfs.iter().find(|k| k.frame == from_frame))
        .cloned()
    else {
        return false;
    };
    track.remove_keyframe(from_frame);
    let mut moved = existing;
    moved.frame = to_frame;
    track.set_keyframe(moved);
    true
}

impl KagariStudio {
    pub(crate) fn toggle_timeline_layer_expanded(&mut self, layer_id: &str) {
        if !self.expanded_timeline_layers.remove(layer_id) {
            self.expanded_timeline_layers.insert(layer_id.to_owned());
        }
        self.request_ui_redraw();
    }

    pub(crate) fn toggle_selected_timeline_properties(&mut self) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        self.toggle_timeline_layer_expanded(&id);
    }

    pub(crate) fn toggle_property_keyframe_at_current(
        &mut self,
        layer_id: &str,
        prop: TimelinePropKind,
    ) -> bool {
        let frame = self.current_frame;
        let mut changed = false;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        {
            match prop {
                TimelinePropKind::Position => {
                    if !layer.transform.position.remove_keyframe(frame) {
                        let v = layer.transform.position.evaluate(frame);
                        layer.transform.position.set_keyframe(Keyframe::new(
                            frame,
                            v,
                            InterpolationType::Linear,
                        ));
                    }
                    changed = true;
                }
                TimelinePropKind::Anchor => {
                    if !layer.transform.anchor_point.remove_keyframe(frame) {
                        let v = layer.transform.anchor_point.evaluate(frame);
                        layer.transform.anchor_point.set_keyframe(Keyframe::new(
                            frame,
                            v,
                            InterpolationType::Linear,
                        ));
                    }
                    changed = true;
                }
                TimelinePropKind::Scale => {
                    if !layer.transform.scale.remove_keyframe(frame) {
                        let v = layer.transform.scale.evaluate(frame);
                        layer.transform.scale.set_keyframe(Keyframe::new(
                            frame,
                            v,
                            InterpolationType::Linear,
                        ));
                    }
                    changed = true;
                }
                TimelinePropKind::Rotation => {
                    if !layer.transform.rotation.remove_keyframe(frame) {
                        let v = layer.transform.rotation.evaluate(frame);
                        layer.transform.rotation.set_keyframe(Keyframe::new(
                            frame,
                            v,
                            InterpolationType::Linear,
                        ));
                    }
                    changed = true;
                }
                TimelinePropKind::Opacity => {
                    if !layer.transform.opacity.remove_keyframe(frame) {
                        let v = layer.transform.opacity.evaluate(frame);
                        layer.transform.opacity.set_keyframe(Keyframe::new(
                            frame,
                            v,
                            InterpolationType::Linear,
                        ));
                    }
                    changed = true;
                }
            }
        }
        if changed {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
            self.request_ui_redraw();
        }
        changed
    }

    pub(crate) fn move_property_keyframe(
        &mut self,
        layer_id: &str,
        prop: TimelinePropKind,
        from_frame: u32,
        to_frame: u32,
    ) -> bool {
        let mut moved = false;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        {
            moved = match prop {
                TimelinePropKind::Position => {
                    move_anim_keyframe(&mut layer.transform.position, from_frame, to_frame)
                }
                TimelinePropKind::Anchor => {
                    move_anim_keyframe(&mut layer.transform.anchor_point, from_frame, to_frame)
                }
                TimelinePropKind::Scale => {
                    move_anim_keyframe(&mut layer.transform.scale, from_frame, to_frame)
                }
                TimelinePropKind::Rotation => {
                    move_anim_keyframe(&mut layer.transform.rotation, from_frame, to_frame)
                }
                TimelinePropKind::Opacity => {
                    move_anim_keyframe(&mut layer.transform.opacity, from_frame, to_frame)
                }
            };
        }
        if moved {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
            self.request_ui_redraw();
        }
        moved
    }

    pub(crate) fn timeline_max_vertical_scroll(&self, canvas_height: f64) -> f64 {
        let layers = self.timeline_layers();
        let display_rows = build_timeline_display_rows_filtered(
            &layers,
            &self.expanded_timeline_layers,
            self.timeline_prop_filter,
        );
        let total_rows_h = display_rows.last().map_or(0.0, |r| match r {
            TimelineDisplayRow::Layer { y_top, height, .. }
            | TimelineDisplayRow::Property { y_top, height, .. } => y_top + height,
        });
        (total_rows_h - (canvas_height - 22.0).max(0.0)).max(0.0)
    }

    /// Expand property rows for all layers in the active composition.
    pub(crate) fn expand_all_timeline_layers(&mut self) -> usize {
        let ids: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .map(|l| l.id.clone())
            .collect();
        let mut count = 0usize;
        for id in ids {
            if self.expanded_timeline_layers.insert(id) {
                count += 1;
            }
        }
        self.request_ui_redraw();
        count
    }

    /// Collapse all expanded layer property rows on the timeline.
    pub(crate) fn collapse_all_timeline_layers(&mut self) -> usize {
        let count = self.expanded_timeline_layers.len();
        if count > 0 {
            self.expanded_timeline_layers.clear();
            self.request_ui_redraw();
        }
        count
    }

    /// Toggle-reveal all layers that have at least one animated Transform property (AE `U` across comp).
    pub(crate) fn reveal_animated_timeline_layers(&mut self) -> usize {
        let animated_ids: Vec<String> = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| {
                TimelinePropKind::ALL
                    .iter()
                    .any(|&p| !layer_prop_keyframes(l, p).is_empty())
            })
            .map(|l| l.id.clone())
            .collect();
        if animated_ids.is_empty() {
            return 0;
        }
        let all_already_expanded = animated_ids
            .iter()
            .all(|id| self.expanded_timeline_layers.contains(id));
        if all_already_expanded {
            for id in &animated_ids {
                self.expanded_timeline_layers.remove(id);
            }
        } else {
            self.expanded_timeline_layers.clear();
            for id in &animated_ids {
                self.expanded_timeline_layers.insert(id.clone());
            }
        }
        self.request_ui_redraw();
        animated_ids.len()
    }

    /// Shift all keyframes on the selected unlocked layer by `delta` frames without moving its bar.
    pub(crate) fn shift_selected_layer_keyframes_by(&mut self, delta: i64) -> bool {
        if delta == 0 {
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
        layer.shift_timeline_animation_frames(delta);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.request_ui_redraw();
        true
    }

    /// Set AE-style timeline property filter (`All`, `AnimatedOnly` / `U`, or `Single(P/A/S/R/T)`).
    pub(crate) fn set_timeline_prop_filter(&mut self, filter: TimelinePropFilter) {
        let same_single = matches!(
            (self.timeline_prop_filter, filter),
            (TimelinePropFilter::Single(a), TimelinePropFilter::Single(b)) if a == b
        );
        if let Some(id) = self.selected_layer_id.clone() {
            if same_single && self.expanded_timeline_layers.contains(&id) {
                self.expanded_timeline_layers.remove(&id);
                self.timeline_prop_filter = TimelinePropFilter::All;
                self.request_ui_redraw();
                return;
            }
            self.expanded_timeline_layers.insert(id);
        }
        self.timeline_prop_filter = filter;
        if let TimelinePropFilter::Single(prop) = filter {
            self.graph_channel = match prop {
                TimelinePropKind::Position => GraphChannel::PositionX,
                TimelinePropKind::Anchor => GraphChannel::AnchorX,
                TimelinePropKind::Scale => GraphChannel::ScaleX,
                TimelinePropKind::Rotation => GraphChannel::Rotation,
                TimelinePropKind::Opacity => GraphChannel::Opacity,
            };
        }
        self.request_ui_redraw();
    }
}

/// Counts layers and keyframes under a Shift-drag marquee using the same
/// geometry as `apply_timeline_marquee_selection` so the live HUD matches the
/// selection that lands on release.
#[allow(clippy::too_many_arguments)]
pub(crate) fn timeline_marquee_hits(
    display_rows: &[TimelineDisplayRow],
    layers: &[kagari_vfx::core::timeline::Layer],
    timeline_width: f64,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    composition: &kagari_vfx::core::timeline::Composition,
    mx0: f64,
    my0: f64,
    mx1: f64,
    my1: f64,
) -> (usize, usize) {
    let (min_x, max_x) = (mx0.min(mx1), mx0.max(mx1));
    let (min_y, max_y) = (my0.min(my1), my0.max(my1));
    let (mut layer_hits, mut key_hits) = (0usize, 0usize);
    let key_x = |frame: u32| timeline_width * (f64::from(frame) - timeline_start) / visible_frames;
    for drow in display_rows {
        match drow {
            TimelineDisplayRow::Layer {
                layer_idx, y_top, ..
            } => {
                let Some(layer) = layers.get(*layer_idx) else {
                    continue;
                };
                let row_top = 22.0 + y_top - vertical_scroll;
                if row_top + 28.0 < min_y || row_top > max_y {
                    continue;
                }
                let clip_start = key_x(layer.in_frame);
                let clip_end = key_x(layer.out_frame);
                if clip_end >= min_x && clip_start <= max_x {
                    layer_hits += 1;
                }
                let center_y = row_top + 14.0;
                if center_y >= min_y && center_y <= max_y {
                    for kf in layer_keyframe_frames_for_composition(composition, layer) {
                        let kx = key_x(kf);
                        if kx >= min_x && kx <= max_x {
                            key_hits += 1;
                        }
                    }
                }
            }
            TimelineDisplayRow::Property {
                keyframes,
                y_top,
                height,
                ..
            } => {
                let center_y = 22.0 + y_top + height * 0.5 - vertical_scroll;
                if center_y >= min_y && center_y <= max_y {
                    for &kf in keyframes {
                        let kx = key_x(kf);
                        if kx >= min_x && kx <= max_x {
                            key_hits += 1;
                        }
                    }
                }
            }
        }
    }
    (layer_hits, key_hits)
}

/// Compact pill beside the marquee rectangle showing how many items will be
/// selected when the drag is released.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_marquee_hud(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    marquee_x: f64,
    marquee_y: f64,
    layer_hits: usize,
    key_hits: usize,
) {
    let label = if key_hits > 0 {
        format!("{key_hits} keys")
    } else {
        format!("{layer_hits} layers")
    };
    let hud_w = (label.chars().count() as f64 * 6.0 + 16.0).max(74.0);
    let hud_x = (x + marquee_x + 6.0).clamp(x + 4.0, (x + width - hud_w - 4.0).max(x + 4.0));
    let hud_y = (y + marquee_y + 6.0).clamp(y + 24.0, (y + height - 22.0).max(y + 24.0));
    let rect = RoundedRect::new(hud_x, hud_y, hud_x + hud_w, hud_y + 18.0, 4.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(12, 20, 28, 232),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgb8(96, 224, 255),
        None,
        &rect,
    );
    context.draw_text(
        scene,
        bounds,
        &label,
        hud_x + 8.0,
        hud_y + 3.0,
        9.5,
        Color::from_rgb8(224, 246, 255),
        None,
    );
}
