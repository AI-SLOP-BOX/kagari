#![allow(clippy::too_many_arguments)]
use super::*;

pub(crate) fn draw_value_graph(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    channel: GraphChannel,
    layer: Option<&kagari_vfx::core::timeline::Layer>,
    camera: Option<&kagari_vfx::core::timeline::Camera3D>,
    light: Option<&kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    keys: &[(u32, f32)],
    selected_frames: &std::collections::BTreeSet<(String, u32)>,
    layer_id: Option<&str>,
) {
    let bounds = Rect::new(x, y, x + width, y + height);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(13, 15, 17),
        None,
        &bounds,
    );
    let left = x + 14.0;
    let right = (x + width - 14.0).max(left + 1.0);
    let top = y + 12.0;
    let bottom = (y + height - 12.0).max(top + 1.0);
    let (min_value, max_value) = graph_value_range(keys);
    let value_span = f64::from((max_value - min_value).max(f32::EPSILON));
    let plot_height = bottom - top;
    let plot_width = right - left;
    let grid = Stroke::new(1.0);
    for division in 0..=4 {
        let fraction = division as f64 / 4.0;
        let grid_y = top + plot_height * fraction;
        let grid_x = left + plot_width * fraction;
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgb8(39, 44, 49),
            None,
            &Line::new((left, grid_y), (right, grid_y)),
        );
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgb8(31, 36, 41),
            None,
            &Line::new((grid_x, top), (grid_x, bottom)),
        );
    }
    if min_value < 0.0 && max_value > 0.0 {
        let zero_y = bottom - (0.0 - f64::from(min_value)) / value_span * plot_height;
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(95, 110, 130, 110),
            None,
            &Line::new((left, zero_y), (right, zero_y)),
        );
    }
    if let (Some(layer), Some(first), Some(last)) = (layer, keys.first(), keys.last()) {
        if last.0 > first.0 {
            if let Some(companion) = companion_graph_channel(channel) {
                let comp_keys = graph_channel_keys(
                    layer,
                    camera,
                    light,
                    mask_id,
                    effect_id,
                    effect_parameter_id,
                    companion,
                );
                if comp_keys.len() >= 2 {
                    let sample_count = (last.0 - first.0).clamp(2, 120);
                    let mut ghost_curve = BezPath::new();
                    for sample in 0..=sample_count {
                        let sample_frame = first.0 + (last.0 - first.0) * sample / sample_count;
                        let value = graph_channel_value(
                            layer,
                            camera,
                            light,
                            mask_id,
                            effect_id,
                            effect_parameter_id,
                            companion,
                            sample_frame,
                        );
                        let px = left
                            + (f64::from(sample_frame) - timeline_start) / visible_frames.max(1.0)
                                * plot_width;
                        let py = bottom
                            - (f64::from(value) - f64::from(min_value)) / value_span * plot_height;
                        if sample == 0 {
                            ghost_curve.move_to((px, py));
                        } else {
                            ghost_curve.line_to((px, py));
                        }
                    }
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        Color::from_rgba8(86, 204, 242, 105),
                        None,
                        &ghost_curve,
                    );
                }
            }
            let sample_count = (last.0 - first.0).clamp(2, 120);
            let mut curve = BezPath::new();
            let mut area = BezPath::new();

            for sample in 0..=sample_count {
                let sample_frame = first.0 + (last.0 - first.0) * sample / sample_count;
                let value = graph_channel_value(
                    layer,
                    camera,
                    light,
                    mask_id,
                    effect_id,
                    effect_parameter_id,
                    channel,
                    sample_frame,
                );
                let px = left
                    + (f64::from(sample_frame) - timeline_start) / visible_frames.max(1.0)
                        * plot_width;
                let py =
                    bottom - (f64::from(value) - f64::from(min_value)) / value_span * plot_height;
                if sample == 0 {
                    curve.move_to((px, py));
                    area.move_to((px, bottom));
                    area.line_to((px, py));
                } else {
                    curve.line_to((px, py));
                    area.line_to((px, py));
                    if sample == sample_count {
                        area.line_to((px, bottom));
                        area.close_path();
                    }
                }
            }
            // 1. Soft glowing area fill under curve for instant visual comprehension of velocity/amplitude
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(255, 135, 55, 28),
                None,
                &area,
            );
            // 2. Outer curve glow
            scene.stroke(
                &Stroke::new(4.0),
                Affine::IDENTITY,
                Color::from_rgba8(255, 135, 55, 45),
                None,
                &curve,
            );
            // 3. Crisp vibrant main curve
            scene.stroke(
                &Stroke::new(2.2),
                Affine::IDENTITY,
                Color::from_rgb8(255, 148, 68),
                None,
                &curve,
            );
        }
    }
    if let Some(layer) = layer {
        let bezier_handles = compute_graph_bezier_handles(
            keys,
            left,
            right,
            top,
            bottom,
            timeline_start,
            visible_frames,
            min_value,
            max_value,
            |key_frame| {
                graph_interpolation_kind(
                    layer,
                    camera,
                    light,
                    mask_id,
                    effect_id,
                    effect_parameter_id,
                    channel,
                    key_frame,
                )
            },
        );
        for handle in bezier_handles {
            scene.stroke(
                &Stroke::new(1.3),
                Affine::IDENTITY,
                Color::from_rgba8(255, 180, 70, 185),
                None,
                &Line::new(handle.anchor_xy, handle.handle_xy),
            );
            let knob = Circle::new(handle.handle_xy, 4.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(255, 204, 102),
                None,
                &knob,
            );
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgb8(13, 15, 17),
                None,
                &knob,
            );
        }
    }
    // Keyframe diamonds with high-contrast inner core and accent border
    for (key_frame, value) in keys {
        let px =
            left + (f64::from(*key_frame) - timeline_start) / visible_frames.max(1.0) * plot_width;
        if px < left - 6.0 || px > right + 6.0 {
            continue;
        }
        let py = bottom - (f64::from(*value) - f64::from(min_value)) / value_span * plot_height;
        let is_bezier = layer
            .and_then(|l| {
                graph_interpolation_label(
                    l,
                    camera,
                    light,
                    mask_id,
                    effect_id,
                    effect_parameter_id,
                    channel,
                    *key_frame,
                )
            })
            .is_some_and(|label| label == "イージング");
        if !is_bezier {
            // Stub line for linear/hold
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgba8(160, 170, 185, 70),
                None,
                &Line::new((px - 6.0, py), (px + 6.0, py)),
            );
        }

        let mut diamond = BezPath::new();
        diamond.move_to((px, py - 5.5));
        diamond.line_to((px + 5.5, py));
        diamond.line_to((px, py + 5.5));
        diamond.line_to((px - 5.5, py));
        diamond.close_path();
        // Drop shadow for keyframe diamond
        scene.stroke(
            &Stroke::new(2.0),
            Affine::IDENTITY,
            Color::from_rgba8(10, 11, 13, 220),
            None,
            &diamond,
        );
        let is_selected = layer_id.is_some_and(|id| {
            selected_frames.contains(&(id.to_owned(), *key_frame))
        });
        let diamond_color = if is_selected {
            Color::from_rgb8(105, 240, 220)
        } else if is_bezier {
            Color::from_rgb8(255, 215, 140)
        } else {
            Color::from_rgb8(210, 225, 240)
        };
        if is_selected {
            let halo = Circle::new((px, py), 8.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(105, 240, 220, 55),
                None,
                &halo,
            );
        }
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            diamond_color,
            None,
            &diamond,
        );
    }
    let playhead_x = left
        + (f64::from(frame.min(duration_frames)) - timeline_start) / visible_frames.max(1.0)
            * plot_width;
    if playhead_x >= left && playhead_x <= right {
        draw_graph_playhead(scene, playhead_x, top, bottom);
    }
}

/// Sample the derivative (units per second) of `channel` across `first_frame..=last_frame`.
pub(crate) fn compute_graph_speed_samples(
    layer: &kagari_vfx::core::timeline::Layer,
    camera: Option<&kagari_vfx::core::timeline::Camera3D>,
    light: Option<&kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    first_frame: u32,
    last_frame: u32,
    fps: f64,
) -> Vec<(u32, f32)> {
    if last_frame <= first_frame {
        return vec![(first_frame, 0.0)];
    }
    let fps = fps.max(1.0) as f32;
    let span = last_frame - first_frame;
    let sample_count = span.clamp(2, 160);
    let mut out = Vec::with_capacity(sample_count as usize + 1);
    for sample in 0..=sample_count {
        let f = first_frame + span * sample / sample_count;
        let speed = if f <= first_frame {
            let v0 = graph_channel_value(
                layer,
                camera,
                light,
                mask_id,
                effect_id,
                effect_parameter_id,
                channel,
                f,
            );
            let v1 = graph_channel_value(
                layer,
                camera,
                light,
                mask_id,
                effect_id,
                effect_parameter_id,
                channel,
                f + 1,
            );
            (v1 - v0) * fps
        } else if f >= last_frame {
            let v0 = graph_channel_value(
                layer,
                camera,
                light,
                mask_id,
                effect_id,
                effect_parameter_id,
                channel,
                f - 1,
            );
            let v1 = graph_channel_value(
                layer,
                camera,
                light,
                mask_id,
                effect_id,
                effect_parameter_id,
                channel,
                f,
            );
            (v1 - v0) * fps
        } else {
            let prev = graph_channel_value(
                layer,
                camera,
                light,
                mask_id,
                effect_id,
                effect_parameter_id,
                channel,
                f - 1,
            );
            let next = graph_channel_value(
                layer,
                camera,
                light,
                mask_id,
                effect_id,
                effect_parameter_id,
                channel,
                f + 1,
            );
            (next - prev) * 0.5 * fps
        };
        out.push((f, speed));
    }
    out
}

/// Render the Speed Graph (units/sec derivative curve) for the selected channel.
pub(crate) fn graph_speed_samples_and_range(
    layer: Option<&kagari_vfx::core::timeline::Layer>,
    camera: Option<&kagari_vfx::core::timeline::Camera3D>,
    light: Option<&kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    keys: &[(u32, f32)],
    fps: f64,
) -> (Vec<(u32, f32)>, f32, f32) {
    let samples = if let (Some(layer), Some(first), Some(last)) = (layer, keys.first(), keys.last())
    {
        compute_graph_speed_samples(
            layer,
            camera,
            light,
            mask_id,
            effect_id,
            effect_parameter_id,
            channel,
            first.0,
            last.0,
            fps,
        )
    } else {
        Vec::new()
    };

    let mut min_speed = 0.0_f32;
    let mut max_speed = 0.0_f32;
    for &(_, s) in &samples {
        if s.is_finite() {
            min_speed = min_speed.min(s);
            max_speed = max_speed.max(s);
        }
    }
    if (max_speed - min_speed).abs() < 1.0 {
        min_speed -= 5.0;
        max_speed += 5.0;
    } else {
        let pad = (max_speed - min_speed) * 0.12;
        min_speed -= pad;
        max_speed += pad;
    }
    (samples, min_speed, max_speed)
}

pub(crate) fn draw_graph_axis_labels(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    height: f64,
    speed_mode: bool,
    layer: Option<&kagari_vfx::core::timeline::Layer>,
    camera: Option<&kagari_vfx::core::timeline::Camera3D>,
    light: Option<&kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    channel: GraphChannel,
    keys: &[(u32, f32)],
    fps: f64,
) {
    if keys.is_empty() {
        return;
    }
    let label_col = Color::from_rgb8(152, 166, 188);
    let (top_label, bottom_label) = if speed_mode {
        let (_, min_s, max_s) = graph_speed_samples_and_range(
            layer,
            camera,
            light,
            mask_id,
            effect_id,
            effect_parameter_id,
            channel,
            keys,
            fps,
        );
        (format!("{max_s:.1} u/s"), format!("{min_s:.1} u/s"))
    } else {
        let (min_v, max_v) = graph_value_range(keys);
        (format!("{max_v:.1}"), format!("{min_v:.1}"))
    };
    context.draw_text(
        scene,
        bounds,
        &top_label,
        x + 18.0,
        y + 12.0,
        10.0,
        label_col,
        None,
    );
    context.draw_text(
        scene,
        bounds,
        &bottom_label,
        x + 18.0,
        y + height - 24.0,
        10.0,
        label_col,
        None,
    );
}

pub(crate) fn draw_speed_graph(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    fps: f64,
    channel: GraphChannel,
    layer: Option<&kagari_vfx::core::timeline::Layer>,
    camera: Option<&kagari_vfx::core::timeline::Camera3D>,
    light: Option<&kagari_vfx::core::timeline::Light3D>,
    mask_id: Option<&str>,
    effect_id: Option<&str>,
    effect_parameter_id: Option<&str>,
    keys: &[(u32, f32)],
    selected_frames: &std::collections::BTreeSet<(String, u32)>,
    layer_id: Option<&str>,
) {
    let bounds = Rect::new(x, y, x + width, y + height);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(13, 15, 17),
        None,
        &bounds,
    );
    let left = x + 14.0;
    let right = (x + width - 14.0).max(left + 1.0);
    let top = y + 12.0;
    let bottom = (y + height - 12.0).max(top + 1.0);
    let plot_height = bottom - top;
    let plot_width = right - left;

    let (samples, min_speed, max_speed) = graph_speed_samples_and_range(
        layer,
        camera,
        light,
        mask_id,
        effect_id,
        effect_parameter_id,
        channel,
        keys,
        fps,
    );
    let speed_span = f64::from((max_speed - min_speed).max(f32::EPSILON));

    let grid = Stroke::new(1.0);
    for division in 0..=4 {
        let fraction = division as f64 / 4.0;
        let grid_y = top + plot_height * fraction;
        let grid_x = left + plot_width * fraction;
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgb8(39, 44, 49),
            None,
            &Line::new((left, grid_y), (right, grid_y)),
        );
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgb8(31, 36, 41),
            None,
            &Line::new((grid_x, top), (grid_x, bottom)),
        );
    }

    // 0 units/sec baseline
    let zero_y = bottom - (0.0 - f64::from(min_speed)) / speed_span * plot_height;
    if zero_y >= top && zero_y <= bottom {
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(120, 145, 170, 120),
            None,
            &Line::new((left, zero_y), (right, zero_y)),
        );
    }

    if samples.len() >= 2 {
        let mut curve = BezPath::new();
        let mut area = BezPath::new();
        let base_y = zero_y.clamp(top, bottom);
        for (idx, &(sample_frame, speed)) in samples.iter().enumerate() {
            let px = left
                + (f64::from(sample_frame) - timeline_start) / visible_frames.max(1.0) * plot_width;
            let py = bottom - (f64::from(speed) - f64::from(min_speed)) / speed_span * plot_height;
            if idx == 0 {
                curve.move_to((px, py));
                area.move_to((px, base_y));
                area.line_to((px, py));
            } else {
                curve.line_to((px, py));
                area.line_to((px, py));
                if idx + 1 == samples.len() {
                    area.line_to((px, base_y));
                    area.close_path();
                }
            }
        }
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(64, 212, 255, 28),
            None,
            &area,
        );
        scene.stroke(
            &Stroke::new(4.0),
            Affine::IDENTITY,
            Color::from_rgba8(64, 212, 255, 45),
            None,
            &curve,
        );
        scene.stroke(
            &Stroke::new(2.2),
            Affine::IDENTITY,
            Color::from_rgb8(82, 222, 255),
            None,
            &curve,
        );
    }

    for &(kf_frame, _) in keys {
        let speed_at_kf = samples
            .iter()
            .min_by_key(|&&(sf, _)| sf.abs_diff(kf_frame))
            .map(|&(_, s)| s)
            .unwrap_or(0.0);
        let kx =
            left + (f64::from(kf_frame) - timeline_start) / visible_frames.max(1.0) * plot_width;
        let ky =
            bottom - (f64::from(speed_at_kf) - f64::from(min_speed)) / speed_span * plot_height;
        let mut diamond = BezPath::new();
        diamond.move_to((kx, ky - 4.5));
        diamond.line_to((kx + 4.5, ky));
        diamond.line_to((kx, ky + 4.5));
        diamond.line_to((kx - 4.5, ky));
        diamond.close_path();
        let is_selected = layer_id.is_some_and(|id| {
            selected_frames.contains(&(id.to_owned(), kf_frame))
        });
        if is_selected {
            let halo = Circle::new((kx, ky), 7.5);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(105, 240, 220, 55),
                None,
                &halo,
            );
        }
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            if is_selected {
                Color::from_rgb8(105, 240, 220)
            } else {
                Color::from_rgb8(140, 236, 255)
            },
            None,
            &diamond,
        );
    }

    let playhead_x = left
        + (f64::from(frame.min(duration_frames)) - timeline_start) / visible_frames.max(1.0)
            * plot_width;
    if playhead_x >= left && playhead_x <= right {
        draw_graph_playhead(scene, playhead_x, top, bottom);
    }
}

/// Draws the Graph Editor playhead with a contrast backing line and top cap.
fn draw_graph_playhead(scene: &mut Scene, playhead_x: f64, top: f64, bottom: f64) {
    let color = Color::from_rgb8(255, 116, 28);
    scene.stroke(
        &Stroke::new(3.0),
        Affine::IDENTITY,
        Color::from_rgba8(10, 12, 16, 160),
        None,
        &Line::new((playhead_x, top), (playhead_x, bottom)),
    );
    scene.stroke(
        &Stroke::new(1.5),
        Affine::IDENTITY,
        color,
        None,
        &Line::new((playhead_x, top), (playhead_x, bottom)),
    );
    let mut cap = BezPath::new();
    cap.move_to((playhead_x - 5.0, top));
    cap.line_to((playhead_x + 5.0, top));
    cap.line_to((playhead_x + 5.0, top + 4.0));
    cap.line_to((playhead_x, top + 9.0));
    cap.line_to((playhead_x - 5.0, top + 4.0));
    cap.close_path();
    scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &cap);
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(255, 232, 200, 210),
        None,
        &cap,
    );
}

fn companion_graph_channel(channel: GraphChannel) -> Option<GraphChannel> {
    match channel {
        GraphChannel::PositionX => Some(GraphChannel::PositionY),
        GraphChannel::PositionY => Some(GraphChannel::PositionX),
        GraphChannel::ScaleX => Some(GraphChannel::ScaleY),
        GraphChannel::ScaleY => Some(GraphChannel::ScaleX),
        GraphChannel::AnchorX => Some(GraphChannel::AnchorY),
        GraphChannel::AnchorY => Some(GraphChannel::AnchorX),
        _ => None,
    }
}
