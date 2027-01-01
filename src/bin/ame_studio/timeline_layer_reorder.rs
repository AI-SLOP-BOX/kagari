use super::*;

impl KagariStudio {
    /// Select a layer row: plain = single, Shift = contiguous range from the
    /// last plain-clicked anchor, Cmd/Ctrl = toggle one layer.
    pub(crate) fn select_timeline_layer_row(
        &mut self,
        layer_id: &str,
        shift: bool,
        primary: bool,
    ) {
        if shift {
            let comp = self.project_model.active_composition();
            let anchor_id = self
                .layer_range_anchor
                .clone()
                .or_else(|| self.selected_layer_id.clone());
            let anchor = anchor_id
                .as_deref()
                .and_then(|id| comp.layers.iter().position(|l| l.id == id));
            let target = comp.layers.iter().position(|l| l.id == layer_id);
            if let (Some(anchor), Some(target)) = (anchor, target) {
                let (lo, hi) = (anchor.min(target), anchor.max(target));
                self.align_selected_layer_ids.clear();
                for layer in &comp.layers[lo..=hi] {
                    self.align_selected_layer_ids.insert(layer.id.clone());
                }
                if self.layer_range_anchor.is_none() {
                    self.layer_range_anchor = anchor_id;
                }
            }
            self.selected_layer_id = Some(layer_id.to_owned());
        } else if primary {
            if let Some(prev) = self.selected_layer_id.clone() {
                if prev != layer_id {
                    self.align_selected_layer_ids.insert(prev);
                }
            }
            if !self.align_selected_layer_ids.remove(layer_id) {
                self.align_selected_layer_ids.insert(layer_id.to_owned());
            }
            self.layer_range_anchor = Some(layer_id.to_owned());
            self.selected_layer_id = Some(layer_id.to_owned());
        } else {
            self.layer_range_anchor = Some(layer_id.to_owned());
            if !self.align_selected_layer_ids.contains(layer_id) {
                self.align_selected_layer_ids.clear();
            }
            self.select_layer_for_editing(Some(layer_id.to_owned()));
        }
    }

    /// Finalize an Alt+drag reorder on pointer Up/Cancel, naming its undo step
    /// and reporting the moved layer in the status bar.
    pub(crate) fn finish_timeline_layer_reorder(
        &mut self,
        reorder_layer_id: Option<String>,
        had_clip_snapshot: bool,
    ) {
        if let Some(layer_id) = reorder_layer_id {
            self.finish_history_interaction("レイヤー順を変更");
            if had_clip_snapshot {
                let name = self.project_model.active_composition().layers
                    .iter().find(|l| l.id == layer_id)
                    .map(|l| l.name.clone()).unwrap_or_default();
                self.coach_text(&crate::ame_studio_rust_i18n::trf(
                    "レイヤー順を変更しました: {}", &[&name]));
            }
        } else {
            self.finish_history_interaction("タイムラインで編集");
        }
    }

    /// Begin an Alt+drag layer stacking reorder from a timeline layer row.
    pub(crate) fn begin_timeline_layer_reorder(&mut self, layer_id: &str, pointer_y: f64) {
        let Some(index) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .position(|layer| layer.id == layer_id)
        else {
            return;
        };
        self.select_layer_for_editing(Some(layer_id.to_owned()));
        self.timeline_layer_reorder = Some(TimelineLayerReorderDrag {
            layer_id: layer_id.to_owned(),
            start_y: pointer_y,
            current_y: pointer_y,
            target_index: index,
        });
        self.timeline_scrubbing = false;
        self.timeline_clip_drag = None;
        self.sync_selected_layer_controls();
        self.sync_bindings_logged();
    }

    /// Move the dragged layer to the row under the pointer as one undo step.
    pub(crate) fn update_timeline_layer_reorder_drag(&mut self, pointer_y: f64) {
        let Some(mut drag) = self.timeline_layer_reorder.clone() else {
            return;
        };
        drag.current_y = pointer_y;
        let layers_snapshot = self.timeline_layers();
        let display_rows = build_timeline_display_rows_filtered(
            &layers_snapshot,
            &self.expanded_timeline_layers,
            self.timeline_prop_filter,
        );
        let content_y = pointer_y - 22.0 + self.timeline_vertical_scroll;
        let hovered_id = display_rows.iter().find_map(|row| {
            let (y_top, h) = match row {
                TimelineDisplayRow::Layer { y_top, height, .. }
                | TimelineDisplayRow::Property { y_top, height, .. } => (*y_top, *height),
            };
            if content_y < y_top || content_y >= y_top + h {
                return None;
            }
            match row {
                TimelineDisplayRow::Layer { layer_idx, .. } => {
                    layers_snapshot.get(*layer_idx).map(|l| l.id.clone())
                }
                TimelineDisplayRow::Property { layer_id, .. } => Some(layer_id.clone()),
            }
        });
        let comp = self.project_model.active_composition();
        let Some(from_index) = comp.layers.iter().position(|l| l.id == drag.layer_id) else {
            self.timeline_layer_reorder = None;
            return;
        };
        let mut target = hovered_id
            .and_then(|id| comp.layers.iter().position(|l| l.id == id))
            .unwrap_or(if content_y < 0.0 {
                0
            } else {
                comp.layers.len().saturating_sub(1)
            });
        // Match move_layer_by_id: never cross a locked layer.
        let lo = from_index.min(target);
        let hi = from_index.max(target);
        for idx in lo..=hi {
            if idx != from_index && comp.layers[idx].locked {
                target = if target > from_index {
                    idx.saturating_sub(1)
                } else {
                    idx
                };
                break;
            }
        }
        drag.target_index = target;
        self.timeline_layer_reorder = Some(drag);
        if target == from_index {
            return;
        }
        let layers = &mut self.project_model.active_composition_mut().layers;
        let moved = layers.remove(from_index);
        layers.insert(target, moved);
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.sync_bindings_logged();
    }

    /// Show a glowing drop line plus source-row highlight while reordering.
    pub(crate) fn draw_timeline_layer_reorder_indicator(
        &self,
        scene: &mut Scene,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        display_rows: &[TimelineDisplayRow],
        layers: &[kagari_vfx::core::timeline::Layer],
    ) {
        let Some(drag) = self.timeline_layer_reorder.as_ref() else {
            return;
        };
        let comp = self.project_model.active_composition();
        let target_id = comp.layers.get(drag.target_index).map(|l| l.id.as_str());
        let source_id = comp.layers.iter().find(|l| l.id == drag.layer_id).map(|l| l.id.as_str());
        let row_rect_for = |id: Option<&str>| -> Option<(f64, f64)> {
            let id = id?;
            display_rows.iter().find_map(|row| match row {
                TimelineDisplayRow::Layer { layer_idx, y_top, height }
                    if layers.get(*layer_idx).map(|l| l.id.as_str()) == Some(id) =>
                {
                    Some((*y_top, *height))
                }
                TimelineDisplayRow::Property { layer_id, y_top, height, .. }
                    if layer_id == id =>
                {
                    Some((*y_top, *height))
                }
                _ => None,
            })
        };
        if let Some((y_top, h)) = row_rect_for(source_id) {
            let top = y + 22.0 + y_top - self.timeline_vertical_scroll;
            let bottom = (top + h).min(y + height);
            if top >= y + 22.0 && bottom > top {
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(245, 140, 75, 30),
                    None,
                    &Rect::new(x, top, x + width, bottom),
                );
            }
        }
        if let Some((y_top, _)) = row_rect_for(target_id) {
            let line_y = y + 22.0 + y_top - self.timeline_vertical_scroll;
            if line_y >= y + 22.0 && line_y <= y + height {
                let line = Line::new((x, line_y), (x + width, line_y));
                scene.stroke(&Stroke::new(4.0), Affine::IDENTITY, Color::from_rgba8(245, 140, 75, 56), None, &line);
                scene.stroke(&Stroke::new(2.0), Affine::IDENTITY, Color::from_rgb8(245, 140, 75), None, &line);
            }
        }
    }
}
