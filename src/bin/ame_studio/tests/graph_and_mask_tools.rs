use super::*;
use kagari_vfx::core::timeline::LayerType;

#[test]
fn graph_wiggle_and_smooth_pipeline_works_via_actions() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    app.project_model.active_composition_mut().duration_frames = 150;
    app.project_model.active_composition_mut().fps = 30;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.graph_channel = GraphChannel::PositionX;

    invoke(&mut app, "graph_wiggle_keyframes", None);
    let wiggled_len = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == layer_id)
        .and_then(|l| l.transform.position.keyframes())
        .map(|kfs| kfs.len())
        .unwrap_or(0);
    assert!(
        wiggled_len >= 8,
        "wiggler should generate dense keyframes over 5s, got {wiggled_len}"
    );

    // Insert collinear intermediate keyframes to verify RDP simplification via graph_smooth_keyframes
    if let Some(layer) = app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|l| l.id == layer_id)
    {
        use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
        use kagari_vfx::core::property::Animatable;
        let dense: Vec<Keyframe<[f32; 2]>> = (0..=20)
            .map(|i| Keyframe::new(i * 2, [100.0 + i as f32 * 5.0, 200.0], InterpolationType::Linear))
            .collect();
        layer.transform.position = Animatable::new_animated(dense);
    }

    invoke(&mut app, "graph_smooth_keyframes", None);
    let smoothed_len = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == layer_id)
        .and_then(|l| l.transform.position.keyframes())
        .map(|kfs| kfs.len())
        .unwrap_or(0);
    assert_eq!(
        smoothed_len, 2,
        "smoother should reduce collinear dense keyframes to endpoints, got {smoothed_len}"
    );
}

#[test]
fn auto_trace_mask_generates_vector_mask_from_shape_layer() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 128;
        comp.height = 128;
    }
    invoke(&mut app, "add_shape_layer", None);
    let shape_layer_id = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| matches!(l.layer_type, LayerType::Shape { .. }))
        .map(|l| l.id.clone())
        .expect("shape layer should be created");
    app.selected_layer_id = Some(shape_layer_id.clone());

    invoke(&mut app, "auto_trace_mask", None);

    let layer = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == shape_layer_id)
        .expect("shape layer should exist");
    assert!(
        !layer.masks.is_empty(),
        "auto_trace_mask should create at least one mask on the shape layer"
    );
    assert!(
        layer.masks[0].name.starts_with("Auto-trace"),
        "unexpected mask name: {}",
        layer.masks[0].name
    );
    let vertex_count = layer.masks[0].path.vertices.evaluate(0).len();
    assert!(
        vertex_count >= 3,
        "auto-traced mask should have >= 3 vertices, got {vertex_count}"
    );
}

#[test]
fn motion_sketch_records_drag_trajectory_into_position_keyframes() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    app.project_model.active_composition_mut().duration_frames = 30;
    app.current_frame = 0;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));

    invoke(&mut app, "toggle_motion_sketch", None);
    assert!(app.motion_sketch_armed);

    let send_ptr = |app: &mut AfterEffectsStudio, phase: CanvasPointerPhase, x: f64, y: f64| {
        app.handle_viewport_canvas_pointer(CanvasPointerEvent {
            phase,
            kind: ame_ui::CanvasPointerKind::Mouse,
            pointer_id: Some(1),
            click_count: 1,
            x,
            y,
            button: Some(ame_ui::event::PointerButton::Primary),
            pressure: None,
            tilt: None,
            coalesced_samples: Vec::new(),
            modifiers: ame_ui::event::KeyModifiers::default(),
            space_pressed: false,
            delta_x: 0.0,
            delta_y: 0.0,
            locked: false,
        });
    };

    send_ptr(&mut app, CanvasPointerPhase::Down, 100.0, 120.0);
    for step in 1..=6 {
        send_ptr(
            &mut app,
            CanvasPointerPhase::Moved,
            100.0 + step as f64 * 25.0,
            120.0 + (step as f64 * 12.0),
        );
    }
    send_ptr(&mut app, CanvasPointerPhase::Up, 250.0, 192.0);

    assert!(!app.motion_sketch_armed);
    assert!(!app.motion_sketch_recording);
    let layer = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == layer_id)
        .expect("layer should exist");
    let kfs = layer
        .transform
        .position
        .keyframes()
        .expect("motion sketch should bake position keyframes");
    assert!(kfs.len() >= 2, "expected >= 2 baked keyframes, got {}", kfs.len());
    assert!(
        kfs.first().unwrap().value[0] < 140.0 && kfs.last().unwrap().value[0] > 200.0,
        "expected trajectory from ~100 toward ~250, got {:?} -> {:?}",
        (kfs.first().unwrap().frame, kfs.first().unwrap().value),
        (kfs.last().unwrap().frame, kfs.last().unwrap().value)
    );
}

#[test]
fn content_aware_fill_mask_generates_fill_layer() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 64;
        comp.height = 64;
        comp.duration_frames = 30;
    }
    app.current_frame = 0;
    invoke(&mut app, "add_shape_layer", None);
    let source_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(source_id.clone());
    invoke(&mut app, "add_rect_mask", None);

    invoke(&mut app, "content_aware_fill_mask", None);

    let comp = app.project_model.active_composition();
    assert_eq!(
        comp.layers.len(),
        2,
        "content_aware_fill_mask should add a generated CAF fill layer"
    );
    let fill_layer = comp
        .layers
        .iter()
        .find(|l| l.id != source_id)
        .expect("fill layer should exist");
    assert!(fill_layer.name.starts_with("CAF"));
    if let LayerType::Image { path } = &fill_layer.layer_type {
        assert!(std::path::Path::new(path).exists());
        let _ = std::fs::remove_file(path);
    } else {
        panic!("expected LayerType::Image for CAF fill layer");
    }
}

#[test]
fn create_shapes_from_text_converts_text_layer_to_shape_layer() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    invoke(&mut app, "add_text_layer", None);
    let text_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(text_id.clone());

    invoke(&mut app, "create_shapes_from_text", None);

    let comp = app.project_model.active_composition();
    assert_eq!(comp.layers.len(), 2);
    let text_layer = comp.layers.iter().find(|l| l.id == text_id).unwrap();
    assert!(!text_layer.visible, "original text layer should be muted/hidden");
    let shape_layer = comp
        .layers
        .iter()
        .find(|l| l.id != text_id)
        .expect("converted shape layer should exist");
    assert!(matches!(shape_layer.layer_type, LayerType::Shape { .. }));
    assert!(!shape_layer.masks.is_empty(), "converted shape layer should have glyph outline masks");
}

#[test]
fn puppet_tool_places_drags_keyframes_and_removes_pins() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    app.project_model.active_composition_mut().duration_frames = 30;
    app.current_frame = 0;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));

    invoke(&mut app, "tool_puppet", None);
    assert_eq!(app.selected_tool, "Puppet");

    let send_ptr = |app: &mut AfterEffectsStudio, phase: CanvasPointerPhase, x: f64, y: f64, alt: bool| {
        app.handle_viewport_canvas_pointer(CanvasPointerEvent {
            phase,
            kind: ame_ui::CanvasPointerKind::Mouse,
            pointer_id: Some(1),
            click_count: 1,
            x,
            y,
            button: Some(ame_ui::event::PointerButton::Primary),
            pressure: None,
            tilt: None,
            coalesced_samples: Vec::new(),
            modifiers: ame_ui::event::KeyModifiers {
                alt,
                ..ame_ui::event::KeyModifiers::default()
            },
            space_pressed: false,
            delta_x: 0.0,
            delta_y: 0.0,
            locked: false,
        });
    };

    // Place pin at (100, 100) on frame 0
    send_ptr(&mut app, CanvasPointerPhase::Down, 100.0, 100.0, false);
    send_ptr(&mut app, CanvasPointerPhase::Up, 100.0, 100.0, false);
    assert_eq!(
        app.project_model.active_composition().layers[0]
            .puppet_pins
            .len(),
        1
    );

    // Move to frame 10 and drag pin to (160, 140) -> auto-keyframes
    app.current_frame = 10;
    send_ptr(&mut app, CanvasPointerPhase::Down, 100.0, 100.0, false);
    send_ptr(&mut app, CanvasPointerPhase::Moved, 160.0, 140.0, false);
    send_ptr(&mut app, CanvasPointerPhase::Up, 160.0, 140.0, false);

    let pin = &app.project_model.active_composition().layers[0].puppet_pins[0];
    assert_eq!(pin.comp_source, [100.0, 100.0]);
    assert_eq!(pin.position.evaluate(0), [100.0, 100.0]);
    assert_eq!(pin.position.evaluate(10), [160.0, 140.0]);

    // Alt-click removes the pin
    send_ptr(&mut app, CanvasPointerPhase::Down, 160.0, 140.0, true);
    assert!(app.project_model.active_composition().layers[0]
        .puppet_pins
        .is_empty());
}

#[test]
fn smoother_wiggler_and_mask_parameter_controls_update_state() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    invoke(
        &mut app,
        "graph_smoother_tolerance_changed",
        Some(ActionValue::Number(4.5)),
    );
    invoke(
        &mut app,
        "graph_wiggle_freq_changed",
        Some(ActionValue::Number(6.0)),
    );
    invoke(
        &mut app,
        "graph_wiggle_amp_changed",
        Some(ActionValue::Number(42.0)),
    );
    invoke(
        &mut app,
        "mask_auto_trace_threshold_changed",
        Some(ActionValue::Number(0.35)),
    );
    invoke(
        &mut app,
        "select_mask_caf_mode",
        Some(ActionValue::Text("表面".to_owned())),
    );
    assert!((app.graph_smoother_tolerance - 4.5).abs() < 1e-6);
    assert!((app.graph_wiggle_freq - 6.0).abs() < 1e-6);
    assert!((app.graph_wiggle_amp - 42.0).abs() < 1e-6);
    assert!((app.mask_auto_trace_threshold - 0.35).abs() < 1e-6);
    assert_eq!(app.mask_caf_mode, "表面");
}

#[test]
fn puppet_shortcut_p_selects_puppet_tool() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.on_event(&AmeEvent::Key {
        key: "p".to_owned(),
        pressed: true,
        repeat: false,
        modifiers: ame_ui::event::KeyModifiers::default(),
    });
    assert_eq!(app.selected_tool, "Puppet");
}

#[test]
fn smart_reframe_1x1_and_4x5_resize_composition() {
    let mut app = AfterEffectsStudio::new().expect("studio should initialize");
    invoke(&mut app, "smart_reframe_1x1", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!((comp.width, comp.height), (1080, 1080));
    }
    invoke(&mut app, "smart_reframe_4x5", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!((comp.width, comp.height), (1080, 1350));
    }
}
