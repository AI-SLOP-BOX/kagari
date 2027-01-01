use super::*;
use ame_ui::app::{CanvasPointerPhase, Viewport};
use ame_ui::event::KeyModifiers;
use ame_ui::testing::{compare_snapshots, UiTestHarness};

#[test]
fn harness_viewport_drag_center_snap_draws_smart_guide_lines() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            app.add_shape_at([990.0, 570.0]);
            {
                let layer = &mut app.project_model.active_composition_mut().layers[0];
                layer.transform.scale =
                    kagari_vfx::core::timeline::Animatable::new_constant([400.0, 400.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            let _ = harness.capture_snapshot().expect("initial draw");
            let (left, top, scale_x, scale_y) = harness
                .app()
                .viewport_mapping
                .expect("viewport mapping populated");
            let start_x = left + 990.0 * scale_x + 40.0;
            let start_y = top + 570.0 * scale_y + 40.0;

            // Begin drag and move to an off-center position first (no snap).
            assert!(harness
                .canvas_pointer(
                    "kagari.viewport",
                    CanvasPointerPhase::Down,
                    start_x,
                    start_y,
                    KeyModifiers::default(),
                )
                .expect("drag down"));
            assert!(harness
                .canvas_pointer(
                    "kagari.viewport",
                    CanvasPointerPhase::Moved,
                    start_x + 50.0,
                    start_y + 50.0,
                    KeyModifiers::default(),
                )
                .expect("off-center move"));
            let off_center_snap = harness.capture_snapshot().expect("off-center snapshot");

            // Now move back onto comp center (960, 540): delta = (-30, -30) in comp space.
            assert!(harness
                .canvas_pointer(
                    "kagari.viewport",
                    CanvasPointerPhase::Moved,
                    start_x - 30.0 * scale_x,
                    start_y - 30.0 * scale_y,
                    KeyModifiers::default(),
                )
                .expect("center snap move"));
            let snapped_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert_eq!(snapped_pos, [960.0, 540.0], "must snap to comp center");

            let snapped_snap = harness.capture_snapshot().expect("snapped snapshot");
            let diff = compare_snapshots(&off_center_snap, &snapped_snap, 0).expect("diff");
            assert!(
                diff.changed_pixels > 0,
                "snapped center drag must render smart guide lines and SNAP HUD"
            );

            // Finish drag cleanly so undo/history is not left open.
            let _ = harness.canvas_pointer(
                "kagari.viewport",
                CanvasPointerPhase::Up,
                start_x - 30.0 * scale_x,
                start_y - 30.0 * scale_y,
                KeyModifiers::default(),
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_scale_and_rotation_drag_coalesce_and_show_hud() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            app.add_shape_at([960.0, 540.0]);
            {
                let layer = &mut app.project_model.active_composition_mut().layers[0];
                layer.transform.scale =
                    kagari_vfx::core::timeline::Animatable::new_constant([400.0, 400.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            let _ = harness.capture_snapshot().expect("initial draw");
            let mapping = harness
                .app()
                .viewport_mapping
                .expect("viewport mapping populated");
            let comp = harness.app().project_model.active_composition();
            let gizmo = crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                comp,
                &comp.layers[0],
                0,
                mapping,
            );
            let initial_scale = comp.layers[0].transform.scale.evaluate(0);

            // Drag top-left corner handle outward -> scale increases + single undo restores it.
            let corner = gizmo.corners[0];
            assert!(harness
                .canvas_drag(
                    "kagari.viewport",
                    corner,
                    (corner.0 - 30.0, corner.1 - 30.0),
                    8,
                )
                .expect("scale corner drag"));
            let scaled = harness.app().project_model.active_composition().layers[0]
                .transform
                .scale
                .evaluate(0);
            assert!(
                scaled[0] > initial_scale[0] && scaled[1] > initial_scale[1],
                "corner drag must scale layer up: {initial_scale:?} -> {scaled:?}"
            );
            harness.app_mut().undo_project();
            assert_eq!(
                harness.app().project_model.active_composition().layers[0]
                    .transform
                    .scale
                    .evaluate(0),
                initial_scale,
                "single undo must restore pre-scale size"
            );

            // Drag rotation handle -> rotation changes + single undo restores 0.0.
            let _ = harness.capture_snapshot().expect("refresh gizmo");
            let pre_rot_snap = harness.capture_snapshot().expect("pre-rotation snapshot");
            let rot_handle = gizmo.rotation_handle;
            let initial_rot = harness.app().project_model.active_composition().layers[0]
                .transform
                .rotation
                .evaluate(0);
            assert!(harness
                .canvas_pointer(
                    "kagari.viewport",
                    CanvasPointerPhase::Down,
                    rot_handle.0,
                    rot_handle.1,
                    KeyModifiers::default(),
                )
                .expect("rotation down"));
            assert!(harness
                .canvas_pointer(
                    "kagari.viewport",
                    CanvasPointerPhase::Moved,
                    rot_handle.0 + 45.0,
                    rot_handle.1 + 15.0,
                    KeyModifiers::default(),
                )
                .expect("rotation move"));
            let active_rot_snap = harness
                .capture_snapshot()
                .expect("active rotation protractor snapshot");
            assert!(
                compare_snapshots(&pre_rot_snap, &active_rot_snap, 0)
                    .expect("diff")
                    .changed_pixels
                    > 0,
                "active rotation drag must render protractor arc and angle HUD"
            );
            assert!(harness
                .canvas_pointer(
                    "kagari.viewport",
                    CanvasPointerPhase::Up,
                    rot_handle.0 + 45.0,
                    rot_handle.1 + 15.0,
                    KeyModifiers::default(),
                )
                .expect("rotation up"));
            let rotated = harness.app().project_model.active_composition().layers[0]
                .transform
                .rotation
                .evaluate(0);
            assert_ne!(
                rotated, initial_rot,
                "rotation handle drag must rotate layer"
            );
            harness.app_mut().undo_project();
            assert_eq!(
                harness.app().project_model.active_composition().layers[0]
                    .transform
                    .rotation
                    .evaluate(0),
                initial_rot,
                "single undo must restore pre-rotation angle"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_shape_and_mask_drag_value_updates_model() {
    use ame_ui::lang::Value;
    use kagari_vfx::core::timeline::{LayerType, ShapeType};

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    app.add_shape_at([960.0, 540.0]);
    invoke(&mut app, "toggle_shape_trim_paths", None);
    invoke(
        &mut app,
        "shape_width_changed",
        Some(ActionValue::Number(240.0)),
    );
    invoke(
        &mut app,
        "shape_trim_start_changed",
        Some(ActionValue::Number(25.0)),
    );
    invoke(&mut app, "add_rect_mask", None);
    invoke(
        &mut app,
        "mask_feather_changed",
        Some(ActionValue::Number(18.5)),
    );
    app.sync_bindings().expect("sync bindings");

    let comp = app.project_model.active_composition();
    let layer = &comp.layers[0];
    if let LayerType::Shape {
        shape_type: ShapeType::Rectangle { width, .. },
        ..
    } = &layer.layer_type
    {
        assert!((width.evaluate(0) - 240.0).abs() < 0.01);
    } else {
        panic!("expected rectangle shape layer");
    }
    let trim = layer.trim_paths.as_ref().expect("trim paths enabled");
    assert!((trim.start.evaluate(0) - 25.0).abs() < 0.01);
    assert!((layer.masks[0].feather.evaluate(0) - 18.5).abs() < 0.01);
    assert_eq!(app.ui.binding("shape_width"), Some(&Value::Float(240.0)));
    assert_eq!(
        app.ui.binding("shape_trim_start"),
        Some(&Value::Float(25.0))
    );
    assert_eq!(app.ui.binding("mask_feather"), Some(&Value::Float(18.5)));
}

#[test]
fn clean_feed_hides_viewport_guides_and_hud_without_touching_project() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::testing::compare_snapshots;
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            app.safe_area_visible = true;
            app.thirds_guide_visible = true;
            app.grid_visible = true;
            app.sync_bindings().expect("sync bindings");
            let project_before = serde_json::to_string(&app.project_model).unwrap();

            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness should build");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            // Let the fast proxy and follow-up full preview both land before the baseline capture
            // so the viewport image and RAM cache label stay stable across clean-feed toggles (kagari#7).
            for _ in 0..200 {
                let _ = harness.render_frame_no_readback();
                let _ = harness.render_frame_no_readback();
                if !harness.app().viewport_preview_inflight { break; }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            harness.app_mut().sync_bindings_logged();
            let with_guides = harness.capture_snapshot().expect("guides snapshot");
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            let clean = harness.capture_snapshot().expect("clean snapshot");
            let diff = compare_snapshots(&with_guides, &clean, 24).expect("compare");
            assert!(
                diff.changed_pixels > 2000,
                "clean feed must hide safe area, thirds, grid and HUD overlays"
            );
            assert_eq!(
                serde_json::to_string(&harness.app().project_model).unwrap(),
                project_before,
                "clean feed is a view-only toggle"
            );

            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            let restored = harness.capture_snapshot().expect("restored snapshot");
            let back = compare_snapshots(&with_guides, &restored, 24).expect("compare");
            assert!(
                back.changed_pixels < 200,
                "toggling clean feed off must restore overlays (changed_pixels={} bounds={:?})", back.changed_pixels, back.bounds
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn timeline_hover_readout_and_snap_badge_render() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind};
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..3 {
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness should build");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let idle = harness.capture_snapshot().expect("idle snapshot");
            let event = CanvasPointerEvent {
                phase: CanvasPointerPhase::Enter,
                kind: CanvasPointerKind::Mouse,
                pointer_id: None,
                x: 400.0,
                y: 40.0,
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
            harness
                .app_mut()
                .on_canvas_pointer_event("kagari.timeline", event);
            harness.invalidate_for_benchmark_frame();
            let hover = harness.capture_snapshot().expect("hover snapshot");
            let hover_diff = compare_snapshots(&idle, &hover, 24).expect("hover compare");
            assert!(
                hover_diff.changed_pixels > 100,
                "hovering the timeline should draw the hairline and timecode pill"
            );
            harness.app_mut().timeline_snap_frame = Some(60);
            harness.invalidate_for_benchmark_frame();
            let snapped = harness.capture_snapshot().expect("snap snapshot");
            let snap_diff = compare_snapshots(&hover, &snapped, 24).expect("snap compare");
            assert!(
                snap_diff.changed_pixels > 100,
                "magnetic snap should draw the SNAP confirmation badge"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn viewport_cursor_readout_shows_comp_coordinates_and_respects_clean_feed() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind};
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..3 {
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness should build");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let idle = harness.capture_snapshot().expect("idle snapshot");
            let event = CanvasPointerEvent {
                phase: CanvasPointerPhase::Enter,
                kind: CanvasPointerKind::Mouse,
                pointer_id: None,
                x: 400.0,
                y: 220.0,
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
            harness
                .app_mut()
                .on_canvas_pointer_event("kagari.viewport", event);
            harness.invalidate_for_benchmark_frame();
            let hover = harness.capture_snapshot().expect("hover snapshot");
            let hover_diff = compare_snapshots(&idle, &hover, 24).expect("hover compare");
            assert!(
                hover_diff.changed_pixels > 100,
                "viewport hover should draw the crosshair and coordinate pill"
            );
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            let clean = harness.capture_snapshot().expect("clean snapshot");
            let clean_diff = compare_snapshots(&hover, &clean, 24).expect("clean compare");
            assert!(
                clean_diff.changed_pixels > 1000,
                "clean feed should hide the cursor readout along with other HUD"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn graph_hover_crosshair_draws_cached_frame_timecode_pill() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind};
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "keyframe_position_2d", None);
            invoke(&mut app, "workspace_graph", None);
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness should build");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let idle = harness.capture_snapshot().expect("idle snapshot");
            let event = CanvasPointerEvent {
                phase: CanvasPointerPhase::Enter,
                kind: CanvasPointerKind::Mouse,
                pointer_id: None,
                x: 400.0,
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
            };
            harness
                .app_mut()
                .on_canvas_pointer_event("kagari.graph", event);
            harness.invalidate_for_benchmark_frame();
            let hover = harness.capture_snapshot().expect("hover snapshot");
            let diff = compare_snapshots(&idle, &hover, 24).expect("compare");
            assert!(
                diff.changed_pixels > 100,
                "graph hover should draw crosshair and frame/timecode pill"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn playhead_timecode_badge_highlights_when_on_selected_layer_key() {
    use kagari_vfx::core::property::Animatable;
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "keyframe_position_2d", None);
    app.sync_bindings().expect("sync bindings");
    assert!(app.current_frame_on_selected_layer_key());
    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let on_key = harness.capture_snapshot().expect("on-key snapshot");
    harness.app_mut().project_model.active_composition_mut().layers[0]
        .transform
        .position = Animatable::new_constant([960.0, 540.0]);
    harness.app_mut().sync_bindings().expect("sync bindings");
    harness.invalidate_for_benchmark_frame();
    let off_key = harness.capture_snapshot().expect("off-key snapshot");
    assert!(!harness.app().current_frame_on_selected_layer_key());
    let diff = compare_snapshots(&on_key, &off_key, 24).expect("compare");
    assert!(
        diff.changed_pixels > 20,
        "on-key playhead badge must be visually distinct"
    );
}

#[test]
fn graph_panel_header_displays_channel_label_and_keyframe_status() {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "keyframe_position_2d", None);
    invoke(&mut app, "workspace_graph", None);
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("graph_channel_label"),
        Some(&Value::String("位置 X".to_owned()))
    );
    assert_eq!(
        app.ui.binding("keyframe_status"),
        Some(&Value::String("1 キー".to_owned()))
    );
    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let with_labels = harness.capture_snapshot().expect("with labels");
    harness
        .app_mut()
        .ui
        .set_binding("graph_channel_label", Value::String(String::new()))
        .expect("blank channel label");
    harness
        .app_mut()
        .ui
        .set_binding("keyframe_status", Value::String(String::new()))
        .expect("blank keyframe status");
    harness.invalidate_for_benchmark_frame();
    let without = harness.capture_snapshot().expect("without labels");
    let diff = compare_snapshots(&with_labels, &without, 24).expect("compare");
    assert!(
        diff.changed_pixels > 50,
        "graph header must actually render the channel label and keyframe status"
    );
}

#[test]
fn paste_properties_button_lights_up_after_copying_layer_attributes() {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_solid_layer", None);
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("has_layer_attribute_clipboard"),
        Some(&Value::Bool(false))
    );
    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let before = harness.capture_snapshot().expect("before copy");
    invoke(harness.app_mut(), "copy_layer_attributes", None);
    harness.app_mut().sync_bindings().expect("sync bindings");
    harness.invalidate_for_benchmark_frame();
    let after = harness.capture_snapshot().expect("after copy");
    assert_eq!(
        harness.app().ui.binding("has_layer_attribute_clipboard"),
        Some(&Value::Bool(true))
    );
    let diff = compare_snapshots(&before, &after, 24).expect("compare");
    assert!(
        diff.changed_pixels > 50,
        "paste properties button must light up once the clipboard has attributes"
    );
}

#[test]
fn color_scope_buttons_highlight_active_mode() {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "workspace_color", None);
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("color_scope_mode"),
        Some(&Value::String("parade".to_owned()))
    );
    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let parade = harness.capture_snapshot().expect("parade active");
    invoke(harness.app_mut(), "color_scope_waveform", None);
    harness.app_mut().sync_bindings().expect("sync bindings");
    harness.invalidate_for_benchmark_frame();
    let waveform = harness.capture_snapshot().expect("waveform active");
    assert_eq!(
        harness.app().ui.binding("color_scope_mode"),
        Some(&Value::String("waveform".to_owned()))
    );
    let diff = compare_snapshots(&parade, &waveform, 24).expect("compare");
    assert!(
        diff.changed_pixels > 100,
        "switching scope mode must visibly change the active button"
    );
}

#[test]
fn transform_keyframe_diamonds_reflect_on_key_and_animated_state() {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    app.sync_bindings().expect("sync bindings");
    assert_eq!(app.ui.binding("key_state_position"), Some(&Value::Int(0)));
    assert_eq!(app.ui.binding("key_state_opacity"), Some(&Value::Int(0)));

    invoke(&mut app, "keyframe_position_2d", None);
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("key_state_position"),
        Some(&Value::Int(2)),
        "diamond must be active when a key sits on the playhead"
    );

    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let on_key = harness.capture_snapshot().expect("on-key snapshot");
    harness.app_mut().current_frame = 10;
    harness.app_mut().sync_bindings().expect("sync bindings");
    harness.invalidate_for_benchmark_frame();
    let animated = harness.capture_snapshot().expect("animated snapshot");
    assert_eq!(
        harness.app().ui.binding("key_state_position"),
        Some(&Value::Int(1)),
        "diamond must switch to animated tone when playhead leaves the key"
    );
    let diff = compare_snapshots(&on_key, &animated, 24).expect("compare");
    assert!(
        diff.changed_pixels > 50,
        "keyframe diamond tone must visibly change between on-key and animated"
    );
}

#[test]
fn composition_markers_draw_pins_and_hover_labels_on_timeline() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind};
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    app.sync_bindings().expect("sync bindings");
    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let no_marker = harness.capture_snapshot().expect("no marker");
    harness.app_mut().current_frame = 60;
    invoke(harness.app_mut(), "add_timeline_marker", None);
    harness.app_mut().sync_bindings().expect("sync bindings");
    harness.invalidate_for_benchmark_frame();
    let with_pin = harness.capture_snapshot().expect("with pin");
    let pin_diff = compare_snapshots(&no_marker, &with_pin, 24).expect("pin compare");
    assert!(
        pin_diff.changed_pixels > 50,
        "composition marker must draw a pin and guide on the timeline"
    );
    let duration = harness
        .app()
        .project_model
        .active_composition()
        .duration_frames;
    let (start, span) = harness.app().timeline_window(duration);
    let mx = harness.app().timeline_width * (60.0 - start) / span.max(1.0);
    let event = CanvasPointerEvent {
        phase: CanvasPointerPhase::Enter,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        x: mx,
        y: 10.0,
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
    harness
        .app_mut()
        .on_canvas_pointer_event("kagari.timeline", event);
    harness.invalidate_for_benchmark_frame();
    let with_label = harness.capture_snapshot().expect("with label");
    let label_diff = compare_snapshots(&with_pin, &with_label, 24).expect("label compare");
    assert!(
        label_diff.changed_pixels > 50,
        "hovering a composition marker must reveal its label pill"
    );
}

#[test]
fn effect_parameter_diamond_reflects_keyframe_state() {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    app.add_effect("blur");
    app.sync_bindings().expect("sync bindings");
    fn key_state(app: &KagariStudio) -> i64 {
        let Some(Value::List(params)) = app.ui.binding("effect_parameters") else {
            panic!("effect_parameters missing");
        };
        match params.first() {
            Some(Value::Record(fields)) => match fields.get("key_state") {
                Some(Value::Int(v)) => *v,
                other => panic!("unexpected key_state: {other:?}"),
            },
            other => panic!("unexpected parameter record: {other:?}"),
        }
    }
    assert_eq!(key_state(&app), 0, "constant parameter must be neutral");

    app.keyframe_selected_effect_parameter("blur_radius");
    app.current_frame = 0;
    app.sync_bindings().expect("sync bindings");
    assert_eq!(key_state(&app), 2, "on-key parameter must be active");

    app.current_frame = 10;
    app.sync_bindings().expect("sync bindings");
    assert_eq!(key_state(&app), 1, "animated parameter away from key must be secondary");

    let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
        .expect("harness should build");
    for _ in 0..4 {
        let _ = harness.render_frame_no_readback();
    }
    let animated = harness.capture_snapshot().expect("animated");
    harness.app_mut().current_frame = 0;
    harness.app_mut().sync_bindings().expect("sync bindings");
    harness.invalidate_for_benchmark_frame();
    let on_key = harness.capture_snapshot().expect("on key");
    let diff = compare_snapshots(&animated, &on_key, 24).expect("compare");
    assert!(
        diff.changed_pixels > 50,
        "effect parameter diamond tone must be visibly distinct"
    );
}
