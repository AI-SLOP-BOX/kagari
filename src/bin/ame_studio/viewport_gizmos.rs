//! Canonical transform gizmo geometry & rendering (shared by overlays, pointer hit-tests, and cursors).

use super::*;
use kagari_vfx::core::timeline::{Composition, Layer, LayerType, ShapeType};

#[derive(Debug, Clone)]
pub(crate) struct ViewportRotationDrag {
    pub layer_id: String,
    pub anchor_comp: [f64; 2],
    pub start_rotation: f32,
    pub start_angle_rad: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct LayerScreenGizmo {
    pub corners: [(f64, f64); 4],
    pub anchor: (f64, f64),
    pub top_mid: (f64, f64),
    pub rotation_handle: (f64, f64),
    pub pos: [f32; 2],
    pub scale: [f32; 2],
    pub rotation: f32,
}

pub(crate) fn layer_gizmo_dimensions(
    composition: &Composition,
    layer: &Layer,
    frame: u32,
) -> ((f64, f64), bool) {
    match &layer.layer_type {
        LayerType::Solid { .. } | LayerType::PreComp { .. } | LayerType::AdjustmentLayer => (
            (
                f64::from(composition.width.max(1)),
                f64::from(composition.height.max(1)),
            ),
            false,
        ),
        LayerType::Text {
            text,
            font_size,
            tracking,
            leading,
            align,
            vertical,
            ..
        } => {
            let formatting = layer.text_formatting.as_ref();
            let tk = formatting.map(|tf| tf.tracking).unwrap_or(*tracking);
            let ld = formatting.map(|tf| tf.leading).unwrap_or(*leading);
            let box_w = formatting.map(|tf| tf.box_width).unwrap_or(0.0);
            let al = formatting.map(|tf| tf.alignment as usize).unwrap_or(*align);
            let dims = if *vertical {
                let layout = kagari_vfx::core::text_layout::layout_vertical_text(
                    text,
                    *font_size as f32,
                    tk,
                    ld,
                );
                (
                    f64::from(layout.total_width).max(f64::from(*font_size)),
                    f64::from(layout.total_height).max(f64::from(*font_size)),
                )
            } else {
                let text_align = match al {
                    1 => kagari_vfx::core::text_layout::TextAlign::Center,
                    2 => kagari_vfx::core::text_layout::TextAlign::Right,
                    _ => kagari_vfx::core::text_layout::TextAlign::Left,
                };
                let layout = kagari_vfx::core::text_layout::layout_text(
                    text,
                    *font_size as f32,
                    tk,
                    ld,
                    box_w,
                    text_align,
                );
                (
                    f64::from(layout.total_width).max(40.0),
                    f64::from(layout.total_height).max(20.0),
                )
            };
            (dims, false)
        }
        LayerType::Shape { shape_type, .. } => {
            let dims = match shape_type {
                ShapeType::Rectangle { width, height, .. }
                | ShapeType::Ellipse { width, height, .. } => (
                    f64::from(width.evaluate(frame)).max(1.0),
                    f64::from(height.evaluate(frame)).max(1.0),
                ),
                ShapeType::Polygon { radius, .. } => {
                    let d = (f64::from(radius.evaluate(frame)) * 2.0).max(1.0);
                    (d, d)
                }
                ShapeType::Star { outer_radius, .. } => {
                    let d = (f64::from(outer_radius.evaluate(frame)) * 2.0).max(1.0);
                    (d, d)
                }
                ShapeType::FreeformBezier { points, .. } => {
                    if points.is_empty() {
                        (200.0, 200.0)
                    } else {
                        let mut min_x = f32::INFINITY;
                        let mut max_x = f32::NEG_INFINITY;
                        let mut min_y = f32::INFINITY;
                        let mut max_y = f32::NEG_INFINITY;
                        for p in points {
                            min_x = min_x.min(p[0]);
                            max_x = max_x.max(p[0]);
                            min_y = min_y.min(p[1]);
                            max_y = max_y.max(p[1]);
                        }
                        (
                            f64::from(max_x - min_x).max(8.0),
                            f64::from(max_y - min_y).max(8.0),
                        )
                    }
                }
            };
            (dims, true)
        }
        _ => ((200.0, 200.0), false),
    }
}

pub(crate) fn compute_layer_screen_gizmo(
    composition: &Composition,
    layer: &Layer,
    frame: u32,
    mapping: (f64, f64, f64, f64),
) -> LayerScreenGizmo {
    let (map_left, map_top, scale_x, scale_y) = mapping;
    let pos = layer.transform.position.evaluate(frame);
    let anc = layer.transform.anchor_point.evaluate(frame);
    let rotation = layer.transform.rotation.evaluate(frame);
    let scale = layer.transform.scale.evaluate(frame);

    let ((layer_w, layer_h), centered_origin) = layer_gizmo_dimensions(composition, layer, frame);
    let anchor = (
        map_left + f64::from(pos[0]) * scale_x,
        map_top + f64::from(pos[1]) * scale_y,
    );

    let rad = f64::from(rotation).to_radians();
    let (sin_r, cos_r) = rad.sin_cos();
    let sx = f64::from(scale[0]) / 100.0;
    let sy = f64::from(scale[1]) / 100.0;

    let local_corners = if centered_origin {
        let hx = layer_w * 0.5;
        let hy = layer_h * 0.5;
        [
            (-hx - f64::from(anc[0]), -hy - f64::from(anc[1])),
            (hx - f64::from(anc[0]), -hy - f64::from(anc[1])),
            (hx - f64::from(anc[0]), hy - f64::from(anc[1])),
            (-hx - f64::from(anc[0]), hy - f64::from(anc[1])),
        ]
    } else {
        [
            (-f64::from(anc[0]), -f64::from(anc[1])),
            (layer_w - f64::from(anc[0]), -f64::from(anc[1])),
            (layer_w - f64::from(anc[0]), layer_h - f64::from(anc[1])),
            (-f64::from(anc[0]), layer_h - f64::from(anc[1])),
        ]
    };

    let corners = local_corners.map(|(lx, ly)| {
        let scaled_x = lx * sx;
        let scaled_y = ly * sy;
        let rot_x = scaled_x * cos_r - scaled_y * sin_r;
        let rot_y = scaled_x * sin_r + scaled_y * cos_r;
        (anchor.0 + rot_x * scale_x, anchor.1 + rot_y * scale_y)
    });

    let top_mid = (
        (corners[0].0 + corners[1].0) * 0.5,
        (corners[0].1 + corners[1].1) * 0.5,
    );
    let edge_dx = corners[1].0 - corners[0].0;
    let edge_dy = corners[1].1 - corners[0].1;
    let edge_len = edge_dx.hypot(edge_dy);
    let (nx, ny) = if edge_len > 1e-3 {
        (edge_dy / edge_len, -edge_dx / edge_len)
    } else {
        (0.0, -1.0)
    };
    let rotation_handle = (top_mid.0 + nx * 24.0, top_mid.1 + ny * 24.0);

    LayerScreenGizmo {
        corners,
        anchor,
        top_mid,
        rotation_handle,
        pos,
        scale,
        rotation,
    }
}

pub(crate) fn draw_layer_transform_gizmo(
    scene: &mut Scene,
    offset_x: f64,
    offset_y: f64,
    gizmo: &LayerScreenGizmo,
    rotating: bool,
    hover_pos: Option<[f64; 2]>,
) {
    let shift = |(px, py): (f64, f64)| (offset_x + px, offset_y + py);
    let corners = gizmo.corners.map(shift);
    let top_mid = shift(gizmo.top_mid);
    let rot_handle = shift(gizmo.rotation_handle);
    let anchor = shift(gizmo.anchor);
    let is_hovered = |pt: (f64, f64), radius: f64| {
        hover_pos.is_some_and(|[hx, hy]| (hx - pt.0).hypot(hy - pt.1) <= radius)
    };
    let rot_hovered = is_hovered(gizmo.rotation_handle, 12.0);
    let anchor_hovered = is_hovered(gizmo.anchor, 12.0);

    let mut box_path = BezPath::new();
    box_path.move_to(corners[0]);
    for pt in &corners[1..] {
        box_path.line_to(*pt);
    }
    box_path.close_path();
    scene.stroke(
        &Stroke::new(1.2),
        Affine::IDENTITY,
        Color::from_rgb8(80, 160, 255),
        None,
        &box_path,
    );

    // Stem + circular Rotation Handle
    scene.stroke(
        &Stroke::new(1.2),
        Affine::IDENTITY,
        Color::from_rgb8(80, 160, 255),
        None,
        &Line::new(top_mid, rot_handle),
    );
    let rot_knob = vello::kurbo::Circle::new(rot_handle, if rot_hovered || rotating { 6.0 } else { 4.5 });
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        if rotating || rot_hovered {
            Color::from_rgb8(245, 140, 75)
        } else {
            Color::from_rgb8(56, 224, 255)
        },
        None,
        &rot_knob,
    );
    scene.stroke(
        &Stroke::new(1.1),
        Affine::IDENTITY,
        Color::WHITE,
        None,
        &rot_knob,
    );

    // Corner Scale Handles
    for (idx, pt) in corners.into_iter().enumerate() {
        let corner_hovered = is_hovered(gizmo.corners[idx], 12.0);
        let half = if corner_hovered { 5.0 } else { 3.5 };
        let handle = Rect::new(pt.0 - half, pt.1 - half, pt.0 + half, pt.1 + half);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            if corner_hovered {
                Color::from_rgb8(56, 224, 255)
            } else {
                Color::WHITE
            },
            None,
            &handle,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgb8(30, 90, 200),
            None,
            &handle,
        );
    }

    // AE Anchor crosshair
    let anchor_circle = vello::kurbo::Circle::new(anchor, if anchor_hovered { 7.0 } else { 5.0 });
    scene.stroke(
        &Stroke::new(if anchor_hovered { 1.8 } else { 1.2 }),
        Affine::IDENTITY,
        if anchor_hovered {
            Color::from_rgb8(245, 140, 75)
        } else {
            Color::from_rgb8(255, 70, 70)
        },
        None,
        &anchor_circle,
    );
    scene.stroke(
        &Stroke::new(1.2),
        Affine::IDENTITY,
        Color::from_rgb8(255, 70, 70),
        None,
        &Line::new((anchor.0 - 7.0, anchor.1), (anchor.0 + 7.0, anchor.1)),
    );
    scene.stroke(
        &Stroke::new(1.2),
        Affine::IDENTITY,
        Color::from_rgb8(255, 70, 70),
        None,
        &Line::new((anchor.0, anchor.1 - 7.0), (anchor.0, anchor.1 + 7.0)),
    );
}

impl AfterEffectsStudio {
    pub(crate) fn hovered_viewport_cursor(&self, x: f64, y: f64) -> ame_ui::CursorIcon {
        use ame_ui::CursorIcon;
        if self.viewport_wipe_dragging {
            return CursorIcon::EwResize;
        }
        if self.viewport_wipe_enabled {
            if let Some((left, _, scale_x, _)) = self.viewport_mapping {
                let comp_w = f64::from(self.project_model.active_composition().width.max(1));
                let split_x = left + comp_w * self.viewport_wipe_split.clamp(0.05, 0.95) * scale_x;
                if (x - split_x).abs() <= 14.0 {
                    return CursorIcon::EwResize;
                }
            }
        }
        if self.viewport_pan_drag.is_some() || self.camera_nav_drag.is_some() {
            return CursorIcon::Grabbing;
        }
        if self.viewport_drag.is_some()
            || self.corner_pin_drag.is_some()
            || self.viewport_scale_drag.is_some()
        {
            return CursorIcon::Move;
        }
        if self.viewport_rotation_drag.is_some() {
            return CursorIcon::Crosshair;
        }
        if self.selected_tool == "Selection" {
            if let (Some(mapping), Some(id)) =
                (self.viewport_mapping, self.selected_layer_id.as_deref())
            {
                let comp = self.project_model.active_composition();
                if let Some(layer) = comp.layers.iter().find(|l| l.id == id && !l.locked) {
                    let g = compute_layer_screen_gizmo(comp, layer, self.current_frame, mapping);
                    if (x - g.rotation_handle.0).hypot(y - g.rotation_handle.1) <= 12.0 {
                        return CursorIcon::Crosshair;
                    }
                    if g.corners.iter().any(|&(cx, cy)| (x - cx).hypot(y - cy) <= 12.0) {
                        return CursorIcon::NwseResize;
                    }
                }
            }
        }
        match self.selected_tool {
            "Hand" => CursorIcon::Grab,
            "Zoom" => CursorIcon::ZoomIn,
            "Text" => CursorIcon::Text,
            "Shape" | "Pen" | "RotoBrush" => CursorIcon::Crosshair,
            _ => CursorIcon::Default,
        }
    }

    pub(crate) fn try_begin_layer_gizmo_drag(
        &mut self,
        layer_id: &str,
        screen_point: [f64; 2],
        comp_point: [f64; 2],
        mapping: (f64, f64, f64, f64),
    ) -> bool {
        let comp = self.project_model.active_composition();
        let Some(layer) = comp.layers.iter().find(|l| {
            l.id == layer_id && !l.locked && l.visible && l.is_active(self.current_frame)
        }) else {
            return false;
        };
        let gizmo = compute_layer_screen_gizmo(comp, layer, self.current_frame, mapping);
        if (screen_point[0] - gizmo.rotation_handle.0)
            .hypot(screen_point[1] - gizmo.rotation_handle.1)
            <= 12.0
        {
            let anchor_comp = [f64::from(gizmo.pos[0]), f64::from(gizmo.pos[1])];
            let start_angle_rad =
                (comp_point[1] - anchor_comp[1]).atan2(comp_point[0] - anchor_comp[0]);
            self.viewport_rotation_drag = Some(ViewportRotationDrag {
                layer_id: layer_id.to_owned(),
                anchor_comp,
                start_rotation: gizmo.rotation,
                start_angle_rad,
            });
            return true;
        }
        if gizmo
            .corners
            .iter()
            .any(|&(cx, cy)| (screen_point[0] - cx).hypot(screen_point[1] - cy) <= 12.0)
        {
            self.viewport_scale_drag =
                Some((layer_id.to_owned(), gizmo.pos, gizmo.scale, comp_point));
            return true;
        }
        false
    }

    pub(crate) fn update_layer_rotation_drag(
        &mut self,
        comp_point: [f64; 2],
        shift_snap: bool,
    ) -> bool {
        let Some(drag) = self.viewport_rotation_drag.clone() else {
            return false;
        };
        let cur_angle =
            (comp_point[1] - drag.anchor_comp[1]).atan2(comp_point[0] - drag.anchor_comp[0]);
        let mut delta_deg = (cur_angle - drag.start_angle_rad).to_degrees();
        while delta_deg > 180.0 {
            delta_deg -= 360.0;
        }
        while delta_deg < -180.0 {
            delta_deg += 360.0;
        }
        let mut next_rot = drag.start_rotation + delta_deg as f32;
        if shift_snap {
            next_rot = (next_rot / 15.0).round() * 15.0;
        }
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == drag.layer_id && !l.locked)
        {
            layer
                .transform
                .rotation
                .set_value_at_frame(self.current_frame, next_rot);
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
        }
        true
    }

    pub(crate) fn update_camera_nav_drag(&mut self, event: &CanvasPointerEvent) -> bool {
        let Some(drag) = self.camera_nav_drag.clone() else {
            return false;
        };
        let (dx, dy) = if event.locked {
            (event.delta_x as f32, event.delta_y as f32)
        } else {
            (
                (event.x - drag.start_screen_point[0]) as f32,
                (event.y - drag.start_screen_point[1]) as f32,
            )
        };
        let comp = self.project_model.active_composition_mut();
        let cam = comp.resolve_camera_mut();
        match drag.mode {
            CameraNavMode::Orbit => {
                let base_rot = if event.locked {
                    cam.transform.rotation.evaluate(self.current_frame)
                } else {
                    drag.start_rot
                };
                let new_rot = [
                    (base_rot[0] + dy * 0.4).clamp(-89.0, 89.0),
                    base_rot[1] + dx * 0.4,
                    base_rot[2],
                ];
                cam.transform
                    .rotation
                    .set_value_at_frame(self.current_frame, new_rot);
            }
            CameraNavMode::Pan => {
                let base_pos = if event.locked {
                    cam.transform.position.evaluate(self.current_frame)
                } else {
                    drag.start_pos
                };
                let new_pos = [
                    base_pos[0] - dx * 1.5,
                    base_pos[1] - dy * 1.5,
                    base_pos[2],
                ];
                cam.transform
                    .position
                    .set_value_at_frame(self.current_frame, new_pos);
            }
            CameraNavMode::Dolly => {
                let base_pos = if event.locked {
                    cam.transform.position.evaluate(self.current_frame)
                } else {
                    drag.start_pos
                };
                let new_pos = [base_pos[0], base_pos[1], base_pos[2] + dy * 3.0];
                cam.transform
                    .position
                    .set_value_at_frame(self.current_frame, new_pos);
            }
        }
        self.mark_project_changed();
        self.sync_bindings_logged();
        true
    }
}

pub(crate) fn build_viewport_accessibility_items(
    studio: &AfterEffectsStudio,
) -> Vec<ame_ui::app::CanvasAccessibilityItem> {
    use ame_ui::app::{CanvasAccessibilityItem, CanvasItemRole};
    let comp = studio.project_model.active_composition();
    let mut items = Vec::with_capacity(comp.layers.len() + 16);
    items.push(CanvasAccessibilityItem {
        label: comp.name.clone(),
        role: CanvasItemRole::Label,
        x: 8.0,
        y: 8.0,
        width: 240.0,
        height: 24.0,
        value: Some(format!("{}x{}", comp.width, comp.height)),
        selected: None,
        tooltip: Some(format!("{} ({}x{})", comp.name, comp.width, comp.height)),
        action: None,
        hovered: false,
    });
    let frame = studio.current_frame;
    for (idx, layer) in comp.layers.iter().take(64).enumerate() {
        let is_selected = studio.selected_layer_id.as_deref() == Some(layer.id.as_str());
        let (x, y, width, height) = if let Some(mapping) = studio.viewport_mapping {
            let gizmo = compute_layer_screen_gizmo(comp, layer, frame, mapping);
            let min_x = gizmo.corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
            let max_x = gizmo.corners.iter().map(|c| c.0).fold(f64::NEG_INFINITY, f64::max);
            let min_y = gizmo.corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
            let max_y = gizmo.corners.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max);
            (
                min_x as f32,
                min_y as f32,
                (max_x - min_x).max(16.0) as f32,
                (max_y - min_y).max(16.0) as f32,
            )
        } else {
            (12.0, 36.0 + idx as f32 * 24.0, 220.0, 22.0)
        };
        items.push(CanvasAccessibilityItem {
            label: layer.name.clone(),
            role: CanvasItemRole::Button,
            x,
            y,
            width,
            height,
            value: Some(format!(
                "visible={} frames={}..={}",
                layer.visible, layer.in_frame, layer.out_frame
            )),
            selected: Some(is_selected),
            tooltip: Some(format!(
                "{} ({}..={})",
                layer.name, layer.in_frame, layer.out_frame
            )),
            action: Some(format!("select_layer_id:{}", layer.id)),
            hovered: false,
        });

        if is_selected && layer.visible && layer.is_active(frame) {
            if let Some(mapping) = studio.viewport_mapping {
                let gizmo = compute_layer_screen_gizmo(comp, layer, frame, mapping);
                items.push(CanvasAccessibilityItem {
                    label: format!("{} Anchor", layer.name),
                    role: CanvasItemRole::Button,
                    x: gizmo.anchor.0 as f32 - 8.0,
                    y: gizmo.anchor.1 as f32 - 8.0,
                    width: 16.0,
                    height: 16.0,
                    value: Some(format!("{:.1}, {:.1}", gizmo.pos[0], gizmo.pos[1])),
                    selected: Some(true),
                    tooltip: Some(format!("Anchor ({:.1}, {:.1})", gizmo.pos[0], gizmo.pos[1])),
                    action: Some("tool_select".to_owned()),
                    hovered: false,
                });
                items.push(CanvasAccessibilityItem {
                    label: format!("{} Rotation", layer.name),
                    role: CanvasItemRole::Slider,
                    x: gizmo.rotation_handle.0 as f32 - 10.0,
                    y: gizmo.rotation_handle.1 as f32 - 10.0,
                    width: 20.0,
                    height: 20.0,
                    value: Some(format!("{:.1}°", gizmo.rotation)),
                    selected: Some(studio.viewport_rotation_drag.is_some()),
                    tooltip: Some(format!("Rotation {:.1}°", gizmo.rotation)),
                    action: Some("tool_select".to_owned()),
                    hovered: false,
                });
                for (ci, &(cx, cy)) in gizmo.corners.iter().enumerate() {
                    items.push(CanvasAccessibilityItem {
                        label: format!("{} Corner {}", layer.name, ci + 1),
                        role: CanvasItemRole::Button,
                        x: cx as f32 - 8.0,
                        y: cy as f32 - 8.0,
                        width: 16.0,
                        height: 16.0,
                        value: Some(format!("{:.0}% x {:.0}%", gizmo.scale[0], gizmo.scale[1])),
                        selected: Some(studio.viewport_scale_drag.is_some()),
                        tooltip: Some(format!(
                            "Scale ({:.1}%, {:.1}%)",
                            gizmo.scale[0], gizmo.scale[1]
                        )),
                        action: Some("tool_select".to_owned()),
                        hovered: false,
                    });
                }
                let (map_left, map_top, scale_x, scale_y) = mapping;
                if let Some(mask_id) = studio.selected_mask_id.as_deref() {
                    if let Some(mask) = layer.masks.iter().find(|m| m.id == mask_id) {
                        for (vi, &[vx, vy]) in mask
                            .path
                            .vertices
                            .evaluate(frame)
                            .iter()
                            .take(32)
                            .enumerate()
                        {
                            let sx = (map_left + f64::from(vx) * scale_x) as f32;
                            let sy = (map_top + f64::from(vy) * scale_y) as f32;
                            items.push(CanvasAccessibilityItem {
                                label: format!("{} Vertex {}", mask.name, vi + 1),
                                role: CanvasItemRole::Button,
                                x: sx - 7.0,
                                y: sy - 7.0,
                                width: 14.0,
                                height: 14.0,
                                value: Some(format!("{:.1}, {:.1}", vx, vy)),
                                selected: Some(true),
                                tooltip: Some(format!(
                                    "{} Vertex {} ({:.1}, {:.1})",
                                    mask.name,
                                    vi + 1,
                                    vx,
                                    vy
                                )),
                                action: Some("tool_pen".to_owned()),
                                hovered: false,
                            });
                        }
                    }
                }
            }
        }
    }
    if let Some([hx, hy]) = studio.viewport_hover_pos {
        for item in &mut items {
            let hx = hx as f32;
            let hy = hy as f32;
            item.hovered = hx >= item.x
                && hx <= item.x + item.width
                && hy >= item.y
                && hy <= item.y + item.height;
        }
    }
    items
}

pub(crate) fn build_timeline_accessibility_items(
    studio: &AfterEffectsStudio,
) -> Vec<ame_ui::app::CanvasAccessibilityItem> {
    use ame_ui::app::{CanvasAccessibilityItem, CanvasItemRole};
    let comp = studio.project_model.active_composition();
    let duration = comp.duration_frames.max(1);
    let (timeline_start, visible_frames) = studio.timeline_window(duration);
    let tl_w = studio.timeline_width.max(240.0);
    let playhead_x =
        (tl_w * (f64::from(studio.current_frame) - timeline_start) / visible_frames) as f32;
    let mut items = Vec::with_capacity(comp.layers.len() + 1);
    items.push(CanvasAccessibilityItem {
        label: "Playhead".to_owned(),
        role: CanvasItemRole::Slider,
        x: (playhead_x - 8.0).max(0.0),
        y: 0.0,
        width: 16.0,
        height: 24.0,
        value: Some(format!("frame {}", studio.current_frame)),
        selected: None,
        tooltip: Some(format!("Frame {}", studio.current_frame)),
        action: None,
        hovered: false,
    });
    for (idx, layer) in comp.layers.iter().take(64).enumerate() {
        let bar_x = (tl_w * (f64::from(layer.in_frame) - timeline_start) / visible_frames) as f32;
        let bar_end = (tl_w * (f64::from(layer.out_frame.saturating_add(1)) - timeline_start)
            / visible_frames) as f32;
        items.push(CanvasAccessibilityItem {
            label: layer.name.clone(),
            role: CanvasItemRole::Button,
            x: bar_x.max(0.0),
            y: 24.0 + idx as f32 * 28.0,
            width: (bar_end - bar_x).max(24.0),
            height: 24.0,
            value: Some(format!("{}..={}", layer.in_frame, layer.out_frame)),
            selected: Some(studio.selected_layer_id.as_deref() == Some(layer.id.as_str())),
            tooltip: Some(format!(
                "{} ({}..={})",
                layer.name, layer.in_frame, layer.out_frame
            )),
            action: Some(format!("select_layer_id:{}", layer.id)),
            hovered: false,
        });
    }
    if let Some([hx, hy]) = studio.timeline_hover_pos {
        let hx = hx as f32;
        let hy = hy as f32;
        for item in &mut items {
            item.hovered = hx >= item.x
                && hx <= item.x + item.width
                && hy >= item.y
                && hy <= item.y + item.height;
        }
    }
    items
}
