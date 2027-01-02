use super::*;

#[test]
fn viewport_light_gizmo_drag_updates_light_position() {
    let mut app = KagariStudio::new().unwrap();
    app.selected_tool = "Selection";
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));

    // Add a Point light at (200, 150, -500)
    let light_id = {
        let comp = app.project_model.active_composition_mut();
        let light = kagari_vfx::core::timeline::Light3D {
            id: "interactive_light".to_string(),
            position: kagari_vfx::core::property::Animatable::new_constant([200.0, 150.0, -500.0]),
            ..Default::default()
        };
        comp.lights.push(light);
        "interactive_light".to_string()
    };

    let make_event = |phase, x, y| ame_ui::CanvasPointerEvent {
        phase,
        kind: ame_ui::CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(ame_ui::event::PointerButton::Primary),
        modifiers: ame_ui::event::KeyModifiers::default(),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };

    // Project initial position to find expected 2D screen coordinate
    let comp = app.project_model.active_composition();
    let active_cam = comp.resolve_camera();
    let src_w = comp.width.max(1) as f32;
    let src_h = comp.height.max(1) as f32;
    let (lx, ly) = if let Some(norm) = kagari_vfx::core::timeline::project_point_to_screen_at_frame(
        active_cam,
        [200.0, 150.0, -500.0],
        src_w,
        src_h,
        0,
    ) {
        (
            f64::from(norm[0]) * f64::from(src_w),
            f64::from(norm[1]) * f64::from(src_h),
        )
    } else {
        (200.0, 150.0)
    };

    // Click directly on light gizmo
    let handled = app.on_canvas_pointer_event(
        "kagari.viewport",
        make_event(ame_ui::CanvasPointerPhase::Down, lx, ly),
    );
    assert!(handled, "Click on light gizmo should be handled");
    assert!(
        app.light_gizmo_drag.is_some(),
        "Light gizmo drag should be active"
    );

    // Drag by (+50, +30)
    app.on_canvas_pointer_event(
        "kagari.viewport",
        make_event(ame_ui::CanvasPointerPhase::Moved, lx + 50.0, ly + 30.0),
    );

    // Release mouse
    app.on_canvas_pointer_event(
        "kagari.viewport",
        make_event(ame_ui::CanvasPointerPhase::Up, lx + 50.0, ly + 30.0),
    );
    assert!(
        app.light_gizmo_drag.is_none(),
        "Drag should be cleared on Up"
    );

    // Verify that light's 3D position updated
    let comp = app.project_model.active_composition();
    let light = comp
        .lights
        .iter()
        .find(|l| l.id == light_id)
        .expect("light exists");
    let updated_pos = light.position.evaluate(0);
    assert_eq!(updated_pos[0], 250.0);
    assert_eq!(updated_pos[1], 180.0);
    assert_eq!(updated_pos[2], -500.0);
}

#[test]
fn recent_projects_bind_real_data_or_empty_state() {
    let mut app = KagariStudio::new().unwrap();
    // Check default recent projects binding state
    assert_eq!(
        app.ui.state("has_recents"),
        Some(&Value::Bool(!app.recent_projects.is_empty()))
    );

    // Verify empty state switching
    app.recent_projects.clear();
    app.sync_bindings().unwrap();
    assert_eq!(app.ui.state("has_recents"), Some(&Value::Bool(false)));
    assert_eq!(app.ui.state("has_recent_1"), Some(&Value::Bool(false)));
}

#[test]
fn project_list_previews_follow_each_project_after_sorting() {
    let mut app = KagariStudio::new().unwrap();
    app.recent_projects = ["Zulu", "Alpha", "Charlie", "Delta", "Echo"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| RecentProjectItem {
            path: std::path::PathBuf::from(format!("/projects/{name}.json")),
            name: name.to_owned(),
            path_label: format!("/projects/{name}.json"),
            date: "—".to_owned(),
            duration: "00:00:10".to_owned(),
            fps: "30 fps".to_owned(),
            resolution: "1920 × 1080".to_owned(),
            layer_count: index + 1,
            composition_count: 1,
        })
        .collect();
    app.project_sort = "name".to_owned();
    app.project_sort_desc = false;
    app.sync_recent_projects_bindings().unwrap();

    let Some(Value::List(projects)) = app.ui.binding("project_items") else {
        panic!("project list binding");
    };
    let preview_indices = projects
        .iter()
        .map(|project| match project {
            Value::Record(fields) => match fields.get("preview_index") {
                Some(Value::Int(index)) => *index,
                other => panic!("unexpected preview index: {other:?}"),
            },
            other => panic!("unexpected project item: {other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(preview_indices, [1, 2, 3, 4, 0]);
}

#[test]
fn open_recent_loads_project_file_and_updates_editor_state() {
    let mut app = KagariStudio::new().unwrap();
    assert_eq!(app.screen, Screen::Home);

    // Ensure there is a recent project entry to open
    let dummy_proj = std::path::PathBuf::from("examples/projects/glitch_project.json");
    app.recent_projects.clear();
    app.recent_projects.push(RecentProjectItem {
        path: dummy_proj.clone(),
        name: "glitch_project".to_owned(),
        path_label: dummy_proj.display().to_string(),
        date: "今日".to_owned(),
        duration: "10s".to_owned(),
        fps: "30fps".to_owned(),
        resolution: "1920x1080".to_owned(),
        layer_count: 3,
        composition_count: 1,
    });

    for (locale, projects, info, layers) in [
        ("en", "1 project", "1 composition · 3 layers", "3 layers"),
        (
            "ja",
            "1件のプロジェクト",
            "1コンポジション · 3レイヤー",
            "3レイヤー",
        ),
    ] {
        app.ui_locale = locale.to_owned();
        app.sync_recent_projects_bindings().unwrap();
        for (key, expected) in [
            ("project_count_label", projects),
            ("recent_1_layers", layers),
        ] {
            assert_eq!(app.ui.state(key), Some(&Value::String(expected.to_owned())));
        }
        // `recent_1_info` is no longer a binding (home composes res + layers);
        // the localized summary now lives on recent_project_items[0].info.
        let info_value = match app.ui.binding("recent_project_items") {
            Some(Value::List(items)) => match items.first() {
                Some(Value::Record(fields)) => fields.get("info").cloned(),
                _ => None,
            },
            _ => None,
        };
        assert_eq!(info_value, Some(Value::String(info.to_owned())));
    }

    // Invoke open_recent_1
    invoke(&mut app, "open_recent_1", None);
    assert_eq!(app.screen, Screen::Editor);

    // Verify that project_name and output_path were updated from recent project item
    assert!(!app.project_name.is_empty());
    assert!(app.output_path.contains(&app.project_name));

    // Test loading an actual JSON project directly
    let test_path = std::path::PathBuf::from("examples/projects/glitch_project.json");
    if test_path.is_file() {
        let _ = app.load_project_file(&test_path, "glitch_project");
        assert_eq!(app.project_name, "glitch_project");
        assert!(!app.layer_name.is_empty());
    }
}

#[test]
fn autosave_rotates_only_own_snapshots_and_skips_unchanged_revisions() {
    use std::fs;
    use std::time::{Duration, Instant, SystemTime};

    let mut app = KagariStudio::new().unwrap();
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("kagari-autosave-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("project.json");
    fs::write(&source, "{}").unwrap();
    let unrelated = dir.join("autosave-project-notes.json");
    fs::write(&unrelated, "untouched").unwrap();
    app.project_file_path = Some(source.clone());
    app.project_is_dirty = true;
    app.autosave_dir = dir.to_string_lossy().into_owned();
    app.backup_dir = app.autosave_dir.clone();
    app.backup_generations = 1;
    app.autosave_secs = 1;
    for duration in [50, 75] {
        app.project_model.active_composition_mut().duration_frames = duration;
        app.preview_revision += 1;
        app.last_autosave_at = Instant::now() - Duration::from_secs(2);
        assert!(app.autosave_due_for_revision());
        app.maybe_autosave();
        app.wait_for_autosave();
        assert!(!app.autosave_due_for_revision(), "{}", app.save_status);
        assert!(app.project_is_dirty);
        let snapshot = &app.last_snapshot.as_ref().unwrap().2;
        assert!(snapshot.is_file());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
        assert_eq!(fs::read_to_string(&source).unwrap(), "{}");
        assert_eq!(fs::read_to_string(&unrelated).unwrap(), "untouched");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn setup_creates_named_project_without_clobbering_existing_files() {
    let mut app = KagariStudio::new().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "kagari-setup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let folder = dir.join("作品");
    let path = folder.join("Scene.json");
    app.begin_new_project_setup();
    app.setup_location = folder.display().to_string();
    app.setup_name = "Scene.json".into();
    app.setup_comp_name = "Opening".into();
    app.setup_width = "320".into();
    app.setup_height = "180".into();
    app.setup_fps = "24".into();
    app.setup_duration_seconds = "2".into();
    invoke(&mut app, "setup_create", None);
    assert_eq!(app.screen, Screen::Editor, "{}", app.setup_error);
    assert_eq!(app.project_file_path.as_ref(), Some(&path));
    assert!(!app.project_is_dirty);
    let saved = std::fs::read(&path).unwrap();
    let (loaded, recovered) =
        kagari_vfx::core::project_migration::load_project_with_backup(&path).unwrap();
    assert!(!recovered);
    let comp = loaded.active_composition();
    assert_eq!(comp.name, "Opening");
    assert_eq!(
        (comp.width, comp.height, comp.fps, comp.duration_frames),
        (320, 180, 24, 48)
    );
    app.begin_new_project_setup();
    app.setup_location = folder.display().to_string();
    for invalid in ["Scene", "../outside", ""] {
        app.setup_name = invalid.into();
        invoke(&mut app, "setup_create", None);
        assert_eq!(app.screen, Screen::ProjectSetup);
        assert!(!app.setup_error.is_empty());
        assert_eq!(app.project_model.active_composition().name, "Opening");
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        assert!(!dir.join("outside.json").exists());
    }
    let backup = path.with_extension("json.bak");
    std::fs::rename(&path, &backup).unwrap();
    app.setup_name = "Scene".into();
    invoke(&mut app, "setup_create", None);
    assert_eq!(app.screen, Screen::ProjectSetup);
    assert!(!path.exists());
    assert_eq!(std::fs::read(&backup).unwrap(), saved);
    let (restored, recovered) =
        kagari_vfx::core::project_migration::load_project_with_backup(&path).unwrap();
    assert!(recovered);
    assert_eq!(restored.active_composition().name, "Opening");
    let key = path.to_string_lossy().into_owned();
    let items = recent_items_from_paths(vec![key.clone()]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].path, path);
    assert_eq!(items[0].resolution, "320 × 180");
    app.recent_projects = items;
    app.screen = Screen::Home;
    invoke(&mut app, "open_recent_1", None);
    assert_eq!(app.screen, Screen::Editor);
    assert!(app.project_is_dirty);
    assert_eq!(app.project_file_path.as_ref(), Some(&path));
    app.save_current_project();
    assert!(!app.project_is_dirty);
    assert!(path.is_file());
    assert_eq!(std::fs::read(&backup).unwrap(), saved);
    app.screen = Screen::Projects;
    app.selected_project_paths.insert(key.clone());
    app.active_project_path = Some(key.clone());
    app.handle_global_key("Escape", Default::default());
    assert!(app.selected_project_paths.is_empty());
    assert!(app.active_project_path.is_none());
    app.selected_project_paths.insert(key.clone());
    invoke(&mut app, "project_remove_selected", None);
    assert!(!read_recent_project_paths().contains(&key));
    assert!(path.is_file() && backup.is_file());
    app.begin_new_project_setup();
    app.setup_location = folder.display().to_string();
    app.setup_name = "Default".into();
    app.setup_create_initial_comp = false;
    app.setup_width.clear();
    invoke(&mut app, "setup_create", None);
    assert_eq!(app.screen, Screen::Editor);
    assert_eq!(app.project_model.active_composition().width, 1920);
    assert_eq!(app.project_model.active_composition().name, "Default");
    std::fs::remove_dir_all(dir).unwrap();
}
