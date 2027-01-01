use super::*;

fn param_ids(app: &KagariStudio) -> Vec<String> {
    let Some(Value::List(params)) = app.ui.binding("effect_parameters") else {
        return Vec::new();
    };
    params
        .iter()
        .filter_map(|value| match value {
            Value::Record(fields) => fields.get("id").and_then(|v| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn effect_parameter_search_filters_by_id_and_localized_label() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_drop_shadow", None);
    let all = param_ids(&app);
    assert!(all.len() >= 4, "expected multiple Drop Shadow params, got {all:?}");
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(true)));

    assert!(app.handle_effect_action(
        "effect_parameter_search_changed",
        Some(ActionValue::Text("opacity".to_owned())),
        None,
    ));
    assert_eq!(param_ids(&app), ["opacity"]);

    // Japanese label matching works too.
    assert!(app.handle_effect_action(
        "effect_parameter_search_changed",
        Some(ActionValue::Text("角度".to_owned())),
        None,
    ));
    assert_eq!(param_ids(&app), ["direction"]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    // English translated label matches too.
    assert!(app.handle_effect_action(
        "effect_parameter_search_changed",
        Some(ActionValue::Text("Angle".to_owned())),
        None,
    ));
    assert_eq!(param_ids(&app), ["direction"]);
    assert!(app.handle_effect_action(
        "effect_parameter_search_changed",
        Some(ActionValue::Text("Opacity".to_owned())),
        None,
    ));
    assert_eq!(param_ids(&app), ["opacity"]);

    assert!(app.handle_effect_action("effect_parameter_search_clear", None, None));
    assert_eq!(param_ids(&app), all);
    assert_eq!(app.effect_parameter_search, "");
    drop(guard);
}

#[test]
fn effect_parameter_search_no_match_hides_empty_parameter_section() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert_eq!(param_ids(&app), ["blur_radius"]);

    assert!(app.handle_effect_action(
        "effect_parameter_search_changed",
        Some(ActionValue::Text("nonexistent_param".to_owned())),
        None,
    ));
    assert_eq!(param_ids(&app), Vec::<String>::new());
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(false)));

    assert!(app.handle_effect_action("effect_parameter_search_clear", None, None));
    assert_eq!(param_ids(&app), ["blur_radius"]);
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(true)));
}
