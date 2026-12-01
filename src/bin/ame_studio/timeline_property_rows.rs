//! Expandable per-layer Transform property rows & keyframe retiming on the timeline.

use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::timeline::Layer;

pub(crate) const TIMELINE_LAYER_ROW_HEIGHT: f64 = 28.0;
pub(crate) const TIMELINE_PROP_ROW_HEIGHT: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

pub(crate) fn build_timeline_display_rows(
    layers: &[Layer],
    expanded: &std::collections::HashSet<String>,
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
                rows.push(TimelineDisplayRow::Property {
                    layer_id: layer.id.clone(),
                    prop,
                    keyframes: layer_prop_keyframes(layer, prop),
                    y_top: y,
                    height: TIMELINE_PROP_ROW_HEIGHT,
                });
                y += TIMELINE_PROP_ROW_HEIGHT;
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

impl AfterEffectsStudio {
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
                        layer
                            .transform
                            .position
                            .set_keyframe(Keyframe::new(frame, v, InterpolationType::Linear));
                    }
                    changed = true;
                }
                TimelinePropKind::Anchor => {
                    if !layer.transform.anchor_point.remove_keyframe(frame) {
                        let v = layer.transform.anchor_point.evaluate(frame);
                        layer
                            .transform
                            .anchor_point
                            .set_keyframe(Keyframe::new(frame, v, InterpolationType::Linear));
                    }
                    changed = true;
                }
                TimelinePropKind::Scale => {
                    if !layer.transform.scale.remove_keyframe(frame) {
                        let v = layer.transform.scale.evaluate(frame);
                        layer
                            .transform
                            .scale
                            .set_keyframe(Keyframe::new(frame, v, InterpolationType::Linear));
                    }
                    changed = true;
                }
                TimelinePropKind::Rotation => {
                    if !layer.transform.rotation.remove_keyframe(frame) {
                        let v = layer.transform.rotation.evaluate(frame);
                        layer
                            .transform
                            .rotation
                            .set_keyframe(Keyframe::new(frame, v, InterpolationType::Linear));
                    }
                    changed = true;
                }
                TimelinePropKind::Opacity => {
                    if !layer.transform.opacity.remove_keyframe(frame) {
                        let v = layer.transform.opacity.evaluate(frame);
                        layer
                            .transform
                            .opacity
                            .set_keyframe(Keyframe::new(frame, v, InterpolationType::Linear));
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
        let display_rows = build_timeline_display_rows(&layers, &self.expanded_timeline_layers);
        let total_rows_h = display_rows.last().map_or(0.0, |r| match r {
            TimelineDisplayRow::Layer { y_top, height, .. }
            | TimelineDisplayRow::Property { y_top, height, .. } => y_top + height,
        });
        (total_rows_h - (canvas_height - 22.0).max(0.0)).max(0.0)
    }
}
