use super::*;

fn invoke(app: &mut KagariStudio, name: &str, value: Option<ActionValue>) {
    app.handle_action(HostAction {
        name: name.to_owned(),
        value,
        target: None,
    })
    .unwrap();
}

#[test]
fn shortcut_search_filters_by_command_and_clear_restores_list() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "go_settings", None);
            invoke(&mut app, "settings_shortcuts_select", None);
            invoke(
                &mut app,
                "setting_shortcut_filter_changed",
                Some(ActionValue::Text("all".to_owned())),
            );

            let Some(Value::List(all_items)) = app.ui.state("shortcut_items") else {
                panic!("shortcut_items binding must be a List");
            };
            assert_eq!(all_items.len(), 55);

            invoke(
                &mut app,
                "setting_shortcut_search_changed",
                Some(ActionValue::Text(
                    "graph_nudge_keyframe_left_10f".to_owned(),
                )),
            );
            let Some(Value::List(matches)) = app.ui.state("shortcut_items") else {
                panic!("shortcut_items binding must remain a List");
            };
            assert_eq!(matches.len(), 1);
            let Value::Record(fields) = &matches[0] else {
                panic!("shortcut list item must be a Record");
            };
            assert_eq!(
                fields.get("id"),
                Some(&Value::String("graph_nudge_keyframe_left_10f".to_owned()))
            );

            invoke(&mut app, "setting_shortcut_search_clear", None);
            let Some(Value::List(restored)) = app.ui.state("shortcut_items") else {
                panic!("shortcut_items binding must remain a List");
            };
            assert_eq!(restored.len(), 55);
        })
        .unwrap()
        .join()
        .unwrap();
}
