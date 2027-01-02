use super::*;

#[test]
fn viewport_toggle_buttons_reflect_channel_exposure_and_wipe_state() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    app.sync_bindings_logged();
    assert_eq!(app.ui.binding("viewport_channel_mode"), Some(&Value::String("RGBA".to_owned())));
    assert_eq!(app.ui.binding("viewport_exposure_label"), Some(&Value::String("0EV".to_owned())));
    assert_eq!(app.ui.binding("viewport_wipe_enabled"), Some(&Value::Bool(false)));

    invoke(&mut app, "viewport_cycle_channel", None);
    assert_eq!(app.viewport_channel_mode, "R");
    assert_eq!(app.ui.binding("viewport_channel_mode"), Some(&Value::String("R".to_owned())));
    assert_eq!(app.ui.binding("viewport_exposure_label"), Some(&Value::String("0EV".to_owned())));

    invoke(&mut app, "viewport_cycle_exposure", None);
    assert_eq!(app.viewport_exposure_ev, 1.0);
    assert_eq!(app.ui.binding("viewport_exposure_label"), Some(&Value::String("+1EV".to_owned())));

    invoke(&mut app, "viewport_toggle_wipe", None);
    assert!(app.viewport_wipe_enabled);
    assert_eq!(app.ui.binding("viewport_wipe_enabled"), Some(&Value::Bool(true)));

    // Cycle through the full exposure ring and confirm the label always matches.
    for expected in ["+2EV", "-1EV", "-2EV", "0EV"] {
        invoke(&mut app, "viewport_cycle_exposure", None);
        assert_eq!(app.ui.binding("viewport_exposure_label"), Some(&Value::String(expected.to_owned())));
    }
    // Cycle through the full channel ring and confirm the label always matches.
    for expected in ["G", "B", "A", "Luma", "Zebra", "RGBA"] {
        invoke(&mut app, "viewport_cycle_channel", None);
        assert_eq!(app.ui.binding("viewport_channel_mode"), Some(&Value::String(expected.to_owned())));
    }
    invoke(&mut app, "viewport_toggle_wipe", None);
    assert_eq!(app.ui.binding("viewport_wipe_enabled"), Some(&Value::Bool(false)));
}

#[test]
fn dock_tab_active_bindings_follow_panel_selection() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    app.sync_bindings_logged();
    assert_eq!(app.ui.binding("dock_left_is_project"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("dock_right_is_properties"), Some(&Value::Bool(true)));

    invoke(&mut app, "dock_left_assets", None);
    assert_eq!(app.ui.binding("dock_left_is_assets"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("dock_left_is_project"), Some(&Value::Bool(false)));

    invoke(&mut app, "dock_right_effects", None);
    assert_eq!(app.ui.binding("dock_right_is_effects"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("dock_right_is_properties"), Some(&Value::Bool(false)));

    invoke(&mut app, "dock_left_scene", None);
    invoke(&mut app, "dock_right_color", None);
    assert_eq!(app.ui.binding("dock_left_is_scene"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("dock_right_is_color"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("dock_right_is_effects"), Some(&Value::Bool(false)));
}
