use ame_ui::app::{NativeMenu, NativeMenuItem};

use super::*;

impl KagariStudio {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_secondary_native_menus(
        &self,
        in_editor: bool,
        has_layer: bool,
        has_layers: bool,
        has_comp: bool,
        interp_sub: NativeMenuItem,
        velocity_sub: NativeMenuItem,
        motion_presets_sub: NativeMenuItem,
        expr_sub: NativeMenuItem,
    ) -> Vec<NativeMenu> {
        let animation_menu = NativeMenu::new(
            "Animation",
            vec![
                interp_sub,
                velocity_sub,
                motion_presets_sub,
                expr_sub,
                NativeMenuItem::separator(),
                menu_item(
                    "select_keyframes_in_work_area",
                    "Select Keyframes in Work Area",
                    None,
                    has_layer,
                ),
                menu_item(
                    "select_keyframes_at_playhead",
                    "Select Keyframes at Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "select_keyframes_before_playhead",
                    "Select Keyframes Before Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "select_keyframes_after_playhead",
                    "Select Keyframes After Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "duplicate_selected_keyframes_at_playhead",
                    "Duplicate Keyframes at Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "reverse_selected_keyframes",
                    "Reverse Keyframes",
                    None,
                    has_layer,
                ),
                menu_item(
                    "graph_clear_keyframes",
                    "Clear Selected Layer Keyframes",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                check_item(
                    "graph_toggle_speed_mode",
                    "Show Speed Graph",
                    None,
                    in_editor,
                    self.graph_speed_mode,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "variation_cycle",
                    "Variation — Next Look",
                    Some("Shift+V"),
                    has_layer,
                ),
                menu_item(
                    "variation_reset",
                    "Reset Variation",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "look_cycle",
                    "Look — Next Grade",
                    Some("Shift+G"),
                    has_comp,
                ),
                menu_item(
                    "look_reset",
                    "Reset Look",
                    None,
                    has_comp,
                ),
                menu_item(
                    "auto_levels_current_frame",
                    "Auto Levels (Current Frame)",
                    Some("Shift+E"),
                    has_comp,
                ),
                menu_item(
                    "reference_compare",
                    "Reference Compare — Pin / Wipe",
                    Some("Shift+C"),
                    has_comp,
                ),
                menu_item(
                    "reference_clear",
                    "Clear Reference Frame",
                    Some("Shift+X"),
                    has_comp,
                ),
                menu_item(
                    "match_reference_grade",
                    "Match Grade to Reference",
                    Some("Alt+Shift+G"),
                    has_comp,
                ),
                menu_item(
                    "flip_compare",
                    "Flip Before/After Frame",
                    Some("Shift+F"),
                    has_comp,
                ),
            ],
        );

        let prop_filter_sub = NativeMenuItem::submenu(
            "Timeline Property Filter",
            vec![
                check_item(
                    "timeline_filter_all",
                    "Show All Properties",
                    None,
                    in_editor,
                    matches!(self.timeline_prop_filter, TimelinePropFilter::All),
                ),
                check_item(
                    "timeline_filter_animated",
                    "Animated Only",
                    Some("Shift+U"),
                    in_editor,
                    matches!(self.timeline_prop_filter, TimelinePropFilter::AnimatedOnly),
                ),
                NativeMenuItem::separator(),
                check_item(
                    "timeline_solo_prop_position",
                    "Position",
                    Some("Shift+P"),
                    has_layer,
                    matches!(
                        self.timeline_prop_filter,
                        TimelinePropFilter::Single(TimelinePropKind::Position)
                    ),
                ),
                check_item(
                    "timeline_solo_prop_anchor",
                    "Anchor Point",
                    Some("Shift+A"),
                    has_layer,
                    matches!(
                        self.timeline_prop_filter,
                        TimelinePropFilter::Single(TimelinePropKind::Anchor)
                    ),
                ),
                check_item(
                    "timeline_solo_prop_scale",
                    "Scale",
                    Some("Shift+S"),
                    has_layer,
                    matches!(
                        self.timeline_prop_filter,
                        TimelinePropFilter::Single(TimelinePropKind::Scale)
                    ),
                ),
                check_item(
                    "timeline_solo_prop_rotation",
                    "Rotation",
                    Some("Shift+R"),
                    has_layer,
                    matches!(
                        self.timeline_prop_filter,
                        TimelinePropFilter::Single(TimelinePropKind::Rotation)
                    ),
                ),
                check_item(
                    "timeline_solo_prop_opacity",
                    "Opacity",
                    Some("Shift+T"),
                    has_layer,
                    matches!(
                        self.timeline_prop_filter,
                        TimelinePropFilter::Single(TimelinePropKind::Opacity)
                    ),
                ),
            ],
        );

        let timeline_menu = NativeMenu::new(
            "Timeline",
            vec![
                menu_item("play_toggle", "Play / Pause", None, has_comp),
                menu_item("previous_keyframe", "Previous Keyframe", None, has_comp),
                menu_item("next_keyframe", "Next Keyframe", None, has_comp),
                menu_item(
                    "jump_to_comp_start",
                    "Go to Comp Start",
                    Some("Home"),
                    has_comp,
                ),
                menu_item("jump_to_comp_end", "Go to Comp End", Some("End"), has_comp),
                NativeMenuItem::separator(),
                prop_filter_sub,
                check_item(
                    "toggle_comp_shy_switch",
                    "Hide Shy Layers",
                    None,
                    has_comp,
                    self.hide_shy_layers,
                ),
                menu_item(
                    "enable_motion_blur_all_layers",
                    "Enable Motion Blur for All",
                    None,
                    has_comp,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "add_timeline_marker",
                    "Add Composition Marker",
                    None,
                    has_comp,
                ),
                menu_item(
                    "generate_bpm_markers_120",
                    "Generate Beat Markers (120 BPM)",
                    None,
                    has_comp,
                ),
                menu_item(
                    "generate_bpm_markers_128",
                    "Generate Beat Markers (128 BPM)",
                    None,
                    has_comp,
                ),
                menu_item(
                    "sequence_layers_to_comp_markers",
                    "Sequence Layers to Beat Markers",
                    None,
                    has_layers,
                ),
                menu_item(
                    "clear_comp_markers",
                    "Clear Composition Markers",
                    None,
                    has_comp,
                ),
                menu_item(
                    "work_area_to_selected_layer",
                    "Set Work Area to Layer",
                    None,
                    has_layer,
                ),
                menu_item(
                    "fit_work_area_to_all_layers",
                    "Fit Work Area to All Layers",
                    None,
                    has_layers,
                ),
                menu_item("reset_work_area", "Reset Work Area", None, has_comp),
                menu_item(
                    "trim_comp_to_work_area",
                    "Trim Comp to Work Area",
                    None,
                    has_comp,
                ),
                menu_item(
                    "extract_work_area_to_new_comp",
                    "Work Area to New Comp",
                    None,
                    has_comp,
                ),
                menu_item("lift_work_area", "Lift Work Area", None, has_comp),
                menu_item("extract_work_area", "Extract Work Area", None, has_comp),
                menu_item("timeline_zoom_fit", "Zoom Timeline to Fit", None, has_comp),
            ],
        );

        let tools_sub = NativeMenuItem::submenu(
            "Tools",
            vec![
                check_item(
                    "tool_select",
                    "Selection",
                    None,
                    in_editor,
                    self.selected_tool == "Selection",
                ),
                check_item(
                    "tool_hand",
                    "Hand",
                    None,
                    in_editor,
                    self.selected_tool == "Hand",
                ),
                check_item(
                    "tool_zoom",
                    "Zoom",
                    None,
                    in_editor,
                    self.selected_tool == "Zoom",
                ),
                check_item(
                    "tool_text",
                    "Type",
                    None,
                    in_editor,
                    self.selected_tool == "Text",
                ),
                check_item(
                    "tool_shape",
                    "Shape",
                    None,
                    in_editor,
                    self.selected_tool == "Shape",
                ),
                check_item(
                    "tool_pen",
                    "Pen",
                    None,
                    in_editor,
                    self.selected_tool == "Pen",
                ),
                check_item(
                    "tool_roto",
                    "Roto Brush",
                    None,
                    in_editor,
                    self.selected_tool == "RotoBrush",
                ),
                check_item(
                    "tool_puppet",
                    "Puppet Pin",
                    None,
                    in_editor,
                    self.selected_tool == "Puppet",
                ),
            ],
        );

        let view_menu = NativeMenu::new(
            "View",
            vec![
                tools_sub,
                NativeMenuItem::separator(),
                check_item(
                    "toggle_grid",
                    "Show Grid",
                    None,
                    in_editor,
                    self.grid_visible,
                ),
                check_item(
                    "toggle_safe_area",
                    "Show Safe Areas",
                    None,
                    in_editor,
                    self.safe_area_visible,
                ),
                check_item(
                    "toggle_thirds_guide",
                    "Show Rule of Thirds (3×3)",
                    None,
                    in_editor,
                    self.thirds_guide_visible,
                ),
                check_item(
                    "toggle_checkerboard",
                    "Transparency Grid",
                    None,
                    in_editor,
                    self.checkerboard_visible,
                ),
                check_item(
                    "toggle_clean_feed",
                    "Clean Feed",
                    None,
                    in_editor,
                    self.clean_feed_enabled,
                ),
                check_item(
                    "toggle_auto_keyframe",
                    "Auto-Keyframe",
                    None,
                    in_editor,
                    self.auto_keyframe_enabled,
                ),
                check_item(
                    "toggle_viewport_split_wipe",
                    "Split-Screen Wipe",
                    None,
                    in_editor,
                    self.viewport_split_wipe_enabled,
                ),
                NativeMenuItem::separator(),
                NativeMenuItem::submenu(
                    "Workspace",
                    vec![
                        menu_item("workspace_default", "Default", Some("Alt+1"), in_editor),
                        menu_item("workspace_timeline", "Timeline", Some("Alt+2"), in_editor),
                        menu_item("workspace_graph", "Graph Editor", Some("Alt+3"), in_editor),
                        menu_item("workspace_effects", "Effects", Some("Alt+4"), in_editor),
                        menu_item("workspace_color", "Color", Some("Alt+5"), in_editor),
                        menu_item("workspace_audio", "Audio", Some("Alt+6"), in_editor),
                        menu_item("workspace_dock", "Free DockSpace", Some("Alt+7"), in_editor),
                    ],
                ),
                menu_item(
                    "purge_ram_cache",
                    "Purge RAM & Frame Cache",
                    None,
                    in_editor,
                ),
                menu_item(
                    "toggle_command_palette",
                    "Command Palette...",
                    Some("CmdOrCtrl+K"),
                    true,
                ),
                menu_item("go_home", "Home", None, true),
                menu_item("go_projects", "Projects", None, true),
                menu_item("reload_ame_ui", "Reload UI", Some("F5"), true),
            ],
        );
        vec![animation_menu, timeline_menu, view_menu]
    }

    /// Dispatch a native OS menu bar item click (#108).
    pub(crate) fn handle_native_menu_action(&mut self, id: &str) {
        ame_ui::app::App::on_native_menu_action(&mut self.ui, id);
        match id {
            "menu_select_all_layers" => self.select_all_layers(),
            "menu_copy_selected_layer" => {
                let _ = self.copy_selected_layer();
            }
            "menu_paste_copied_layer" => {
                let _ = self.paste_copied_layer();
            }
            _ => {
                let _ = self.handle_action(HostAction {
                    name: id.to_owned(),
                    value: None,
                    target: None,
                });
            }
        }
    }
}
