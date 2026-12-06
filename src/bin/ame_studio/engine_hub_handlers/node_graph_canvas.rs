use super::*;

impl AfterEffectsStudio {
    pub(crate) fn draw_node_graph_canvas(
        &self,
        scene: &mut Scene,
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

        let rects = self.node_graph_layout_rects(x, y, width, height);
        let rect_map: std::collections::HashMap<u64, Rect> = rects.iter().copied().collect();

        for edge in &self.compositor_graph.edges {
            if let (Some(r0), Some(r1)) = (rect_map.get(&edge.from), rect_map.get(&edge.to)) {
                let p0 = (r0.x1, (r0.y0 + r0.y1) * 0.5);
                let p1 = (r1.x0, (r1.y0 + r1.y1) * 0.5);
                let dx = ((p1.0 - p0.0) * 0.45).max(16.0);
                let mut wire = BezPath::new();
                wire.move_to(p0);
                wire.curve_to((p0.0 + dx, p0.1), (p1.0 - dx, p1.1), p1);
                scene.stroke(
                    &Stroke::new(2.0),
                    Affine::IDENTITY,
                    Color::from_rgb8(96, 188, 255),
                    None,
                    &wire,
                );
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
            let card = RoundedRect::from_rect(*rect, 6.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(24, 28, 36),
                None,
                &card,
            );
            let header = RoundedRect::from_rect(
                Rect::new(rect.x0, rect.y0, rect.x1, (rect.y0 + 10.0).min(rect.y1)),
                6.0,
            );
            scene.fill(Fill::NonZero, Affine::IDENTITY, accent, None, &header);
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
            let cy = (rect.y0 + rect.y1) * 0.5;
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                accent,
                None,
                &Circle::new((rect.x0, cy), 3.5),
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                accent,
                None,
                &Circle::new((rect.x1, cy), 3.5),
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
    }

    pub(crate) fn handle_node_graph_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        let Some((x, y, width, height)) = self.node_graph_bounds else {
            return false;
        };
        let px = f64::from(event.x);
        let py = f64::from(event.y);
        let rects = self.node_graph_layout_rects(x, y, width, height);

        match event.phase {
            CanvasPointerPhase::Down => {
                if event.button == Some(ame_ui::event::PointerButton::Middle) || event.space_pressed
                {
                    self.node_graph_pan_drag = Some((self.node_graph_pan, [px, py]));
                    return true;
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
                    self.node_graph_positions.insert(
                        drag_id,
                        (
                            (px - off_x - x - self.node_graph_pan[0]) / zoom,
                            (py - off_y - y - self.node_graph_pan[1]) / zoom,
                        ),
                    );
                    return true;
                }
                false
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
                    self.node_graph_status = "結線をキャンセルしました".to_owned();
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
            CanvasPointerPhase::Enter | CanvasPointerPhase::Leave => false,
        }
    }
}
