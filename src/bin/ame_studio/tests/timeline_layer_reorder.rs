use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::timeline::LayerType;

fn alt_event(phase: CanvasPointerPhase, x: f64, y: f64) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers { alt: true, ..KeyModifiers::default() },
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

fn setup_three_layers(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    let comp = app.project_model.active_composition_mut();
    comp.layers.clear();
    for (id, name) in [("s1", "A"), ("s2", "B"), ("s3", "C")] {
        comp.layers.push(kagari_vfx::core::timeline::Layer::new(
            id.to_owned(),
            name.to_owned(),
            LayerType::Solid { color: [0.5; 4] },
            300,
        ));
    }
    app.sync_bindings_logged();
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn layer_ids(app: &KagariStudio) -> Vec<String> {
    app.project_model.active_composition().layers.iter().map(|l| l.id.clone()).collect()
}

#[test]
fn alt_drag_reorders_timeline_layers_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_three_layers(&mut app);
    assert_eq!(layer_ids(&app), ["s1", "s2", "s3"]);

    // Row 0 center is y = 22 + 14 = 36; row 2 center is y = 22 + 2 * 28 + 14 = 92.
    assert!(app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Down, 300.0, 36.0)));
    assert!(app.has_active_pointer_drag());
    assert_eq!(app.canvas_state_fingerprint("kagari.timeline"), None);
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Moved, 300.0, 64.0));
    assert_eq!(layer_ids(&app), ["s2", "s1", "s3"]);
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Moved, 300.0, 92.0));
    assert_eq!(layer_ids(&app), ["s2", "s3", "s1"]);
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Up, 300.0, 92.0));
    assert!(!app.has_active_pointer_drag());
    assert_eq!(app.asset_status, "レイヤー順を変更しました: A");
    assert_eq!(app.history.undo_action_name(), Some("レイヤー順を変更"));

    invoke(&mut app, "undo_project", None);
    assert_eq!(layer_ids(&app), ["s1", "s2", "s3"]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Down, 300.0, 36.0)));
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Moved, 300.0, 92.0));
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Up, 300.0, 92.0));
    assert_eq!(app.asset_status, "Reordered layers: A");
    assert_eq!(app.history.undo_action_name(), Some("Reordered Layers"));
    drop(guard);
}

#[test]
fn alt_drag_reorder_respects_locked_layers_and_escape_cancels() {
    let mut app = KagariStudio::new().expect("studio");
    setup_three_layers(&mut app);
    app.project_model.active_composition_mut().layers[1].locked = true;

    // Cannot drag A across locked B.
    assert!(app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Down, 300.0, 36.0)));
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Moved, 300.0, 92.0));
    assert_eq!(layer_ids(&app), ["s1", "s2", "s3"]);
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Up, 300.0, 92.0));

    // Unlock and start a real drag, then cancel with Escape semantics.
    app.project_model.active_composition_mut().layers[1].locked = false;
    assert!(app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Down, 300.0, 36.0)));
    app.handle_timeline_canvas_pointer(alt_event(CanvasPointerPhase::Moved, 300.0, 92.0));
    assert_eq!(layer_ids(&app), ["s2", "s3", "s1"]);
    assert!(app.cancel_active_drag());
    assert_eq!(layer_ids(&app), ["s1", "s2", "s3"]);
    assert!(!app.has_active_pointer_drag());
    assert!(!app.project_is_dirty);
    assert_eq!(app.asset_status, "ドラッグをキャンセルしました");
}

fn modified_event(phase: CanvasPointerPhase, y: f64, shift: bool, primary: bool) -> CanvasPointerEvent {
    let mut ev = alt_event(phase, 300.0, y);
    ev.modifiers = KeyModifiers { shift, control: primary, ..KeyModifiers::default() };
    ev
}

#[test]
fn shift_click_selects_contiguous_layer_range_and_primary_click_toggles() {
    let mut app = KagariStudio::new().expect("studio");
    setup_three_layers(&mut app);

    // Plain click on row 0 sets the range anchor to s1.
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Down, 36.0, false, false));
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Up, 36.0, false, false));
    assert_eq!(app.layer_range_anchor.as_deref(), Some("s1"));

    // Shift+click on row 2 selects s1..s3 contiguously.
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Down, 92.0, true, false));
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Up, 92.0, true, false));
    assert_eq!(app.align_selected_layer_ids.len(), 3);
    assert_eq!(app.selected_layer_id.as_deref(), Some("s3"));

    // Shift+click back on row 1 shrinks the range to s1..s2.
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Down, 64.0, true, false));
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Up, 64.0, true, false));
    assert_eq!(app.align_selected_layer_ids, ["s1", "s2"].into_iter().map(str::to_owned).collect());

    // Cmd/Ctrl+click on row 2 toggles s3 into the selection.
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Down, 92.0, false, true));
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Up, 92.0, false, true));
    assert_eq!(app.align_selected_layer_ids.len(), 3);

    // Escape clears selection and the range anchor.
    app.clear_editor_selection();
    assert!(app.align_selected_layer_ids.is_empty());
    assert_eq!(app.layer_range_anchor, None);

    // Shift+click with no prior plain-click anchor falls back to the current
    // selected layer as the range anchor (e.g. after paste/duplicate).
    app.selected_layer_id = Some("s2".to_owned());
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Down, 36.0, true, false));
    app.handle_timeline_canvas_pointer(modified_event(CanvasPointerPhase::Up, 36.0, true, false));
    assert_eq!(app.align_selected_layer_ids, ["s1", "s2"].into_iter().map(str::to_owned).collect());
    assert_eq!(app.selected_layer_id.as_deref(), Some("s1"));
    assert_eq!(app.layer_range_anchor.as_deref(), Some("s2"));
}
