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
