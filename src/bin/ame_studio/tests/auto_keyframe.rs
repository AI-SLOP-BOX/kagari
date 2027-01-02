use super::*;

fn active_layer(app: &KagariStudio) -> &kagari_vfx::core::timeline::Layer {
    let id = app.selected_layer_id.as_deref().expect("selected layer");
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == id)
        .expect("active layer")
}

#[test]
fn toggle_auto_keyframe_updates_binding_and_coaches_in_both_locales() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    assert!(!app.auto_keyframe_enabled);
    assert_eq!(app.ui.state("auto_keyframe_enabled"), Some(&Value::Bool(false)));

    invoke(&mut app, "toggle_auto_keyframe", None);
    assert!(app.auto_keyframe_enabled);
    assert_eq!(app.ui.state("auto_keyframe_enabled"), Some(&Value::Bool(true)));
    assert_eq!(app.asset_status, "自動キーフレームを有効にしました");
    assert!(app
        .build_native_menus()
        .iter()
        .flat_map(|m| m.items.iter())
        .any(|i| i.id == "toggle_auto_keyframe" && i.checked == Some(true)));

    crate::ame_studio_rust_i18n::set_active_locale("en");
    invoke(&mut app, "toggle_auto_keyframe", None);
    assert!(!app.auto_keyframe_enabled);
    assert_eq!(app.ui.state("auto_keyframe_enabled"), Some(&Value::Bool(false)));
    assert_eq!(app.asset_status, "Auto-Keyframe disabled");
    crate::ame_studio_rust_i18n::set_active_locale("");
}

#[test]
fn auto_keyframe_records_only_edited_property_on_transform_field_change() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    assert!(active_layer(&app).transform.position.keyframes().is_none());

    // With auto-key off, a transform field edit stays a constant value.
    app.current_frame = 30;
    invoke(&mut app, "position_x_changed", Some(ActionValue::Number(400.0)));
    assert!(active_layer(&app).transform.position.keyframes().is_none());
    assert_eq!(active_layer(&app).transform.position.evaluate(30)[0], 400.0);

    invoke(&mut app, "toggle_auto_keyframe", None);
    app.current_frame = 45;
    invoke(&mut app, "position_y_changed", Some(ActionValue::Number(260.0)));
    let keys = active_layer(&app)
        .transform
        .position
        .keyframes()
        .expect("auto-key must animate position");
    assert_eq!(keys.len(), 2, "frame-0 hold key + frame-45 edit key");
    assert_eq!(keys[1].frame, 45);
    assert_eq!(keys[1].value[1], 260.0);
    assert!(active_layer(&app).transform.opacity.keyframes().is_none());
    assert!(active_layer(&app).transform.scale.keyframes().is_none());

    // Turning auto-key off again does not add new keys on other properties.
    invoke(&mut app, "toggle_auto_keyframe", None);
    app.current_frame = 60;
    invoke(&mut app, "opacity_changed", Some(ActionValue::Number(50.0)));
    assert!(active_layer(&app).transform.opacity.keyframes().is_none());
    assert_eq!(
        active_layer(&app)
            .transform
            .position
            .keyframes()
            .unwrap()
            .last()
            .unwrap()
            .frame,
        60,
        "animated position track still evaluates at the current frame"
    );
}

#[test]
fn auto_keyframe_records_3d_transform_change() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    app.project_model.active_composition_mut().layers[0].is_3d = true;
    app.current_frame = 24;
    invoke(&mut app, "toggle_auto_keyframe", None);

    invoke(&mut app, "position_3d_z_changed", Some(ActionValue::Number(120.0)));
    let keys = active_layer(&app)
        .transform_3d
        .position
        .keyframes()
        .expect("auto-key must animate 3d position");
    assert_eq!(keys.last().unwrap().frame, 24);
    assert_eq!(keys.last().unwrap().value[2], 120.0);
}

#[test]
fn auto_keyframe_records_viewport_layer_drag() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::app::Viewport;
            use ame_ui::testing::UiTestHarness;

            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "toggle_auto_keyframe", None);
            app.current_frame = 18;
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(app, Viewport { width: 1440, height: 900 })
                .expect("UiTestHarness");
            let _ = harness.capture_snapshot().expect("initial snapshot");
            let (left, top, scale_x, scale_y) = harness
                .app()
                .viewport_mapping
                .expect("viewport mapping populated after initial draw");
            let comp = harness.app().project_model.active_composition();
            let start_x = left + f64::from(comp.width) * 0.5 * scale_x + 40.0;
            let start_y = top + f64::from(comp.height) * 0.5 * scale_y + 40.0;
            let consumed = harness
                .canvas_drag(
                    "kagari.viewport",
                    (start_x, start_y),
                    (start_x + 80.0, start_y + 40.0),
                    10,
                )
                .expect("viewport drag");
            assert!(consumed, "viewport layer drag must be consumed");
            let keys = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .keyframes()
                .expect("drag with auto-key must animate position");
            assert!(keys.iter().any(|k| k.frame == 18), "key at drag frame");
        })
        .expect("harness thread")
        .join()
        .expect("harness thread join");
}

#[test]
fn auto_keyframe_coaches_property_and_frame_and_names_history_in_both_locales() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "toggle_auto_keyframe", None);
    app.current_frame = 45;

    invoke(&mut app, "position_x_changed", Some(ActionValue::Number(400.0)));
    assert_eq!(app.asset_status, "自動キーフレームを記録: 位置 (F45)");
    assert_eq!(app.history.current_action_name(), "自動キーフレーム: 位置");
    assert!(app
        .build_native_menus()
        .iter()
        .flat_map(|m| m.items.iter())
        .any(|i| i.id == "undo_project" && i.label.contains("自動キーフレーム: 位置")));

    crate::ame_studio_rust_i18n::set_active_locale("en");
    invoke(&mut app, "rotation_changed", Some(ActionValue::Number(30.0)));
    assert_eq!(app.asset_status, "Auto-key recorded: Rotation (F45)");
    assert_eq!(app.history.current_action_name(), "Auto-Keyframe: Rotation");
    assert!(app
        .build_native_menus()
        .iter()
        .flat_map(|m| m.items.iter())
        .any(|i| i.id == "undo_project" && i.label.contains("Auto-Keyframe: Rotation")));
    crate::ame_studio_rust_i18n::set_active_locale("");
}

#[test]
fn auto_keyframe_field_scrub_commit_uses_keyed_property_action_name() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "toggle_auto_keyframe", None);
    app.current_frame = 60;
    app.primary_pointer_down = true;

    invoke(&mut app, "opacity_changed", Some(ActionValue::Number(55.0)));
    app.settle_transform_scrub();
    assert_eq!(app.history.current_action_name(), "自動キーフレーム: 不透明度");
    assert_eq!(app.asset_status, "自動キーフレームを記録: 不透明度 (F60)");
    assert!(app.auto_key_last_property.is_none());
}
