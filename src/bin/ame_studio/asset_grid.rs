use super::*;
use crate::ame_studio_app_canvas_draw::composition_asset_preview_cache_key;
pub(crate) use crate::ame_studio_asset_grid_scrollbar::{asset_grid_scrollbar_geometry, asset_grid_scrollbar_hit, draw_asset_grid_scrollbar};

#[derive(Debug, Clone)]
pub(crate) struct AssetGridCardLayout {
    pub asset_id: String,
    pub rect: Rect,
    pub place_rect: Rect,
    pub is_folder: bool,
    pub placeable: bool,
}

pub(crate) fn compute_asset_grid_layout(
    width: f64,
    scroll: f64,
    items: &[(String, bool, bool)],
) -> (Vec<AssetGridCardLayout>, f64) {
    let padding = 8.0;
    let gap = 8.0;
    let usable_w = (width - padding * 2.0).max(80.0);
    let cols = ((usable_w / 104.0).floor() as usize).clamp(2, 5);
    let card_w = ((usable_w - gap * (cols.saturating_sub(1)) as f64) / cols as f64).max(60.0);
    let card_h = 84.0;
    let rows = items.len().div_ceil(cols);
    let total_h = padding * 2.0 + rows as f64 * (card_h + gap);

    let mut cards = Vec::with_capacity(items.len());
    for (idx, (id, is_folder, placeable)) in items.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = padding + col as f64 * (card_w + gap);
        let cy = padding + row as f64 * (card_h + gap) - scroll;
        let rect = Rect::new(cx, cy, cx + card_w, cy + card_h);
        let place_rect = Rect::new(cx + card_w - 22.0, cy + 4.0, cx + card_w - 4.0, cy + 22.0);
        cards.push(AssetGridCardLayout {
            asset_id: id.clone(),
            rect,
            place_rect,
            is_folder: *is_folder,
            placeable: *placeable,
        });
    }
    (cards, total_h)
}

pub(crate) fn asset_grid_card_at(
    width: f64,
    scroll: f64,
    x: f64,
    y: f64,
) -> Option<(usize, bool)> {
    if width <= 0.0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let padding = 8.0;
    let gap = 8.0;
    let usable_w = (width - padding * 2.0).max(80.0);
    let cols = ((usable_w / 104.0).floor() as usize).clamp(2, 5);
    let card_w = ((usable_w - gap * (cols.saturating_sub(1)) as f64) / cols as f64).max(60.0);
    let card_h = 84.0;
    let lx = x - padding;
    let ly = y + scroll - padding;
    if lx < 0.0 || ly < 0.0 {
        return None;
    }
    let col_f = (lx / (card_w + gap)).floor();
    let row_f = (ly / (card_h + gap)).floor();
    if !col_f.is_finite() || !row_f.is_finite() || col_f < 0.0 || row_f < 0.0 {
        return None;
    }
    let (col, row) = (col_f as usize, row_f as usize);
    if col >= cols {
        return None;
    }
    let cx0 = padding + col as f64 * (card_w + gap);
    let cy0 = padding + row as f64 * (card_h + gap) - scroll;
    let rect = Rect::new(cx0, cy0, cx0 + card_w, cy0 + card_h);
    if !rect.contains(Point::new(x, y)) {
        return None;
    }
    let place_rect = Rect::new(cx0 + card_w - 22.0, cy0 + 4.0, cx0 + card_w - 4.0, cy0 + 22.0);
    Some((row * cols + col, place_rect.contains(Point::new(x, y))))
}

impl KagariStudio {
    fn filtered_asset_grid_items(
        &self,
    ) -> Vec<(String, String, String, bool, bool, Option<String>)> {
        use kagari_vfx::core::timeline::ProjectItemType;
        // Use the same filtered records as the list view. This also avoids
        // filesystem checks on every canvas redraw.
        let visible: std::collections::HashMap<&str, bool> = match self.ui.binding("project_assets")
        {
            Some(Value::List(records)) => records
                .iter()
                .filter_map(|record| {
                    let Value::Record(fields) = record else {
                        return None;
                    };
                    let Some(Value::String(id)) = fields.get("id") else {
                        return None;
                    };
                    let missing = matches!(fields.get("missing"), Some(Value::Bool(true)));
                    Some((id.as_str(), missing))
                })
                .collect(),
            _ => Default::default(),
        };
        let mut items: Vec<(String, String, String, bool, bool, Option<String>)> = self
            .project_model
            .assets
            .iter()
            .filter(|asset| visible.contains_key(asset.id.as_str()))
            .map(|asset| {
                let missing = visible.get(asset.id.as_str()).copied().unwrap_or(false);
                let (kind_tag, is_folder, placeable, preview_key) = match &asset.item_type {
                    ProjectItemType::Folder { .. } => ("DIR".to_owned(), true, false, None),
                    ProjectItemType::Video { path, .. } => {
                        let key = find_video_preview_frame(&self.project_model.compositions, path)
                            .map(|f| asset_image_preview_cache_key(&asset.id, &f.to_string_lossy()))
                            .unwrap_or_else(|| asset_image_preview_cache_key(&asset.id, path));
                        ("VID".to_owned(), false, true, Some(key))
                    }
                    ProjectItemType::Image { path, .. } => (
                        "IMG".to_owned(),
                        false,
                        true,
                        Some(asset_image_preview_cache_key(&asset.id, path)),
                    ),
                    ProjectItemType::Audio { .. } => ("AUD".to_owned(), false, true, None),
                    ProjectItemType::Model3D { path } => (
                        "3D".to_owned(),
                        false,
                        true,
                        Some(model_preview_cache_key(path)),
                    ),
                    ProjectItemType::Composition { comp_idx } => (
                        "COMP".to_owned(),
                        false,
                        true,
                        Some(composition_asset_preview_cache_key(
                            &asset.id,
                            self.preview_revision,
                            self.project_model.compositions.get(*comp_idx),
                        )),
                    ),
                    ProjectItemType::Solid { .. } => ("SLD".to_owned(), false, true, None),
                };
                (
                    asset.id.clone(),
                    asset.name.clone(),
                    if missing { "MISS".to_owned() } else { kind_tag },
                    is_folder,
                    placeable && !missing,
                    if missing { None } else { preview_key },
                )
            })
            .collect();
        if self.project_assets_sort_by_type {
            items.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
        } else {
            items.sort_by(|a, b| a.3.cmp(&b.3).reverse().then_with(|| a.1.cmp(&b.1)));
        }
        items
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_asset_grid_canvas(
        &mut self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        self.asset_grid_width = width;
        self.asset_grid_height = height;
        let bg = Rect::new(x, y, x + width, y + height);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(13, 15, 19),
            None,
            &bg,
        );

        let items = self.filtered_asset_grid_items();
        let layout_input: Vec<(String, bool, bool)> = items
            .iter()
            .map(|(id, _, _, is_folder, placeable, _)| (id.clone(), *is_folder, *placeable))
            .collect();
        let (cards, total_h) =
            compute_asset_grid_layout(width, self.asset_grid_scroll, &layout_input);
        let max_scroll = (total_h - height).max(0.0);
        self.asset_grid_scroll = self.asset_grid_scroll.clamp(0.0, max_scroll);
        self.asset_grid_total_height = total_h;

        let _ = self.update_asset_preview_results();

        for (idx, card) in cards.iter().enumerate() {
            let rect = Rect::new(
                x + card.rect.x0,
                y + card.rect.y0,
                x + card.rect.x1,
                y + card.rect.y1,
            );
            if rect.y1 < y || rect.y0 > y + height {
                continue;
            }
            let (_, ref name, ref kind_tag, _, _, ref preview_key) = items[idx];
            let selected =
                self.selected_project_asset_id.as_deref() == Some(card.asset_id.as_str());
            let (hovered, hover_place) = match self.asset_grid_hover {
                Some((hover_idx, over_place)) if hover_idx == idx => (true, over_place),
                _ => (false, false),
            };
            let rrect = RoundedRect::from_rect(rect, 6.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if selected {
                    Color::from_rgb8(30, 44, 68)
                } else if hovered {
                    Color::from_rgb8(29, 37, 52)
                } else {
                    Color::from_rgb8(21, 24, 31)
                },
                None,
                &rrect,
            );

            // Queue thumbnail if missing and visible
            if let Some(key) = preview_key {
                if let Some(Some(preview)) = self.asset_render_preview_cache.get(key) {
                    let thumb_h = rect.height() - 24.0;
                    let thumb_w = rect.width() - 8.0;
                    let scale = (thumb_w / f64::from(preview.width.max(1)))
                        .min(thumb_h / f64::from(preview.height.max(1)));
                    let dw = f64::from(preview.width) * scale;
                    let dh = f64::from(preview.height) * scale;
                    let tx = rect.x0 + 4.0 + (thumb_w - dw) * 0.5;
                    let ty = rect.y0 + 4.0 + (thumb_h - dh) * 0.5;
                    let img = vello::peniko::ImageData {
                        data: vello::peniko::Blob::new(preview.pixels.clone()),
                        format: vello::peniko::ImageFormat::Rgba8,
                        alpha_type: vello::peniko::ImageAlphaType::Alpha,
                        width: preview.width,
                        height: preview.height,
                    };
                    scene.draw_image(&img, Affine::translate((tx, ty)) * Affine::scale(scale));
                } else if !self.asset_render_preview_requested.contains(key)
                    && !self.asset_render_preview_pending.contains_key(key)
                    && !self.asset_preview_worker_failed
                {
                    if let Some(asset) = self
                        .project_model
                        .assets
                        .iter()
                        .find(|a| a.id == card.asset_id)
                    {
                        use kagari_vfx::core::timeline::ProjectItemType;
                        let job = match &asset.item_type {
                            ProjectItemType::Image { path, .. } => {
                                Some(AssetPreviewJob::Image(path.clone()))
                            }
                            ProjectItemType::Video { path, .. } => {
                                find_video_preview_frame(&self.project_model.compositions, path)
                                    .map(|f| {
                                        AssetPreviewJob::Image(f.to_string_lossy().into_owned())
                                    })
                            }
                            ProjectItemType::Model3D { path } => {
                                Some(AssetPreviewJob::Model3D(path.clone()))
                            }
                            ProjectItemType::Composition { comp_idx } => self
                                .project_model
                                .compositions
                                .get(*comp_idx)
                                .cloned()
                                .map(|c| AssetPreviewJob::Composition(Box::new(c))),
                            _ => None,
                        };
                        if let Some(job) = job {
                            if self
                                .asset_render_preview_request_tx
                                .try_send((key.clone(), job.clone()))
                                .is_ok()
                            {
                                self.asset_render_preview_requested.insert(key.clone());
                            } else {
                                self.asset_render_preview_pending.insert(key.clone(), job);
                            }
                        }
                    }
                }
            }

            let badge = RoundedRect::new(
                rect.x0 + 5.0,
                rect.y0 + 5.0,
                rect.x0 + 36.0,
                rect.y0 + 20.0,
                3.0,
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if kind_tag == "MISS" {
                    Color::from_rgb8(145, 65, 32)
                } else {
                    Color::from_rgba8(14, 18, 26, 210)
                },
                None,
                &badge,
            );
            context.draw_text(
                scene,
                bounds,
                kind_tag,
                rect.x0 + 8.0,
                rect.y0 + 6.0,
                9.0,
                Color::from_rgb8(170, 206, 255),
                None,
            );

            if card.placeable {
                let pr = RoundedRect::new(
                    x + card.place_rect.x0,
                    y + card.place_rect.y0,
                    x + card.place_rect.x1,
                    y + card.place_rect.y1,
                    4.0,
                );
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    if hover_place {
                        Color::from_rgba8(92, 156, 255, 255)
                    } else {
                        Color::from_rgba8(54, 114, 214, 220)
                    },
                    None,
                    &pr,
                );
                context.draw_text(
                    scene,
                    bounds,
                    "+",
                    x + card.place_rect.x0 + 5.0,
                    y + card.place_rect.y0 + 1.0,
                    12.0,
                    Color::WHITE,
                    None,
                );
            }

            let max_chars = ((rect.width() - 10.0) / 6.8).floor().max(3.0) as usize;
            let short_name: String = name.chars().take(max_chars).collect();
            context.draw_text(
                scene,
                bounds,
                &short_name,
                rect.x0 + 5.0,
                rect.y1 - 16.0,
                10.0,
                if hovered {
                    Color::from_rgb8(248, 250, 255)
                } else {
                    Color::from_rgb8(232, 236, 244)
                },
                None,
            );

            scene.stroke(
                &Stroke::new(if selected { 1.6 } else if hovered { 1.3 } else { 1.0 }),
                Affine::IDENTITY,
                if selected {
                    Color::from_rgb8(92, 168, 255)
                } else if hovered {
                    Color::from_rgb8(88, 128, 184)
                } else {
                    Color::from_rgb8(42, 48, 60)
                },
                None,
                &rrect,
            );
        }
        draw_asset_grid_scrollbar(scene, x, y, width, height, total_h, self.asset_grid_scroll, self.asset_grid_scrollbar_hover, self.asset_grid_scrollbar_drag.is_some());
    }

    pub(crate) fn handle_asset_grid_pointer(&mut self, event: CanvasPointerEvent) -> bool {
        if self.asset_grid_width <= 0.0 {
            return false;
        }
        let leaving = matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        );
        if let Some((start_y, start_scroll)) = self.asset_grid_scrollbar_drag {
            if matches!(event.phase, CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled) {
                self.asset_grid_scrollbar_drag = None;
                self.asset_grid_scrollbar_hover = false;
                return true;
            }
            if leaving {
                self.asset_grid_scrollbar_drag = None;
                self.asset_grid_scrollbar_hover = false;
                return false;
            }
            if let Some(g) = asset_grid_scrollbar_geometry(
                self.asset_grid_width,
                self.asset_grid_height,
                self.asset_grid_total_height,
                start_scroll,
            ) {
                let scale = g.max_scroll / (g.track_h - g.thumb_h).max(1.0);
                self.asset_grid_scroll = (start_scroll + (event.y - start_y) * scale)
                    .clamp(0.0, g.max_scroll);
                self.asset_grid_hover = None;
                return event.phase == CanvasPointerPhase::Moved;
            }
            self.asset_grid_scrollbar_drag = None;
            return false;
        }
        let sb_hit = !leaving
            && asset_grid_scrollbar_hit(
                self.asset_grid_width,
                self.asset_grid_height,
                self.asset_grid_total_height,
                self.asset_grid_scroll,
                event.x,
                event.y,
            );
        if sb_hit && event.phase == CanvasPointerPhase::Down {
            self.asset_grid_scrollbar_drag = Some((event.y, self.asset_grid_scroll));
            self.asset_grid_scrollbar_hover = true;
            self.asset_grid_hover = None;
            return true;
        }
        let hover = if leaving {
            None
        } else {
            asset_grid_card_at(
                self.asset_grid_width,
                self.asset_grid_scroll,
                event.x,
                event.y,
            )
        };
        let hover_changed = hover != self.asset_grid_hover
            || sb_hit != self.asset_grid_scrollbar_hover;
        self.asset_grid_hover = hover;
        self.asset_grid_scrollbar_hover = sb_hit;
        if event.phase != CanvasPointerPhase::Down {
            return hover_changed
                && matches!(
                    event.phase,
                    CanvasPointerPhase::Enter | CanvasPointerPhase::Moved
                );
        }
        let items = self.filtered_asset_grid_items();
        let layout_input: Vec<(String, bool, bool)> = items
            .iter()
            .map(|(id, _, _, is_folder, placeable, _)| (id.clone(), *is_folder, *placeable))
            .collect();
        let (cards, _) =
            compute_asset_grid_layout(self.asset_grid_width, self.asset_grid_scroll, &layout_input);
        let pt = Point::new(event.x, event.y);
        for card in cards {
            if card.rect.contains(pt) {
                self.selected_project_asset_id = Some(card.asset_id.clone());
                if card.is_folder {
                    self.asset_folder_id = Some(card.asset_id);
                    self.asset_grid_scroll = 0.0;
                } else if card.placeable && card.place_rect.contains(pt) {
                    self.place_project_asset(&card.asset_id, false);
                    self.asset_grid_hover = None;
                }
                if card.is_folder {
                    self.asset_grid_hover = asset_grid_card_at(
                        self.asset_grid_width,
                        self.asset_grid_scroll,
                        event.x,
                        event.y,
                    );
                }
                self.sync_bindings_logged();
                return true;
            }
        }
        hover_changed
    }

    pub(crate) fn handle_asset_grid_scroll(&mut self, event: CanvasScrollEvent) -> bool {
        if !event.delta_y.is_finite() {
            return false;
        }
        let items = self.filtered_asset_grid_items();
        let layout_input: Vec<(String, bool, bool)> = items
            .iter()
            .map(|(id, _, _, is_folder, placeable, _)| (id.clone(), *is_folder, *placeable))
            .collect();
        let (_, total_h) =
            compute_asset_grid_layout(self.asset_grid_width.max(100.0), 0.0, &layout_input);
        let max_scroll = (total_h - self.asset_grid_height.max(100.0)).max(0.0);
        self.asset_grid_scroll = (self.asset_grid_scroll - event.delta_y).clamp(0.0, max_scroll);
        self.asset_grid_hover = None;
        self.asset_grid_scrollbar_hover = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_assets_filter_matches_list_and_grid_across_folders() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                use kagari_vfx::core::timeline::{ProjectItem, ProjectItemType};
                let mut app = KagariStudio::new().unwrap();
                app.handle_action(HostAction {
                    name: "back_to_editor".into(),
                    value: None,
                    target: None,
                })
                .unwrap();
                let missing_path = std::env::temp_dir().join(format!(
                    "kagari-missing-fixture-{}-absent.wav",
                    std::process::id()
                ));
                let mut missing = ProjectItem::new(
                    "missing",
                    "Missing audio",
                    ProjectItemType::Audio {
                        path: missing_path.to_string_lossy().into_owned(),
                        duration_sec: 1.0,
                    },
                );
                missing.parent_folder = Some("folder".to_owned());
                app.project_model.assets.extend([
                    ProjectItem::new(
                        "folder",
                        "Folder",
                        ProjectItemType::Folder {
                            name: "Folder".into(),
                        },
                    ),
                    missing,
                    ProjectItem::new(
                        "present",
                        "Present",
                        ProjectItemType::Audio {
                            path: std::env::current_exe()
                                .unwrap()
                                .to_string_lossy()
                                .into_owned(),
                            duration_sec: 1.0,
                        },
                    ),
                ]);
                app.selected_project_asset_id = Some("present".into());
                app.project_asset_search = "old search".into();
                app.handle_action(HostAction {
                    name: "toggle_project_assets_missing_only".into(),
                    value: None,
                    target: None,
                })
                .unwrap();
                assert!(app.project_assets_missing_only);
                assert!(app.project_asset_search.is_empty());
                assert!(app.selected_project_asset_id.is_none());
                let grid = app.filtered_asset_grid_items();
                assert_eq!(grid.len(), 1);
                assert_eq!(grid[0].0, "missing");
                assert_eq!(grid[0].2, "MISS");
                assert!(!grid[0].4);
                let layer_count = app.project_model.active_composition().layers.len();
                app.place_project_asset("missing", false);
                assert_eq!(
                    app.project_model.active_composition().layers.len(),
                    layer_count
                );
                app.selected_project_asset_id = Some("missing".into());
                app.handle_action(HostAction {
                    name: "toggle_project_assets_missing_only".into(),
                    value: None,
                    target: None,
                })
                .unwrap();
                assert!(!app.project_assets_missing_only);
                assert_eq!(app.asset_folder_id.as_deref(), Some("folder"));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn asset_grid_hover_tracks_card_place_button_and_cursor() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                use ame_ui::app::{App, CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
                use ame_ui::event::{KeyModifiers, PointerButton};
                use kagari_vfx::core::timeline::{ProjectItem, ProjectItemType};
                let mut app = KagariStudio::new().unwrap();
                app.handle_action(HostAction {
                    name: "back_to_editor".into(),
                    value: None,
                    target: None,
                })
                .unwrap();
                let exe = std::env::current_exe()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                app.project_model.assets.extend([
                    ProjectItem::new(
                        "a",
                        "Alpha",
                        ProjectItemType::Audio { path: exe.clone(), duration_sec: 1.0 },
                    ),
                    ProjectItem::new(
                        "b",
                        "Beta",
                        ProjectItemType::Audio { path: exe, duration_sec: 1.0 },
                    ),
                ]);
                app.project_asset_grid_mode = true;
                app.asset_grid_width = 340.0;
                app.asset_grid_height = 180.0;
                app.sync_bindings().unwrap();
                let ev = |phase: CanvasPointerPhase, x: f64, y: f64| CanvasPointerEvent {
                    phase,
                    kind: CanvasPointerKind::Mouse,
                    pointer_id: None,
                    click_count: 0,
                    x,
                    y,
                    button: Some(PointerButton::Primary),
                    pressure: None,
                    tilt: None,
                    coalesced_samples: Vec::new(),
                    modifiers: KeyModifiers::default(),
                    space_pressed: false,
                    delta_x: 0.0,
                    delta_y: 0.0,
                    locked: false,
                };
                let fp_none = app.canvas_state_fingerprint("kagari.asset_grid");
                assert!(app.on_canvas_pointer_event(
                    "kagari.asset_grid",
                    ev(CanvasPointerPhase::Moved, 50.0, 50.0),
                ));
                assert_eq!(app.asset_grid_hover, Some((0, false)));
                assert_eq!(
                    app.canvas_cursor("kagari.asset_grid", 50.0, 50.0),
                    Some(ame_ui::CursorIcon::Pointer)
                );
                let fp_card0 = app.canvas_state_fingerprint("kagari.asset_grid");
                assert_ne!(fp_none, fp_card0, "hover must invalidate cached grid scene");
                // Place button of card 0 (top-right corner).
                assert!(app.on_canvas_pointer_event(
                    "kagari.asset_grid",
                    ev(CanvasPointerPhase::Moved, 97.5, 21.0),
                ));
                assert_eq!(app.asset_grid_hover, Some((0, true)));
                let fp_place = app.canvas_state_fingerprint("kagari.asset_grid");
                assert_ne!(fp_card0, fp_place, "place-button hover must repaint");
                // Gap between columns clears the highlight.
                app.on_canvas_pointer_event(
                    "kagari.asset_grid",
                    ev(CanvasPointerPhase::Moved, 114.0, 50.0),
                );
                assert_eq!(app.asset_grid_hover, None);
                assert_eq!(app.canvas_cursor("kagari.asset_grid", 114.0, 50.0), None);
                // Second card hover + click still selects.
                app.on_canvas_pointer_event(
                    "kagari.asset_grid",
                    ev(CanvasPointerPhase::Moved, 170.0, 50.0),
                );
                assert_eq!(app.asset_grid_hover, Some((1, false)));
                let fp_card1 = app.canvas_state_fingerprint("kagari.asset_grid");
                assert_ne!(fp_card0, fp_card1);
                app.on_canvas_pointer_event(
                    "kagari.asset_grid",
                    ev(CanvasPointerPhase::Down, 170.0, 50.0),
                );
                assert_eq!(app.selected_project_asset_id.as_deref(), Some("b"));
                app.on_canvas_pointer_event(
                    "kagari.asset_grid",
                    ev(CanvasPointerPhase::Leave, 170.0, 50.0),
                );
                assert_eq!(app.asset_grid_hover, None);
                assert_ne!(
                    app.canvas_state_fingerprint("kagari.asset_grid"),
                    fp_card1,
                    "Leave must repaint without the hover highlight"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn asset_grid_layout_places_cards_in_columns() {
        let items = vec![
            ("a1".into(), false, true),
            ("a2".into(), false, true),
            ("a3".into(), false, true),
            ("a4".into(), true, false),
        ];
        let (cards, total_h) = compute_asset_grid_layout(340.0, 0.0, &items);
        assert_eq!(cards.len(), 4);
        assert!(total_h > 80.0);
        assert!(cards[1].rect.x0 > cards[0].rect.x0);
        assert!(cards[3].rect.y0 > cards[0].rect.y0);
    }
}
