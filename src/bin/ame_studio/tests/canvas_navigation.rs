use super::*;

#[test]
fn canvas_scroll_and_gesture_control_viewport_and_timeline() {
    use ame_ui::app::{CanvasGestureEvent, CanvasGestureKind, CanvasScrollEvent};
    use ame_ui::event::{KeyModifiers, TouchPhase};

    let mut app = KagariStudio::new().unwrap();
    app.zoom = "100%".to_owned();
    app.viewport_pan = [0.0, 0.0];

    assert!(app.on_canvas_scroll(
        "kagari.viewport",
        CanvasScrollEvent {
            x: 200.0,
            y: 150.0,
            delta_x: 12.0,
            delta_y: -8.0,
            modifiers: KeyModifiers::default(),
        },
    ));
    assert_eq!(app.viewport_pan, [12.0, -8.0]);

    assert!(app.on_canvas_scroll(
        "kagari.viewport",
        CanvasScrollEvent {
            x: 200.0,
            y: 150.0,
            delta_x: 0.0,
            delta_y: -160.0,
            modifiers: KeyModifiers {
                control: true,
                super_key: true,
                ..KeyModifiers::default()
            },
        },
    ));
    assert_eq!(app.zoom, "150%");

    assert!(app.on_canvas_gesture(
        "kagari.viewport",
        CanvasGestureEvent {
            x: 200.0,
            y: 150.0,
            gesture: CanvasGestureKind::Pinch {
                delta: 0.2,
                phase: TouchPhase::Moved,
            },
            modifiers: KeyModifiers::default(),
        },
    ));
    assert_eq!(app.zoom, "180%");

    app.timeline_width = 500.0;
    let initial_timeline_zoom = app.timeline_zoom;
    assert!(app.on_canvas_gesture(
        "kagari.timeline",
        CanvasGestureEvent {
            x: 250.0,
            y: 40.0,
            gesture: CanvasGestureKind::Pinch {
                delta: 0.5,
                phase: TouchPhase::Moved,
            },
            modifiers: KeyModifiers::default(),
        },
    ));
    assert!(app.timeline_zoom > initial_timeline_zoom);

    let zoom_before_graph = app.timeline_zoom;
    assert!(app.on_canvas_scroll(
        "kagari.graph",
        CanvasScrollEvent {
            x: 250.0,
            y: 80.0,
            delta_x: 0.0,
            delta_y: -120.0,
            modifiers: KeyModifiers {
                control: true,
                super_key: true,
                ..KeyModifiers::default()
            },
        },
    ));
    assert!(app.timeline_zoom > zoom_before_graph);

    assert!(app.on_canvas_scroll(
        "kagari.node_graph",
        CanvasScrollEvent {
            x: 120.0,
            y: 60.0,
            delta_x: 18.0,
            delta_y: -10.0,
            modifiers: KeyModifiers::default(),
        },
    ));
    assert_eq!(app.node_graph_pan, [18.0, -10.0]);
    assert!(app.on_canvas_scroll(
        "kagari.node_graph",
        CanvasScrollEvent {
            x: 120.0,
            y: 60.0,
            delta_x: 0.0,
            delta_y: -160.0,
            modifiers: KeyModifiers {
                control: true,
                super_key: true,
                ..KeyModifiers::default()
            },
        },
    ));
    assert!(app.node_graph_zoom > 1.0);

    let middle_pointer = |phase, x, y| CanvasPointerEvent {
        phase,
        kind: ame_ui::app::CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(ame_ui::event::PointerButton::Middle),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };

    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    let vp_before = app.viewport_pan;
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        middle_pointer(CanvasPointerPhase::Down, 100.0, 100.0)
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        middle_pointer(CanvasPointerPhase::Moved, 135.0, 120.0)
    ));
    assert_eq!(app.viewport_pan, [vp_before[0] + 35.0, vp_before[1] + 20.0]);
    let _ = app.on_canvas_pointer_event(
        "kagari.viewport",
        middle_pointer(CanvasPointerPhase::Up, 135.0, 120.0),
    );

    app.node_graph_bounds = Some((0.0, 0.0, 600.0, 120.0));
    let ng_before = app.node_graph_pan;
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        middle_pointer(CanvasPointerPhase::Down, 20.0, 20.0)
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        middle_pointer(CanvasPointerPhase::Moved, 60.0, 45.0)
    ));
    assert_eq!(
        app.node_graph_pan,
        [ng_before[0] + 40.0, ng_before[1] + 25.0]
    );
    let _ = app.on_canvas_pointer_event(
        "kagari.node_graph",
        middle_pointer(CanvasPointerPhase::Up, 60.0, 45.0),
    );

    app.graph_canvas_width = 400.0;
    app.timeline_zoom = 2.0;
    let g_start_before = app.timeline_start_frame;
    assert!(app.on_canvas_pointer_event(
        "kagari.graph",
        middle_pointer(CanvasPointerPhase::Down, 200.0, 40.0)
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.graph",
        middle_pointer(CanvasPointerPhase::Moved, 120.0, 40.0)
    ));
    assert!(app.timeline_start_frame > g_start_before);
    let _ = app.on_canvas_pointer_event(
        "kagari.graph",
        middle_pointer(CanvasPointerPhase::Up, 120.0, 40.0),
    );

    let tl_start_before = app.timeline_start_frame;
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        middle_pointer(CanvasPointerPhase::Down, 200.0, 40.0)
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        middle_pointer(CanvasPointerPhase::Moved, 260.0, 40.0)
    ));
    assert!(app.timeline_start_frame < tl_start_before);
    let _ = app.on_canvas_pointer_event(
        "kagari.timeline",
        middle_pointer(CanvasPointerPhase::Up, 260.0, 40.0),
    );

    assert!(app.on_canvas_scroll(
        "kagari.flowchart",
        CanvasScrollEvent {
            x: 100.0,
            y: 60.0,
            delta_x: 14.0,
            delta_y: -8.0,
            modifiers: KeyModifiers::default(),
        },
    ));
    assert_eq!(app.flowchart_pan, [14.0, -8.0]);
    assert!(app.on_canvas_scroll(
        "kagari.flowchart",
        CanvasScrollEvent {
            x: 100.0,
            y: 60.0,
            delta_x: 0.0,
            delta_y: -160.0,
            modifiers: KeyModifiers {
                control: true,
                super_key: true,
                ..KeyModifiers::default()
            },
        },
    ));
    assert!(app.flowchart_zoom > 1.0);
    let fc_before = app.flowchart_pan;
    assert!(app.on_canvas_pointer_event(
        "kagari.flowchart",
        middle_pointer(CanvasPointerPhase::Down, 40.0, 40.0)
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.flowchart",
        middle_pointer(CanvasPointerPhase::Moved, 75.0, 65.0)
    ));
    assert_eq!(
        app.flowchart_pan,
        [fc_before[0] + 35.0, fc_before[1] + 25.0]
    );
    let _ = app.on_canvas_pointer_event(
        "kagari.flowchart",
        middle_pointer(CanvasPointerPhase::Up, 75.0, 65.0),
    );
}
