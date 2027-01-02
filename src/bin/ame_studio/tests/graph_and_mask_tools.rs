use super::*;
use kagari_vfx::core::timeline::LayerType;

#[test]
fn graph_wiggle_and_smooth_pipeline_works_via_actions() {
    let mut app = KagariStudio::new().expect("studio should initialize");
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
            .map(|i| {
                Keyframe::new(
                    i * 2,
                    [100.0 + i as f32 * 5.0, 200.0],
                    InterpolationType::Linear,
                )
            })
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
    let mut app = KagariStudio::new().expect("studio should initialize");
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
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.project_model.active_composition_mut().duration_frames = 30;
    app.current_frame = 0;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));

    invoke(&mut app, "toggle_motion_sketch", None);
    assert!(app.motion_sketch_armed);

    let send_ptr = |app: &mut KagariStudio, phase: CanvasPointerPhase, x: f64, y: f64| {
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
    assert!(
        kfs.len() >= 2,
        "expected >= 2 baked keyframes, got {}",
        kfs.len()
    );
    assert!(
        kfs.first().unwrap().value[0] < 140.0 && kfs.last().unwrap().value[0] > 200.0,
        "expected trajectory from ~100 toward ~250, got {:?} -> {:?}",
        (kfs.first().unwrap().frame, kfs.first().unwrap().value),
        (kfs.last().unwrap().frame, kfs.last().unwrap().value)
    );
}

#[test]
fn content_aware_fill_mask_generates_fill_layer() {
    let mut app = KagariStudio::new().expect("studio should initialize");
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
    let mut app = KagariStudio::new().expect("studio should initialize");
    invoke(&mut app, "add_text_layer", None);
    let text_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(text_id.clone());

    invoke(&mut app, "create_shapes_from_text", None);

    let comp = app.project_model.active_composition();
    assert_eq!(comp.layers.len(), 2);
    let text_layer = comp.layers.iter().find(|l| l.id == text_id).unwrap();
    assert!(
        !text_layer.visible,
        "original text layer should be muted/hidden"
    );
    let shape_layer = comp
        .layers
        .iter()
        .find(|l| l.id != text_id)
        .expect("converted shape layer should exist");
    assert!(matches!(shape_layer.layer_type, LayerType::Shape { .. }));
    assert!(
        !shape_layer.masks.is_empty(),
        "converted shape layer should have glyph outline masks"
    );
}

#[test]
fn puppet_tool_places_drags_keyframes_and_removes_pins() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.project_model.active_composition_mut().duration_frames = 30;
    app.current_frame = 0;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));

    invoke(&mut app, "tool_puppet", None);
    assert_eq!(app.selected_tool, "Puppet");

    let send_ptr =
        |app: &mut KagariStudio, phase: CanvasPointerPhase, x: f64, y: f64, alt: bool| {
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
    let mut app = KagariStudio::new().expect("studio should initialize");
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
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.on_shortcut("p", ame_ui::event::KeyModifiers::default());
    assert_eq!(app.selected_tool, "Puppet");
}

#[test]
fn smart_reframe_1x1_and_4x5_resize_composition() {
    let mut app = KagariStudio::new().expect("studio should initialize");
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

#[test]
fn graph_bezier_handles_render_and_drag_updates_custom_bezier() {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.project_model.active_composition_mut().duration_frames = 60;
    app.timeline_start_frame = 0.0;
    app.timeline_zoom = 1.0;
    app.graph_canvas_width = 628.0;
    app.graph_canvas_height = 224.0;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.graph_channel = GraphChannel::Opacity;

    let bezier = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 0.25,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            influence: 0.25,
            speed: 0.0,
        },
        custom_bezier: Some([0.25, 0.0, 0.75, 1.0]),
    };
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, bezier),
        Keyframe::new(60, 100.0, InterpolationType::Linear),
    ]);

    let keys = vec![(0u32, 0.0f32), (60u32, 100.0f32)];
    let (min_v, max_v) = graph_value_range(&keys);
    let handles = compute_graph_bezier_handles(
        &keys,
        14.0,
        614.0,
        12.0,
        212.0,
        0.0,
        60.0,
        min_v,
        max_v,
        |f| if f == 0 { Some(bezier) } else { None },
    );
    assert_eq!(handles.len(), 2);
    let out_handle = handles.iter().find(|h| h.is_outgoing).unwrap();

    let send_graph_ptr = |app: &mut KagariStudio, phase: CanvasPointerPhase, x: f64, y: f64| {
        app.handle_graph_canvas_pointer(CanvasPointerEvent {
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

    // Grab outgoing Bezier handle and drag right + up (higher x1 and y1)
    send_graph_ptr(
        &mut app,
        CanvasPointerPhase::Down,
        out_handle.handle_xy.0,
        out_handle.handle_xy.1,
    );
    assert!(app.graph_bezier_drag.is_some());
    send_graph_ptr(
        &mut app,
        CanvasPointerPhase::Moved,
        out_handle.handle_xy.0 + 120.0,
        out_handle.handle_xy.1 - 60.0,
    );
    send_graph_ptr(
        &mut app,
        CanvasPointerPhase::Up,
        out_handle.handle_xy.0 + 120.0,
        out_handle.handle_xy.1 - 60.0,
    );
    assert!(app.graph_bezier_drag.is_none());

    let updated = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap()[0]
        .interpolation;
    let InterpolationType::Bezier {
        custom_bezier: Some([x1, y1, _, _]),
        ..
    } = updated
    else {
        panic!("expected updated Bezier interpolation");
    };
    assert!(
        x1 > 0.35 && y1 > 0.1,
        "expected dragged handle to increase x1/y1, got ({x1}, {y1})"
    );
}

#[test]
fn graph_keyframe_copy_paste_and_nudge_work_via_actions_and_alt_arrows() {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 60;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::Opacity;

    let custom_interp = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 0.4,
            speed: 0.2,
        },
        incoming: BezierControlPoint {
            influence: 0.6,
            speed: -0.2,
        },
        custom_bezier: Some([0.4, 0.2, 0.4, 0.8]),
    };
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(10, 42.0, custom_interp),
        Keyframe::new(40, 100.0, InterpolationType::Linear),
    ]);

    // Copy keyframe at frame 10 and paste at frame 25
    app.current_frame = 10;
    invoke(&mut app, "graph_copy_keyframe", None);
    assert!(app.copied_graph_keyframe.is_some());

    app.current_frame = 25;
    invoke(&mut app, "graph_paste_keyframe", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    let pasted = kfs
        .iter()
        .find(|k| k.frame == 25)
        .expect("pasted keyframe at 25");
    assert!((pasted.value - 42.0).abs() < 1e-4);
    assert_eq!(pasted.interpolation, custom_interp);

    // Nudge pasted keyframe right (+1F -> 26) via Alt+ArrowRight, then left (-1F -> 25) via action
    assert!(app.on_shortcut(
        "Named(ArrowRight)",
        ame_ui::event::KeyModifiers {
            alt: true,
            ..ame_ui::event::KeyModifiers::default()
        },
    ));
    assert_eq!(app.current_frame, 26);
    assert!(app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap()
        .iter()
        .any(|k| k.frame == 26));

    invoke(&mut app, "graph_nudge_keyframe_left", None);
    assert_eq!(app.current_frame, 25);
    let mods = ame_ui::event::KeyModifiers {
        shift: true,
        alt: true,
        ..Default::default()
    };
    assert!(app.on_shortcut("Named(PageDown)", mods));
    assert_eq!(app.current_frame, 35);
    assert!(app.on_shortcut_repeat("pagedown", mods));
    assert_eq!(app.current_frame, 39);
    invoke(&mut app, "graph_nudge_keyframe_right", None);
    assert_eq!(app.current_frame, 39);
    let keys = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert_eq!(keys.len(), 3);
    assert_eq!(keys[1].interpolation, custom_interp);
    assert_eq!(keys[2].value, 100.0);
    assert!(app.on_shortcut("Named(PageUp)", mods));
    assert_eq!(app.current_frame, 29);
}

#[test]
fn graph_speed_mode_toggles_and_computes_easy_ease_velocity_curve() {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_fps = 30;
    app.project_model.active_composition_mut().duration_frames = 60;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::Opacity;
    let easy_ease = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 0.33,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            influence: 0.33,
            speed: 0.0,
        },
        custom_bezier: Some([0.33, 0.0, 0.67, 1.0]),
    };
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, easy_ease),
        Keyframe::new(30, 100.0, easy_ease),
    ]);

    assert!(!app.graph_speed_mode);
    invoke(&mut app, "graph_toggle_speed_mode", None);
    assert!(app.graph_speed_mode);

    let layer = &app.project_model.active_composition().layers[0];
    let samples = compute_graph_speed_samples(
        layer,
        None,
        None,
        None,
        None,
        None,
        GraphChannel::Opacity,
        0,
        30,
        30.0,
    );
    let start_speed = samples.first().unwrap().1;
    let mid_speed = samples[samples.len() / 2].1;
    let end_speed = samples.last().unwrap().1;
    // EaseOut -> EaseIn bell curve: peak velocity at midpoint > both endpoints.
    assert!(
        mid_speed > start_speed,
        "mid={mid_speed}, start={start_speed}"
    );
    assert!(mid_speed > end_speed, "mid={mid_speed}, end={end_speed}");

    let mut scene = vello::Scene::new();
    draw_speed_graph(
        &mut scene,
        0.0,
        0.0,
        800.0,
        260.0,
        15,
        60,
        0.0,
        60.0,
        30.0,
        GraphChannel::Opacity,
        Some(layer),
        None,
        None,
        None,
        None,
        None,
        &[(0, 0.0), (30, 100.0)],
        &std::collections::BTreeSet::new(),
        None,
    );
    assert!(!scene.encoding().is_empty());

    invoke(&mut app, "graph_toggle_speed_mode", None);
    assert!(!app.graph_speed_mode);
}

#[test]
fn graph_time_reverse_keyframes_flips_frames_values_and_bezier() {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 80;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::Opacity;

    let asym_bezier = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 0.1,
            speed: 0.2,
        },
        incoming: BezierControlPoint {
            influence: 0.3,
            speed: 0.4,
        },
        custom_bezier: Some([0.1, 0.2, 0.7, 0.9]),
    };
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(10, 0.0, asym_bezier),
        Keyframe::new(20, 30.0, InterpolationType::Linear),
        Keyframe::new(50, 100.0, InterpolationType::Linear),
    ]);

    invoke(&mut app, "graph_reverse_keyframes", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert_eq!(kfs.len(), 3);
    assert_eq!((kfs[0].frame, kfs[1].frame, kfs[2].frame), (10, 40, 50));
    assert!((kfs[0].value - 100.0).abs() < 1e-4);
    assert!((kfs[1].value - 30.0).abs() < 1e-4);
    assert!((kfs[2].value - 0.0).abs() < 1e-4);
    match kfs[2].interpolation {
        InterpolationType::Bezier {
            outgoing,
            incoming,
            custom_bezier: Some(cb),
        } => {
            assert!((outgoing.influence - 0.3).abs() < 1e-4);
            assert!((incoming.influence - 0.1).abs() < 1e-4);
            assert!((cb[0] - 0.3).abs() < 1e-4);
            assert!((cb[1] - 0.1).abs() < 1e-4);
            assert!((cb[2] - 0.9).abs() < 1e-4);
            assert!((cb[3] - 0.8).abs() < 1e-4);
        }
        other => panic!("expected reversed Bezier, got {other:?}"),
    }
}

#[test]
fn graph_rove_across_time_redistributes_intermediate_keyframes_for_constant_speed() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::Opacity;
    // Total delta = 25 + 75 = 100 over [0..=100]; middle key should move from frame 10 -> 25.
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(10, 25.0, InterpolationType::Linear),
        Keyframe::new(100, 100.0, InterpolationType::Linear),
    ]);

    invoke(&mut app, "graph_rove_keyframes", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame, kfs[2].frame), (0, 25, 100));
}

#[test]
fn sequence_layers_places_layers_end_to_end_and_shifts_keyframes() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 200;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 10;
        comp.layers[0].out_frame = 40;
        comp.layers[1].in_frame = 5;
        comp.layers[1].out_frame = 25;
        comp.layers[1].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(5, 0.0, InterpolationType::Linear),
            Keyframe::new(25, 100.0, InterpolationType::Linear),
        ]);
    }
    app.align_selected_layer_ids.clear();
    invoke(&mut app, "sequence_layers", None);

    let comp = app.project_model.active_composition();
    assert_eq!(
        (comp.layers[0].in_frame, comp.layers[0].out_frame),
        (10, 40)
    );
    assert_eq!(
        (comp.layers[1].in_frame, comp.layers[1].out_frame),
        (40, 60)
    );
    let kfs = comp.layers[1].transform.opacity.keyframes().unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame), (40, 60));
}
