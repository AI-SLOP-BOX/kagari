#![allow(clippy::too_many_arguments)]
use super::*;

pub(crate) use kagari_vfx::timecode::adaptive_timeline_steps;

pub(crate) fn draw_timeline_ruler_labels(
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
) {
    let visible_frames = visible_frames.max(1.0);
    let px_per_frame = width / visible_frames;
    let (_, major_step) = adaptive_timeline_steps(width, visible_frames, fps);
    let start_tick = ((timeline_start.max(0.0).floor() as u32) / major_step) * major_step;
    let end_tick = ((timeline_start + visible_frames).ceil().max(0.0) as u32)
        .min(duration_frames.saturating_add(major_step));
    let mut last_label_x = f64::NEG_INFINITY;
    let mut tick = start_tick;
    let use_seconds = major_step >= fps.max(1) && px_per_frame * f64::from(major_step) < 110.0;
    while tick <= end_tick {
        let tick_x = x + (f64::from(tick) - timeline_start) * px_per_frame;
        let label = if use_seconds && tick.is_multiple_of(fps.max(1)) {
            format!("{}s", tick / fps.max(1))
        } else {
            format_timecode(tick, fps)
        };
        let min_gap = (label.len() as f64 * 6.2 + 10.0).max(44.0);
        if tick_x >= x - 0.5 && tick_x + min_gap <= x + width && tick_x - last_label_x >= min_gap {
            context.draw_text(
                scene,
                bounds,
                &label,
                tick_x + 4.0,
                y + 3.0,
                10.0,
                Color::from_rgb8(160, 176, 198),
                None,
            );
            last_label_x = tick_x;
        }
        tick = tick.saturating_add(major_step);
    }
}

pub(crate) fn draw_playback_range_labels(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    playback_range: Option<(u32, u32)>,
    timeline_start: f64,
    visible_frames: f64,
    fps: u32,
    hide: [bool; 2],
) {
    let boxes = playback_range_chip_boxes(x, width, playback_range, timeline_start, visible_frames, fps);
    let labels = [
        playback_range.map_or_else(String::new, |(i, _)| format!("In {}", format_timecode(i, fps))),
        playback_range.map_or_else(String::new, |(_, o)| format!("Out {}", format_timecode(o, fps))),
    ];
    for (idx, (cx, w, visible)) in boxes.into_iter().enumerate() {
        if !visible || hide[idx] {
            continue;
        }
        let rect = RoundedRect::new(cx, y + 1.0, cx + w, y + 14.0, 3.0);
        scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(17, 21, 28), None, &rect);
        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, Color::from_rgba8(116, 224, 255, 110), None, &rect);
        context.draw_text(scene, bounds, &labels[idx], cx + 5.0, y + 2.5, 9.0, Color::from_rgb8(130, 230, 255), None);
    }
}

/// (left, width, visible) for the In / Out chips just inside the work area.
pub(crate) fn playback_range_chip_boxes(
    x: f64,
    width: f64,
    playback_range: Option<(u32, u32)>,
    timeline_start: f64,
    visible_frames: f64,
    fps: u32,
) -> [(f64, f64, bool); 2] {
    let Some((in_f, out_f)) = playback_range else {
        return [(0.0, 0.0, false); 2];
    };
    let ppf = width / visible_frames.max(1.0);
    let in_x = x + (f64::from(in_f) - timeline_start) * ppf;
    let out_x = x + (f64::from(out_f.saturating_add(1)) - timeline_start) * ppf;
    let in_w = (format!("In {}", format_timecode(in_f, fps)).chars().count() as f64 * 5.6 + 12.0).clamp(64.0, 100.0);
    let out_w = (format!("Out {}", format_timecode(out_f, fps)).chars().count() as f64 * 5.6 + 12.0).clamp(64.0, 100.0);
    let in_cx = (in_x + 3.0).clamp(x + 1.0, x + width - in_w - 1.0);
    let in_vis = width >= 220.0 && in_x >= x - 4.0 && in_x <= x + width;
    let out_cx = if out_x + 3.0 + out_w <= x + width - 1.0 { out_x + 3.0 } else { (out_x - out_w - 3.0).max(x + 1.0) };
    let out_vis = width >= 220.0 && out_x >= x && out_x <= x + width + 4.0 && !(in_vis && out_cx < in_cx + in_w + 6.0);
    [(in_cx, in_w, in_vis), (out_cx, out_w, out_vis)]
}

pub(crate) fn draw_playhead_timecode_badge(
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
) {
    let visible_frames = visible_frames.max(1.0);
    let playhead_x = x + width * (f64::from(frame.min(duration_frames.max(1))) - timeline_start)
        / visible_frames;
    if playhead_x < x || playhead_x > x + width || width < 140.0 {
        return;
    }
    let label = format_timecode(frame, fps.max(1));
    let badge_w = 64.0;
    let badge_h = 15.0;
    let bx = if playhead_x + badge_w + 8.0 <= x + width {
        playhead_x + 6.0
    } else {
        (playhead_x - badge_w - 6.0).max(x + 2.0)
    };
    let by = y + 3.0;
    let rect = RoundedRect::new(bx, by, bx + badge_w, by + badge_h, 3.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(28, 18, 12, 230),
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
        bx + 4.0,
        by + 1.5,
        9.5,
        Color::from_rgb8(255, 224, 186),
        None,
    );
}

#[allow(dead_code)]
pub(crate) fn draw_timeline(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    work_area: Option<(u32, u32)>,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    selected_layer_id: Option<&str>,
    selected_layer_marker_frame: Option<u32>,
    waveforms: &std::collections::HashMap<String, std::sync::Arc<CachedAudioWaveform>>,
    fps: u32,
    live_audio_peaks: (f32, f32),
) {
    let empty = std::collections::HashSet::new();
    let empty_kfs = std::collections::BTreeSet::new();
    draw_timeline_with_expanded(
        scene,
        None,
        x,
        y,
        width,
        height,
        frame,
        work_area,
        duration_frames,
        timeline_start,
        visible_frames,
        vertical_scroll,
        layers,
        selected_layer_id,
        selected_layer_marker_frame,
        waveforms,
        fps,
        live_audio_peaks,
        &empty,
        TimelinePropFilter::All,
        &empty_kfs,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_with_expanded(
    scene: &mut Scene,
    mut label_target: Option<(&mut CanvasContext<'_>, &CanvasBounds, &mut Scene)>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    work_area: Option<(u32, u32)>,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    selected_layer_id: Option<&str>,
    selected_layer_marker_frame: Option<u32>,
    waveforms: &std::collections::HashMap<String, std::sync::Arc<CachedAudioWaveform>>,
    fps: u32,
    live_audio_peaks: (f32, f32),
    expanded_layers: &std::collections::HashSet<String>,
    prop_filter: TimelinePropFilter,
    selected_keyframes: &std::collections::BTreeSet<(String, u32)>,
) {
    let bounds = Rect::new(x, y, x + width, y + height);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(9, 13, 20),
        None,
        &bounds,
    );
    let visible_frames = visible_frames.max(1.0);
    let tracks_top = y + 22.0;
    let ruler_rect = Rect::new(x, y, x + width, tracks_top);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(16, 22, 33),
        None,
        &ruler_rect,
    );
    if duration_frames > 0 && visible_frames < f64::from(duration_frames) - 0.5 {
        let total_f = f64::from(duration_frames).max(1.0);
        let ov_x0 = x + width * (timeline_start / total_f).clamp(0.0, 1.0);
        let ov_x1 = (x + width * ((timeline_start + visible_frames) / total_f).clamp(0.0, 1.0))
            .max(ov_x0 + 6.0);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(72, 186, 255, 165),
            None,
            &Rect::new(ov_x0, y, ov_x1, y + 2.5),
        );
    }
    let track_height = 28.0;
    let grid = Stroke::new(1.0);
    scene.stroke(
        &grid,
        Affine::IDENTITY,
        Color::from_rgb8(42, 48, 60),
        None,
        &Line::new((x, tracks_top), (x + width, tracks_top)),
    );
    scene.stroke(
        &Stroke::new(2.0),
        Affine::IDENTITY,
        Color::from_rgba8(0, 0, 0, 75),
        None,
        &Line::new((x, tracks_top + 1.5), (x + width, tracks_top + 1.5)),
    );

    let px_per_frame = width / visible_frames;
    let (minor_step, major_step) = adaptive_timeline_steps(width, visible_frames, fps);
    let start_tick = ((timeline_start.max(0.0).floor() as u32) / minor_step) * minor_step;
    let end_tick = ((timeline_start + visible_frames).ceil().max(0.0) as u32)
        .min(duration_frames.saturating_add(minor_step));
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
            let tick_top = if is_major { y + 9.0 } else { y + 15.0 };
            scene.stroke(
                &grid,
                Affine::IDENTITY,
                if is_major {
                    Color::from_rgb8(96, 108, 128)
                } else {
                    Color::from_rgb8(60, 68, 82)
                },
                None,
                &Line::new((tick_x, tick_top), (tick_x, tracks_top)),
            );
        }
        tick = tick.saturating_add(minor_step);
    }
    let rows = build_timeline_display_rows_filtered(layers, expanded_layers, prop_filter);
    let visible_bottom = y + height;
    let has_solo = crate::ame_studio_timeline_solo_visuals::any_layer_soloed(layers);
    for row in &rows {
        let (y_top, row_height) = match row {
            TimelineDisplayRow::Layer { y_top, height, .. }
            | TimelineDisplayRow::Property { y_top, height, .. } => (*y_top, *height),
        };
        let row_y = tracks_top + y_top - vertical_scroll;
        if row_y + row_height < tracks_top || row_y > visible_bottom {
            continue;
        }
        if let TimelineDisplayRow::Layer { layer_idx, .. } = row {
            let sel = selected_layer_id == Some(layers[*layer_idx].id.as_str());
            draw_timeline_row_backdrop(scene, sel, *layer_idx % 2 == 1, x, row_y, row_height, width, visible_bottom);
        }
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgba8(44, 54, 70, 165),
            None,
            &Line::new((x, row_y), (x + width, row_y)),
        );
        match row {
            TimelineDisplayRow::Property {
                layer_id,
                prop,
                keyframes,
                height: prop_h,
                ..
            } => {
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(18, 22, 28, 200),
                    None,
                    &Rect::new(x, row_y + 0.5, x + width, row_y + prop_h - 0.5),
                );
                let cy = row_y + prop_h * 0.5;
                let badge = build_keyframe_glyph(x + 12.0, cy, 3.5, TimelineKeyframeShape::Linear);
                let badge_color = if keyframes.is_empty() {
                    Color::from_rgb8(96, 108, 126)
                } else {
                    Color::from_rgb8(110, 205, 255)
                };
                scene.fill(Fill::NonZero, Affine::IDENTITY, badge_color, None, &badge);
                let owner_layer = layers.iter().find(|l| l.id == *layer_id);
                for &kf in keyframes {
                    let kx = x + width * (f64::from(kf.min(duration_frames)) - timeline_start)
                        / visible_frames;
                    if kx < x || kx > x + width {
                        continue;
                    }
                    let shape = owner_layer
                        .map(|l| layer_prop_keyframe_shape(l, *prop, kf))
                        .unwrap_or(TimelineKeyframeShape::Linear);
                    let kf_selected = selected_keyframes.contains(&(layer_id.clone(), kf));
                    let r = if kf_selected { 4.8 } else { 3.8 };
                    let d = build_keyframe_glyph(kx, cy, r, shape);
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        Color::from_rgba8(10, 12, 16, 220),
                        None,
                        &d,
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        if kf_selected {
                            Color::from_rgb8(255, 218, 120)
                        } else {
                            Color::from_rgb8(110, 205, 255)
                        },
                        None,
                        &d,
                    );
                    if kf_selected {
                        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, Color::WHITE, None, &d);
                    }
                }
            }
            TimelineDisplayRow::Layer { layer_idx, .. } => {
                let layer = &layers[*layer_idx];
                let is_expanded = expanded_layers.contains(&layer.id);
                if !is_expanded {
                    crate::ame_studio_timeline_key_hover::draw_collapsed_layer_key_ticks(
                        scene, layer, x, width, timeline_start, visible_frames, duration_frames, row_y, track_height);
                }
                let mut tri = BezPath::new();
                if is_expanded {
                    tri.move_to((x + 6.0, row_y + 11.0));
                    tri.line_to((x + 13.0, row_y + 11.0));
                    tri.line_to((x + 9.5, row_y + 17.0));
                } else {
                    tri.move_to((x + 7.0, row_y + 10.0));
                    tri.line_to((x + 13.0, row_y + 14.0));
                    tri.line_to((x + 7.0, row_y + 18.0));
                }
                tri.close_path();
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(180, 192, 210, 190),
                    None,
                    &tri,
                );
                let start = (f64::from(layer.in_frame.min(duration_frames)) - timeline_start)
                    / visible_frames;
                let end = (f64::from(
                    layer
                        .out_frame
                        .max(layer.in_frame.saturating_add(1))
                        .min(duration_frames),
                ) - timeline_start)
                    / visible_frames;
                if end <= 0.0 || start >= 1.0 {
                    continue;
                }
                let clip_start_x = (x + width * start).max(x);
                let clip_end_x = (x + width * end).min(x + width).max(clip_start_x + 4.0);
                let clip = RoundedRect::new(
                    clip_start_x,
                    row_y + 3.0,
                    clip_end_x,
                    (row_y + track_height - 3.0).max(row_y + 8.0),
                    3.0,
                );
                let selected = selected_layer_id == Some(layer.id.as_str());
                let alpha = if has_solo && !layer.solo { (if layer.visible { 232 } else { 112 } as f64 * 0.42) as u8 } else if layer.visible { 232 } else { 112 };
                let [lr, lg, lb] = layer.label.to_rgb();
                let (r, g, b) = if layer.label == kagari_vfx::core::timeline::LabelColor::None {
                    (66u8, 80u8, 102u8)
                } else {
                    // Mute the vivid label swatch toward the dark stage slate (AE-style bars).
                    let rr = (lr.clamp(0.0, 1.0) * 255.0) as f64;
                    let gg = (lg.clamp(0.0, 1.0) * 255.0) as f64;
                    let bb = (lb.clamp(0.0, 1.0) * 255.0) as f64;
                    let mix = if selected { 0.64 } else { 0.50 };
                    (
                        (rr * mix + 34.0 * (1.0 - mix)) as u8,
                        (gg * mix + 40.0 * (1.0 - mix)) as u8,
                        (bb * mix + 50.0 * (1.0 - mix)) as u8,
                    )
                };
                let (br, bg, bb) = if selected {
                    (
                        (r as f64 * 1.18).min(255.0) as u8,
                        (g as f64 * 1.18).min(255.0) as u8,
                        (b as f64 * 1.18).min(255.0) as u8,
                    )
                } else {
                    (r, g, b)
                };
                let (br, bg, bb) = if has_solo && !layer.solo { crate::ame_studio_timeline_solo_visuals::solo_dim_rgb((br, bg, bb)) } else { (br, bg, bb) };
                let accent_color = if layer.label == kagari_vfx::core::timeline::LabelColor::None {
                    Color::from_rgb8(128, 146, 170)
                } else {
                    Color::from_rgb8(
                        (lr.clamp(0.0, 1.0) * 255.0) as u8,
                        (lg.clamp(0.0, 1.0) * 255.0) as u8,
                        (lb.clamp(0.0, 1.0) * 255.0) as u8,
                    )
                };
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(br, bg, bb, alpha),
                    None,
                    &clip,
                );
                if let kagari_vfx::core::property::Animatable::Animated(ref kfs) =
                    layer.transform.opacity
                {
                    let ramp_col = Color::from_rgba8(245, 250, 255, 130);
                    let bar_top = row_y + 4.0;
                    let bar_bot = (row_y + track_height - 4.0).max(row_y + 7.0);
                    if kfs.first().is_some_and(|k| k.value < 20.0)
                        && kfs.len() >= 2
                        && (clip_end_x - clip_start_x) > 24.0
                    {
                        let rx = (clip_start_x + 18.0).min(clip_end_x - 4.0);
                        scene.stroke(
                            &Stroke::new(1.3),
                            Affine::IDENTITY,
                            ramp_col,
                            None,
                            &Line::new((clip_start_x + 2.0, bar_bot), (rx, bar_top)),
                        );
                    }
                    if kfs.last().is_some_and(|k| k.value < 20.0)
                        && kfs.len() >= 2
                        && (clip_end_x - clip_start_x) > 24.0
                    {
                        let lx = (clip_end_x - 18.0).max(clip_start_x + 4.0);
                        scene.stroke(
                            &Stroke::new(1.3),
                            Affine::IDENTITY,
                            ramp_col,
                            None,
                            &Line::new((lx, bar_top), (clip_end_x - 2.0, bar_bot)),
                        );
                    }
                }
                let accent_strip = RoundedRect::new(
                    clip_start_x,
                    row_y + 3.0,
                    (clip_start_x + 3.5).min(clip_end_x),
                    (row_y + track_height - 3.0).max(row_y + 8.0),
                    1.5,
                );
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    accent_color,
                    None,
                    &accent_strip,
                );
                if layer.solo { crate::ame_studio_timeline_solo_visuals::stroke_solo_clip(scene, &clip); }
                draw_timeline_bar_bevel(scene, clip_start_x, clip_end_x, row_y, track_height, visible_bottom, selected);
                if let Some((context, bounds, labels)) = label_target.as_mut() {
                    draw_timeline_bar_label(context, bounds, labels, &layer.name, !layer.effects.is_empty(), !layer.masks.is_empty(), layer.is_3d, clip_start_x, clip_end_x, row_y, (br, bg, bb), layer.solo);
                }
                if selected {
                    scene.stroke(
                        &Stroke::new(1.2),
                        Affine::IDENTITY,
                        Color::from_rgba8(245, 158, 92, 215),
                        None,
                        &clip,
                    );
                } else {
                    scene.stroke(
                        &Stroke::new(1.0),
                        Affine::IDENTITY,
                        Color::from_rgba8(150, 166, 186, if layer.visible { 58 } else { 34 }),
                        None,
                        &clip,
                    );
                }
                draw_timeline_waveform(
                    scene,
                    layer,
                    x,
                    width,
                    row_y + 3.0,
                    row_y + track_height - 3.0,
                    clip_start_x,
                    clip_end_x,
                    timeline_start,
                    visible_frames,
                    fps,
                    waveforms,
                );
                if clip_end_x - clip_start_x > 24.0 {
                    let mut dot_x = clip_start_x + 7.0;
                    let dot_y = row_y + 7.0;
                    let mut draw_badge_dot = |color: Color| {
                        if dot_x < clip_end_x - 6.0 {
                            scene.fill(
                                Fill::NonZero,
                                Affine::IDENTITY,
                                color,
                                None,
                                &vello::kurbo::Circle::new((dot_x, dot_y), 2.3),
                            );
                            dot_x += 7.0;
                        }
                    };
                    if !layer.effects.is_empty() {
                        draw_badge_dot(Color::from_rgb8(178, 122, 255));
                    }
                    if !layer.masks.is_empty() {
                        draw_badge_dot(Color::from_rgb8(255, 198, 72));
                    }
                    if layer.is_3d {
                        draw_badge_dot(Color::from_rgb8(72, 224, 255));
                    }
                }
                if selected {
                    for edge_x in [clip_start_x + 2.0, clip_end_x - 2.0] {
                        scene.stroke(
                            &Stroke::new(2.0),
                            Affine::IDENTITY,
                            Color::from_rgb8(255, 222, 192),
                            None,
                            &Line::new((edge_x, row_y + 7.0), (edge_x, row_y + track_height - 7.0)),
                        );
                    }
                }

                // Show transform keyframes directly on the layer strip with AE-style
                // interpolation shapes: diamond (Linear), hourglass (Bezier), square (Hold).
                for (keyframe_frame, kf_shape) in layer_keyframe_shapes(layer) {
                    if keyframe_frame < layer.in_frame || keyframe_frame > layer.out_frame {
                        continue;
                    }
                    let marker_x = x + width
                        * (f64::from(keyframe_frame.min(duration_frames)) - timeline_start)
                        / visible_frames;
                    let center_y = row_y + track_height * 0.5;
                    let kf_selected =
                        selected_keyframes.contains(&(layer.id.clone(), keyframe_frame));
                    let r = if kf_selected { 5.5 } else { 4.0 };
                    let glyph = build_keyframe_glyph(marker_x, center_y, r, kf_shape);
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        Color::from_rgba8(10, 12, 16, 220),
                        None,
                        &glyph,
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        if kf_selected {
                            Color::from_rgb8(96, 224, 255)
                        } else {
                            Color::from_rgb8(255, 218, 174)
                        },
                        None,
                        &glyph,
                    );
                    if kf_selected {
                        scene.stroke(
                            &Stroke::new(1.1),
                            Affine::IDENTITY,
                            Color::WHITE,
                            None,
                            &glyph,
                        );
                    }
                }

                for marker in &layer.markers {
                    if marker.frame < layer.in_frame || marker.frame > layer.out_frame {
                        continue;
                    }
                    let marker_x = x + width
                        * (f64::from(marker.frame.min(duration_frames)) - timeline_start)
                        / visible_frames;
                    if marker_x < x || marker_x > x + width {
                        continue;
                    }
                    let marker_y = row_y + 7.0;
                    let mut pin = BezPath::new();
                    pin.move_to((marker_x, marker_y - 4.5));
                    pin.line_to((marker_x + 4.0, marker_y + 3.5));
                    pin.line_to((marker_x - 4.0, marker_y + 3.5));
                    pin.close_path();
                    let selected = selected_layer_id == Some(layer.id.as_str())
                        && selected_layer_marker_frame == Some(marker.frame);
                    let rgb = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let alpha = if selected { 255 } else { 190 };
                    let color = Color::from_rgba8(rgb(marker.color[0]), rgb(marker.color[1]), rgb(marker.color[2]), alpha);
                    scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &pin);
                }
            }
        }
    }

    if let Some((start_frame, end_frame)) = work_area {
        let start_x = x + width * (f64::from(start_frame) - timeline_start) / visible_frames;
        let end_x =
            x + width * (f64::from(end_frame.saturating_add(1)) - timeline_start) / visible_frames;
        let visible_left = start_x.max(x);
        let visible_right = end_x.min(x + width);
        if visible_left > x {
            let outside_left = Rect::new(x, y, visible_left.min(x + width), y + height);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(6, 8, 12, 84),
                None,
                &outside_left,
            );
        }
        if visible_right < x + width {
            let outside_right = Rect::new(visible_right.max(x), y, x + width, y + height);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(6, 8, 12, 84),
                None,
                &outside_right,
            );
        }
        if visible_right > visible_left {
            let work_area_rect = Rect::new(visible_left, y, visible_right, y + height);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(245, 140, 75, 20),
                None,
                &work_area_rect,
            );
            let span_bar = Rect::new(visible_left, y, visible_right, y + 3.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(245, 140, 75, 220),
                None,
                &span_bar,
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
                let handle = Rect::new(edge_x - 4.0, y + 1.0, edge_x + 4.0, y + 10.0);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(245, 140, 75),
                    None,
                    &handle,
                );
            }
        }
    }

    let playhead_x = (x + width * (f64::from(frame.min(duration_frames.max(1))) - timeline_start)
        / visible_frames)
        .round()
        + 0.5;
    if playhead_x >= x && playhead_x <= x + width {
        let playhead_color = Color::from_rgb8(245, 140, 75);
        scene.stroke(
            &Stroke::new(3.0),
            Affine::IDENTITY,
            Color::from_rgba8(10, 12, 16, 160),
            None,
            &Line::new((playhead_x, y), (playhead_x, y + height)),
        );
        scene.stroke(
            &Stroke::new(1.5),
            Affine::IDENTITY,
            playhead_color,
            None,
            &Line::new((playhead_x, y), (playhead_x, y + height)),
        );
        let mut marker = BezPath::new();
        marker.move_to((playhead_x - 5.5, y));
        marker.line_to((playhead_x + 5.5, y));
        marker.line_to((playhead_x + 5.5, y + 4.5));
        marker.line_to((playhead_x, y + 10.0));
        marker.line_to((playhead_x - 5.5, y + 4.5));
        marker.close_path();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            playhead_color,
            None,
            &marker,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(255, 232, 200, 210),
            None,
            &marker,
        );
    }

    draw_timeline_vu_meter_hud(scene, x, y, width, live_audio_peaks);
}

#[path = "timeline_drawing_hud.rs"]
mod timeline_drawing_hud;
use timeline_drawing_hud::{
    build_keyframe_glyph, draw_timeline_bar_bevel, draw_timeline_row_backdrop,
    draw_timeline_vu_meter_hud,
};
pub(crate) use timeline_drawing_hud::{
    bar_label_key, draw_cached_playhead_timecode_badge, draw_cached_timeline_ruler,
    draw_scrub_timecode_canvas, draw_timeline_bar_label, BarLabelKey,
};
