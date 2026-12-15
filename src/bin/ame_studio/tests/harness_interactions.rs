use super::*;
use ame_ui::app::Viewport;
use ame_ui::event::KeyModifiers;
use ame_ui::testing::{compare_snapshots, UiTestHarness};

#[test]
fn harness_timeline_drag_scrubs_playhead_and_updates_snapshot() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            assert_eq!(harness.app().current_frame, 0);
            let before = harness.capture_snapshot().expect("before snapshot");
            let consumed = harness
                .canvas_drag("kagari.timeline", (220.0, 12.0), (460.0, 12.0), 12)
                .expect("timeline drag");
            assert!(consumed, "timeline ruler drag must be consumed");
            assert!(
                harness.app().current_frame > 0,
                "timeline ruler drag must advance current_frame"
            );

            let after = harness.capture_snapshot().expect("after snapshot");
            let diff = compare_snapshots(&before, &after, 0).expect("snapshot diff");
            assert!(
                diff.changed_pixels > 0,
                "headless snapshot must visually reflect playhead scrub"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_viewport_drag_moves_selected_layer_and_updates_snapshot() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            let before = harness.capture_snapshot().expect("before snapshot");
            let (left, top, scale_x, scale_y) = harness
                .app()
                .viewport_mapping
                .expect("viewport mapping populated after initial draw");
            let comp = harness.app().project_model.active_composition();
            // Offset away from the center 3D light gizmo (>14px) while staying inside the solid layer.
            let start_x = left + f64::from(comp.width) * 0.5 * scale_x + 40.0;
            let start_y = top + f64::from(comp.height) * 0.5 * scale_y + 40.0;
            let initial_pos = comp.layers[0].transform.position.evaluate(0);

            let consumed = harness
                .canvas_drag(
                    "kagari.viewport",
                    (start_x, start_y),
                    (start_x + 120.0, start_y + 60.0),
                    12,
                )
                .expect("viewport drag");
            assert!(consumed, "viewport layer drag must be consumed");

            let moved_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert!(
                moved_pos[0] > initial_pos[0] && moved_pos[1] > initial_pos[1],
                "layer position should move right/down: {initial_pos:?} -> {moved_pos:?}"
            );

            let after = harness.capture_snapshot().expect("after snapshot");
            let diff = compare_snapshots(&before, &after, 0).expect("snapshot diff");
            assert!(
                diff.changed_pixels > 0,
                "headless snapshot must visually reflect dragged layer"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_viewport_scroll_pans_and_zooms_headlessly() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            let initial_pan = harness.app().viewport_pan;
            let panned = harness
                .canvas_scroll(
                    "kagari.viewport",
                    200.0,
                    150.0,
                    48.0,
                    -24.0,
                    KeyModifiers::default(),
                )
                .expect("viewport pan scroll");
            assert!(panned, "viewport scroll must pan canvas");
            assert_ne!(harness.app().viewport_pan, initial_pan);

            let initial_zoom = harness.app().zoom.clone();
            let zoomed = harness
                .canvas_scroll(
                    "kagari.viewport",
                    200.0,
                    150.0,
                    0.0,
                    -120.0,
                    KeyModifiers {
                        alt: true,
                        ..KeyModifiers::default()
                    },
                )
                .expect("viewport zoom scroll");
            assert!(zoomed, "Alt+scroll must zoom viewport");
            assert_ne!(harness.app().zoom, initial_zoom);
        })
        .unwrap()
        .join()
        .unwrap();
}
