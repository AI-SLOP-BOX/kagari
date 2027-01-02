use super::*;

impl KagariStudio {
    #[allow(dead_code)]
    pub(crate) fn draw_color_wheels_canvas(
        &mut self,
        scene: &mut Scene,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.draw_color_wheels_canvas_inner(scene, None, x, y, width, height);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_color_wheels_canvas_with_text(
        &mut self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.draw_color_wheels_canvas_inner(scene, Some((context, bounds)), x, y, width, height);
    }

    fn draw_color_wheels_canvas_inner(
        &mut self,
        scene: &mut Scene,
        mut text_ctx: Option<(&mut CanvasContext<'_>, &CanvasBounds)>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.color_wheels_bounds = Some((x, y, width, height));
        let bg = vello::kurbo::RoundedRect::new(x, y, x + width, y + height, 6.0);
        scene.fill(
            vello::peniko::Fill::NonZero,
            vello::kurbo::Affine::IDENTITY,
            vello::peniko::Color::from_rgba8(18, 20, 26, 255),
            None,
            &bg,
        );

        let (lift, gamma, gain, hue_shift) = self.current_color_wheel_values();
        let slot_w = width / 3.0;
        let wheel_r = ((slot_w * 0.36).min((height - 26.0) * 0.42)).max(16.0);
        let norms = [
            ((lift + 0.5) / 1.0).clamp(0.0, 1.0),
            ((gamma - 0.2) / 2.0).clamp(0.0, 1.0),
            ((gain - 0.2) / 2.0).clamp(0.0, 1.0),
        ];
        let hue_norm = (hue_shift / 45.0).clamp(-1.0, 1.0);
        let ring_colors = [
            vello::peniko::Color::from_rgba8(245, 92, 92, 220),
            vello::peniko::Color::from_rgba8(245, 168, 72, 220),
            vello::peniko::Color::from_rgba8(236, 224, 82, 220),
            vello::peniko::Color::from_rgba8(96, 224, 128, 220),
            vello::peniko::Color::from_rgba8(78, 206, 232, 220),
            vello::peniko::Color::from_rgba8(98, 134, 248, 220),
            vello::peniko::Color::from_rgba8(192, 108, 245, 220),
            vello::peniko::Color::from_rgba8(242, 96, 178, 220),
        ];

        for (i, &_norm) in norms.iter().enumerate() {
            let cx = x + slot_w * (i as f64 + 0.5);
            let cy = y + wheel_r + 12.0;
            let active = self
                .color_wheel_drag
                .is_some_and(|drag| drag.wheel_index == i);
            let hovered = self.color_wheels_hover == Some(i);

            let disk = vello::kurbo::Circle::new((cx, cy), wheel_r);
            scene.fill(
                vello::peniko::Fill::NonZero,
                vello::kurbo::Affine::IDENTITY,
                vello::peniko::Color::from_rgba8(26, 29, 38, 255),
                None,
                &disk,
            );
            for (seg, color) in ring_colors.iter().enumerate() {
                let a0 = (seg as f64 / ring_colors.len() as f64) * std::f64::consts::TAU;
                let a1 = ((seg + 1) as f64 / ring_colors.len() as f64) * std::f64::consts::TAU;
                let arc = vello::kurbo::Arc::new((cx, cy), (wheel_r, wheel_r), a0, a1 - a0, 0.0);
                scene.stroke(
                    &vello::kurbo::Stroke::new(3.0),
                    vello::kurbo::Affine::IDENTITY,
                    *color,
                    None,
                    &arc,
                );
            }
            if hovered && !active {
                scene.stroke(
                    &vello::kurbo::Stroke::new(1.4),
                    vello::kurbo::Affine::IDENTITY,
                    vello::peniko::Color::from_rgba8(150, 210, 255, 190),
                    None,
                    &vello::kurbo::Circle::new((cx, cy), wheel_r + 4.0),
                );
            }
            let hline = vello::kurbo::Line::new((cx - wheel_r + 4.0, cy), (cx + wheel_r - 4.0, cy));
            let vline = vello::kurbo::Line::new((cx, cy - wheel_r + 4.0), (cx, cy + wheel_r - 4.0));
            let cross_col = vello::peniko::Color::from_rgba8(72, 78, 92, 160);
            scene.stroke(
                &vello::kurbo::Stroke::new(1.0),
                vello::kurbo::Affine::IDENTITY,
                cross_col,
                None,
                &hline,
            );
            scene.stroke(
                &vello::kurbo::Stroke::new(1.0),
                vello::kurbo::Affine::IDENTITY,
                cross_col,
                None,
                &vline,
            );

            // Handle dot: horizontal = hue shift, vertical = lift/gamma/gain offset
            let dy_offset = -(f64::from(norms[i]) - 0.5) * 2.0 * (wheel_r - 7.0);
            let dx_offset = f64::from(hue_norm) * (wheel_r - 7.0) * 0.65;
            let handle_pos = (cx + dx_offset, cy + dy_offset);
            if active {
                let glow = vello::kurbo::Circle::new(handle_pos, 8.5);
                scene.fill(
                    vello::peniko::Fill::NonZero,
                    vello::kurbo::Affine::IDENTITY,
                    vello::peniko::Color::from_rgba8(255, 164, 64, 70),
                    None,
                    &glow,
                );
            }
            let handle = vello::kurbo::Circle::new(handle_pos, 4.5);
            scene.fill(
                vello::peniko::Fill::NonZero,
                vello::kurbo::Affine::IDENTITY,
                if active {
                    vello::peniko::Color::from_rgba8(255, 164, 64, 255)
                } else {
                    vello::peniko::Color::from_rgba8(242, 245, 250, 255)
                },
                None,
                &handle,
            );
            scene.stroke(
                &vello::kurbo::Stroke::new(1.2),
                vello::kurbo::Affine::IDENTITY,
                vello::peniko::Color::from_rgba8(10, 12, 16, 220),
                None,
                &handle,
            );

            // Bottom master bar per wheel
            let bar_w = slot_w * 0.72;
            let bar_x = cx - bar_w * 0.5;
            let bar_y = y + height - 14.0;
            let track =
                vello::kurbo::RoundedRect::new(bar_x, bar_y, bar_x + bar_w, bar_y + 5.0, 2.5);
            scene.fill(
                vello::peniko::Fill::NonZero,
                vello::kurbo::Affine::IDENTITY,
                vello::peniko::Color::from_rgba8(40, 44, 54, 255),
                None,
                &track,
            );
            let fill_w = (bar_w * f64::from(norms[i])).max(3.0);
            let fill =
                vello::kurbo::RoundedRect::new(bar_x, bar_y, bar_x + fill_w, bar_y + 5.0, 2.5);
            scene.fill(
                vello::peniko::Fill::NonZero,
                vello::kurbo::Affine::IDENTITY,
                vello::peniko::Color::from_rgba8(243, 156, 41, 235),
                None,
                &fill,
            );
            let wheel_label = match i {
                0 => format!("Lift {lift:+.2}"),
                1 => format!("Gamma {gamma:.2}"),
                _ => format!("Gain {gain:.2}"),
            };
            if let Some((ref mut context, bounds)) = text_ctx {
                context.draw_text(
                    scene,
                    bounds,
                    &wheel_label,
                    bar_x,
                    bar_y - 13.0,
                    9.5,
                    if hovered || active {
                        vello::peniko::Color::from_rgb8(238, 246, 255)
                    } else {
                        vello::peniko::Color::from_rgb8(216, 224, 236)
                    },
                    None,
                );
            }
        }
    }

    pub(crate) fn handle_scopes_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        let hover = !matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        );
        let hover_changed = hover != self.color_scope_hover;
        self.color_scope_hover = hover;
        if matches!(
            event.phase,
            CanvasPointerPhase::Down | CanvasPointerPhase::Up
        ) && event.button == Some(ame_ui::event::PointerButton::Primary)
        {
            if event.phase == CanvasPointerPhase::Up {
                self.color_scope_mode = self.color_scope_mode.next();
                self.sync_bindings_logged();
                self.request_ui_redraw();
            }
            return true;
        }
        hover_changed
            && matches!(
                event.phase,
                CanvasPointerPhase::Enter | CanvasPointerPhase::Moved
            )
    }

    pub(crate) fn handle_color_wheels_canvas_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        let hover = if matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        ) {
            None
        } else if let Some((_, _, w, h)) = self.color_wheels_bounds {
            if event.x >= 0.0 && event.x <= w && event.y >= 0.0 && event.y <= h {
                Some(((event.x / (w.max(1.0) / 3.0)).floor() as usize).min(2))
            } else {
                None
            }
        } else {
            None
        };
        let hover_changed = hover != self.color_wheels_hover;
        self.color_wheels_hover = hover;
        match event.phase {
            CanvasPointerPhase::Down
                if event.button == Some(ame_ui::event::PointerButton::Primary) =>
            {
                let width = self.color_wheels_bounds.map_or(300.0, |b| b.2.max(1.0));
                let local_x = event.x;
                let wheel_index = ((local_x / (width / 3.0)).floor() as usize).min(2);
                let (mut lift, mut gamma, mut gain, hue) = self.current_color_wheel_values();
                if event.click_count >= 2 {
                    match wheel_index {
                        0 => lift = 0.0,
                        1 => gamma = 1.0,
                        _ => gain = 1.0,
                    }
                    if self.apply_color_wheel_values(lift, gamma, gain, hue) {
                        self.mark_project_changed();
                        self.sync_bindings_logged();
                        self.request_ui_redraw();
                    }
                    self.color_wheel_drag = None;
                    return true;
                }
                let initial_value = match wheel_index {
                    0 => lift,
                    1 => gamma,
                    _ => gain,
                };
                self.color_wheel_drag = Some(ColorWheelDrag {
                    wheel_index,
                    start_x: event.x,
                    start_y: event.y,
                    initial_value,
                    initial_hue_shift: hue,
                    changed: false,
                });
                true
            }
            CanvasPointerPhase::Moved => {
                let Some(mut drag) = self.color_wheel_drag else {
                    return hover_changed;
                };
                let (mut lift, mut gamma, mut gain, _) = self.current_color_wheel_values();
                let dy = drag.start_y - event.y;
                let dx = event.x - drag.start_x;
                let next_hue = (drag.initial_hue_shift + dx as f32 * 0.45).clamp(-45.0, 45.0);
                match drag.wheel_index {
                    0 => lift = (drag.initial_value + dy as f32 * 0.006).clamp(-0.5, 0.5),
                    1 => gamma = (drag.initial_value + dy as f32 * 0.012).clamp(0.2, 2.2),
                    _ => gain = (drag.initial_value + dy as f32 * 0.012).clamp(0.2, 2.2),
                }
                if self.apply_color_wheel_values(lift, gamma, gain, next_hue) {
                    drag.changed = true;
                    self.color_wheel_drag = Some(drag);
                    self.mark_project_changed();
                    self.request_ui_redraw();
                }
                true
            }
            CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled => {
                if let Some(drag) = self.color_wheel_drag.take() {
                    if drag.changed {
                        self.mark_project_changed();
                    }
                    self.finish_history_interaction("カラーホイール調整");
                    if drag.changed {
                        self.sync_bindings_logged();
                    }
                    self.request_ui_redraw();
                    return true;
                }
                false
            }
            _ => hover_changed && event.phase == CanvasPointerPhase::Enter,
        }
    }
}
