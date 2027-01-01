use super::*;

fn add_blur(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    invoke(app, "add_solid_layer", None);
    invoke(app, "add_gaussian_blur", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn effect_name(app: &KagariStudio) -> String {
    let layer_id = app.selected_layer_id.as_deref().expect("layer");
    let effect_id = app.selected_effect_id.as_deref().expect("effect");
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .and_then(|layer| layer.effects.iter().find(|effect| effect.id == effect_id))
        .map(|effect| effect.name.clone())
        .expect("effect")
}

#[test]
fn effect_name_typing_coalesces_and_undo_restores_original() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    add_blur(&mut app);
    let original = effect_name(&app);
    let baseline = app.history.undo_action_name().map(str::to_owned);

    for typed in ["M", "My", "My Blur", "My Blur 2"] {
        invoke(
            &mut app,
            "effect_name_changed",
            Some(ActionValue::Text(typed.to_owned())),
        );
    }
    assert!(app.history_interaction_snapshot.is_some());
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        Some("エフェクト名を変更".to_owned())
    );
    assert_eq!(
        app.ui.binding("selected_effect_name"),
        Some(&Value::String("My Blur 2".to_owned()))
    );

    app.undo_project();
    assert_eq!(effect_name(&app), original);
    assert_eq!(app.history.undo_action_name().map(str::to_owned), baseline);

    // English gloss for the history label.
    crate::ame_studio_rust_i18n::set_active_locale("en");
    invoke(
        &mut app,
        "effect_name_changed",
        Some(ActionValue::Text("Hero Blur".to_owned())),
    );
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(app.history.undo_action_name(), Some("Rename Effect"));
}

#[test]
fn effect_name_ignores_empty_text_and_locked_layers() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    add_blur(&mut app);
    let original = effect_name(&app);

    invoke(
        &mut app,
        "effect_name_changed",
        Some(ActionValue::Text("   ".to_owned())),
    );
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(effect_name(&app), original);

    let layer_id = app.selected_layer_id.clone().expect("layer");
    app.project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|layer| layer.id == layer_id)
        .expect("layer")
        .locked = true;
    invoke(
        &mut app,
        "effect_name_changed",
        Some(ActionValue::Text("Blocked".to_owned())),
    );
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(effect_name(&app), original);
}
