use super::*;

fn drag_color_picker(app: &mut KagariStudio, action: &str, colors: &[&str]) {
    app.primary_pointer_down = true;
    for color in colors {
        app.handle_action(HostAction {
            name: action.to_owned(),
            value: Some(ActionValue::Text((*color).to_owned())),
            target: None,
        })
        .expect("color picker action");
    }
    app.primary_pointer_down = false;
    app.settle_param_slider_edit();
}

fn binding_string(app: &KagariStudio, key: &str) -> String {
    match App::state_json(app, key) {
        Some(serde_json::Value::String(value)) => value,
        other => panic!("expected string binding {key}, got {other:?}"),
    }
}

#[test]
fn effect_color_picker_drag_is_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_color_tint", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    let before_color = binding_string(&app, "selected_effect_color");
    let before_action = app.history.undo_action_name().map(str::to_owned);

    drag_color_picker(
        &mut app,
        "effect_color_changed",
        &["#ff0000", "#ff8800", "#ffff00", "#00FF00"],
    );
    assert_eq!(binding_string(&app, "selected_effect_color"), "#00FF00");
    assert_eq!(app.history.undo_action_name(), Some("FX カラー"));

    app.undo_project();
    assert_eq!(binding_string(&app, "selected_effect_color"), before_color);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        before_action,
        "all color picker ticks must collapse into one undo step"
    );
    drop(guard);
}

#[test]
fn solid_color_picker_drag_english_history_and_restore() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    let before_color = binding_string(&app, "solid_color");
    let before_action = app.history.undo_action_name().map(str::to_owned);

    drag_color_picker(
        &mut app,
        "solid_color_changed",
        &["#112233", "#445566", "#778899", "#AABBCC"],
    );
    assert_eq!(binding_string(&app, "solid_color"), "#AABBCC");
    assert_eq!(app.history.undo_action_name(), Some("Edit Solid Color"));

    app.undo_project();
    assert_eq!(binding_string(&app, "solid_color"), before_color);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        before_action
    );
    drop(guard);
}

#[test]
fn color_picker_edit_labels_only_match_hex_colors() {
    assert_eq!(
        crate::ame_studio_param_slider_edit::color_picker_edit_label("effect_color_changed", "#12AB34"),
        Some("FX カラー")
    );
    assert_eq!(
        crate::ame_studio_param_slider_edit::color_picker_edit_label("selected_light_color_changed", "#ffffff"),
        Some("ライトカラーを変更")
    );
    assert_eq!(
        crate::ame_studio_param_slider_edit::color_picker_edit_label("shape_color_changed", "#010203"),
        Some("シェイプカラーを変更")
    );
    assert_eq!(
        crate::ame_studio_param_slider_edit::color_picker_edit_label("layer_style_parameter_changed", "#808080"),
        Some("レイヤースタイル")
    );
    assert_eq!(
        crate::ame_studio_param_slider_edit::color_picker_edit_label("effect_color_changed", "0.5"),
        None
    );
    assert_eq!(
        crate::ame_studio_param_slider_edit::color_picker_edit_label("effect_color_changed", "#GGGGGG"),
        None
    );
}
