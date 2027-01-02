use super::*;

#[path = "viewport_handle_hover.rs"]
mod viewport_handle_hover;

impl KagariStudio {
    pub(crate) fn draw_checkerboard_background(&self, scene: &mut Scene, frame: Rect) {
        if frame.width() <= 2.0 || frame.height() <= 2.0 {
            return;
        }
        scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &frame);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(26, 30, 38),
            None,
            &frame,
        );
        let cell = 12.0;
        let light = Color::from_rgb8(37, 43, 55);
        let cols = (frame.width() / cell).ceil() as usize;
        let rows = (frame.height() / cell).ceil() as usize;
        for row in 0..rows {
            let y0 = frame.y0 + row as f64 * cell;
            let y1 = (y0 + cell).min(frame.y1);
            for col in ((row % 2)..cols).step_by(2) {
                let x0 = frame.x0 + col as f64 * cell;
                let x1 = (x0 + cell).min(frame.x1);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    light,
                    None,
                    &Rect::new(x0, y0, x1, y1),
                );
            }
        }
        scene.pop_layer();
    }

    pub(crate) fn draw_thirds_guide_overlay(
        &self,
        scene: &mut Scene,
        frame: Rect,
        draw_width: f64,
        draw_height: f64,
    ) {
        let guide_color = Color::from_rgba8(96, 224, 255, 92);
        let power_color = Color::from_rgba8(255, 200, 96, 150);
        let x1 = frame.x0 + draw_width / 3.0;
        let x2 = frame.x0 + draw_width * (2.0 / 3.0);
        let y1 = frame.y0 + draw_height / 3.0;
        let y2 = frame.y0 + draw_height * (2.0 / 3.0);
        for (p0, p1) in [
            ((x1, frame.y0), (x1, frame.y1)),
            ((x2, frame.y0), (x2, frame.y1)),
            ((frame.x0, y1), (frame.x1, y1)),
            ((frame.x0, y2), (frame.x1, y2)),
        ] {
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                guide_color,
                None,
                &Line::new(p0, p1),
            );
        }
        for pt in [(x1, y1), (x2, y1), (x1, y2), (x2, y2)] {
            scene.stroke(
                &Stroke::new(1.2),
                Affine::IDENTITY,
                power_color,
                None,
                &Circle::new(pt, 4.0),
            );
        }
    }

    pub(crate) fn draw_viewport_status_hud(&self, scene: &mut Scene, x: f64, y: f64, width: f64) {
        if width < 120.0 {
            return;
        }
        let mut cursor_x = x + width - 10.0;
        let pill_y = y + 10.0;
        let mut draw_pill = |bg: Color, border: Color, glyph_kind: u8| {
            let w = 22.0;
            let h = 16.0;
            let px = cursor_x - w;
            let rect = RoundedRect::new(px, pill_y, cursor_x, pill_y + h, 4.0);
            scene.fill(Fill::NonZero, Affine::IDENTITY, bg, None, &rect);
            scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, border, None, &rect);
            let cx = px + w * 0.5;
            let cy = pill_y + h * 0.5;
            match glyph_kind {
                0 => {
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        border,
                        None,
                        &Circle::new((cx, cy), 3.6),
                    );
                }
                1 => {
                    scene.stroke(
                        &Stroke::new(1.2),
                        Affine::IDENTITY,
                        border,
                        None,
                        &Circle::new((cx, cy), 3.5),
                    );
                    scene.stroke(
                        &Stroke::new(1.2),
                        Affine::IDENTITY,
                        border,
                        None,
                        &Line::new((cx - 5.5, cy), (cx + 5.5, cy)),
                    );
                }
                2 => {
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        border,
                        None,
                        &Line::new((cx, pill_y + 3.0), (cx, pill_y + h - 3.0)),
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        border,
                        None,
                        &Circle::new((cx - 4.0, cy), 1.8),
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::WHITE,
                        None,
                        &Circle::new((cx + 4.0, cy), 1.8),
                    );
                }
                3 | 4 => {
                    let dir = if glyph_kind == 3 { 1.0 } else { -1.0 };
                    for offset in [-3.0, 2.5] {
                        let mut tri = BezPath::new();
                        tri.move_to((cx + offset - 2.5 * dir, cy - 3.5));
                        tri.line_to((cx + offset + 3.0 * dir, cy));
                        tri.line_to((cx + offset - 2.5 * dir, cy + 3.5));
                        tri.close_path();
                        scene.fill(Fill::NonZero, Affine::IDENTITY, border, None, &tri);
                    }
                }
                _ => {}
            }
            cursor_x = px - 5.0;
        };

        if self.viewport_split_wipe_enabled {
            draw_pill(
                Color::from_rgba8(14, 34, 48, 200),
                Color::from_rgb8(96, 224, 255),
                2,
            );
        }
        if self.viewport_exposure_ev.abs() > 0.01 {
            let border = if self.viewport_exposure_ev > 0.0 {
                Color::from_rgb8(255, 184, 88)
            } else {
                Color::from_rgb8(110, 178, 255)
            };
            draw_pill(Color::from_rgba8(24, 22, 18, 200), border, 1);
        }
        if self.viewport_channel_mode != "RGBA" {
            let border = match self.viewport_channel_mode.as_str() {
                "R" => Color::from_rgb8(255, 92, 92),
                "G" => Color::from_rgb8(82, 228, 128),
                "B" => Color::from_rgb8(88, 158, 255),
                "A" => Color::from_rgb8(235, 240, 248),
                "Zebra" => Color::from_rgb8(255, 214, 68),
                _ => Color::from_rgb8(180, 192, 210),
            };
            draw_pill(Color::from_rgba8(18, 22, 30, 200), border, 0);
        }
        if self.shuttle_speed.abs() > 0.01 {
            draw_pill(
                Color::from_rgba8(38, 26, 14, 200),
                Color::from_rgb8(245, 140, 75),
                if self.shuttle_speed > 0.0 { 3 } else { 4 },
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_viewport_monitor_hud(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    fps: u32,
    comp_width: u32,
    comp_height: u32,
    zoom: &str,
) {
    if width < 220.0 || height < 80.0 {
        return;
    }
    let tc = format_timecode(frame, fps.max(1));
    let label = format!("{tc} · {comp_width}×{comp_height} · {zoom}");
    let hud_w = (label.chars().count() as f64 * 6.5 + 16.0).min(width - 20.0);
    let hx0 = x + width - hud_w - 10.0;
    let hy0 = y + height - 30.0;
    let rect = RoundedRect::new(hx0, hy0, hx0 + hud_w, hy0 + 20.0, 4.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(12, 15, 20, 185),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(64, 76, 96, 150),
        None,
        &rect,
    );
    context.draw_text(
        scene,
        bounds,
        &label,
        hx0 + 8.0,
        hy0 + 3.5,
        10.5,
        Color::from_rgb8(210, 222, 240),
        None,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_viewport_snap_guides(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    mapping: (f64, f64, f64, f64),
    snap_x: Option<crate::ame_studio_viewport_gizmos::SnapGuide>,
    snap_y: Option<crate::ame_studio_viewport_gizmos::SnapGuide>,
) {
    if snap_x.is_none() && snap_y.is_none() {
        return;
    }
    let (left, top, scale_x, scale_y) = mapping;
    let glow = Color::from_rgba8(64, 196, 255, 70);
    let core = Color::from_rgba8(96, 218, 255, 235);
    let gx = snap_x
        .map(|g| x + left + f64::from(g.coord) * scale_x)
        .filter(|&cx| cx >= x && cx <= x + width);
    let gy = snap_y
        .map(|g| y + top + f64::from(g.coord) * scale_y)
        .filter(|&cy| cy >= y && cy <= y + height);
    if let Some(cx) = gx {
        let line = vello::kurbo::Line::new((cx, y), (cx, y + height));
        scene.stroke(&Stroke::new(3.0), Affine::IDENTITY, glow, None, &line);
        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, core, None, &line);
    }
    if let Some(cy) = gy {
        let line = vello::kurbo::Line::new((x, cy), (x + width, cy));
        scene.stroke(&Stroke::new(3.0), Affine::IDENTITY, glow, None, &line);
        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, core, None, &line);
    }
    if let (Some(cx), Some(cy)) = (gx, gy) {
        let ring = vello::kurbo::Circle::new((cx, cy), 5.0);
        scene.stroke(&Stroke::new(1.5), Affine::IDENTITY, core, None, &ring);
    }
}

impl KagariStudio {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_viewport_drag_hud(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let comp = self.project_model.active_composition();
        let Some(layer) = comp.layers.iter().find(|l| l.id == layer_id) else {
            return;
        };
        let hud_label = if self.viewport_rotation_drag.is_some() {
            let rot = layer.transform.rotation.evaluate(self.current_frame);
            if let Some(mapping) = self.viewport_mapping {
                let gizmo = crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                    comp,
                    layer,
                    self.current_frame,
                    mapping,
                );
                let ax = x + gizmo.anchor.0;
                let ay = y + gizmo.anchor.1;
                let hx = x + gizmo.rotation_handle.0;
                let hy = y + gizmo.rotation_handle.1;
                let radius = (hx - ax).hypot(hy - ay).clamp(26.0, 96.0);
                let ring = vello::kurbo::Circle::new((ax, ay), radius);
                scene.stroke(
                    &Stroke::new(1.0),
                    Affine::IDENTITY,
                    Color::from_rgba8(96, 218, 255, 90),
                    None,
                    &ring,
                );
                // 0-degree reference ray (upward) & current angle ray
                let ref_ray = vello::kurbo::Line::new((ax, ay), (ax, ay - radius));
                let cur_angle = f64::from(rot).to_radians();
                let end_x = ax + radius * cur_angle.sin();
                let end_y = ay - radius * cur_angle.cos();
                let cur_ray = vello::kurbo::Line::new((ax, ay), (end_x, end_y));
                scene.stroke(
                    &Stroke::new(1.0),
                    Affine::IDENTITY,
                    Color::from_rgba8(180, 200, 230, 140),
                    None,
                    &ref_ray,
                );
                scene.stroke(
                    &Stroke::new(1.5),
                    Affine::IDENTITY,
                    Color::from_rgba8(96, 218, 255, 230),
                    None,
                    &cur_ray,
                );
                if cur_angle.abs() > 1e-3 {
                    let sweep = cur_angle.clamp(-std::f64::consts::TAU, std::f64::consts::TAU);
                    let arc = vello::kurbo::Arc::new(
                        (ax, ay),
                        (radius, radius),
                        -std::f64::consts::FRAC_PI_2,
                        sweep,
                        0.0,
                    );
                    let mut wedge = vello::kurbo::BezPath::new();
                    wedge.move_to((ax, ay));
                    wedge.line_to((ax, ay - radius));
                    use vello::kurbo::Shape as _;
                    for el in arc.path_elements(0.1) {
                        wedge.push(el);
                    }
                    wedge.close_path();
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::from_rgba8(80, 180, 255, 42),
                        None,
                        &wedge,
                    );
                }
            }
            let snapped_45 = ((rot / 45.0).round() * 45.0 - rot).abs() < 0.5;
            if snapped_45 {
                format!("R: {:.1}°  · SNAP", rot)
            } else {
                format!("R: {:.1}°", rot)
            }
        } else if self.viewport_anchor_drag.is_some() {
            let a = layer.transform.anchor_point.evaluate(self.current_frame);
            let p = layer.transform.position.evaluate(self.current_frame);
            if let Some(mapping) = self.viewport_mapping {
                let gizmo = crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                    comp,
                    layer,
                    self.current_frame,
                    mapping,
                );
                let ax = x + gizmo.anchor.0;
                let ay = y + gizmo.anchor.1;
                let guide = Color::from_rgba8(255, 178, 104, 150);
                scene.stroke(
                    &Stroke::new(1.0),
                    Affine::IDENTITY,
                    guide,
                    None,
                    &Line::new((x + 12.0, ay), (x + width - 12.0, ay)),
                );
                scene.stroke(
                    &Stroke::new(1.0),
                    Affine::IDENTITY,
                    guide,
                    None,
                    &Line::new((ax, y + 38.0), (ax, y + height - 12.0)),
                );
            }
            format!("A: {:.1}, {:.1}  (P: {:.0}, {:.0})", a[0], a[1], p[0], p[1])
        } else if self.viewport_scale_drag.is_some() {
            let s = layer.transform.scale.evaluate(self.current_frame);
            let base = layer.bounding_size();
            let px_w = (f64::from(base[0]) * f64::from(s[0].abs()) / 100.0).round();
            let px_h = (f64::from(base[1]) * f64::from(s[1].abs()) / 100.0).round();
            if let Some(mapping) = self.viewport_mapping {
                let gizmo = crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                    comp,
                    layer,
                    self.current_frame,
                    mapping,
                );
                let c = gizmo.corners;
                let diag1 =
                    vello::kurbo::Line::new((x + c[0].0, y + c[0].1), (x + c[2].0, y + c[2].1));
                let diag2 =
                    vello::kurbo::Line::new((x + c[1].0, y + c[1].1), (x + c[3].0, y + c[3].1));
                let guide_col = Color::from_rgba8(96, 218, 255, 110);
                scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, guide_col, None, &diag1);
                scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, guide_col, None, &diag2);
            }
            format!(
                "S: {:.0}% × {:.0}%  ({:.0} × {:.0} px)",
                s[0], s[1], px_w, px_h
            )
        } else {
            let p = layer.transform.position.evaluate(self.current_frame);
            let guides = crate::ame_studio_viewport_gizmos::viewport_snap_guides(
                comp,
                self.current_frame,
                Some(layer_id),
            );
            let snap_x = guides
                .0
                .iter()
                .filter(|g| (p[0] - g.coord).abs() < 0.5)
                .min_by_key(|g| g.priority)
                .copied();
            let snap_y = guides
                .1
                .iter()
                .filter(|g| (p[1] - g.coord).abs() < 0.5)
                .min_by_key(|g| g.priority)
                .copied();
            if let Some(mapping) = self.viewport_mapping {
                draw_viewport_snap_guides(scene, x, y, width, height, mapping, snap_x, snap_y);
            }
            let mut hud = format!("X: {:.0}   Y: {:.0}", p[0], p[1]);
            if let Some((gx, gy)) = snap_x.zip(snap_y) {
                hud.push_str(&format!("  · SNAP {}/{}", gx.label, gy.label));
            } else if let Some(g) = snap_x.or(snap_y) {
                hud.push_str(&format!("  · SNAP {}", g.label));
            }
            if let Some((_, start, _)) = &self.viewport_drag {
                hud.push_str(&format!(
                    "  · Δ{:+.0},{:+.0}",
                    p[0] - start[0],
                    p[1] - start[1]
                ));
            }
            if self.viewport_drag_fine {
                hud.push_str("  · FINE 0.2x");
            }
            hud
        };
        let hud_w = (hud_label.len() as f64 * 7.2 + 18.0).max(92.0);
        let hud_rect = RoundedRect::new(x + 12.0, y + 12.0, x + 12.0 + hud_w, y + 34.0, 5.0);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(14, 17, 22, 225),
            None,
            &hud_rect,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(80, 160, 255, 185),
            None,
            &hud_rect,
        );
        context.draw_text(
            scene,
            bounds,
            &hud_label,
            x + 21.0,
            y + 16.0,
            12.0,
            Color::from_rgb8(236, 242, 250),
            None,
        );
    }

}
/// Soft radial-like falloff behind the composition monitor so the stage reads as a lit
/// room rather than a flat black rectangle. Pure geometry: zero ViewTree nodes and
/// negligible GPU cost.
pub(crate) fn draw_studio_backdrop(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) {
    for i in 0..12u32 {
        let t = f64::from(i) / 12.0;
        let w = width * (0.99 - t * 0.74);
        let h = height * (0.99 - t * 0.74);
        if w <= 0.0 || h <= 0.0 {
            break;
        }
        let vx = x + (width - w) * 0.5;
        let vy = y + (height - h) * 0.5;
        let alpha = (1.4 + (1.0 - t) * 2.5).round() as u8;
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(25, 33, 48, alpha),
            None,
            &RoundedRect::new(vx, vy, vx + w, vy + h, (52.0 - t * 30.0).max(6.0)),
        );
    }
}

/// Contact-shadow halo, crisp monitor hairline and corner registration marks that
/// frame the rendered composition like a calibrated monitor on a grading desk.
pub(crate) fn draw_monitor_stage_frame(scene: &mut Scene, frame: &Rect) {
    for (spread, alpha) in [(3.0_f64, 44u8), (7.0, 30), (12.0, 20), (18.0, 11)] {
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(0, 0, 0, alpha),
            None,
            &RoundedRect::new(
                frame.x0 - spread,
                frame.y0 - spread * 0.6 + 2.0,
                frame.x1 + spread,
                frame.y1 + spread + 2.0,
                4.0 + spread * 0.5,
            ),
        );
    }
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(92, 110, 138, 175),
        None,
        frame,
    );
    let m = 9.0;
    let off = 5.5;
    let mark = Color::from_rgba8(150, 170, 200, 150);
    for (cx, cy, sx, sy) in [
        (frame.x0, frame.y0, -1.0, -1.0),
        (frame.x1, frame.y0, 1.0, -1.0),
        (frame.x0, frame.y1, -1.0, 1.0),
        (frame.x1, frame.y1, 1.0, 1.0),
    ] {
        let ox = cx + sx * off;
        let oy = cy + sy * off;
        scene.stroke(
            &Stroke::new(1.2),
            Affine::IDENTITY,
            mark,
            None,
            &Line::new((ox, oy + sy * m), (ox, oy)),
        );
        scene.stroke(
            &Stroke::new(1.2),
            Affine::IDENTITY,
            mark,
            None,
            &Line::new((ox, oy), (ox + sx * m, oy)),
        );
    }
}

/// Cache key for the viewport cursor coordinate pill glyphs.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CursorCoordKey {
    cx: i32,
    cy: i32,
    scale: u32,
}

/// Subtle pro-monitor cursor readout: a 4-arm crosshair follows the pointer and
/// a bottom-left pill shows the composition pixel coordinate under the cursor.
/// Glyphs are cached per coordinate so hovering stays cheap.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_viewport_cursor_readout(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    hover_pos: Option<[f64; 2]>,
    mapping: Option<(f64, f64, f64, f64)>,
    comp_width: u32,
    comp_height: u32,
) {
    let (Some([hx, hy]), Some((map_left, map_top, scale_x, scale_y))) = (hover_pos, mapping) else {
        return;
    };
    if width < 220.0 || height < 80.0 || scale_x <= 0.01 || scale_y <= 0.01 {
        return;
    }
    let cx = (hx - map_left) / scale_x;
    let cy = (hy - map_top) / scale_y;
    if cx < 0.0 || cy < 0.0 || cx > f64::from(comp_width) || cy > f64::from(comp_height) {
        return;
    }
    let sx = x + hx;
    let sy = y + hy;
    let gap = 6.0;
    let arm = 4.0;
    let stroke = Stroke::new(1.0);
    let col = Color::from_rgba8(120, 210, 255, 155);
    for line in [
        Line::new((sx - gap - arm, sy), (sx - gap, sy)),
        Line::new((sx + gap, sy), (sx + gap + arm, sy)),
        Line::new((sx, sy - gap - arm), (sx, sy - gap)),
        Line::new((sx, sy + gap), (sx, sy + gap + arm)),
    ] {
        scene.stroke(&stroke, Affine::IDENTITY, col, None, &line);
    }
    let cx_i = cx.round().clamp(0.0, f64::from(comp_width)) as i32;
    let cy_i = cy.round().clamp(0.0, f64::from(comp_height)) as i32;
    let key = CursorCoordKey {
        cx: cx_i,
        cy: cy_i,
        scale: bounds.scale_factor.to_bits(),
    };
    let pill_w = 96.0;
    let pill_h = 20.0;
    let px = x + 10.0;
    let py = y + height - 30.0;
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 4.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(12, 15, 20, 185),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(64, 76, 96, 150),
        None,
        &rect,
    );
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<CursorCoordKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(128)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 128 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        let label = format!("X {cx_i}  Y {cy_i}");
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            10.5,
            Color::from_rgb8(186, 224, 250),
            None,
        );
        cache.insert(key, scratch);
    }
    scene.append(cache.get(&key).unwrap(), Some(Affine::translate((px + 8.0, py + 3.5))));
}
