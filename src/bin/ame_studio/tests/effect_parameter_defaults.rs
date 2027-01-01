use super::*;

fn param_record(app: &KagariStudio, param_id: &str) -> std::collections::BTreeMap<String, Value> {
    let Some(Value::List(params)) = app.ui.binding("effect_parameters") else {
        panic!("effect_parameters binding missing");
    };
    params
        .iter()
        .find_map(|value| match value {
            Value::Record(fields) => match fields.get("id") {
                Some(Value::String(id)) if id == param_id => Some(fields.clone()),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_else(|| panic!("parameter {param_id} missing"))
}

#[test]
fn effect_parameter_binding_reports_default_state_and_value() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);

    let fresh = param_record(&app, "blur_radius");
    assert_eq!(fresh.get("is_default"), Some(&Value::Bool(true)));
    assert_eq!(
        fresh.get("default_value"),
        Some(&Value::String("12.0".to_owned()))
    );

    assert!(app.update_selected_effect_parameter("blur_radius", "30.0"));
    app.sync_bindings_logged();
    let changed = param_record(&app, "blur_radius");
    assert_eq!(changed.get("is_default"), Some(&Value::Bool(false)));
    assert_eq!(
        changed.get("default_value"),
        Some(&Value::String("12.0".to_owned()))
    );

    assert!(app.handle_effect_action(
        "effect_parameter_reset",
        None,
        Some("blur_radius".to_owned()),
    ));
    let reset = param_record(&app, "blur_radius");
    assert_eq!(reset.get("is_default"), Some(&Value::Bool(true)));
}

#[test]
fn effect_parameter_default_state_handles_discrete_choice_parameters() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    assert!(app.handle_effect_action("add_effect_catalog", None, Some("colorama".to_owned())));

    let fresh = param_record(&app, "preset");
    assert_eq!(fresh.get("is_default"), Some(&Value::Bool(true)));
    assert_eq!(
        fresh.get("default_value"),
        Some(&Value::String("0".to_owned()))
    );

    assert!(app.update_selected_effect_parameter("preset", "2"));
    app.sync_bindings_logged();
    let changed = param_record(&app, "preset");
    assert_eq!(changed.get("is_default"), Some(&Value::Bool(false)));
    assert_eq!(
        changed.get("default_value"),
        Some(&Value::String("0".to_owned()))
    );
}

#[test]
fn selected_effect_modified_tracks_parameter_edits_and_reset() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    app.sync_bindings_logged();

    assert_eq!(
        app.ui.binding("selected_effect_modified"),
        Some(&Value::Bool(false))
    );
    let item_modified = |app: &KagariStudio| -> bool {
        let Some(Value::List(items)) = app.ui.binding("effect_items") else {
            panic!("effect_items missing");
        };
        match items.first() {
            Some(Value::Record(fields)) => fields.get("modified") == Some(&Value::Bool(true)),
            _ => false,
        }
    };
    assert!(!item_modified(&app));

    assert!(app.update_selected_effect_parameter("blur_radius", "30.0"));
    app.sync_bindings_logged();
    assert_eq!(
        app.ui.binding("selected_effect_modified"),
        Some(&Value::Bool(true))
    );
    assert!(item_modified(&app));

    assert!(app.handle_effect_action(
        "effect_parameter_reset",
        None,
        Some("blur_radius".to_owned()),
    ));
    assert_eq!(
        app.ui.binding("selected_effect_modified"),
        Some(&Value::Bool(false))
    );
    assert!(!item_modified(&app));
}

#[test]
fn modified_only_filter_keeps_changed_parameters_and_restores_all() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_drop_shadow", None);
    let param_ids = |app: &KagariStudio| -> Vec<String> {
        let Some(Value::List(params)) = app.ui.binding("effect_parameters") else {
            return Vec::new();
        };
        params
            .iter()
            .filter_map(|value| match value {
                Value::Record(fields) => match fields.get("id") {
                    Some(Value::String(id)) => Some(id.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    };
    let all = param_ids(&app);
    assert!(all.len() >= 4, "expected Drop Shadow params, got {all:?}");
    assert_eq!(
        app.ui.binding("effect_parameter_modified_only"),
        Some(&Value::Bool(false))
    );

    // Change opacity away from its default (75).
    assert!(app.update_selected_effect_parameter("opacity", "40.0"));
    app.sync_bindings_logged();

    assert!(app.handle_effect_action("effect_parameter_modified_filter_toggle", None, None));
    assert_eq!(
        app.ui.binding("effect_parameter_modified_only"),
        Some(&Value::Bool(true))
    );
    assert_eq!(param_ids(&app), ["opacity"]);

    assert!(app.handle_effect_action("effect_parameter_modified_filter_toggle", None, None));
    assert_eq!(param_ids(&app), all);
}
