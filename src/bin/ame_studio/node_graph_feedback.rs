use super::*;

impl KagariStudio {
    /// Hit-test the compositor node graph in scene coordinates.
    /// Regions: 0 = node body, 1 = output port, 2 = Viewer 1 button,
    /// 3 = Viewer 2 button, 4 = minimap, 5 = input port.
    pub(crate) fn node_graph_hit(&self, px: f64, py: f64) -> Option<(u64, u8)> {
        let (x, y, width, height) = self.node_graph_bounds?;
        if !px.is_finite() || !py.is_finite() {
            return None;
        }
        let rects = self.node_graph_layout_rects(x, y, width, height);
        if rects.is_empty() {
            return None;
        }
        if width >= 260.0 && height >= 180.0 {
            let (mm_w, mm_h) = (116.0, 72.0);
            let mm_x = x + width - mm_w - 10.0;
            let mm_y = y + height - mm_h - 10.0;
            if Rect::new(mm_x, mm_y, mm_x + mm_w, mm_y + mm_h).contains((px, py)) {
                return Some((0, 4));
            }
        }
        for &(id, rect) in &rects {
            let cy = (rect.y0 + rect.y1) * 0.5;
            let dx = px - rect.x1;
            let dy = py - cy;
            if dx * dx + dy * dy <= 100.0 {
                return Some((id, 1));
            }
        }
        for &(id, rect) in &rects {
            let cy = (rect.y0 + rect.y1) * 0.5;
            let dx = px - rect.x0;
            let dy = py - cy;
            if dx * dx + dy * dy <= 100.0 {
                return Some((id, 5));
            }
        }
        for &(id, rect) in &rects {
            if rect.contains((px, py)) {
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
                        return Some((id, 2));
                    }
                    if b2.contains((px, py)) {
                        return Some((id, 3));
                    }
                }
                return Some((id, 0));
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_node_graph_feedback(
        &self,
        scene: &mut Scene,
        _context: &mut CanvasContext<'_>,
        _bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let Some((id, region)) = self.node_graph_hover else {
            return;
        };
        if region == 4 {
            if width >= 260.0 && height >= 180.0 {
                let (mm_w, mm_h) = (116.0, 72.0);
                let mm_x = x + width - mm_w - 10.0;
                let mm_y = y + height - mm_h - 10.0;
                let r = RoundedRect::new(mm_x, mm_y, mm_x + mm_w, mm_y + mm_h, 5.0);
                scene.stroke(
                    &Stroke::new(1.4),
                    Affine::IDENTITY,
                    Color::from_rgba8(140, 205, 255, 220),
                    None,
                    &r,
                );
            }
            return;
        }
        let rects = self.node_graph_layout_rects(x, y, width, height);
        let Some((_, rect)) = rects.into_iter().find(|(nid, _)| *nid == id) else {
            return;
        };
        let cy = (rect.y0 + rect.y1) * 0.5;
        let glow = RoundedRect::from_rect(
            Rect::new(rect.x0 - 2.5, rect.y0 - 2.5, rect.x1 + 2.5, rect.y1 + 2.5),
            7.5,
        );
        scene.stroke(
            &Stroke::new(2.2),
            Affine::IDENTITY,
            Color::from_rgba8(120, 205, 255, 70),
            None,
            &glow,
        );
        scene.stroke(
            &Stroke::new(1.1),
            Affine::IDENTITY,
            Color::from_rgba8(160, 220, 255, 180),
            None,
            &RoundedRect::from_rect(rect, 6.0),
        );
        match region {
            1 => {
                let port = Circle::new((rect.x1, cy), 7.0);
                scene.stroke(
                    &Stroke::new(1.6),
                    Affine::IDENTITY,
                    Color::from_rgb8(120, 232, 255),
                    None,
                    &port,
                );
            }
            5 => {
                let port = Circle::new((rect.x0, cy), 7.0);
                scene.stroke(
                    &Stroke::new(1.6),
                    Affine::IDENTITY,
                    Color::from_rgb8(96, 232, 255),
                    None,
                    &port,
                );
            }
            2 | 3 => {
                let (bx0, bx1, col) = if region == 2 {
                    (
                        rect.x1 - 28.0,
                        rect.x1 - 17.0,
                        Color::from_rgb8(72, 212, 245),
                    )
                } else {
                    (
                        rect.x1 - 16.0,
                        rect.x1 - 5.0,
                        Color::from_rgb8(245, 168, 66),
                    )
                };
                let br = RoundedRect::new(
                    bx0 - 1.0,
                    rect.y0 + 11.0,
                    bx1 + 1.0,
                    rect.y0 + 26.0,
                    2.5,
                );
                scene.stroke(&Stroke::new(1.3), Affine::IDENTITY, col, None, &br);
            }
            _ => {}
        }
    }
}
