#![allow(dead_code)]

use ame_ui::app::{NativeMenu, NativeMenuItem};

use super::*;

fn menu_item(id: &str, label: &str, shortcut: Option<&str>, enabled: bool) -> NativeMenuItem {
    let mut item = NativeMenuItem::new(id, label).enabled(enabled);
    if let Some(pattern) = shortcut {
        if let Ok(with_shortcut) = item.clone().shortcut(pattern) {
            item = with_shortcut;
        }
    }
    item
}

fn check_item(
    id: &str,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
    checked: bool,
) -> NativeMenuItem {
    menu_item(id, label, shortcut, enabled).checked(checked)
}

impl KagariStudio {
    /// Build dynamic After Effects-style native menus reflecting current editor state (#108).
    pub(crate) fn build_native_menus(&self) -> Vec<NativeMenu> {
        let in_editor = self.screen == Screen::Editor;
        let comp = self.project_model.active_composition();
        let selected_layer = self
            .selected_layer_id
            .as_ref()
            .and_then(|id| comp.layers.iter().find(|l| &l.id == id));
        let has_layer = in_editor && selected_layer.is_some();
        let has_comp = in_editor;
        let has_layers = in_editor && !comp.layers.is_empty();
        let has_clipboard = in_editor && self.copied_layer.is_some();
        let has_attr_clipboard = in_editor && self.layer_attribute_clipboard.is_some();

        let (is_3d, is_adj, is_guide, is_mb, is_fb, is_fx, is_shy, is_locked) =
            if let Some(layer) = selected_layer {
                (
                    layer.is_3d,
                    layer.is_adjustment_layer,
                    layer.is_guide_layer,
                    layer.motion_blur,
                    layer.frame_blending,
                    layer.effects_enabled,
                    layer.is_shy,
                    layer.locked,
                )
            } else {
                (false, false, false, false, false, true, false, false)
            };

        let file_menu = NativeMenu::new(
            "File",
            vec![
                menu_item("new_project", "New Project...", Some("Primary+N"), true),
                menu_item("tour_start", "First VFX Tour", None, true),
                menu_item("open_project", "Open Project...", None, true),
                menu_item("save_project", "Save Project", Some("Primary+S"), in_editor),
                menu_item(
                    "duplicate_active_composition",
                    "Duplicate Composition",
                    None,
                    in_editor,
                ),
                NativeMenuItem::submenu(
                    "Shot Presets",
                    vec![
                        menu_item("load_demo_vfx_scene", "VFX Showcase", None, true),
                        menu_item("shot_preset_neon", "Neon Tokyo", None, true),
                        menu_item("shot_preset_embers", "Golden Embers", None, true),
                        menu_item("shot_preset_noir", "Steel Noir", None, true),
                    ],
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "go_export",
                    "Add to Render Queue...",
                    Some("Primary+M"),
                    in_editor,
                ),
                NativeMenuItem::separator(),
                menu_item("go_settings", "Preferences...", Some("Primary+,"), true),
                menu_item("exit_app", "Quit Kagari Studio", Some("Primary+Q"), true),
            ],
        );

        // Name the Undo/Redo entries after the pending edit (Photoshop / AE style)
        // so destructive actions can be reversed with confidence.
        let named_undo = self
            .history
            .undo_action_name()
            .filter(|name| *name != "編集" && *name != "Edit Project");
        let named_redo = self
            .history
            .redo_action_name()
            .filter(|name| *name != "編集" && *name != "Edit Project");
        let en = crate::ame_studio_rust_i18n::active_locale_is_en();
        let undo_label = match named_undo {
            Some(name) if en => format!("Undo {name}"),
            Some(name) => format!("元に戻す: {name}"),
            None => "Undo".to_owned(),
        };
        let redo_label = match named_redo {
            Some(name) if en => format!("Redo {name}"),
            Some(name) => format!("やり直す: {name}"),
            None => "Redo".to_owned(),
        };

        let edit_menu = NativeMenu::new(
            "Edit",
            vec![
                menu_item("undo_project", &undo_label, Some("Primary+Z"), in_editor),
                menu_item(
                    "redo_project",
                    &redo_label,
                    Some("Primary+Shift+Z"),
                    in_editor,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "menu_copy_selected_layer",
                    "Copy Layer",
                    Some("Primary+C"),
                    has_layer,
                ),
                menu_item(
                    "menu_paste_copied_layer",
                    "Paste Layer",
                    Some("Primary+V"),
                    has_clipboard,
                ),
                menu_item(
                    "duplicate_selected_layer",
                    "Duplicate Layer",
                    Some("Primary+D"),
                    has_layer,
                ),
                menu_item(
                    "duplicate_layer_hierarchy",
                    "Duplicate Layer with Children",
                    None,
                    has_layer,
                ),
                menu_item(
                    "split_selected_layer_at_playhead",
                    "Split Layer",
                    Some("Primary+Shift+D"),
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "menu_select_all_layers",
                    "Select All",
                    Some("Primary+A"),
                    has_layers,
                ),
                menu_item(
                    "deselect_all_layers",
                    "Deselect All",
                    Some("F2"),
                    has_layers,
                ),
                menu_item(
                    "invert_layer_selection",
                    "Invert Selection",
                    None,
                    has_layers,
                ),
                menu_item(
                    "select_layers_with_expressions",
                    "Select Layers with Expressions",
                    None,
                    has_layers,
                ),
                NativeMenuItem::separator(),
                menu_item("copy_layer_transform", "Copy Transform", None, has_layer),
                menu_item(
                    "paste_layer_transform",
                    "Paste Transform",
                    None,
                    has_layer && has_attr_clipboard,
                ),
                menu_item(
                    "copy_selected_layer_effects",
                    "Copy Effects",
                    None,
                    has_layer,
                ),
                menu_item(
                    "paste_selected_layer_effects",
                    "Paste Effects",
                    None,
                    has_layer,
                ),
            ],
        );

        let switches_sub = NativeMenuItem::submenu(
            "Switches",
            vec![
                check_item(
                    "toggle_selected_layer_3d",
                    "3D Layer",
                    None,
                    has_layer,
                    is_3d,
                ),
                check_item(
                    "toggle_selected_layer_adjustment",
                    "Adjustment Layer",
                    None,
                    has_layer,
                    is_adj,
                ),
                check_item(
                    "toggle_selected_layer_guide",
                    "Guide Layer",
                    None,
                    has_layer,
                    is_guide,
                ),
                check_item(
                    "toggle_selected_layer_motion_blur",
                    "Motion Blur",
                    None,
                    has_layer,
                    is_mb,
                ),
                check_item(
                    "toggle_selected_layer_frame_blending",
                    "Frame Blending",
                    None,
                    has_layer,
                    is_fb,
                ),
                check_item(
                    "toggle_selected_layer_effects_enabled",
                    "Effects Switch",
                    None,
                    has_layer,
                    is_fx,
                ),
                check_item("toggle_selected_layer_shy", "Shy", None, has_layer, is_shy),
                check_item(
                    "toggle_selected_layer_locked",
                    "Lock",
                    None,
                    has_layer,
                    is_locked,
                ),
            ],
        );

        let transform_sub = NativeMenuItem::submenu(
            "Transform",
            vec![
                menu_item("reset_layer_transform", "Reset Transform", None, has_layer),
                menu_item(
                    "reset_selected_layer_anchor",
                    "Reset Anchor Point",
                    None,
                    has_layer,
                ),
                menu_item(
                    "reset_selected_layer_position",
                    "Reset Position",
                    None,
                    has_layer,
                ),
                menu_item(
                    "center_anchor_point",
                    "Center Anchor Point in Layer",
                    None,
                    has_layer,
                ),
                menu_item("center_layer_in_comp", "Center in View", None, has_layer),
                menu_item(
                    "center_anchor_and_comp",
                    "Center Anchor & Comp Position",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item("fit_to_comp", "Fit to Comp", None, has_layer),
                menu_item("fit_to_comp_width", "Fit to Comp Width", None, has_layer),
                menu_item("fit_to_comp_height", "Fit to Comp Height", None, has_layer),
                menu_item("flip_layer_horizontal", "Flip Horizontal", None, has_layer),
                menu_item("flip_layer_vertical", "Flip Vertical", None, has_layer),
            ],
        );

        let time_sub = NativeMenuItem::submenu(
            "Time",
            vec![
                menu_item("freeze_frame_at_playhead", "Freeze Frame", None, has_layer),
                menu_item(
                    "time_reverse_selected_layer",
                    "Time-Reverse Layer",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "layer_in_to_playhead",
                    "Trim In Point to Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "layer_out_to_playhead",
                    "Trim Out Point to Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "extend_selected_layer_to_comp",
                    "Extend Out Point to Comp",
                    None,
                    has_layer,
                ),
                menu_item(
                    "snap_selected_layer_to_nearest_marker",
                    "Snap In Point to Nearest Marker",
                    None,
                    has_layer,
                ),
                menu_item(
                    "reset_selected_layer_timing",
                    "Reset Timing",
                    None,
                    has_layer,
                ),
            ],
        );

        let mask_sub = NativeMenuItem::submenu(
            "Mask",
            vec![
                menu_item(
                    "invert_selected_layer_masks",
                    "Invert Masks",
                    None,
                    has_layer,
                ),
                menu_item(
                    "clear_selected_layer_masks",
                    "Remove All Masks",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item("set_selected_layer_masks_add", "Mode: Add", None, has_layer),
                menu_item(
                    "set_selected_layer_masks_subtract",
                    "Mode: Subtract",
                    None,
                    has_layer,
                ),
                menu_item(
                    "set_selected_layer_masks_intersect",
                    "Mode: Intersect",
                    None,
                    has_layer,
                ),
            ],
        );

        let new_layer_sub = NativeMenuItem::submenu(
            "New",
            vec![
                menu_item("add_text_layer", "Text", None, in_editor),
                menu_item(
                    "create_glow_title_preset",
                    "Neon Glow Title",
                    None,
                    in_editor,
                ),
                menu_item(
                    "create_lower_third_rig",
                    "Lower Third Telop Rig",
                    None,
                    in_editor,
                ),
                menu_item("add_solid_layer", "Solid...", None, in_editor),
                menu_item("add_shape_layer", "Shape Layer", None, in_editor),
                menu_item("add_null_layer", "Null Object", None, in_editor),
                menu_item("add_adjustment_layer", "Adjustment Layer", None, in_editor),
                menu_item(
                    "create_cinematic_vignette_adjustment",
                    "Cinematic Vignette Adjustment",
                    None,
                    in_editor,
                ),
                NativeMenuItem::separator(),
                menu_item("add_scene_light", "Light...", None, in_editor),
                menu_item("add_scene_camera", "Camera...", None, in_editor),
                menu_item(
                    "create_3d_camera_rig",
                    "3D Camera + Null Rig",
                    None,
                    in_editor,
                ),
            ],
        );

        let align_sub = NativeMenuItem::submenu(
            "Align to Comp",
            vec![
                menu_item("align_comp_left", "Align Left", None, has_layer),
                menu_item(
                    "align_comp_center_h",
                    "Center Horizontally",
                    None,
                    has_layer,
                ),
                menu_item("align_comp_right", "Align Right", None, has_layer),
                NativeMenuItem::separator(),
                menu_item("align_comp_top", "Align Top", None, has_layer),
                menu_item("align_comp_center_v", "Center Vertically", None, has_layer),
                menu_item("align_comp_bottom", "Align Bottom", None, has_layer),
            ],
        );

        let layer_menu = NativeMenu::new(
            "Layer",
            vec![
                new_layer_sub,
                NativeMenuItem::separator(),
                menu_item(
                    "parent_selected_to_new_null",
                    "Parent to New Null Object",
                    None,
                    has_layer,
                ),
                menu_item(
                    "precompose_selected_layers",
                    "Pre-compose...",
                    Some("Primary+Shift+C"),
                    has_layer,
                ),
                menu_item(
                    "unprecompose_selected_layer",
                    "Un-Precompose (Extract to Parent)",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                switches_sub,
                transform_sub,
                align_sub,
                time_sub,
                mask_sub,
                NativeMenuItem::separator(),
                menu_item(
                    "bring_layer_to_front",
                    "Bring Layer to Front",
                    None,
                    has_layer,
                ),
                menu_item(
                    "move_selected_layer_forward",
                    "Bring Layer Forward",
                    None,
                    has_layer,
                ),
                menu_item(
                    "move_selected_layer_backward",
                    "Send Layer Backward",
                    None,
                    has_layer,
                ),
                menu_item("send_layer_to_back", "Send Layer to Back", None, has_layer),
                menu_item(
                    "reverse_layer_order",
                    "Reverse Layer Order",
                    None,
                    has_layers,
                ),
                menu_item("sequence_layers", "Sequence Layers...", None, has_layers),
                menu_item(
                    "sequence_layers_crossfade_15f",
                    "Sequence Layers (15F Crossfade)",
                    None,
                    has_layers,
                ),
                menu_item(
                    "sequence_layers_crossfade_30f",
                    "Sequence Layers (30F Crossfade)",
                    None,
                    has_layers,
                ),
                menu_item(
                    "stagger_layers_fade_5f",
                    "Stagger + Fade In (5F / 12F)",
                    None,
                    has_layers,
                ),
                menu_item(
                    "align_layers_to_playhead",
                    "Align Layers to Playhead",
                    None,
                    has_layers,
                ),
                menu_item(
                    "distribute_layers_evenly",
                    "Distribute Layers Evenly",
                    None,
                    has_layers,
                ),
                menu_item(
                    "apply_3d_z_stagger_150",
                    "3D Z-Depth Parallax Stagger (-150px)",
                    None,
                    has_layers,
                ),
                menu_item(
                    "apply_soft_bloom_effect_stack",
                    "Add Soft Bloom Stack (Blur + Glow)",
                    None,
                    has_layer,
                ),
            ],
        );

        let interp_sub = NativeMenuItem::submenu(
            "Keyframe Interpolation",
            vec![
                menu_item("ease_selected_layer", "Easy Ease", Some("F9"), has_layer),
                menu_item(
                    "set_selected_keyframes_hold",
                    "Toggle Hold Keyframe",
                    None,
                    has_layer,
                ),
                menu_item("set_selected_keyframes_linear", "Linear", None, has_layer),
                menu_item(
                    "set_selected_keyframes_bezier",
                    "Auto Bezier",
                    None,
                    has_layer,
                ),
                menu_item(
                    "set_selected_keyframes_ease_in",
                    "Easy Ease In",
                    Some("Shift+F9"),
                    has_layer,
                ),
                menu_item(
                    "set_selected_keyframes_ease_out",
                    "Easy Ease Out",
                    Some("Ctrl+Shift+F9"),
                    has_layer,
                ),
            ],
        );

        let expr_sub = NativeMenuItem::submenu(
            "Expressions",
            vec![
                menu_item(
                    "apply_expression_loop_out",
                    "Apply loopOut(\"cycle\")",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_expression_ping_pong",
                    "Apply loopOut(\"pingpong\")",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_expression_wiggle",
                    "Apply wiggle(2, 20)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_expression_time_driver",
                    "Apply time * 45",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "bake_expression_to_keyframes",
                    "Convert Expression to Keyframes",
                    None,
                    has_layer,
                ),
                menu_item(
                    "clear_selected_layer_expressions",
                    "Remove Expressions",
                    None,
                    has_layer,
                ),
            ],
        );

        let velocity_sub = NativeMenuItem::submenu(
            "Keyframe Velocity (Influence)",
            vec![
                menu_item(
                    "keyframe_influence_33",
                    "Standard Ease (33%)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "keyframe_influence_65",
                    "Smooth Ease (65%)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "keyframe_influence_85",
                    "Snappy Ease (85%)",
                    None,
                    has_layer,
                ),
                menu_item("keyframe_influence_95", "Ultra Snap (95%)", None, has_layer),
            ],
        );

        let motion_presets_sub = NativeMenuItem::submenu(
            "Motion Presets",
            vec![
                menu_item(
                    "apply_overshoot_pop_scale",
                    "Overshoot Pop (Scale)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_kinetic_pop_in",
                    "Kinetic Pop In (Scale+Pos+Opacity)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_glitch_flicker_in",
                    "Glitch Flicker In (12F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_mask_wipe_reveal_20f",
                    "Mask Wipe Reveal (20F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_slow_push_in_scale",
                    "Slow Push-In (100% -> 108%)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_ken_burns_pan_and_zoom",
                    "Ken Burns Pan & Zoom (Full Span)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_beat_scale_pulse_6f",
                    "Beat Scale Pulse (6F, +18%)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_spin_in_16f",
                    "Spin In Reveal (16F, -90°)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "enable_typewriter_text_animator",
                    "Text Animator: Typewriter Reveal",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_slide_up_snap_in",
                    "Slide-Up Snap In (16F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_gravity_bounce_landing",
                    "Gravity Bounce Landing (30F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_impact_camera_shake",
                    "Impact Camera Shake (12F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_continuous_spin_rotation",
                    "Continuous Spin (360°/s + Loop)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_floating_bob_hover",
                    "Floating Bob Hover (Loop)",
                    None,
                    has_layer,
                ),
                NativeMenuItem::separator(),
                menu_item(
                    "shift_layer_keyframes_to_playhead",
                    "Shift Layer Keyframes to Playhead",
                    None,
                    has_layer,
                ),
                menu_item(
                    "rove_position_2d_across_time",
                    "Rove Position 2D Across Time",
                    None,
                    has_layer,
                ),
                menu_item(
                    "bake_exponential_scale_2d",
                    "Exponential Scale (2D)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "time_reverse_transform_keyframes",
                    "Time-Reverse Keyframes",
                    None,
                    has_layer,
                ),
                menu_item(
                    "bake_stepped_hold_2f",
                    "Posterize / Hold Step (2F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "bake_stepped_hold_3f",
                    "Posterize / Hold Step (3F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "fade_in_selected_layer_opacity",
                    "Fade In Opacity (15F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "fade_out_selected_layer_opacity",
                    "Fade Out Opacity (15F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "apply_auto_fade_in_out_15f",
                    "Auto Fade In & Out (15F)",
                    None,
                    has_layer,
                ),
                menu_item(
                    "loop_selected_layer_to_comp",
                    "Loop Layer Animation to Comp",
                    None,
                    has_layer,
                ),
            ],
        );

        let mut menus = vec![file_menu, edit_menu, layer_menu];
        menus.extend(self.build_secondary_native_menus(
            in_editor,
            has_layer,
            has_layers,
            has_comp,
            interp_sub,
            velocity_sub,
            motion_presets_sub,
            expr_sub,
        ));
        menus
    }
}

#[path = "app_menus_secondary.rs"]
mod app_menus_secondary;
