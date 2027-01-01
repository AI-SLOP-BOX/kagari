//! Magnetic hover readout for timeline property keyframes, matching the graph
//! hover snapping so animators can read which key and interpolation they are
//! about to grab before clicking.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct TimelineKeyHoverTarget {
    pub(crate) frame: u32,
    pub(crate) prop: TimelinePropKind,
    pub(crate) shape: TimelineKeyframeShape,
    pub(crate) kx: f64,
    pub(crate) cy: f64,
    pub(crate) row_y: f64,
    pub(crate) row_h: f64,
}

/// Pick the nearest visible property keyframe within `snap_px` of the pointer
/// in scene coordinates, considering only the row under the pointer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn timeline_key_hover_target(
    display_rows: &[TimelineDisplayRow],
    layers: &[kagari_vfx::core::timeline::Layer],
    hx: f64,
    hy: f64,
    x: f64,
    tracks_top: f64,
    width: f64,
    vertical_scroll: f64,
    timeline_start: f64,
    visible_frames: f64,
    duration_frames: u32,
    snap_px: f64,
) -> Option<TimelineKeyHoverTarget> {
    let visible_frames = visible_frames.max(1.0);
    display_rows.iter().find_map(|row| match row {
        TimelineDisplayRow::Property {
            layer_id,
            prop,
            keyframes,
            y_top,
            height,
        } => {
            let row_y = tracks_top + y_top - vertical_scroll;
            if !(row_y..row_y + height).contains(&hy) {
                return None;
            }
            let owner = layers.iter().find(|l| l.id == *layer_id);
            keyframes
                .iter()
                .filter_map(|&kf| {
                    let kx = x
                        + width * (f64::from(kf.min(duration_frames)) - timeline_start)
                            / visible_frames;
                    let d = (kx - hx).abs();
                    (d <= snap_px).then_some((kf, kx, d))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(kf, kx, _)| TimelineKeyHoverTarget {
                    frame: kf,
                    prop: *prop,
                    shape: owner
                        .map(|l| layer_prop_keyframe_shape(l, *prop, kf))
                        .unwrap_or(TimelineKeyframeShape::Linear),
                    kx,
                    cy: row_y + height * 0.5,
                    row_y,
                    row_h: *height,
                })
        }
        _ => None,
    })
}

fn prop_short_label(prop: TimelinePropKind) -> &'static str {
    match prop {
        TimelinePropKind::Position => "Pos",
        TimelinePropKind::Anchor => "Anchor",
        TimelinePropKind::Scale => "Scale",
        TimelinePropKind::Rotation => "Rot",
        TimelinePropKind::Opacity => "Opacity",
    }
}

fn shape_label(shape: TimelineKeyframeShape) -> &'static str {
    match shape {
        TimelineKeyframeShape::Linear => "Linear",
        TimelineKeyframeShape::Hold => "Hold",
        TimelineKeyframeShape::Bezier => "Bezier",
    }
}

/// Gold halo + cached readout pill showing the hovered key's frame, timecode,
/// property and interpolation shape. Zero per-move bindings; glyphs cached.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_key_hover_if_near(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    display_rows: &[TimelineDisplayRow],
    layers: &[kagari_vfx::core::timeline::Layer],
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    hx: f64,
    hy: f64,
    vertical_scroll: f64,
    timeline_start: f64,
    visible_frames: f64,
    duration_frames: u32,
    fps: u32,
) {
    let Some(target) = timeline_key_hover_target(
        display_rows,
        layers,
        hx,
        hy,
        x,
        y + 22.0,
        width,
        vertical_scroll,
        timeline_start,
        visible_frames,
        duration_frames,
        9.0,
    ) else {
        return;
    };
    let TimelineKeyHoverTarget {
        frame,
        prop,
        shape,
        kx,
        cy,
        row_y,
        row_h,
    } = target;
    let fps = fps.max(1);
    let label = format!(
        "◆ F{} · {} · {} {}",
        frame,
        format_timecode(frame, fps),
        prop_short_label(prop),
        shape_label(shape)
    );
    scene.stroke(
        &Stroke::new(1.4),
        Affine::IDENTITY,
        Color::from_rgba8(255, 206, 96, 130),
        None,
        &Line::new((kx, row_y), (kx, row_y + row_h)),
    );
    scene.stroke(
        &Stroke::new(1.4),
        Affine::IDENTITY,
        Color::from_rgb8(255, 206, 96),
        None,
        &Circle::new((kx, cy), 7.0),
    );
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    struct KeyHoverPillKey {
        frame: u32,
        fps: u32,
        scale: u32,
        prop: u8,
        shape: u8,
    }
    let prop_id = match prop {
        TimelinePropKind::Position => 0,
        TimelinePropKind::Anchor => 1,
        TimelinePropKind::Scale => 2,
        TimelinePropKind::Rotation => 3,
        TimelinePropKind::Opacity => 4,
    };
    let shape_id = match shape {
        TimelineKeyframeShape::Linear => 0,
        TimelineKeyframeShape::Hold => 1,
        TimelineKeyframeShape::Bezier => 2,
    };
    let key = KeyHoverPillKey {
        frame,
        fps,
        scale: bounds.scale_factor.to_bits(),
        prop: prop_id,
        shape: shape_id,
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<KeyHoverPillKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(96)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 96 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            9.5,
            Color::from_rgb8(255, 224, 156),
            None,
        );
        cache.insert(key, scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 80.0, 240.0);
    let pill_h = 14.0;
    let px = if kx + 10.0 + pill_w <= x + width {
        kx + 10.0
    } else {
        (kx - pill_w - 10.0).max(x + 2.0)
    };
    let py = (row_y + row_h + 1.5)
        .max(y + 36.0)
        .min((y + height - pill_h - 2.0).max(y + 36.0));
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(44, 32, 14, 240),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgb8(255, 206, 96),
        None,
        &rect,
    );
    scene.append(
        cache.get(&key).unwrap(),
        Some(Affine::translate((px + 5.0, py + 2.0))),
    );
}

/// Cycle a timeline property key's interpolation (Linear -> Bezier -> Hold),
/// matching the graph editor's right-click behavior.
pub(crate) fn cycle_timeline_prop_interpolation(
    comp: &mut kagari_vfx::core::timeline::Composition,
    layer_id: &str,
    prop: TimelinePropKind,
    frame: u32,
    fps: u32,
) -> bool {
    let Some(layer) = comp.layers.iter_mut().find(|l| l.id == layer_id) else {
        return false;
    };
    match prop {
        TimelinePropKind::Position => {
            cycle_track_interpolation(&mut layer.transform.position, frame, fps)
        }
        TimelinePropKind::Anchor => {
            cycle_track_interpolation(&mut layer.transform.anchor_point, frame, fps)
        }
        TimelinePropKind::Scale => {
            cycle_track_interpolation(&mut layer.transform.scale, frame, fps)
        }
        TimelinePropKind::Rotation => {
            cycle_track_interpolation(&mut layer.transform.rotation, frame, fps)
        }
        TimelinePropKind::Opacity => {
            cycle_track_interpolation(&mut layer.transform.opacity, frame, fps)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_key_hover_target_picks_nearest_key_in_hovered_row() {
        let rows = vec![
            TimelineDisplayRow::Property {
                layer_id: "L1".into(),
                prop: TimelinePropKind::Position,
                keyframes: vec![10, 30],
                y_top: 28.0,
                height: TIMELINE_PROP_ROW_HEIGHT,
            },
            TimelineDisplayRow::Property {
                layer_id: "L1".into(),
                prop: TimelinePropKind::Opacity,
                keyframes: vec![20],
                y_top: 48.0,
                height: TIMELINE_PROP_ROW_HEIGHT,
            },
        ];
        // x=0, width=200, timeline 0..100 => 2 px/frame; key 10 at x=20, key 30 at x=60.
        let hit = timeline_key_hover_target(
            &rows, &[], 23.0, 22.0 + 28.0 + 10.0, 0.0, 22.0, 200.0, 0.0, 0.0, 100.0, 100, 9.0,
        );
        assert_eq!(hit.map(|t| t.frame), Some(10));
        let miss = timeline_key_hover_target(
            &rows, &[], 40.0, 22.0 + 28.0 + 10.0, 0.0, 22.0, 200.0, 0.0, 0.0, 100.0, 100, 9.0,
        );
        assert!(miss.is_none());
        let other_row = timeline_key_hover_target(
            &rows, &[], 40.0, 22.0 + 48.0 + 10.0, 0.0, 22.0, 200.0, 0.0, 0.0, 100.0, 100, 9.0,
        );
        assert_eq!(
            other_row.map(|t| (t.frame, t.prop)),
            Some((20, TimelinePropKind::Opacity))
        );
    }
}

/// A short-lived visual acknowledgement for J/K keyframe navigation: confirms
/// which key ordinal we landed on, or warns that a boundary was hit.
pub(crate) struct KeyNavFeedback {
    pub(crate) frame: u32,
    pub(crate) label: String,
    pub(crate) boundary: bool,
    pub(crate) started_at: std::time::Instant,
}

impl KeyNavFeedback {
    pub(crate) const DURATION_MS: u64 = 1350;

    pub(crate) fn progress(&self) -> Option<f64> {
        let ms = self.started_at.elapsed().as_millis();
        if ms >= u128::from(Self::DURATION_MS) {
            None
        } else {
            Some(ms as f64 / Self::DURATION_MS as f64)
        }
    }
}

/// Unique sorted keyframe frames across transform, masks, trim, text and effects.
pub(crate) fn layer_bar_key_frames(
    layer: &kagari_vfx::core::timeline::Layer,
) -> Vec<u32> {
    let mut frames = layer_keyframe_frames(layer);
    frames.sort_unstable();
    frames.dedup();
    frames
}

/// Small gold diamonds along the bottom inside edge of a collapsed layer bar so
/// key density and positions read at a glance without expanding property rows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_collapsed_layer_key_ticks(
    scene: &mut Scene,
    layer: &kagari_vfx::core::timeline::Layer,
    x: f64,
    width: f64,
    timeline_start: f64,
    visible_frames: f64,
    duration_frames: u32,
    row_y: f64,
    track_height: f64,
) {
    if track_height < 16.0 || width <= 0.0 {
        return;
    }
    let cy = row_y + track_height - 5.5;
    for kf in layer_bar_key_frames(layer) {
        let kx = x + width * (f64::from(kf.min(duration_frames)) - timeline_start)
            / visible_frames.max(1.0);
        if kx < x + 1.0 || kx > x + width - 1.0 {
            continue;
        }
        let mut d = vello::kurbo::BezPath::new();
        d.move_to((kx, cy - 2.5));
        d.line_to((kx + 2.5, cy));
        d.line_to((kx, cy + 2.5));
        d.line_to((kx - 2.5, cy));
        d.close_path();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(10, 12, 16, 190),
            None,
            &d,
        );
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(255, 216, 124, 232),
            None,
            &d,
        );
    }
}

fn paint_cached_pill(
    scene: &mut Scene,
    cache: &mut std::collections::HashMap<String, Scene>,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    label: &str,
    text_rgb: (u8, u8, u8),
    cx: f64,
    py: f64,
    x: f64,
    width: f64,
    accent: (u8, u8, u8),
    bg: (u8, u8, u8, u8),
) {
    let key = format!("{}|{}", bounds.scale_factor.to_bits(), label);
    if !cache.contains_key(&key) {
        if cache.len() >= 128 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            label,
            0.0,
            0.0,
            9.5,
            Color::from_rgb8(text_rgb.0, text_rgb.1, text_rgb.2),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(label, 110.0, 320.0);
    let pill_h = 15.5;
    let px = (cx - pill_w * 0.5).clamp(x + 3.0, (x + width - pill_w - 3.0).max(x + 3.0));
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.5);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(bg.0, bg.1, bg.2, bg.3), None, &rect);
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgb8(accent.0, accent.1, accent.2),
        None,
        &rect,
    );
    if let Some(cached) = cache.get(&key) {
        scene.append(cached, Some(Affine::translate((px + 6.0, py + 2.2))));
    }
}

impl KagariStudio {
    pub(crate) fn key_nav_feedback_fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if !self.clean_feed_enabled {
            if let Some(fb) = &self.key_nav_feedback {
                if let Some(p) = fb.progress() {
                    ((p * 28.0).round() as u32).hash(&mut h);
                    fb.frame.hash(&mut h);
                    fb.boundary.hash(&mut h);
                }
            }
        }
        h.finish()
    }

    /// Timeline overlay for J/K arrival feedback and collapsed layer-bar key hover.
    pub(crate) fn draw_timeline_key_journey_overlay(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        timeline_start: f64,
        visible_frames: f64,
    ) {
        if self.clean_feed_enabled || width < 80.0 || height < 50.0 {
            return;
        }
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        static CACHE: OnceLock<Mutex<HashMap<String, Scene>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(|| Mutex::new(HashMap::with_capacity(128)))
            .lock()
            .unwrap();
        let fps = self.project_fps.max(1);
        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);

        // 1. Short-lived J/K feedback badge and key arrival ripple rings.
        if let Some(fb) = &self.key_nav_feedback {
            if let Some(t) = fb.progress() {
                let kx = x
                    + width * (f64::from(fb.frame.min(duration)) - timeline_start)
                        / visible_frames.max(1.0);
                if kx >= x - 40.0 && kx <= x + width + 40.0 {
                    let accent = if fb.boundary {
                        (255, 158, 108)
                    } else {
                        (255, 214, 120)
                    };
                    let bg = if fb.boundary {
                        (42, 22, 16, 242)
                    } else {
                        (34, 27, 13, 242)
                    };
                    let text_rgb = if fb.boundary {
                        (255, 198, 164)
                    } else {
                        (255, 230, 164)
                    };
                    let alpha = (255.0 * (1.0 - t * 0.7)) as u8;
                    scene.stroke(
                        &Stroke::new(1.5),
                        Affine::IDENTITY,
                        Color::from_rgba8(accent.0, accent.1, accent.2, alpha / 2),
                        None,
                        &Line::new((kx, y + 22.0), (kx, y + height)),
                    );
                    if !fb.boundary {
                        let rows = build_timeline_display_rows_filtered(
                            &self.timeline_layers(),
                            &self.expanded_timeline_layers,
                            self.timeline_prop_filter,
                        );
                        for row in &rows {
                            if let TimelineDisplayRow::Property {
                                y_top,
                                height: rh,
                                keyframes,
                                ..
                            } = row
                            {
                                if !keyframes.contains(&fb.frame) {
                                    continue;
                                }
                                let ry = y + 22.0 + y_top - self.timeline_vertical_scroll;
                                if ry + rh < y + 22.0 || ry > y + height {
                                    continue;
                                }
                                let cy = ry + rh * 0.5;
                                let ring_r = 5.5 + t * 14.0;
                                scene.stroke(
                                    &Stroke::new(1.3),
                                    Affine::IDENTITY,
                                    Color::from_rgba8(accent.0, accent.1, accent.2, alpha),
                                    None,
                                    &vello::kurbo::Circle::new((kx, cy), ring_r),
                                );
                            }
                        }
                    }
                    paint_cached_pill(
                        scene, &mut cache, context, bounds, &fb.label, text_rgb,
                        kx, y + 39.0, x, width, accent, bg,
                    );
                }
            }
        }

        // 2. Hover readout on collapsed layer-bar key ticks.
        let Some([hx, hy]) = self.timeline_hover_pos else {
            return;
        };
        if self.timeline_clip_drag.is_some() || self.timeline_scrubbing {
            return;
        }
        let (sx, sy) = (hx + x, hy + y);
        if !(x..=x + width).contains(&sx) || !(y + 22.0..=y + height).contains(&sy) {
            return;
        }
        let layers = self.timeline_layers();
        let rows = build_timeline_display_rows_filtered(
            &layers,
            &self.expanded_timeline_layers,
            self.timeline_prop_filter,
        );
        for row in &rows {
            let TimelineDisplayRow::Layer {
                layer_idx,
                y_top,
                height: rh,
            } = row
            else {
                continue;
            };
            let row_y = y + 22.0 + y_top - self.timeline_vertical_scroll;
            if !(row_y..row_y + rh).contains(&sy) || row_y > y + height || row_y + rh < y + 22.0 {
                continue;
            }
            let Some(layer) = layers.get(*layer_idx) else {
                continue;
            };
            if self.expanded_timeline_layers.contains(&layer.id) {
                continue;
            }
            let frames = layer_bar_key_frames(layer);
            let nearest = frames
                .iter()
                .filter_map(|&kf| {
                    let kx = x
                        + width * (f64::from(kf.min(duration)) - timeline_start)
                            / visible_frames.max(1.0);
                    let d = (kx - sx).abs();
                    (d <= 8.0).then_some((kf, kx, d))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let Some((kf, kx, _)) = nearest else {
                continue;
            };
            let cy = row_y + rh - 5.5;
            scene.stroke(
                &Stroke::new(1.3),
                Affine::IDENTITY,
                Color::from_rgb8(255, 224, 140),
                None,
                &vello::kurbo::Circle::new((kx, cy), 5.2),
            );
            let en = crate::ame_studio_rust_i18n::active_locale_is_en();
            let label = if en {
                format!(
                    "◆ F{} · {} · {} keys (U)",
                    kf,
                    format_timecode(kf, fps),
                    frames.len()
                )
            } else {
                format!(
                    "◆ F{} · {} · キー {}個 (U)",
                    kf,
                    format_timecode(kf, fps),
                    frames.len()
                )
            };
            paint_cached_pill(
                scene, &mut cache, context, bounds, &label, (255, 230, 170),
                kx, (row_y + rh + 1.5).max(y + 36.0).min(y + height - 17.5),
                x, width, (255, 206, 96), (44, 32, 14, 242),
            );
        }
    }
}
