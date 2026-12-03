use super::*;
use ame_ui::app::{App, CanvasKeyEvent, CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use ame_ui::CursorIcon;
use kagari_vfx::core::timeline::{Animatable, LayerType};

fn mouse_event(
    phase: CanvasPointerPhase,
    x: f64,
    y: f64,
    click_count: u32,
    modifiers: KeyModifiers,
) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers,
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

fn key_event(key: &str, modifiers: KeyModifiers) -> CanvasKeyEvent {
    CanvasKeyEvent {
        key: key.to_owned(),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn shape_corner_scale_and_rotation_gizmo_with_shift_snap_and_degree_sync() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Selection";
    app.add_shape_at([400.0, 300.0]);
    let shape_id = app.selected_layer_id.clone().expect("shape layer selected");

    // Verify Inspector degree sync does not multiply by 57.3x (180/pi bug).
    if let Some(layer) = app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|l| l.id == shape_id)
    {
        layer.transform.rotation = Animatable::new_constant(-18.0);
    }
    app.sync_selected_layer_controls();
    assert!(
        (app.rotation_degrees - (-18.0)).abs() < 1e-4,
        "expected rotation_degrees == -18.0, got {}",
        app.rotation_degrees
    );
    app.rotation_degrees = 0.0;
    app.apply_selected_transform_controls();
    let stored = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == shape_id)
        .unwrap()
        .transform
        .rotation
        .evaluate(app.current_frame);
    assert!((stored - 0.0).abs() < 1e-4);

    // Shape corners must center around anchor rather than treating anchor as top-left.
    let gizmo = {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == shape_id).unwrap();
        compute_layer_screen_gizmo(comp, layer, app.current_frame, (0.0, 0.0, 1.0, 1.0))
    };
    let avg_x: f64 = gizmo.corners.iter().map(|c| c.0).sum::<f64>() / 4.0;
    let avg_y: f64 = gizmo.corners.iter().map(|c| c.1).sum::<f64>() / 4.0;
    assert!((avg_x - gizmo.anchor.0).abs() < 1.0);
    assert!((avg_y - gizmo.anchor.1).abs() < 1.0);

    // Cursor icons reflect corner scale handle vs top rotation handle.
    assert_eq!(
        app.hovered_viewport_cursor(gizmo.corners[0].0, gizmo.corners[0].1),
        CursorIcon::NwseResize
    );
    assert_eq!(
        app.hovered_viewport_cursor(gizmo.rotation_handle.0, gizmo.rotation_handle.1),
        CursorIcon::Crosshair
    );

    // Drag rotation handle clockwise ~48 deg with Shift pressed -> snaps to 45 deg, single Undo.
    let mut shift = KeyModifiers::default();
    shift.shift = true;
    let rx = gizmo.anchor.0 + 100.0 * (48.0_f64.to_radians()).sin();
    let ry = gizmo.anchor.1 - 100.0 * (48.0_f64.to_radians()).cos();
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            1,
            KeyModifiers::default(),
        ),
    ));
    assert!(app.viewport_rotation_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Moved, rx, ry, 1, shift),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, rx, ry, 1, shift),
    ));
    assert!(app.viewport_rotation_drag.is_none());

    let snapped = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == shape_id)
        .unwrap()
        .transform
        .rotation
        .evaluate(app.current_frame);
    assert!(
        (snapped - 45.0).abs() < 1e-3,
        "expected Shift-snapped rotation near 45 deg, got {snapped}"
    );
    assert!((app.rotation_degrees - 45.0).abs() < 1e-3);

    // Single Undo restores pre-drag rotation (0 deg).
    app.undo_project();
    let undone = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == shape_id)
        .unwrap()
        .transform
        .rotation
        .evaluate(app.current_frame);
    assert!((undone - 0.0).abs() < 1e-3);
}

#[test]
fn viewport_inline_text_supports_cursor_arrows_selection_ctrl_a_and_double_click() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Text";
    app.add_text_at([300.0, 200.0]);
    let text_id = app.selected_layer_id.clone().expect("text layer created");
    assert!(app.viewport_text_editing);

    // Select all (Primary+a) works across macOS (logo) and Linux/Windows (ctrl).
    let primary = KeyModifiers {
        control: true,
        super_key: true,
        ..KeyModifiers::default()
    };
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };

    assert!(app.on_canvas_key_event("kagari.viewport", key_event("a", primary)));
    for ch in ["a", "b", "c", "d", "e"] {
        assert!(app.on_canvas_key_event("kagari.viewport", key_event(ch, KeyModifiers::default())));
    }
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(ArrowLeft)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(ArrowLeft)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(ArrowRight)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event("kagari.viewport", key_event("X", KeyModifiers::default())));
    assert!(app.on_canvas_key_event("kagari.viewport", key_event("Named(ArrowLeft)", shift)));
    assert!(app.on_canvas_key_event("kagari.viewport", key_event("Named(ArrowLeft)", shift)));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(Backspace)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(Home)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(Delete)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(End)", KeyModifiers::default()),
    ));
    assert!(app.on_canvas_key_event("kagari.viewport", key_event("!", KeyModifiers::default())));

    let current_text = || {
        app.project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == text_id)
            .and_then(|l| match &l.layer_type {
                LayerType::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(current_text(), "bce!");

    // Escape finishes editing, then double-click with Selection tool re-enters inline edit.
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(Escape)", KeyModifiers::default()),
    ));
    assert!(!app.viewport_text_editing);
    app.selected_tool = "Selection";
    app.selected_layer_id = None;

    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 310.0, 200.0, 2, KeyModifiers::default()),
    ));
    assert_eq!(app.selected_layer_id.as_deref(), Some(text_id.as_str()));
    assert!(app.viewport_text_editing);
}

#[test]
fn pen_tool_multi_point_bezier_tangent_drag_and_closed_shape_commit() {
    use kagari_vfx::core::timeline::ShapeType;

    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Pen";
    let base_count = app.project_model.active_composition().layers.len();

    // Point 0 click
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 100.0, 100.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 100.0, 100.0, 1, KeyModifiers::default()),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 1);

    // Point 1 click & drag tangent handle (+40, +40)
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 250.0, 100.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Moved, 290.0, 140.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 290.0, 140.0, 1, KeyModifiers::default()),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 2);

    // Point 2 click, then Backspace undo point 2, then re-place point 2
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 180.0, 260.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 180.0, 260.0, 1, KeyModifiers::default()),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 3);
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(Backspace)", KeyModifiers::default()),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 2);
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 200.0, 260.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 200.0, 260.0, 1, KeyModifiers::default()),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 3);

    // Click near Point 0 (within 12px) closes path and commits FreeformBezier layer
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 102.0, 102.0, 1, KeyModifiers::default()),
    ));
    assert!(app.viewport_pen_nodes.is_empty());
    let layers = &app.project_model.active_composition().layers;
    assert_eq!(layers.len(), base_count + 1);
    let created = layers.last().unwrap();
    match &created.layer_type {
        LayerType::Shape {
            shape_type: ShapeType::FreeformBezier {
                points,
                tangents,
                closed,
            },
            ..
        } => {
            assert!(*closed);
            assert_eq!(points.len(), 3);
            assert_eq!(tangents[1].1, [40.0, 40.0]);
            assert_eq!(tangents[1].0, [-40.0, -40.0]);
        }
        other => panic!("expected FreeformBezier shape, got {other:?}"),
    }
}

#[test]
fn rotated_text_layer_and_real_font_metrics_support_double_click_edit() {
    let (line_h, pos) = kagari_vfx::core::font_rasterizer::with_font_rasterizer(|fr| {
        fr.measure_text_cursor_positions("Inter", "iW\nあ", 40.0, 0.0, 1.2)
    });
    assert!((line_h - 48.0).abs() < 1e-3);
    assert_eq!(pos.len(), 5);
    assert_eq!(pos[0], (0, 0.0));
    assert_eq!(pos[3], (1, 0.0));
    assert!(pos[4].1 > 0.0);

    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Text";
    app.add_text_at([400.0, 300.0]);
    let text_id = app.selected_layer_id.clone().unwrap();
    if let Some(layer) = app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|l| l.id == text_id)
    {
        layer.transform.rotation = Animatable::new_constant(45.0);
    }
    app.end_viewport_text_edit();
    app.selected_tool = "Selection";
    app.selected_layer_id = None;

    // Double-click along the 45-degree rotated baseline (+30, +30) hits the rotated text layer.
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 428.0, 328.0, 2, KeyModifiers::default()),
    ));
    assert_eq!(app.selected_layer_id.as_deref(), Some(text_id.as_str()));
    assert!(app.viewport_text_editing);
}

#[test]
fn timeline_expandable_property_rows_toggle_keyframe_and_retime_drag() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.timeline_width = 600.0;
    app.timeline_canvas_height = 300.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;
    app.timeline_start_frame = 0.0;
    app.current_frame = 0;
    app.add_shape_at([400.0, 300.0]);

    let layers = app.timeline_layers();
    let target_id = layers[0].id.clone();
    app.selected_layer_id = Some(target_id.clone());

    // Expand property rows on row 0 via left disclosure triangle click (y = 22 + 14 = 36, x = 10)
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 10.0, 36.0, 1, KeyModifiers::default()),
    ));
    assert!(app.expanded_timeline_layers.contains(&target_id));

    // Property rows under layer 0: Position (0..20 -> +50..70), Anchor (+70..90), Scale (+90..110), Rotation (+110..130)
    // Click left diamond toggle on Rotation row (y = 22 + 28 + 3*20 + 10 = 120, x = 12)
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 12.0, 120.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Up, 12.0, 120.0, 1, KeyModifiers::default()),
    ));
    let kfs_before = {
        let layer = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == target_id)
            .unwrap();
        layer_prop_keyframes(layer, TimelinePropKind::Rotation)
    };
    assert!(kfs_before.contains(&0));

    // Drag the frame-0 Rotation diamond to target frame 15
    let duration = app.project_model.active_composition().duration_frames.max(1);
    let target_x = 600.0 * (15.0 / f64::from(duration));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 0.0, 120.0, 1, KeyModifiers::default()),
    ));
    assert!(app.timeline_prop_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Moved, target_x, 120.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Up, target_x, 120.0, 1, KeyModifiers::default()),
    ));
    assert!(app.timeline_prop_drag.is_none());

    let kfs_after = {
        let layer = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == target_id)
            .unwrap();
        layer_prop_keyframes(layer, TimelinePropKind::Rotation)
    };
    assert!(kfs_after.contains(&15));
}

#[test]
fn locked_pointer_camera_orbit_uses_raw_deltas_for_infinite_drag() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    let initial_yaw = app
        .project_model
        .active_composition()
        .resolve_camera()
        .transform
        .rotation
        .evaluate(0)[1];

    let alt = KeyModifiers {
        alt: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 200.0, 200.0, 1, alt),
    ));
    let mut locked_move = mouse_event(CanvasPointerPhase::Moved, 200.0, 200.0, 1, alt);
    locked_move.locked = true;
    locked_move.delta_x = 125.0;
    locked_move.delta_y = 0.0;
    assert!(app.on_canvas_pointer_event("kagari.viewport", locked_move));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 200.0, 200.0, 1, alt),
    ));

    let next_yaw = app
        .project_model
        .active_composition()
        .resolve_camera()
        .transform
        .rotation
        .evaluate(0)[1];
    assert!(
        (next_yaw - (initial_yaw + 125.0 * 0.4)).abs() < 1e-3,
        "locked delta_x must orbit camera even when x/y stay clamped"
    );
}

#[test]
fn selected_bezier_shape_anchor_and_tangent_handles_drag_in_viewport() {
    use kagari_vfx::core::timeline::ShapeType;

    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Pen";

    // Create 3-point closed bezier with an initial out_tangent at vertex 1: [40, 40]
    for (x, y) in [(100.0, 100.0)] {
        app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Down, x, y, 1, KeyModifiers::default()));
        app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Up, x, y, 1, KeyModifiers::default()));
    }
    app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Down, 250.0, 100.0, 1, KeyModifiers::default()));
    app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Moved, 290.0, 140.0, 1, KeyModifiers::default()));
    app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Up, 290.0, 140.0, 1, KeyModifiers::default()));
    app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Down, 200.0, 260.0, 1, KeyModifiers::default()));
    app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Up, 200.0, 260.0, 1, KeyModifiers::default()));
    app.on_canvas_pointer_event("kagari.viewport", mouse_event(CanvasPointerPhase::Down, 101.0, 101.0, 1, KeyModifiers::default()));

    let shape_id = app.selected_layer_id.clone().expect("created bezier layer");
    app.selected_tool = "Selection";

    // Drag vertex 1's out_tangent handle from (290, 140) to (320, 160)
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 290.0, 140.0, 1, KeyModifiers::default()),
    ));
    assert!(app.bezier_shape_vertex_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Moved, 320.0, 160.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 320.0, 160.0, 1, KeyModifiers::default()),
    ));
    assert!(app.bezier_shape_vertex_drag.is_none());

    // Drag vertex 2's anchor from (200, 260) to (220, 300)
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 200.0, 260.0, 1, KeyModifiers::default()),
    ));
    assert!(app.bezier_shape_vertex_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Moved, 220.0, 300.0, 1, KeyModifiers::default()),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 220.0, 300.0, 1, KeyModifiers::default()),
    ));

    let comp = app.project_model.active_composition();
    let layer = comp.layers.iter().find(|l| l.id == shape_id).unwrap();
    match &layer.layer_type {
        LayerType::Shape {
            shape_type: ShapeType::FreeformBezier { points, tangents, .. },
            ..
        } => {
            assert!((tangents[1].1[0] - 70.0).abs() < 1e-2);
            assert!((tangents[1].1[1] - 60.0).abs() < 1e-2);
            assert!((points[2][0] - 120.0).abs() < 1e-2);
            assert!((points[2][1] - 200.0).abs() < 1e-2);
        }
        other => panic!("expected FreeformBezier, got {other:?}"),
    }

    // Undo restores vertex 2 anchor in a single step
    app.undo_project();
    let comp_undo = app.project_model.active_composition();
    let layer_undo = comp_undo.layers.iter().find(|l| l.id == shape_id).unwrap();
    match &layer_undo.layer_type {
        LayerType::Shape {
            shape_type: ShapeType::FreeformBezier { points, .. },
            ..
        } => {
            assert!((points[2][0] - 100.0).abs() < 1e-2);
            assert!((points[2][1] - 160.0).abs() < 1e-2);
        }
        _ => unreachable!(),
    }
}

#[test]
fn editor_shortcuts_copy_paste_duplicate_and_bulk_delete_layers() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_canvas_height = 240.0;
    app.add_shape_at([300.0, 200.0]);
    let base_count = app.project_model.active_composition().layers.len();
    let first_id = app.selected_layer_id.clone().unwrap();

    let primary = KeyModifiers {
        control: true,
        super_key: true,
        ..KeyModifiers::default()
    };
    let send_key = |app: &mut AfterEffectsStudio, key: &str, modifiers: KeyModifiers| {
        app.on_event(&AmeEvent::Key {
            key: key.to_owned(),
            pressed: true,
            repeat: false,
            modifiers,
        });
    };

    send_key(&mut app, "c", primary);
    assert!(app.copied_layer.is_some());
    send_key(&mut app, "v", primary);
    assert_eq!(app.project_model.active_composition().layers.len(), base_count + 1);
    let pasted_id = app.selected_layer_id.clone().unwrap();
    assert_ne!(pasted_id, first_id);

    send_key(&mut app, "d", primary);
    assert_eq!(app.project_model.active_composition().layers.len(), base_count + 2);

    // Shift-click on row 0 in timeline to multi-select first_id alongside current selection, then Delete both
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 40.0, 36.0, 1, shift),
    ));
    assert!(app.align_selected_layer_ids.len() >= 2);
    send_key(&mut app, "Named(Delete)", KeyModifiers::default());
    assert_eq!(app.project_model.active_composition().layers.len(), base_count);
}

#[test]
fn expanded_timeline_scroll_allows_scrolling_to_bottom_property_rows() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.screen = Screen::Editor;
    for i in 0..5 {
        app.add_shape_at([200.0 + f64::from(i) * 20.0, 200.0]);
        if i < 4 {
            if let Some(id) = app.selected_layer_id.clone() {
                app.expanded_timeline_layers.insert(id);
            }
        }
    }
    let max_scroll = app.timeline_max_vertical_scroll(180.0);
    let clamped = 300.0_f64.clamp(0.0, max_scroll);
    assert!(
        clamped > 200.0,
        "expanded timeline scroll should allow scrolling past collapsed height: max={max_scroll}"
    );
}

#[test]
fn studio_git_panel_init_commit_branch_and_restore_flow() {
    let dir = std::env::temp_dir().join(format!("kagari_studio_git_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut app = AfterEffectsStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.project_dir = dir.to_string_lossy().into_owned();
    app.project_file_path = Some(dir.join("studio_proj.json"));

    invoke(&mut app, "git_init_repo", None);
    assert!(app.git_repo_status.initialized);
    assert!(dir.join(".gitignore").exists());

    app.git_commit_message = "ベース版".to_owned();
    invoke(&mut app, "git_commit_checkpoint", None);
    assert_eq!(app.git_repo_status.commits.len(), 1);
    let first_hash = app.git_repo_status.commits[0].hash.clone();

    app.add_shape_at([320.0, 240.0]);
    let with_shape_count = app.project_model.active_composition().layers.len();
    app.refresh_git_status();
    assert!(!app.git_repo_status.diff_summary.is_empty());

    app.git_commit_message = "シェイプ追加".to_owned();
    invoke(&mut app, "git_commit_checkpoint", None);
    assert_eq!(app.git_repo_status.commits.len(), 2);

    app.git_branch_input = "client-v2".to_owned();
    invoke(&mut app, "git_switch_branch", None);
    assert_eq!(app.git_repo_status.branch, "client-v2");

    app.git_restore_commit(&first_hash);
    assert!(app.project_model.active_composition().layers.len() < with_shape_count);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ram_preview_bar_tracks_cached_frames_and_collect_files_action_packages_media() {
    let dir = std::env::temp_dir().join(format!("kagari_ram_collect_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let media_file = dir.join("clip_bg.png");
    std::fs::write(&media_file, b"PNG_DATA").unwrap();

    let mut app = AfterEffectsStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.project_dir = dir.join("bundle").to_string_lossy().into_owned();
    app.project_file_path = Some(dir.join("bundle/project.json"));
    app.project_model.active_composition_mut().layers.push(
        kagari_vfx::core::timeline::Layer::new(
            "l_bg".to_owned(),
            "BG".to_owned(),
            kagari_vfx::core::timeline::LayerType::Image {
                path: media_file.to_string_lossy().into_owned(),
            },
            120,
        ),
    );

    invoke(&mut app, "collect_project_files", None);
    assert!(dir.join("bundle/footage/clip_bg.png").exists());
    assert!(app.git_status_feedback.contains("1件コピー"));

    // Verify RAM preview bar scheduler picks next uncached frame and draw emits commands
    app.background_render = true;
    app.current_frame = 0;
    let next = app.next_background_ram_preview_frame();
    assert_eq!(next, Some(1));
    let mut scene = vello::Scene::new();
    draw_timeline_ram_cache_bar(&mut scene, 0.0, 0.0, 600.0, 120, 0.0, 120.0, &[0, 1, 2, 10]);
    assert!(!scene.encoding().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn canvas_accessibility_items_and_dock_rearrangement_work() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.timeline_width = 800.0;
    invoke(&mut app, "add_shape_layer", None);
    let shape_id = app.selected_layer_id.clone().unwrap();

    let vp_items = app.canvas_accessibility_items("kagari.viewport");
    assert!(
        vp_items
            .iter()
            .any(|item| item.action.as_deref() == Some(&format!("select_layer_id:{shape_id}"))),
        "viewport accessibility items should expose select_layer_id action"
    );
    assert!(
        vp_items
            .iter()
            .any(|item| item.label.contains("Rotation") && item.action.is_some()),
        "selected layer should expose interactive rotation handle item"
    );

    let tl_items = app.canvas_accessibility_items("kagari.timeline");
    assert!(
        tl_items
            .iter()
            .any(|item| item.action.as_deref() == Some(&format!("select_layer_id:{shape_id}"))),
        "timeline accessibility items should expose select_layer_id action"
    );

    let gizmo = {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == shape_id).unwrap();
        compute_layer_screen_gizmo(comp, layer, app.current_frame, (0.0, 0.0, 1.0, 1.0))
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Moved,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            0,
            KeyModifiers::default(),
        ),
    ));
    let hovered_items = app.canvas_accessibility_items("kagari.viewport");
    assert!(
        hovered_items.iter().any(|item| {
            item.label.contains("Rotation")
                && item.tooltip.as_deref().is_some_and(|tip| tip.starts_with("Rotation "))
        }),
        "hovering rotation handle should keep a tooltip-bearing Rotation accessibility item"
    );
    assert_eq!(
        app.viewport_hover_pos,
        Some([gizmo.rotation_handle.0, gizmo.rotation_handle.1]),
        "hover position should follow the rotation handle after a Moved event"
    );
    assert!(!app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Leave,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            0,
            KeyModifiers::default(),
        ),
    ));
    assert_eq!(app.viewport_hover_pos, None, "Leave should clear hover");
    assert!(!app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Enter,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            0,
            KeyModifiers::default(),
        ),
    ));
    assert_eq!(
        app.viewport_hover_pos,
        Some([gizmo.rotation_handle.0, gizmo.rotation_handle.1]),
        "Enter should restore hover without starting a drag"
    );

    app.selected_layer_id = None;
    invoke(&mut app, &format!("select_layer_id:{shape_id}"), None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(shape_id.as_str()));

    assert!(!app.dock_swap_sides);
    assert!(!app.dock_timeline_top);
    assert_eq!(app.dock_left_panel, "project");
    assert_eq!(app.dock_right_panel, "properties");
    invoke(&mut app, "dock_toggle_swap_sides", None);
    assert!(app.dock_swap_sides);
    invoke(&mut app, "dock_toggle_timeline_top", None);
    assert!(app.dock_timeline_top);
    invoke(&mut app, "dock_left_scene", None);
    assert_eq!(app.dock_left_panel, "scene");
    invoke(&mut app, "dock_right_effects", None);
    assert_eq!(app.dock_right_panel, "effects");
    invoke(&mut app, "dock_right_color", None);
    assert_eq!(app.dock_right_panel, "color");
    invoke(&mut app, "dock_reset_layout", None);
    assert!(!app.dock_swap_sides);
    assert!(!app.dock_timeline_top);
    assert_eq!(app.dock_left_panel, "project");
    assert_eq!(app.dock_right_panel, "properties");
}
