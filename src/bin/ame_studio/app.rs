use super::*;

pub(crate) const UI_REDRAW_MESSAGE: &str = "__kagari_ui_redraw__";

impl AfterEffectsStudio {
    /// Handle an app-wide key press. `App::on_shortcut` is called by the
    /// framework only when no text editor or IME owns focus; this keeps
    /// destructive shortcuts from firing while a text field is focused.
    pub(crate) fn handle_global_key(
        &mut self,
        key: &str,
        modifiers: ame_ui::event::KeyModifiers,
    ) -> bool {
        let mut needs_redraw = false;
            let lower_key = key.to_ascii_lowercase();
            let key_str = lower_key.as_str();
            let is_escape = matches!(key_str, "escape" | "named(escape)");
            let can_edit = self.screen == Screen::Editor
                && !self.captures_keyboard_input()
                && !self.viewport_text_editing;
            let custom_action = if !self.captures_keyboard_input() && !self.viewport_text_editing {
                ame_studio_prefs_runtime::match_custom_shortcut_action(
                    key,
                    modifiers,
                    &self.shortcut_preset,
                    &self.custom_shortcuts,
                    self.screen == Screen::Editor,
                )
            } else {
                None
            };
            let action = if let Some(custom_act) = custom_action {
                Some(custom_act)
            } else if !modifiers.alt && !modifiers.shift && is_escape {
                if self.exit_confirm_open {
                    Some("cancel_exit_app")
                } else if self.project_switch_confirm_open {
                    Some("cancel_project_switch")
                } else if self.composition_remove_confirm_open {
                    Some("composition_remove_cancel")
                } else if self.layer_remove_confirm_open {
                    Some("cancel_remove_selected_layer")
                } else if self.settings_open {
                    Some("close_settings")
                } else if can_edit {
                    self.clear_editor_selection();
                    needs_redraw = true;
                    None
                } else {
                    None
                }
            } else if modifiers.is_primary() {
                match key_str {
                    "a" if can_edit => { self.select_all_layers(); needs_redraw = true; None }
                    "z" if modifiers.shift => Some("redo_project"),
                    "z" => Some("undo_project"),
                    "y" => Some("redo_project"),
                    "s" if self.screen == Screen::Editor => Some("save_project"),
                    "d" if modifiers.shift && self.screen == Screen::Editor => Some("split_selected_layer_at_playhead"),
                    "d" if self.screen == Screen::Editor => Some("duplicate_selected_layer"),
                    "c" if modifiers.shift && can_edit => Some("precompose_selected_layers"),
                    "c" if can_edit => { self.copy_selected_layer(); needs_redraw = true; None }
                    "v" if can_edit => { self.paste_copied_layer(); needs_redraw = true; None }
                    "n" => Some("new_project"),
                    "m" if self.screen == Screen::Editor => Some("go_export"),
                    "," => Some("go_settings"),
                    "q" => Some("exit_app"),
                    _ => None,
                }
            } else if self.screen == Screen::Projects && !modifiers.alt && !modifiers.shift {
                match key_str {
                    "enter" | "return" | "named(enter)" => Some("project_open_selected"),
                    "delete" | "backspace" | "named(delete)" | "named(backspace)" => {
                        Some("project_remove_selected")
                    }
                    "escape" | "named(escape)" => Some("project_clear_selection"),
                    _ => None,
                }
            } else if self.screen == Screen::Editor && !modifiers.alt && !modifiers.shift {
                match key_str {
                    "f5" | "named(f5)" => Some("reload_ame_ui"),
                    "f9" | "named(f9)" => Some("ease_selected_layer"),
                    _ if !self.captures_keyboard_input() && !self.viewport_text_editing => {
                        match key_str {
                            " " | "space" | "named(space)" => Some("play_toggle"),
                            "j" => Some("previous_keyframe"),
                            "k" => Some("next_keyframe"),
                            "u" => {
                                self.toggle_selected_timeline_properties();
                                needs_redraw = true;
                                None
                            }
                            "b" => Some("set_playback_range_start"),
                            "n" => Some("set_playback_range_end"),
                            "m" => Some("add_timeline_marker"),
                            "[" => Some("layer_in_to_playhead"),
                            "]" => Some("layer_out_to_playhead"),
                            "v" => Some("tool_select"),
                            "h" => Some("tool_hand"),
                            "z" => Some("tool_zoom"),
                            "t" => Some("tool_text"),
                            "q" => Some("tool_shape"),
                            "g" => Some("tool_pen"),
                            "r" => Some("tool_roto"),
                            "p" => Some("tool_puppet"),
                            "delete" | "backspace" | "named(delete)" | "named(backspace)"
                                if self.viewport_pen_nodes.is_empty() =>
                            {
                                self.remove_selected_keyframes_or_layers();
                                needs_redraw = true;
                                None
                            }
                            "," | "arrowleft" | "named(arrowleft)" | "pageup" | "named(pageup)" => {
                                Some("step_frame_backward")
                            }
                            "." | "arrowright" | "named(arrowright)" | "pagedown"
                            | "named(pagedown)" => Some("step_frame_forward"),
                            _ => None,
                        }
                    }
                    _ => None,
                }
            } else {
                None
            };
            let action = action.filter(|act| {
                custom_action.is_some()
                    || !ame_studio_prefs_runtime::action_has_custom_override(
                        act,
                        &self.shortcut_preset,
                        &self.custom_shortcuts,
                    )
            });
            if let Some(name) = action {
                needs_redraw = true;
                let _ = self.handle_action(HostAction {
                    name: name.to_owned(),
                    value: None,
                    target: None,
                });
            }
        needs_redraw
    }

    pub(crate) fn request_ui_redraw(&self) {
        if let Some(sender) = &self.app_event_sender {
            let _ = sender.send(UI_REDRAW_MESSAGE);
        }
    }

    fn drain_pending_ui_actions(&mut self) -> bool {
        let mut drained = false;
        while let Some(action) = self.ui.take_pending_event() {
            drained = true;
            if let Err(error) = self.handle_action(action) {
                eprintln!("Ame VFX action failed: {error}");
            }
        }
        if drained {
            self.request_ui_redraw();
        }
        drained
    }
}

impl App for AfterEffectsStudio {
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
            // AmeUI's Linux winit backend does not expose a GTK-backed window for OS menu bars;
            // returning empty lets kagari-studio launch cleanly using its in-app toolbar/palette.
            Vec::new()
        }
        #[cfg(not(target_os = "linux"))]
        {
            ame_ui::app::App::native_menus(&self.ui)
        }
    }

    fn on_native_menu_action(&mut self, id: &str) {
        ame_ui::app::App::on_native_menu_action(&mut self.ui, id);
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

    fn has_global_shortcuts(&self) -> bool {
        true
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
        match canvas_id {
            "kagari.viewport" => Some(self.hovered_viewport_cursor(x, y)),
            "kagari.timeline" => {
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
            "kagari.graph" | "kagari.color_wheels" => {
                if self.graph_key_drag.is_some() || self.graph_pan_drag.is_some() {
                    Some(CursorIcon::Grabbing)
                } else {
                    Some(CursorIcon::Crosshair)
                }
            }
            "kagari.node_graph" => Some(if self.node_graph_pan_drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            }),
            "kagari.flowchart" => Some(if self.flowchart_pan_drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            }),
            _ => None,
        }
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
        self.draw_canvas_inner(canvas_id, scene, bounds, context, viewport, tree);
    }

    fn content_max_width(&self) -> Option<f32> {
        None
    }

    fn canvas_frame_interval(&self) -> Option<std::time::Duration> {
        if self.is_playing
            || self.render_events.is_some()
            || self.render_worker.is_some()
            || self.still_export_events.is_some()
            || self.still_export_worker.is_some()
            || self.video_import.is_some()
            || self.proxy_generation.is_some()
            || self.render_refresh_ticks > 0
            || self.viewport_preview_inflight
        {
            Some(std::time::Duration::from_millis(16))
        } else if self.screen == Screen::Editor
            && (!self.waveform_requested.is_empty()
                || !self.asset_render_preview_requested.is_empty()
                || !self.asset_render_preview_pending.is_empty())
        {
            Some(std::time::Duration::from_millis(100))
        } else if self.screen == Screen::Editor
            && self.autosave_secs > 0
            && self.project_file_path.is_some()
        {
            Some(std::time::Duration::from_secs(
                self.autosave_secs.clamp(1, 60),
            ))
        } else {
            None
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
        let was_rendering = self.render_events.is_some();
        let events_changed = self.receive_video_export_events();
        let still_export_changed = self.receive_still_export_result();
        let workers_reaped = self.reap_finished_export_workers();
        let import_changed = self.receive_video_import_result();
        let proxy_changed = self.receive_layer_proxy_generation();
        if !was_rendering && self.render_refresh_ticks > 0 {
            self.render_refresh_ticks -= 1;
        }
        if (was_rendering && events_changed)
            || still_export_changed
            || import_changed
            || proxy_changed
            || workers_reaped
        {
            self.sync_bindings_logged();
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

    fn try_shared_view_tree_arc(
        &mut self,
    ) -> Result<Option<std::sync::Arc<ViewTree>>, String> {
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
                if let Some(range) = normalized_ranges.remove(source_id) {
                    normalized_ranges
                        .entry("audio_tracks".to_owned())
                        .or_insert(range);
                }
            }
            let audio_range_changed = self.virtual_list_ranges.get("audio_tracks")
                != normalized_ranges.get("audio_tracks");
            self.virtual_list_ranges = normalized_ranges;
            if audio_range_changed {
                let _ = self.sync_audio_tracks_binding();
            } else {
                let mut ui_ranges = self.virtual_list_ranges.clone();
                if let Some(range) = self.virtual_list_ranges.get("audio_tracks").cloned() {
                    let len = range.end.saturating_sub(range.start);
                    Self::insert_audio_tracks_ui_range(
                        &mut ui_ranges,
                        source_id.as_deref(),
                        len,
                    );
                }
                ame_ui::app::App::set_virtual_list_ranges(&mut self.ui, &ui_ranges);
            }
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
            let wide = *width >= 1500 && *height >= 850;
            let medium = *width >= 1240;
            let mut changed = false;
            if medium != self.medium {
                self.medium = medium;
                changed = true;
            }
            if narrow != self.narrow {
                self.narrow = narrow;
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
            if changed {
                needs_redraw = true;
                self.sync_bindings_logged();
            }
        }
        App::on_event(&mut self.ui, event);
        let drained = self.drain_pending_ui_actions();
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
