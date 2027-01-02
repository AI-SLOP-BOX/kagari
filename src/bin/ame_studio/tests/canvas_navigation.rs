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

#[test]
fn nle_clip_hover_draws_highlight_and_info_pill_and_respects_clean_feed() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{compare_snapshots, resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "toggle_timeline_nle_mode", None);
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let event = |phase| CanvasPointerEvent {
                phase,
                kind: CanvasPointerKind::Mouse,
                pointer_id: None,
                x: 420.0,
                y: 56.0,
                button: None,
                modifiers: KeyModifiers::default(),
                pressure: None,
                tilt: None,
                coalesced_samples: Vec::new(),
                click_count: 1,
                space_pressed: false,
                delta_x: 0.0,
                delta_y: 0.0,
                locked: false,
            };
            harness.app_mut().on_canvas_pointer_event(
                "kagari.timeline",
                event(CanvasPointerPhase::Enter),
            );
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let hover = harness.capture_snapshot().expect("hover");
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.app_mut().on_canvas_pointer_event(
                "kagari.timeline",
                event(CanvasPointerPhase::Leave),
            );
            harness.invalidate_for_benchmark_frame();
            for _ in 0..6 {
                let _ = harness.render_frame_no_readback();
            }
            let clean_base = harness.capture_snapshot().expect("clean base");
            let clean_diff = compare_snapshots(&hover, &clean_base, 24).expect("compare");
            assert!(
                clean_diff.changed_pixels > 800,
                "clean feed should hide NLE clip hover outline and pill (changed={})",
                clean_diff.changed_pixels
            );
            let cb = resolve_canvas_bounds_any(&harness, "kagari.timeline").expect("bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let nle_hover_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let mut n = 0u64;
                for yy in (by + 22.0) as u32..(by + 90.0) as u32 {
                    for xx in (bx + 40.0) as u32..(bx + 420.0) as u32 {
                        let (pa, pb) = (a.get_pixel(xx, yy).0, b.get_pixel(xx, yy).0);
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) { n += 1; }
                    }
                }
                n
            };
            // With clean feed settled, hovering again must draw zero overlay pixels.
            harness.app_mut().on_canvas_pointer_event(
                "kagari.timeline",
                event(CanvasPointerPhase::Enter),
            );
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let clean_hover = harness.capture_snapshot().expect("clean hover");
            let hover_again_diff =
                compare_snapshots(&clean_base, &clean_hover, 24).expect("compare clean hover");
            let hover_again_local = nle_hover_diff(&clean_base, &clean_hover);
            assert!(hover_again_local < 40,
                "clean feed must draw no timeline hover overlay on Enter (local={}, full={})",
                hover_again_local, hover_again_diff.changed_pixels);
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn nle_timeline_draws_work_area_overlay_and_restores_cleanly() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{compare_snapshots, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "toggle_timeline_nle_mode", None);
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let without_range = harness.capture_snapshot().expect("no range");
            harness.app_mut().playback_range = Some((30, 90));
            harness.invalidate_for_benchmark_frame();
            let with_range = harness.capture_snapshot().expect("with range");
            let diff = compare_snapshots(&without_range, &with_range, 24).expect("compare");
            assert!(
                diff.changed_pixels > 5000,
                "NLE mode should draw work area dimming, span bar and handles (changed={})",
                diff.changed_pixels
            );
            harness.app_mut().playback_range = None;
            harness.invalidate_for_benchmark_frame();
            let restored = harness.capture_snapshot().expect("restored");
            let back = compare_snapshots(&without_range, &restored, 24).expect("compare back");
            assert!(back.changed_pixels < 1500, "clearing work area restores NLE view (changed={})", back.changed_pixels);
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn motion_path_draws_for_animated_position_and_respects_toggle() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{compare_snapshots, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            for (frame, x, y) in [(0, 480.0, 700.0), (60, 980.0, 320.0), (120, 1440.0, 700.0)] {
                app.current_frame = frame;
                invoke(&mut app, "position_x_changed", Some(ActionValue::Number(x)));
                invoke(&mut app, "position_y_changed", Some(ActionValue::Number(y)));
                invoke(&mut app, "keyframe_position_2d", None);
            }
            app.current_frame = 40;
            app.sync_bindings().expect("sync");
            assert!(app.motion_path_visible, "motion path is on by default");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let with_path = harness.capture_snapshot().expect("with path");
            invoke(harness.app_mut(), "toggle_motion_path_visible", None);
            harness.invalidate_for_benchmark_frame();
            let without_path = harness.capture_snapshot().expect("without path");
            let diff = compare_snapshots(&with_path, &without_path, 24).expect("compare");
            assert!(
                diff.changed_pixels > 300,
                "motion path overlay should render curve and key diamonds (changed={})",
                diff.changed_pixels
            );
            invoke(harness.app_mut(), "toggle_motion_path_visible", None);
            harness.invalidate_for_benchmark_frame();
            let restored = harness.capture_snapshot().expect("restored");
            let back = compare_snapshots(&with_path, &restored, 24).expect("compare back");
            assert!(
                back.changed_pixels < 400,
                "toggling motion path back restores pixels (changed={})",
                back.changed_pixels
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn viewport_hover_layer_outline_previews_hovered_layer_box() {
    use kagari_vfx::core::timeline::Animatable;
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
            use ame_ui::event::KeyModifiers;
            use ame_ui::testing::{compare_snapshots, UiTestHarness};
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            {
                let comp = app.project_model.active_composition_mut();
                comp.layers[0].transform.position = Animatable::new_constant([720.0, 500.0]);
                comp.layers[0].transform.scale = Animatable::new_constant([32.0, 32.0]);
                comp.layers[1].transform.position = Animatable::new_constant([1120.0, 560.0]);
                comp.layers[1].transform.scale = Animatable::new_constant([34.0, 34.0]);
            }
            let sel = app.project_model.active_composition().layers[1].id.clone();
            app.select_layer_for_editing(Some(sel));
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let mapping = harness.app().viewport_mapping.unwrap();
            let local = |cx: f64, cy: f64| {
                (mapping.0 + cx * mapping.2, mapping.1 + cy * mapping.3)
            };
            assert_eq!(
                harness
                    .app()
                    .hit_test_layer_at_point([560.0, 440.0])
                    .map(|(id, _, _)| id),
                harness.app().project_model.active_composition().layers.get(0).map(|l| l.id.clone()),
                "shared hit test must resolve the unselected bottom layer"
            );
            let send_hover = |h: &mut UiTestHarness<KagariStudio>, lx: f64, ly: f64| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.viewport",
                    CanvasPointerEvent {
                        phase: CanvasPointerPhase::Enter,
                        kind: CanvasPointerKind::Mouse,
                        pointer_id: None,
                        x: lx,
                        y: ly,
                        button: None,
                        modifiers: KeyModifiers::default(),
                        pressure: None,
                        tilt: None,
                        coalesced_samples: Vec::new(),
                        click_count: 1,
                        space_pressed: false,
                        delta_x: 0.0,
                        delta_y: 0.0,
                        locked: false,
                    },
                );
                h.invalidate_for_benchmark_frame();
                let _ = h.render_frame_no_readback();
                h.capture_snapshot().expect("snapshot")
            };
            let (lx, ly) = local(560.0, 440.0);
            let over_layer0 = send_hover(&mut harness, lx, ly);
            let (ex, ey) = local(60.0, 60.0);
            let over_empty = send_hover(&mut harness, ex, ey);
            let diff = compare_snapshots(&over_layer0, &over_empty, 24).expect("compare");
            assert!(
                diff.changed_pixels > 400,
                "hovering an unselected layer should draw its preview box and chip (changed={})",
                diff.changed_pixels
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn nle_trim_edge_hover_draws_gold_bar_and_trim_tag() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{compare_snapshots, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "toggle_timeline_nle_mode", None);
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let hover_at = |h: &mut UiTestHarness<KagariStudio>, lx: f64| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.timeline",
                    CanvasPointerEvent {
                        phase: CanvasPointerPhase::Moved,
                        kind: CanvasPointerKind::Mouse,
                        pointer_id: None,
                        x: lx,
                        y: 36.0,
                        button: None,
                        modifiers: KeyModifiers::default(),
                        pressure: None,
                        tilt: None,
                        coalesced_samples: Vec::new(),
                        click_count: 1,
                        space_pressed: false,
                        delta_x: 0.0,
                        delta_y: 0.0,
                        locked: false,
                    },
                );
                h.invalidate_for_benchmark_frame();
                let _ = h.render_frame_no_readback();
                h.capture_snapshot().expect("snapshot")
            };
            let body = hover_at(&mut harness, 220.0);
            let edge = hover_at(&mut harness, 44.0);
            let diff = compare_snapshots(&body, &edge, 24).expect("compare");
            assert!(
                diff.changed_pixels > 300,
                "trim-edge hover should add gold bar and TRIM IN tag (changed={})",
                diff.changed_pixels
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn graph_hover_snaps_to_keyframe_with_gold_readout() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{compare_snapshots, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "keyframe_position_2d", None);
            app.current_frame = 60;
            invoke(&mut app, "position_x_changed", Some(ActionValue::Number(1400.0)));
            invoke(&mut app, "keyframe_position_2d", None);
            app.current_frame = 0;
            invoke(&mut app, "workspace_graph", None);
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let hover = |h: &mut UiTestHarness<KagariStudio>, lx: f64| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.graph",
                    CanvasPointerEvent {
                        phase: CanvasPointerPhase::Moved,
                        kind: CanvasPointerKind::Mouse,
                        pointer_id: None,
                        x: lx,
                        y: 30.0,
                        button: None,
                        modifiers: KeyModifiers::default(),
                        pressure: None,
                        tilt: None,
                        coalesced_samples: Vec::new(),
                        click_count: 1,
                        space_pressed: false,
                        delta_x: 0.0,
                        delta_y: 0.0,
                        locked: false,
                    },
                );
                h.invalidate_for_benchmark_frame();
                let _ = h.render_frame_no_readback();
                h.capture_snapshot().expect("snapshot")
            };
            let between = hover(&mut harness, 130.0);
            let on_key = hover(&mut harness, 162.0);
            let snap_diff = compare_snapshots(&between, &on_key, 24).expect("compare");
            assert!(
                snap_diff.changed_pixels > 200,
                "key hover should switch to gold snapped readout (changed={})",
                snap_diff.changed_pixels
            );
            let on_key2 = hover(&mut harness, 165.0);
            let stable = compare_snapshots(&on_key, &on_key2, 24).expect("compare stable");
            assert!(
                stable.changed_pixels < 900,
                "snap zone should keep the same key readout (changed={})",
                stable.changed_pixels
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn timeline_property_key_hover_snaps_to_gold_readout() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{compare_snapshots, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            let lid = app.project_model.active_composition().layers[0].id.clone();
            app.expanded_timeline_layers.insert(lid);
            invoke(&mut app, "keyframe_position_2d", None);
            app.current_frame = 60;
            invoke(&mut app, "position_x_changed", Some(ActionValue::Number(1400.0)));
            invoke(&mut app, "keyframe_position_2d", None);
            app.current_frame = 0;
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let hover = |h: &mut UiTestHarness<KagariStudio>, lx: f64| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.timeline",
                    CanvasPointerEvent {
                        phase: CanvasPointerPhase::Moved,
                        kind: CanvasPointerKind::Mouse,
                        pointer_id: None,
                        x: lx,
                        y: 60.0,
                        button: None,
                        modifiers: KeyModifiers::default(),
                        pressure: None,
                        tilt: None,
                        coalesced_samples: Vec::new(),
                        click_count: 1,
                        space_pressed: false,
                        delta_x: 0.0,
                        delta_y: 0.0,
                        locked: false,
                    },
                );
                h.invalidate_for_benchmark_frame();
                let _ = h.render_frame_no_readback();
                h.capture_snapshot().expect("snapshot")
            };
            let away = hover(&mut harness, 140.0);
            let on_key = hover(&mut harness, 106.0);
            let diff = compare_snapshots(&away, &on_key, 24).expect("compare");
            assert!(
                diff.changed_pixels > 300,
                "key hover should paint gold halo/pill (changed={})",
                diff.changed_pixels
            );
            let on_key2 = hover(&mut harness, 105.5);
            let stable = compare_snapshots(&on_key, &on_key2, 24).expect("compare stable");
            assert!(
                stable.changed_pixels < 900,
                "snap zone should keep the same gold readout (changed={})",
                stable.changed_pixels
            );
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let clean = hover(&mut harness, 106.0);
            let clean2 = hover(&mut harness, 140.0);
            let clean_diff = compare_snapshots(&clean, &clean2, 24).expect("compare clean");
            assert!(
                clean_diff.changed_pixels < 400,
                "clean feed should hide key hover feedback (changed={})",
                clean_diff.changed_pixels
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}

#[test]
fn timeline_property_key_right_click_cycles_interpolation() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
    use ame_ui::event::{KeyModifiers, PointerButton};
    use ame_ui::testing::UiTestHarness;
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            let lid = app.project_model.active_composition().layers[0].id.clone();
            app.expanded_timeline_layers.insert(lid.clone());
            invoke(&mut app, "keyframe_position_2d", None);
            app.current_frame = 60;
            invoke(&mut app, "position_x_changed", Some(ActionValue::Number(1400.0)));
            invoke(&mut app, "keyframe_position_2d", None);
            app.current_frame = 0;
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let right_click = |h: &mut UiTestHarness<KagariStudio>| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.timeline",
                    CanvasPointerEvent {
                        phase: CanvasPointerPhase::Down,
                        kind: CanvasPointerKind::Mouse,
                        pointer_id: None,
                        x: 106.0,
                        y: 60.0,
                        button: Some(PointerButton::Secondary),
                        modifiers: KeyModifiers::default(),
                        pressure: None,
                        tilt: None,
                        coalesced_samples: Vec::new(),
                        click_count: 1,
                        space_pressed: false,
                        delta_x: 0.0,
                        delta_y: 0.0,
                        locked: false,
                    },
                );
                let _ = h.render_frame_no_readback();
            };
            let interp = |h: &UiTestHarness<KagariStudio>| {
                h.app()
                    .project_model
                    .active_composition()
                    .layers
                    .iter()
                    .find(|l| l.id == lid)
                    .and_then(|l| l.transform.position.keyframes())
                    .and_then(|keys| keys.iter().find(|k| k.frame == 60))
                    .map(|k| format!("{:?}", k.interpolation))
                    .unwrap_or_default()
            };
            assert!(interp(&harness).starts_with("Linear"), "{}", interp(&harness));
            right_click(&mut harness);
            assert!(
                interp(&harness).starts_with("Bezier"),
                "{}",
                interp(&harness)
            );
            right_click(&mut harness);
            assert!(interp(&harness).contains("Hold"), "{}", interp(&harness));
            right_click(&mut harness);
            assert!(
                interp(&harness).starts_with("Linear"),
                "{}",
                interp(&harness)
            );
        })
        .expect("spawn")
        .join()
        .expect("join");
}
