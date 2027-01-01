use super::*;

#[test]
fn graph_remove_button_requires_a_key_at_the_current_frame() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    app.selected_layer_id = Some(app.project_model.active_composition().layers[0].id.clone());

    app.sync_graph_layer_bindings().expect("sync empty graph");
    assert_eq!(
        app.ui.binding("graph_has_keyframes"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        app.ui.binding("graph_has_key_at_current_frame"),
        Some(&Value::Bool(false))
    );

    app.handle_action(HostAction {
        name: "graph_add_keyframe".to_owned(),
        value: None,
        target: None,
    })
    .expect("add graph keyframe");
    app.sync_graph_layer_bindings().expect("sync keyed graph");
    assert_eq!(
        app.ui.binding("graph_has_keyframes"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        app.ui.binding("graph_has_key_at_current_frame"),
        Some(&Value::Bool(true))
    );

    app.current_frame = app.current_frame.saturating_add(1);
    app.sync_graph_layer_bindings().expect("sync between keys");
    assert_eq!(
        app.ui.binding("graph_has_keyframes"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        app.ui.binding("graph_has_key_at_current_frame"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn graph_mutations_do_not_change_a_locked_layer() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    app.selected_layer_id = Some(app.project_model.active_composition().layers[0].id.clone());
    app.handle_action(HostAction {
        name: "graph_add_keyframe".to_owned(),
        value: None,
        target: None,
    })
    .expect("add graph keyframe");
    app.project_model.active_composition_mut().layers[0].locked = true;

    for action in ["graph_remove_keyframe", "graph_clear_keyframes"] {
        app.handle_action(HostAction {
            name: action.to_owned(),
            value: None,
            target: None,
        })
        .expect("dispatch locked graph action");
    }

    assert!(!app.project_model.active_composition().layers[0]
        .transform
        .position
        .keyframes()
        .expect("position keys")
        .is_empty());
}

#[test]
fn graph_easy_ease_preset_matches_f9_curve_and_selected_keys() {
    use kagari_vfx::core::keyframe::{
        evaluate_scalar_speed_at_frame, BezierControlPoint, InterpolationType, Keyframe,
    };
    use kagari_vfx::core::property::Animatable;

    fn invoke(app: &mut KagariStudio, name: &str) {
        app.handle_action(HostAction {
            name: name.to_owned(),
            value: None,
            target: None,
        })
        .expect("dispatch action");
    }

    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.selected_layer_id.clone().expect("selected layer");
    let linear_track = || {
        Animatable::new_animated(vec![
            Keyframe::new(0, 0.0, InterpolationType::Linear),
            Keyframe::new(30, 90.0, InterpolationType::Linear),
        ])
    };
    app.project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|layer| layer.id == layer_id)
        .expect("layer")
        .transform
        .rotation = linear_track();

    let selected: std::collections::BTreeSet<(String, u32)> =
        [(layer_id.clone(), 0), (layer_id.clone(), 30)]
            .into_iter()
            .collect();
    app.selected_keyframe_frames = selected.clone();
    app.graph_channel = GraphChannel::Rotation;
    // Even with the playhead away from the keys, selected keys are eased.
    app.current_frame = 15;
    invoke(&mut app, "graph_set_easy_ease");

    let from_graph = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .expect("layer")
        .transform
        .rotation
        .keyframes()
        .expect("keyed rotation")
        .to_vec();
    let expected_incoming = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 1.0 / 3.0,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            influence: 1.0 / 3.0,
            speed: 0.0,
        },
        custom_bezier: Some([1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0]),
    };
    let expected_outgoing = InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence: 1.0 / 3.0,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            // interpolation_with_side_ease preserves the untouched incoming
            // handle derived from the linear points [1/3, 1/3, 2/3, 2/3].
            influence: 1.0 - 2.0 / 3.0,
            speed: 2.0 / 3.0 - 1.0,
        },
        custom_bezier: Some([1.0 / 3.0, 0.0, 2.0 / 3.0, 2.0 / 3.0]),
    };
    assert_eq!(from_graph.len(), 2);
    // F9 eases both sides of the key at frame 0 and both sides of the key at
    // frame 30. The incoming handle is stored on the preceding segment.
    assert_eq!(from_graph[0].interpolation, expected_incoming);
    assert_eq!(from_graph[1].interpolation, expected_outgoing);
    // Zero velocity at both ends, unlike a CSS ease curve (which starts fast).
    let start_speed = evaluate_scalar_speed_at_frame(&from_graph, 0.05, 30).abs();
    let end_speed = evaluate_scalar_speed_at_frame(&from_graph, 29.95, 30).abs();
    assert!(start_speed < 1.0, "start speed was {start_speed}");
    assert!(end_speed < 1.0, "end speed was {end_speed}");

    // F9 must produce the exact same keyframe data as the graph button.
    {
        let layer = app
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id)
            .expect("layer");
        layer.transform.rotation = linear_track();
    }
    app.selected_keyframe_frames = selected;
    app.current_frame = 15;
    invoke(&mut app, "ease_selected_layer");
    let from_f9 = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .expect("layer")
        .transform
        .rotation
        .keyframes()
        .expect("keyed rotation")
        .to_vec();
    assert_eq!(from_graph, from_f9);
}

#[test]
fn scene_layer_action_clears_keyframes_from_the_previous_layer() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    app.add_shape_layer();
    let ids: Vec<String> = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .map(|layer| layer.id.clone())
        .collect();
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(10, 100.0, InterpolationType::Linear),
    ]);
    app.selected_layer_id = Some(ids[0].clone());
    app.selected_keyframe_frames = [(ids[0].clone(), 0)].into_iter().collect();

    invoke(&mut app, &format!("select_layer_id:{}", ids[1]), None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(ids[1].as_str()));
    assert!(app.selected_keyframe_frames.is_empty());

    invoke(&mut app, "ease_selected_layer", None);
    let keys = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert!(keys
        .iter()
        .all(|key| key.interpolation == InterpolationType::Linear));
}

#[test]
fn graph_shift_marquee_selects_and_moves_multiple_keys_together() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::{KeyModifiers, PointerButton};
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.project_model.active_composition_mut().duration_frames = 100;
    app.timeline_start_frame = 0.0;
    app.timeline_zoom = 1.0;
    app.graph_canvas_width = 628.0;
    app.graph_canvas_height = 224.0;
    app.timeline_snap_enabled = false;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.graph_channel = GraphChannel::Opacity;
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 20.0, InterpolationType::Linear),
        Keyframe::new(30, 50.0, InterpolationType::Linear),
        Keyframe::new(60, 80.0, InterpolationType::Linear),
    ]);
    app.mark_project_changed();
    let key_xy = |app: &KagariStudio, frame: u32, value: f32| -> (f64, f64) {
        let keys = [(0u32, 20.0f32), (30, 50.0), (60, 80.0)];
        let (min_v, max_v) = graph_value_range(&keys);
        let px = 14.0 + f64::from(frame) / 100.0 * 600.0;
        let py = 212.0
            - (f64::from(value) - f64::from(min_v))
                / f64::from(max_v - min_v)
                * 200.0;
        (px, py)
    };
    let send = |app: &mut KagariStudio,
                phase: CanvasPointerPhase,
                x: f64,
                y: f64,
                shift: bool| {
        let mut modifiers = KeyModifiers::default();
        modifiers.shift = shift;
        app.handle_graph_canvas_pointer(CanvasPointerEvent {
            phase,
            kind: CanvasPointerKind::Mouse,
            pointer_id: Some(1),
            click_count: 1,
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
        })
    };
    let (x0, y0) = key_xy(&app, 0, 20.0);
    let (x2, y2) = key_xy(&app, 60, 80.0);
    assert!(send(&mut app, CanvasPointerPhase::Down, x0 - 12.0, y0 + 12.0, true));
    assert!(app.graph_marquee.is_some());
    assert!(send(&mut app, CanvasPointerPhase::Moved, x2 + 12.0, y2 - 12.0, true));
    assert!(send(&mut app, CanvasPointerPhase::Up, x2 + 12.0, y2 - 12.0, true));
    assert!(app.graph_marquee.is_none());
    assert_eq!(app.selected_keyframe_frames.len(), 3);
    assert_eq!(app.asset_status, "Selected 3 graph keys");
    // Grab the middle key and move all three by the same frame/value delta.
    let (xm, ym) = key_xy(&app, 30, 50.0);
    assert!(send(&mut app, CanvasPointerPhase::Down, xm, ym, false));
    let drag = app.graph_key_drag.clone().expect("multi-key drag");
    assert_eq!(drag.selected_keys.len(), 3);
    assert!(send(&mut app, CanvasPointerPhase::Moved, xm + 36.0, ym - 20.0, false));
    assert!(send(&mut app, CanvasPointerPhase::Up, xm + 36.0, ym - 20.0, false));
    let keys_after = graph_channel_keys(
        &app.project_model.active_composition().layers[0],
        None,
        None,
        None,
        None,
        None,
        GraphChannel::Opacity,
    );
    assert_eq!(keys_after.len(), 3);
    assert_eq!(
        keys_after.iter().map(|(f, _)| *f).collect::<Vec<_>>(),
        vec![6, 36, 66]
    );
    let deltas: Vec<f32> = keys_after
        .iter()
        .zip([(20.0f32), (50.0), (80.0)])
        .map(|((_, v), original)| v - original)
        .collect();
    assert!((deltas[0] - deltas[1]).abs() < 0.01);
    assert!((deltas[1] - deltas[2]).abs() < 0.01);
    assert!(deltas[0] > 0.0);
    assert_eq!(app.history.undo_action_name(), Some("Moved graph keys"));
    app.undo_project();
    let keys_undone = graph_channel_keys(
        &app.project_model.active_composition().layers[0],
        None,
        None,
        None,
        None,
        None,
        GraphChannel::Opacity,
    );
    assert_eq!(keys_undone, vec![(0, 20.0), (30, 50.0), (60, 80.0)]);
    drop(guard);
}

#[test]
fn graph_shift_click_toggles_key_and_escape_cancels_marquee() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::{KeyModifiers, PointerButton};
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    app.timeline_start_frame = 0.0;
    app.timeline_zoom = 1.0;
    app.graph_canvas_width = 628.0;
    app.graph_canvas_height = 224.0;
    app.timeline_snap_enabled = false;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.graph_channel = GraphChannel::Opacity;
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(60, 100.0, InterpolationType::Linear),
    ]);
    let keys = [(0u32, 0.0f32), (60, 100.0)];
    let (min_v, max_v) = graph_value_range(&keys);
    let key_xy = |frame: u32, value: f32| -> (f64, f64) {
        (
            14.0 + f64::from(frame) / 100.0 * 600.0,
            212.0 - (f64::from(value) - f64::from(min_v)) / f64::from(max_v - min_v) * 200.0,
        )
    };
    let send = |app: &mut KagariStudio,
                phase: CanvasPointerPhase,
                x: f64,
                y: f64,
                shift: bool| {
        let mut modifiers = KeyModifiers::default();
        modifiers.shift = shift;
        app.handle_graph_canvas_pointer(CanvasPointerEvent {
            phase,
            kind: CanvasPointerKind::Mouse,
            pointer_id: Some(1),
            click_count: 1,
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
        })
    };
    let (x0, y0) = key_xy(0, 0.0);
    assert!(send(&mut app, CanvasPointerPhase::Down, x0, y0, true));
    assert!(app.graph_key_drag.is_none());
    assert_eq!(app.selected_keyframe_frames.len(), 1);
    assert!(send(&mut app, CanvasPointerPhase::Down, x0, y0, true));
    assert!(app.selected_keyframe_frames.is_empty());
    assert!(send(&mut app, CanvasPointerPhase::Down, 0.0, 0.0, true));
    assert!(app.graph_marquee.is_some());
    assert!(app.has_active_pointer_drag());
    assert!(send(&mut app, CanvasPointerPhase::Moved, 600.0, 224.0, true));
    assert_eq!(app.selected_keyframe_frames.len(), 2);
    assert!(app.handle_global_key("escape", KeyModifiers::default()));
    assert!(app.graph_marquee.is_none());
    assert!(!app.has_active_pointer_drag());
    assert_eq!(app.selected_keyframe_frames.len(), 0);
}

#[test]
fn graph_copy_paste_preserves_selected_key_group_timing_and_interpolation() {
    use kagari_vfx::core::keyframe::{BezierControlPoint, InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.graph_channel = GraphChannel::Opacity;
    let bezier = InterpolationType::Bezier {
        outgoing: BezierControlPoint { influence: 0.25, speed: 0.0 },
        incoming: BezierControlPoint { influence: 0.25, speed: 0.0 },
        custom_bezier: Some([0.25, 0.0, 0.75, 1.0]),
    };
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 20.0, bezier.clone()),
        Keyframe::new(30, 50.0, InterpolationType::Linear),
        Keyframe::new(60, 80.0, InterpolationType::Hold),
    ]);
    app.mark_project_changed();
    app.selected_keyframe_frames = vec![0, 30, 60]
        .into_iter()
        .map(|f| (layer_id.clone(), f))
        .collect();
    invoke(&mut app, "graph_copy_keyframe", None);
    assert_eq!(app.asset_status, "Copied 3 graph keys");
    app.current_frame = 20;
    invoke(&mut app, "graph_paste_keyframe", None);
    let keys = graph_channel_keys(
        &app.project_model.active_composition().layers[0],
        None,
        None,
        None,
        None,
        None,
        GraphChannel::Opacity,
    );
    assert_eq!(keys, vec![(0, 20.0), (20, 20.0), (30, 50.0), (50, 50.0), (60, 80.0), (80, 80.0)]);
    assert_eq!(
        app.selected_keyframe_frames,
        vec![20, 50, 80].into_iter().map(|f| (layer_id.clone(), f)).collect()
    );
    assert_eq!(app.asset_status, "Pasted 3 graph keys");
    assert_eq!(app.history.undo_action_name(), Some("Pasted graph keys"));
    assert_eq!(
        graph_interpolation_kind(
            &app.project_model.active_composition().layers[0],
            None,
            None,
            None,
            None,
            None,
            GraphChannel::Opacity,
            20,
        ),
        Some(bezier)
    );
    assert_eq!(
        graph_interpolation_kind(
            &app.project_model.active_composition().layers[0],
            None,
            None,
            None,
            None,
            None,
            GraphChannel::Opacity,
            80,
        ),
        Some(InterpolationType::Hold)
    );
    drop(guard);
}
