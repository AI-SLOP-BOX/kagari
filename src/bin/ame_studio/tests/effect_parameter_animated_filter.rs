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

fn key_count(app: &KagariStudio, param_id: &str) -> i64 {
    let Some(Value::List(params)) = app.ui.binding("effect_parameters") else {
        panic!("effect_parameters missing");
    };
    params
        .iter()
        .find_map(|value| match value {
            Value::Record(fields) => match fields.get("id") {
                Some(Value::String(id)) if id == param_id => match fields.get("key_count") {
                    Some(Value::Int(n)) => Some(*n),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_else(|| panic!("param {param_id} missing"))
}

#[test]
fn animated_only_filter_keeps_keyframed_parameters_and_restores_all() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_drop_shadow", None);
    let all = param_ids(&app);
    assert!(all.len() >= 4, "expected Drop Shadow params, got {all:?}");
    assert_eq!(key_count(&app, "opacity"), 0);
    assert_eq!(
        app.ui.binding("effect_parameter_animated_only"),
        Some(&Value::Bool(false))
    );

    // Keyframe opacity at the current frame.
    assert!(app.handle_effect_action(
        "effect_parameter_keyframe",
        None,
        Some("opacity".to_owned()),
    ));
    assert_eq!(key_count(&app, "opacity"), 1);
    assert_eq!(key_count(&app, "distance"), 0);

    assert!(app.handle_effect_action("effect_parameter_animated_filter_toggle", None, None));
    assert_eq!(
        app.ui.binding("effect_parameter_animated_only"),
        Some(&Value::Bool(true))
    );
    assert_eq!(param_ids(&app), ["opacity"]);
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(true)));

    assert!(app.handle_effect_action("effect_parameter_animated_filter_toggle", None, None));
    assert_eq!(param_ids(&app), all);
}

#[test]
fn animated_only_filter_hides_empty_section_but_keeps_search_row_available() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert_eq!(param_ids(&app), ["blur_radius"]);

    assert!(app.handle_effect_action("effect_parameter_animated_filter_toggle", None, None));
    assert_eq!(param_ids(&app), Vec::<String>::new());
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(false)));
    // Search row stays mounted so the filter can be switched off again.
    assert_eq!(
        app.ui.binding("selected_effect_has_parameters"),
        Some(&Value::Bool(true))
    );

    assert!(app.handle_effect_action("effect_parameter_animated_filter_toggle", None, None));
    assert_eq!(param_ids(&app), ["blur_radius"]);
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(true)));
}

#[test]
fn clearing_filters_restores_parameters_after_empty_search() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_drop_shadow", None);
    let param_count = |app: &KagariStudio| -> usize {
        match app.ui.binding("effect_parameters") {
            Some(Value::List(params)) => params.len(),
            _ => 0,
        }
    };
    let all_count = param_count(&app);
    assert!(all_count >= 4);

    assert!(app.handle_effect_action(
        "effect_parameter_search_changed",
        Some(ActionValue::Text("zzzz-no-match".to_owned())),
        None,
    ));
    assert_eq!(param_count(&app), 0);
    assert_eq!(
        app.ui.binding("effect_parameter_search"),
        Some(&Value::String("zzzz-no-match".to_owned())),
        "typed query must be reflected back into the search field binding"
    );
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(false)));
    assert_eq!(
        app.ui.binding("selected_effect_has_parameters"),
        Some(&Value::Bool(true)),
        "search row must stay available while filtered to zero"
    );

    assert!(app.handle_effect_action("effect_parameter_filters_clear", None, None));
    assert_eq!(param_count(&app), all_count);
    assert_eq!(app.effect_parameter_search, "");
    assert_eq!(
        app.ui.binding("effect_parameter_search"),
        Some(&Value::String(String::new())),
        "clearing filters must reset the visible search text"
    );
    assert!(!app.effect_parameter_animated_only);
    assert!(!app.effect_parameter_modified_only);
    assert_eq!(app.ui.binding("has_effect_parameters"), Some(&Value::Bool(true)));
}
