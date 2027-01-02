use super::*;

fn invoke(app: &mut KagariStudio, name: &str, value: Option<ActionValue>) {
    app.handle_action(HostAction {
        name: name.to_owned(),
        value,
        target: None,
    })
    .unwrap();
}

#[test]
fn shortcut_search_filters_by_command_and_clear_restores_list() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "go_settings", None);
            invoke(&mut app, "settings_shortcuts_select", None);
            invoke(
                &mut app,
                "setting_shortcut_filter_changed",
                Some(ActionValue::Text("all".to_owned())),
            );

            let Some(Value::List(all_items)) = app.ui.state("shortcut_items") else {
                panic!("shortcut_items binding must be a List");
            };
            let expected_shortcuts = crate::SHORTCUT_DEFS.len();
            assert_eq!(all_items.len(), expected_shortcuts);

            invoke(
                &mut app,
                "setting_shortcut_search_changed",
                Some(ActionValue::Text(
                    "graph_nudge_keyframe_left_10f".to_owned(),
                )),
            );
            let Some(Value::List(matches)) = app.ui.state("shortcut_items") else {
                panic!("shortcut_items binding must remain a List");
            };
            assert_eq!(matches.len(), 1);
            let Value::Record(fields) = &matches[0] else {
                panic!("shortcut list item must be a Record");
            };
            assert_eq!(
                fields.get("id"),
                Some(&Value::String("graph_nudge_keyframe_left_10f".to_owned()))
            );

            invoke(&mut app, "setting_shortcut_search_clear", None);
            let Some(Value::List(restored)) = app.ui.state("shortcut_items") else {
                panic!("shortcut_items binding must remain a List");
            };
            assert_eq!(restored.len(), expected_shortcuts);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn editor_tool_and_navigation_shortcuts_are_discoverable_and_rebindable() {
    use crate::ame_studio_prefs_runtime::{
        action_has_custom_override, match_custom_shortcut_action, resolve_shortcut_keys,
    };
    use ame_ui::event::KeyModifiers;
    use std::collections::HashMap;

    let cases: &[(&str, &str, &str, bool, &str)] = &[
        ("toggle_command_palette", "Ctrl+K", "k", false, "Open Command Palette"),
        ("precompose_selected_layers", "Ctrl+Shift+C", "c", true, "Pre-compose Selected Layers"),
        ("send_layer_to_back", "Ctrl+Shift+[", "[", true, "Send Layer to Back"),
        ("bring_layer_to_front", "Ctrl+Shift+]", "]", true, "Bring Layer to Front"),
        ("select_previous_layer", "Ctrl+ArrowUp", "ArrowUp", true, "Select Previous Layer"),
        ("select_next_layer", "Ctrl+ArrowDown", "ArrowDown", true, "Select Next Layer"),
        ("deselect_all_layers", "F2", "F2", true, "Deselect All Layers"),
        ("add_timeline_marker", "M", "m", true, "Add Timeline Marker"),
        ("jump_to_comp_start", "Home", "Home", true, "Go to Comp Start"),
        ("jump_to_comp_end", "End", "End", true, "Go to Comp End"),
        ("step_frame_backward", "ArrowLeft", "ArrowLeft", true, "Step Frame Backward"),
        ("step_frame_forward", "ArrowRight", "ArrowRight", true, "Step Frame Forward"),
        ("slide_layer_in_to_playhead", "Alt+[", "[", true, "Slide Layer In to Playhead"),
        ("slide_layer_out_to_playhead", "Alt+]", "]", true, "Slide Layer Out to Playhead"),
        ("tool_select", "V", "v", true, "Selection Tool"),
        ("tool_hand", "H", "h", true, "Hand Tool"),
        ("tool_zoom", "Z", "z", true, "Zoom Tool"),
        ("tool_text", "T", "t", true, "Text Tool"),
        ("tool_shape", "Q", "q", true, "Shape Tool"),
        ("tool_pen", "G", "g", true, "Pen Tool"),
        ("tool_roto", "R", "r", true, "Roto Scope Tool"),
        ("tool_puppet", "P", "p", true, "Puppet Tool"),
    ];
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("en");
    let custom = HashMap::new();
    for (action, spec, key, editor_only, english_label) in cases {
        let def = crate::SHORTCUT_DEFS
            .iter()
            .find(|d| d.id == *action)
            .unwrap_or_else(|| panic!("missing ShortcutDef: {action}"));
        assert_eq!(def.action, *action);
        assert_eq!(*editor_only, def.editor_only, "editor_only mismatch: {action}");
        assert_eq!(resolve_shortcut_keys(def, "default", &custom), *spec);
        assert_eq!(
            crate::ame_studio_rust_i18n::tr(def.label),
            *english_label,
            "missing English gloss: {}",
            def.label
        );
        assert!(
            !action_has_custom_override(action, "after_effects", &custom),
            "AE preset must not suppress hardcoded handler: {action}"
        );
        let mods = KeyModifiers {
            control: spec.starts_with("Ctrl+"),
            shift: spec.contains("Shift+"),
            alt: spec.contains("Alt+"),
            ..KeyModifiers::default()
        };
        assert_eq!(
            match_custom_shortcut_action(key, mods, "after_effects", &custom, true),
            Some(*action),
            "matcher mismatch for {action} ({spec})"
        );
    }
    let custom = HashMap::from([("tool_select".to_owned(), "F6".to_owned())]);
    assert_eq!(
        match_custom_shortcut_action("F6", KeyModifiers::default(), "custom", &custom, true),
        Some("tool_select")
    );
    assert!(action_has_custom_override("tool_select", "custom", &custom));
    crate::ame_studio_rust_i18n::set_active_locale("");
    drop(guard);
}
