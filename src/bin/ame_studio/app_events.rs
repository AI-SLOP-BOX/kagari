use super::*;

impl KagariStudio {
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
        if self.workspace_picker_open && is_escape {
            self.workspace_picker_open = false;
            self.sync_bindings_logged();
            return true;
        }
        if self.command_palette_open {
            if is_escape || (modifiers.is_primary() && key_str == "k") {
                self.command_palette_open = false;
                self.sync_bindings_logged();
                return true;
            }
            // Typing in the search overlay must not trigger editor tools.
            return false;
        }
        if self.layer_rename_open && matches!(key_str, "enter" | "return" | "named(enter)") {
            let _ = self.handle_action(HostAction {
                name: "layer_rename_confirm".to_owned(),
                value: None,
                target: None,
            });
            return true;
        }
        let can_edit = self.screen == Screen::Editor
            && !self.captures_keyboard_input()
            && !self.viewport_text_editing
            && !self.history_panel_open;
        let custom_action = if !self.captures_keyboard_input() && !self.viewport_text_editing {
            ame_studio_prefs_runtime::match_custom_shortcut_action(
                key,
                modifiers,
                &self.shortcut_preset,
                &self.custom_shortcuts,
                self.screen == Screen::Editor,
            )
        } else {
            self.handle_pro_editor_shortcut(key_str, modifiers)
        };
        let action = if let Some(custom_act) = custom_action {
            Some(custom_act)
        } else if !modifiers.alt && !modifiers.shift && is_escape {
            if self.tour_active {
                Some("tour_skip")
            } else if self.history_panel_open {
                Some("close_history_panel")
            } else if self.settings_open {
                Some("close_settings")
            } else if self.project_switch_confirm_open {
                Some("cancel_project_switch")
            } else if self.composition_remove_confirm_open {
                Some("composition_remove_cancel")
            } else if self.layer_remove_confirm_open {
                Some("cancel_remove_selected_layer")
            } else if self.layer_rename_open {
                Some("layer_rename_cancel")
            } else if self.exit_confirm_open {
                Some("cancel_exit_app")
            } else if self.screen == Screen::Projects {
                Some("project_clear_selection")
            } else if can_edit {
                if self.cancel_active_drag() {
                    return true;
                }
                self.clear_editor_selection();
                needs_redraw = true;
                None
            } else {
                None
            }
        } else if modifiers.is_primary() {
            if modifiers.shift && can_edit {
                let act = match key_str {
                    "arrowup" | "named(arrowup)" => Some("move_effect_up"),
                    "arrowdown" | "named(arrowdown)" => Some("move_effect_down"),
                    _ => None,
                };
                if let Some(name) = act {
                    let _ = self.handle_action(HostAction { name: name.to_owned(), value: None, target: None });
                    return true;
                }
            }
            match key_str {
                "a" if can_edit => {
                    self.select_all_layers();
                    needs_redraw = true;
                    None
                }
                "z" if modifiers.shift => Some("redo_project"),
                "f9" | "named(f9)" if modifiers.shift && can_edit => {
                    Some("set_selected_keyframes_ease_out")
                }
                "z" => Some("undo_project"),
                "y" => Some("redo_project"),
                "s" if self.screen == Screen::Editor => Some("save_project"),
                "d" if modifiers.shift && self.screen == Screen::Editor => {
                    Some("split_selected_layer_at_playhead")
                }
                "d" if self.screen == Screen::Editor => Some("duplicate_selected_layer"),
                "c" if modifiers.shift && can_edit => Some("precompose_selected_layers"),
                "c" if can_edit => {
                    self.copy_selected_layer();
                    needs_redraw = true;
                    None
                }
                "v" if can_edit => {
                    self.paste_copied_layer();
                    needs_redraw = true;
                    None
                }
                "[" if modifiers.shift && can_edit => Some("send_layer_to_back"),
                "]" if modifiers.shift && can_edit => Some("bring_layer_to_front"),
                "k" => Some("toggle_command_palette"),
                "n" => Some("new_project"),
                "m" if self.screen == Screen::Editor => Some("go_export"),
                "," => Some("go_settings"),
                "q" => Some("exit_app"),
                "arrowup" | "named(arrowup)" if can_edit => Some("select_previous_layer"),
                "arrowdown" | "named(arrowdown)" if can_edit => Some("select_next_layer"),
                _ => None,
            }
        } else if self.screen == Screen::Projects && !modifiers.alt && !modifiers.shift {
            match key_str {
                "enter" | "return" | "named(enter)" => Some("project_open_selected"),
                "delete" | "backspace" | "named(delete)" | "named(backspace)" => {
                    Some("project_remove_selected")
                }
                _ => None,
            }
        } else if self.screen == Screen::Editor && !modifiers.alt && !modifiers.shift {
            match key_str {
                "f2" | "named(f2)" => Some("deselect_all_layers"),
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
                        "i" => Some("jump_to_layer_in"),
                        "o" => Some("jump_to_layer_out"),
                        "\\" => Some("toggle_selected_layer_effects_enabled"),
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
                        "home" | "named(home)" => Some("jump_to_comp_start"),
                        "end" | "named(end)" => Some("jump_to_comp_end"),
                        "," | "arrowleft" | "named(arrowleft)" | "pageup" | "named(pageup)" => {
                            Some("step_frame_backward")
                        }
                        "." | "arrowright" | "named(arrowright)" | "pagedown"
                        | "named(pagedown)" => Some("step_frame_forward"),
                        _ => self.handle_pro_editor_shortcut(key_str, modifiers),
                    }
                }
                _ => None,
            }
        } else if self.screen == Screen::Editor
            && modifiers.alt
            && !modifiers.shift
            && !modifiers.is_primary()
            && !self.captures_keyboard_input()
            && !self.viewport_text_editing
        {
            match key_str {
                "arrowleft" | "named(arrowleft)" => Some("graph_nudge_keyframe_left"),
                "arrowright" | "named(arrowright)" => Some("graph_nudge_keyframe_right"),
                "[" => Some("slide_layer_in_to_playhead"),
                "]" => Some("slide_layer_out_to_playhead"),
                "pageup" | "named(pageup)" => Some("nudge_layer_left"),
                "pagedown" | "named(pagedown)" => Some("nudge_layer_right"),
                _ => self.handle_pro_editor_shortcut(key_str, modifiers),
            }
        } else {
            self.handle_pro_editor_shortcut(key_str, modifiers)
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

    pub(super) fn drain_pending_ui_actions(&mut self) -> bool {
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
