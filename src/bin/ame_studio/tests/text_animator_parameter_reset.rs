use super::*;

fn setup_text_animator(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    invoke(app, "add_text_layer", None);
    invoke(app, "toggle_text_animator", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn animator_value(app: &KagariStudio, field: &str) -> Option<f32> {
    let layer_id = app.selected_layer_id.as_deref()?;
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == layer_id)
        .and_then(|l| l.text_animator.as_ref())
        .and_then(|animator| crate::ame_studio_text_ops::text_animator_parameter_value(animator, field))
}

#[test]
fn text_animator_parameter_reset_restores_default_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_text_animator(&mut app);
    let default = crate::ame_studio_text_ops::text_animator_parameter_default("position_offset.y")
        .expect("default");
    let before_action = app.history.undo_action_name().map(str::to_owned);
    assert_eq!(animator_value(&app, "position_offset.y"), Some(default));

    app.update_selected_text_animator_parameter("position_offset.y", "123.45");
    assert_eq!(animator_value(&app, "position_offset.y"), Some(123.45));
    assert!(app.handle_text_shape_action(
        "text_animator_parameter_reset",
        Some(ActionValue::Text("position_offset.y".to_owned())),
        Some("position_offset.y".to_owned()),
    ));
    assert_eq!(animator_value(&app, "position_offset.y"), Some(default));
    assert_eq!(app.history.undo_action_name(), Some("テキストアニメーターをリセット"));
    assert_eq!(app.asset_status, "テキストアニメーターのパラメータをリセットしました");

    app.undo_project();
    assert_eq!(animator_value(&app, "position_offset.y"), Some(123.45));
    assert_eq!(before_action.as_deref(), Some("テキストアニメーターを切り替え"));
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        Some("テキストアニメーターを変更".to_owned())
    );
    drop(guard);
}

#[test]
fn text_animator_parameter_reset_noop_on_default_locked_and_unknown() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    setup_text_animator(&mut app);
    let default = crate::ame_studio_text_ops::text_animator_parameter_default("opacity").unwrap();
    assert!(!app.reset_selected_text_animator_parameter("opacity"));
    assert_eq!(animator_value(&app, "opacity"), Some(default));
    assert!(!app.reset_selected_text_animator_parameter("does_not_exist"));

    app.update_selected_text_animator_parameter("opacity", "-40.0");
    let layer_id = app.selected_layer_id.clone().unwrap();
    app.project_model.active_composition_mut().layers.iter_mut()
        .find(|l| l.id == layer_id).unwrap().locked = true;
    assert!(!app.reset_selected_text_animator_parameter("opacity"));
    assert_eq!(animator_value(&app, "opacity"), Some(-40.0));

    app.project_model.active_composition_mut().layers.iter_mut()
        .find(|l| l.id == layer_id).unwrap().locked = false;
    assert!(app.reset_selected_text_animator_parameter("opacity"));
    assert_eq!(animator_value(&app, "opacity"), Some(default));
    assert_eq!(app.history.undo_action_name(), Some("Reset Text Animator Parameter"));
    assert_eq!(app.asset_status, "Reset text animator parameter to default");
    drop(guard);
}

#[test]
fn text_animator_parameter_defaults_cover_all_ui_fields() {
    for field in [
        "selector.start",
        "selector.end",
        "selector.offset",
        "selector.ease_high",
        "selector.ease_low",
        "selector.char_start",
        "selector.char_end",
        "position_offset.x",
        "position_offset.y",
        "scale.x",
        "scale.y",
        "opacity",
        "tracking",
        "rotation",
        "blur_amount",
    ] {
        assert!(
            crate::ame_studio_text_ops::text_animator_parameter_default(field).is_some(),
            "missing default for {field}"
        );
    }
}
