use super::*;

fn solid_layer(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    invoke(app, "add_solid_layer", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn layer_name(app: &KagariStudio) -> String {
    let id = app.selected_layer_id.as_deref().expect("layer");
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == id)
        .map(|layer| layer.name.clone())
        .expect("layer row")
}

fn type_layer_name(app: &mut KagariStudio, text: &str) {
    invoke(
        app,
        "layer_changed",
        Some(ActionValue::Text(text.to_owned())),
    );
}

#[test]
fn layer_rename_typing_coalesces_into_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    solid_layer(&mut app);
    let original = layer_name(&app);
    let baseline_action = app.history.undo_action_name().map(str::to_owned);

    for typed in ["T", "Ti", "Tit", "Titl", "Title"] {
        type_layer_name(&mut app, typed);
        assert_eq!(layer_name(&app), typed);
    }
    assert!(app.history_interaction_snapshot.is_some());

    // Any other action finalizes the pending rename as one undo step.
    invoke(&mut app, "toggle_timeline_snap", None);
    assert!(app.history_interaction_snapshot.is_none());
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        Some("レイヤー名を変更".to_owned())
    );

    app.undo_project();
    assert_eq!(layer_name(&app), original);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        baseline_action,
        "rename must be a single undo step"
    );
}

#[test]
fn switching_text_fields_splits_undo_steps() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    solid_layer(&mut app);
    let original_layer = layer_name(&app);
    let original_comp = app.project_model.active_composition().name.clone();
    let baseline_action = app.history.undo_action_name().map(str::to_owned);

    type_layer_name(&mut app, "A");
    type_layer_name(&mut app, "AB");
    // Editing a different text field closes the first transaction.
    invoke(
        &mut app,
        "composition_name_changed",
        Some(ActionValue::Text("Renamed Comp".to_owned())),
    );
    type_layer_name(&mut app, "ABC");
    invoke(&mut app, "toggle_timeline_snap", None);

    app.undo_project();
    assert_eq!(layer_name(&app), "AB");
    assert_eq!(app.project_model.active_composition().name, "Renamed Comp");
    app.undo_project();
    assert_eq!(layer_name(&app), "AB");
    assert_eq!(app.project_model.active_composition().name, original_comp);
    app.undo_project();
    assert_eq!(layer_name(&app), original_layer);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        baseline_action
    );
}

#[test]
fn text_content_typing_coalesces_and_glosses_history_label() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;
    app.add_text_layer();
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    let baseline_action = app.history.undo_action_name().map(str::to_owned);

    for typed in ["H", "He", "Hel", "Hello"] {
        invoke(
            &mut app,
            "text_content_changed",
            Some(ActionValue::Text(typed.to_owned())),
        );
    }
    assert!(app.history_interaction_snapshot.is_some());
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        Some("Edit Text".to_owned())
    );

    app.undo_project();
    let id = app.selected_layer_id.as_deref().expect("layer");
    let text = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == id)
        .and_then(|layer| match &layer.layer_type {
            kagari_vfx::core::timeline::LayerType::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("text layer");
    assert_ne!(text, "Hello", "single undo must revert the whole typed edit");
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        baseline_action,
        "typing must be a single undo step"
    );
}

#[test]
fn composition_setting_typing_coalesces_into_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    app.screen = Screen::Editor;
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    let baseline_action = app.history.undo_action_name().map(str::to_owned);
    let original_width = app.project_model.active_composition().width;

    for typed in ["1", "19", "192", "1920"] {
        invoke(
            &mut app,
            "composition_width_changed",
            Some(ActionValue::Text(typed.to_owned())),
        );
    }
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        Some("コンポジション設定を変更".to_owned())
    );

    app.undo_project();
    assert_eq!(
        app.project_model.active_composition().width,
        original_width,
        "single undo must revert every typed digit"
    );
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        baseline_action
    );
}

#[test]
fn text_font_size_typing_coalesces_into_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    app.screen = Screen::Editor;
    app.add_text_layer();
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    let baseline_action = app.history.undo_action_name().map(str::to_owned);
    let font_size = |app: &KagariStudio| -> u32 {
        let id = app.selected_layer_id.as_deref().expect("layer");
        app.project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == id)
            .and_then(|layer| match &layer.layer_type {
                kagari_vfx::core::timeline::LayerType::Text { font_size, .. } => {
                    Some(*font_size)
                }
                _ => None,
            })
            .expect("text layer")
    };
    let original_size = font_size(&app);

    for typed in ["4", "48", "120"] {
        invoke(
            &mut app,
            "text_font_size_changed",
            Some(ActionValue::Text(typed.to_owned())),
        );
    }
    invoke(&mut app, "toggle_timeline_snap", None);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        Some("テキストプロパティを変更".to_owned())
    );

    app.undo_project();
    assert_eq!(font_size(&app), original_size);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        baseline_action
    );
}
