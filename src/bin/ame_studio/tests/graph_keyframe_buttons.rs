use super::*;

#[test]
fn graph_remove_button_requires_a_key_at_the_current_frame() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    app.selected_layer_id = Some(app.project_model.active_composition().layers[0].id.clone());

    app.sync_graph_layer_bindings().expect("sync empty graph");
    assert_eq!(
        app.ui.binding("graph_has_keyframes"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        app.ui.binding("graph_has_key_at_current_frame"),
        Some(&Value::Bool(false))
    );

    app.handle_action(HostAction {
        name: "graph_add_keyframe".to_owned(),
        value: None,
        target: None,
    })
    .expect("add graph keyframe");
    app.sync_graph_layer_bindings().expect("sync keyed graph");
    assert_eq!(
        app.ui.binding("graph_has_keyframes"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        app.ui.binding("graph_has_key_at_current_frame"),
        Some(&Value::Bool(true))
    );

    app.current_frame = app.current_frame.saturating_add(1);
    app.sync_graph_layer_bindings().expect("sync between keys");
    assert_eq!(
        app.ui.binding("graph_has_keyframes"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        app.ui.binding("graph_has_key_at_current_frame"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn graph_mutations_do_not_change_a_locked_layer() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    app.selected_layer_id = Some(app.project_model.active_composition().layers[0].id.clone());
    app.handle_action(HostAction {
        name: "graph_add_keyframe".to_owned(),
        value: None,
        target: None,
    })
    .expect("add graph keyframe");
    app.project_model.active_composition_mut().layers[0].locked = true;

    for action in ["graph_remove_keyframe", "graph_clear_keyframes"] {
        app.handle_action(HostAction {
            name: action.to_owned(),
            value: None,
            target: None,
        })
        .expect("dispatch locked graph action");
    }

    assert!(!app.project_model.active_composition().layers[0]
        .transform
        .position
        .keyframes()
        .expect("position keys")
        .is_empty());
}
