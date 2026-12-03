use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::timeline::PuppetPin;

impl AfterEffectsStudio {
    pub(crate) fn handle_puppet_pointer(
        &mut self,
        event: &CanvasPointerEvent,
        point: [f64; 2],
        scale_x: f64,
    ) -> bool {
        if self.selected_tool != "Puppet" {
            self.puppet_pin_drag = None;
            return false;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            self.puppet_pin_drag = None;
            return false;
        };
        let frame = self.current_frame;
        let hit_radius = 14.0 / scale_x.max(0.1);
        let pos = [point[0] as f32, point[1] as f32];

        match event.phase {
            CanvasPointerPhase::Down => {
                let comp = self.project_model.active_composition_mut();
                let Some(layer) = comp
                    .layers
                    .iter_mut()
                    .find(|l| l.id == layer_id && !l.locked)
                else {
                    return false;
                };
                let hit_idx = layer.puppet_pins.iter().position(|pin| {
                    let p = pin.position.evaluate(frame);
                    (f64::from(p[0]) - point[0]).hypot(f64::from(p[1]) - point[1]) <= hit_radius
                });
                let remove_requested = event.modifiers.alt
                    || event.button == Some(ame_ui::event::PointerButton::Secondary);
                if remove_requested {
                    if let Some(idx) = hit_idx {
                        layer.puppet_pins.remove(idx);
                        self.puppet_pin_drag = None;
                        self.mark_project_changed();
                    }
                    return true;
                }
                if let Some(idx) = hit_idx {
                    self.puppet_pin_drag = Some(idx);
                    return true;
                }
                let mut next_num = layer.puppet_pins.len() + 1;
                let pin_id = loop {
                    let candidate = format!("puppet_pin_{next_num}");
                    if layer.puppet_pins.iter().all(|p| p.id != candidate) {
                        break candidate;
                    }
                    next_num += 1;
                };
                let pin = PuppetPin::new(pin_id, format!("パペットピン {next_num}"), pos);
                layer.puppet_pins.push(pin);
                self.puppet_pin_drag = Some(layer.puppet_pins.len() - 1);
                self.mark_project_changed();
                true
            }
            CanvasPointerPhase::Moved => {
                let Some(pin_idx) = self.puppet_pin_drag else {
                    return false;
                };
                let comp = self.project_model.active_composition_mut();
                let Some(layer) = comp
                    .layers
                    .iter_mut()
                    .find(|l| l.id == layer_id && !l.locked)
                else {
                    self.puppet_pin_drag = None;
                    return false;
                };
                let Some(pin) = layer.puppet_pins.get_mut(pin_idx) else {
                    self.puppet_pin_drag = None;
                    return false;
                };
                match &mut pin.position {
                    Animatable::Constant(v) => {
                        if frame == 0 {
                            *v = pos;
                        } else {
                            let rest = pin.comp_source;
                            pin.position = Animatable::new_animated(vec![
                                Keyframe::new(0, rest, InterpolationType::Linear),
                                Keyframe::new(frame, pos, InterpolationType::Linear),
                            ]);
                        }
                    }
                    Animatable::Animated(kfs) => {
                        if let Some(existing) = kfs.iter_mut().find(|k| k.frame == frame) {
                            existing.value = pos;
                        } else {
                            kfs.push(Keyframe::new(frame, pos, InterpolationType::Linear));
                            kfs.sort_by_key(|k| k.frame);
                        }
                    }
                }
                self.mark_project_changed();
                true
            }
            CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled => {
                if self.puppet_pin_drag.take().is_some() {
                    self.mark_project_changed();
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub(crate) fn draw_puppet_pin_overlays(&self, scene: &mut Scene) {
        if self.selected_tool != "Puppet" {
            return;
        }
        let Some((map_left, map_top, scale_x, scale_y)) = self.viewport_mapping else {
            return;
        };
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
        else {
            return;
        };
        let frame = self.current_frame;
        for (idx, pin) in layer.puppet_pins.iter().enumerate() {
            let rx = map_left + f64::from(pin.comp_source[0]) * scale_x;
            let ry = map_top + f64::from(pin.comp_source[1]) * scale_y;
            let cur = pin.position.evaluate(frame);
            let cx = map_left + f64::from(cur[0]) * scale_x;
            let cy = map_top + f64::from(cur[1]) * scale_y;

            if (cx - rx).hypot(cy - ry) > 1.0 {
                scene.stroke(
                    &vello::kurbo::Stroke::new(1.5),
                    vello::kurbo::Affine::IDENTITY,
                    vello::peniko::Color::from_rgba8(148, 163, 184, 180),
                    None,
                    &vello::kurbo::Line::new((rx, ry), (cx, cy)),
                );
                scene.stroke(
                    &vello::kurbo::Stroke::new(1.5),
                    vello::kurbo::Affine::IDENTITY,
                    vello::peniko::Color::from_rgba8(148, 163, 184, 180),
                    None,
                    &vello::kurbo::Circle::new((rx, ry), 4.0),
                );
            }

            let fill_color = if self.puppet_pin_drag == Some(idx) {
                vello::peniko::Color::from_rgba8(249, 115, 22, 255)
            } else {
                vello::peniko::Color::from_rgba8(250, 204, 21, 255)
            };
            let handle = vello::kurbo::Circle::new((cx, cy), 6.0);
            scene.fill(
                vello::peniko::Fill::NonZero,
                vello::kurbo::Affine::IDENTITY,
                fill_color,
                None,
                &handle,
            );
            scene.stroke(
                &vello::kurbo::Stroke::new(1.5),
                vello::kurbo::Affine::IDENTITY,
                vello::peniko::Color::from_rgba8(15, 23, 42, 240),
                None,
                &handle,
            );
        }
    }
}
