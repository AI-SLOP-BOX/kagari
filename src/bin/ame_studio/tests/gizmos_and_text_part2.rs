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

    // Shift-click on row 0 in timeline to multi-select first_id alongside current selection, then Delete both
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.timeline",
        mouse_event(CanvasPointerPhase::Down, 40.0, 36.0, 1, shift),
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
