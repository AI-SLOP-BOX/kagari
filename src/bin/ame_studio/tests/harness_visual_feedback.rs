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
