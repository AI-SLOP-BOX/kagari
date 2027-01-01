use super::*;
use ame_ui::app::{App, CanvasPointerPhase};
use ame_ui::event::KeyModifiers;
use kagari_vfx::core::timeline::LayerType;

#[test]
fn timeline_expandable_property_rows_toggle_keyframe_and_retime_drag() {
    let mut app = KagariStudio::new().unwrap();
    app.timeline_width = 600.0;
    app.timeline_canvas_height = 300.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;
    app.timeline_start_frame = 0.0;
    app.current_frame = 0;
    app.add_shape_at([400.0, 300.0]);

    let layers = app.timeline_layers();
    let target_id = layers[0].id.clone();
    app.selected_layer_id = Some(target_id.clone());

    // Expand property rows on row 0 via left disclosure triangle click (y = 22 + 14 = 36, x = 10)
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(
            CanvasPointerPhase::Down,
            10.0,
            36.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.expanded_timeline_layers.contains(&target_id));

    // Property rows under layer 0: Position (0..20 -> +50..70), Anchor (+70..90), Scale (+90..110), Rotation (+110..130)
    // Click left diamond toggle on Rotation row (y = 22 + 28 + 3*20 + 10 = 120, x = 12)
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(
            CanvasPointerPhase::Down,
            12.0,
            120.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(
            CanvasPointerPhase::Up,
            12.0,
            120.0,
            1,
            KeyModifiers::default()
        ),
    ));
    let kfs_before = {
        let layer = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == target_id)
            .unwrap();
        layer_prop_keyframes(layer, TimelinePropKind::Rotation)
    };
    assert!(kfs_before.contains(&0));

    // Drag the frame-0 Rotation diamond to target frame 15
    let duration = app
        .project_model
        .active_composition()
        .duration_frames
        .max(1);
    let target_x = 600.0 * (15.0 / f64::from(duration));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(
            CanvasPointerPhase::Down,
            0.0,
            120.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.timeline_prop_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(
            CanvasPointerPhase::Moved,
            target_x,
            120.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(
            CanvasPointerPhase::Up,
            target_x,
            120.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.timeline_prop_drag.is_none());

    let kfs_after = {
        let layer = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == target_id)
            .unwrap();
        layer_prop_keyframes(layer, TimelinePropKind::Rotation)
    };
    assert!(kfs_after.contains(&15));
}

#[test]
fn locked_pointer_camera_orbit_uses_raw_deltas_for_infinite_drag() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    let initial_yaw = app
        .project_model
        .active_composition()
        .resolve_camera()
        .transform
        .rotation
        .evaluate(0)[1];

    let alt = KeyModifiers {
        alt: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, 200.0, 200.0, 1, alt),
    ));
    let mut locked_move = mouse_event(CanvasPointerPhase::Moved, 200.0, 200.0, 1, alt);
    locked_move.locked = true;
    locked_move.delta_x = 125.0;
    locked_move.delta_y = 0.0;
    assert!(app.on_canvas_pointer_event("kagari.viewport", locked_move));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, 200.0, 200.0, 1, alt),
    ));

    let next_yaw = app
        .project_model
        .active_composition()
        .resolve_camera()
        .transform
        .rotation
        .evaluate(0)[1];
    assert!(
        (next_yaw - (initial_yaw + 125.0 * 0.4)).abs() < 1e-3,
        "locked delta_x must orbit camera even when x/y stay clamped"
    );
}

#[test]
fn selected_bezier_shape_anchor_and_tangent_handles_drag_in_viewport() {
    use kagari_vfx::core::timeline::ShapeType;

    let mut app = KagariStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.selected_tool = "Pen";

    // Create 3-point closed bezier with an initial out_tangent at vertex 1: [40, 40]
    let (x, y) = (100.0, 100.0);
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Down, x, y, 1, KeyModifiers::default()),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(CanvasPointerPhase::Up, x, y, 1, KeyModifiers::default()),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            250.0,
            100.0,
            1,
            KeyModifiers::default(),
        ),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Moved,
            290.0,
            140.0,
            1,
            KeyModifiers::default(),
        ),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            290.0,
            140.0,
            1,
            KeyModifiers::default(),
        ),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            200.0,
            260.0,
            1,
            KeyModifiers::default(),
        ),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            200.0,
            260.0,
            1,
            KeyModifiers::default(),
        ),
    );
    app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            101.0,
            101.0,
            1,
            KeyModifiers::default(),
        ),
    );

    let shape_id = app.selected_layer_id.clone().expect("created bezier layer");
    app.selected_tool = "Selection";

    // Drag vertex 1's out_tangent handle from (290, 140) to (320, 160)
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            290.0,
            140.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.bezier_shape_vertex_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Moved,
            320.0,
            160.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            320.0,
            160.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.bezier_shape_vertex_drag.is_none());

    // Drag vertex 2's anchor from (200, 260) to (220, 300)
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Down,
            200.0,
            260.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.bezier_shape_vertex_drag.is_some());
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Moved,
            220.0,
            300.0,
            1,
            KeyModifiers::default()
        ),
    ));
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Up,
            220.0,
            300.0,
            1,
            KeyModifiers::default()
        ),
    ));

    let comp = app.project_model.active_composition();
    let layer = comp.layers.iter().find(|l| l.id == shape_id).unwrap();
    match &layer.layer_type {
        LayerType::Shape {
            shape_type:
                ShapeType::FreeformBezier {
                    points, tangents, ..
                },
            ..
        } => {
            assert!((tangents[1].1[0] - 70.0).abs() < 1e-2);
            assert!((tangents[1].1[1] - 60.0).abs() < 1e-2);
            assert!((points[2][0] - 120.0).abs() < 1e-2);
            assert!((points[2][1] - 200.0).abs() < 1e-2);
        }
        other => panic!("expected FreeformBezier, got {other:?}"),
    }

    // Undo restores vertex 2 anchor in a single step
    app.undo_project();
    let comp_undo = app.project_model.active_composition();
    let layer_undo = comp_undo.layers.iter().find(|l| l.id == shape_id).unwrap();
    match &layer_undo.layer_type {
        LayerType::Shape {
            shape_type: ShapeType::FreeformBezier { points, .. },
            ..
        } => {
            assert!((points[2][0] - 100.0).abs() < 1e-2);
            assert!((points[2][1] - 160.0).abs() < 1e-2);
        }
        _ => unreachable!(),
    }
}

#[test]
fn editor_shortcuts_copy_paste_duplicate_and_bulk_delete_layers() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_canvas_height = 240.0;
    app.add_shape_at([300.0, 200.0]);
    let base_count = app.project_model.active_composition().layers.len();
    let first_id = app.selected_layer_id.clone().unwrap();

    let primary = KeyModifiers {
        control: true,
        super_key: true,
        ..KeyModifiers::default()
    };
    let send_key = |app: &mut KagariStudio, key: &str, modifiers: KeyModifiers| {
        app.on_shortcut(key, modifiers);
    };

    send_key(&mut app, "c", primary);
    assert!(app.copied_layer.is_some());
    send_key(&mut app, "v", primary);
    assert_eq!(
        app.project_model.active_composition().layers.len(),
        base_count + 1
    );
    let pasted_id = app.selected_layer_id.clone().unwrap();
    assert_ne!(pasted_id, first_id);

    send_key(&mut app, "d", primary);
    assert_eq!(
        app.project_model.active_composition().layers.len(),
        base_count + 2
    );

    // Shift-click on row 1 in timeline to extend the range over the two
    // pasted copies (rows 1..=2) while keeping the original layer, then Delete both.
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 40.0, 64.0, 1, shift),
    ));
    assert!(app.align_selected_layer_ids.len() >= 2);
    send_key(&mut app, "Named(Delete)", KeyModifiers::default());
    assert_eq!(
        app.project_model.active_composition().layers.len(),
        base_count
    );
}

#[test]
fn expanded_timeline_scroll_allows_scrolling_to_bottom_property_rows() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    for i in 0..5 {
        app.add_shape_at([200.0 + f64::from(i) * 20.0, 200.0]);
        if i < 4 {
            if let Some(id) = app.selected_layer_id.clone() {
                app.expanded_timeline_layers.insert(id);
            }
        }
    }
    let max_scroll = app.timeline_max_vertical_scroll(180.0);
    let clamped = 300.0_f64.clamp(0.0, max_scroll);
    assert!(
        clamped > 200.0,
        "expanded timeline scroll should allow scrolling past collapsed height: max={max_scroll}"
    );
}

#[test]
fn studio_git_panel_init_commit_branch_and_restore_flow() {
    let dir = std::env::temp_dir().join(format!("kagari_studio_git_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.project_dir = dir.to_string_lossy().into_owned();
    app.project_file_path = Some(dir.join("studio_proj.json"));

    invoke(&mut app, "git_init_repo", None);
    assert!(app.git_repo_status.initialized);
    assert!(dir.join(".gitignore").exists());

    app.git_commit_message = "ベース版".to_owned();
    invoke(&mut app, "git_commit_checkpoint", None);
    assert_eq!(app.git_repo_status.commits.len(), 1);
    let first_hash = app.git_repo_status.commits[0].hash.clone();

    app.add_shape_at([320.0, 240.0]);
    let with_shape_count = app.project_model.active_composition().layers.len();
    app.refresh_git_status();
    assert!(!app.git_repo_status.diff_summary.is_empty());

    app.git_commit_message = "シェイプ追加".to_owned();
    invoke(&mut app, "git_commit_checkpoint", None);
    assert_eq!(app.git_repo_status.commits.len(), 2);

    app.git_branch_input = "client-v2".to_owned();
    invoke(&mut app, "git_switch_branch", None);
    assert_eq!(app.git_repo_status.branch, "client-v2");

    app.git_restore_commit(&first_hash);
    assert!(app.project_model.active_composition().layers.len() < with_shape_count);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ram_preview_bar_tracks_cached_frames_and_collect_files_action_packages_media() {
    let dir = std::env::temp_dir().join(format!("kagari_ram_collect_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let media_file = dir.join("clip_bg.png");
    std::fs::write(&media_file, b"PNG_DATA").unwrap();

    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.project_dir = dir.join("bundle").to_string_lossy().into_owned();
    app.project_file_path = Some(dir.join("bundle/project.json"));
    app.project_model
        .active_composition_mut()
        .layers
        .push(kagari_vfx::core::timeline::Layer::new(
            "l_bg".to_owned(),
            "BG".to_owned(),
            kagari_vfx::core::timeline::LayerType::Image {
                path: media_file.to_string_lossy().into_owned(),
            },
            120,
        ));

    invoke(&mut app, "collect_project_files", None);
    assert!(dir.join("bundle/footage/clip_bg.png").exists());
    assert!(app.git_status_feedback.contains("1件コピー"));

    // Verify RAM preview bar scheduler picks next uncached frame and draw emits commands
    app.background_render = true;
    app.current_frame = 0;
    let next = app.next_background_ram_preview_frame(1, 1);
    assert_eq!(next, Some(1));
    let mut scene = vello::Scene::new();
    draw_timeline_ram_cache_bar(&mut scene, 0.0, 0.0, 600.0, 120, 0.0, 120.0, &[0, 1, 2, 10]);
    assert!(!scene.encoding().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn anchor_crosshair_drag_moves_pivot_without_moving_layer_and_single_undo() {
    use ame_ui::app::{CanvasPointerPhase, Viewport};
    use ame_ui::CursorIcon;
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::UiTestHarness;
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio init");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            app.add_shape_at([960.0, 540.0]);
            {
                let layer = &mut app.project_model.active_composition_mut().layers[0];
                layer.transform.scale =
                    kagari_vfx::core::timeline::Animatable::new_constant([150.0, 120.0]);
                layer.transform.rotation =
                    kagari_vfx::core::timeline::Animatable::new_constant(30.0);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1440, height: 900 })
                .expect("harness build");
            let _ = harness.capture_snapshot().expect("initial draw");
            let mapping = harness.app().viewport_mapping.expect("mapping");
            let frame = harness.app().current_frame;
            let before_gizmo = {
                let comp = harness.app().project_model.active_composition();
                crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                    comp,
                    &comp.layers[0],
                    frame,
                    mapping,
                )
            };
            assert_eq!(
                harness
                    .app()
                    .hovered_viewport_cursor(before_gizmo.anchor.0, before_gizmo.anchor.1),
                CursorIcon::Move
            );
            let before_anc = harness.app().project_model.active_composition().layers[0]
                .transform
                .anchor_point
                .evaluate(frame);
            let before_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(frame);
            let a0 = before_gizmo.anchor;
            let (dx_c, dy_c) = (40.0 * mapping.2, -25.0 * mapping.3);
            assert!(harness
                .canvas_pointer("kagari.viewport", CanvasPointerPhase::Down, a0.0, a0.1, KeyModifiers::default())
                .unwrap());
            assert!(harness.app().viewport_anchor_drag.is_some());
            assert!(harness
                .canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved, a0.0 + dx_c, a0.1 + dy_c, KeyModifiers::default())
                .unwrap());
            assert!(harness
                .canvas_pointer("kagari.viewport", CanvasPointerPhase::Up, a0.0 + dx_c, a0.1 + dy_c, KeyModifiers::default())
                .unwrap());
            assert!(harness.app().viewport_anchor_drag.is_none());
            let after_anc = harness.app().project_model.active_composition().layers[0]
                .transform
                .anchor_point
                .evaluate(frame);
            let after_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(frame);
            assert!(
                (after_anc[0] - before_anc[0]).abs() > 1.0,
                "anchor_point must change: {before_anc:?} -> {after_anc:?}"
            );
            assert!(
                (after_pos[0] - before_pos[0]).abs() > 1.0,
                "position must compensate: {before_pos:?} -> {after_pos:?}"
            );
            assert!((harness.app().position_x - f64::from(after_pos[0])).abs() < 1e-3);
            let after_gizmo = {
                let comp = harness.app().project_model.active_composition();
                crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                    comp,
                    &comp.layers[0],
                    frame,
                    mapping,
                )
            };
            for (b, a) in before_gizmo.corners.iter().zip(after_gizmo.corners.iter()) {
                assert!(
                    (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05,
                    "layer screen corners must not drift during anchor move: {b:?} -> {a:?}"
                );
            }
            harness.app_mut().undo_project();
            let undo_anc = harness.app().project_model.active_composition().layers[0]
                .transform
                .anchor_point
                .evaluate(frame);
            let undo_pos = harness.app().project_model.active_composition().layers[0]
                .transform
                .position
                .evaluate(frame);
            assert_eq!(undo_anc, before_anc, "single undo restores anchor");
            assert_eq!(undo_pos, before_pos, "single undo restores position");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn viewport_handle_hover_draws_readout_pills_and_respects_clean_feed() {
    use ame_ui::app::{CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio init");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            app.add_shape_at([960.0, 540.0]);
            {
                let layer = &mut app.project_model.active_composition_mut().layers[0];
                layer.transform.scale =
                    kagari_vfx::core::timeline::Animatable::new_constant([250.0, 250.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1440, height: 900 })
                .expect("harness build");
            let _ = harness.capture_snapshot().expect("initial draw");
            let mapping = harness.app().viewport_mapping.expect("mapping");
            let frame = harness.app().current_frame;
            let g = {
                let comp = harness.app().project_model.active_composition();
                crate::ame_studio_viewport_gizmos::compute_layer_screen_gizmo(
                    comp,
                    &comp.layers[0],
                    frame,
                    mapping,
                )
            };
            let cb = resolve_canvas_bounds_any(&harness, "kagari.viewport").expect("viewport bounds");
            let (ox, oy) = (f64::from(cb[0]), f64::from(cb[1]));
            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage, cx: f64, cy: f64| -> u64 {
                let (x0, y0) = ((cx - 150.0).max(0.0) as u32, (cy - 50.0).max(0.0) as u32);
                let (x1, y1) = ((cx + 260.0).min(a.width() as f64) as u32, (cy + 50.0).min(a.height() as f64) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 16) {
                            n += 1;
                        }
                    }
                }
                n
            };
            let away = (g.anchor.0 - 40.0, g.anchor.1 + 60.0);
            let targets = [g.anchor, g.rotation_handle, g.corners[0], g.edge_midpoints()[1]];
            for target in targets {
                assert!(harness
                    .canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved, away.0, away.1, KeyModifiers::default())
                    .unwrap());
                let base = harness.capture_snapshot().expect("base");
                assert!(harness
                    .canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved, target.0, target.1, KeyModifiers::default())
                    .unwrap());
                let on = harness.capture_snapshot().expect("hover");
                let changed = local_diff(&base, &on, ox + target.0, oy + target.1);
                assert!(
                    changed > 150,
                    "handle hover at {target:?} should draw readout pill (local changed={changed})"
                );
            }
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            assert!(harness
                .canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved, away.0, away.1, KeyModifiers::default())
                .unwrap());
            let _ = harness.render_frame_no_readback();
            let clean_away = harness.capture_snapshot().expect("clean away");
            assert!(harness
                .canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved, g.anchor.0, g.anchor.1, KeyModifiers::default())
                .unwrap());
            let clean_hover = harness.capture_snapshot().expect("clean hover");
            assert!(
                local_diff(&clean_away, &clean_hover, ox + g.anchor.0, oy + g.anchor.1) < 20,
                "clean feed must hide handle hover readouts and cursor overlays"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
