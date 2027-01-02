use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::timeline::{Layer, LayerType, TimelineMarker};

fn pointer(phase: CanvasPointerPhase, x: f64, y: f64) -> CanvasPointerEvent {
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
    app.timeline_zoom = 1.0;
    app.timeline_start_frame = 0.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_snap_enabled = true;
    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 300;
    comp.markers.clear();
    comp.markers.push(TimelineMarker {
        frame: 60,
        label: "Impact".to_owned(),
        color: [1.0, 0.4, 0.2],
    });
    comp.layers.clear();
    let mut layer = Layer::new(
        "l1".to_owned(),
        "Clip A".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        300,
    );
    layer.in_frame = 20;
    layer.out_frame = 100;
    layer.markers.push(TimelineMarker {
        frame: 150,
        label: "Layer Beat".to_owned(),
        color: [0.2, 0.8, 0.5],
    });
    comp.layers.push(layer);
    app.selected_layer_id = Some("l1".to_owned());
    app.history.commit(app.project_model.clone());
    app.sync_bindings_logged();
    app.project_is_dirty = false;
}

#[test]
fn clip_trim_and_shift_scrub_snap_to_layer_markers() {
    let mut app = KagariStudio::new().expect("studio");
    setup(&mut app);

    // Clip end starts at frame 100 (x = 200); drag to x = 298 (frame 149),
    // which must snap to the layer marker at frame 150.
    assert!(app.handle_timeline_canvas_pointer(pointer(CanvasPointerPhase::Down, 200.0, 30.0)));
    assert!(matches!(app.timeline_clip_drag.as_ref().map(|d| d.mode), Some(TimelineClipDragMode::TrimEnd)));
    app.handle_timeline_canvas_pointer(pointer(CanvasPointerPhase::Moved, 298.0, 30.0));
    assert_eq!(app.project_model.active_composition().layers[0].out_frame, 150);
    assert_eq!(app.timeline_snap_frame, Some(150));
    app.handle_timeline_canvas_pointer(pointer(CanvasPointerPhase::Up, 298.0, 30.0));

    // Shift-scrub near the same layer marker also snaps to it.
    app.current_frame = 10;
    assert_eq!(app.snap_playhead_frame_to_timeline(148), Some(150));
}

#[test]
fn comp_marker_drag_snaps_to_other_layers_marker() {
    let mut app = KagariStudio::new().expect("studio");
    setup(&mut app);

    // Composition marker at frame 60 (x = 120) dragged toward frame 149 must
    // snap to the layer marker at frame 150 rather than stopping at 149.
    assert!(app.handle_timeline_canvas_pointer(pointer(CanvasPointerPhase::Down, 120.0, 6.0)));
    app.handle_timeline_canvas_pointer(pointer(CanvasPointerPhase::Moved, 298.0, 6.0));
    assert_eq!(app.timeline_snap_frame, Some(150));
    assert_eq!(app.project_model.active_composition().markers[0].frame, 150);
}

#[test]
fn nearest_timeline_snap_honors_distance_and_max_frame() {
    let points = [20, 60, 150, 240];
    assert_eq!(nearest_timeline_snap(&points, 148, 3, 299), Some(150));
    assert_eq!(nearest_timeline_snap(&points, 140, 3, 299), None);
    assert_eq!(nearest_timeline_snap(&points, 240, 3, 200), None);
    assert_eq!(nearest_timeline_snap(&points, 62, 3, 299), Some(60));
}
