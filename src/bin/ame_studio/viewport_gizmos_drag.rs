use super::*;

impl KagariStudio {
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
            let _ = self
                .ui
                .set_binding("viewport_drag_active", Value::Bool(true));
            return true;
        }
        if (screen_point[0] - gizmo.anchor.0).hypot(screen_point[1] - gizmo.anchor.1) <= 12.0 {
            let start_anc = layer.transform.anchor_point.evaluate(self.current_frame);
            self.viewport_anchor_drag = Some((layer_id.to_owned(), start_anc, gizmo.pos, comp_point));
            let _ = self
                .ui
                .set_binding("viewport_drag_active", Value::Bool(true));
            return true;
        }
        if gizmo
            .corners
            .iter()
            .any(|&(cx, cy)| (screen_point[0] - cx).hypot(screen_point[1] - cy) <= 12.0)
        {
            self.viewport_scale_drag =
                Some((layer_id.to_owned(), gizmo.pos, gizmo.scale, comp_point));
            self.viewport_scale_axis = ScaleGizmoAxis::Both;
            let _ = self
                .ui
                .set_binding("viewport_drag_active", Value::Bool(true));
            return true;
        }
        if let Some((idx, _)) = gizmo
            .edge_midpoints()
            .into_iter()
            .enumerate()
            .find(|(_, (mx, my))| (screen_point[0] - mx).hypot(screen_point[1] - my) <= 10.0)
        {
            self.viewport_scale_drag =
                Some((layer_id.to_owned(), gizmo.pos, gizmo.scale, comp_point));
            self.viewport_scale_axis = if idx % 2 == 0 {
                ScaleGizmoAxis::Vertical
            } else {
                ScaleGizmoAxis::Horizontal
            };
            let _ = self
                .ui
                .set_binding("viewport_drag_active", Value::Bool(true));
            return true;
        }
        false
    }

    pub(crate) fn update_layer_scale_drag(
        &mut self,
        comp_point: [f64; 2],
        shift_uniform: bool,
    ) -> bool {
        let Some((ref layer_id, pos, start_scale, start_point)) = self.viewport_scale_drag.clone()
        else {
            return false;
        };
        let axis = if shift_uniform {
            ScaleGizmoAxis::Both
        } else {
            self.viewport_scale_axis
        };
        let next_scale = match axis {
            ScaleGizmoAxis::Horizontal => {
                let r = ((comp_point[0] - f64::from(pos[0])).abs().max(1.0)
                    / (start_point[0] - f64::from(pos[0])).abs().max(1.0))
                    as f32;
                [(start_scale[0] * r).clamp(1.0, 2000.0), start_scale[1]]
            }
            ScaleGizmoAxis::Vertical => {
                let r = ((comp_point[1] - f64::from(pos[1])).abs().max(1.0)
                    / (start_point[1] - f64::from(pos[1])).abs().max(1.0))
                    as f32;
                [start_scale[0], (start_scale[1] * r).clamp(1.0, 2000.0)]
            }
            ScaleGizmoAxis::Both => {
                let s = (start_point[0] - f64::from(pos[0]))
                    .hypot(start_point[1] - f64::from(pos[1]))
                    .max(1.0);
                let c = (comp_point[0] - f64::from(pos[0]))
                    .hypot(comp_point[1] - f64::from(pos[1]))
                    .max(1.0);
                let r = (c / s) as f32;
                [
                    (start_scale[0] * r).clamp(1.0, 2000.0),
                    (start_scale[1] * r).clamp(1.0, 2000.0),
                ]
            }
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == *layer_id && !l.locked)
        {
            layer
                .transform
                .scale
                .set_value_at_frame(self.current_frame, next_scale);
            self.mark_project_changed();
            self.sync_selected_layer_controls();
        }
        true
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
        }
        true
    }

    pub(crate) fn update_layer_anchor_drag(&mut self, comp_point: [f64; 2], shift_snap: bool) -> bool {
        let Some((ref layer_id, start_anc, start_pos, start_point)) = self.viewport_anchor_drag.clone()
        else {
            return false;
        };
        let frame = self.current_frame;
        let comp = self.project_model.active_composition();
        let Some(layer) = comp.layers.iter().find(|l| l.id == *layer_id && !l.locked) else {
            return false;
        };
        let scale = layer.transform.scale.evaluate(frame);
        let rot = layer.transform.rotation.evaluate(frame);
        let (mut dx, mut dy) = (comp_point[0] - start_point[0], comp_point[1] - start_point[1]);
        if shift_snap {
            dx = (dx / 10.0).round() * 10.0;
            dy = (dy / 10.0).round() * 10.0;
        }
        let rad = f64::from(rot).to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        let lx = dx * cos_r + dy * sin_r;
        let ly = -dx * sin_r + dy * cos_r;
        let sx = f64::from(scale[0]) / 100.0;
        let sy = f64::from(scale[1]) / 100.0;
        let sx = if sx.abs() < 1e-4 { 1.0 } else { sx };
        let sy = if sy.abs() < 1e-4 { 1.0 } else { sy };
        let next_anc = [start_anc[0] + (lx / sx) as f32, start_anc[1] + (ly / sy) as f32];
        let next_pos = [start_pos[0] + dx as f32, start_pos[1] + dy as f32];
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == *layer_id && !l.locked)
        {
            layer
                .transform
                .anchor_point
                .set_value_at_frame(frame, next_anc);
            layer
                .transform
                .position
                .set_value_at_frame(frame, next_pos);
            self.mark_project_changed();
            self.sync_selected_layer_controls();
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
                let new_pos = [base_pos[0] - dx * 1.5, base_pos[1] - dy * 1.5, base_pos[2]];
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
        true
    }
}
