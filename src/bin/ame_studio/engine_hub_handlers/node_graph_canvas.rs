use super::*;

impl KagariStudio {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_node_graph_canvas(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let bg = Rect::new(x, y, x + width, y + height);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(11, 13, 18),
            None,
            &bg,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgb8(36, 42, 54),
            None,
            &bg,
        );
        let grid_col = Color::from_rgba8(28, 33, 44, 140);
        let mut gx = x + 24.0;
        while gx < x + width - 1.0 {
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                grid_col,
                None,
                &Line::new((gx, y), (gx, y + height)),
            );
            gx += 24.0;
        }
        let mut gy = y + 24.0;
        while gy < y + height - 1.0 {
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                grid_col,
                None,
                &Line::new((x, gy), (x + width, gy)),
            );
            gy += 24.0;
        }

        let rects = self.node_graph_layout_rects(x, y, width, height);
        let rect_map: std::collections::HashMap<u64, Rect> = rects.iter().copied().collect();

        for (group_name, member_ids) in &self.node_graph_groups {
            let mut gx0 = f64::INFINITY;
            let mut gy0 = f64::INFINITY;
            let mut gx1 = f64::NEG_INFINITY;
            let mut gy1 = f64::NEG_INFINITY;
            for id in member_ids {
                if let Some(r) = rect_map.get(id) {
                    gx0 = gx0.min(r.x0 - 12.0);
                    gy0 = gy0.min(r.y0 - 20.0);
                    gx1 = gx1.max(r.x1 + 12.0);
                    gy1 = gy1.max(r.y1 + 10.0);
                }
            }
            if gx0.is_finite() && gx1 > gx0 {
                let gbox = RoundedRect::new(gx0, gy0, gx1, gy1, 8.0);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(64, 86, 138, 36),
                    None,
                    &gbox,
                );
                scene.stroke(
                    &Stroke::new(1.2),
                    Affine::IDENTITY,
                    Color::from_rgba8(116, 148, 220, 120),
                    None,
                    &gbox,
                );
                context.draw_text(
                    scene,
                    bounds,
                    group_name,
                    gx0 + 8.0,
                    gy0 + 4.0,
                    9.5,
                    Color::from_rgb8(172, 198, 245),
                    None,
                );
            }
        }

        for edge in &self.compositor_graph.edges {
            if let (Some(r0), Some(r1)) = (rect_map.get(&edge.from), rect_map.get(&edge.to)) {
                let p0 = (r0.x1, (r0.y0 + r0.y1) * 0.5);
                let p1 = (r1.x0, (r1.y0 + r1.y1) * 0.5);
                let dx = ((p1.0 - p0.0) * 0.45).max(16.0);
                let mut wire = BezPath::new();
                wire.move_to(p0);
                wire.curve_to((p0.0 + dx, p0.1), (p1.0 - dx, p1.1), p1);
                let edge_active = self.node_graph_selected_id == Some(edge.from)
                    || self.node_graph_selected_id == Some(edge.to);
                let (wire_col, glow_col) = if edge_active {
                    (
                        Color::from_rgb8(255, 204, 102),
                        Color::from_rgba8(255, 204, 102, 46),
                    )
                } else {
                    (
                        Color::from_rgb8(96, 188, 255),
                        Color::from_rgba8(96, 188, 255, 36),
                    )
                };
                scene.stroke(&Stroke::new(4.5), Affine::IDENTITY, glow_col, None, &wire);
                scene.stroke(&Stroke::new(1.8), Affine::IDENTITY, wire_col, None, &wire);
                let mid = ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5);
                let mut arrow = BezPath::new();
                arrow.move_to((mid.0 - 3.5, mid.1 - 3.0));
                arrow.line_to((mid.0 + 3.5, mid.1));
                arrow.line_to((mid.0 - 3.5, mid.1 + 3.0));
                arrow.close_path();
                scene.fill(Fill::NonZero, Affine::IDENTITY, wire_col, None, &arrow);
            }
        }

        for (id, rect) in &rects {
            let Some(node) = self.compositor_graph.nodes.get(id) else {
                continue;
            };
            let selected = self.node_graph_selected_id == Some(*id);
            let accent = match node.kind {
                kagari_vfx::core::compositor_node_graph::NodeKind::MediaIn => {
                    Color::from_rgb8(45, 195, 220)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::ColorWheelGrade(_) => {
                    Color::from_rgb8(245, 168, 52)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::ProKeyer(_) => {
                    Color::from_rgb8(64, 212, 128)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::GaussianBlur { .. } => {
                    Color::from_rgb8(90, 148, 250)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::Transform2D { .. } => {
                    Color::from_rgb8(178, 118, 250)
                }
                #[cfg(feature = "wgpu")]
                kagari_vfx::core::compositor_node_graph::NodeKind::SapphireOptical(_) => {
                    Color::from_rgb8(255, 198, 64)
                }
                #[cfg(feature = "wgpu")]
                kagari_vfx::core::compositor_node_graph::NodeKind::SaberBeam { .. } => {
                    Color::from_rgb8(56, 232, 255)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::DeepMerge { .. } => {
                    Color::from_rgb8(92, 225, 198)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::OpenFx { .. }
                | kagari_vfx::core::compositor_node_graph::NodeKind::Frei0r { .. } => {
                    Color::from_rgb8(255, 132, 86)
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::MediaOut => {
                    Color::from_rgb8(236, 86, 118)
                }
                _ => Color::from_rgb8(140, 150, 168),
            };
            if selected {
                let glow = RoundedRect::from_rect(
                    Rect::new(rect.x0 - 3.0, rect.y0 - 3.0, rect.x1 + 3.0, rect.y1 + 3.0),
                    8.0,
                );
                scene.stroke(
                    &Stroke::new(2.5),
                    Affine::IDENTITY,
                    Color::from_rgba8(255, 224, 102, 72),
                    None,
                    &glow,
                );
            }
            let shadow = RoundedRect::from_rect(
                Rect::new(rect.x0 + 2.0, rect.y0 + 3.0, rect.x1 + 2.0, rect.y1 + 3.0),
                6.0,
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(0, 0, 0, 110),
                None,
                &shadow,
            );
            let bypassed = self.node_graph_bypassed_ids.contains(id);
            let card = RoundedRect::from_rect(*rect, 6.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if bypassed {
                    Color::from_rgb8(17, 19, 24)
                } else {
                    Color::from_rgb8(24, 28, 36)
                },
                None,
                &card,
            );
            let header = RoundedRect::from_rect(
                Rect::new(rect.x0, rect.y0, rect.x1, (rect.y0 + 10.0).min(rect.y1)),
                6.0,
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if bypassed {
                    Color::from_rgb8(82, 88, 102)
                } else {
                    accent
                },
                None,
                &header,
            );
            scene.stroke(
                &Stroke::new(if selected { 2.0 } else { 1.0 }),
                Affine::IDENTITY,
                if selected {
                    Color::from_rgb8(255, 224, 102)
                } else {
                    Color::from_rgb8(58, 66, 82)
                },
                None,
                &card,
            );
            context.draw_text(
                scene,
                bounds,
                &node.label,
                rect.x0 + 8.0,
                rect.y0 + 13.0,
                11.0,
                if bypassed {
                    Color::from_rgb8(140, 148, 162)
                } else {
                    Color::from_rgb8(232, 238, 248)
                },
                None,
            );
            if bypassed {
                scene.stroke(
                    &Stroke::new(1.5),
                    Affine::IDENTITY,
                    Color::from_rgba8(239, 68, 68, 175),
                    None,
                    &Line::new(
                        (rect.x0 + 4.0, rect.y1 - 4.0),
                        (rect.x1 - 4.0, rect.y0 + 12.0),
                    ),
                );
                context.draw_text(
                    scene,
                    bounds,
                    "BYPASS",
                    rect.x0 + 8.0,
                    rect.y1 - 24.0,
                    8.0,
                    Color::from_rgb8(248, 113, 113),
                    None,
                );
            }
            if rect.width() >= 76.0 {
                let v1_on = self.node_graph_viewer_1 == Some(*id);
                let v2_on = self.node_graph_viewer_2 == Some(*id);
                for (slot_idx, (on, tag, active_col)) in [
                    (v1_on, "1", Color::from_rgb8(72, 212, 245)),
                    (v2_on, "2", Color::from_rgb8(245, 168, 66)),
                ]
                .into_iter()
                .enumerate()
                {
                    let bx = rect.x1 - 28.0 + slot_idx as f64 * 12.0;
                    let by = rect.y0 + 13.0;
                    let brect = RoundedRect::new(bx, by, bx + 10.0, by + 11.0, 2.0);
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        if on {
                            active_col
                        } else {
                            Color::from_rgb8(34, 38, 48)
                        },
                        None,
                        &brect,
                    );
                    context.draw_text(
                        scene,
                        bounds,
                        tag,
                        bx + 2.5,
                        by + 0.5,
                        8.5,
                        if on {
                            Color::from_rgb8(12, 16, 22)
                        } else {
                            Color::from_rgb8(128, 138, 156)
                        },
                        None,
                    );
                }
            }
            if rect.height() >= 44.0 {
                let param_summary = match &node.kind {
                    kagari_vfx::core::compositor_node_graph::NodeKind::MediaIn => "SRC".to_string(),
                    kagari_vfx::core::compositor_node_graph::NodeKind::MediaOut => {
                        "OUT".to_string()
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::ColorWheelGrade(p) => {
                        format!("G {:.2}", p.gain[3])
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::ProKeyer(_) => {
                        "Keyer".to_string()
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::GaussianBlur { radius } => {
                        format!("r={radius:.1}px")
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::Transform2D {
                        scale,
                        ..
                    } => {
                        format!("{:.0}%", scale[0] * 100.0)
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::DeepMerge { .. } => {
                        "Deep".to_string()
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::OverMerge => {
                        "Over".to_string()
                    }
                    kagari_vfx::core::compositor_node_graph::NodeKind::OpenFx {
                        plugin_name,
                        ..
                    }
                    | kagari_vfx::core::compositor_node_graph::NodeKind::Frei0r {
                        plugin_name,
                        ..
                    } => plugin_name.chars().take(12).collect(),
                    #[cfg(feature = "wgpu")]
                    kagari_vfx::core::compositor_node_graph::NodeKind::SapphireOptical(_) => {
                        "Optical".to_string()
                    }
                    #[cfg(feature = "wgpu")]
                    kagari_vfx::core::compositor_node_graph::NodeKind::SaberBeam { .. } => {
                        "Saber".to_string()
                    }
                    _ => String::new(),
                };
                if !param_summary.is_empty() {
                    context.draw_text(
                        scene,
                        bounds,
                        &param_summary,
                        rect.x0 + 8.0,
                        rect.y1 - 15.0,
                        9.5,
                        Color::from_rgb8(148, 176, 212),
                        None,
                    );
                }
            }
            let cy = (rect.y0 + rect.y1) * 0.5;
            let drag_target = self
                .node_graph_drag_wire
                .is_some_and(|(from_id, _, _)| from_id != *id);
            let in_port = Circle::new((rect.x0, cy), if drag_target { 5.2 } else { 3.8 });
            let in_color = if drag_target {
                Color::from_rgb8(96, 232, 255)
            } else {
                Color::from_rgb8(116, 178, 224)
            };
            scene.fill(Fill::NonZero, Affine::IDENTITY, in_color, None, &in_port);
            scene.stroke(
                &Stroke::new(1.1),
                Affine::IDENTITY,
                Color::from_rgb8(11, 13, 18),
                None,
                &in_port,
            );
            if drag_target {
                scene.stroke(
                    &Stroke::new(1.5),
                    Affine::IDENTITY,
                    Color::from_rgba8(96, 232, 255, 160),
                    None,
                    &Circle::new((rect.x0, cy), 7.5),
                );
            }
            let out_port = Circle::new((rect.x1, cy), 3.8);
            scene.fill(Fill::NonZero, Affine::IDENTITY, accent, None, &out_port);
            scene.stroke(
                &Stroke::new(1.1),
                Affine::IDENTITY,
                Color::from_rgb8(11, 13, 18),
                None,
                &out_port,
            );

            // Draw crisp node-type vector glyph inside the node card
            let cx = (rect.x0 + rect.x1) * 0.5;
            let gy = cy + 4.0;
            match node.kind {
                kagari_vfx::core::compositor_node_graph::NodeKind::MediaIn => {
                    let mut p = BezPath::new();
                    p.move_to((cx - 5.0, gy - 6.0));
                    p.line_to((cx + 6.0, gy));
                    p.line_to((cx - 5.0, gy + 6.0));
                    p.close_path();
                    scene.fill(Fill::NonZero, Affine::IDENTITY, accent, None, &p);
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::ColorWheelGrade(_) => {
                    scene.stroke(
                        &Stroke::new(1.8),
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx, gy), 7.0),
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx + 2.5, gy - 1.5), 2.2),
                    );
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::GaussianBlur { .. } => {
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx, gy), 7.5),
                    );
                    scene.stroke(
                        &Stroke::new(1.2),
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx, gy), 4.0),
                    );
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::ProKeyer(_) => {
                    let mut p = BezPath::new();
                    p.move_to((cx, gy - 7.0));
                    p.line_to((cx + 7.0, gy));
                    p.line_to((cx, gy + 7.0));
                    p.line_to((cx - 7.0, gy));
                    p.close_path();
                    scene.stroke(&Stroke::new(1.6), Affine::IDENTITY, accent, None, &p);
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::MediaOut => {
                    let mon = RoundedRect::from_rect(
                        Rect::new(cx - 8.0, gy - 5.5, cx + 8.0, gy + 5.5),
                        2.0,
                    );
                    scene.stroke(&Stroke::new(1.6), Affine::IDENTITY, accent, None, &mon);
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::Transform2D { .. } => {
                    let bx = Rect::new(cx - 6.0, gy - 5.0, cx + 6.0, gy + 5.0);
                    scene.stroke(&Stroke::new(1.4), Affine::IDENTITY, accent, None, &bx);
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx, gy), 1.8),
                    );
                }
                kagari_vfx::core::compositor_node_graph::NodeKind::DeepMerge { .. } => {
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx - 3.0, gy), 4.5),
                    );
                    scene.stroke(
                        &Stroke::new(1.4),
                        Affine::IDENTITY,
                        accent,
                        None,
                        &Circle::new((cx + 3.0, gy), 4.5),
                    );
                }
                _ => {
                    let mut p = BezPath::new();
                    p.move_to((cx - 7.0, gy));
                    p.line_to((cx + 7.0, gy));
                    p.move_to((cx, gy - 6.0));
                    p.line_to((cx, gy + 6.0));
                    scene.stroke(&Stroke::new(1.6), Affine::IDENTITY, accent, None, &p);
                }
            }
        }
        if let Some((_, p0, p1)) = self.node_graph_drag_wire {
            let dx = ((p1.0 - p0.0).abs() * 0.45).max(16.0);
            let mut drag_bez = BezPath::new();
            drag_bez.move_to(p0);
            drag_bez.curve_to((p0.0 + dx, p0.1), (p1.0 - dx, p1.1), p1);
            scene.stroke(
                &Stroke::new(2.5),
                Affine::IDENTITY,
                Color::from_rgb8(255, 168, 56),
                None,
                &drag_bez,
            );
        }
        if width >= 260.0 && height >= 180.0 && !rects.is_empty() {
            let mm_w = 116.0;
            let mm_h = 72.0;
            let mm_x = x + width - mm_w - 10.0;
            let mm_y = y + height - mm_h - 10.0;
            let mm_bg = RoundedRect::new(mm_x, mm_y, mm_x + mm_w, mm_y + mm_h, 5.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(12, 15, 22, 205),
                None,
                &mm_bg,
            );
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgba8(64, 76, 98, 180),
                None,
                &mm_bg,
            );
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (x, y, x + width, y + height);
            for (_, r) in &rects {
                min_x = min_x.min(r.x0 - 20.0);
                min_y = min_y.min(r.y0 - 20.0);
                max_x = max_x.max(r.x1 + 20.0);
                max_y = max_y.max(r.y1 + 20.0);
            }
            let span_x = (max_x - min_x).max(1.0);
            let span_y = (max_y - min_y).max(1.0);
            let inner_x = mm_x + 6.0;
            let inner_y = mm_y + 6.0;
            let inner_w = mm_w - 12.0;
            let inner_h = mm_h - 12.0;
            for (id, r) in &rects {
                let nx0 = inner_x + (r.x0 - min_x) / span_x * inner_w;
                let ny0 = inner_y + (r.y0 - min_y) / span_y * inner_h;
                let nx1 = (inner_x + (r.x1 - min_x) / span_x * inner_w).max(nx0 + 4.0);
                let ny1 = (inner_y + (r.y1 - min_y) / span_y * inner_h).max(ny0 + 3.0);
                let nrect = RoundedRect::new(nx0, ny0, nx1, ny1, 1.5);
                let col = if self.node_graph_selected_id == Some(*id) {
                    Color::from_rgb8(255, 224, 102)
                } else {
                    Color::from_rgba8(96, 178, 245, 210)
                };
                scene.fill(Fill::NonZero, Affine::IDENTITY, col, None, &nrect);
            }
            let vx0 = inner_x + (x - min_x) / span_x * inner_w;
            let vy0 = inner_y + (y - min_y) / span_y * inner_h;
            let vx1 = inner_x + (x + width - min_x) / span_x * inner_w;
            let vy1 = inner_y + (y + height - min_y) / span_y * inner_h;
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgba8(220, 232, 248, 120),
                None,
                &Rect::new(vx0, vy0, vx1, vy1),
            );
        }
        self.draw_node_graph_feedback(scene, context, bounds, x, y, width, height);
    }

    pub(crate) fn handle_node_graph_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        let Some((x, y, width, height)) = self.node_graph_bounds else {
            return false;
        };
        let px = event.x + x;
        let py = event.y + y;
        let rects = self.node_graph_layout_rects(x, y, width, height);
        let hover = if matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        ) {
            None
        } else {
            self.node_graph_hit(px, py)
        };
        let hover_changed = hover != self.node_graph_hover;
        self.node_graph_hover = hover;

        match event.phase {
            CanvasPointerPhase::Down => {
                if event.button == Some(ame_ui::event::PointerButton::Middle) || event.space_pressed
                {
                    self.node_graph_pan_drag = Some((self.node_graph_pan, [px, py]));
                    return true;
                }
                if width >= 260.0 && height >= 180.0 && !rects.is_empty() {
                    let mm_w = 116.0;
                    let mm_h = 72.0;
                    let mm_x = x + width - mm_w - 10.0;
                    let mm_y = y + height - mm_h - 10.0;
                    if Rect::new(mm_x, mm_y, mm_x + mm_w, mm_y + mm_h).contains((px, py)) {
                        let (mut min_x, mut min_y, mut max_x, mut max_y) =
                            (x, y, x + width, y + height);
                        for (_, r) in &rects {
                            min_x = min_x.min(r.x0 - 20.0);
                            min_y = min_y.min(r.y0 - 20.0);
                            max_x = max_x.max(r.x1 + 20.0);
                            max_y = max_y.max(r.y1 + 20.0);
                        }
                        let nx = ((px - (mm_x + 6.0)) / (mm_w - 12.0)).clamp(0.0, 1.0);
                        let ny = ((py - (mm_y + 6.0)) / (mm_h - 12.0)).clamp(0.0, 1.0);
                        let target_x = min_x + nx * (max_x - min_x);
                        let target_y = min_y + ny * (max_y - min_y);
                        self.node_graph_pan[0] += (x + width * 0.5) - target_x;
                        self.node_graph_pan[1] += (y + height * 0.5) - target_y;
                        return true;
                    }
                }
                for &(id, rect) in &rects {
                    let cy = (rect.y0 + rect.y1) * 0.5;
                    let dx = px - rect.x1;
                    let dy = py - cy;
                    if dx * dx + dy * dy <= 100.0 {
                        self.node_graph_drag_wire = Some((id, (rect.x1, cy), (px, py)));
                        self.node_graph_selected_id = Some(id);
                        self.node_graph_status = format!("ノード #{id} から結線ドラッグ中...");
                        let _ = self.sync_bindings();
                        return true;
                    }
                }
                for &(id, rect) in &rects {
                    if rect.contains((px, py)) {
                        self.node_graph_selected_id = Some(id);
                        if rect.width() >= 76.0 && py >= rect.y0 + 10.0 && py <= rect.y0 + 27.0 {
                            let b1 = Rect::new(
                                rect.x1 - 28.0,
                                rect.y0 + 12.0,
                                rect.x1 - 17.0,
                                rect.y0 + 25.0,
                            );
                            let b2 = Rect::new(
                                rect.x1 - 16.0,
                                rect.y0 + 12.0,
                                rect.x1 - 5.0,
                                rect.y0 + 25.0,
                            );
                            if b1.contains((px, py)) {
                                self.node_graph_viewer_1 = if self.node_graph_viewer_1 == Some(id) {
                                    None
                                } else {
                                    Some(id)
                                };
                                self.preview_revision = self.preview_revision.wrapping_add(1);
                                self.preview_cache.clear();
                                self.node_graph_status =
                                    format!("Viewer 1 割り当て: {:?}", self.node_graph_viewer_1);
                                let _ = self.sync_bindings();
                                return true;
                            }
                            if b2.contains((px, py)) {
                                self.node_graph_viewer_2 = if self.node_graph_viewer_2 == Some(id) {
                                    None
                                } else {
                                    Some(id)
                                };
                                self.preview_revision = self.preview_revision.wrapping_add(1);
                                self.preview_cache.clear();
                                self.node_graph_status =
                                    format!("Viewer 2 割り当て: {:?}", self.node_graph_viewer_2);
                                let _ = self.sync_bindings();
                                return true;
                            }
                        }
                        self.node_graph_drag_node = Some((id, px - rect.x0, py - rect.y0));
                        if let Some(node) = self.compositor_graph.nodes.get(&id) {
                            self.node_graph_status = format!(
                                "ノード選択: #{id} {} ({}ノード)",
                                node.label,
                                self.compositor_graph.nodes.len()
                            );
                        }
                        let _ = self.sync_bindings();
                        return true;
                    }
                }
                self.node_graph_pan_drag = Some((self.node_graph_pan, [px, py]));
                true
            }
            CanvasPointerPhase::Moved => {
                if let Some((start_pan, start_pt)) = self.node_graph_pan_drag {
                    self.node_graph_pan = [
                        start_pan[0] + (px - start_pt[0]),
                        start_pan[1] + (py - start_pt[1]),
                    ];
                    return true;
                }
                if let Some((from_id, start, _)) = self.node_graph_drag_wire {
                    self.node_graph_drag_wire = Some((from_id, start, (px, py)));
                    return true;
                }
                if let Some((drag_id, off_x, off_y)) = self.node_graph_drag_node {
                    let zoom = self.node_graph_zoom.clamp(0.5, 2.5);
                    let snap_x =
                        (((px - off_x - x - self.node_graph_pan[0]) / zoom) / 12.0).round() * 12.0;
                    let snap_y =
                        (((py - off_y - y - self.node_graph_pan[1]) / zoom) / 12.0).round() * 12.0;
                    self.node_graph_positions.insert(drag_id, (snap_x, snap_y));
                    return true;
                }
                hover_changed
            }
            CanvasPointerPhase::Up => {
                if let Some((from_id, _, _)) = self.node_graph_drag_wire.take() {
                    for &(to_id, rect) in &rects {
                        if to_id == from_id {
                            continue;
                        }
                        let cy = (rect.y0 + rect.y1) * 0.5;
                        let dx = px - rect.x0;
                        let dy = py - cy;
                        if dx * dx + dy * dy <= 144.0 || rect.contains((px, py)) {
                            let _ = self.compositor_graph.connect(from_id, to_id, 0);
                            if self.compositor_graph.topological_order().is_err() {
                                self.compositor_graph
                                    .edges
                                    .retain(|e| !(e.from == from_id && e.to == to_id));
                                self.node_graph_status =
                                    "循環接続は禁止されているためキャンセルしました".to_owned();
                            } else {
                                self.node_graph_status = format!("結線接続: #{from_id} → #{to_id}");
                            }
                            let _ = self.sync_bindings();
                            return true;
                        }
                    }
                    self.node_graph_status = crate::ame_studio_rust_i18n::tr("結線をキャンセルしました").to_owned();
                    let _ = self.sync_bindings();
                    return true;
                }
                self.node_graph_drag_node.take().is_some()
                    || self.node_graph_pan_drag.take().is_some()
            }
            CanvasPointerPhase::Cancelled => {
                self.node_graph_drag_wire = None;
                self.node_graph_drag_node = None;
                self.node_graph_pan_drag = None;
                false
            }
            CanvasPointerPhase::Enter => hover_changed,
            CanvasPointerPhase::Leave => false,
        }
    }
}
