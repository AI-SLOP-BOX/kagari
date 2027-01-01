use super::*;

pub(crate) const ACCENT_SWATCH_COLORS: [&str; 8] = [
    "#f39c29", "#2b82f6", "#8b5cf6", "#ec4899", "#ef4444", "#eab308", "#22c55e", "#06b6d4",
];

impl KagariStudio {
    /// Local-space swatch hit test: 8 equal slots, one circular dot per slot.
    pub(crate) fn accent_swatch_slot_at(&self, lx: f64, ly: f64) -> Option<usize> {
        let (w, h) = self.accent_swatches_size;
        if w <= 0.0 || h <= 0.0 || lx < 0.0 || ly < 0.0 || lx > w || ly > h {
            return None;
        }
        let slot_w = w / ACCENT_SWATCH_COLORS.len() as f64;
        let index = ((lx / slot_w).floor() as usize).min(ACCENT_SWATCH_COLORS.len() - 1);
        let cx = slot_w * (index as f64 + 0.5);
        let cy = h * 0.5;
        let dx = lx - cx;
        let dy = ly - cy;
        let hit_r = (h * 0.5).min(slot_w * 0.5).max(6.0);
        (dx * dx + dy * dy <= hit_r * hit_r).then_some(index)
    }

    pub(crate) fn accent_swatches_cursor(&self, lx: f64, ly: f64) -> Option<ame_ui::CursorIcon> {
        self.accent_swatch_slot_at(lx, ly)
            .map(|_| ame_ui::CursorIcon::Pointer)
    }

    pub(crate) fn accent_swatches_accessibility_items(
        &self,
    ) -> Vec<ame_ui::app::CanvasAccessibilityItem> {
        let (w, h) = self.accent_swatches_size;
        let (w, h) = if w > 0.0 && h > 0.0 {
            (w, h)
        } else {
            (320.0, 32.0)
        };
        let slot_w = w / ACCENT_SWATCH_COLORS.len() as f64;
        let label = crate::ame_studio_rust_i18n::tr("アクセントカラー");
        ACCENT_SWATCH_COLORS
            .iter()
            .enumerate()
            .map(|(i, color)| {
                let mut item = ame_ui::app::CanvasAccessibilityItem::button(
                    format!("{label} {color}"),
                    format!("accent_swatch_{i}"),
                    (slot_w * i as f64) as f32,
                    0.0,
                    slot_w as f32,
                    h as f32,
                );
                item.selected = Some(self.accent_color.eq_ignore_ascii_case(color));
                item.value = Some((*color).to_owned());
                item
            })
            .collect()
    }

    pub(crate) fn set_accent_color(&mut self, color: &str) {
        if parse_hex_color(color).is_none() || self.accent_color.eq_ignore_ascii_case(color) {
            return;
        }
        self.accent_color = color.to_owned();
        let _ = self
            .ui
            .set_binding("accent_color", Value::String(self.accent_color.clone()));
        self.sync_bindings_logged();
        self.request_ui_redraw();
    }

    pub(crate) fn handle_accent_swatches_canvas_pointer(
        &mut self,
        event: CanvasPointerEvent,
    ) -> bool {
        let hover = if matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        ) {
            None
        } else {
            self.accent_swatch_slot_at(event.x, event.y)
        };
        let hover_changed = hover != self.accent_swatches_hover;
        self.accent_swatches_hover = hover;
        if event.phase == CanvasPointerPhase::Down
            && event.button == Some(ame_ui::event::PointerButton::Primary)
        {
            if let Some(index) = self.accent_swatch_slot_at(event.x, event.y) {
                if let Some(color) = ACCENT_SWATCH_COLORS.get(index) {
                    self.set_accent_color(color);
                }
                return true;
            }
        }
        hover_changed
            && matches!(
                event.phase,
                CanvasPointerPhase::Enter | CanvasPointerPhase::Moved
            )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_accent_swatches_canvas(
        &mut self,
        scene: &mut Scene,
        _context: &mut CanvasContext<'_>,
        _bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.accent_swatches_size = (width, height);
        let slot_w = width / ACCENT_SWATCH_COLORS.len() as f64;
        let cy = y + height * 0.5;
        let radius = 10.0;
        for (i, color_hex) in ACCENT_SWATCH_COLORS.iter().enumerate() {
            let cx = x + slot_w * (i as f64 + 0.5);
            let selected = self.accent_color.eq_ignore_ascii_case(color_hex);
            let hovered = self.accent_swatches_hover == Some(i);
            let color =
                parse_hex_color(color_hex).unwrap_or(Color::from_rgb8(128, 128, 128));
            let dot = Circle::new((cx, cy), radius);
            scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &dot);
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgba8(56, 62, 76, 220),
                None,
                &dot,
            );
            if selected {
                scene.stroke(
                    &Stroke::new(2.4),
                    Affine::IDENTITY,
                    Color::from_rgb8(18, 20, 26),
                    None,
                    &Circle::new((cx, cy), radius + 4.0),
                );
                scene.stroke(
                    &Stroke::new(1.6),
                    Affine::IDENTITY,
                    Color::from_rgb8(238, 242, 250),
                    None,
                    &Circle::new((cx, cy), radius + 3.0),
                );
            } else if hovered {
                scene.stroke(
                    &Stroke::new(1.4),
                    Affine::IDENTITY,
                    Color::from_rgba8(150, 210, 255, 200),
                    None,
                    &Circle::new((cx, cy), radius + 4.0),
                );
            }
        }
    }
}
