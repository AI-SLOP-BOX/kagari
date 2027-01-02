use super::*;

impl KagariStudio {
    /// Live readouts painted on canvas while a drag is in progress.
    ///
    /// Drag moves update the model and host state only: writing leaf bindings
    /// would invalidate the cached `.ame` view tree and force a full re-lower
    /// on every pointer move. These canvases read the same host state directly
    /// so the inspector still shows live numbers at paint speed.
    pub(crate) fn try_draw_overlay_canvas(
        &self,
        canvas_id: &str,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> bool {
        if canvas_id == "kagari.live_work_area_label" {
            let label = self.live_work_area_label();
            draw_cached_work_area_label(scene, context, bounds, x, y, width, height, &label);
            return true;
        }
        if canvas_id.starts_with("kagari.scrub_timecode") {
            let comp = self.project_model.active_composition();
            let label = format_timecode(
                self.current_frame.saturating_add(comp.start_timecode_frames),
                comp.fps.max(1),
            );
            let accent = canvas_id.ends_with("_accent");
            draw_scrub_timecode_canvas(scene, context, bounds, x, y, width, height, &label, accent);
            return true;
        }
        let text = match canvas_id {
            "kagari.live_position_x" => format_compact_value(self.position_x),
            "kagari.live_position_y" => format_compact_value(self.position_y),
            "kagari.live_scale_x" => format_compact_value(self.scale_x),
            "kagari.live_scale_y" => format_compact_value(self.scale_y),
            "kagari.live_rotation" => format_compact_value(self.rotation_degrees),
            "kagari.live_layer_in" | "kagari.live_layer_out" => {
                let lid = self
                    .timeline_clip_drag
                    .as_ref()
                    .map(|d| d.layer_id.clone())
                    .or_else(|| self.selected_layer_id.clone());
                let frame = lid.and_then(|id| {
                    self.project_model
                        .active_composition()
                        .layers
                        .iter()
                        .find(|l| l.id == id)
                        .map(|l| {
                            if canvas_id == "kagari.live_layer_in" {
                                l.in_frame
                            } else {
                                l.out_frame
                            }
                        })
                });
                frame.unwrap_or(0).to_string()
            }
            "kagari.live_work_area_start" | "kagari.live_work_area_end" => {
                let last = self
                    .project_model
                    .active_composition()
                    .duration_frames
                    .saturating_sub(1);
                let (start, end) = self.playback_range.unwrap_or((0, last));
                if canvas_id == "kagari.live_work_area_start" {
                    start.to_string()
                } else {
                    end.to_string()
                }
            }
            _ => return false,
        };
        draw_scrub_timecode_canvas(scene, context, bounds, x, y, width, height, &text, false);
        true
    }
}

impl KagariStudio {
    /// Live work-area range caption read directly from `playback_range` at paint
    /// time, so work-area drag moves update it without per-move leaf bindings.
    pub(crate) fn live_work_area_label(&self) -> String {
        let comp = self.project_model.active_composition();
        let Some((start, end)) = self.playback_range else {
            return crate::ame_studio_rust_i18n::tr("全体");
        };
        let last = comp.duration_frames.saturating_sub(1);
        let start = start.min(last);
        let end = end.min(last).max(start);
        crate::ame_studio_rust_i18n::trf(
            "範囲 {}–{}",
            &[
                &format_timecode(start.saturating_add(comp.start_timecode_frames), comp.fps),
                &format_timecode(end.saturating_add(comp.start_timecode_frames), comp.fps),
            ],
        )
    }
}

/// Matches AmeUI compact `DragValue` text (`f32::to_string()`).
fn format_compact_value(value: f64) -> String {
    (value as f32).to_string()
}

impl KagariStudio {
    /// True when the playhead sits exactly on a keyframe of the selected layer
    /// (including camera/light keyframes bound to that layer).
    pub(crate) fn current_frame_on_selected_layer_key(&self) -> bool {
        let comp = self.project_model.active_composition();
        let Some(layer) = self
            .selected_layer_id
            .as_deref()
            .and_then(|id| comp.layers.iter().find(|layer| layer.id == id))
        else {
            return false;
        };
        layer_keyframe_frames_for_composition(comp, layer)
            .binary_search(&self.current_frame)
            .is_ok()
    }
}

impl KagariStudio {
    /// Composition markers are authoritative for beat/shot/VFX notes (snapping,
    /// jumping, the marker panel), but were never painted on the timeline. Draw
    /// a colored pin + subtle guide at each marker, with a cached label pill on
    /// hover near the ruler.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_timeline_comp_markers(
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
        if width < 120.0 || self.clean_feed_enabled {
            return;
        }
        let comp = self.project_model.active_composition();
        if comp.markers.is_empty() {
            return;
        }
        let visible_frames = visible_frames.max(1.0);
        let hover = self
            .timeline_hover_pos
            .map(|[hx, hy]| (hx + x, hy + y));
        for marker in &comp.markers {
            let mx = x + width * (f64::from(marker.frame) - timeline_start) / visible_frames;
            if mx < x || mx > x + width {
                continue;
            }
            let rgb = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let (r, g, b) = (rgb(marker.color[0]), rgb(marker.color[1]), rgb(marker.color[2]));
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgba8(r, g, b, 60),
                None,
                &Line::new((mx, y + 9.0), (mx, y + height)),
            );
            let mut pin = BezPath::new();
            pin.move_to((mx - 4.5, y + 1.0));
            pin.line_to((mx + 4.5, y + 1.0));
            pin.line_to((mx, y + 8.5));
            pin.close_path();
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(r, g, b, 240),
                None,
                &pin,
            );
            scene.stroke(
                &Stroke::new(0.8),
                Affine::IDENTITY,
                Color::from_rgba8(10, 12, 16, 220),
                None,
                &pin,
            );
            let near_hover = hover.is_some_and(|(hx, hy)| (hx - mx).abs() <= 8.0 && hy <= y + 26.0);
            if !near_hover || marker.label.is_empty() {
                continue;
            }
            #[derive(Clone, PartialEq, Eq, Hash)]
            struct MarkerLabelKey {
                label: String,
                scale: u32,
            }
            let key = MarkerLabelKey {
                label: marker.label.clone(),
                scale: bounds.scale_factor.to_bits(),
            };
            use std::collections::HashMap;
            use std::sync::{Mutex, OnceLock};
            static CACHE: OnceLock<Mutex<HashMap<MarkerLabelKey, Scene>>> = OnceLock::new();
            let mut cache = CACHE
                .get_or_init(|| Mutex::new(HashMap::with_capacity(32)))
                .lock()
                .unwrap();
            if !cache.contains_key(&key) {
                if cache.len() >= 32 {
                    cache.clear();
                }
                let mut scratch = Scene::new();
                context.draw_text(
                    &mut scratch,
                    bounds,
                    &marker.label,
                    0.0,
                    0.0,
                    9.5,
                    Color::from_rgb8(236, 230, 255),
                    None,
                );
                cache.insert(key.clone(), scratch);
            }
            let pill_w = (marker.label.chars().count() as f64 * 6.8 + 12.0).clamp(40.0, 180.0);
            let pill_h = 14.0;
            let px = if mx + 8.0 + pill_w <= x + width {
                mx + 8.0
            } else {
                (mx - pill_w - 8.0).max(x + 2.0)
            };
            let py = y + 38.0;
            let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(24, 18, 36, 238),
                None,
                &rect,
            );
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgba8(r, g, b, 220),
                None,
                &rect,
            );
            scene.append(
                cache.get(&key).unwrap(),
                Some(Affine::translate((px + 6.0, py + 2.0))),
            );
        }
    }
}

/// Pick the nearest keyframe within `snap_px` of a scene-space x coordinate.
pub(crate) fn graph_hover_nearest_key(
    keys: &[(u32, f32)],
    hx: f64,
    x: f64,
    width: f64,
    timeline_start: f64,
    visible_frames: f64,
    snap_px: f64,
) -> Option<(u32, f32, f64)> {
    let visible_frames = visible_frames.max(1.0);
    keys.iter()
        .filter_map(|(f, v)| {
            let kx = x + width * (f64::from(*f) - timeline_start) / visible_frames;
            let d = (kx - hx).abs();
            (d <= snap_px).then_some((*f, *v, kx, d))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(f, v, kx, _)| (f, v, kx))
}

/// Graph hover crosshair with cached frame / timecode / interpolated value pill,
/// magnetically snapping to a nearby keyframe with a gold key readout.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_graph_hover_crosshair(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    hx: f64,
    hy: f64,
    timeline_start: f64,
    visible_frames: f64,
    fps: u32,
    keys: &[(u32, f32)],
    show_value: bool,
) {
    let snap = graph_hover_nearest_key(keys, hx, x, width, timeline_start, visible_frames, 9.0);
    let guide_x = snap.map_or(hx, |(_, _, kx)| kx);
    let snapped = snap.is_some();
    let guide_col = if snapped {
        Color::from_rgba8(255, 206, 96, 120)
    } else {
        Color::from_rgba8(148, 163, 184, 38)
    };
    scene.stroke(
        &Stroke::new(if snapped { 1.4 } else { 1.0 }),
        Affine::IDENTITY,
        guide_col,
        None,
        &Line::new((guide_x, y), (guide_x, y + height)),
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(148, 163, 184, 30),
        None,
        &Line::new((x, hy), (x + width, hy)),
    );
    if let Some((_, _, kx)) = snap {
        let mut d = BezPath::new();
        d.move_to((kx, y + 2.0));
        d.line_to((kx + 4.0, y + 6.0));
        d.line_to((kx, y + 10.0));
        d.line_to((kx - 4.0, y + 6.0));
        d.close_path();
        scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(255, 206, 96), None, &d);
    }
    let hover_frame = snap.map_or_else(
        || (timeline_start + ((hx - x) / width.max(1.0)) * visible_frames).round().max(0.0) as u32,
        |(f, _, _)| f,
    );
    let value = match snap {
        Some((_, v, _)) if show_value => Some(v),
        Some(_) => None,
        None if show_value => graph_hover_value(keys, hover_frame),
        None => None,
    };
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    struct GraphHoverKey {
        frame: u32,
        fps: u32,
        scale: u32,
        value_bits: u32,
        snapped: bool,
    }
    let key = GraphHoverKey {
        frame: hover_frame,
        fps: fps.max(1),
        scale: bounds.scale_factor.to_bits(),
        value_bits: value.map_or(0, f32::to_bits),
        snapped,
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<GraphHoverKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(96)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 96 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        let label = graph_hover_label(hover_frame, key.fps, value);
        let label = if snapped { format!("◆ {}", label) } else { label };
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            9.5,
            if snapped {
                Color::from_rgb8(255, 224, 156)
            } else {
                Color::from_rgb8(214, 236, 255)
            },
            None,
        );
        cache.insert(key, scratch);
    }
    let pill_w = match (snapped, value.is_some()) {
        (true, true) => 182.0,
        (true, false) => 122.0,
        (false, true) => 162.0,
        (false, false) => 104.0,
    };
    let pill_h = 14.0;
    let px = if guide_x + 8.0 + pill_w <= x + width {
        guide_x + 8.0
    } else {
        (guide_x - pill_w - 8.0).max(x + 2.0)
    };
    let py = (hy - pill_h - 6.0).max(y + 3.0);
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        if snapped { Color::from_rgba8(44, 32, 14, 240) } else { Color::from_rgba8(16, 26, 38, 232) },
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        if snapped { Color::from_rgb8(255, 206, 96) } else { Color::from_rgba8(96, 200, 255, 180) },
        None,
        &rect,
    );
    scene.append(cache.get(&key).unwrap(), Some(Affine::translate((px + 5.0, py + 2.0))));
}

/// Interpolates the graph value at `hover_frame` between keyframes, clamping
/// outside the key range to the nearest endpoint (matching `draw_value_graph`).
pub(crate) fn graph_hover_value(keys: &[(u32, f32)], hover_frame: u32) -> Option<f32> {
    if keys.is_empty() {
        return None;
    }
    let before = keys.iter().rev().find(|(f, _)| *f <= hover_frame);
    let after = keys.iter().find(|(f, _)| *f >= hover_frame);
    match (before, after) {
        (Some((f0, v0)), Some((f1, v1))) if f0 == f1 => Some(*v0),
        (Some((f0, v0)), Some((f1, v1))) => {
            let t = (f64::from(hover_frame - f0) / f64::from(f1 - f0)).clamp(0.0, 1.0);
            Some(v0 + (v1 - v0) * t as f32)
        }
        (Some((_, v)), None) | (None, Some((_, v))) => Some(*v),
        _ => None,
    }
}

fn graph_hover_label(hover_frame: u32, fps: u32, value: Option<f32>) -> String {
    match value {
        Some(v) => format!(
            "F{} · {} · {:.1}",
            hover_frame,
            format_timecode(hover_frame, fps),
            v
        ),
        None => format!("F{} · {}", hover_frame, format_timecode(hover_frame, fps)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_hover_value_interpolates_between_keys_and_clamps_outside() {
        let keys = [(10, 100.0), (30, 200.0)];
        assert_eq!(graph_hover_value(&keys, 10), Some(100.0));
        assert_eq!(graph_hover_value(&keys, 20), Some(150.0));
        assert_eq!(graph_hover_value(&keys, 30), Some(200.0));
        assert_eq!(graph_hover_value(&keys, 0), Some(100.0));
        assert_eq!(graph_hover_value(&keys, 99), Some(200.0));
        assert_eq!(graph_hover_value(&[], 20), None);
    }

    #[test]
    fn graph_hover_nearest_key_snaps_only_within_threshold() {
        let keys = [(10, 100.0), (30, 200.0)];
        // x=0, width=200, timeline 0..100 => 2 px/frame, key 10 at x=20, key 30 at x=60
        assert_eq!(graph_hover_nearest_key(&keys, 24.0, 0.0, 200.0, 0.0, 100.0, 9.0), Some((10, 100.0, 20.0)));
        assert_eq!(graph_hover_nearest_key(&keys, 58.0, 0.0, 200.0, 0.0, 100.0, 9.0), Some((30, 200.0, 60.0)));
        assert_eq!(graph_hover_nearest_key(&keys, 40.0, 0.0, 200.0, 0.0, 100.0, 9.0), None);
    }

    #[test]
    fn graph_hover_label_appends_interpolated_value() {
        assert_eq!(
            graph_hover_label(20, 30, Some(150.0)),
            "F20 · 00:00:00:20 · 150.0"
        );
        assert_eq!(graph_hover_label(20, 30, None), "F20 · 00:00:00:20");
    }
}

struct MotionPathData {
    samples: Vec<[f32; 2]>,
    keys: Vec<(u32, [f32; 2])>,
}

/// Draws the selected layer's animated position path in the viewer with
/// keyframe diamonds, equal-time velocity dots (dense = slow, sparse = fast)
/// and a current-position ring. Comp-space samples are cached so viewport
/// pan/zoom never triggers re-evaluation; zero text bindings are written.
pub(crate) fn draw_motion_path_overlay(
    app: &KagariStudio,
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame_index: u32,
) {
    if !app.motion_path_visible || app.clean_feed_enabled || width < 40.0 || height < 40.0 {
        return;
    }
    let Some(mapping) = app.viewport_mapping else {
        return;
    };
    let Some(layer) = app
        .selected_layer_id
        .as_deref()
        .and_then(|id| app.project_model.active_composition().layers.iter().find(|l| l.id == id))
    else {
        return;
    };
    if !layer.visible {
        return;
    }
    let track = &layer.transform.position;
    let Some(kfs) = track.keyframes() else {
        return;
    };
    if kfs.len() < 2 {
        return;
    }
    let first = kfs[0].frame.max(layer.in_frame);
    let last = kfs[kfs.len() - 1].frame.min(layer.out_frame.max(layer.in_frame));
    if last <= first {
        return;
    }
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut id_h = DefaultHasher::new();
    layer.id.hash(&mut id_h);
    let mut kf_h = DefaultHasher::new();
    for k in kfs {
        k.frame.hash(&mut kf_h);
        k.value[0].to_bits().hash(&mut kf_h);
        k.value[1].to_bits().hash(&mut kf_h);
    }
    let key = (id_h.finish(), kf_h.finish(), first, last);
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<(u64, u64, u32, u32), MotionPathData>>> =
        OnceLock::new();
    let mut cache = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new())).lock().unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 32 {
            cache.clear();
        }
        let span = last - first;
        let step = (span / 200).max(1);
        let mut samples = Vec::with_capacity((span / step + 2) as usize);
        let mut f = first;
        while f < last {
            let p = track.evaluate(f);
            samples.push([p[0], p[1]]);
            f = f.saturating_add(step);
        }
        let pl = track.evaluate(last);
        samples.push([pl[0], pl[1]]);
        let keys = kfs
            .iter()
            .filter(|k| k.frame >= first && k.frame <= last)
            .map(|k| (k.frame, k.value))
            .collect();
        cache.insert(key, MotionPathData { samples, keys });
    }
    let Some(data) = cache.get(&key) else {
        return;
    };
    let (map_left, map_top, scale_x, scale_y) = mapping;
    let to_screen = |p: [f32; 2]| -> (f64, f64) {
        (x + map_left + f64::from(p[0]) * scale_x, y + map_top + f64::from(p[1]) * scale_y)
    };
    let near = |px: f64, py: f64| {
        px >= x - 120.0 && px <= x + width + 120.0 && py >= y - 120.0 && py <= y + height + 120.0
    };
    let mut poly = BezPath::new();
    let mut pen = false;
    for (i, p) in data.samples.iter().enumerate() {
        let (sx, sy) = to_screen(*p);
        if !near(sx, sy) {
            pen = false;
            continue;
        }
        if pen {
            poly.line_to((sx, sy));
        } else {
            poly.move_to((sx, sy));
            pen = true;
        }
        // Equal-time spacing dots convey velocity (crowded = slow).
        if i % 2 == 0 {
            let dot = Circle::new((sx, sy), 1.8);
            scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(170, 238, 255, 175), None, &dot);
        }
    }
    scene.stroke(&Stroke::new(1.5), Affine::IDENTITY, Color::from_rgba8(96, 224, 255, 185), None, &poly);

    for (kf_frame, val) in &data.keys {
        let (sx, sy) = to_screen(*val);
        if sx < x - 20.0 || sx > x + width + 20.0 || sy < y - 20.0 || sy > y + height + 20.0 {
            continue;
        }
        let r = if *kf_frame == frame_index { 5.0 } else { 4.0 };
        let mut d = BezPath::new();
        d.move_to((sx, sy - r));
        d.line_to((sx + r, sy));
        d.line_to((sx, sy + r));
        d.line_to((sx - r, sy));
        d.close_path();
        let fill = if *kf_frame == frame_index {
            Color::from_rgb8(255, 210, 100)
        } else {
            Color::from_rgb8(34, 110, 150)
        };
        scene.fill(Fill::NonZero, Affine::IDENTITY, fill, None, &d);
        scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, Color::from_rgb8(170, 240, 255), None, &d);
    }

    let cur = track.evaluate(frame_index);
    let (cx, cy) = to_screen([cur[0], cur[1]]);
    if (x..=x + width).contains(&cx) && (y..=y + height).contains(&cy) {
        scene.stroke(
            &Stroke::new(1.6),
            Affine::IDENTITY,
            Color::from_rgba8(255, 210, 100, 220),
            None,
            &Circle::new((cx, cy), 6.5),
        );
    }
}

/// Pre-click affordance: highlights the topmost layer under the pointer (when
/// different from the selected layer) with corner brackets and a cached name
/// chip. Shares `hit_test_layer_at_point` with click selection so what you see
/// is exactly what a click would grab.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_viewport_hover_layer_outline(
    app: &KagariStudio,
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) {
    if app.clean_feed_enabled
        || app.selected_tool != "Selection"
        || app.viewport_text_editing
        || app.viewport_drag.is_some()
        || app.viewport_scale_drag.is_some()
        || app.viewport_rotation_drag.is_some()
        || app.motion_sketch_recording
        || app.viewport_wipe_enabled
    {
        return;
    }
    let Some([hx, hy]) = app.viewport_hover_pos else {
        return;
    };
    let Some((map_left, map_top, scale_x, scale_y)) = app.viewport_mapping else {
        return;
    };
    if scale_x <= 0.01 || scale_y <= 0.01 {
        return;
    }
    let comp_point = [(hx - map_left) / scale_x, (hy - map_top) / scale_y];
    let comp = app.project_model.active_composition();
    if comp_point[0] < 0.0
        || comp_point[1] < 0.0
        || comp_point[0] > f64::from(comp.width)
        || comp_point[1] > f64::from(comp.height)
    {
        return;
    }
    let Some((id, _, _)) = app.hit_test_layer_at_point(comp_point) else {
        return;
    };
    if app.selected_layer_id.as_deref() == Some(id.as_str()) {
        return;
    }
    let Some(layer) = comp.layers.iter().find(|l| l.id == id) else {
        return;
    };
    let gizmo = compute_layer_screen_gizmo(
        comp,
        layer,
        app.current_frame,
        (x + map_left, y + map_top, scale_x, scale_y),
    );
    let corners = gizmo.corners;
    if corners.iter().all(|(cx, _)| *cx < x) || corners.iter().all(|(cx, _)| *cx > x + width) {
        return;
    }
    let col = if layer.locked {
        Color::from_rgba8(245, 168, 92, 210)
    } else {
        Color::from_rgba8(120, 235, 210, 215)
    };
    let line_stroke = Stroke::new(1.2);
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        scene.stroke(&line_stroke, Affine::IDENTITY, Color::from_rgba8(120, 235, 210, 95), None, &Line::new(a, b));
    }
    // Bold L-shaped corner brackets for a crisp focus-box feel.
    let tick = 11.0;
    for (idx, &(cx, cy)) in corners.iter().enumerate() {
        let prev = corners[(idx + 3) % 4];
        let next = corners[(idx + 1) % 4];
        let unit = |p0: (f64, f64), p1: (f64, f64)| -> (f64, f64) {
            let dx = p1.0 - p0.0;
            let dy = p1.1 - p0.1;
            let len = dx.hypot(dy).max(1e-3);
            (dx / len, dy / len)
        };
        let (ux1, uy1) = unit((cx, cy), (next.0, next.1));
        let (ux2, uy2) = unit((cx, cy), (prev.0, prev.1));
        let br = Stroke::new(2.0);
        scene.stroke(&br, Affine::IDENTITY, col, None, &Line::new((cx, cy), (cx + ux1 * tick, cy + uy1 * tick)));
        scene.stroke(&br, Affine::IDENTITY, col, None, &Line::new((cx, cy), (cx + ux2 * tick, cy + uy2 * tick)));
    }

    // Cached name chip near the top-left corner (lock badge for locked layers).
    let label = if layer.locked { format!("🔒 {}", layer.name) } else { layer.name.clone() };
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<(String, u32), Scene>>> = OnceLock::new();
    let key = (label.clone(), bounds.scale_factor.to_bits());
    let mut cache = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new())).lock().unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 64 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(&mut scratch, bounds, &label, 0.0, 0.0, 9.5, Color::from_rgb8(206, 248, 236), None);
        cache.insert(key.clone(), scratch);
    }
    let pill_w = pill_width_for_label(&label, 56.0, 240.0);
    let pill_h = 15.0;
    let left_min = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
    let top_min = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
    let px = (left_min - 1.0).clamp(x + 2.0, (x + width - pill_w - 2.0).max(x + 2.0));
    let py = (top_min - pill_h - 5.0).clamp(y + 2.0, (y + height - pill_h - 2.0).max(y + 2.0));
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(14, 28, 26, 236), None, &rect);
    scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, col, None, &rect);
    scene.append(cache.get(&key).unwrap(), Some(Affine::translate((px + 6.0, py + 2.5))));
}

/// Cached plain caption for `kagari.live_work_area_label`, matching AmeUI
/// `Caption` color/size without a background pill.
fn draw_cached_work_area_label(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    label: &str,
) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key { label: String, scale: u32 }
    static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
    let key = Key { label: label.to_owned(), scale: bounds.scale_factor.to_bits() };
    let mut cache = CACHE.get_or_init(|| Mutex::new(HashMap::with_capacity(32))).lock().unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 64 { cache.clear(); }
        let mut scratch = Scene::new();
        context.draw_text(&mut scratch, bounds, &label, 0.0, 0.0, 12.0, Color::from_rgb8(208, 214, 224), None);
        cache.insert(key.clone(), scratch);
    }
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((x, y + (height - 16.2).max(0.0) * 0.5))));
    }
}
