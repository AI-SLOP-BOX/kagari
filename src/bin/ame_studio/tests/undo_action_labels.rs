use super::*;

fn studio_en() -> (std::sync::MutexGuard<'static, ()>, KagariStudio) {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    // Studio::new applies the persisted UI locale, so switch after construction.
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;
    (guard, app)
}

fn last_history(app: &KagariStudio) -> Option<&str> {
    app.history.undo_action_name()
}

#[test]
fn layer_creation_actions_name_their_undo_steps() {
    let (_guard, mut app) = studio_en();

    invoke(&mut app, "add_solid_layer", None);
    assert_eq!(last_history(&app), Some("Add Solid Layer"));
    invoke(&mut app, "add_text_layer", None);
    assert_eq!(last_history(&app), Some("Add Text Layer"));
    invoke(&mut app, "add_shape_layer", None);
    assert_eq!(last_history(&app), Some("Add Rectangle Layer"));
    invoke(&mut app, "add_ellipse_layer", None);
    assert_eq!(last_history(&app), Some("Add Ellipse Layer"));
    invoke(&mut app, "add_star_layer", None);
    assert_eq!(last_history(&app), Some("Add Star Layer"));
    invoke(&mut app, "add_polygon_layer", None);
    assert_eq!(last_history(&app), Some("Add Polygon Layer"));
    invoke(&mut app, "add_adjustment_layer", None);
    assert_eq!(last_history(&app), Some("Add Adjustment Layer"));
    invoke(&mut app, "add_null_layer", None);
    assert_eq!(last_history(&app), Some("Add Null Layer"));
    invoke(&mut app, "add_particle_layer", None);
    assert_eq!(last_history(&app), Some("Add Particle Layer"));
}

#[test]
fn property_and_structure_actions_name_their_undo_steps() {
    let (_guard, mut app) = studio_en();

    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let middle = app.project_model.active_composition().layers[1].id.clone();
    app.select_layer_for_editing(Some(middle.clone()));

    invoke(&mut app, "move_layer_up", None);
    assert_eq!(last_history(&app), Some("Move Layer Up"));
    invoke(&mut app, "move_layer_down", None);
    assert_eq!(last_history(&app), Some("Move Layer Down"));

    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.select_layer_for_editing(Some(layer_id.clone()));
    invoke(
        &mut app,
        "toggle_layer_lock",
        Some(ActionValue::Text(layer_id.clone())),
    );
    assert_eq!(last_history(&app), Some("Toggle Layer Lock"));
    invoke(
        &mut app,
        "toggle_layer_lock",
        Some(ActionValue::Text(layer_id.clone())),
    );
    assert_eq!(last_history(&app), Some("Toggle Layer Lock"));

    app.select_layer_for_editing(Some(layer_id));
    invoke(
        &mut app,
        "position_x_changed",
        Some(ActionValue::Number(321.0)),
    );
    assert_eq!(last_history(&app), Some("Change Position"));
    invoke(
        &mut app,
        "opacity_changed",
        Some(ActionValue::Number(55.0)),
    );
    assert_eq!(last_history(&app), Some("Change Opacity"));
}

#[test]
fn undo_and_redo_menus_show_named_action_for_slider_edits() {
    let (_guard, mut app) = studio_en();
    invoke(&mut app, "add_shape_layer", None);
    invoke(
        &mut app,
        "position_x_changed",
        Some(ActionValue::Number(400.0)),
    );

    let menu_label = |app: &KagariStudio, id: &str| -> String {
        app.build_native_menus()
            .iter()
            .flat_map(|m| m.items.iter())
            .find(|i| i.id == id)
            .map(|i| i.label.clone())
            .unwrap_or_default()
    };
    assert_eq!(menu_label(&app, "undo_project"), "Undo Change Position");

    app.undo_project();
    assert_eq!(menu_label(&app, "redo_project"), "Redo Change Position");
    assert_eq!(menu_label(&app, "undo_project"), "Undo Add Rectangle Layer");

    app.redo_project();
    assert_eq!(menu_label(&app, "undo_project"), "Undo Change Position");
}

#[test]
fn noop_action_keeps_previous_history_label() {
    let (_guard, mut app) = studio_en();
    invoke(&mut app, "add_shape_layer", None);
    assert_eq!(last_history(&app), Some("Add Rectangle Layer"));

    let generation = app.history.generation();
    invoke(&mut app, "move_layer_up", None);
    assert_eq!(app.history.generation(), generation);
    assert_eq!(last_history(&app), Some("Add Rectangle Layer"));
}

#[test]
fn prefix_action_families_get_concise_labels() {
    let (_guard, mut app) = studio_en();
    invoke(&mut app, "add_shape_layer", None);

    invoke(
        &mut app,
        "shape_width_changed",
        Some(ActionValue::Number(180.0)),
    );
    assert_eq!(last_history(&app), Some("Change Shape Width"));

    invoke(&mut app, "add_particle_layer", None);
    assert_eq!(last_history(&app), Some("Add Particle Layer"));
    invoke(
        &mut app,
        "emitter_rate_changed",
        Some(ActionValue::Text("12".to_owned())),
    );
    assert_eq!(last_history(&app), Some("Change Particle Settings"));

    invoke(&mut app, "graph_add_keyframe", None);
    assert_eq!(last_history(&app), Some("Add Keyframe"));
}

#[test]
fn direct_canvas_creation_names_its_undo_step() {
    let (_guard, mut app) = studio_en();
    app.add_shape_at([400.0, 300.0]);
    assert_eq!(last_history(&app), Some("Add Rectangle Layer"));
    app.add_text_at([300.0, 200.0]);
    assert_eq!(last_history(&app), Some("Add Text Layer"));
}

#[test]
fn explicit_labels_are_not_overwritten_by_action_mapping() {
    let (_guard, mut app) = studio_en();

    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "duplicate_selected_layer", None);
    assert_eq!(last_history(&app), Some("Duplicate Layer"));
    app.remove_selected_layer();
    assert_eq!(last_history(&app), Some("Delete Layer"));
}
