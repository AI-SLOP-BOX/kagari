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
