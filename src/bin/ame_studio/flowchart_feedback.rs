use super::*;

impl KagariStudio {
    fn flowchart_geometry_local(&self) -> (Vec<(f64, f64)>, f64, f64) {
        let comp = self.project_model.active_composition();
        let graph = kagari_vfx::core::flow_graph_model::FlowGraphModel::build_structure(comp);
        let zoom = self.flowchart_zoom.clamp(0.5, 2.5);
        let node_w = 150.0 * zoom;
        let node_h = 38.0 * zoom;
        let origin_x = 24.0 + self.flowchart_pan[0];
        let origin_y = 20.0 + self.flowchart_pan[1];
        let positions = graph.positions_f64(
            origin_x,
            origin_y,
            180.0 * zoom,
            52.0 * zoom,
        );
        (positions, node_w, node_h)
    }

    /// Hit-test the flowchart canvas in canvas-local coordinates.
    /// Regions: 0 = node card, 1 = parent output pin, 2 = matte output pin.
    pub(crate) fn flowchart_hit_local(&self, lx: f64, ly: f64) -> Option<(usize, u8)> {
        if !lx.is_finite() || !ly.is_finite() {
            return None;
        }
        let (positions, node_w, node_h) = self.flowchart_geometry_local();
        let zoom = self.flowchart_zoom.clamp(0.5, 2.5);
        let layer_count = self.project_model.active_composition().layers.len();
        for (idx, (nx, ny)) in positions.iter().enumerate() {
            if idx >= layer_count {
                continue;
            }
            let parent_pin = (nx + node_w, ny + 12.0 * zoom);
            let dx = lx - parent_pin.0;
            let dy = ly - parent_pin.1;
            if dx * dx + dy * dy <= 100.0 {
                return Some((idx, 1));
            }
            let matte_pin = (nx + node_w, ny + node_h - 12.0 * zoom);
            let dx = lx - matte_pin.0;
            let dy = ly - matte_pin.1;
            if dx * dx + dy * dy <= 100.0 {
                return Some((idx, 2));
            }
        }
        for (idx, (nx, ny)) in positions.iter().enumerate() {
            if idx >= layer_count {
                continue;
            }
            if lx >= *nx && lx <= nx + node_w && ly >= *ny && ly <= ny + node_h {
                return Some((idx, 0));
            }
        }
        None
    }

    pub(crate) fn draw_flowchart_feedback(
        &self,
        scene: &mut Scene,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let Some((idx, region)) = self.flowchart_hover else {
            return;
        };
        let comp = self.project_model.active_composition();
        let graph = kagari_vfx::core::flow_graph_model::FlowGraphModel::build_structure(comp);
        let zoom = self.flowchart_zoom.clamp(0.5, 2.5);
        let node_w = 150.0 * zoom;
        let node_h = 38.0 * zoom;
        let origin_x = x + 24.0 + self.flowchart_pan[0];
        let origin_y = y + 20.0 + self.flowchart_pan[1];
        let positions = graph.positions_f64(
            origin_x,
            origin_y,
            180.0 * zoom,
            52.0 * zoom,
        );
        let Some(&(nx, ny)) = positions.get(idx) else {
            return;
        };
        if nx + node_w < x || nx > x + width || ny + node_h < y || ny > y + height {
            return;
        }
        let glow = RoundedRect::new(
            nx - 2.5,
            ny - 2.5,
            nx + node_w + 2.5,
            ny + node_h + 2.5,
            7.0,
        );
        scene.stroke(
            &Stroke::new(2.2),
            Affine::IDENTITY,
            Color::from_rgba8(120, 205, 255, 70),
            None,
            &glow,
        );
        let card = RoundedRect::new(nx, ny, nx + node_w, ny + node_h, 5.0);
        scene.stroke(
            &Stroke::new(1.1),
            Affine::IDENTITY,
            Color::from_rgba8(160, 220, 255, 180),
            None,
            &card,
        );
        match region {
            1 => {
                let p = (nx + node_w, ny + 12.0 * zoom);
                scene.stroke(
                    &Stroke::new(1.6),
                    Affine::IDENTITY,
                    Color::from_rgb8(255, 224, 130),
                    None,
                    &Circle::new(p, 7.0),
                );
            }
            2 => {
                let p = (nx + node_w, ny + node_h - 12.0 * zoom);
                scene.stroke(
                    &Stroke::new(1.6),
                    Affine::IDENTITY,
                    Color::from_rgb8(255, 170, 60),
                    None,
                    &Circle::new(p, 7.0),
                );
            }
            _ => {}
        }
    }
}
