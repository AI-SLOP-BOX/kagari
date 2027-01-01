use super::*;

impl KagariStudio {
    pub(crate) fn handle_editor_workspace_action(
        &mut self,
        action_name: &str,
        action_value: Option<ActionValue>,
    ) -> bool {
        if matches!(
            action_name,
            "workspace_default"
                | "workspace_composition"
                | "workspace_scene"
                | "workspace_timeline"
                | "workspace_animation"
                | "workspace_graph"
                | "workspace_effects"
                | "workspace_audio"
                | "workspace_time_remap"
                | "workspace_mask"
                | "workspace_assets"
                | "workspace_text"
                | "workspace_layer_style"
                | "workspace_color"
                | "workspace_camera_light"
                | "workspace_dock"
        ) {
            self.workspace_picker_open = false;
        }
        match (action_name, action_value) {
            ("toggle_workspace_picker", _) => {
                self.workspace_picker_open = !self.workspace_picker_open;
                true
            }
            ("toggle_command_palette", _) => {
                self.workspace_picker_open = false;
                self.command_palette_open = !self.command_palette_open;
                true
            }
            ("back_to_editor", _) | ("timeline_tab", _) => {
                self.screen = Screen::Editor;
                self.render_queue = false;
                true
            }
            ("tool_select", _) => {
                self.selected_tool = "Selection";
                self.end_viewport_text_edit();
                true
            }
            ("tool_hand", _) => {
                self.selected_tool = "Hand";
                self.end_viewport_text_edit();
                true
            }
            ("tool_zoom", _) => {
                self.selected_tool = "Zoom";
                self.end_viewport_text_edit();
                true
            }
            ("tool_text", _) => {
                self.selected_tool = "Text";
                true
            }
            ("tool_shape", _) => {
                self.selected_tool = "Shape";
                self.end_viewport_text_edit();
                true
            }
            ("tool_pen", _) => {
                self.selected_tool = "Pen";
                self.end_viewport_text_edit();
                true
            }
            ("tool_roto", _) => {
                self.selected_tool = "RotoBrush";
                self.end_viewport_text_edit();
                true
            }
            ("tool_puppet", _) => {
                self.selected_tool = "Puppet";
                self.end_viewport_text_edit();
                true
            }
            ("roto_mode_foreground", _) => {
                self.roto_foreground = true;
                self.roto_status = crate::ame_studio_rust_i18n::tr("前景ストロークを選択").to_owned();
                true
            }
            ("roto_mode_background", _) => {
                self.roto_foreground = false;
                self.roto_status = crate::ame_studio_rust_i18n::tr("背景ストロークを選択").to_owned();
                true
            }
            ("roto_brush_radius_changed", Some(ActionValue::Number(value)))
                if value.is_finite() =>
            {
                self.roto_brush_radius = value.clamp(1.0, 128.0);
                true
            }
            ("roto_feather_radius_changed", Some(ActionValue::Number(value)))
                if value.is_finite() =>
            {
                self.roto_feather_radius = value.clamp(0.0, 32.0);
                true
            }
            ("roto_clear", _) => {
                self.clear_roto_brush();
                true
            }
            ("roto_propagate", _) => {
                if let Err(error) = self.start_roto_propagation() {
                    self.roto_status = error;
                };
                true
            }
            ("roto_cancel", _) => {
                self.cancel_roto_jobs();
                true
            }
            ("workspace_default", _) => {
                self.workspace = Workspace::Default;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_composition", _) => {
                self.workspace = Workspace::Composition;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_scene", _) => {
                self.workspace = Workspace::Scene;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_timeline", _) => {
                self.workspace = Workspace::Timeline;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_animation", _) => {
                self.workspace = Workspace::Animation;
                self.timeline_view = TimelineView::Animation;
                true
            }
            ("workspace_graph", _) => {
                self.workspace = Workspace::Graph;
                self.timeline_view = TimelineView::Graph;
                true
            }
            ("workspace_effects", _) => {
                self.workspace = Workspace::Effects;
                self.timeline_view = TimelineView::All;
                // Match After Effects' Effects & Presets panel: show the
                // searchable category/candidate browser immediately instead of
                // an empty right dock until the user clicks "+ エフェクトを追加".
                self.effect_browser_expanded = true;
                true
            }
            ("workspace_audio", _) => {
                self.workspace = Workspace::Audio;
                self.timeline_view = TimelineView::Audio;
                true
            }
            ("workspace_time_remap", _) => {
                self.workspace = Workspace::TimeRemap;
                self.timeline_view = TimelineView::Media;
                true
            }
            ("workspace_mask", _) => {
                self.workspace = Workspace::Mask;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_assets", _) => {
                self.workspace = Workspace::Assets;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_text", _) => {
                self.workspace = Workspace::Text;
                self.timeline_view = TimelineView::Text;
                true
            }
            ("workspace_layer_style", _) => {
                self.workspace = Workspace::LayerStyle;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_color", _) => {
                self.workspace = Workspace::Color;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_camera_light", _) => {
                self.workspace = Workspace::CameraLight;
                self.timeline_view = TimelineView::All;
                true
            }
            ("workspace_dock", _) => {
                self.workspace = Workspace::Dock;
                self.timeline_view = TimelineView::All;
                true
            }
            ("dock_workspace_layout_changed", Some(ActionValue::Text(layout))) => {
                self.dock_workspace_layout = layout.clone();
                true
            }
            ("dock_toggle_swap_sides", _) => {
                self.dock_swap_sides = !self.dock_swap_sides;
                let _ =
                    write_preference("dock_swap_sides", serde_json::json!(self.dock_swap_sides));
                self.sync_bindings_logged();
                true
            }
            ("dock_toggle_timeline_top", _) => {
                self.dock_timeline_top = !self.dock_timeline_top;
                let _ = write_preference(
                    "dock_timeline_top",
                    serde_json::json!(self.dock_timeline_top),
                );
                self.sync_bindings_logged();
                true
            }
            ("dock_reset_layout", _) => {
                self.dock_swap_sides = false;
                self.dock_timeline_top = false;
                self.dock_left_panel = "project".to_owned();
                self.dock_right_panel = "properties".to_owned();
                let idx = self.workspace.index();
                self.workspace_left_ratios[idx] = WORKSPACE_LEFT_DEFAULTS[idx];
                self.workspace_center_ratios[idx] = WORKSPACE_CENTER_DEFAULTS[idx];
                self.workspace_vertical_ratios[idx] = WORKSPACE_VERTICAL_DEFAULT;
                self.dock_workspace_layout = DEFAULT_DOCK_WORKSPACE_LAYOUT.to_owned();
                let _ = write_preference("dock_swap_sides", serde_json::json!(false));
                let _ = write_preference("dock_timeline_top", serde_json::json!(false));
                let _ = write_preference("dock_left_panel", serde_json::json!("project"));
                let _ = write_preference("dock_right_panel", serde_json::json!("properties"));
                self.sync_bindings_logged();
                true
            }
            ("dock_left_project", _) => {
                self.dock_left_panel = "project".to_owned();
                let _ = write_preference("dock_left_panel", serde_json::json!("project"));
                self.sync_bindings_logged();
                true
            }
            ("dock_left_scene", _) => {
                self.dock_left_panel = "scene".to_owned();
                let _ = write_preference("dock_left_panel", serde_json::json!("scene"));
                self.sync_bindings_logged();
                true
            }
            ("dock_left_assets", _) => {
                self.dock_left_panel = "assets".to_owned();
                let _ = write_preference("dock_left_panel", serde_json::json!("assets"));
                self.sync_bindings_logged();
                true
            }
            ("dock_right_properties", _) => {
                self.dock_right_panel = "properties".to_owned();
                let _ = write_preference("dock_right_panel", serde_json::json!("properties"));
                self.sync_bindings_logged();
                true
            }
            ("dock_right_effects", _) => {
                self.dock_right_panel = "effects".to_owned();
                let _ = write_preference("dock_right_panel", serde_json::json!("effects"));
                self.sync_bindings_logged();
                true
            }
            ("dock_right_color", _) => {
                self.dock_right_panel = "color".to_owned();
                let _ = write_preference("dock_right_panel", serde_json::json!("color"));
                self.sync_bindings_logged();
                true
            }
            ("dock_right_scene", _) => {
                self.dock_right_panel = "scene".to_owned();
                let _ = write_preference("dock_right_panel", serde_json::json!("scene"));
                self.sync_bindings_logged();
                true
            }
            _ => false,
        }
    }
}
