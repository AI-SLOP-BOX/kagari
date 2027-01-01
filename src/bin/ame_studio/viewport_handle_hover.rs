use super::super::*;

impl KagariStudio {
    /// Pre-grab readout for the transform handle under the pointer: shows which
    /// property a drag will affect and its current value before clicking. When
    /// no handle is hovered, previews the magnetic alignment guide that will
    /// catch the layer if the user starts dragging here.
    pub(crate) fn draw_viewport_handle_hover(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        if self.clean_feed_enabled
            || self.selected_tool != "Selection"
            || self.viewport_drag.is_some()
            || self.viewport_scale_drag.is_some()
            || self.viewport_rotation_drag.is_some()
            || self.viewport_anchor_drag.is_some()
        {
            return;
        }
        let (Some([hx, hy]), Some(mapping)) = (self.viewport_hover_pos, self.viewport_mapping)
        else {
            return;
        };
        if width < 180.0 || height < 100.0 {
            return;
        }
        let comp = self.project_model.active_composition();
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = comp
            .layers
            .iter()
            .find(|l| l.id == layer_id && !l.locked && l.visible && l.is_active(self.current_frame))
        else {
            return;
        };
        let g = crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
            comp,
            layer,
            self.current_frame,
            mapping,
        );
        let rot = layer.transform.rotation.evaluate(self.current_frame);
        let scale = layer.transform.scale.evaluate(self.current_frame);
        let anc = layer.transform.anchor_point.evaluate(self.current_frame);
        let near = |pt: (f64, f64), r: f64| (hx - pt.0).hypot(hy - pt.1) <= r;
        #[allow(clippy::type_complexity)]
        let handle_hit: Option<((f64, f64), String, (u8, u8, u8))> = if near(g.rotation_handle, 12.0) {
            Some((g.rotation_handle, format!("Rotate · {rot:.1}°"), (245, 150, 80)))
        } else if near(g.anchor, 12.0) {
            Some((g.anchor, format!("Anchor · {:.1}, {:.1}", anc[0], anc[1]), (255, 178, 104)))
        } else {
            g.corners
                .iter()
                .find(|&&c| near(c, 12.0))
                .map(|&c| (c, format!("Scale XY · {:.0}% × {:.0}%", scale[0], scale[1]), (86, 214, 240)))
                .or_else(|| {
                    g.edge_midpoints().into_iter().enumerate().find_map(|(i, pt)| {
                        near(pt, 10.0).then(|| {
                            if i % 2 == 0 {
                                (pt, format!("Scale Y · {:.0}%", scale[1]), (86, 214, 240))
                            } else {
                                (pt, format!("Scale X · {:.0}%", scale[0]), (86, 214, 240))
                            }
                        })
                    })
                })
        };
        let (hpt_x, hpt_y, label, accent) = match handle_hit {
            Some((pt, label, accent)) => (pt.0, pt.1, label, accent),
            None => {
                // Pre-grab magnetic attraction: show the guide that is about to catch.
                let (left, top, scx, scy) = mapping;
                let (cx, cy) = ((hx - left) / scx, (hy - top) / scy);
                let guides = crate::ame_studio_viewport_gizmos::viewport_snap_guides(
                    comp,
                    self.current_frame,
                    Some(layer_id),
                );
                let snap_x = guides
                    .0
                    .iter()
                    .filter(|g| (cx - f64::from(g.coord)).abs() <= 6.0 / scx.max(1e-3))
                    .min_by_key(|g| g.priority)
                    .copied();
                let snap_y = guides
                    .1
                    .iter()
                    .filter(|g| (cy - f64::from(g.coord)).abs() <= 6.0 / scy.max(1e-3))
                    .min_by_key(|g| g.priority)
                    .copied();
                let ghost = Color::from_rgba8(96, 218, 255, 72);
                if let Some(g) = snap_x {
                    let sx = x + left + f64::from(g.coord) * scx;
                    scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, ghost, None,
                        &Line::new((sx, y), (sx, y + height)));
                }
                if let Some(g) = snap_y {
                    let sy = y + top + f64::from(g.coord) * scy;
                    scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, ghost, None,
                        &Line::new((x, sy), (x + width, sy)));
                }
                let label = match (snap_x, snap_y) {
                    (None, None) => return,
                    (Some(gx), Some(gy)) => format!("SNAP · {}/{}", gx.label, gy.label),
                    (Some(g), None) | (None, Some(g)) => format!("SNAP · {}", g.label),
                };
                (hx, hy, label, (96, 218, 255))
            }
        };
        draw_viewport_hover_pill(
            scene, context, bounds, x, y, width, height, hpt_x, hpt_y, &label, accent,
        );
    }
}

fn draw_viewport_hover_pill(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    hpt_x: f64,
    hpt_y: f64,
    label: &str,
    accent: (u8, u8, u8),
) {
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct HandlePillKey {
        label: String,
        scale: u32,
        accent: (u8, u8, u8),
    }
    let key = HandlePillKey {
        label: label.to_owned(),
        scale: bounds.scale_factor.to_bits(),
        accent,
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<HandlePillKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(96)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 96 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        let light = |c: u8| (f64::from(c) * 0.55 + 255.0 * 0.45) as u8;
        context.draw_text(
            &mut scratch,
            bounds,
            label,
            0.0,
            0.0,
            9.5,
            Color::from_rgb8(light(accent.0), light(accent.1), light(accent.2)),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(label, 96.0, 280.0);
    let pill_h = 16.0;
    let px = (x + hpt_x + 12.0).clamp(x + 4.0, (x + width - pill_w - 4.0).max(x + 4.0));
    let py = (y + hpt_y + 12.0).clamp(y + 40.0, (y + height - pill_h - 4.0).max(y + 40.0));
    let hx_scene = x + hpt_x;
    let hy_scene = y + hpt_y;
    if !(px..px + pill_w).contains(&hx_scene) || !(py..py + pill_h).contains(&hy_scene) {
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(accent.0, accent.1, accent.2, 130),
            None,
            &Line::new((hx_scene, hy_scene), (px + 4.0, py + pill_h * 0.5)),
        );
    }
    let rect = RoundedRect::new(px, py, px + pill_w, py + pill_h, 4.0);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(14, 18, 24, 235), None, &rect);
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(accent.0, accent.1, accent.2, 220),
        None,
        &rect,
    );
    scene.append(cache.get(&key).unwrap(), Some(Affine::translate((px + 7.0, py + 2.5))));
}
