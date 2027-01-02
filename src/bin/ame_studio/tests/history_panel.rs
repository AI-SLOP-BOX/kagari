use super::*;

fn ja_locale() -> std::sync::MutexGuard<'static, ()> {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    guard
}

fn history_records(app: &KagariStudio) -> Vec<(String, String, bool)> {
    match app.ui.state("history_items") {
        Some(Value::List(items)) => items
            .iter()
            .map(|item| match item {
                Value::Record(fields) => (
                    match fields.get("id") {
                        Some(Value::String(value)) => value.clone(),
                        _ => String::new(),
                    },
                    match fields.get("label") {
                        Some(Value::String(value)) => value.clone(),
                        _ => String::new(),
                    },
                    matches!(fields.get("current"), Some(Value::Bool(true))),
                ),
                _ => panic!("history item must be a record"),
            })
            .collect(),
        other => panic!("history_items must be a list, got {other:?}"),
    }
}

#[test]
fn history_panel_lists_named_entries_and_jumps() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    invoke(&mut app, "open_history_panel", None);
    assert!(app.history_panel_open);
    assert_eq!(app.ui.state("history_panel_open"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.state("modal_open"), Some(&Value::Bool(true)));

    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "duplicate_selected_layer", None);
    let layers_with_duplicate = app.project_model.active_composition().layers.len();
    assert_eq!(layers_with_duplicate, 2);

    let records = history_records(&app);
    assert_eq!(records.len(), app.history.len());
    assert_eq!(records[0].1, "初期状態");
    assert!(records
        .iter()
        .any(|(_, label, _)| label == "レイヤーを複製"));
    let current: Vec<_> = records.iter().filter(|(_, _, current)| *current).collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].0, app.history.current_index().to_string());
    assert_eq!(app.ui.state("has_history_items"), Some(&Value::Bool(true)));

    app.jump_to_history_entry(Some("0"));
    assert!(!app.history_panel_open);
    assert_eq!(
        app.project_model.active_composition().layers.len(),
        0,
        "jumping to the initial entry restores the empty project"
    );
    assert_eq!(app.asset_status, "履歴を復元しました: 初期状態");
    assert_eq!(
        app.ui.state("history_panel_open"),
        Some(&Value::Bool(false))
    );
    assert_eq!(app.ui.state("modal_open"), Some(&Value::Bool(false)));

    app.jump_to_history_entry(Some(&layers_with_duplicate.to_string()));
    let records = history_records(&app);
    let last_id = records
        .iter()
        .find(|(_, _, current)| *current)
        .map(|(id, _, _)| id.clone())
        .expect("current entry");
    assert_eq!(
        app.project_model.active_composition().layers.len(),
        layers_with_duplicate
    );
    assert_eq!(app.asset_status, "履歴を復元しました: レイヤーを複製");

    // Restoring the entry that is already active is a no-op that closes the panel.
    invoke(&mut app, "open_history_panel", None);
    app.jump_to_history_entry(Some(&last_id));
    assert!(!app.history_panel_open);
    assert_eq!(app.asset_status, "現在の状態です");
}

#[test]
fn history_panel_escape_closes_and_blocks_editor_shortcuts() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);

    invoke(&mut app, "open_history_panel", None);
    assert!(app.history_panel_open);

    // Editor shortcuts must not edit the project while the panel is open.
    let layers_before = app.project_model.active_composition().layers.len();
    app.handle_global_key("d", ame_ui::event::KeyModifiers::default());
    assert_eq!(
        app.project_model.active_composition().layers.len(),
        layers_before
    );

    app.handle_global_key("Escape", ame_ui::event::KeyModifiers::default());
    assert!(!app.history_panel_open);

    invoke(&mut app, "open_history_panel", None);
    invoke(&mut app, "dismiss_active_modal", None);
    assert!(!app.history_panel_open);
    assert_eq!(app.ui.state("modal_open"), Some(&Value::Bool(false)));

    invoke(&mut app, "open_history_panel", None);
    invoke(&mut app, "close_history_panel", None);
    assert!(!app.history_panel_open);
}

#[test]
fn history_panel_localizes_labels_in_english() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;

    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "duplicate_selected_layer", None);
    invoke(&mut app, "open_history_panel", None);

    let records = history_records(&app);
    assert_eq!(records[0].1, "Initial State");
    assert!(records
        .iter()
        .any(|(_, label, _)| label == "Duplicate Layer"));
}
