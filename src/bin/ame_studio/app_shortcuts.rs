use super::*;

impl KagariStudio {
    /// Handle AE-style timeline property & keyframe shortcuts in the Editor screen.
    pub(super) fn handle_pro_editor_shortcut(
        &self,
        key_str: &str,
        modifiers: ame_ui::event::KeyModifiers,
    ) -> Option<&'static str> {
        if self.screen != Screen::Editor
            || self.captures_keyboard_input()
            || self.viewport_text_editing
            || modifiers.is_primary()
        {
            return None;
        }
        if modifiers.shift {
            if let Some(action) = shifted_page_action(key_str, modifiers.alt) {
                return Some(action);
            }
        }
        if !modifiers.alt && !modifiers.shift {
            return match key_str {
                "a" if self.selected_layer_id.is_some() => Some("timeline_solo_prop_anchor"),
                "s" if self.selected_layer_id.is_some() => Some("timeline_solo_prop_scale"),
                "=" | "+" => Some("zoom_timeline_in"),
                "-" => Some("zoom_timeline_out"),
                _ => None,
            };
        }
        if modifiers.shift && !modifiers.alt {
            return match key_str {
                "p" => Some("timeline_solo_prop_position"),
                "a" => Some("timeline_solo_prop_anchor"),
                "s" => Some("timeline_solo_prop_scale"),
                "r" => Some("timeline_solo_prop_rotation"),
                "t" => Some("timeline_solo_prop_opacity"),
                "u" => Some("timeline_filter_animated"),
                "j" => Some("shuttle_j"),
                "k" => Some("shuttle_k"),
                "l" => Some("shuttle_l"),
                "q" => Some("ripple_trim_start"),
                "w" => Some("ripple_trim_end"),
                "b" => Some("jump_to_work_area_start"),
                "n" => Some("jump_to_work_area_end"),
                "m" => Some("jump_to_next_comp_marker"),
                "v" => Some("variation_cycle"),
                "g" => Some("look_cycle"),
                "e" => Some("auto_levels_current_frame"),
                "c" => Some("reference_compare"),
                "x" => Some("reference_clear"),
                "f" => Some("flip_compare"),
                "f9" | "named(f9)" => Some("set_selected_keyframes_ease_in"),
                _ => None,
            };
        }
        if modifiers.alt && modifiers.shift {
            return match key_str {
                "arrowleft" | "named(arrowleft)" => Some("nudge_selected_keyframes_left_1f"),
                "arrowright" | "named(arrowright)" => Some("nudge_selected_keyframes_right_1f"),
                "home" | "named(home)" => Some("center_anchor_point"),
                "c" => Some("copy_layer_attributes"),
                "g" => Some("match_reference_grade"),
                "v" => Some("paste_layer_attributes"),
                "m" => Some("jump_to_prev_comp_marker"),
                "delete" | "backspace" | "named(delete)" | "named(backspace)" => {
                    Some("ripple_delete_layer")
                }
                _ => None,
            };
        }
        if modifiers.alt && !modifiers.shift {
            return match key_str {
                "1" => Some("workspace_default"),
                "2" => Some("workspace_timeline"),
                "3" => Some("workspace_graph"),
                "4" => Some("workspace_effects"),
                "5" => Some("workspace_color"),
                "6" => Some("workspace_audio"),
                "7" => Some("workspace_dock"),
                _ => None,
            };
        }
        None
    }

    /// Handle key-repeat for smooth frame stepping, nudging, and timeline zooming (#117).
    pub(super) fn handle_shortcut_repeat_impl(
        &mut self,
        key: &str,
        modifiers: ame_ui::event::KeyModifiers,
    ) -> bool {
        if self.screen != Screen::Editor
            || self.captures_keyboard_input()
            || self.viewport_text_editing
            || modifiers.is_primary()
        {
            return false;
        }
        if let Some(action) = super::ame_studio_prefs_runtime::match_custom_shortcut_action(
            key,
            modifiers,
            &self.shortcut_preset,
            &self.custom_shortcuts,
            true,
        )
        .filter(|action| {
            matches!(
                *action,
                "step_frame_backward"
                    | "step_frame_forward"
                    | "step_ten_frames_backward"
                    | "step_ten_frames_forward"
                    | "zoom_timeline_in"
                    | "zoom_timeline_out"
                    | "graph_nudge_keyframe_left"
                    | "graph_nudge_keyframe_right"
                    | "graph_nudge_keyframe_left_10f"
                    | "graph_nudge_keyframe_right_10f"
                    | "nudge_layer_left"
                    | "nudge_layer_right"
                    | "nudge_selected_keyframes_left_1f"
                    | "nudge_selected_keyframes_right_1f"
            )
        }) {
            let _ = self.handle_action(HostAction {
                name: action.to_owned(),
                value: None,
                target: None,
            });
            return true;
        }
        let lower = key.to_ascii_lowercase();
        let key_str = lower.as_str();
        let action_name = if let Some(action) =
            shifted_page_action(key_str, modifiers.alt).filter(|_| modifiers.shift)
        {
            Some(action)
        } else if !modifiers.alt && !modifiers.shift {
            match key_str {
                "," | "arrowleft" | "named(arrowleft)" | "pageup" | "named(pageup)" => {
                    Some("step_frame_backward")
                }
                "." | "arrowright" | "named(arrowright)" | "pagedown" | "named(pagedown)" => {
                    Some("step_frame_forward")
                }
                "=" | "+" => Some("zoom_timeline_in"),
                "-" => Some("zoom_timeline_out"),
                _ => None,
            }
        } else if modifiers.alt && !modifiers.shift {
            match key_str {
                "arrowleft" | "named(arrowleft)" => Some("graph_nudge_keyframe_left"),
                "arrowright" | "named(arrowright)" => Some("graph_nudge_keyframe_right"),
                "pageup" | "named(pageup)" => Some("nudge_layer_left"),
                "pagedown" | "named(pagedown)" => Some("nudge_layer_right"),
                _ => None,
            }
        } else if modifiers.alt && modifiers.shift {
            match key_str {
                "arrowleft" | "named(arrowleft)" => Some("nudge_selected_keyframes_left_1f"),
                "arrowright" | "named(arrowright)" => Some("nudge_selected_keyframes_right_1f"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(name) = action_name {
            let _ = self.handle_action(HostAction {
                name: name.to_owned(),
                value: None,
                target: None,
            });
            return true;
        }
        false
    }
}

fn shifted_page_action(key: &str, alt: bool) -> Option<&'static str> {
    match (key, alt) {
        ("pageup" | "named(pageup)", false) => Some("step_ten_frames_backward"),
        ("pagedown" | "named(pagedown)", false) => Some("step_ten_frames_forward"),
        ("pageup" | "named(pageup)", true) => Some("graph_nudge_keyframe_left_10f"),
        ("pagedown" | "named(pagedown)", true) => Some("graph_nudge_keyframe_right_10f"),
        _ => None,
    }
}
