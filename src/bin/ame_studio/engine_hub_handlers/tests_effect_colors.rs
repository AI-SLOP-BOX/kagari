use super::*;

#[test]
fn reflected_color_tracks_are_exposed_to_the_effect_color_picker() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());

    for (effect_kind, expected_ids) in [
        ("gradient_ramp", vec!["Start Color", "End Color"]),
        ("checkerboard", vec!["Color 1", "Color 2"]),
        ("strobe_light", vec!["Strobe Color"]),
    ] {
        app.add_effect(effect_kind);
        let effect_id = app.selected_effect_id.clone().expect("new effect selected");
        app.sync_effect_bindings().expect("sync reflected colors");
        let Some(Value::List(colors)) = app.ui.binding("selected_effect_colors") else {
            panic!("missing reflected color controls for {effect_kind}");
        };
        let ids = colors
            .iter()
            .filter_map(|value| match value {
                Value::Record(record) => match record.get("id") {
                    Some(Value::String(id)) => Some(id.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(ids, expected_ids, "{effect_kind}");

        for id in &expected_ids {
            app.update_selected_effect_color_parameter(id, "#CC2233");
        }
        let effect_type = app.project_model.active_composition().layers[0]
            .effects
            .iter()
            .find(|effect| effect.id == effect_id)
            .expect("effect remains in layer")
            .effect_type
            .clone();
        let colors = effect_type
            .animatable_params_ref()
            .into_iter()
            .filter_map(|(_, parameter)| match parameter {
                kagari_vfx::core::effect_params::ParamRefRef::Vec4Color(track) => {
                    Some(track.evaluate(0))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(colors.len(), expected_ids.len(), "{effect_kind}");
        assert!(colors.iter().all(|color| {
            (color[0] - 0.8).abs() < 0.01
                && (color[1] - 34.0 / 255.0).abs() < 0.01
                && (color[2] - 51.0 / 255.0).abs() < 0.01
        }));
    }
}

#[test]
fn effects_workspace_opens_browser_by_default() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    assert!(!app.effect_browser_expanded);
    app.handle_action(HostAction {
        name: "workspace_effects".to_owned(),
        value: None,
        target: None,
    })
    .unwrap();
    assert!(app.effect_browser_expanded);
    assert_eq!(
        app.ui.binding("effect_browser_expanded"),
        Some(&Value::Bool(true))
    );
    // Explicit collapse still works after entering the workspace.
    app.handle_action(HostAction {
        name: "effect_browser_toggle".to_owned(),
        value: None,
        target: None,
    })
    .unwrap();
    assert!(!app.effect_browser_expanded);
}
