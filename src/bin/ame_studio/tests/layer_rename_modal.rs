use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::timeline::{Layer, LayerType};

fn dbl_event(phase: CanvasPointerPhase, x: f64, y: f64) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 2,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

fn setup(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    let comp = app.project_model.active_composition_mut();
    comp.layers.clear();
    comp.layers.push(Layer::new(
        "s1".to_owned(),
        "Original".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        300,
    ));
    app.sync_bindings_logged();
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn layer_name(app: &KagariStudio) -> String {
    app.project_model.active_composition().layers[0].name.clone()
}

#[test]
fn double_click_timeline_layer_renames_via_modal_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup(&mut app);
    let baseline = app.history.undo_action_name().map(str::to_owned);

    // Row 0 center is y = 22 + 14 = 36.
    assert!(app.handle_timeline_canvas_pointer(dbl_event(
        CanvasPointerPhase::Down,
        100.0,
        36.0
    )));
    assert!(app.layer_rename_open);
    assert_eq!(app.layer_rename_draft, "Original");
    assert_eq!(
        app.ui.binding("layer_rename_open"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        app.ui.binding("layer_rename_draft"),
        Some(&Value::String("Original".to_owned()))
    );

    invoke(
        &mut app,
        "layer_rename_draft_changed",
        Some(ActionValue::Text("Hero".to_owned())),
    );
    invoke(&mut app, "layer_rename_confirm", None);
    assert!(!app.layer_rename_open);
    assert_eq!(layer_name(&app), "Hero");
    assert_eq!(app.history.undo_action_name(), Some("レイヤー名を変更"));
    assert_eq!(app.asset_status, "レイヤー名を変更しました: Hero");

    invoke(&mut app, "undo_project", None);
    assert_eq!(layer_name(&app), "Original");
    assert_eq!(app.history.undo_action_name().map(str::to_owned), baseline);
}

#[test]
fn rename_modal_cancel_locked_layer_and_enter_key() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup(&mut app);

    // Cancel keeps the original name and closes the modal.
    assert!(app.handle_timeline_canvas_pointer(dbl_event(
        CanvasPointerPhase::Down,
        100.0,
        36.0
    )));
    assert!(app.layer_rename_open);
    invoke(
        &mut app,
        "layer_rename_draft_changed",
        Some(ActionValue::Text("Nope".to_owned())),
    );
    invoke(&mut app, "layer_rename_cancel", None);
    assert!(!app.layer_rename_open);
    assert_eq!(layer_name(&app), "Original");
    assert_eq!(app.layer_rename_draft, "");

    // Enter confirms the draft.
    assert!(app.handle_timeline_canvas_pointer(dbl_event(
        CanvasPointerPhase::Down,
        100.0,
        36.0
    )));
    invoke(
        &mut app,
        "layer_rename_draft_changed",
        Some(ActionValue::Text("Hero".to_owned())),
    );
    assert!(app.handle_global_key("enter", KeyModifiers::default()));
    assert!(!app.layer_rename_open);
    assert_eq!(layer_name(&app), "Hero");

    // Locked layers never open the modal.
    app.project_model.active_composition_mut().layers[0].locked = true;
    app.handle_timeline_canvas_pointer(dbl_event(CanvasPointerPhase::Down, 100.0, 36.0));
    assert!(!app.layer_rename_open);
}
