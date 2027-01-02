//! Multi-point cubic Bezier Pen tool with tangent handle dragging and closed-path commit.

use super::*;
use kagari_vfx::core::timeline::{LayerType, ShapeFillType, ShapeType};
use vello::kurbo::{Affine, BezPath, Circle, Line, Rect, Stroke};
use vello::peniko::{Color, Fill};
use vello::Scene;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PenBezierNode {
    pub point: [f64; 2],
    pub in_tangent: [f64; 2],
    pub out_tangent: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BezierShapeHandlePart {
    Anchor,
    InTangent,
    OutTangent,
}

#[derive(Debug, Clone)]
pub(crate) struct BezierShapeHandleDrag {
    pub layer_id: String,
    pub vertex_index: usize,
    pub part: BezierShapeHandlePart,
}

fn layer_local_to_comp(
    lx: f64,
    ly: f64,
    pos: [f32; 2],
    anc: [f32; 2],
    scale: [f32; 2],
    rot_deg: f32,
) -> [f64; 2] {
    let dx = (lx - f64::from(anc[0])) * f64::from(scale[0]) / 100.0;
    let dy = (ly - f64::from(anc[1])) * f64::from(scale[1]) / 100.0;
    let (sin, cos) = f64::from(rot_deg).to_radians().sin_cos();
    [
        f64::from(pos[0]) + dx * cos - dy * sin,
        f64::from(pos[1]) + dx * sin + dy * cos,
    ]
}

fn comp_to_layer_local(
    cx: f64,
    cy: f64,
    pos: [f32; 2],
    anc: [f32; 2],
    scale: [f32; 2],
    rot_deg: f32,
) -> [f64; 2] {
    let dx = cx - f64::from(pos[0]);
    let dy = cy - f64::from(pos[1]);
    let (sin, cos) = f64::from(rot_deg).to_radians().sin_cos();
    let rx = dx * cos + dy * sin;
    let ry = -dx * sin + dy * cos;
    let sx = f64::from(scale[0]) / 100.0;
    let sy = f64::from(scale[1]) / 100.0;
    [
        f64::from(anc[0]) + if sx.abs() > 1e-4 { rx / sx } else { rx },
        f64::from(anc[1]) + if sy.abs() > 1e-4 { ry / sy } else { ry },
    ]
}

impl KagariStudio {
    pub(crate) fn clear_viewport_pen(&mut self) {
        self.viewport_pen_start = None;
        self.viewport_pen_current = None;
        self.viewport_pen_nodes.clear();
        self.viewport_pen_dragging_handle = false;
    }

    pub(crate) fn handle_pen_pointer_down(
        &mut self,
        point: [f64; 2],
        click_count: u32,
        scale_x: f64,
        scale_y: f64,
    ) -> bool {
        if self.viewport_pen_nodes.len() >= 3 {
            let first = self.viewport_pen_nodes[0].point;
            let dist_px = ((point[0] - first[0]) * scale_x).hypot((point[1] - first[1]) * scale_y);
            if dist_px <= 12.0 {
                self.commit_pen_bezier_path(true);
                return true;
            }
        }
        if click_count >= 2 && self.viewport_pen_nodes.len() >= 2 {
            self.commit_pen_bezier_path(false);
            return true;
        }
        self.viewport_pen_nodes.push(PenBezierNode {
            point,
            in_tangent: [0.0, 0.0],
            out_tangent: [0.0, 0.0],
        });
        self.viewport_pen_dragging_handle = true;
        self.viewport_pen_start = Some(point);
        self.viewport_pen_current = Some(point);
        self.request_ui_redraw();
        true
    }

    pub(crate) fn handle_pen_pointer_moved(
        &mut self,
        point: [f64; 2],
        scale_x: f64,
        scale_y: f64,
    ) -> bool {
        if self.viewport_pen_nodes.is_empty() && self.viewport_pen_start.is_none() {
            return false;
        }
        if self.viewport_pen_dragging_handle {
            if let Some(last) = self.viewport_pen_nodes.last_mut() {
                let dx = point[0] - last.point[0];
                let dy = point[1] - last.point[1];
                if (dx * scale_x).hypot(dy * scale_y) > 3.0 {
                    last.out_tangent = [dx, dy];
                    last.in_tangent = [-dx, -dy];
                }
            }
        }
        self.viewport_pen_current = Some(point);
        self.request_ui_redraw();
        true
    }

    pub(crate) fn handle_pen_pointer_up(
        &mut self,
        point: [f64; 2],
        scale_x: f64,
        scale_y: f64,
    ) -> bool {
        if !self.viewport_pen_dragging_handle {
            return false;
        }
        self.viewport_pen_dragging_handle = false;
        if self.viewport_pen_nodes.len() == 1 {
            let start = self.viewport_pen_nodes[0].point;
            let dist_px = ((point[0] - start[0]) * scale_x).hypot((point[1] - start[1]) * scale_y);
            // Quick single drag (Down -> Moved -> Up) creates a 2-point stroke immediately.
            if dist_px > 12.0 {
                self.clear_viewport_pen();
                self.add_pen_line(start, point);
                return true;
            }
        }
        self.viewport_pen_current = Some(point);
        self.request_ui_redraw();
        true
    }

    pub(crate) fn handle_pen_key_event(&mut self, key_str: &str) -> bool {
        if self.viewport_pen_nodes.is_empty() {
            return false;
        }
        match key_str {
            "enter" | "return" | "named(enter)" => {
                if self.viewport_pen_nodes.len() >= 2 {
                    self.commit_pen_bezier_path(false);
                } else {
                    self.clear_viewport_pen();
                }
                true
            }
            "escape" | "named(escape)" => {
                self.clear_viewport_pen();
                self.request_ui_redraw();
                true
            }
            "backspace" | "named(backspace)" => {
                self.viewport_pen_nodes.pop();
                if self.viewport_pen_nodes.is_empty() {
                    self.clear_viewport_pen();
                } else {
                    self.viewport_pen_start = self.viewport_pen_nodes.last().map(|n| n.point);
                }
                self.request_ui_redraw();
                true
            }
            _ => false,
        }
    }

    pub(crate) fn commit_pen_bezier_path(&mut self, closed: bool) {
        if self.viewport_pen_nodes.len() < 2 {
            self.clear_viewport_pen();
            return;
        }
        let origin = self.viewport_pen_nodes[0].point;
        let points: Vec<[f32; 2]> = self
            .viewport_pen_nodes
            .iter()
            .map(|n| {
                [
                    (n.point[0] - origin[0]) as f32,
                    (n.point[1] - origin[1]) as f32,
                ]
            })
            .collect();
        let tangents: Vec<([f32; 2], [f32; 2])> = self
            .viewport_pen_nodes
            .iter()
            .map(|n| {
                (
                    [n.in_tangent[0] as f32, n.in_tangent[1] as f32],
                    [n.out_tangent[0] as f32, n.out_tangent[1] as f32],
                )
            })
            .collect();
        let name = if closed {
            "ベジェシェイプ"
        } else {
            "ベジェパス"
        };
        self.add_canvas_layer(
            name.to_owned(),
            LayerType::Shape {
                shape_type: ShapeType::FreeformBezier {
                    points,
                    tangents,
                    closed,
                },
                color: if closed {
                    [0.22, 0.56, 0.98, 0.85]
                } else {
                    [0.0, 0.0, 0.0, 0.0]
                },
                stroke_color: [1.0, 0.42, 0.12, 1.0],
                stroke_width: 4.0,
                fill_type: ShapeFillType::Solid,
                extrusion_depth: 0.0,
                bevel_depth: 0.0,
            },
            origin,
        );
        self.name_last_history_action("ベジェシェイプを追加");
        self.clear_viewport_pen();
        let _ = self.sync_bindings();
    }

    pub(crate) fn draw_pen_bezier_overlay(&self, scene: &mut Scene, x: f64, y: f64) {
        let Some((map_left, map_top, scale_x, scale_y)) = self.viewport_mapping else {
            return;
        };
        if self.viewport_pen_nodes.is_empty() {
            return;
        }
        let to_screen = |pt: [f64; 2]| {
            (
                x + map_left + pt[0] * scale_x,
                y + map_top + pt[1] * scale_y,
            )
        };

        let mut path = BezPath::new();
        let p0 = to_screen(self.viewport_pen_nodes[0].point);
        path.move_to(p0);
        for pair in self.viewport_pen_nodes.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            let c1 = to_screen([a.point[0] + a.out_tangent[0], a.point[1] + a.out_tangent[1]]);
            let c2 = to_screen([b.point[0] + b.in_tangent[0], b.point[1] + b.in_tangent[1]]);
            path.curve_to(c1, c2, to_screen(b.point));
        }
        if let Some(cur) = self.viewport_pen_current {
            if let Some(last) = self.viewport_pen_nodes.last() {
                let c1 = to_screen([
                    last.point[0] + last.out_tangent[0],
                    last.point[1] + last.out_tangent[1],
                ]);
                let cs = to_screen(cur);
                path.quad_to(c1, cs);
            }
        }
        scene.stroke(
            &Stroke::new(3.5),
            Affine::IDENTITY,
            Color::from_rgba8(255, 120, 40, 80),
            None,
            &path,
        );
        scene.stroke(
            &Stroke::new(1.8),
            Affine::IDENTITY,
            Color::from_rgb8(255, 140, 50),
            None,
            &path,
        );

        let can_close = self.viewport_pen_nodes.len() >= 3
            && self.viewport_pen_current.is_some_and(|cur| {
                let first = self.viewport_pen_nodes[0].point;
                ((cur[0] - first[0]) * scale_x).hypot((cur[1] - first[1]) * scale_y) <= 12.0
            });
        for (idx, node) in self.viewport_pen_nodes.iter().enumerate() {
            let s = to_screen(node.point);
            for tangent in [node.in_tangent, node.out_tangent] {
                if tangent[0].hypot(tangent[1]) > 0.5 {
                    let h = to_screen([node.point[0] + tangent[0], node.point[1] + tangent[1]]);
                    scene.stroke(
                        &Stroke::new(1.0),
                        Affine::IDENTITY,
                        Color::from_rgba8(120, 220, 255, 180),
                        None,
                        &Line::new(s, h),
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::from_rgb8(120, 220, 255),
                        None,
                        &Circle::new(h, 3.0),
                    );
                }
            }
            let rect = Rect::new(s.0 - 3.5, s.1 - 3.5, s.0 + 3.5, s.1 + 3.5);
            let fill = if idx == 0 && can_close {
                Color::from_rgb8(80, 235, 150)
            } else {
                Color::from_rgb8(255, 200, 100)
            };
            scene.fill(Fill::NonZero, Affine::IDENTITY, fill, None, &rect);
        }
    }

    /// Returns `(vertex_index, part)` for a canvas-local point near a bezier
    /// shape handle. `part`: 0 = anchor, 1 = in_tangent, 2 = out_tangent.
    /// Uses the same 10px threshold as `try_begin_bezier_handle_drag`.
    pub(crate) fn bezier_handle_hit_kind(&self, sx: f64, sy: f64) -> Option<(usize, u8)> {
        let (map_left, map_top, scale_x, scale_y) = self.viewport_mapping?;
        let id = self.selected_layer_id.as_deref()?;
        let comp = self.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == id && !l.locked && l.visible)?;
        let LayerType::Shape {
            shape_type: ShapeType::FreeformBezier { points, tangents, .. },
            ..
        } = &layer.layer_type else {
            return None;
        };
        let pos = layer.transform.position.evaluate(self.current_frame);
        let anc = layer.transform.anchor_point.evaluate(self.current_frame);
        let scale = layer.transform.scale.evaluate(self.current_frame);
        let rot = layer.transform.rotation.evaluate(self.current_frame);
        let hit_dist = |lx: f64, ly: f64| {
            let cp = layer_local_to_comp(lx, ly, pos, anc, scale, rot);
            let px = map_left + cp[0] * scale_x;
            let py = map_top + cp[1] * scale_y;
            (sx - px).hypot(sy - py)
        };
        for (idx, pt) in points.iter().enumerate() {
            if let Some((tin, tout)) = tangents.get(idx) {
                if tin[0].hypot(tin[1]) > 0.5
                    && hit_dist(f64::from(pt[0] + tin[0]), f64::from(pt[1] + tin[1])) <= 10.0
                {
                    return Some((idx, 1));
                }
                if tout[0].hypot(tout[1]) > 0.5
                    && hit_dist(f64::from(pt[0] + tout[0]), f64::from(pt[1] + tout[1])) <= 10.0
                {
                    return Some((idx, 2));
                }
            }
            if hit_dist(f64::from(pt[0]), f64::from(pt[1])) <= 10.0 {
                return Some((idx, 0));
            }
        }
        None
    }

    pub(crate) fn draw_selected_bezier_shape_handles(&self, scene: &mut Scene, x: f64, y: f64) {
        let (Some((map_left, map_top, scale_x, scale_y)), Some(id)) =
            (self.viewport_mapping, self.selected_layer_id.as_deref())
        else {
            return;
        };
        let comp = self.project_model.active_composition();
        let Some(layer) = comp.layers.iter().find(|l| l.id == id && l.visible) else {
            return;
        };
        let LayerType::Shape {
            shape_type:
                ShapeType::FreeformBezier {
                    points, tangents, ..
                },
            ..
        } = &layer.layer_type
        else {
            return;
        };
        let pos = layer.transform.position.evaluate(self.current_frame);
        let anc = layer.transform.anchor_point.evaluate(self.current_frame);
        let scale = layer.transform.scale.evaluate(self.current_frame);
        let rot = layer.transform.rotation.evaluate(self.current_frame);
        let to_screen = |lx: f64, ly: f64| {
            let cp = layer_local_to_comp(lx, ly, pos, anc, scale, rot);
            (
                x + map_left + cp[0] * scale_x,
                y + map_top + cp[1] * scale_y,
            )
        };
        let hover = self
            .viewport_hover_pos
            .and_then(|[hx, hy]| self.bezier_handle_hit_kind(hx, hy));
        for (idx, pt) in points.iter().enumerate() {
            let s = to_screen(f64::from(pt[0]), f64::from(pt[1]));
            if let Some((tin, tout)) = tangents.get(idx) {
                for (part, t) in [(1u8, tin), (2u8, tout)] {
                    if t[0].hypot(t[1]) > 0.5 {
                        let h = to_screen(f64::from(pt[0] + t[0]), f64::from(pt[1] + t[1]));
                        let hot = hover == Some((idx, part));
                        scene.stroke(
                            &Stroke::new(if hot { 1.6 } else { 1.0 }),
                            Affine::IDENTITY,
                            if hot { Color::from_rgb8(255, 226, 120) }
                            else { Color::from_rgba8(96, 224, 255, 200) },
                            None,
                            &Line::new(s, h),
                        );
                        scene.fill(
                            Fill::NonZero,
                            Affine::IDENTITY,
                            if hot { Color::from_rgb8(255, 226, 120) }
                            else { Color::from_rgb8(96, 224, 255) },
                            None,
                            &Circle::new(h, if hot { 5.0 } else { 3.5 }),
                        );
                        if hot {
                            scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, Color::WHITE, None, &Circle::new(h, 5.0));
                        }
                    }
                }
            }
            let hot = hover == Some((idx, 0));
            let half = if hot { 6.0 } else { 4.0 };
            let sq = Rect::new(s.0 - half, s.1 - half, s.0 + half, s.1 + half);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if hot { Color::from_rgb8(255, 224, 130) }
                else { Color::from_rgb8(255, 190, 90) },
                None,
                &sq,
            );
            scene.stroke(&Stroke::new(if hot { 1.6 } else { 1.0 }), Affine::IDENTITY, Color::WHITE, None, &sq);
        }
    }

    pub(crate) fn try_begin_bezier_handle_drag(
        &mut self,
        screen_point: [f64; 2],
        mapping: (f64, f64, f64, f64),
    ) -> bool {
        let Some(id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition();
        let Some(layer) = comp
            .layers
            .iter()
            .find(|l| l.id == id && !l.locked && l.visible)
        else {
            return false;
        };
        let LayerType::Shape {
            shape_type:
                ShapeType::FreeformBezier {
                    points, tangents, ..
                },
            ..
        } = &layer.layer_type
        else {
            return false;
        };
        let (map_left, map_top, scale_x, scale_y) = mapping;
        let pos = layer.transform.position.evaluate(self.current_frame);
        let anc = layer.transform.anchor_point.evaluate(self.current_frame);
        let scale = layer.transform.scale.evaluate(self.current_frame);
        let rot = layer.transform.rotation.evaluate(self.current_frame);
        let hit_dist = |lx: f64, ly: f64| {
            let cp = layer_local_to_comp(lx, ly, pos, anc, scale, rot);
            let sx = map_left + cp[0] * scale_x;
            let sy = map_top + cp[1] * scale_y;
            (screen_point[0] - sx).hypot(screen_point[1] - sy)
        };
        for (idx, pt) in points.iter().enumerate() {
            if let Some((tin, tout)) = tangents.get(idx) {
                if tin[0].hypot(tin[1]) > 0.5
                    && hit_dist(f64::from(pt[0] + tin[0]), f64::from(pt[1] + tin[1])) <= 10.0
                {
                    self.bezier_shape_vertex_drag = Some(BezierShapeHandleDrag {
                        layer_id: id,
                        vertex_index: idx,
                        part: BezierShapeHandlePart::InTangent,
                    });
                    return true;
                }
                if tout[0].hypot(tout[1]) > 0.5
                    && hit_dist(f64::from(pt[0] + tout[0]), f64::from(pt[1] + tout[1])) <= 10.0
                {
                    self.bezier_shape_vertex_drag = Some(BezierShapeHandleDrag {
                        layer_id: id,
                        vertex_index: idx,
                        part: BezierShapeHandlePart::OutTangent,
                    });
                    return true;
                }
            }
            if hit_dist(f64::from(pt[0]), f64::from(pt[1])) <= 10.0 {
                self.bezier_shape_vertex_drag = Some(BezierShapeHandleDrag {
                    layer_id: id,
                    vertex_index: idx,
                    part: BezierShapeHandlePart::Anchor,
                });
                return true;
            }
        }
        false
    }

    pub(crate) fn update_bezier_handle_drag(&mut self, comp_point: [f64; 2]) -> bool {
        let Some(drag) = self.bezier_shape_vertex_drag.clone() else {
            return false;
        };
        let frame = self.current_frame;
        let mut updated = false;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == drag.layer_id && !l.locked)
        {
            let pos = layer.transform.position.evaluate(frame);
            let anc = layer.transform.anchor_point.evaluate(frame);
            let scale = layer.transform.scale.evaluate(frame);
            let rot = layer.transform.rotation.evaluate(frame);
            let local = comp_to_layer_local(comp_point[0], comp_point[1], pos, anc, scale, rot);
            if let LayerType::Shape {
                shape_type:
                    ShapeType::FreeformBezier {
                        points, tangents, ..
                    },
                ..
            } = &mut layer.layer_type
            {
                if drag.vertex_index < points.len() {
                    match drag.part {
                        BezierShapeHandlePart::Anchor => {
                            points[drag.vertex_index] = [local[0] as f32, local[1] as f32];
                            updated = true;
                        }
                        BezierShapeHandlePart::InTangent => {
                            if let Some((tin, _)) = tangents.get_mut(drag.vertex_index) {
                                let p = points[drag.vertex_index];
                                *tin = [local[0] as f32 - p[0], local[1] as f32 - p[1]];
                                updated = true;
                            }
                        }
                        BezierShapeHandlePart::OutTangent => {
                            if let Some((_, tout)) = tangents.get_mut(drag.vertex_index) {
                                let p = points[drag.vertex_index];
                                *tout = [local[0] as f32 - p[0], local[1] as f32 - p[1]];
                                updated = true;
                            }
                        }
                    }
                }
            }
        }
        if updated {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
            self.request_ui_redraw();
        }
        true
    }
}
