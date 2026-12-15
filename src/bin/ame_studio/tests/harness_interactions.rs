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
            app.background_render = false;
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
            app.background_render = false;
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
            app.background_render = false;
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

#[test]
fn harness_viewport_drag_coalesces_into_single_undo_step() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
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

            let _ = harness.capture_snapshot().expect("initial draw");
            let (left, top, scale_x, scale_y) = harness
                .app()
                .viewport_mapping
                .expect("viewport mapping populated");
            let comp = harness.app().project_model.active_composition();
            let start_x = left + f64::from(comp.width) * 0.5 * scale_x + 40.0;
            let start_y = top + f64::from(comp.height) * 0.5 * scale_y + 40.0;
            let initial_pos = comp.layers[0].transform.position.evaluate(0);

            assert!(harness
                .canvas_drag(
                    "kagari.viewport",
                    (start_x, start_y),
                    (start_x + 120.0, start_y + 60.0),
                    12,
                )
                .expect("viewport drag"));
            let moved_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert_ne!(moved_pos, initial_pos);

            // A 12-step continuous drag must undo in a single Ctrl+Z step, not 12 micro-steps.
            harness.app_mut().undo_project();
            let undone_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert_eq!(
                undone_pos, initial_pos,
                "single undo after multi-step drag must restore pre-drag position"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_locked_layer_ignores_viewport_drag() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            let layer_id = app.project_model.active_composition().layers[0].id.clone();
            invoke(
                &mut app,
                "toggle_layer_lock",
                Some(ActionValue::Text(layer_id)),
            );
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
            let comp = harness.app().project_model.active_composition();
            assert!(comp.layers[0].locked);
            let start_x = left + f64::from(comp.width) * 0.5 * scale_x + 40.0;
            let start_y = top + f64::from(comp.height) * 0.5 * scale_y + 40.0;
            let initial_pos = comp.layers[0].transform.position.evaluate(0);

            let _ = harness
                .canvas_drag(
                    "kagari.viewport",
                    (start_x, start_y),
                    (start_x + 120.0, start_y + 60.0),
                    8,
                )
                .expect("locked viewport drag");
            let after_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert_eq!(
                after_pos, initial_pos,
                "locked layer must never move on viewport drag"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_resize_keeps_viewport_mapping_accurate_for_drag() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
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

            let _ = harness.capture_snapshot().expect("initial 1440x900 draw");
            let before_mapping = harness.app().viewport_mapping.expect("mapping at 1440x900");

            harness
                .resize(Viewport {
                    width: 1024,
                    height: 768,
                })
                .expect("resize to 1024x768");
            let _ = harness.capture_snapshot().expect("redraw at 1024x768");
            let after_mapping = harness.app().viewport_mapping.expect("mapping at 1024x768");
            assert_ne!(
                after_mapping, before_mapping,
                "viewport mapping must update after window resize"
            );

            let comp = harness.app().project_model.active_composition();
            let start_x = after_mapping.0 + f64::from(comp.width) * 0.5 * after_mapping.2 + 30.0;
            let start_y = after_mapping.1 + f64::from(comp.height) * 0.5 * after_mapping.3 + 30.0;
            let initial_pos = comp.layers[0].transform.position.evaluate(0);

            assert!(harness
                .canvas_drag(
                    "kagari.viewport",
                    (start_x, start_y),
                    (start_x + 90.0, start_y + 45.0),
                    10,
                )
                .expect("post-resize viewport drag"));
            let moved_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert!(
                moved_pos[0] > initial_pos[0] && moved_pos[1] > initial_pos[1],
                "post-resize drag must still hit and move layer: {initial_pos:?} -> {moved_pos:?}"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_focused_textfield_blocks_playback_and_delete_shortcuts() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "workspace_text", None);
            invoke(&mut app, "add_text_layer", None);
            invoke(&mut app, "properties_section_content", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            assert!(
                harness
                    .type_text_in_field("テキストを入力", "Hello World")
                    .unwrap_or(false),
                "text field must accept spaces without triggering playback"
            );
            assert!(
                !harness.app().is_playing,
                "typing Space inside TextField must not toggle playback"
            );
            assert!(
                harness
                    .press_text_key_in_field("テキストを入力", "Backspace", KeyModifiers::default())
                    .unwrap_or(false),
                "Backspace inside TextField must edit text"
            );
            assert_eq!(
                harness
                    .app()
                    .project_model
                    .active_composition()
                    .layers
                    .len(),
                1,
                "Backspace inside TextField must not delete the selected layer"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_overlapping_layers_select_and_drag_topmost_layer() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            // Background full-comp solid at (960, 540)
            invoke(&mut app, "add_solid_layer", None);
            let bg_id = app.project_model.active_composition().layers[0].id.clone();
            // Foreground shape scaled to 400% (400x400px) at (1120, 540), covering x=920..1320
            app.add_shape_at([1120.0, 540.0]);
            let fg_id = app.project_model.active_composition().layers[1].id.clone();
            app.project_model.active_composition_mut().layers[1]
                .transform
                .scale = kagari_vfx::core::timeline::Animatable::new_constant([400.0, 400.0]);
            // Select background first so we also verify clicking foreground switches selection
            app.selected_layer_id = Some(bg_id.clone());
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
            // Click/drag inside the foreground shape (comp x=1060, y=540):
            // 100 comp-px (~25.7 screen-px) away from the center 3D light gizmo (>14px),
            // overlapping both the background solid and the topmost foreground shape.
            let start_x = left + 1060.0 * scale_x;
            let start_y = top + 540.0 * scale_y;
            let bg_before = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            let fg_before = harness.app().project_model.active_composition().layers[1]
                .transform
                .position
                .evaluate(0);

            assert!(
                harness
                    .canvas_drag(
                        "kagari.viewport",
                        (start_x, start_y),
                        (start_x + 80.0, start_y + 40.0),
                        8,
                    )
                    .expect("overlapping viewport drag")
            );

            assert_eq!(
                harness.app().selected_layer_id.as_deref(),
                Some(fg_id.as_str()),
                "clicking overlapping region must select the topmost foreground layer, not background"
            );
            let comp = harness.app().project_model.active_composition();
            assert_eq!(
                comp.layers[0].transform.position.evaluate(0),
                bg_before,
                "background layer must stay put when dragging foreground layer"
            );
            assert_ne!(
                comp.layers[1].transform.position.evaluate(0),
                fg_before,
                "topmost foreground layer must move on drag"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_hidden_layer_cannot_be_grabbed_and_updates_snapshot() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            let layer_id = app.project_model.active_composition().layers[0].id.clone();
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            let visible_snap = harness.capture_snapshot().expect("visible snapshot");
            let (left, top, scale_x, scale_y) = harness
                .app()
                .viewport_mapping
                .expect("viewport mapping populated");
            let comp = harness.app().project_model.active_composition();
            let start_x = left + f64::from(comp.width) * 0.5 * scale_x + 40.0;
            let start_y = top + f64::from(comp.height) * 0.5 * scale_y + 40.0;
            let initial_pos = comp.layers[0].transform.position.evaluate(0);

            invoke(
                harness.app_mut(),
                "toggle_layer_visibility",
                Some(ActionValue::Text(layer_id)),
            );
            harness.app_mut().sync_bindings().expect("sync bindings");
            harness.refresh().expect("refresh after hide");

            let hidden_snap = harness.capture_snapshot().expect("hidden snapshot");
            let diff = compare_snapshots(&visible_snap, &hidden_snap, 0).expect("snapshot diff");
            assert!(
                diff.changed_pixels > 0,
                "hiding layer must immediately change rendered snapshot"
            );

            let _ = harness
                .canvas_drag(
                    "kagari.viewport",
                    (start_x, start_y),
                    (start_x + 120.0, start_y + 60.0),
                    8,
                )
                .expect("drag over hidden layer");
            let after_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert_eq!(
                after_pos, initial_pos,
                "hidden layer must not be grabbed or moved via viewport drag"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_color_wheel_drag_coalesces_into_single_undo_step() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "workspace_color", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            let _ = harness.capture_snapshot().expect("initial color draw");
            let initial_values = harness.app().current_color_wheel_values();

            let dragged = harness
                .canvas_drag("kagari.color_wheels", (60.0, 80.0), (105.0, 35.0), 10)
                .expect("color wheel drag");
            assert!(dragged, "color wheel drag must be consumed");

            let moved_values = harness.app().current_color_wheel_values();
            assert_ne!(
                moved_values, initial_values,
                "10-step color wheel drag must change color grading values"
            );

            harness.app_mut().undo_project();
            let undone_values = harness.app().current_color_wheel_values();
            assert_eq!(
                undone_values, initial_values,
                "single undo after multi-step color wheel drag must restore pre-drag values"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_timeline_scrub_resets_dirty_state_on_release() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use ame_ui::app::App;

            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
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

            let _ = harness.capture_snapshot().expect("initial draw");
            assert!(harness
                .canvas_drag("kagari.timeline", (220.0, 12.0), (420.0, 12.0), 10)
                .expect("timeline scrub"));
            assert!(
                !harness.app().timeline_scrubbing,
                "timeline_scrubbing must reset to false after pointer Up"
            );
            // Isolate timeline dirty-state settling from async background preview worker timing.
            harness.app_mut().viewport_preview_inflight = false;
            harness.app_mut().viewport_preview_active_key = None;
            harness.app_mut().viewport_preview_worker_failed = true;
            let _ = harness.capture_snapshot().expect("settled draw");
            assert!(
                !harness.app().canvas_scene_dirty("kagari.timeline"),
                "timeline canvas_scene_dirty must settle to false after release + redraw"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_rotated_layer_hit_test_matches_visual_bounds() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            // Narrow horizontal bar (100x100 base scaled to 600%x40% => 600x40px) rotated 45 deg at (1200, 540)
            app.add_shape_at([1200.0, 540.0]);
            {
                let layer = &mut app.project_model.active_composition_mut().layers[0];
                layer.transform.scale =
                    kagari_vfx::core::timeline::Animatable::new_constant([600.0, 40.0]);
                layer.transform.rotation =
                    kagari_vfx::core::timeline::Animatable::new_constant(45.0);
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

            // Point along the unrotated horizontal axis (1400, 540) is outside the 45-deg rotated bar
            let miss_x = left + 1400.0 * scale_x;
            let miss_y = top + 540.0 * scale_y;
            let initial_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            let _ = harness
                .canvas_drag(
                    "kagari.viewport",
                    (miss_x, miss_y),
                    (miss_x + 40.0, miss_y + 40.0),
                    4,
                )
                .expect("miss drag");
            assert_eq!(
                harness.app().project_model.active_composition().layers[0]
                    .transform
                    .position
                    .evaluate(0),
                initial_pos,
                "unrotated axis point outside 45-deg bar must not grab the layer"
            );

            // Point rotated 45 deg: (1200 + 140, 540 + 140) lies right on the rotated bar
            let hit_x = left + 1340.0 * scale_x;
            let hit_y = top + 680.0 * scale_y;
            assert!(
                harness
                    .canvas_drag(
                        "kagari.viewport",
                        (hit_x, hit_y),
                        (hit_x + 60.0, hit_y + 30.0),
                        8,
                    )
                    .expect("hit drag")
            );
            let moved_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(0);
            assert!(
                moved_pos[0] > initial_pos[0] && moved_pos[1] > initial_pos[1],
                "point on the 45-deg rotated bar must grab and drag the layer: {initial_pos:?} -> {moved_pos:?}"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_command_palette_closes_on_escape() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "toggle_command_palette", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport {
                    width: 1440,
                    height: 900,
                },
            )
            .expect("UiTestHarness should build for KagariStudio");

            assert!(harness.app().command_palette_open);
            assert!(harness
                .app_mut()
                .handle_global_key("escape", KeyModifiers::default()));
            assert!(
                !harness.app().command_palette_open,
                "Escape must close command palette immediately"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
