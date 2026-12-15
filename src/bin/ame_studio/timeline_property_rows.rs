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
