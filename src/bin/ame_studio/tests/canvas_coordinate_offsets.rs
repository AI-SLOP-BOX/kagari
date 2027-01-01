use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::timeline::{Layer, LayerType};

fn mouse_event(phase: CanvasPointerPhase, x: f64, y: f64) -> CanvasPointerEvent {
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

#[test]
fn audio_console_pointer_uses_scene_offset_and_tracks_hover() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let duration = app.project_model.active_composition().duration_frames.max(60);
    app.project_model.active_composition_mut().layers.clear();
    for (id, name) in [("aud_a", "BGM"), ("aud_b", "VO")] {
        let mut layer = Layer::new(
            id.into(),
            name.into(),
            LayerType::Audio {
                path: "x.wav".into(),
                volume: Animatable::new_constant(0.0),
            },
            duration,
        );
        layer.in_frame = 0;
        layer.out_frame = duration;
        app.project_model
            .active_composition_mut()
            .layers
            .push(layer);
    }
    // Panel-offset canvas: pointer events are local, bounds are scene coords.
    app.audio_console_bounds = Some((120.0, 80.0, 300.0, 156.0));
    // 2 channels + master => 3 strips; strip_w = 74; strip 0 starts at local x=6.
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Moved, 20.0, 70.0),
    ));
    assert_eq!(app.audio_console_hover, Some((0, 0)));
    assert_eq!(
        app.canvas_cursor("kagari.audio_console", 20.0, 70.0),
        Some(ame_ui::CursorIcon::NsResize)
    );
    // Mute button (local x 53..64, y 134..145) -> region 1, pointer cursor.
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Moved, 60.0, 140.0),
    ));
    assert_eq!(app.audio_console_hover, Some((0, 1)));
    assert_eq!(
        app.canvas_cursor("kagari.audio_console", 60.0, 140.0),
        Some(ame_ui::CursorIcon::Pointer)
    );
    // Solo button -> region 2.
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Moved, 72.0, 140.0),
    ));
    assert_eq!(app.audio_console_hover, Some((0, 2)));
    let fp_hover = app.canvas_state_fingerprint("kagari.audio_console");
    app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Leave, 72.0, 140.0),
    );
    assert_eq!(app.audio_console_hover, None);
    assert_ne!(
        app.canvas_state_fingerprint("kagari.audio_console"),
        fp_hover,
        "hover change must invalidate the cached mixer scene"
    );
    // Clicking mute must work despite the panel offset.
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Down, 60.0, 140.0),
    ));
    assert!(app.project_model.active_composition().layers[0].audio_muted);
    assert_eq!(app.selected_layer_id.as_deref(), Some("aud_a"));
    // Solo on strip 1 (local sx=80, solo x=146).
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Down, 146.0, 140.0),
    ));
    assert!(app.project_model.active_composition().layers[1].solo);
    // Fader drag on strip 0 raises the volume.
    let db_before = match &app.project_model.active_composition().layers[0].layer_type {
        LayerType::Audio { volume, .. } => volume.evaluate(0),
        _ => 0.0,
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Down, 20.0, 120.0),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Moved, 20.0, 40.0),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.audio_console",
        mouse_event(CanvasPointerPhase::Up, 20.0, 40.0),
    ));
    let db_after = match &app.project_model.active_composition().layers[0].layer_type {
        LayerType::Audio { volume, .. } => volume.evaluate(0),
        _ => 0.0,
    };
    assert!(
        db_after > db_before + 1.0,
        "fader drag must raise dB: before={db_before} after={db_after}"
    );
}

#[test]
fn node_graph_pointer_uses_scene_offset_for_selection_and_drag() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let bounds = (140.0, 90.0, 600.0, 200.0);
    app.node_graph_bounds = Some(bounds);
    let rects = app.node_graph_layout_rects(bounds.0, bounds.1, bounds.2, bounds.3);
    assert!(!rects.is_empty(), "default graph should expose nodes");
    let (id, rect) = rects[0];
    app.node_graph_selected_id = None;
    let local_x = (rect.x0 + rect.x1) * 0.5 - bounds.0;
    let local_y = (rect.y0 + rect.y1) * 0.5 - bounds.1;
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Down, local_x, local_y),
    ));
    assert_eq!(app.node_graph_selected_id, Some(id));
    assert!(app.node_graph_drag_node.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Moved, local_x + 24.0, local_y + 12.0),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Up, local_x + 24.0, local_y + 12.0),
    ));
    assert!(
        app.node_graph_positions.contains_key(&id),
        "dragging a node should persist its graph position"
    );
}

#[test]
fn node_graph_hover_highlights_node_port_and_updates_cursor() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let bounds = (140.0, 90.0, 600.0, 200.0);
    app.node_graph_bounds = Some(bounds);
    let rects = app.node_graph_layout_rects(bounds.0, bounds.1, bounds.2, bounds.3);
    let (id, rect) = rects[0];
    let cy = (rect.y0 + rect.y1) * 0.5;
    let to_local = |sx: f64, sy: f64| (sx - bounds.0, sy - bounds.1);
    let (lx, ly) = to_local((rect.x0 + rect.x1) * 0.5, cy);
    let fp_none = app.canvas_state_fingerprint("kagari.node_graph");
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Moved, lx, ly),
    ));
    assert_eq!(app.node_graph_hover, Some((id, 0)));
    assert_eq!(
        app.canvas_cursor("kagari.node_graph", lx, ly),
        Some(ame_ui::CursorIcon::Grab)
    );
    let fp_node = app.canvas_state_fingerprint("kagari.node_graph");
    assert_ne!(
        fp_none, fp_node,
        "node hover must invalidate the cached graph scene"
    );
    let (px, py) = to_local(rect.x1 + 1.0, cy);
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Moved, px, py),
    ));
    assert_eq!(app.node_graph_hover, Some((id, 1)));
    assert_eq!(
        app.canvas_cursor("kagari.node_graph", px, py),
        Some(ame_ui::CursorIcon::Crosshair)
    );
    let (bx, by) = to_local(rect.x1 - 22.5, rect.y0 + 18.5);
    assert!(app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Moved, bx, by),
    ));
    assert_eq!(app.node_graph_hover, Some((id, 2)));
    assert_eq!(
        app.canvas_cursor("kagari.node_graph", bx, by),
        Some(ame_ui::CursorIcon::Pointer)
    );
    app.on_canvas_pointer_event(
        "kagari.node_graph",
        mouse_event(CanvasPointerPhase::Leave, bx, by),
    );
    assert_eq!(app.node_graph_hover, None);
    assert_eq!(app.canvas_state_fingerprint("kagari.node_graph"), fp_none);
}

#[test]
fn flowchart_hover_highlights_node_and_pins_and_updates_cursor() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    app.add_shape_at([400.0, 300.0]);
    app.flowchart_pan = [0.0, 0.0];
    app.flowchart_zoom = 1.0;
    let positions = {
        let comp = app.project_model.active_composition();
        let graph =
            kagari_vfx::core::flow_graph_model::FlowGraphModel::build_structure(comp);
        graph.positions_f64(24.0, 20.0, 180.0, 52.0)
    };
    let (nx, ny) = positions[0];
    let fp_none = app.canvas_state_fingerprint("kagari.flowchart");
    let (cx, cy) = (nx + 75.0, ny + 19.0);
    assert!(app.on_canvas_pointer_event(
        "kagari.flowchart",
        mouse_event(CanvasPointerPhase::Moved, cx, cy),
    ));
    assert_eq!(app.flowchart_hover, Some((0, 0)));
    assert_eq!(
        app.canvas_cursor("kagari.flowchart", cx, cy),
        Some(ame_ui::CursorIcon::Pointer)
    );
    assert_ne!(
        app.canvas_state_fingerprint("kagari.flowchart"),
        fp_none,
        "flowchart hover must invalidate the cached scene"
    );
    let (px, py) = (nx + 150.0, ny + 12.0);
    assert!(app.on_canvas_pointer_event(
        "kagari.flowchart",
        mouse_event(CanvasPointerPhase::Moved, px, py),
    ));
    assert_eq!(app.flowchart_hover, Some((0, 1)));
    assert_eq!(
        app.canvas_cursor("kagari.flowchart", px, py),
        Some(ame_ui::CursorIcon::Crosshair)
    );
    let (mx, my) = (nx + 150.0, ny + 38.0 - 12.0);
    assert!(app.on_canvas_pointer_event(
        "kagari.flowchart",
        mouse_event(CanvasPointerPhase::Moved, mx, my),
    ));
    assert_eq!(app.flowchart_hover, Some((0, 2)));
    app.on_canvas_pointer_event(
        "kagari.flowchart",
        mouse_event(CanvasPointerPhase::Leave, mx, my),
    );
    assert_eq!(app.flowchart_hover, None);
    assert_eq!(app.canvas_state_fingerprint("kagari.flowchart"), fp_none);
}

#[test]
fn color_wheels_hover_highlights_wheel_and_updates_cursor() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    app.color_wheels_bounds = Some((300.0, 100.0, 300.0, 156.0));
    let fp_none = app.canvas_state_fingerprint("kagari.color_wheels");
    assert!(app.on_canvas_pointer_event(
        "kagari.color_wheels",
        mouse_event(CanvasPointerPhase::Moved, 50.0, 80.0),
    ));
    assert_eq!(app.color_wheels_hover, Some(0));
    assert_eq!(
        app.canvas_cursor("kagari.color_wheels", 50.0, 80.0),
        Some(ame_ui::CursorIcon::Grab)
    );
    assert_ne!(
        app.canvas_state_fingerprint("kagari.color_wheels"),
        fp_none,
        "wheel hover must invalidate the cached scene"
    );
    app.on_canvas_pointer_event(
        "kagari.color_wheels",
        mouse_event(CanvasPointerPhase::Moved, 150.0, 80.0),
    );
    assert_eq!(app.color_wheels_hover, Some(1));
    app.on_canvas_pointer_event(
        "kagari.color_wheels",
        mouse_event(CanvasPointerPhase::Moved, 250.0, 80.0),
    );
    assert_eq!(app.color_wheels_hover, Some(2));
    app.on_canvas_pointer_event(
        "kagari.color_wheels",
        mouse_event(CanvasPointerPhase::Leave, 250.0, 80.0),
    );
    assert_eq!(app.color_wheels_hover, None);
    assert_eq!(app.canvas_state_fingerprint("kagari.color_wheels"), fp_none);
}

#[test]
fn scopes_hover_emphasizes_frame_and_updates_cursor() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let fp_none = app.canvas_state_fingerprint("kagari.scopes");
    assert!(app.on_canvas_pointer_event(
        "kagari.scopes",
        mouse_event(CanvasPointerPhase::Moved, 40.0, 40.0),
    ));
    assert!(app.color_scope_hover);
    assert_eq!(
        app.canvas_cursor("kagari.scopes", 40.0, 40.0),
        Some(ame_ui::CursorIcon::Pointer)
    );
    assert_ne!(
        app.canvas_state_fingerprint("kagari.scopes"),
        fp_none,
        "scopes hover must invalidate the cached scene"
    );
    app.on_canvas_pointer_event(
        "kagari.scopes",
        mouse_event(CanvasPointerPhase::Leave, 40.0, 40.0),
    );
    assert!(!app.color_scope_hover);
    assert_eq!(app.canvas_state_fingerprint("kagari.scopes"), fp_none);
}

#[test]
fn timeline_work_area_drag_updates_live_and_redraws_canvas() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let duration = app.project_model.active_composition().duration_frames.max(120);
    app.project_model.active_composition_mut().duration_frames = duration;
    app.timeline_width = 400.0;
    app.timeline_start_frame = 0.0;
    app.timeline_zoom = 1.0;
    app.playback_range = Some((0, 20));
    let fp_idle = app.canvas_state_fingerprint("kagari.timeline");
    assert!(fp_idle.is_some());
    // Start handle sits at local x=0 on the ruler strip (y <= 12).
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 4.0, 6.0),
    ));
    assert!(app.timeline_work_area_drag.is_some());
    assert!(
        app.canvas_state_fingerprint("kagari.timeline").is_none(),
        "an active work-area drag must bypass the cached timeline scene"
    );
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Moved, 200.0, 6.0),
    ));
    let (start, end) = app.playback_range.expect("work area range");
    assert!(start > 0 && start <= end, "dragging start handle moves range start: {start}..{end}");
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Up, 200.0, 6.0),
    ));
    assert!(app.timeline_work_area_drag.is_none());
    let fp_after = app.canvas_state_fingerprint("kagari.timeline");
    assert!(fp_after.is_some());
    assert_ne!(
        fp_after, fp_idle,
        "committed work-area range must invalidate the cached timeline scene"
    );
}

#[test]
fn timeline_marquee_hud_counts_match_selection_geometry() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let duration = app.project_model.active_composition().duration_frames.max(120);
    {
        let comp = app.project_model.active_composition_mut();
        comp.duration_frames = duration;
        comp.layers.clear();
        for (id, name, a, b) in [("l_a", "A", 0u32, 30u32), ("l_b", "B", 40u32, 80u32)] {
            let mut layer = Layer::new(
                id.into(),
                name.into(),
                LayerType::Audio {
                    path: "x.wav".into(),
                    volume: Animatable::new_constant(0.0),
                },
                duration,
            );
            layer.in_frame = a;
            layer.out_frame = b;
            comp.layers.push(layer);
        }
    }
    app.timeline_width = 400.0;
    app.timeline_start_frame = 0.0;
    app.timeline_zoom = 1.0;
    let layers = app.timeline_layers();
    let rows = build_timeline_display_rows_filtered(
        &layers,
        &app.expanded_timeline_layers,
        app.timeline_prop_filter,
    );
    let (timeline_start, visible_frames) = app.timeline_window(duration);
    let comp = app.project_model.active_composition();
    // With zoom 1.0 clip A spans 0..40px and clip B starts near 53px, so a
    // marquee ending at 45px overlaps only the first clip while covering both rows.
    let hits = timeline_marquee_hits(
        &rows, &layers, 400.0, timeline_start, visible_frames, 0.0, comp,
        0.0, 0.0, 45.0, 60.0,
    );
    assert_eq!(hits, (1, 0));
    let hits_both = timeline_marquee_hits(
        &rows, &layers, 400.0, timeline_start, visible_frames, 0.0, comp,
        0.0, 0.0, 400.0, 80.0,
    );
    assert_eq!(hits_both, (2, 0));
    // Shift-drag marquee repaints live and selects the covered layer on release.
    // Start on empty track space (past both clips) so the Shift-drag becomes a marquee.
    let mut down = mouse_event(CanvasPointerPhase::Down, 380.0, 30.0);
    down.modifiers.shift = true;
    assert!(app.on_canvas_pointer_event("kagari.timeline", down));
    assert!(app.timeline_marquee.is_some());
    assert!(app.canvas_state_fingerprint("kagari.timeline").is_none());
    let mut moved = mouse_event(CanvasPointerPhase::Moved, 10.0, 60.0);
    moved.modifiers.shift = true;
    assert!(app.on_canvas_pointer_event("kagari.timeline", moved));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Up, 10.0, 60.0),
    ));
    assert!(app.timeline_marquee.is_none());
    assert_eq!(app.selected_layer_id.as_deref(), Some("l_a"));
}

#[test]
fn accent_swatch_canvas_picks_hover_and_keyboard_actions() {
    let mut app = KagariStudio::new().unwrap();
    app.accent_swatches_size = (320.0, 32.0);
    // Swatch 2 center sits at local x = 40 * 2.5 = 100.
    assert!(app.on_canvas_pointer_event(
        "kagari.accent_swatches",
        mouse_event(CanvasPointerPhase::Moved, 100.0, 16.0),
    ));
    assert_eq!(app.accent_swatches_hover, Some(2));
    assert_eq!(
        app.canvas_cursor("kagari.accent_swatches", 100.0, 16.0),
        Some(ame_ui::CursorIcon::Pointer)
    );
    let fp_hover = app.canvas_state_fingerprint("kagari.accent_swatches");
    assert!(app.on_canvas_pointer_event(
        "kagari.accent_swatches",
        mouse_event(CanvasPointerPhase::Down, 100.0, 16.0),
    ));
    assert_eq!(app.accent_color, "#8b5cf6");
    let fp_selected = app.canvas_state_fingerprint("kagari.accent_swatches");
    assert_ne!(fp_selected, fp_hover, "accent change must repaint the swatches");
    app.on_canvas_pointer_event(
        "kagari.accent_swatches",
        mouse_event(CanvasPointerPhase::Leave, 100.0, 16.0),
    );
    assert_eq!(app.accent_swatches_hover, None);
    // Screen-reader action path selects the same swatch.
    let _ = app.handle_action(HostAction {
        name: "accent_swatch_4".to_owned(),
        value: None,
        target: None,
    });
    assert_eq!(app.accent_color, "#ef4444");
    let items = app.accent_swatches_accessibility_items();
    assert_eq!(items.len(), 8);
    assert_eq!(items[4].selected, Some(true));
    assert_eq!(items[2].selected, Some(false));
    assert_eq!(items[4].action.as_deref(), Some("accent_swatch_4"));
    // Outside the dots inside the canvas still hits nothing.
    assert_eq!(app.accent_swatch_slot_at(0.0, 0.0), None);
    assert_eq!(app.accent_swatch_slot_at(40.0, 16.0), None);
}

#[test]
fn graph_cursor_grabs_when_hovering_a_keyframe() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    app.graph_channel = GraphChannel::PositionX;
    for (frame, x) in [(0u32, 400.0f64), (60, 900.0)] {
        app.current_frame = frame;
        invoke(&mut app, "position_x_changed", Some(ActionValue::Number(x)));
        invoke(&mut app, "keyframe_position_2d", None);
    }
    app.graph_canvas_width = 400.0;
    app.graph_canvas_height = 200.0;
    app.timeline_zoom = 1.0;
    app.timeline_start_frame = 0.0;
    let duration = app.project_model.active_composition().duration_frames.max(1);
    let (timeline_start, visible_frames) = app.timeline_window(duration);
    let keys = {
        let comp = app.project_model.active_composition();
        let layer = &comp.layers[0];
        let camera = camera_for_layer(comp, layer);
        let light = light_for_layer(comp, layer);
        graph_channel_keys(layer, camera, light, None, None, None, app.graph_channel)
    };
    assert!(keys.len() >= 2, "position keyframes exist: {keys:?}");
    let (min_value, max_value) = graph_value_range(&keys);
    let (plot_left, plot_right, plot_top, plot_bottom) = (14.0, 386.0, 12.0, 188.0);
    let key_point = |frame: u32, value: f32| {
        (
            plot_left + (f64::from(frame) - timeline_start) / visible_frames * (plot_right - plot_left),
            plot_bottom
                - (f64::from(value) - f64::from(min_value))
                    / f64::from((max_value - min_value).max(f32::EPSILON))
                    * (plot_bottom - plot_top),
        )
    };
    let (kx, ky) = key_point(keys[0].0, keys[0].1);
    assert!(app.graph_key_near(kx, ky).is_some());
    assert_eq!(
        app.canvas_cursor("kagari.graph", kx, ky),
        Some(ame_ui::CursorIcon::Grab)
    );
    assert_eq!(app.graph_key_near(kx, ky + 30.0), None);
    assert_eq!(
        app.canvas_cursor("kagari.graph", kx, ky + 30.0),
        Some(ame_ui::CursorIcon::Crosshair)
    );
}

#[test]
fn accent_swatches_canvas_renders_in_settings() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{compare_snapshots, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "go_settings", None);
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            assert!(
                harness.app().accent_swatches_size.0 > 100.0,
                "accent swatches canvas must be laid out and drawn"
            );
            let base = harness.capture_snapshot().expect("base");
            harness.app_mut().accent_swatches_hover = Some(2);
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let hovered = harness.capture_snapshot().expect("hovered");
            let diff = compare_snapshots(&base, &hovered, 24).expect("compare");
            assert!(
                diff.changed_pixels > 10,
                "hover ring must render on the swatches canvas (changed={})",
                diff.changed_pixels
            );
            assert!(
                diff.changed_pixels < 4000,
                "hover ring change stays local to the swatch row (changed={})",
                diff.changed_pixels
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn asset_grid_scrollbar_geometry_tracks_scroll_and_hit() {
    assert!(asset_grid_scrollbar_geometry(300.0, 200.0, 200.0, 0.0).is_none());
    let g = asset_grid_scrollbar_geometry(300.0, 200.0, 600.0, 0.0).unwrap();
    assert_eq!(g.max_scroll, 400.0);
    assert!((g.thumb_h - 64.0).abs() < 1.0, "thumb_h={}", g.thumb_h);
    assert!((g.thumb.y0 - 4.0).abs() < 0.01);
    assert!(!asset_grid_scrollbar_hit(300.0, 200.0, 600.0, 0.0, 100.0, 30.0));
    assert!(asset_grid_scrollbar_hit(300.0, 200.0, 600.0, 0.0, 294.0, 30.0));
    let g2 = asset_grid_scrollbar_geometry(300.0, 200.0, 600.0, 200.0).unwrap();
    assert!(g2.thumb.y0 > g.thumb.y0 + 30.0);
    assert!(asset_grid_scrollbar_hit(300.0, 200.0, 600.0, 200.0, 294.0, g2.thumb.y0 + 5.0));
}

#[test]
fn asset_grid_scrollbar_drag_scrolls_and_updates_cursor() {
    use ame_ui::CursorIcon;
    let mut app = KagariStudio::new().unwrap();
    app.asset_grid_width = 300.0;
    app.asset_grid_height = 200.0;
    app.asset_grid_total_height = 600.0;
    app.asset_grid_scroll = 0.0;
    assert_eq!(
        app.canvas_cursor("kagari.asset_grid", 294.0, 30.0),
        Some(CursorIcon::NsResize)
    );
    assert_eq!(app.canvas_cursor("kagari.asset_grid", 4.0, 2.0), None);
    let fp0 = app.canvas_state_fingerprint("kagari.asset_grid");
    assert!(app.handle_asset_grid_pointer(mouse_event(CanvasPointerPhase::Down, 294.0, 30.0)));
    assert_eq!(app.canvas_cursor("kagari.asset_grid", 20.0, 30.0), Some(CursorIcon::NsResize));
    assert!(app.handle_asset_grid_pointer(mouse_event(CanvasPointerPhase::Moved, 294.0, 70.0)));
    assert!(app.asset_grid_scroll > 80.0, "scroll={}", app.asset_grid_scroll);
    assert_ne!(app.canvas_state_fingerprint("kagari.asset_grid"), fp0);
    assert!(app.handle_asset_grid_pointer(mouse_event(CanvasPointerPhase::Up, 294.0, 70.0)));
    assert!(app.asset_grid_scrollbar_drag.is_none());
    assert!(!app.asset_grid_scrollbar_hover);
    assert_eq!(app.canvas_cursor("kagari.asset_grid", 294.0, 30.0), Some(CursorIcon::NsResize));
    assert!(!app.handle_asset_grid_pointer(mouse_event(CanvasPointerPhase::Leave, 294.0, 30.0)));
    assert!(!app.asset_grid_scrollbar_hover);
}

#[test]
fn fx_bypass_shortcut_toggles_selected_layer_effects_enabled() {
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_glow", None);
    let id = app.selected_layer_id.clone().unwrap();
    assert!(app.project_model.active_composition().layers.iter()
        .find(|l| l.id == id).is_some_and(|l| l.effects_enabled && !l.effects.is_empty()));
    assert!(app.handle_global_key("\\", KeyModifiers::default()));
    assert!(!app.project_model.active_composition().layers.iter()
        .find(|l| l.id == id).is_some_and(|l| l.effects_enabled));
    assert!(app.handle_global_key("\\", KeyModifiers::default()));
    assert!(app.project_model.active_composition().layers.iter()
        .find(|l| l.id == id).is_some_and(|l| l.effects_enabled));
}

#[test]
fn fx_bypass_banner_draws_and_respects_clean_feed() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_glow", None);
            assert!(app.handle_global_key("\\", KeyModifiers::default()));
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.viewport").expect("bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let magenta = |img: &image::RgbaImage| -> u64 {
                let mut n = 0u64;
                for yy in (by + 8.0) as u32..(by + 34.0) as u32 {
                    for xx in (bx + 8.0) as u32..(bx + 340.0) as u32 {
                        let p = img.get_pixel(xx, yy).0;
                        if p[0] > 200 && p[1] < 150 && p[2] > 100 && p[2] < 200 { n += 1; }
                    }
                }
                n
            };
            let bypassed = harness.capture_snapshot().expect("bypassed");
            assert!(magenta(&bypassed) > 40, "FX OFF banner must draw (magenta={})", magenta(&bypassed));
            assert!(harness.app_mut().handle_global_key("\\", KeyModifiers::default()));
            harness.invalidate_for_benchmark_frame();
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            let enabled = harness.capture_snapshot().expect("enabled");
            assert!(magenta(&enabled) < 20, "FX ON must hide banner (magenta={})", magenta(&enabled));
            assert!(harness.app_mut().handle_global_key("\\", KeyModifiers::default()));
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            for _ in 0..6 { let _ = harness.render_frame_no_readback(); }
            let clean = harness.capture_snapshot().expect("clean");
            assert!(magenta(&clean) < 20, "clean feed must hide FX OFF banner (magenta={})", magenta(&clean));
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn scope_and_palette_context_menus_show_checked_state() {
    let fx = include_str!("../../../ui/ame/components/effect_panel.ame");
    for mode in ["parade", "waveform", "vectorscope", "histogram"] {
        let needle = format!(
            "action: color_scope_{mode}, checked: color_scope_mode == \"{mode}\""
        );
        assert_eq!(
            fx.matches(&needle).count(),
            2,
            "both scopes context menus must mark active {mode}"
        );
    }
    for src in [
        include_str!("../../../ui/ame/components/properties_panel.ame"),
        include_str!("../../../ui/ame/components/timeline.ame"),
        include_str!("../../../ui/ame/components/composition_panel.ame"),
    ] {
        assert!(
            src.contains("action: toggle_command_palette, checked: command_palette_open"),
            "command palette menu item must show checked state"
        );
    }
}

#[test]
fn timeline_scrollbar_geometry_and_drag_scrolls_layers() {
    use ame_ui::CursorIcon;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    for _ in 0..8 {
        invoke(&mut app, "add_solid_layer", None);
    }
    app.timeline_width = 600.0;
    app.timeline_canvas_height = 200.0;
    app.timeline_vertical_scroll = 0.0;
    let max_scroll = app.timeline_max_scroll_for_scrollbar(200.0);
    assert!(max_scroll > 0.0, "8 layers must overflow 200px timeline ({max_scroll})");
    let mut ev = |phase, x, y| CanvasPointerEvent {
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
    };
    assert_eq!(app.canvas_cursor("kagari.timeline", 594.0, 100.0), Some(CursorIcon::NsResize));
    assert_ne!(app.canvas_cursor("kagari.timeline", 100.0, 100.0), Some(CursorIcon::NsResize));
    let fp0 = app.canvas_state_fingerprint("kagari.timeline");
    assert_eq!(app.handle_timeline_scrollbar_pointer(&ev(CanvasPointerPhase::Down, 594.0, 30.0)), Some(true));
    assert_eq!(app.canvas_cursor("kagari.timeline", 100.0, 100.0), Some(CursorIcon::NsResize));
    assert_eq!(app.handle_timeline_scrollbar_pointer(&ev(CanvasPointerPhase::Moved, 594.0, 70.0)), Some(true));
    assert!(app.timeline_vertical_scroll > 0.0, "scroll={}", app.timeline_vertical_scroll);
    assert_ne!(app.canvas_state_fingerprint("kagari.timeline"), fp0);
    assert_eq!(app.handle_timeline_scrollbar_pointer(&ev(CanvasPointerPhase::Up, 594.0, 70.0)), Some(true));
    assert!(app.timeline_scrollbar_drag.is_none());
    assert!(!app.timeline_scrollbar_hover);
    assert_eq!(app.handle_timeline_scrollbar_pointer(&ev(CanvasPointerPhase::Leave, 594.0, 70.0)), None);
}

#[test]
fn bezier_handle_hover_updates_cursor_and_fingerprint() {
    use ame_ui::CursorIcon;
    let mut app = KagariStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Pen";
    for (phase, x, y) in [
        (CanvasPointerPhase::Down, 100.0, 100.0),
        (CanvasPointerPhase::Up, 100.0, 100.0),
        (CanvasPointerPhase::Down, 250.0, 100.0),
        (CanvasPointerPhase::Moved, 290.0, 140.0),
        (CanvasPointerPhase::Up, 290.0, 140.0),
        (CanvasPointerPhase::Down, 200.0, 260.0),
        (CanvasPointerPhase::Moved, 200.0, 260.0),
        (CanvasPointerPhase::Up, 200.0, 260.0),
        (CanvasPointerPhase::Down, 101.0, 101.0),
    ] {
        app.on_canvas_pointer_event("kagari.viewport", mouse_event(phase, x, y));
    }
    app.selected_tool = "Selection";
    assert_eq!(app.bezier_handle_hit_kind(290.0, 140.0), Some((1, 2)));
    assert_eq!(app.canvas_cursor("kagari.viewport", 290.0, 140.0), Some(CursorIcon::Move));
    assert_eq!(app.bezier_handle_hit_kind(100.0, 200.0), None);
    assert_ne!(app.canvas_cursor("kagari.viewport", 100.0, 200.0), Some(CursorIcon::Move));
    app.viewport_hover_pos = Some([290.0, 140.0]);
    let fp_hot = app.canvas_state_fingerprint("kagari.viewport");
    app.viewport_hover_pos = Some([100.0, 200.0]);
    assert_ne!(app.canvas_state_fingerprint("kagari.viewport"), fp_hot);
}

#[test]
fn mask_vertex_hover_updates_cursor_and_fingerprint() {
    use ame_ui::CursorIcon;
    use kagari_vfx::core::mask::Mask;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    let id = app.selected_layer_id.clone().unwrap();
    app.project_model.active_composition_mut().layers.iter_mut().find(|l| l.id == id).unwrap()
        .masks.push(Mask::new_rect("m1".into(), "Mask 1".into(), 10.0, 10.0, 100.0, 100.0));
    app.selected_mask_id = Some("m1".into());
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Selection";
    assert_eq!(app.mask_vertex_hit_index(10.0, 10.0), Some(0));
    assert_eq!(app.canvas_cursor("kagari.viewport", 10.0, 10.0), Some(CursorIcon::Move));
    assert_eq!(app.mask_vertex_hit_index(55.0, 55.0), None);
    assert_ne!(app.canvas_cursor("kagari.viewport", 55.0, 55.0), Some(CursorIcon::Move));
    app.viewport_hover_pos = Some([10.0, 10.0]);
    let fp = app.canvas_state_fingerprint("kagari.viewport");
    app.viewport_hover_pos = Some([55.0, 55.0]);
    assert_ne!(app.canvas_state_fingerprint("kagari.viewport"), fp);
}
