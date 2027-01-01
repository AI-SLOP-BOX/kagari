use super::*;

pub(crate) use kagari_vfx::core::nle_edit::{
    pack_layers_into_nle_tracks, NleTrackKind, NleTrackLane,
};

pub(crate) fn nle_track_row_height() -> f64 {
    28.0
}

pub(crate) fn hit_test_nle_track_clip(
    layers: &[kagari_vfx::core::timeline::Layer],
    lanes: &[NleTrackLane],
    content_y: f64,
    frame_at_x: f64,
) -> Option<usize> {
    if content_y < 0.0 {
        return None;
    }
    let lane_idx = (content_y / nle_track_row_height()).floor() as usize;
    let lane = lanes.get(lane_idx)?;
    let frame_round = frame_at_x.round().max(0.0) as u32;
    for &layer_idx in lane.clips.iter().rev() {
        if let Some(layer) = layers.get(layer_idx) {
            if frame_round >= layer.in_frame && frame_round <= layer.out_frame.max(layer.in_frame) {
                return Some(layer_idx);
            }
        }
    }
    lane.clips.first().copied()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_nle_tracks_canvas(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    selected_layer_id: Option<&str>,
    fps: u32,
    on_key: bool,
    work_area: Option<(u32, u32)>,
    cached_frames: &[u32],
) {
    let canvas_rect = Rect::new(x, y, x + width, y + height);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(11, 12, 14),
        None,
        &canvas_rect,
    );
    let tracks_top = y + 22.0;
    let ruler_rect = Rect::new(x, y, x + width, tracks_top);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(19, 21, 25),
        None,
        &ruler_rect,
    );

    let visible_frames = visible_frames.max(1.0);
    let px_per_frame = width / visible_frames;
    let (minor_step, major_step) = adaptive_timeline_steps(width, visible_frames, fps);
    let start_tick = ((timeline_start.max(0.0).floor() as u32) / minor_step) * minor_step;
    let end_tick = ((timeline_start + visible_frames).ceil().max(0.0) as u32)
        .min(duration_frames.saturating_add(minor_step));
    let grid = Stroke::new(1.0);
    let mut tick = start_tick;
    while tick <= end_tick {
        let tick_x = x + (f64::from(tick) - timeline_start) * px_per_frame;
        if tick_x >= x - 0.5 && tick_x <= x + width + 0.5 {
            let is_major = tick.is_multiple_of(major_step);
            if is_major {
                scene.stroke(
                    &grid,
                    Affine::IDENTITY,
                    Color::from_rgb8(34, 38, 46),
                    None,
                    &Line::new((tick_x, y), (tick_x, y + height)),
                );
            }
            let tick_top = if is_major { y + 10.0 } else { y + 15.0 };
            scene.stroke(
                &grid,
                Affine::IDENTITY,
                Color::from_rgb8(72, 80, 96),
                None,
                &Line::new((tick_x, tick_top), (tick_x, tracks_top)),
            );
        }
        tick = tick.saturating_add(minor_step);
    }
    draw_cached_timeline_ruler(
        scene,
        context,
        bounds,
        x,
        y,
        width,
        duration_frames,
        timeline_start,
        visible_frames,
        fps,
        work_area,
        frame,
    );

    let lanes = pack_layers_into_nle_tracks(layers);
    let row_h = nle_track_row_height();
    let visible_bottom = y + height;
    let has_solo = crate::ame_studio_timeline_solo_visuals::any_layer_soloed(layers);

    for (lane_idx, lane) in lanes.iter().enumerate() {
        let row_y = tracks_top + (lane_idx as f64) * row_h - vertical_scroll;
        if row_y + row_h < tracks_top || row_y > visible_bottom {
            continue;
        }
        let row_bg = if lane_idx % 2 == 0 {
            Color::from_rgb8(15, 17, 21)
        } else {
            Color::from_rgb8(18, 20, 25)
        };
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            row_bg,
            None,
            &Rect::new(x, row_y, x + width, row_y + row_h),
        );
        scene.stroke(
            &Stroke::new(0.8),
            Affine::IDENTITY,
            Color::from_rgb8(30, 34, 42),
            None,
            &Line::new((x, row_y + row_h), (x + width, row_y + row_h)),
        );

        let badge_color = match lane.kind {
            NleTrackKind::Video => Color::from_rgb8(42, 74, 128),
            NleTrackKind::Audio => Color::from_rgb8(36, 98, 76),
            NleTrackKind::Overlay => Color::from_rgb8(102, 68, 128),
            NleTrackKind::Scene3D => Color::from_rgb8(122, 82, 38),
        };
        let badge_rect = RoundedRect::new(x + 4.0, row_y + 4.0, x + 36.0, row_y + row_h - 4.0, 4.0);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            badge_color,
            None,
            &badge_rect,
        );
        context.draw_text(
            scene,
            bounds,
            &lane.label,
            x + 9.0,
            row_y + 6.0,
            10.5,
            Color::from_rgb8(236, 242, 250),
            None,
        );

        for &layer_idx in &lane.clips {
            let Some(layer) = layers.get(layer_idx) else {
                continue;
            };
            let start_f = f64::from(layer.in_frame);
            let end_f = f64::from(layer.out_frame.max(layer.in_frame).saturating_add(1));
            let clip_x0 = (x + width * (start_f - timeline_start) / visible_frames).max(x + 40.0);
            let clip_x1 = (x + width * (end_f - timeline_start) / visible_frames).min(x + width);
            if clip_x1 <= clip_x0 {
                continue;
            }
            let is_selected = selected_layer_id == Some(layer.id.as_str());
            let fill_rgb = match lane.kind {
                NleTrackKind::Video => (54, 102, 182),
                NleTrackKind::Audio => (44, 134, 96),
                NleTrackKind::Overlay => (126, 82, 168),
                NleTrackKind::Scene3D => (168, 108, 48),
            };
            let fill_rgb = if has_solo && !layer.solo {
                crate::ame_studio_timeline_solo_visuals::solo_dim_rgb(fill_rgb)
            } else {
                fill_rgb
            };
            let fill = Color::from_rgb8(fill_rgb.0, fill_rgb.1, fill_rgb.2);
            let clip_rect = RoundedRect::new(
                clip_x0 + 1.0,
                row_y + 3.0,
                (clip_x1 - 1.0).max(clip_x0 + 5.0),
                row_y + row_h - 3.0,
                4.0,
            );
            scene.fill(Fill::NonZero, Affine::IDENTITY, fill, None, &clip_rect);
            if let kagari_vfx::core::property::Animatable::Animated(ref kfs) =
                layer.transform.opacity
            {
                let ramp_col = Color::from_rgba8(245, 250, 255, 130);
                if kfs.first().is_some_and(|k| k.value < 20.0)
                    && kfs.len() >= 2
                    && (clip_x1 - clip_x0) > 24.0
                {
                    let rx = (clip_x0 + 18.0).min(clip_x1 - 4.0);
                    scene.stroke(
                        &Stroke::new(1.3),
                        Affine::IDENTITY,
                        ramp_col,
                        None,
                        &Line::new((clip_x0 + 2.0, row_y + row_h - 4.0), (rx, row_y + 4.0)),
                    );
                }
                if kfs.last().is_some_and(|k| k.value < 20.0)
                    && kfs.len() >= 2
                    && (clip_x1 - clip_x0) > 24.0
                {
                    let lx = (clip_x1 - 18.0).max(clip_x0 + 4.0);
                    scene.stroke(
                        &Stroke::new(1.3),
                        Affine::IDENTITY,
                        ramp_col,
                        None,
                        &Line::new((lx, row_y + 4.0), (clip_x1 - 2.0, row_y + row_h - 4.0)),
                    );
                }
            }
            if layer.solo {
                crate::ame_studio_timeline_solo_visuals::stroke_solo_clip(scene, &clip_rect);
                crate::ame_studio_timeline_solo_visuals::draw_solo_clip_badge(
                    scene, context, bounds, clip_x0, clip_x1, row_y, row_h,
                );
            }
            if is_selected {
                scene.stroke(
                    &Stroke::new(1.8),
                    Affine::IDENTITY,
                    Color::from_rgb8(130, 212, 255),
                    None,
                    &clip_rect,
                );
            }
            let clip_w = clip_x1 - clip_x0;
            if is_selected && clip_w > 16.0 {
                let handle_col = Color::from_rgba8(220, 240, 255, 220);
                for hx in [clip_x0 + 3.0, clip_x1 - 5.5] {
                    let handle =
                        RoundedRect::new(hx, row_y + 6.0, hx + 2.5, row_y + row_h - 6.0, 1.0);
                    scene.fill(Fill::NonZero, Affine::IDENTITY, handle_col, None, &handle);
                }
            }
            let title_x = clip_x0 + if layer.solo { 22.0 } else { 5.0 };
            if clip_x1 - title_x > 10.0 {
                let max_chars = ((clip_x1 - title_x - 5.0) / 7.0).floor().max(1.0) as usize;
                let title: String = layer.name.chars().take(max_chars).collect();
                context.draw_text(
                    scene,
                    bounds,
                    &title,
                    title_x,
                    row_y + 6.0,
                    10.5,
                    Color::from_rgb8(245, 247, 250),
                    None,
                );
            }
        }
    }

    // Work area parity with the standard timeline: dim outside playback range,
    // tint inside, draw span bar, edge handles, and the RAM cache strip.
    if let Some((start_frame, end_frame)) = work_area {
        let px_per_frame = width / visible_frames;
        let start_x = x + (f64::from(start_frame) - timeline_start) * px_per_frame;
        let end_x =
            x + (f64::from(end_frame.saturating_add(1)) - timeline_start) * px_per_frame;
        let left = start_x.max(x);
        let right = end_x.min(x + width);
        if left > x {
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(6, 8, 12, 84),
                None,
                &Rect::new(x, y, left.min(x + width), y + height),
            );
        }
        if right < x + width {
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(6, 8, 12, 84),
                None,
                &Rect::new(right.max(x), y, x + width, y + height),
            );
        }
        if right > left {
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(245, 140, 75, 20),
                None,
                &Rect::new(left, y, right, y + height),
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(245, 140, 75, 220),
                None,
                &Rect::new(left, y, right, y + 3.0),
            );
        }
        for edge_x in [start_x, end_x] {
            if (x..=x + width).contains(&edge_x) {
                scene.stroke(
                    &Stroke::new(1.5),
                    Affine::IDENTITY,
                    Color::from_rgba8(245, 140, 75, 210),
                    None,
                    &Line::new((edge_x, y), (edge_x, y + height)),
                );
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(245, 140, 75),
                    None,
                    &Rect::new(edge_x - 4.0, y + 1.0, edge_x + 4.0, y + 10.0),
                );
            }
        }
    }
    draw_timeline_ram_cache_bar(
        scene,
        x,
        y,
        width,
        duration_frames,
        timeline_start,
        visible_frames,
        cached_frames,
    );

    let clamped_frame = frame.min(duration_frames.saturating_sub(1));
    let playhead_x = x + width * (f64::from(clamped_frame) - timeline_start) / visible_frames;
    if playhead_x >= x && playhead_x <= x + width {
        let playhead_col = Color::from_rgb8(245, 140, 75);
        scene.stroke(
            &Stroke::new(2.0),
            Affine::IDENTITY,
            playhead_col,
            None,
            &Line::new((playhead_x, y), (playhead_x, y + height)),
        );
        let mut cap = BezPath::new();
        cap.move_to((playhead_x - 5.5, y));
        cap.line_to((playhead_x + 5.5, y));
        cap.line_to((playhead_x + 5.5, y + 4.5));
        cap.line_to((playhead_x, y + 10.0));
        cap.line_to((playhead_x - 5.5, y + 4.5));
        cap.close_path();
        scene.fill(Fill::NonZero, Affine::IDENTITY, playhead_col, None, &cap);
    }
    draw_cached_playhead_timecode_badge(
        scene,
        context,
        bounds,
        x,
        y,
        width,
        frame,
        duration_frames,
        timeline_start,
        visible_frames,
        fps,
        on_key,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_clip_drag_hud(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    in_frame: u32,
    out_frame: u32,
    fps: u32,
) {
    let span = out_frame.saturating_sub(in_frame).saturating_add(1);
    let label = format!(
        "In {}  ·  Out {}  ({}F)",
        format_timecode(in_frame, fps.max(1)),
        format_timecode(out_frame, fps.max(1)),
        span
    );
    let hud_w = (label.chars().count() as f64 * 6.2 + 16.0).max(160.0);
    let rect = RoundedRect::new(x + 8.0, y + 26.0, x + 8.0 + hud_w, y + 46.0, 4.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(14, 17, 24, 228),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgb8(245, 140, 75),
        None,
        &rect,
    );
    context.draw_text(
        scene,
        bounds,
        &label,
        x + 16.0,
        y + 30.0,
        10.0,
        Color::from_rgb8(255, 228, 196),
        None,
    );
}

/// Live HUD pill while dragging a work-area handle: shows the range and span
/// so editors can read the trimmed duration without leaving the timeline.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_work_area_drag_hud(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    start_frame: u32,
    end_frame: u32,
    fps: u32,
) {
    let span = end_frame.saturating_sub(start_frame).saturating_add(1);
    let seconds = f64::from(span) / f64::from(fps.max(1));
    let label = format!(
        "Work Area  {} – {}  ({}F · {:.2}s)",
        format_timecode(start_frame, fps.max(1)),
        format_timecode(end_frame, fps.max(1)),
        span,
        seconds
    );
    let hud_w = (label.chars().count() as f64 * 6.0 + 18.0).clamp(170.0, 430.0);
    let rect = RoundedRect::new(x + 8.0, y + 26.0, x + 8.0 + hud_w, y + 46.0, 4.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(12, 18, 28, 232),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgb8(96, 170, 255),
        None,
        &rect,
    );
    context.draw_text(
        scene,
        bounds,
        &label,
        x + 16.0,
        y + 30.0,
        10.0,
        Color::from_rgb8(214, 232, 255),
        None,
    );
}

/// Approximate pixel width for a compact 9.5px pill label (CJK = full width).
pub(crate) fn pill_width_for_label(label: &str, min_w: f64, max_w: f64) -> f64 {
    let w = label
        .chars()
        .map(|c| if u32::from(c) >= 0x2E80 { 9.6 } else { 5.4 })
        .sum::<f64>()
        + 12.0;
    w.clamp(min_w, max_w)
}


/// Hover highlight + cached clip info pill for NLE clips. Editors can read a
/// clip's name / In–Out / duration before committing to a grab, with zero
/// per-move bindings and cached glyphs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_nle_clip_hover(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    hover_pos: Option<[f64; 2]>,
    clean_feed: bool,
) {
    if clean_feed || width < 120.0 || height < 50.0 {
        return;
    }
    let Some([hx, hy]) = hover_pos else {
        return;
    };
    // Canvas pointer events are canvas-local; draw bounds are scene coordinates.
    let tracks_top = 22.0;
    if !(40.0..=width).contains(&hx) || !(tracks_top..=height).contains(&hy) {
        return;
    }
    let visible_frames = visible_frames.max(1.0);
    let frame_at_x = timeline_start + (hx / width) * visible_frames;
    let content_y = hy - tracks_top + vertical_scroll;
    let lanes = pack_layers_into_nle_tracks(layers);
    let Some(layer_idx) = hit_test_nle_track_clip(layers, &lanes, content_y, frame_at_x) else {
        return;
    };
    let Some(layer) = layers.get(layer_idx) else {
        return;
    };
    let Some(lane_idx) = lanes.iter().position(|lane| lane.clips.contains(&layer_idx)) else {
        return;
    };
    let row_y = y + tracks_top + (lane_idx as f64) * nle_track_row_height() - vertical_scroll;
    let start_f = f64::from(layer.in_frame);
    let end_f = f64::from(layer.out_frame.max(layer.in_frame).saturating_add(1));
    let clip_x0 = (x + width * (start_f - timeline_start) / visible_frames).max(x + 40.0);
    let clip_x1 = (x + width * (end_f - timeline_start) / visible_frames).min(x + width);
    if clip_x1 <= clip_x0 {
        return;
    }
    // Match click trim hit tolerance (8px at clip edges) so hover previews the
    // exact operation a drag would perform: Trim Start / Trim End / Move.
    let edge_tol = 8.0;
    let scene_hx = hx + x;
    let trim_edge: Option<bool> = if layer.locked {
        None
    } else if (scene_hx - (clip_x0 + 1.0)).abs() <= edge_tol {
        Some(true)
    } else if (scene_hx - (clip_x1 - 1.0)).abs() <= edge_tol {
        Some(false)
    } else {
        None
    };
    let clip_rect = RoundedRect::new(
        clip_x0 + 1.0,
        row_y + 3.0,
        (clip_x1 - 1.0).max(clip_x0 + 5.0),
        row_y + nle_track_row_height() - 3.0,
        4.0,
    );
    scene.stroke(
        &Stroke::new(1.4),
        Affine::IDENTITY,
        Color::from_rgba8(224, 240, 255, 190),
        None,
        &clip_rect,
    );
    if let Some(is_start) = trim_edge {
        let tx = if is_start { clip_x0 + 1.0 } else { (clip_x1 - 4.0).max(clip_x0 + 1.0) };
        let bar = RoundedRect::new(tx, row_y + 3.0, tx + 3.0, row_y + nle_track_row_height() - 3.0, 1.5);
        scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(255, 206, 96), None, &bar);
    }

    let duration = layer.out_frame.saturating_sub(layer.in_frame).saturating_add(1);
    let tag = match trim_edge {
        Some(true) => "TRIM IN: ",
        Some(false) => "TRIM OUT: ",
        None => "",
    };
    let label = format!("{}{} · {}–{} · {}f", tag, layer.name, layer.in_frame, layer.out_frame, duration);
    let key = (label.clone(), bounds.scale_factor.to_bits());
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(String, u32), Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(64)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 64 {
            cache.clear();
        }
        let mut scratch = Scene::new();
    // Blend label tint toward white so colored labels stay readable on dark slate.
        let [r, g, b] = layer.label.to_rgb();
        let tint = if layer.label == kagari_vfx::core::timeline::LabelColor::None {
            Color::from_rgb8(214, 236, 255)
        } else {
            let mix = |v: f32| ((v.clamp(0.0, 1.0) * 0.55 + 0.45) * 255.0) as u8;
            Color::from_rgb8(mix(r), mix(g), mix(b))
        };
        let text_col = if trim_edge.is_some() {
            Color::from_rgb8(255, 224, 156)
        } else {
            tint
        };
        context.draw_text(&mut scratch, bounds, &label, 0.0, 0.0, 9.5, text_col, None);
        cache.insert(key.clone(), scratch);
    }
    let pill_w = pill_width_for_label(&label, 64.0, 260.0);
    let pill_h = 14.0;
    // Sit inside the hovered row's lower strip; near the edge when trimming,
    // otherwise follow the cursor horizontally. Stay below the ruler hover pill.
    let pill_center = match trim_edge {
        Some(true) => clip_x0 + 6.0 + pill_w * 0.5,
        Some(false) => clip_x1 - 6.0 - pill_w * 0.5,
        None => hx + x,
    };
    let px = (pill_center - pill_w * 0.5).clamp(x + 42.0, x + width - pill_w - 2.0);
    let py = (row_y + nle_track_row_height() - pill_h - 2.5).max(y + 36.0);
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 3.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(16, 26, 38, 236),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        if trim_edge.is_some() {
            Color::from_rgb8(255, 206, 96)
        } else {
            Color::from_rgba8(96, 200, 255, 180)
        },
        None,
        &rect,
    );
    scene.append(cache.get(&key).unwrap(), Some(Affine::translate((px + 5.0, py + 2.0))));
}


#[cfg(test)]
mod tests {
    use super::*;
    use kagari_vfx::core::timeline::{Layer, LayerType};

    #[test]
    fn non_overlapping_videos_pack_into_single_nle_track() {
        let mut l1 = Layer::new(
            "v1".into(),
            "Cut 1".into(),
            LayerType::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            },
            100,
        );
        l1.in_frame = 0;
        l1.out_frame = 29;
        let mut l2 = Layer::new(
            "v2".into(),
            "Cut 2".into(),
            LayerType::Solid {
                color: [0.0, 1.0, 0.0, 1.0],
            },
            100,
        );
        l2.in_frame = 30;
        l2.out_frame = 59;
        let mut l3 = Layer::new(
            "v3".into(),
            "Overlay".into(),
            LayerType::Solid {
                color: [0.0, 0.0, 1.0, 1.0],
            },
            100,
        );
        l3.in_frame = 20;
        l3.out_frame = 45;

        let layers = vec![l1, l2, l3];
        let lanes = pack_layers_into_nle_tracks(&layers);
        assert_eq!(lanes.len(), 2);
        assert_eq!(lanes[0].label, "V1");
        assert_eq!(lanes[0].clips, vec![0, 1]);
        assert_eq!(lanes[1].label, "V2");
        assert_eq!(lanes[1].clips, vec![2]);
        assert_eq!(
            hit_test_nle_track_clip(&layers, &lanes, 10.0, 35.0),
            Some(1)
        );
    }
}
