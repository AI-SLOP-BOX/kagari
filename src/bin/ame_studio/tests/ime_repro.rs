use super::*;
use ame_ui::app::{App, CanvasImeEvent, CanvasKeyEvent, Viewport};
use ame_ui::event::KeyModifiers;
use ame_ui::testing::UiTestHarness;
use kagari_vfx::core::timeline::LayerType;

#[test]
fn studio_textfield_japanese_ime_preedit_commit_backspace_roundtrip() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "workspace_text", None);
            invoke(&mut app, "add_text_layer", None);
            invoke(&mut app, "properties_section_content", None);
            invoke(
                &mut app,
                "text_content_changed",
                Some(ActionValue::Text("IME_TARGET_".to_owned())),
            );
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            assert!(
                harness.find_text_field("テキストを入力").is_some(),
                "should find text_content TextArea (is_text={:?}, content_tab={:?})",
                harness.state_json("selected_is_text"),
                harness.state_json("properties_section_content"),
            );
            let _ = harness.type_text_in_field("テキストを入力", "");
            assert!(
                harness
                    .press_key("Named(End)", KeyModifiers::default())
                    .unwrap_or(false),
                "End should move caret to the end of pre-existing text"
            );
            assert!(
                harness.ime_commit("a").unwrap_or(false),
                "TextArea should accept initial ASCII input at caret end"
            );

            assert!(
                harness
                    .ime_preedit("にほん".to_owned(), Some((0, "にほん".len())))
                    .unwrap_or(false),
                "studio TextArea/TextField must accept IME preedit"
            );
            let ime_area = harness
                .ime_cursor_area()
                .expect("focused TextArea must expose ime_cursor_area during preedit");
            assert!(
                ime_area[2] >= 1.0 && ime_area[3] >= 10.0,
                "ime_cursor_area must have non-zero size, got {ime_area:?}"
            );
            assert!(
                harness.ime_commit("日本").unwrap_or(false),
                "studio TextArea/TextField must commit Japanese IME text"
            );

            // Backspace deletes one character, then commit another kanji
            assert!(
                harness
                    .press_key("Named(Backspace)", KeyModifiers::default())
                    .unwrap_or(false),
                "Backspace should be handled by focused TextArea"
            );
            assert!(harness.ime_commit("本語").unwrap_or(false));

            // Move left once and press Delete to verify forward deletion after IME commit
            assert!(
                harness
                    .press_key("Named(ArrowLeft)", KeyModifiers::default())
                    .unwrap_or(false),
                "ArrowLeft should move caret inside TextArea"
            );
            assert!(
                harness
                    .press_key("Named(Delete)", KeyModifiers::default())
                    .unwrap_or(false),
                "Delete should remove character after caret"
            );

            let content = harness
                .state_json("text_content")
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            assert!(
                content.contains("IME_TARGET_a日本"),
                "expected 'IME_TARGET_a日本' after IME commit + Backspace + commit + ArrowLeft + Delete, got {content:?}"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn viewport_inline_ime_preedit_advances_cursor_area_and_handles_commit_backspace() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.selected_tool = "Text";
    app.viewport_mapping = Some((40.0, 20.0, 1.0, 1.0));
    app.add_text_at([200.0, 200.0]);
    assert!(app.viewport_text_editing);

    let area_before = app
        .canvas_ime_cursor_area("kagari.viewport")
        .expect("cursor area before preedit");

    assert!(app.on_canvas_ime_event(
        "kagari.viewport",
        CanvasImeEvent::Preedit {
            text: "にほんご".to_owned(),
            cursor_range: Some((0, "にほんご".len())),
        },
    ));
    let area_during_preedit = app
        .canvas_ime_cursor_area("kagari.viewport")
        .expect("cursor area during preedit");
    assert!(
        area_during_preedit.0 > area_before.0,
        "IME cursor area X should advance during preedit ({} -> {})",
        area_before.0,
        area_during_preedit.0
    );

    assert!(app.on_canvas_ime_event(
        "kagari.viewport",
        CanvasImeEvent::Commit("日本語".to_owned()),
    ));
    assert!(app.viewport_ime_preedit.is_empty());

    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        CanvasKeyEvent {
            key: "Named(Backspace)".to_owned(),
            pressed: true,
            repeat: false,
            modifiers: KeyModifiers::default(),
        },
    ));
    assert!(app.on_canvas_ime_event(
        "kagari.viewport",
        CanvasImeEvent::Commit("語テスト".to_owned()),
    ));

    let comp = app.project_model.active_composition();
    let layer = comp
        .layers
        .iter()
        .find(|l| matches!(l.layer_type, LayerType::Text { .. }))
        .expect("text layer should exist");
    if let LayerType::Text { text, .. } = &layer.layer_type {
        assert!(
            text.contains("日本語テスト"),
            "expected '日本語テスト' in viewport text layer, got {text:?}"
        );
    }
}

#[test]
fn shortcuts_and_destructive_named_keys_are_ignored_while_text_field_focused() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "workspace_text", None);
    invoke(&mut app, "add_text_layer", None);
    invoke(&mut app, "properties_section_content", None);
    let layers_before = app.project_model.active_composition().layers.len();

    let mut harness = UiTestHarness::new(
        app,
        Viewport {
            width: 1440,
            height: 900,
        },
    )
    .expect("UiTestHarness should build for KagariStudio");
    assert!(
        harness
            .type_text_in_field("テキストを入力", "a")
            .unwrap_or(false),
        "test requires a focused text_content TextArea"
    );
    assert_eq!(harness.app().selected_tool, "Selection");

    harness
        .press_key("v", KeyModifiers::default())
        .expect("press v");
    harness
        .press_key("Named(Backspace)", KeyModifiers::default())
        .expect("press Backspace");

    assert_eq!(
        harness.app().selected_tool,
        "Selection",
        "tool shortcuts must not fire while a text field owns focus"
    );
    assert_eq!(
        harness
            .app()
            .project_model
            .active_composition()
            .layers
            .len(),
        layers_before,
        "Backspace in a text field must not delete layers"
    );
}

#[test]
fn primary_shortcuts_do_not_hijack_viewport_text_editing() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_text_layer", None);
    app.begin_viewport_text_edit();
    assert!(app.viewport_text_editing);

    app.align_selected_layer_ids.clear();
    app.on_shortcut(
        "a",
        KeyModifiers {
            control: true,
            ..KeyModifiers::default()
        },
    );
    assert!(
        app.align_selected_layer_ids.is_empty(),
        "Ctrl+A during viewport text editing must not select all layers"
    );
}

fn ime_ja_locale() -> std::sync::MutexGuard<'static, ()> {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    guard
}

#[test]
fn settings_search_japanese_ime_commit_navigates_category_and_edits() {
    let _locale = ime_ja_locale();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "go_settings", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1600,
                    height: 1000,
                },
            )
            .expect("UiTestHarness should build for settings modal");

            assert!(
                harness.find_text_field("設定を検索...").is_some(),
                "settings modal must expose the Japanese settings search field"
            );
            assert!(
                harness
                    .type_text_in_field("設定を検索...", "x")
                    .unwrap_or(false),
                "settings search field must accept text input"
            );
            assert!(harness
                .press_key("Named(Backspace)", KeyModifiers::default())
                .unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("settings_search"),
                Some(&Value::String(String::new())),
                "field is focused and empty before IME composition"
            );

            assert!(harness
                .ime_preedit(
                    "パフォーマンス".to_owned(),
                    Some((0, "パフォーマンス".len()))
                )
                .unwrap_or(false));
            assert!(harness.ime_cursor_area().is_some());

            assert!(harness.ime_commit("").unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("settings_search"),
                Some(&Value::String(String::new())),
                "cancelling preedit must restore the empty controlled value"
            );

            assert!(harness
                .ime_preedit(
                    "パフォーマンス".to_owned(),
                    Some((0, "パフォーマンス".len()))
                )
                .unwrap_or(false));
            assert!(harness.ime_commit("パフォーマンス").unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("settings_search"),
                Some(&Value::String("パフォーマンス".to_owned())),
                "IME commit must write the Japanese string into settings_search"
            );
            assert_eq!(harness.app().settings_category, 1);
            assert_eq!(
                harness.app().ui.state("settings_search_no_results"),
                Some(&Value::Bool(false))
            );

            assert!(harness
                .press_key("Named(Backspace)", KeyModifiers::default())
                .unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("settings_search"),
                Some(&Value::String("パフォーマン".to_owned())),
                "Backspace must delete one Japanese character from the controlled field"
            );
            assert_eq!(
                harness.app().ui.state("settings_search_no_results"),
                Some(&Value::Bool(false)),
                "partial Japanese prefix still matches the performance keywords"
            );

            assert!(harness.ime_commit("XYZ").unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("settings_search"),
                Some(&Value::String("パフォーマンXYZ".to_owned()))
            );
            assert_eq!(
                harness.app().ui.state("settings_search_no_results"),
                Some(&Value::Bool(true)),
                "non-matching Japanese IME query must trigger the empty-results state"
            );

            invoke(harness.app_mut(), "settings_search_clear", None);
            harness.app_mut().sync_bindings().expect("sync after clear");
            assert_eq!(
                harness.app().ui.state("settings_search_no_results"),
                Some(&Value::Bool(false)),
                "clearing search must recover from the empty-results state"
            );
        })
        .unwrap()
        .join()
        .expect("settings IME test thread");
}

#[test]
fn shortcut_search_ime_preedit_and_commit_filter_shortcut_list() {
    let _locale = ime_ja_locale();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "go_settings", None);
            invoke(&mut app, "settings_shortcuts_select", None);
            invoke(&mut app, "setting_shortcut_filter_changed", Some(ActionValue::Text("all".to_owned())));
            app.sync_bindings().expect("sync bindings");

            let all_count = match app.ui.state("shortcut_items") {
                Some(Value::List(items)) => items.len(),
                other => panic!("expected shortcut_items List, got {other:?}"),
            };
            assert!(all_count > 10);

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1600,
                    height: 1000,
                },
            )
            .expect("UiTestHarness should build for shortcuts settings");

            assert!(
                harness.find_text_field("操作名・カテゴリ・キーで検索…").is_some(),
                "shortcut search field must be visible on the shortcuts settings page"
            );
            let _ = harness.type_text_in_field("操作名・カテゴリ・キーで検索…", "");
            assert_eq!(
                harness.focused_text_value().as_deref(),
                Some(""),
                "shortcut search field must be focused and empty before IME"
            );

            assert!(harness
                .ime_preedit("アンドゥ".to_owned(), Some((0, "アンドゥ".len())))
                .unwrap_or(false));
            assert!(harness.ime_commit("undo").unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("shortcut_search"),
                Some(&Value::String("undo".to_owned()))
            );
            let filtered_count = match harness.app().ui.state("shortcut_items") {
                Some(Value::List(items)) => items.len(),
                other => panic!("expected shortcut_items List after IME, got {other:?}"),
            };
            assert!(
                filtered_count > 0 && filtered_count < all_count,
                "IME commit 'undo' should narrow {all_count} shortcuts to a non-empty subset, got {filtered_count}"
            );

            assert!(harness
                .ime_preedit("けんさく".to_owned(), Some((0, "けんさく".len())))
                .unwrap_or(false));
            assert!(harness.ime_commit("検索").unwrap_or(false));
            assert_eq!(
                harness.app().ui.state("shortcut_search"),
                Some(&Value::String("検索".to_owned())),
                "second Japanese IME commit must update the controlled value through host binding"
            );
        })
        .unwrap()
        .join()
        .expect("shortcut search IME test thread");
}
