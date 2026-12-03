#![allow(clippy::too_many_arguments)]
use super::*;

#[cfg(test)]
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
        &empty_kfs,
    );
}

pub(crate) fn draw_timeline_with_expanded(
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
    expanded_layers: &std::collections::HashSet<String>,
    selected_keyframes: &std::collections::BTreeSet<(String, u32)>,
) {
    let bounds = Rect::new(x, y, x + width, y + height);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(11, 12, 14),
        None,
        &bounds,
    );
    let visible_frames = visible_frames.max(1.0);
    let tracks_top = y + 22.0;
    let ruler_rect = Rect::new(x, y, x + width, tracks_top);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(19, 21, 25),
        None,
        &ruler_rect,
    );
    let track_height = 28.0;
    let grid = Stroke::new(1.0);

    for tick in 0..=20 {
        let tick_x = x + width * tick as f64 / 20.0;
        let is_major = tick % 4 == 0;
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
    let rows = build_timeline_display_rows(layers, expanded_layers);
    let visible_bottom = y + height;
    for row in &rows {
        let (y_top, row_height) = match row {
            TimelineDisplayRow::Layer { y_top, height, .. }
            | TimelineDisplayRow::Property { y_top, height, .. } => (*y_top, *height),
        };
        let row_y = tracks_top + y_top - vertical_scroll;
        if row_y + row_height < tracks_top || row_y > visible_bottom {
            continue;
        }
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgb8(32, 36, 40),
            None,
            &Line::new((x, row_y), (x + width, row_y)),
        );
        match row {
            TimelineDisplayRow::Property {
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
                let mut badge = BezPath::new();
                badge.move_to((x + 12.0, cy - 3.5));
                badge.line_to((x + 15.5, cy));
                badge.line_to((x + 12.0, cy + 3.5));
                badge.line_to((x + 8.5, cy));
                badge.close_path();
                let badge_color = if keyframes.is_empty() {
                    Color::from_rgb8(96, 108, 126)
                } else {
                    Color::from_rgb8(110, 205, 255)
                };
                scene.fill(Fill::NonZero, Affine::IDENTITY, badge_color, None, &badge);
                for &kf in keyframes {
                    let kx = x
                        + width * (f64::from(kf.min(duration_frames)) - timeline_start)
                            / visible_frames;
                    if kx < x || kx > x + width {
                        continue;
                    }
                    let mut d = BezPath::new();
                    d.move_to((kx, cy - 4.0));
                    d.line_to((kx + 4.0, cy));
                    d.line_to((kx, cy + 4.0));
                    d.line_to((kx - 4.0, cy));
                    d.close_path();
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::from_rgb8(110, 205, 255),
                        None,
                        &d,
                    );
                }
            }
            TimelineDisplayRow::Layer { layer_idx, .. } => {
                let layer = &layers[*layer_idx];
                let is_expanded = expanded_layers.contains(&layer.id);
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
        let start =
            (f64::from(layer.in_frame.min(duration_frames)) - timeline_start) / visible_frames;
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
        let (color, accent_color) = if selected {
            (
                Color::from_rgba8(196, 92, 42, 195),
                Color::from_rgb8(245, 140, 75),
            )
        } else if layer.label == kagari_vfx::core::timeline::LabelColor::None {
            let alpha = if layer.visible { 145 } else { 65 };
            (
                Color::from_rgba8(72, 82, 92, alpha),
                Color::from_rgb8(118, 134, 150),
            )
        } else {
            let [red, green, blue] = layer.label.to_rgb();
            let r = (red.clamp(0.0, 1.0) * 255.0) as u8;
            let g = (green.clamp(0.0, 1.0) * 255.0) as u8;
            let b = (blue.clamp(0.0, 1.0) * 255.0) as u8;
            (
                Color::from_rgba8(r, g, b, if layer.visible { 145 } else { 65 }),
                Color::from_rgb8(r, g, b),
            )
        };
        scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &clip);
        let accent_strip = RoundedRect::new(
            clip_start_x,
            row_y + 3.0,
            (clip_start_x + 3.5).min(clip_end_x),
            (row_y + track_height - 3.0).max(row_y + 8.0),
            1.5,
        );
        scene.fill(Fill::NonZero, Affine::IDENTITY, accent_color, None, &accent_strip);
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(255, 255, 255, if selected { 52 } else { 26 }),
            None,
            &Line::new((clip_start_x + 2.0, row_y + 3.5), (clip_end_x - 2.0, row_y + 3.5)),
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(175, 185, 190, if layer.visible { 95 } else { 45 }),
            None,
            &clip,
        );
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

        // Show transform keyframes directly on the layer strip. Multiple
        // animated channels at the same frame share one marker so the strip
        // remains legible at dense timeline scales.
        for keyframe_frame in layer_keyframe_frames(layer) {
            if keyframe_frame < layer.in_frame || keyframe_frame > layer.out_frame {
                continue;
            }
            let marker_x = x + width
                * (f64::from(keyframe_frame.min(duration_frames)) - timeline_start)
                / visible_frames;
            let center_y = row_y + track_height * 0.5;
            let kf_selected = selected_keyframes.contains(&(layer.id.clone(), keyframe_frame));
            let r = if kf_selected { 5.5 } else { 4.0 };
            let mut diamond = BezPath::new();
            diamond.move_to((marker_x, center_y - r));
            diamond.line_to((marker_x + r, center_y));
            diamond.line_to((marker_x, center_y + r));
            diamond.line_to((marker_x - r, center_y));
            diamond.close_path();
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if kf_selected {
                    Color::from_rgb8(96, 224, 255)
                } else {
                    Color::from_rgb8(255, 218, 174)
                },
                None,
                &diamond,
            );
            if kf_selected {
                scene.stroke(&Stroke::new(1.1), Affine::IDENTITY, Color::WHITE, None, &diamond);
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
            let color = if selected_layer_id == Some(layer.id.as_str())
                && selected_layer_marker_frame == Some(marker.frame)
            {
                Color::from_rgb8(228, 255, 246)
            } else {
                Color::from_rgb8(87, 224, 190)
            };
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
        if visible_right > visible_left {
            let work_area_rect = Rect::new(visible_left, y, visible_right, y + height);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(245, 140, 75, 20),
                None,
                &work_area_rect,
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

    let playhead_x = (x + width
        * (f64::from(frame.min(duration_frames.max(1))) - timeline_start)
        / visible_frames)
        .round()
        + 0.5;
    if playhead_x >= x && playhead_x <= x + width {
        let playhead_color = Color::from_rgb8(245, 140, 75);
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
    }

    draw_timeline_vu_meter_hud(scene, x, y, width, live_audio_peaks);
}

fn draw_timeline_vu_meter_hud(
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
    for (idx, peak) in [live_audio_peaks.0, live_audio_peaks.1].into_iter().enumerate() {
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
