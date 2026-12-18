use super::*;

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
    comp_width: u32,
    comp_height: u32,
    snap_x: bool,
    snap_y: bool,
) {
    if !snap_x && !snap_y {
        return;
    }
    let (left, top, scale_x, scale_y) = mapping;
    let cx = x + left + f64::from(comp_width) * 0.5 * scale_x;
    let cy = y + top + f64::from(comp_height) * 0.5 * scale_y;
    let glow = Color::from_rgba8(64, 196, 255, 70);
    let core = Color::from_rgba8(96, 218, 255, 235);
    if snap_x && cx >= x && cx <= x + width {
        let line = vello::kurbo::Line::new((cx, y), (cx, y + height));
        scene.stroke(&Stroke::new(3.0), Affine::IDENTITY, glow, None, &line);
        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, core, None, &line);
    }
    if snap_y && cy >= y && cy <= y + height {
        let line = vello::kurbo::Line::new((x, cy), (x + width, cy));
        scene.stroke(&Stroke::new(3.0), Affine::IDENTITY, glow, None, &line);
        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, core, None, &line);
    }
    if snap_x && snap_y {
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
            let snap_x = (p[0] - comp.width as f32 * 0.5).abs() < 0.5;
            let snap_y = (p[1] - comp.height as f32 * 0.5).abs() < 0.5;
            if let Some(mapping) = self.viewport_mapping {
                draw_viewport_snap_guides(
                    scene,
                    x,
                    y,
                    width,
                    height,
                    mapping,
                    comp.width,
                    comp.height,
                    snap_x,
                    snap_y,
                );
            }
            if snap_x || snap_y {
                format!("X: {:.0}   Y: {:.0}  · SNAP", p[0], p[1])
            } else {
                format!("X: {:.0}   Y: {:.0}", p[0], p[1])
            }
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
