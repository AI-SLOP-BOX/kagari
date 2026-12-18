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
    let mut app = KagariStudio::new().unwrap();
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
    let shift = KeyModifiers {
        shift: true,
        ..Default::default()
    };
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
    let mut app = KagariStudio::new().unwrap();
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
        mouse_event(
            CanvasPointerPhase::Down,
            310.0,
            200.0,
            2,
            KeyModifiers::default()
        ),
    ));
    assert_eq!(app.selected_layer_id.as_deref(), Some(text_id.as_str()));
    assert!(app.viewport_text_editing);
}

#[test]
fn pen_tool_multi_point_bezier_tangent_drag_and_closed_shape_commit() {
    use kagari_vfx::core::timeline::ShapeType;

    let mut app = KagariStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Pen";
    let base_count = app.project_model.active_composition().layers.len();

    // Point 0 click
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            100.0,
            100.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            100.0,
            100.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 1);

    // Point 1 click & drag tangent handle (+40, +40)
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            250.0,
            100.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Moved,
            290.0,
            140.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            290.0,
            140.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 2);

    // Point 2 click, then Backspace undo point 2, then re-place point 2
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            180.0,
            260.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            180.0,
            260.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 3);
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        key_event("Named(Backspace)", KeyModifiers::default()),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 2);
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            200.0,
            260.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            200.0,
            260.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert_eq!(app.viewport_pen_nodes.len(), 3);

    // Click near Point 0 (within 12px) closes path and commits FreeformBezier layer
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            102.0,
            102.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.viewport_pen_nodes.is_empty());
    let layers = &app.project_model.active_composition().layers;
    assert_eq!(layers.len(), base_count + 1);
    let created = layers.last().unwrap();
    match &created.layer_type {
        LayerType::Shape {
            shape_type:
                ShapeType::FreeformBezier {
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

    let mut app = KagariStudio::new().unwrap();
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
        mouse_event(
            CanvasPointerPhase::Down,
            428.0,
            328.0,
            2,
            KeyModifiers::default()
        ),
    ));
    assert_eq!(app.selected_layer_id.as_deref(), Some(text_id.as_str()));
    assert!(app.viewport_text_editing);
}

#[path = "gizmos_and_text_part2.rs"]
mod gizmos_and_text_part2;

#[test]
fn toolbar_text_fits_small_composition_and_click_keeps_origin() {
    let mut app = KagariStudio::new().unwrap();
    let comp = app.project_model.active_composition_mut();
    comp.layers.clear();
    comp.width = 128;
    comp.height = 72;
    app.add_text_layer();
    let layer = &app.project_model.active_composition().layers[0];
    let [x, y] = layer.transform.position.evaluate(0);
    let LayerType::Text {
        text,
        font_family,
        font_size,
        ..
    } = &layer.layer_type
    else {
        panic!("expected text");
    };
    kagari_vfx::core::font_rasterizer::with_font_rasterizer(|fonts| {
        let family = fonts.resolve_text_family(font_family, text);
        let (w, _, pixels) = fonts
            .rasterize_text(&family, text, *font_size as f32, [1.0; 4], 0.0)
            .unwrap();
        assert!(x > 0.0 && y > 0.0);
        let ink = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, px)| px[3] != 0)
            .map(|(i, _)| i as u32);
        let xs = ink.clone().map(|i| i % w);
        let ys = ink.map(|i| i / w);
        assert_eq!(
            2.0 * x + (xs.clone().min().unwrap() + xs.max().unwrap() + 1) as f32,
            128.0
        );
        assert_eq!(
            2.0 * y + (ys.clone().min().unwrap() + ys.max().unwrap() + 1) as f32,
            72.0
        );
    });
    app.add_text_at([12.0, 24.0]);
    let clicked = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| Some(&layer.id) == app.selected_layer_id.as_ref())
        .unwrap();
    assert_eq!(clicked.transform.position.evaluate(0), [12.0, 24.0]);
}
