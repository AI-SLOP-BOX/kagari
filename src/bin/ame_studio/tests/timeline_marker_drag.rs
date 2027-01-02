use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::timeline::TimelineMarker;

fn marker_event(phase: CanvasPointerPhase, x: f64) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y: 6.0,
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

fn setup_markers(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_zoom = 1.0;
    app.timeline_start_frame = 0.0;
    app.timeline_snap_enabled = false;
    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 300;
    comp.markers.clear();
    comp.markers.push(TimelineMarker {
        frame: 60,
        label: "Impact".to_owned(),
        color: [1.0, 0.4, 0.2],
    });
    comp.markers.push(TimelineMarker {
        frame: 240,
        label: "End".to_owned(),
        color: [0.2, 0.7, 1.0],
    });
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    app.sync_bindings_logged();
}

fn marker_frames(app: &KagariStudio) -> Vec<u32> {
    app.project_model
        .active_composition()
        .markers
        .iter()
        .map(|m| m.frame)
        .collect()
}

#[test]
fn dragging_comp_marker_moves_frame_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_markers(&mut app);
    assert_eq!(marker_frames(&app), [60, 240]);

    // Marker 60 on a 300-frame, 600px ruler sits at x = 120.
    assert!(app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Down, 120.0)));
    assert!(app.has_active_pointer_drag());
    assert_eq!(app.canvas_state_fingerprint("kagari.timeline"), None);
    assert_eq!(app.selected_marker_frame, Some(60));

    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Moved, 180.0));
    assert_eq!(marker_frames(&app), [90, 240]);
    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Moved, 300.0));
    assert_eq!(marker_frames(&app), [150, 240]);
    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Up, 300.0));

    assert!(!app.has_active_pointer_drag());
    assert_eq!(marker_frames(&app), [150, 240]);
    assert_eq!(app.selected_marker_frame, Some(150));
    assert_eq!(app.asset_status, "マーカーを移動しました: Impact");
    assert_eq!(app.history.undo_action_name(), Some("マーカーを移動"));

    invoke(&mut app, "undo_project", None);
    assert_eq!(marker_frames(&app), [60, 240]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Down, 120.0)));
    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Moved, 180.0));
    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Up, 180.0));
    assert_eq!(app.asset_status, "Moved marker: Impact");
    assert_eq!(app.history.undo_action_name(), Some("Move Marker"));
    drop(guard);
}

#[test]
fn marker_drag_snaps_to_playhead_and_escape_cancels() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_markers(&mut app);
    let baseline_action = app.history.undo_action_name().map(str::to_owned);
    app.timeline_snap_enabled = true;
    app.current_frame = 100; // x = 200

    // Drag marker 60 close to playhead (x=196 -> frame 98, snaps to 100).
    assert!(app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Down, 120.0)));
    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Moved, 196.0));
    assert_eq!(marker_frames(&app), [100, 240]);
    assert_eq!(app.timeline_snap_frame, Some(100));
    assert_eq!(app.selected_marker_frame, Some(100));

    // Escape cancels the whole gesture and restores the pre-drag frame.
    assert!(app.cancel_active_drag());
    assert_eq!(marker_frames(&app), [60, 240]);
    assert_eq!(app.history.undo_action_name().map(str::to_owned), baseline_action);
    assert!(app.asset_status.contains("キャンセル"));
    drop(guard);
}

fn setup_layer_markers(app: &mut KagariStudio, locked: bool) {
    setup_markers(app);
    let comp = app.project_model.active_composition_mut();
    comp.layers.clear();
    let mut layer = kagari_vfx::core::timeline::Layer::new(
        "s1".to_owned(),
        "A".to_owned(),
        kagari_vfx::core::timeline::LayerType::Solid { color: [0.5; 4] },
        300,
    );
    layer.locked = locked;
    layer.markers.push(TimelineMarker {
        frame: 60,
        label: "Beat".to_owned(),
        color: [0.2, 0.8, 0.5],
    });
    layer.markers.push(TimelineMarker {
        frame: 200,
        label: "Other".to_owned(),
        color: [0.8, 0.2, 0.5],
    });
    comp.layers.push(layer);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    app.sync_bindings_logged();
}

fn layer_marker_event(phase: CanvasPointerPhase, x: f64) -> CanvasPointerEvent {
    CanvasPointerEvent {
        y: 28.0, // row 0 marker pin (row_top=22, pin y=23..34)
        ..marker_event(phase, x)
    }
}

fn first_layer_marker_frames(app: &KagariStudio) -> Vec<u32> {
    app.project_model
        .active_composition()
        .layers
        .first()
        .map(|layer| layer.markers.iter().map(|m| m.frame).collect())
        .unwrap_or_default()
}

#[test]
fn dragging_layer_marker_moves_frame_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_layer_markers(&mut app, false);
    assert_eq!(first_layer_marker_frames(&app), [60, 200]);

    assert!(app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Down, 120.0)));
    assert!(app.has_active_pointer_drag());
    assert_eq!(app.canvas_state_fingerprint("kagari.timeline"), None);
    assert_eq!(app.selected_layer_marker_frame, Some(60));
    assert_eq!(app.current_frame, 60);

    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Moved, 180.0));
    assert_eq!(first_layer_marker_frames(&app), [90, 200]);
    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Moved, 300.0));
    assert_eq!(first_layer_marker_frames(&app), [150, 200]);
    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Up, 300.0));

    assert!(!app.has_active_pointer_drag());
    assert_eq!(first_layer_marker_frames(&app), [150, 200]);
    assert_eq!(app.selected_layer_marker_frame, Some(150));
    assert_eq!(app.asset_status, "レイヤーマーカーを移動しました: Beat");
    assert_eq!(app.history.undo_action_name(), Some("レイヤーマーカーを移動"));

    invoke(&mut app, "undo_project", None);
    assert_eq!(first_layer_marker_frames(&app), [60, 200]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Down, 120.0)));
    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Moved, 180.0));
    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Up, 180.0));
    assert_eq!(app.asset_status, "Moved layer marker: Beat");
    assert_eq!(app.history.undo_action_name(), Some("Move Layer Marker"));
    drop(guard);
}

#[test]
fn layer_marker_drag_respects_lock_and_cannot_collide() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_layer_markers(&mut app, true);
    let baseline = app.history.undo_action_name().map(str::to_owned);

    // Locked layer: pin click still selects the marker but never starts a drag.
    assert!(app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Down, 120.0)));
    assert!(!app.has_active_pointer_drag());
    assert_eq!(app.selected_layer_marker_frame, Some(60));
    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Moved, 300.0));
    assert_eq!(first_layer_marker_frames(&app), [60, 200]);
    app.handle_timeline_canvas_pointer(layer_marker_event(CanvasPointerPhase::Up, 300.0));
    assert_eq!(app.history.undo_action_name().map(str::to_owned), baseline);

    // Unlock, then drag onto the other marker's frame: collision is rejected.
    app.project_model.active_composition_mut().layers[0].locked = false;
    assert!(app.begin_timeline_layer_marker_drag("s1", 120.0, 60));
    app.update_timeline_marker_drag(400.0); // frame 200, occupied
    assert_eq!(first_layer_marker_frames(&app), [60, 200]);
    assert!(app.cancel_active_drag());
    assert_eq!(first_layer_marker_frames(&app), [60, 200]);
    drop(guard);
}

#[test]
fn comp_marker_drag_cannot_collide_with_another_marker() {
    let mut app = KagariStudio::new().expect("studio");
    setup_markers(&mut app);

    assert!(app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Down, 120.0)));
    app.update_timeline_marker_drag(480.0); // frame 240, occupied by "End"
    assert_eq!(marker_frames(&app), [60, 240]);
    app.handle_timeline_canvas_pointer(marker_event(CanvasPointerPhase::Up, 480.0));
    assert_eq!(marker_frames(&app), [60, 240]);
}
