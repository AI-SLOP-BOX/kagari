//! Direct in-viewport Canvas Text & IME editing with cursor navigation, selection, and click-to-edit.

use super::*;
use ame_ui::app::{CanvasCaret, CanvasImeEvent, CanvasKeyEvent};

fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(text.len())
}

fn replace_char_range(
    text: &mut String,
    start_char: usize,
    end_char: usize,
    insert: &str,
) -> usize {
    let char_len = text.chars().count();
    let s = start_char.min(char_len);
    let e = end_char.min(char_len).max(s);
    let b0 = char_to_byte(text, s);
    let b1 = char_to_byte(text, e);
    text.replace_range(b0..b1, insert);
    s + insert.chars().count()
}

fn selected_range(cursor: usize, anchor: Option<usize>, char_len: usize) -> Option<(usize, usize)> {
    let a = anchor?;
    let c = cursor.min(char_len);
    let a = a.min(char_len);
    (a != c).then(|| (a.min(c), a.max(c)))
}

fn measure_text_layout(
    family: &str,
    text: &str,
    font_size: u32,
    tracking: f32,
    leading: f32,
) -> (f64, Vec<(usize, f64)>) {
    let (line_h, pos) = kagari_vfx::core::font_rasterizer::with_font_rasterizer(|fr| {
        fr.measure_text_cursor_positions(family, text, font_size as f32, tracking, leading)
    });
    (
        f64::from(line_h).max(12.0),
        pos.into_iter().map(|(l, x)| (l, f64::from(x))).collect(),
    )
}

fn rotate_local_offset(x: f64, y: f64, rot_rad: f64) -> (f64, f64) {
    let (sin, cos) = rot_rad.sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

impl KagariStudio {
    fn selected_unlocked_text(&self) -> Option<&str> {
        let id = self.selected_layer_id.as_deref()?;
        self.project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == id && !l.locked)
            .and_then(|l| match &l.layer_type {
                kagari_vfx::core::timeline::LayerType::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
    }

    pub(crate) fn begin_viewport_text_edit(&mut self) {
        self.begin_viewport_text_edit_at(None);
    }

    pub(crate) fn begin_viewport_text_edit_at(&mut self, char_offset: Option<usize>) {
        let len = self.selected_unlocked_text().map(|t| t.chars().count());
        if let Some(char_len) = len {
            self.viewport_text_editing = true;
            self.viewport_text_cursor = char_offset.unwrap_or(char_len).min(char_len);
            self.viewport_text_anchor = None;
            self.viewport_ime_preedit.clear();
            self.request_ui_redraw();
        } else {
            self.end_viewport_text_edit();
        }
    }

    pub(crate) fn end_viewport_text_edit(&mut self) {
        if self.viewport_text_editing
            || !self.viewport_ime_preedit.is_empty()
            || self.viewport_text_anchor.is_some()
        {
            self.viewport_text_editing = false;
            self.viewport_ime_preedit.clear();
            self.viewport_text_anchor = None;
            self.request_ui_redraw();
        }
    }

    /// Returns `(layer_id, exact_char_index)` when `comp_point` lands on an unlocked Text layer,
    /// accounting for layer rotation, scale, and real `ab_glyph` character advances.
    pub(crate) fn hit_unlocked_text_layer(&self, comp_point: [f64; 2]) -> Option<(String, usize)> {
        let comp = self.project_model.active_composition();
        for layer in comp.layers.iter().rev() {
            if !layer.visible || layer.locked || !layer.is_active(self.current_frame) {
                continue;
            }
            let kagari_vfx::core::timeline::LayerType::Text {
                text,
                font_size,
                font_family,
                tracking,
                leading,
                ..
            } = &layer.layer_type
            else {
                continue;
            };
            let pos = layer.transform.position.evaluate(self.current_frame);
            let scale = layer.transform.scale.evaluate(self.current_frame);
            let rot = f64::from(layer.transform.rotation.evaluate(self.current_frame)).to_radians();
            let sx = (f64::from(scale[0]) / 100.0).abs().max(0.1);
            let sy = (f64::from(scale[1]) / 100.0).abs().max(0.1);
            let (line_h, positions) =
                measure_text_layout(font_family, text, *font_size, *tracking, *leading);
            let max_line = positions.iter().map(|p| p.0).max().unwrap_or(0);
            let box_w = positions.iter().map(|p| p.1).fold(40.0_f64, f64::max) + 16.0;
            let box_h = (max_line + 1) as f64 * line_h + 12.0;

            let dx = comp_point[0] - f64::from(pos[0]);
            let dy = comp_point[1] - f64::from(pos[1]);
            let (sin, cos) = rot.sin_cos();
            let local_x = (dx * cos + dy * sin) / sx;
            let local_y = (-dx * sin + dy * cos) / sy;
            if local_x >= -8.0 && local_x <= box_w && local_y >= -line_h && local_y <= box_h {
                let row = ((local_y + line_h * 0.6) / line_h)
                    .floor()
                    .clamp(0.0, max_line as f64) as usize;
                let idx = positions
                    .iter()
                    .enumerate()
                    .filter(|(_, (l, _))| *l == row)
                    .min_by(|(_, (_, x0)), (_, (_, x1))| {
                        (x0 - local_x).abs().total_cmp(&(x1 - local_x).abs())
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                return Some((layer.id.clone(), idx));
            }
        }
        None
    }

    fn insert_at_viewport_cursor(&mut self, snippet: &str) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            self.end_viewport_text_edit();
            return false;
        };
        let mut cursor = self.viewport_text_cursor;
        let anchor = self.viewport_text_anchor;
        let mut changed = false;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        {
            if let kagari_vfx::core::timeline::LayerType::Text { text, .. } = &mut layer.layer_type
            {
                let len = text.chars().count();
                let (s, e) = selected_range(cursor, anchor, len)
                    .unwrap_or((cursor.min(len), cursor.min(len)));
                cursor = replace_char_range(text, s, e, snippet);
                changed = true;
            }
        }
        if changed {
            self.viewport_text_cursor = cursor;
            self.viewport_text_anchor = None;
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
            self.request_ui_redraw();
        }
        changed
    }

    fn delete_viewport_text(&mut self, forward: bool) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let mut cursor = self.viewport_text_cursor;
        let anchor = self.viewport_text_anchor;
        let mut changed = false;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        {
            if let kagari_vfx::core::timeline::LayerType::Text { text, .. } = &mut layer.layer_type
            {
                let len = text.chars().count();
                if let Some((s, e)) = selected_range(cursor, anchor, len) {
                    cursor = replace_char_range(text, s, e, "");
                    changed = true;
                } else if !forward && cursor > 0 {
                    let c = cursor.min(len);
                    cursor = replace_char_range(text, c - 1, c, "");
                    changed = true;
                } else if forward && cursor < len {
                    cursor = replace_char_range(text, cursor, cursor + 1, "");
                    changed = true;
                }
            }
        }
        if changed {
            self.viewport_text_cursor = cursor;
            self.viewport_text_anchor = None;
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
            self.request_ui_redraw();
        }
        changed
    }

    pub(crate) fn handle_viewport_canvas_focus_changed(&mut self, canvas_id: &str, focused: bool) {
        if !focused || canvas_id != "kagari.viewport" {
            self.end_viewport_text_edit();
        }
    }

    pub(crate) fn handle_viewport_canvas_key_event(
        &mut self,
        canvas_id: &str,
        event: CanvasKeyEvent,
    ) -> bool {
        if canvas_id != "kagari.viewport" || !self.viewport_text_editing || !event.pressed {
            return false;
        }
        let Some(text) = self.selected_unlocked_text() else {
            self.end_viewport_text_edit();
            return false;
        };
        let char_len = text.chars().count();
        let lower = event.key.to_ascii_lowercase();
        let key_str = lower.as_str();

        if event.modifiers.is_primary() {
            if key_str == "a" && !event.modifiers.alt {
                self.viewport_text_anchor = Some(0);
                self.viewport_text_cursor = char_len;
                self.request_ui_redraw();
                return true;
            }
            return false;
        }
        if event.modifiers.alt {
            return false;
        }

        let move_cursor = |this: &mut Self, next: usize, extend: bool| {
            let clamped = next.min(char_len);
            if extend {
                if this.viewport_text_anchor.is_none() {
                    this.viewport_text_anchor = Some(this.viewport_text_cursor.min(char_len));
                }
            } else {
                this.viewport_text_anchor = None;
            }
            this.viewport_text_cursor = clamped;
            this.request_ui_redraw();
        };

        match key_str {
            "escape" | "named(escape)" => {
                self.end_viewport_text_edit();
                true
            }
            "arrowleft" | "named(arrowleft)" => {
                let target = if !event.modifiers.shift {
                    if let Some((s, _)) = selected_range(
                        self.viewport_text_cursor,
                        self.viewport_text_anchor,
                        char_len,
                    ) {
                        s
                    } else {
                        self.viewport_text_cursor.saturating_sub(1)
                    }
                } else {
                    self.viewport_text_cursor.saturating_sub(1)
                };
                move_cursor(self, target, event.modifiers.shift);
                true
            }
            "arrowright" | "named(arrowright)" => {
                let target = if !event.modifiers.shift {
                    if let Some((_, e)) = selected_range(
                        self.viewport_text_cursor,
                        self.viewport_text_anchor,
                        char_len,
                    ) {
                        e
                    } else {
                        self.viewport_text_cursor.saturating_add(1).min(char_len)
                    }
                } else {
                    self.viewport_text_cursor.saturating_add(1).min(char_len)
                };
                move_cursor(self, target, event.modifiers.shift);
                true
            }
            "home" | "named(home)" => {
                move_cursor(self, 0, event.modifiers.shift);
                true
            }
            "end" | "named(end)" => {
                move_cursor(self, char_len, event.modifiers.shift);
                true
            }
            "backspace" | "named(backspace)" => {
                self.delete_viewport_text(false);
                true
            }
            "delete" | "named(delete)" => {
                self.delete_viewport_text(true);
                true
            }
            "enter" | "return" | "named(enter)" => {
                self.insert_at_viewport_cursor("\n");
                true
            }
            " " | "space" | "named(space)" => {
                self.insert_at_viewport_cursor(" ");
                true
            }
            _ => {
                let mut chars = event.key.chars();
                if let (Some(ch), None) = (chars.next(), chars.next()) {
                    if !ch.is_control() {
                        let mut buf = [0u8; 4];
                        self.insert_at_viewport_cursor(ch.encode_utf8(&mut buf));
                        return true;
                    }
                }
                false
            }
        }
    }

    pub(crate) fn handle_viewport_canvas_ime_event(
        &mut self,
        canvas_id: &str,
        event: CanvasImeEvent,
    ) -> bool {
        if canvas_id != "kagari.viewport" || !self.viewport_text_editing {
            return false;
        }
        match event {
            CanvasImeEvent::Preedit { text, .. } => {
                self.viewport_ime_preedit = text;
                self.request_ui_redraw();
                true
            }
            CanvasImeEvent::Commit(committed) => {
                self.viewport_ime_preedit.clear();
                if !committed.is_empty() {
                    self.insert_at_viewport_cursor(&committed);
                } else {
                    self.request_ui_redraw();
                }
                true
            }
        }
    }

    pub(crate) fn compute_viewport_ime_cursor_area(
        &self,
        canvas_id: &str,
    ) -> Option<(f64, f64, f64, f64)> {
        if canvas_id != "kagari.viewport" || !self.viewport_text_editing {
            return None;
        }
        let (left, top, scale_x, scale_y) = self.viewport_mapping?;
        let layer_id = self.selected_layer_id.as_deref()?;
        let comp = self.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id && !l.locked)?;
        let kagari_vfx::core::timeline::LayerType::Text {
            text,
            font_size,
            font_family,
            tracking,
            leading,
            ..
        } = &layer.layer_type
        else {
            return None;
        };
        let pos = layer.transform.position.evaluate(self.current_frame);
        let scale = layer.transform.scale.evaluate(self.current_frame);
        let rot = f64::from(layer.transform.rotation.evaluate(self.current_frame)).to_radians();
        let sx = (scale_x * f64::from(scale[0]) / 100.0).abs().max(0.1);
        let sy = (scale_y * f64::from(scale[1]) / 100.0).abs().max(0.1);
        let (raw_line_h, positions) =
            measure_text_layout(font_family, text, *font_size, *tracking, *leading);
        let line_h = (raw_line_h * sy).clamp(14.0, 96.0);
        let cursor = self.viewport_text_cursor.min(text.chars().count());
        let (line_idx, local_x) = positions.get(cursor).copied().unwrap_or((0, 0.0));
        let preedit_w = if self.viewport_ime_preedit.is_empty() {
            0.0
        } else {
            let (_, pre_pos) = measure_text_layout(
                font_family,
                &self.viewport_ime_preedit,
                *font_size,
                *tracking,
                *leading,
            );
            pre_pos.last().map(|p| p.1).unwrap_or(0.0)
        };
        let (rx, ry) = rotate_local_offset(
            (local_x + preedit_w) * sx,
            (line_idx as f64 - 0.5) * line_h,
            rot,
        );
        let caret_x = left + f64::from(pos[0]) * scale_x + rx;
        let caret_y = top + f64::from(pos[1]) * scale_y + ry;
        Some((caret_x, caret_y, 2.0, line_h))
    }

    pub(crate) fn draw_viewport_inline_text_overlay(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: CanvasBounds,
    ) {
        let Some((caret_x, caret_y, caret_w, caret_h)) =
            self.compute_viewport_ime_cursor_area("kagari.viewport")
        else {
            return;
        };
        let accent = Color::from_rgb8(245, 140, 75);
        if let (Some((left, top, scale_x, scale_y)), Some(text)) =
            (self.viewport_mapping, self.selected_unlocked_text())
        {
            if let Some((sel_s, sel_e)) = selected_range(
                self.viewport_text_cursor,
                self.viewport_text_anchor,
                text.chars().count(),
            ) {
                if let Some(layer) = self.selected_layer_id.as_deref().and_then(|id| {
                    self.project_model
                        .active_composition()
                        .layers
                        .iter()
                        .find(|l| l.id == id)
                }) {
                    if let kagari_vfx::core::timeline::LayerType::Text {
                        font_size,
                        font_family,
                        tracking,
                        leading,
                        ..
                    } = &layer.layer_type
                    {
                        let pos = layer.transform.position.evaluate(self.current_frame);
                        let scale = layer.transform.scale.evaluate(self.current_frame);
                        let rot = f64::from(layer.transform.rotation.evaluate(self.current_frame))
                            .to_radians();
                        let sx = (scale_x * f64::from(scale[0]) / 100.0).abs().max(0.1);
                        let (_, positions) =
                            measure_text_layout(font_family, text, *font_size, *tracking, *leading);
                        let l0 = positions.get(sel_s).map(|p| p.0).unwrap_or(0);
                        let l1 = positions.get(sel_e).map(|p| p.0).unwrap_or(l0);
                        for line in l0..=l1 {
                            let line_xs: Vec<f64> = positions[sel_s..=sel_e]
                                .iter()
                                .filter(|(l, _)| *l == line)
                                .map(|(_, x)| *x)
                                .collect();
                            let x0_local = line_xs.first().copied().unwrap_or(0.0) * sx;
                            let x1_local = line_xs
                                .last()
                                .copied()
                                .unwrap_or(0.0)
                                .max(line_xs.first().copied().unwrap_or(0.0) + 6.0)
                                * sx;
                            let (ox, oy) =
                                rotate_local_offset(x0_local, (line as f64 - 0.5) * caret_h, rot);
                            let rx0 = left + f64::from(pos[0]) * scale_x + ox;
                            let ry = top + f64::from(pos[1]) * scale_y + oy;
                            scene.fill(
                                Fill::NonZero,
                                Affine::IDENTITY,
                                Color::from_rgba8(245, 140, 75, 76),
                                None,
                                &Rect::new(
                                    rx0,
                                    ry,
                                    rx0 + (x1_local - x0_local).max(4.0),
                                    ry + caret_h,
                                ),
                            );
                        }
                    }
                }
            }
        }
        let box_rect = Rect::new(
            (caret_x - 8.0).max(f64::from(bounds.x)),
            (caret_y - 4.0).max(f64::from(bounds.y)),
            (caret_x + 12.0).min(f64::from(bounds.x + bounds.width)),
            (caret_y + caret_h + 4.0).min(f64::from(bounds.y + bounds.height)),
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgba8(245, 140, 75, 120),
            None,
            &box_rect,
        );
        context.draw_caret(
            scene,
            CanvasCaret {
                x: caret_x,
                y: caret_y,
                width: caret_w,
                height: caret_h,
            },
            accent,
        );
        if !self.viewport_ime_preedit.is_empty() {
            context.draw_text(
                scene,
                &bounds,
                &self.viewport_ime_preedit,
                caret_x + 4.0,
                caret_y + 2.0,
                14.0,
                Color::from_rgb8(255, 220, 175),
                None,
            );
        }
    }
}
