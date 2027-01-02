use super::*;

pub(super) fn draw_timeline_vu_meter_hud(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    live_audio_peaks: (f32, f32),
) {
    if width < 260.0 {
        return;
    }
    let hud_w = 78.0;
    let hud_h = 14.0;
    let hud_x = x + width - hud_w - 8.0;
    let hud_y = y + 4.0;
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(14, 16, 20, 225),
        None,
        &RoundedRect::new(hud_x, hud_y, hud_x + hud_w, hud_y + hud_h, 3.0),
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(64, 72, 86, 180),
        None,
        &RoundedRect::new(hud_x, hud_y, hud_x + hud_w, hud_y + hud_h, 3.0),
    );
    let inner_x = hud_x + 4.0;
    let inner_w = hud_w - 8.0;
    for (idx, peak) in [live_audio_peaks.0, live_audio_peaks.1]
        .into_iter()
        .enumerate()
    {
        let bar_y = hud_y + 3.0 + idx as f64 * 5.0;
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(28, 32, 39),
            None,
            &Rect::new(inner_x, bar_y, inner_x + inner_w, bar_y + 3.0),
        );
        let db = if peak > 1e-5 {
            20.0 * peak.log10()
        } else {
            -60.0
        };
        let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0) as f64;
        if norm > 0.01 {
            let color = if db >= -1.0 {
                Color::from_rgb8(239, 68, 68)
            } else if db >= -6.0 {
                Color::from_rgb8(245, 158, 11)
            } else {
                Color::from_rgb8(34, 197, 94)
            };
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                color,
                None,
                &Rect::new(inner_x, bar_y, inner_x + inner_w * norm, bar_y + 3.0),
            );
        }
    }
}

pub(super) fn build_keyframe_glyph(
    x: f64,
    y: f64,
    r: f64,
    shape: TimelineKeyframeShape,
) -> BezPath {
    let mut glyph = BezPath::new();
    match shape {
        TimelineKeyframeShape::Linear => {
            glyph.move_to((x, y - r));
            glyph.line_to((x + r, y));
            glyph.line_to((x, y + r));
            glyph.line_to((x - r, y));
            glyph.close_path();
        }
        TimelineKeyframeShape::Bezier => {
            glyph.move_to((x - r * 0.85, y - r));
            glyph.line_to((x + r * 0.85, y - r));
            glyph.line_to((x + r * 0.3, y));
            glyph.line_to((x + r * 0.85, y + r));
            glyph.line_to((x - r * 0.85, y + r));
            glyph.line_to((x - r * 0.3, y));
            glyph.close_path();
        }
        TimelineKeyframeShape::Hold => {
            glyph.move_to((x - r * 0.8, y - r * 0.8));
            glyph.line_to((x + r * 0.8, y - r * 0.8));
            glyph.line_to((x + r * 0.8, y + r * 0.8));
            glyph.line_to((x - r * 0.8, y + r * 0.8));
            glyph.close_path();
        }
    }
    glyph
}

pub(super) fn draw_timeline_row_backdrop(
    scene: &mut Scene,
    selected: bool,
    odd: bool,
    x: f64,
    row_y: f64,
    row_height: f64,
    width: f64,
    visible_bottom: f64,
) {
    let bottom = (row_y + row_height - 0.5).min(visible_bottom);
    if bottom <= row_y + 0.5 {
        return;
    }
    let color = if selected {
        Color::from_rgba8(242, 139, 60, 17)
    } else if odd {
        Color::from_rgba8(255, 255, 255, 4)
    } else {
        return;
    };
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        color,
        None,
        &Rect::new(x, row_y + 0.5, x + width, bottom),
    );
}

pub(super) fn draw_timeline_bar_bevel(
    scene: &mut Scene,
    x0: f64,
    x1: f64,
    row_y: f64,
    track_height: f64,
    visible_bottom: f64,
    selected: bool,
) {
    if x1 - x0 > 8.0 {
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(255, 255, 255, if selected { 36 } else { 20 }),
            None,
            &Rect::new(x0 + 2.0, row_y + 3.6, x1 - 2.0, (row_y + 7.8).min(row_y + track_height - 4.0)),
        );
    }
    let by = (row_y + track_height - 3.4).min(visible_bottom);
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(0, 0, 0, 78),
        None,
        &Line::new((x0 + 2.5, by), (x1 - 2.5, by)),
    );
}

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RulerCacheKey {
    x: u64,
    y: u64,
    width: u64,
    duration_frames: u32,
    fps: u32,
    timeline_start: u64,
    visible_frames: u64,
    playback_range: Option<(u32, u32)>,
    hide: [bool; 2],
    scale: u32,
}

/// Cache the static ruler ticks + timecode labels as a Vello sub-scene.
/// During scrub/drag the zoom window is constant, so this eliminates every
/// uncached Parley/swash rasterization and texture upload on the hot path.
pub(crate) fn draw_cached_timeline_ruler(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    fps: u32,
    playback_range: Option<(u32, u32)>,
    playhead_frame: u32,
) {
    let boxes = playback_range_chip_boxes(x, width, playback_range, timeline_start, visible_frames, fps);
    let ppf = width / visible_frames.max(1.0);
    let p = x + (f64::from(playhead_frame.min(duration_frames.max(1))) - timeline_start) * ppf;
    let (bl, br) = if p + 84.0 <= x + width { (p + 6.0, p + 82.0) } else { ((p - 82.0).max(x + 2.0), p - 6.0) };
    let hide = [boxes[0].2 && boxes[0].0 < br && boxes[0].0 + boxes[0].1 > bl, boxes[1].2 && boxes[1].0 < br && boxes[1].0 + boxes[1].1 > bl];
    let key = RulerCacheKey {
        x: x.to_bits(),
        y: y.to_bits(),
        width: width.to_bits(),
        duration_frames,
        fps,
        timeline_start: timeline_start.to_bits(),
        visible_frames: visible_frames.to_bits(),
        playback_range,
        hide,
        scale: bounds.scale_factor.to_bits(),
    };
    static CACHE: OnceLock<Mutex<HashMap<RulerCacheKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(12)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 12 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        draw_timeline_ruler_labels(
            &mut scratch,
            context,
            bounds,
            x,
            y,
            width,
            duration_frames,
            timeline_start,
            visible_frames,
            fps,
        );
        draw_playback_range_labels(
            &mut scratch,
            context,
            bounds,
            x,
            y,
            width,
            playback_range,
            timeline_start,
            visible_frames,
            fps,
            hide,
        );
        cache.insert(key, scratch);
    }
    scene.append(cache.get(&key).unwrap(), None);
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BadgeTextKey {
    frame: u32,
    fps: u32,
    scale: u32,
    on_key: bool,
}

/// Draw the playhead timecode badge with its glyph raster cached per frame/fps,
/// so idle frames and repeat visits to the same frame avoid draw_text entirely.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_cached_playhead_timecode_badge(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    frame: u32,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    fps: u32,
    on_key: bool,
) {
    let visible_frames = visible_frames.max(1.0);
    let playhead_x = x + width * (f64::from(frame.min(duration_frames.max(1))) - timeline_start)
        / visible_frames;
    if playhead_x < x || playhead_x > x + width || width < 140.0 {
        return;
    }
    let badge_w = if on_key { 76.0 } else { 64.0 };
    let badge_h = 15.0;
    let bx = if playhead_x + badge_w + 8.0 <= x + width {
        playhead_x + 6.0
    } else {
        (playhead_x - badge_w - 6.0).max(x + 2.0)
    };
    let by = y + 3.0;
    let rect = RoundedRect::new(bx, by, bx + badge_w, by + badge_h, 3.0);
    let badge_bg = if on_key {
        Color::from_rgba8(52, 38, 12, 238)
    } else {
        Color::from_rgba8(28, 18, 12, 230)
    };
    let badge_border = if on_key {
        Color::from_rgb8(255, 215, 140)
    } else {
        Color::from_rgb8(245, 140, 75)
    };
    scene.fill(Fill::NonZero, Affine::IDENTITY, badge_bg, None, &rect);
    scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, badge_border, None, &rect);
    let key = BadgeTextKey {
        frame,
        fps: fps.max(1),
        scale: bounds.scale_factor.to_bits(),
        on_key,
    };
    static CACHE: OnceLock<Mutex<HashMap<BadgeTextKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(96)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 96 {
            cache.clear();
        }
        let tc = format_timecode(frame, fps.max(1));
        let label = if on_key { format!("◆ {tc}") } else { tc };
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            9.5,
            Color::from_rgb8(255, 224, 186),
            None,
        );
        cache.insert(key, scratch);
    }
    scene.append(
        cache.get(&key).unwrap(),
        Some(Affine::translate((bx + 4.0, by + 1.5))),
    );
}

/// Cache key for cached timeline bar label glyphs. Everything that affects
/// layer strip geometry or the label string is included; `current_frame` is
/// deliberately absent so scrubbing always hits the cache.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct BarLabelKey {
    x: u64,
    y: u64,
    width: u64,
    height: u64,
    duration_frames: u32,
    timeline_start: u64,
    visible_frames: u64,
    vertical_scroll: u64,
    scale: u32,
    selected_layer_id: Option<String>,
    prop_filter: TimelinePropFilter,
    expanded: Vec<String>,
    layers: Vec<(String, String, String, u32, u32, bool, bool, usize, usize, bool)>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn bar_label_key(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    scale: f32,
    selected_layer_id: Option<&str>,
    prop_filter: TimelinePropFilter,
    expanded: &std::collections::HashSet<String>,
    layers: &[kagari_vfx::core::timeline::Layer],
) -> BarLabelKey {
    let mut expanded_list: Vec<String> = expanded.iter().cloned().collect();
    expanded_list.sort();
    let layer_sig = layers
        .iter()
        .map(|l| {
            (
                l.id.clone(),
                l.name.clone(),
                format!("{:?}", l.label),
                l.in_frame,
                l.out_frame,
                l.visible,
                l.solo,
                l.effects.len(),
                l.masks.len(),
                l.is_3d,
            )
        })
        .collect();
    BarLabelKey {
        x: x.to_bits(),
        y: y.to_bits(),
        width: width.to_bits(),
        height: height.to_bits(),
        duration_frames,
        timeline_start: timeline_start.to_bits(),
        visible_frames: visible_frames.to_bits(),
        vertical_scroll: vertical_scroll.to_bits(),
        scale: scale.to_bits(),
        selected_layer_id: selected_layer_id.map(str::to_owned),
        prop_filter,
        expanded: expanded_list,
        layers: layer_sig,
    }
}

/// Draw one layer's name inside its timeline strip, elided to the strip width.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_bar_label(
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    labels: &mut Scene,
    name: &str,
    has_effects: bool,
    has_masks: bool,
    is_3d: bool,
    clip_start_x: f64,
    clip_end_x: f64,
    row_y: f64,
    bar_rgb: (u8, u8, u8), soloed: bool,
) {
    if soloed { crate::ame_studio_timeline_solo_visuals::draw_solo_clip_badge(labels, context, bounds, clip_start_x, clip_end_x, row_y, TIMELINE_LAYER_ROW_HEIGHT); }
    let mut tx = clip_start_x + 8.0 + if soloed { 16.0 } else { 0.0 }; if clip_end_x - tx > 24.0 {
        if has_effects { tx += 7.0; }
        if has_masks { tx += 7.0; }
        if is_3d { tx += 7.0; }
    }
    let max_w = (clip_end_x - tx - 6.0).max(0.0) as f32;
    if max_w > 16.0 {
        let luma = 0.2126 * f64::from(bar_rgb.0)
            + 0.7152 * f64::from(bar_rgb.1)
            + 0.0722 * f64::from(bar_rgb.2);
        let ink = if luma > 92.0 {
            Color::from_rgb8(18, 24, 34)
        } else {
            Color::from_rgb8(238, 244, 252)
        };
        context.draw_text_clipped(
            labels,
            bounds,
            name,
            tx,
            row_y + 4.5,
            10.0,
            ink,
            None,
            Some(max_w),
            true,
        );
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ScrubTimecodeKey {
    text: String,
    scale: u32,
}

/// Cover the toolbar timecode field while the playhead is being scrubbed.
/// Scrub moves no longer write leaf bindings (each write rebuilds the whole
/// .ame view tree), so this canvas paints the live timecode from app state
/// over the stale field, reusing cached glyphs per timecode string.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_cached_scrub_timecode(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    text: &str,
) {
    let outer = RoundedRect::new(x, y, x + width, y + height, 7.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(36, 49, 71),
        None,
        &outer,
    );
    let inner = RoundedRect::new(
        x + 1.0,
        y + 1.0,
        x + width - 1.0,
        y + height - 1.0,
        6.0,
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(9, 13, 21),
        None,
        &inner,
    );
    let key = ScrubTimecodeKey {
        text: text.to_owned(),
        scale: bounds.scale_factor.to_bits(),
    };
    static CACHE: OnceLock<Mutex<HashMap<ScrubTimecodeKey, Scene>>> = OnceLock::new();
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
            text,
            0.0,
            0.0,
            14.0,
            Color::from_rgb8(242, 245, 250),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let line_height = 14.0 * 1.35;
    scene.append(
        cache.get(&key).unwrap(),
        Some(Affine::translate((x + 12.0, y + (height - line_height) * 0.5))),
    );
}

/// Accent-coloured live timecode (transport bar readout) while scrubbing.
/// Transparent background: the widget it replaces draws its own card.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_cached_scrub_timecode_accent(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    text: &str,
) {
    let _ = width;
    let key = ScrubTimecodeKey {
        text: text.to_owned(),
        scale: bounds.scale_factor.to_bits(),
    };
    static CACHE: OnceLock<Mutex<HashMap<ScrubTimecodeKey, Scene>>> = OnceLock::new();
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
            text,
            0.0,
            0.0,
            12.0,
            Color::from_rgb8(242, 139, 60),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let line_height = 12.0 * 1.35;
    scene.append(
        cache.get(&key).unwrap(),
        Some(Affine::translate((x, y + (height - line_height) * 0.5))),
    );
}

/// Dispatch the boxed (toolbar field) or accent (transport readout) scrub
/// timecode canvas from the canvas id suffix.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_scrub_timecode_canvas(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    text: &str,
    accent: bool,
) {
    if accent {
        draw_cached_scrub_timecode_accent(scene, context, bounds, x, y, width, height, text);
    } else {
        draw_cached_scrub_timecode(scene, context, bounds, x, y, width, height, text);
    }
}

/// Cache key for the hover-frame timecode/delta pill glyphs.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct HoverPillKey {
    frame: u32,
    delta: i32,
    fps: u32,
    scale: u32,
    compact: bool,
}

/// Draw cached pill glyphs so hover/snap feedback never pays `draw_text` per move.
fn append_cached_hover_pill_text(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    key: HoverPillKey,
    label: &str,
    x: f64,
    y: f64,
    accent: Color,
) {
    static CACHE: OnceLock<Mutex<HashMap<HoverPillKey, Scene>>> = OnceLock::new();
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
            label,
            0.0,
            0.0,
            9.5,
            accent,
            None,
        );
        cache.insert(key, scratch);
    }
    scene.append(cache.get(&key).unwrap(), Some(Affine::translate((x, y))));
}

impl KagariStudio {
    /// Subtle live-instrument feedback on the timeline: a hover hairline with
    /// timecode + playhead delta, and a glowing SNAP badge when a magnetic guide
    /// locks on. Both glyphs are cached, so dragging/hovering stays cheap.
    pub(crate) fn draw_timeline_hover_feedback(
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
        display_rows: &[TimelineDisplayRow],
        layers: &[kagari_vfx::core::timeline::Layer],
        vertical_scroll: f64, duration_frames: u32,
    ) {
        if self.clean_feed_enabled || width < 160.0 || height < 44.0 {
            return;
        }
        let visible_frames = visible_frames.max(1.0);
        let fps = self.project_fps.max(1);
        let frame_to_x = |frame: u32| {
            x + width * (f64::from(frame) - timeline_start) / visible_frames
        };
        if let Some(snap_frame) = self.timeline_snap_frame {
            let sx = frame_to_x(snap_frame);
            if sx >= x && sx <= x + width {
                let pill_w = 36.0;
                let pill_h = 13.0;
                let px = (sx - pill_w * 0.5).clamp(x + 2.0, x + width - pill_w - 2.0);
                let py = y + 2.0;
                let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(12, 40, 36, 235),
                    None,
                    &rect,
                );
                scene.stroke(
                    &Stroke::new(1.0),
                    Affine::IDENTITY,
                    Color::from_rgb8(100, 238, 208),
                    None,
                    &rect,
                );
                append_cached_hover_pill_text(
                    scene,
                    context,
                    bounds,
                    HoverPillKey {
                        frame: 0,
                        delta: 0,
                        fps: 0,
                        scale: bounds.scale_factor.to_bits(),
                        compact: true,
                    },
                    "SNAP",
                    px + 5.0,
                    py + 1.5,
                    Color::from_rgb8(140, 255, 226),
                );
            }
            return;
        }
        let Some([hx, hy]) = self.timeline_hover_pos else {
            return;
        };
        // Canvas pointer events are canvas-local; draw bounds are in canvas scene space.
        let (hx, hy) = (hx + x, hy + y);
        if !(x..=x + width).contains(&hx) || !(y..=y + height).contains(&hy) {
            return;
        }
        crate::ame_studio_timeline_key_hover::draw_timeline_key_hover_if_near(
            scene, context, bounds, display_rows, layers, x, y, width, height, hx, hy,
            vertical_scroll, timeline_start, visible_frames, duration_frames, self.project_fps,
        );
        let frame = (timeline_start + (hx - x) / width * visible_frames)
            .round()
            .max(0.0) as u32;
        let hx = frame_to_x(frame);
        if hx < x || hx > x + width {
            return;
        }
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(120, 200, 255, 70),
            None,
            &Line::new((hx, y + 20.0), (hx, y + height)),
        );
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(120, 200, 255),
            None,
            &Circle::new((hx, y + 20.0), 2.5),
        );
        let delta = frame as i64 - self.current_frame as i64;
        let compact = width < 320.0;
        let label = if compact {
            format!("F{frame}")
        } else if delta == 0 {
            format_timecode(frame, fps)
        } else {
            format!("{} {:+}", format_timecode(frame, fps), delta)
        };
        let pill_w = (label.len() as f64 * 6.2 + 10.0).clamp(38.0, 128.0);
        let pill_h = 14.0;
        let px = if hx + 8.0 + pill_w <= x + width {
            hx + 8.0
        } else {
            (hx - pill_w - 8.0).max(x + 2.0)
        };
        let py = y + 21.0;
        let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(16, 26, 38, 232),
            None,
            &rect,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(96, 200, 255, 180),
            None,
            &rect,
        );
        append_cached_hover_pill_text(
            scene,
            context,
            bounds,
            HoverPillKey {
                frame,
                delta: delta.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                fps,
                scale: bounds.scale_factor.to_bits(),
                compact,
            },
            &label,
            px + 5.0,
            py + 2.0,
            Color::from_rgb8(214, 236, 255),
        );
    }
}
