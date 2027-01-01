use super::*;

pub(crate) const UI_REDRAW_MESSAGE: &str = "__kagari_ui_redraw__";

impl App for KagariStudio {
    fn full_bleed_layout(&self) -> bool {
        true
    }

    fn on_event_loop_ready(&mut self, sender: ame_ui::app::AppEventSender) {
        ame_ui::app::App::on_event_loop_ready(&mut self.ui, sender.clone());
        self.app_event_sender = Some(sender);
    }

    fn on_task_manager_ready(&mut self, tasks: ame_ui::task::TaskManager) {
        ame_ui::app::App::on_task_manager_ready(&mut self.ui, tasks);
    }

    fn window_title(&self) -> Option<String> {
        ame_ui::app::App::window_title(&self.ui)
    }

    fn window_modified(&self) -> bool {
        self.project_is_dirty
    }

    fn state_json(&self, name: &str) -> Option<serde_json::Value> {
        ame_ui::app::App::state_json(&self.ui, name)
    }

    fn accessibility_adaptation(&self) -> ame_ui::lang::AccessibilityAdaptation {
        ame_ui::app::App::accessibility_adaptation(&self.ui)
    }

    fn canvas_accessibility_items(
        &self,
        canvas_id: &str,
    ) -> Vec<ame_ui::app::CanvasAccessibilityItem> {
        match canvas_id {
            "kagari.viewport" => build_viewport_accessibility_items(self),
            "kagari.timeline" => build_timeline_accessibility_items(self),
            "kagari.accent_swatches" => self.accent_swatches_accessibility_items(),
            _ => Vec::new(),
        }
    }

    fn layout_motion_interpolation(&self) -> bool {
        ame_ui::app::App::layout_motion_interpolation(&self.ui)
    }

    fn drain_toasts(&mut self) -> Vec<ame_ui::notification::ToastEntry> {
        ame_ui::app::App::drain_toasts(&mut self.ui)
    }

    fn font_family(&self) -> Option<&str> {
        ame_ui::app::App::font_family(&self.ui)
    }

    fn font_profile(&self) -> Option<&ame_ui::font::FontProfile> {
        ame_ui::app::App::font_profile(&self.ui)
    }

    fn native_menus(&self) -> Vec<ame_ui::app::NativeMenu> {
        #[cfg(target_os = "linux")]
        {
            Vec::new()
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.build_native_menus()
        }
    }

    fn on_native_menu_action(&mut self, id: &str) {
        self.handle_native_menu_action(id);
        let _ = self.drain_pending_ui_actions();
    }

    fn on_shortcut(&mut self, key: &str, modifiers: ame_ui::event::KeyModifiers) -> bool {
        let ui_handled = ame_ui::app::App::on_shortcut(&mut self.ui, key, modifiers);
        let handled = ui_handled || self.handle_global_key(key, modifiers);
        if handled && !self.drain_pending_ui_actions() {
            self.request_ui_redraw();
        }
        handled
    }
    fn on_shortcut_repeat(&mut self, key: &str, modifiers: ame_ui::event::KeyModifiers) -> bool {
        self.handle_shortcut_repeat_impl(key, modifiers)
    }
    fn on_modifiers_changed(&mut self, _modifiers: ame_ui::event::KeyModifiers) -> bool {
        if self.screen == Screen::Editor {
            self.request_ui_redraw();
            true
        } else {
            false
        }
    }

    fn has_global_shortcuts(&self) -> bool {
        true
    }

    fn autofocus_first_field(&self) -> bool {
        self.command_palette_open
    }

    fn captures_keyboard_input(&self) -> bool {
        ame_ui::app::App::captures_keyboard_input(&self.ui)
    }

    fn asset_store(&self) -> AssetStore {
        self.assets.clone()
    }

    fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    fn on_canvas_focus_changed(&mut self, canvas_id: &str, focused: bool) {
        self.handle_viewport_canvas_focus_changed(canvas_id, focused);
    }

    fn on_canvas_key_event(&mut self, canvas_id: &str, event: ame_ui::app::CanvasKeyEvent) -> bool {
        if canvas_id == "kagari.viewport"
            && event.pressed
            && self.handle_pen_key_event(&event.key.to_ascii_lowercase())
        {
            return true;
        }
        self.handle_viewport_canvas_key_event(canvas_id, event)
    }

    fn on_canvas_ime_event(&mut self, canvas_id: &str, event: ame_ui::app::CanvasImeEvent) -> bool {
        self.handle_viewport_canvas_ime_event(canvas_id, event)
    }

    fn canvas_ime_cursor_area(&self, canvas_id: &str) -> Option<(f64, f64, f64, f64)> {
        self.compute_viewport_ime_cursor_area(canvas_id)
    }

    fn on_canvas_pointer_event(&mut self, canvas_id: &str, event: CanvasPointerEvent) -> bool {
        match canvas_id {
            "kagari.graph" => self.handle_graph_canvas_pointer(event),
            "kagari.viewport" => self.handle_viewport_canvas_pointer(event),
            "kagari.timeline" => self.handle_timeline_canvas_pointer(event),
            "kagari.asset_grid" => self.handle_asset_grid_pointer(event),
            "kagari.flowchart" => self.handle_flowchart_canvas_pointer(event),
            "kagari.node_graph" => self.handle_node_graph_canvas_pointer(event),
            "kagari.scopes" => self.handle_scopes_canvas_pointer(event),
            "kagari.color_wheels" => self.handle_color_wheels_canvas_pointer(event),
            "kagari.audio_console" => self.handle_audio_console_canvas_pointer(event),
            "kagari.accent_swatches" => self.handle_accent_swatches_canvas_pointer(event),
            _ => false,
        }
    }

    fn on_canvas_scroll(&mut self, canvas_id: &str, event: CanvasScrollEvent) -> bool {
        if !event.x.is_finite() || !event.delta_x.is_finite() || !event.delta_y.is_finite() {
            return false;
        }
        if canvas_id == "kagari.viewport" {
            if event.modifiers.is_primary() || event.modifiers.alt {
                let zoom_factor = (1.0 - event.delta_y / 320.0).clamp(0.5, 2.0);
                self.adjust_composition_zoom(zoom_factor);
            } else {
                self.viewport_pan[0] += event.delta_x;
                self.viewport_pan[1] += event.delta_y;
            }
            self.sync_bindings_logged();
            return true;
        }
        if canvas_id == "kagari.asset_grid" {
            return self.handle_asset_grid_scroll(event);
        }
        if canvas_id == "kagari.audio_console" {
            return self.handle_audio_console_scroll(event);
        }
        if canvas_id == "kagari.node_graph" {
            if event.modifiers.is_primary() || event.modifiers.alt {
                let zoom_factor = (1.0 - event.delta_y / 320.0).clamp(0.5, 2.0);
                self.node_graph_zoom = (self.node_graph_zoom * zoom_factor).clamp(0.5, 2.5);
            } else {
                self.node_graph_pan[0] += event.delta_x;
                self.node_graph_pan[1] += event.delta_y;
            }
            return true;
        }
        if canvas_id == "kagari.flowchart" {
            if event.modifiers.is_primary() || event.modifiers.alt {
                let zoom_factor = (1.0 - event.delta_y / 320.0).clamp(0.5, 2.0);
                self.flowchart_zoom = (self.flowchart_zoom * zoom_factor).clamp(0.5, 2.5);
            } else {
                self.flowchart_pan[0] += event.delta_x;
                self.flowchart_pan[1] += event.delta_y;
            }
            return true;
        }
        if canvas_id != "kagari.timeline" && canvas_id != "kagari.graph" {
            return false;
        }

        let duration = self
            .project_model
            .active_composition()
            .duration_frames
            .max(1);
        let total = f64::from(duration);
        let width = self.timeline_width.max(1.0);
        let (old_start, old_span) = self.timeline_window(duration);
        let anchor_fraction = (event.x / width).clamp(0.0, 1.0);

        if event.modifiers.is_primary() && event.delta_y != 0.0 {
            let anchor_frame = old_start + anchor_fraction * old_span;
            let zoom_factor = (1.0 - event.delta_y / 400.0).clamp(0.5, 2.0);
            self.timeline_zoom = (self.timeline_zoom * zoom_factor).clamp(1.0, 64.0);
            let new_span = (total / self.timeline_zoom).clamp(1.0, total);
            self.timeline_start_frame =
                (anchor_frame - anchor_fraction * new_span).clamp(0.0, (total - new_span).max(0.0));
        } else {
            let horizontal_delta = if event.delta_x != 0.0 {
                event.delta_x
            } else if event.modifiers.shift || canvas_id == "kagari.graph" {
                event.delta_y
            } else {
                0.0
            };
            if horizontal_delta != 0.0 {
                self.timeline_start_frame = (old_start - horizontal_delta * old_span / width)
                    .clamp(0.0, (total - old_span).max(0.0));
            }
            if canvas_id == "kagari.timeline" && !event.modifiers.shift && event.delta_y != 0.0 {
                let visible_layers = self.timeline_layers().len();
                let max_scroll = (visible_layers as f64 * 28.0
                    - (self.timeline_canvas_height - 22.0).max(0.0))
                .max(0.0);
                self.timeline_vertical_scroll =
                    (self.timeline_vertical_scroll + event.delta_y).clamp(0.0, max_scroll);
            }
        }

        self.sync_bindings_logged();
        true
    }
    fn on_canvas_gesture(
        &mut self,
        canvas_id: &str,
        event: ame_ui::app::CanvasGestureEvent,
    ) -> bool {
        use ame_ui::app::CanvasGestureKind;
        match canvas_id {
            "kagari.viewport" => match event.gesture {
                CanvasGestureKind::Pinch { delta, .. } if delta.is_finite() => {
                    self.adjust_composition_zoom((1.0 + delta).clamp(0.5, 2.0));
                    self.sync_bindings_logged();
                    true
                }
                CanvasGestureKind::Pan {
                    delta_x, delta_y, ..
                } if delta_x.is_finite() && delta_y.is_finite() => {
                    self.viewport_pan[0] += delta_x;
                    self.viewport_pan[1] += delta_y;
                    self.sync_bindings_logged();
                    true
                }
                _ => false,
            },
            "kagari.timeline" | "kagari.graph" => {
                let duration = self
                    .project_model
                    .active_composition()
                    .duration_frames
                    .max(1);
                let total = f64::from(duration);
                let width = self.timeline_width.max(1.0);
                let (old_start, old_span) = self.timeline_window(duration);
                match event.gesture {
                    CanvasGestureKind::Pinch { delta, .. }
                        if delta.is_finite() && event.x.is_finite() =>
                    {
                        let anchor_fraction = (event.x / width).clamp(0.0, 1.0);
                        let anchor_frame = old_start + anchor_fraction * old_span;
                        self.timeline_zoom =
                            (self.timeline_zoom * (1.0 + delta).clamp(0.5, 2.0)).clamp(1.0, 64.0);
                        let new_span = (total / self.timeline_zoom).clamp(1.0, total);
                        self.timeline_start_frame = (anchor_frame - anchor_fraction * new_span)
                            .clamp(0.0, (total - new_span).max(0.0));
                        self.sync_bindings_logged();
                        true
                    }
                    CanvasGestureKind::Pan { delta_x, .. } if delta_x.is_finite() => {
                        self.timeline_start_frame = (old_start - delta_x * old_span / width)
                            .clamp(0.0, (total - old_span).max(0.0));
                        self.sync_bindings_logged();
                        true
                    }
                    _ => false,
                }
            }
            "kagari.node_graph" => match event.gesture {
                CanvasGestureKind::Pinch { delta, .. } if delta.is_finite() => {
                    self.node_graph_zoom =
                        (self.node_graph_zoom * (1.0 + delta).clamp(0.5, 2.0)).clamp(0.5, 2.5);
                    true
                }
                CanvasGestureKind::Pan {
                    delta_x, delta_y, ..
                } if delta_x.is_finite() && delta_y.is_finite() => {
                    self.node_graph_pan[0] += delta_x;
                    self.node_graph_pan[1] += delta_y;
                    true
                }
                _ => false,
            },
            "kagari.flowchart" => match event.gesture {
                CanvasGestureKind::Pinch { delta, .. } if delta.is_finite() => {
                    self.flowchart_zoom =
                        (self.flowchart_zoom * (1.0 + delta).clamp(0.5, 2.0)).clamp(0.5, 2.5);
                    true
                }
                CanvasGestureKind::Pan {
                    delta_x, delta_y, ..
                } if delta_x.is_finite() && delta_y.is_finite() => {
                    self.flowchart_pan[0] += delta_x;
                    self.flowchart_pan[1] += delta_y;
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn canvas_cursor(&self, canvas_id: &str, x: f64, y: f64) -> Option<ame_ui::CursorIcon> {
        use ame_ui::CursorIcon;
        use crate::ame_studio_asset_grid::{asset_grid_card_at, asset_grid_scrollbar_hit};
        match canvas_id {
            "kagari.viewport" => Some(self.hovered_viewport_cursor(x, y)),
            "kagari.timeline" => {
                if let Some(c) = self.timeline_scrollbar_cursor(x, y) {
                    return Some(c);
                }
                if self.timeline_pan_drag.is_some() {
                    return Some(CursorIcon::Grabbing);
                }
                if self.timeline_work_area_drag.is_some() || self.timeline_clip_drag.is_some() {
                    return Some(CursorIcon::EwResize);
                }
                if self.timeline_width > 0.0 {
                    let duration = self
                        .project_model
                        .active_composition()
                        .duration_frames
                        .max(1);
                    let (timeline_start, visible_frames) = self.timeline_window(duration);
                    if y <= 12.0 {
                        if let Some((start_frame, end_frame)) = self.playback_range {
                            let start_x = self.timeline_width
                                * (f64::from(start_frame) - timeline_start)
                                / visible_frames;
                            let end_x = self.timeline_width
                                * (f64::from(end_frame.saturating_add(1)) - timeline_start)
                                / visible_frames;
                            if (x - start_x).abs().min((x - end_x).abs()) <= 10.0 {
                                return Some(CursorIcon::EwResize);
                            }
                        }
                    }
                    if y <= 22.0 {
                        return Some(CursorIcon::ColResize);
                    }
                    let track_index = ((y - 22.0 + self.timeline_vertical_scroll) / 28.0).floor();
                    if track_index >= 0.0 {
                        if let Some(layer) = self.timeline_layers().get(track_index as usize) {
                            let clip_start = self.timeline_width
                                * (f64::from(layer.in_frame) - timeline_start)
                                / visible_frames;
                            let clip_end = self.timeline_width
                                * (f64::from(layer.out_frame) - timeline_start)
                                / visible_frames;
                            if (x - clip_start).abs() <= 8.0 || (x - clip_end).abs() <= 8.0 {
                                return Some(CursorIcon::EwResize);
                            }
                            if x >= clip_start && x <= clip_end {
                                return Some(CursorIcon::Grab);
                            }
                        }
                    }
                }
                None
            }
            "kagari.graph" => {
                if self.graph_key_drag.is_some() || self.graph_pan_drag.is_some() {
                    Some(CursorIcon::Grabbing)
                } else if self.graph_key_near(x, y).is_some() {
                    Some(CursorIcon::Grab)
                } else {
                    Some(CursorIcon::Crosshair)
                }
            }
            "kagari.color_wheels" => {
                if self.color_wheel_drag.is_some() {
                    Some(CursorIcon::Grabbing)
                } else if self.color_wheels_hover.is_some() {
                    Some(CursorIcon::Grab)
                } else {
                    Some(CursorIcon::Crosshair)
                }
            }
            "kagari.node_graph" => {
                if self.node_graph_pan_drag.is_some()
                    || self.node_graph_drag_node.is_some()
                    || self.node_graph_drag_wire.is_some()
                {
                    Some(CursorIcon::Grabbing)
                } else {
                    let region = self.node_graph_bounds.and_then(|(bx, by, _, _)| {
                        self.node_graph_hit(x + bx, y + by).map(|(_, r)| r)
                    });
                    Some(match region {
                        Some(1) | Some(5) => CursorIcon::Crosshair,
                        Some(2..=4) => CursorIcon::Pointer,
                        _ => CursorIcon::Grab,
                    })
                }
            }
            "kagari.flowchart" => {
                if self.flowchart_pan_drag.is_some() || self.flowchart_wire_drag.is_some() {
                    Some(CursorIcon::Grabbing)
                } else {
                    Some(match self.flowchart_hit_local(x, y) {
                        Some((_, 1)) | Some((_, 2)) => CursorIcon::Crosshair,
                        Some(_) => CursorIcon::Pointer,
                        None => CursorIcon::Grab,
                    })
                }
            }
            "kagari.audio_console" => {
                let over_button = self.audio_console_bounds.is_some_and(|(bx, by, _, _)| {
                    self.audio_console_hit(x + bx, y + by)
                        .is_some_and(|(_, region)| region != 0)
                });
                Some(if over_button { CursorIcon::Pointer } else { CursorIcon::NsResize })
            }
            "kagari.scopes" => Some(CursorIcon::Pointer),
            "kagari.accent_swatches" => self.accent_swatches_cursor(x, y),
            "kagari.asset_grid" => {
                let sb = self.asset_grid_scrollbar_drag.is_some()
                    || asset_grid_scrollbar_hit(self.asset_grid_width, self.asset_grid_height, self.asset_grid_total_height, self.asset_grid_scroll, x, y);
                if sb { Some(CursorIcon::NsResize) }
                else if asset_grid_card_at(self.asset_grid_width, self.asset_grid_scroll, x, y).is_some() { Some(CursorIcon::Pointer) }
                else { None }
            }
            _ => None,
        }
    }

    fn canvas_scene_dirty(&self, canvas_id: &str) -> bool {
        self.canvas_scene_dirty_inner(canvas_id)
    }

    fn draw_canvas(
        &mut self,
        canvas_id: &str,
        scene: &mut Scene,
        bounds: CanvasBounds,
        context: &mut CanvasContext<'_>,
        viewport: Viewport,
        tree: &ViewTree,
    ) {
        static PROFILE_CANVAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let profile = *PROFILE_CANVAS
            .get_or_init(|| std::env::var_os("KAGARI_PROFILE_CANVAS").is_some());
        let started = std::time::Instant::now();
        self.draw_canvas_inner(canvas_id, scene, bounds, context, viewport, tree);
        if profile {
            eprintln!(
                "CANVAS {} {:.2}ms",
                canvas_id,
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
    }

    fn content_max_width(&self) -> Option<f32> {
        None
    }

    fn canvas_frame_interval(&self) -> Option<std::time::Duration> {
        if self.is_playing || self.background_jobs_pending() || self.viewport_preview_inflight {
            Some(std::time::Duration::from_millis(16))
        } else {
            None
        }
    }

    // Cached canvases may not be drawn at all while the editor is idle.
    fn tick_interval(&self) -> Option<std::time::Duration> {
        if self.timeline_scrubbing && self.scrub_last_move_at.is_some() {
            return Some(std::time::Duration::from_millis(120));
        }
        if self.transform_scrub_last_at.is_some() || self.param_slider_last_at.is_some() || self.text_edit_last_at.is_some() {
            return Some(std::time::Duration::from_millis(80));
        }
        // The export page has no active editor canvas. A completed worker
        // must wake the controls even when no frame metrics are delivered.
        if self.background_jobs_pending() {
            return Some(std::time::Duration::from_millis(80));
        }
        if self.preview_cache.generation() != self.preview_cache_synced_generation { return Some(std::time::Duration::from_millis(80)); }
        if self.screen == Screen::Editor
            && (!self.waveform_requested.is_empty()
                || !self.asset_render_preview_requested.is_empty()
                || !self.asset_render_preview_pending.is_empty())
        {
            Some(std::time::Duration::from_millis(100))
        } else if self.autosave_job.is_some() {
            Some(std::time::Duration::from_millis(250))
        } else if self.autosave_due_for_revision() {
            Some(std::time::Duration::from_secs(1))
        } else {
            None
        }
    }

    fn on_tick(&mut self) {
        if self.timeline_scrubbing && self.scrub_last_move_at.is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(150)) {
            self.scrub_last_move_at = None; self.sync_scrub_bindings(); self.request_ui_redraw();
        }
        if self.transform_scrub_last_at.is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(200)) {
            self.settle_transform_scrub();
        }
        if self.param_slider_last_at.is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(250)) {
            self.settle_param_slider_edit();
        }
        if self.text_edit_last_at.is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(900)) {
            self.settle_text_edit();
        }
        let old_status = self.save_status.clone();
        let preview_changed = self.preview_cache.generation() != self.preview_cache_synced_generation;
        self.preview_cache_synced_generation = self.preview_cache.generation();
        self.maybe_autosave();
        let waves = !self.waveform_requested.is_empty() && self.update_audio_waveforms(&[]);
        let assets = (!self.asset_render_preview_requested.is_empty()
            || !self.asset_render_preview_pending.is_empty())
            && self.update_asset_preview_results();
        let jobs_changed = self.background_jobs_pending() && self.poll_background_jobs();
        if self.save_status != old_status || waves || assets || jobs_changed || preview_changed {
            self.request_ui_redraw();
            self.sync_bindings_logged();
        }
    }

    fn on_frame_metrics(&mut self, metrics: ame_ui::app::FrameMetrics) {
        if std::env::var_os("KAGARI_PROFILE_UI").is_some() {
            eprintln!(
                "kagari frame#{} nodes={} tree={:.2}ms ui_rec={:.2}ms gpu={:.2}ms in_disp={:?} in_to_redraw={:?} in_to_present={:?} redraw_to_present={:?}",
                metrics.frame_index,
                metrics.node_count,
                metrics.tree_build_ms,
                metrics.ui_record_ms,
                metrics.gpu_submit_ms,
                metrics.input_dispatch_ms,
                metrics.input_to_redraw_start_ms,
                metrics.input_to_present_ms,
                metrics.redraw_to_present_return_ms,
            );
        }
        if self.poll_background_jobs() {
            self.sync_bindings_logged();
            self.request_ui_redraw();
        }
    }

    fn theme(&self) -> Theme {
        ame_studio_prefs_runtime::build_studio_theme(
            &self.ui_theme,
            &self.ui_scale,
            &self.accent_color,
        )
    }

    fn window_config(&self) -> WindowConfig {
        self.ui.window.clone()
    }

    fn shared_view_tree(&mut self) -> Option<ViewTree> {
        match self.ui.view_tree() {
            Ok(tree) => Some(tree),
            Err(error) => {
                eprintln!("[kagari-studio] .ame evaluation error: {error}");
                None
            }
        }
    }

    fn try_shared_view_tree(&mut self) -> Result<Option<ViewTree>, String> {
        ame_ui::app::App::try_shared_view_tree(&mut self.ui)
    }

    fn try_shared_view_tree_arc(&mut self) -> Result<Option<std::sync::Arc<ViewTree>>, String> {
        // Sample the clock before bindings are read. All canvases in this render
        // must see the same playhead, even if recording spans a frame boundary.
        self.advance_playback();
        ame_ui::app::App::try_shared_view_tree_arc(&mut self.ui)
    }

    fn set_virtual_list_ranges(
        &mut self,
        ranges: &std::collections::HashMap<String, std::ops::Range<usize>>,
    ) {
        if self.workspace == Workspace::Audio {
            let mut normalized_ranges = ranges.clone();
            let source_id = self.audio_tracks_virtual_list_source_id();
            if let Some(source_id) = source_id.as_deref() {
                if let Some(range) = normalized_ranges.remove("audio_tracks") {
                    normalized_ranges
                        .entry(source_id.to_owned())
                        .or_insert(range);
                }
            }
            self.virtual_list_ranges.clone_from(&normalized_ranges);
            ame_ui::app::App::set_virtual_list_ranges(&mut self.ui, &normalized_ranges);
        } else {
            self.virtual_list_ranges.clone_from(ranges);
            ame_ui::app::App::set_virtual_list_ranges(&mut self.ui, ranges);
        }
    }

    fn on_event(&mut self, event: &AmeEvent) {
        if matches!(event, AmeEvent::AppMessage(message) if message == UI_REDRAW_MESSAGE) {
            return;
        }
        if let AmeEvent::AppMessage(message) = event {
            if let Some(path) = message.strip_prefix("open_project_path:") {
                self.request_project_open(std::path::Path::new(path));
                self.sync_bindings_logged();
                self.request_ui_redraw();
                return;
            }
        }
        if matches!(event, AmeEvent::AppMessage(message) if message == super::ROTO_ANALYSIS_READY_MESSAGE)
        {
            self.complete_roto_analysis();
            return;
        }
        if matches!(event, AmeEvent::AppMessage(message) if message == super::ROTO_PROPAGATION_READY_MESSAGE)
        {
            self.complete_roto_propagation();
            return;
        }
        let mut needs_redraw = false;
        if let AmeEvent::Resized { width, height } = event {
            let compact = *width < 1300 || *height < 760;
            let narrow = *width < 950;
            let tiny_height = *height < 560;
            let home_hero_large = *width >= 600 && *height >= 700;
            let home_hero_xlarge = *width >= 850 && *height >= 860;
            let wide = *width >= 1500 && *height >= 850;
            let medium = *width >= 1240;
            let home_scroll_tier = if *height < 500 {
                "tiny"
            } else if *height < 700 {
                "short"
            } else if *height < 860 {
                "medium"
            } else if *height < 980 {
                "tall"
            } else {
                "full"
            };
            let mut changed = false;
            if medium != self.medium {
                self.medium = medium;
                changed = true;
            }
            if narrow != self.narrow {
                self.narrow = narrow;
                changed = true;
            }
            if tiny_height != self.tiny_height {
                self.tiny_height = tiny_height;
                changed = true;
            }
            if home_hero_large != self.home_hero_large {
                self.home_hero_large = home_hero_large;
                changed = true;
            }
            if home_hero_xlarge != self.home_hero_xlarge {
                self.home_hero_xlarge = home_hero_xlarge;
                changed = true;
            }
            if compact != self.compact {
                self.compact = compact;
                if !self.zoom_manually_adjusted {
                    self.zoom = if compact { "20%" } else { "33%" }.to_owned();
                }
                changed = true;
            }
            if wide != self.wide {
                self.wide = wide;
                changed = true;
            }
            if home_scroll_tier != self.home_scroll_tier {
                self.home_scroll_tier = home_scroll_tier.to_owned();
                changed = true;
            }
            if changed {
                needs_redraw = true;
                self.sync_bindings_logged();
            }
        }
        if matches!(event, AmeEvent::PointerDown { .. }) { self.primary_pointer_down = true; }
        else if matches!(event, AmeEvent::PointerUp { .. }) { self.primary_pointer_down = false; }
        App::on_event(&mut self.ui, event);
        let drained = self.drain_pending_ui_actions();
        if matches!(event, AmeEvent::PointerUp { .. }) {
            self.settle_transform_scrub();
            self.settle_param_slider_edit();
            self.settle_text_edit();
        }
        if !drained
            && (needs_redraw
                || matches!(
                    event,
                    AmeEvent::ButtonClicked(_)
                        | AmeEvent::ActionInvoked { .. }
                        | AmeEvent::CheckboxChanged { .. }
                        | AmeEvent::TextFieldChanged(_, _)
                        | AmeEvent::SliderChanged { .. }
                        | AmeEvent::SplitPaneChanged { .. }
                        | AmeEvent::TableColumnWidthChanged { .. }
                        | AmeEvent::TextInput(_)
                        | AmeEvent::ImePreedit { .. }
                        | AmeEvent::ImeCommit(_)
                        | AmeEvent::NotificationRetry { .. }
                        | AmeEvent::NotificationCancel { .. }
                        | AmeEvent::FileDropped { .. }
                        | AmeEvent::TaskUpdated { .. }
                ))
        {
            self.request_ui_redraw();
        }
    }

    fn on_close_requested(&mut self) -> bool {
        if self.confirm_exit {
            self.exit_confirm_open = true;
            self.sync_bindings_logged();
            self.request_ui_redraw();
            false
        } else {
            true
        }
    }
}

impl KagariStudio {
    fn background_jobs_pending(&self) -> bool {
        self.export_in_progress()
            || self.render_refresh_ticks > 0
            || self.video_import.is_some()
            || self.proxy_generation.is_some()
    }

    fn poll_background_jobs(&mut self) -> bool {
        let was_rendering = self.render_events.is_some();
        let events_changed = self.receive_video_export_events();
        let still_export_changed = self.receive_still_export_result();
        let workers_reaped = self.reap_finished_export_workers();
        let batch_advanced = self.advance_batch_export();
        if self.render_events.is_none() {
            self.active_render_destination = None;
            if self.previous_render_running {
                self.render_status = Self::export_status_label(&self.render_status, true);
                self.render_progress = 0;
                self.previous_render_running = false;
            }
        }
        if self.still_export_events.is_none() && self.previous_still_running {
            self.still_status = Self::export_status_label(&self.still_status, true);
            self.previous_still_running = false;
        }
        if !was_rendering && self.render_refresh_ticks > 0 {
            self.render_refresh_ticks -= 1;
        }
        // Drain all channels on this tick even if another job already changed.
        let import_changed = self.receive_video_import_result();
        let proxy_changed = self.receive_layer_proxy_generation();
        events_changed
            || still_export_changed
            || workers_reaped
            || batch_advanced
            || import_changed
            || proxy_changed
    }
}

#[path = "app_events.rs"]
mod app_events;
