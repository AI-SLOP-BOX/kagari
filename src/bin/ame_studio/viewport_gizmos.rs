//! Canonical transform gizmo geometry & rendering (shared by overlays, pointer hit-tests, and cursors).

use super::*;
use kagari_vfx::core::timeline::{Composition, Layer, LayerType, ShapeType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScaleGizmoAxis {
    Both,
    Horizontal,
    Vertical,
}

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

impl LayerScreenGizmo {
    /// Returns top, right, bottom, and left edge midpoints in screen coordinates.
    pub(crate) fn edge_midpoints(&self) -> [(f64, f64); 4] {
        let mid = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        [
            mid(self.corners[0], self.corners[1]),
            mid(self.corners[1], self.corners[2]),
            mid(self.corners[2], self.corners[3]),
            mid(self.corners[3], self.corners[0]),
        ]
    }
}

fn image_gizmo_size(path: &str) -> (f64, f64) {
    use kagari_vfx::core::image_cache::{image_dimensions, with_image_cache};
    with_image_cache(|cache| cache.get(path).map(|image| (image.width, image.height)))
        .or_else(|| image_dimensions(path))
        .map(|(w, h)| (f64::from(w), f64::from(h)))
        .unwrap_or((200.0, 200.0))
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
        LayerType::Image { path } => (image_gizmo_size(path), false),
        LayerType::Video { frames_dir, .. } => {
            let size = kagari_vfx::core::video_decode::ondemand_dimensions(frames_dir)
                .map(|(w, h)| (f64::from(w), f64::from(h)))
                .unwrap_or_else(|| {
                    let first = kagari_vfx::core::video_import::frame_path_in_dir(frames_dir, 0);
                    image_gizmo_size(&first.to_string_lossy())
                });
            (size, false)
        }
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
        &Stroke::new(2.8),
        Affine::IDENTITY,
        Color::from_rgba8(8, 10, 14, 150),
        None,
        &box_path,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(116, 182, 246, 225),
        None,
        &box_path,
    );

    // Stem + circular Rotation Handle
    scene.stroke(
        &Stroke::new(2.8),
        Affine::IDENTITY,
        Color::from_rgba8(8, 10, 14, 150),
        None,
        &Line::new(top_mid, rot_handle),
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(116, 182, 246, 225),
        None,
        &Line::new(top_mid, rot_handle),
    );
    let rot_knob =
        vello::kurbo::Circle::new(rot_handle, if rot_hovered || rotating { 6.0 } else { 4.5 });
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

    // Corner & Edge-Midpoint Scale Handles
    let draw_handle = |scene: &mut Scene, pt: (f64, f64), half: f64, hovered: bool| {
        let handle = RoundedRect::new(
            pt.0 - half,
            pt.1 - half,
            pt.0 + half,
            pt.1 + half,
            1.0,
        );
        let fill = if hovered {
            Color::from_rgb8(86, 214, 240)
        } else {
            Color::from_rgb8(238, 244, 252)
        };
        scene.fill(Fill::NonZero, Affine::IDENTITY, fill, None, &handle);
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgb8(58, 112, 176),
            None,
            &handle,
        );
    };
    for (idx, pt) in corners.into_iter().enumerate() {
        let hovered = is_hovered(gizmo.corners[idx], 12.0);
        draw_handle(scene, pt, if hovered { 5.0 } else { 3.5 }, hovered);
    }
    for (idx, raw_pt) in gizmo.edge_midpoints().into_iter().enumerate() {
        let hovered = is_hovered(raw_pt, 10.0);
        let _ = idx;
        draw_handle(
            scene,
            shift(raw_pt),
            if hovered { 4.5 } else { 3.0 },
            hovered,
        );
    }

    // AE Anchor crosshair
    let anchor_circle = vello::kurbo::Circle::new(anchor, if anchor_hovered { 7.0 } else { 5.0 });
    let anchor_color = if anchor_hovered {
        Color::from_rgb8(255, 178, 104)
    } else {
        Color::from_rgba8(255, 206, 158, 225)
    };
    scene.stroke(
        &Stroke::new(if anchor_hovered { 1.8 } else { 1.2 }),
        Affine::IDENTITY,
        anchor_color,
        None,
        &anchor_circle,
    );
    scene.stroke(
        &Stroke::new(1.1),
        Affine::IDENTITY,
        anchor_color,
        None,
        &Line::new((anchor.0 - 7.0, anchor.1), (anchor.0 + 7.0, anchor.1)),
    );
    scene.stroke(
        &Stroke::new(1.1),
        Affine::IDENTITY,
        anchor_color,
        None,
        &Line::new((anchor.0, anchor.1 - 7.0), (anchor.0, anchor.1 + 7.0)),
    );
}

impl KagariStudio {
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
        if self.viewport_anchor_drag.is_some() {
            return CursorIcon::Move;
        }
        if self.selected_tool == "Selection" {
            if self
                .light_gizmo_screen_positions(self.current_frame)
                .iter()
                .any(|(_, cx, cy)| (x - cx).hypot(y - cy) <= 14.0)
            {
                return CursorIcon::Move;
            }
            if let (Some(mapping), Some(id)) =
                (self.viewport_mapping, self.selected_layer_id.as_deref())
            {
                let comp = self.project_model.active_composition();
                if let Some(layer) = comp.layers.iter().find(|l| l.id == id && !l.locked) {
                    let g = compute_layer_screen_gizmo(comp, layer, self.current_frame, mapping);
                    if (x - g.rotation_handle.0).hypot(y - g.rotation_handle.1) <= 12.0 {
                        return CursorIcon::Crosshair;
                    }
                    if (x - g.anchor.0).hypot(y - g.anchor.1) <= 12.0 {
                        return CursorIcon::Move;
                    }
                    if g.corners
                        .iter()
                        .any(|&(cx, cy)| (x - cx).hypot(y - cy) <= 12.0)
                    {
                        return CursorIcon::NwseResize;
                    }
                    if let Some((idx, _)) = g
                        .edge_midpoints()
                        .into_iter()
                        .enumerate()
                        .find(|(_, (mx, my))| (x - mx).hypot(y - my) <= 10.0)
                    {
                        return if idx % 2 == 0 {
                            CursorIcon::NsResize
                        } else {
                            CursorIcon::EwResize
                        };
                    }
                }
            }
        }
        if self.selected_tool == "Selection" && self.mask_vertex_hit_index(x, y).is_some() {
            return CursorIcon::Move;
        }
        if self.bezier_handle_hit_kind(x, y).is_some() {
            return CursorIcon::Move;
        }
        match self.selected_tool {
            "Hand" => CursorIcon::Grab,
            "Zoom" => CursorIcon::ZoomIn,
            "Text" => CursorIcon::Text,
            "Shape" | "Pen" | "RotoBrush" => CursorIcon::Crosshair,
            _ => CursorIcon::Default,
        }
    }
}

pub(crate) fn build_viewport_accessibility_items(
    studio: &KagariStudio,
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
    });
    let frame = studio.current_frame;
    for (idx, layer) in comp.layers.iter().take(64).enumerate() {
        let is_selected = studio.selected_layer_id.as_deref() == Some(layer.id.as_str());
        let (x, y, width, height) = if let Some(mapping) = studio.viewport_mapping {
            let gizmo = compute_layer_screen_gizmo(comp, layer, frame, mapping);
            let min_x = gizmo
                .corners
                .iter()
                .map(|c| c.0)
                .fold(f64::INFINITY, f64::min);
            let max_x = gizmo
                .corners
                .iter()
                .map(|c| c.0)
                .fold(f64::NEG_INFINITY, f64::max);
            let min_y = gizmo
                .corners
                .iter()
                .map(|c| c.1)
                .fold(f64::INFINITY, f64::min);
            let max_y = gizmo
                .corners
                .iter()
                .map(|c| c.1)
                .fold(f64::NEG_INFINITY, f64::max);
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
                            });
                        }
                    }
                }
            }
        }
    }
    items
}

pub(crate) fn build_timeline_accessibility_items(
    studio: &KagariStudio,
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
        });
    }
    items
}

/// A magnetic alignment line that a dragged layer can click onto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SnapGuide { pub(crate) coord: f32, pub(crate) label: &'static str, pub(crate) priority: u8 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ViewportSnap {
    pub(crate) position: [f32; 2],
    pub(crate) x_guide: Option<SnapGuide>,
    pub(crate) y_guide: Option<SnapGuide>,
}

/// Candidate magnetic lines: composition center, thirds, edges, and the
/// centers of other visible unlocked layers. Lower priority wins ties.
pub(crate) fn viewport_snap_guides(
    comp: &Composition, frame: u32, exclude_layer_id: Option<&str>,
) -> (Vec<SnapGuide>, Vec<SnapGuide>) {
    let w = comp.width.max(1) as f32;
    let h = comp.height.max(1) as f32;
    let mut xs = vec![
        SnapGuide { coord: w * 0.5, label: "CENTER", priority: 0 },
        SnapGuide { coord: w / 3.0, label: "1/3", priority: 1 },
        SnapGuide { coord: w * 2.0 / 3.0, label: "2/3", priority: 1 },
        SnapGuide { coord: 0.0, label: "EDGE", priority: 2 },
        SnapGuide { coord: w, label: "EDGE", priority: 2 },
    ];
    let mut ys = vec![
        SnapGuide { coord: h * 0.5, label: "CENTER", priority: 0 },
        SnapGuide { coord: h / 3.0, label: "1/3", priority: 1 },
        SnapGuide { coord: h * 2.0 / 3.0, label: "2/3", priority: 1 },
        SnapGuide { coord: 0.0, label: "EDGE", priority: 2 },
        SnapGuide { coord: h, label: "EDGE", priority: 2 },
    ];
    for layer in &comp.layers {
        if Some(layer.id.as_str()) == exclude_layer_id || layer.locked || !layer.visible || !layer.is_active(frame) {
            continue;
        }
        let pos = layer.transform.position.evaluate(frame);
        xs.push(SnapGuide { coord: pos[0], label: "LAYER", priority: 3 });
        ys.push(SnapGuide { coord: pos[1], label: "LAYER", priority: 3 });
    }
    (xs, ys)
}

/// Snaps each axis to the strongest magnetic guide within 6 screen pixels
/// (unless Alt is held), reporting which guides caught the layer.
pub(crate) fn snap_position_to_guides(
    pos: [f32; 2], scale_x: f64, scale_y: f64, alt_held: bool,
    guides: (&[SnapGuide], &[SnapGuide]),
) -> ViewportSnap {
    if alt_held {
        return ViewportSnap { position: pos, x_guide: None, y_guide: None };
    }
    let pick = |value: f32, scale: f64, candidates: &[SnapGuide]| -> (f32, Option<SnapGuide>) {
        let thresh = (6.0 / scale.max(1e-3)) as f32;
        let best = candidates.iter()
            .filter(|g| (value - g.coord).abs() <= thresh)
            .min_by(|a, b| a.priority.cmp(&b.priority)
                .then_with(|| (value - a.coord).abs().total_cmp(&(value - b.coord).abs())))
            .copied();
        (best.map_or(value, |g| g.coord), best)
    };
    let (x, x_guide) = pick(pos[0], scale_x, guides.0);
    let (y, y_guide) = pick(pos[1], scale_y, guides.1);
    ViewportSnap { position: [x, y], x_guide, y_guide }
}

/// Center-snap compatibility wrapper used by legacy callers and tests.
pub(crate) fn snap_position_to_comp_center(
    pos: [f32; 2], comp_width: u32, comp_height: u32, scale_x: f64, scale_y: f64, alt_held: bool,
) -> [f32; 2] {
    let w = comp_width.max(1) as f32;
    let h = comp_height.max(1) as f32;
    snap_position_to_guides(pos, scale_x, scale_y, alt_held, (
        &[SnapGuide { coord: w * 0.5, label: "CENTER", priority: 0 }],
        &[SnapGuide { coord: h * 0.5, label: "CENTER", priority: 0 }],
    )).position
}

#[cfg(test)]
mod tests {
    use super::{snap_position_to_comp_center, snap_position_to_guides, SnapGuide};

    #[test]
    fn snap_position_to_comp_center_snaps_within_threshold_and_respects_alt() {
        assert_eq!(snap_position_to_comp_center([964.0, 537.0], 1920, 1080, 1.0, 1.0, false), [960.0, 540.0]);
        assert_eq!(snap_position_to_comp_center([964.0, 537.0], 1920, 1080, 1.0, 1.0, true), [964.0, 537.0]);
        assert_eq!(snap_position_to_comp_center([980.0, 540.0], 1920, 1080, 1.0, 1.0, false), [980.0, 540.0]);
    }

    #[test]
    fn snap_position_to_guides_reports_strongest_magnetic_target() {
        let xs = [
            SnapGuide { coord: 960.0, label: "CENTER", priority: 0 },
            SnapGuide { coord: 640.0, label: "1/3", priority: 1 },
            SnapGuide { coord: 700.0, label: "LAYER", priority: 3 },
        ];
        let ys = [SnapGuide { coord: 540.0, label: "CENTER", priority: 0 }];
        let snap = snap_position_to_guides([697.0, 538.0], 1.0, 1.0, false, (&xs, &ys));
        assert_eq!(snap.position, [700.0, 540.0]);
        assert_eq!(snap.x_guide.unwrap().label, "LAYER");
        assert_eq!(snap.y_guide.unwrap().label, "CENTER");
        let tie = snap_position_to_guides([959.0, 540.0], 1.0, 1.0, false, (&xs, &ys));
        assert_eq!(tie.x_guide.unwrap().label, "CENTER");
        let bypass = snap_position_to_guides([697.0, 538.0], 1.0, 1.0, true, (&xs, &ys));
        assert_eq!(bypass.position, [697.0, 538.0]);
        assert!(bypass.x_guide.is_none());
    }
}

#[path = "viewport_gizmos_drag.rs"]
mod viewport_gizmos_drag;
