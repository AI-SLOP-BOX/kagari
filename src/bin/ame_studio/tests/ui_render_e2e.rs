use super::*;

fn find_view_nodes<'a>(
    root: &'a ame_ui::view::ViewNode,
    predicate: &impl Fn(&ame_ui::view::ViewNode) -> bool,
) -> Vec<&'a ame_ui::view::ViewNode> {
    let mut stack = vec![root];
    let mut matches = Vec::new();
    while let Some(node) = stack.pop() {
        if predicate(node) {
            matches.push(node);
        }
        for child in node.children.iter().rev() {
            stack.push(child);
        }
    }
    matches
}

#[test]
fn ame_ui_virtualization_motion_and_app_delegation_e2e() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();

            // 1. Accessibility motion flags & App delegation
            let adaptation = App::accessibility_adaptation(&app);
            assert!(!adaptation.exit_retention);
            assert!(!adaptation.layout_motion);
            assert!(!App::layout_motion_interpolation(&app));
            assert_eq!(App::window_title(&app), Some("KAGARI VFX".to_owned()));
            assert_eq!(
                App::state_json(&app, "home_page"),
                Some(serde_json::Value::Bool(true))
            );
            assert!(!App::window_modified(&app));

            // 2. CommandPaletteModal renders with GlassCard LiquidGlass Material
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "toggle_command_palette", None);
            let palette_tree = app.shared_view_tree().unwrap();
            let glass_nodes = find_view_nodes(&palette_tree.root, &|node| {
                matches!(
                    &node.kind,
                    ame_ui::view::ViewKind::Material { spec }
                        if spec.kind == ame_ui::lang::MaterialKind::LiquidGlass
                )
            });
            assert!(
                !glass_nodes.is_empty(),
                "CommandPaletteModal must emit a LiquidGlass Material node"
            );
            invoke(&mut app, "toggle_command_palette", None);

            // 3. HorizontalVirtualList for timeline_markers, layer_markers, and parent_candidates
            invoke(&mut app, "add_solid_layer", None);
            let parent_layer_id = app.selected_layer_id.clone().unwrap();
            invoke(&mut app, "add_solid_layer", None);
            let child_layer_id = app.selected_layer_id.clone().unwrap();
            assert_ne!(parent_layer_id, child_layer_id);

            app.current_frame = 24;
            invoke(&mut app, "add_timeline_marker", None);
            app.current_frame = 48;
            invoke(&mut app, "add_timeline_marker", None);
            app.current_frame = 12;
            invoke(&mut app, "add_layer_marker", None);
            app.current_frame = 36;
            invoke(&mut app, "add_layer_marker", None);

            invoke(&mut app, "workspace_scene", None);
            invoke(&mut app, "timeline_view_markers", None);

            let tree = app.shared_view_tree().unwrap();
            let list_with_action = |action_name: &str| {
                find_view_nodes(&tree.root, &|node| {
                    matches!(
                        &node.kind,
                        ame_ui::view::ViewKind::HorizontalVirtualList {
                            source_id: Some(_),
                            variable_width: true,
                            ..
                        }
                    ) && !find_view_nodes(node, &|child| {
                        matches!(
                            &child.kind,
                            ame_ui::view::ViewKind::Button { action_id: Some(act), .. }
                                if act == action_name
                        )
                    })
                    .is_empty()
                })
            };
            for (expected_source, action_name) in [
                ("timeline_markers", "go_timeline_marker"),
                ("layer_markers", "go_layer_marker"),
                ("parent_candidates", "set_layer_parent"),
            ] {
                let nodes = list_with_action(action_name);
                assert_eq!(
                    nodes.len(),
                    1,
                    "Expected one variable-width HorizontalVirtualList for `{expected_source}`"
                );
                assert!(
                    !nodes[0].children.is_empty(),
                    "HorizontalVirtualList `{expected_source}` should lower visible rows"
                );
            }

            let find_first_row_target = |action_name: &str| {
                let list_nodes = list_with_action(action_name);
                let first_child = &list_nodes[0].children[0];
                assert!(first_child
                    .identity
                    .segments
                    .iter()
                    .any(|segment| matches!(segment, NodePathSegment::Key(StableKey::String(_)))));
                first_child.identity.clone()
            };

            let marker_target = find_first_row_target("go_timeline_marker");
            app.current_frame = 0;
            app.handle_action(HostAction {
                name: "go_timeline_marker".to_owned(),
                value: None,
                target: Some(marker_target),
            })
            .unwrap();
            assert_eq!(app.current_frame, 24);
            assert_eq!(app.selected_marker_frame, Some(24));

            let layer_marker_target = find_first_row_target("go_layer_marker");
            app.handle_action(HostAction {
                name: "go_layer_marker".to_owned(),
                value: None,
                target: Some(layer_marker_target),
            })
            .unwrap();
            assert_eq!(app.current_frame, 12);
            assert_eq!(app.selected_layer_marker_frame, Some(12));

            let parent_target = find_first_row_target("set_layer_parent");
            app.handle_action(HostAction {
                name: "set_layer_parent".to_owned(),
                value: None,
                target: Some(parent_target),
            })
            .unwrap();
            let child_layer = app
                .project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == child_layer_id)
                .unwrap();
            assert_eq!(
                child_layer.parent_id.as_deref(),
                Some(parent_layer_id.as_str())
            );

            // 4. AudioMixerPanel host-windowed ForEach virtualization + App delegation
            {
                let comp = app.project_model.active_composition_mut();
                for i in 0..25 {
                    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
                        format!("audio-track-{i}"),
                        format!("Audio Track {i}"),
                        kagari_vfx::core::timeline::LayerType::Audio {
                            path: format!("audio_{i}.wav"),
                            volume: kagari_vfx::core::property::Animatable::new_constant(0.0),
                        },
                        comp.duration_frames,
                    ));
                }
            }
            invoke(&mut app, "workspace_audio", None);
            let Some(Value::List(initial_items)) = app.ui.state("audio_tracks") else {
                panic!("audio_tracks binding must be a List");
            };
            assert_eq!(
                initial_items.len(),
                25,
                "ForEach needs the complete data set to preserve virtual-list total_count and scroll indices"
            );

            App::set_virtual_list_ranges(
                &mut app,
                &std::collections::HashMap::from([("audio_tracks".to_owned(), 10..22)]),
            );
            let is_audio_mixer_list = |node: &ame_ui::view::ViewNode| {
                matches!(
                    &node.kind,
                    ame_ui::view::ViewKind::VirtualList {
                        height: 300,
                        row_height: 118,
                        variable_height: false,
                        ..
                    }
                )
            };
            let audio_tree = app.shared_view_tree().unwrap();
            let audio_nodes = find_view_nodes(&audio_tree.root, &is_audio_mixer_list);
            assert_eq!(audio_nodes.len(), 1);
            let runtime_source_id = match &audio_nodes[0].kind {
                ame_ui::view::ViewKind::VirtualList {
                    total_count,
                    start_index,
                    source_id: Some(source_id),
                    ..
                } => {
                    assert_eq!(*total_count, 25);
                    assert_eq!(*start_index, 10);
                    source_id.clone()
                }
                other => panic!("unexpected AudioMixerPanel node kind: {other:?}"),
            };
            assert!(
                runtime_source_id.starts_with("ame-vl-"),
                "expected AmeRuntime-assigned virtual list source_id, got {runtime_source_id}"
            );
            assert_eq!(audio_nodes[0].children.len(), 12);

            // Redraws must leave the complete backing data set intact.
            assert_eq!(
                App::state_json(&app, "has_audio_tracks"),
                Some(serde_json::Value::Bool(true))
            );

            // 4. UI_REDRAW_MESSAGE wakes AmeApplication cleanly without altering bindings
            let before_audio = App::state_json(&app, "has_audio_tracks");
            App::on_event(
                &mut app,
                &ame_ui::event::AmeEvent::AppMessage(
                    crate::ame_studio_app::UI_REDRAW_MESSAGE.to_owned(),
                ),
            );
            assert_eq!(App::state_json(&app, "has_audio_tracks"), before_audio);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn quick_start_templates_wire_project_setup_presets_e2e() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            for (action, expected_w, expected_h, expected_fps) in [
                ("quick_start_1080p60", 1920, 1080, 60),
                ("quick_start_4k24", 3840, 2160, 24),
                ("quick_start_vertical", 1080, 1920, 60),
                ("quick_start_square", 1080, 1080, 30),
            ] {
                invoke(&mut app, "go_home", None);
                invoke(&mut app, action, None);
                assert_eq!(app.screen, Screen::Editor);
                let comp = app.project_model.active_composition();
                assert_eq!(comp.width, expected_w);
                assert_eq!(comp.height, expected_h);
                assert_eq!(comp.fps, expected_fps);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn settings_search_filters_selects_match_and_recovers_from_empty_results() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "go_settings", None);
            assert_eq!(app.settings_category, 0);
            invoke(
                &mut app,
                "settings_search_changed",
                Some(ActionValue::Text("gpu".to_owned())),
            );
            assert_eq!(app.settings_category, 1);
            assert_eq!(
                app.ui.state("settings_show_performance"),
                Some(&Value::Bool(true))
            );
            assert_eq!(
                app.ui.state("settings_show_general"),
                Some(&Value::Bool(false))
            );

            invoke(
                &mut app,
                "settings_search_changed",
                Some(ActionValue::Text("no-such-setting-xyz".to_owned())),
            );
            assert_eq!(
                app.ui.state("settings_search_no_results"),
                Some(&Value::Bool(true))
            );
            assert_eq!(
                app.ui.state("settings_show_performance"),
                Some(&Value::Bool(false))
            );
            let tree = app.shared_view_tree().unwrap();
            let no_results_text = if app.ui_locale == "en" {
                "No matching settings"
            } else {
                "一致する設定が見つかりません"
            };
            assert!(!find_view_nodes(&tree.root, &|node| match &node.kind {
                ame_ui::view::ViewKind::Text(text)
                | ame_ui::view::ViewKind::TextSized { text, .. }
                | ame_ui::view::ViewKind::TextWeighted { text, .. } => {
                    text == no_results_text
                }
                _ => false,
            })
            .is_empty());

            invoke(&mut app, "settings_search_clear", None);
            assert_eq!(
                app.ui.state("settings_search_no_results"),
                Some(&Value::Bool(false))
            );
            assert_eq!(
                app.ui.state("settings_show_performance"),
                Some(&Value::Bool(true))
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn locale_switch_updates_home_translations_between_ja_and_en() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let view_tree_has_text = |root: &ame_ui::view::ViewNode, target: &str| {
                !find_view_nodes(root, &|node| match &node.kind {
                    ame_ui::view::ViewKind::Text(text)
                    | ame_ui::view::ViewKind::TextSized { text, .. }
                    | ame_ui::view::ViewKind::TextWeighted { text, .. } => text == target,
                    ame_ui::view::ViewKind::Button { label, .. } => label == target,
                    _ => false,
                })
                .is_empty()
            };

            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "switch_locale_en", None);
            assert_eq!(app.ui_locale, "en");
            assert_eq!(
                app.ui.state("ui_locale"),
                Some(&Value::String("en".to_owned()))
            );
            let en_tree = app.shared_view_tree().unwrap();
            assert!(
                view_tree_has_text(&en_tree.root, "See Kagari VFX in motion"),
                "English locale should render the current showreel heading on Home"
            );
            assert!(
                view_tree_has_text(&en_tree.root, "New Project"),
                "English locale should render `New Project` on Home"
            );

            invoke(&mut app, "switch_locale_ja", None);
            assert_eq!(app.ui_locale, "ja");
            assert_eq!(
                app.ui.state("ui_locale"),
                Some(&Value::String("ja".to_owned()))
            );
            let ja_tree = app.shared_view_tree().unwrap();
            assert!(
                !view_tree_has_text(&ja_tree.root, "See Kagari VFX in motion"),
                "Japanese locale should no longer show the English showreel heading"
            );
            assert!(
                view_tree_has_text(&ja_tree.root, "KagariのVFXを、動きで見る"),
                "Japanese locale should render the current showreel heading on Home"
            );
            assert!(
                view_tree_has_text(&ja_tree.root, "新規プロジェクト"),
                "Japanese locale should restore `新規プロジェクト` on Home"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn supported_locales_are_loaded_from_json_catalogs() {
    assert!(ame_sources::i18n::is_supported_locale("ja"));
    assert!(ame_sources::i18n::is_supported_locale("en"));
    assert!(!ame_sources::i18n::is_supported_locale("unknown_locale"));
    assert!(ame_sources::i18n::SUPPORTED_LOCALES.len() >= 2);
}

#[test]
fn editor_dock_tabs_and_timeline_empty_state_switch_between_ja_and_en() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let has_text = |root: &ame_ui::view::ViewNode, target: &str| {
                !find_view_nodes(root, &|node| match &node.kind {
                    ame_ui::view::ViewKind::Text(text)
                    | ame_ui::view::ViewKind::TextSized { text, .. }
                    | ame_ui::view::ViewKind::TextWeighted { text, .. } => text == target,
                    ame_ui::view::ViewKind::Button { label, .. } => label == target,
                    _ => false,
                })
                .is_empty()
            };
            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "switch_locale_ja", None);
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "workspace_dock", None);
            let ja_tree = app.shared_view_tree().unwrap();
            assert!(has_text(&ja_tree.root, "コンポジション"));
            assert!(has_text(&ja_tree.root, "属性"));
            assert!(has_text(&ja_tree.root, "効果"));
            assert!(has_text(&ja_tree.root, "カラー"));

            invoke(&mut app, "switch_locale_en", None);
            let en_tree = app.shared_view_tree().unwrap();
            assert!(has_text(&en_tree.root, "Project"));
            assert!(has_text(&en_tree.root, "Properties"));
            assert!(has_text(&en_tree.root, "Effects"));
            assert!(has_text(&en_tree.root, "Color"));

            invoke(&mut app, "switch_locale_ja", None);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn canvas_accessibility_items_expose_composition_and_playhead() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let app = KagariStudio::new().unwrap();
            let viewport_items = App::canvas_accessibility_items(&app, "kagari.viewport");
            assert!(
                !viewport_items.is_empty(),
                "kagari.viewport should expose at least the active composition label"
            );
            assert_eq!(viewport_items[0].role, ame_ui::app::CanvasItemRole::Label);

            let timeline_items = App::canvas_accessibility_items(&app, "kagari.timeline");
            assert!(
                timeline_items.iter().any(|item| item.label == "Playhead"),
                "kagari.timeline should expose the Playhead slider item"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn amekit_export_confirmations_keep_localized_labels_and_separate_actions() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "go_export", None);
            let dir = std::env::temp_dir().join(format!(
                "kagari-amekit-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&dir).unwrap();
            let video = dir.join("existing.mp4");
            let still = dir.join("existing.png");
            std::fs::write(&video, b"video").unwrap();
            std::fs::write(&still, b"still").unwrap();
            app.video_export_codec_idx = 0;
            app.video_output_path = video.to_string_lossy().into_owned();
            app.output_path = still.to_string_lossy().into_owned();
            invoke(&mut app, "render_start", None);
            invoke(&mut app, "render_still", None);
            assert_eq!(
                app.ui.state("video_overwrite_pending"),
                Some(&Value::Bool(true))
            );
            assert_eq!(
                app.ui.state("still_overwrite_pending"),
                Some(&Value::Bool(true))
            );
            assert_eq!(
                app.ui.state("video_output_path"),
                Some(&Value::String(app.video_output_path.clone()))
            );
            for (switch, video, still, back) in [
                (
                    "switch_locale_en",
                    "Overwrite & Export",
                    "Overwrite",
                    "Back",
                ),
                (
                    "switch_locale_ja",
                    "上書きして書き出す",
                    "上書き保存",
                    "戻る",
                ),
            ] {
                invoke(&mut app, switch, None);
                let tree = app.shared_view_tree().unwrap();
                let (browse, video_hint, still_hint) = if app.ui_locale == "en" {
                    (
                        "Browse…",
                        "Video output path (.mp4)",
                        "Image output path (.png)",
                    )
                } else {
                    ("参照…", "動画の保存先 (.mp4)", "画像の保存先 (.png)")
                };
                for (action, hint, path) in [
                    ("video_output_changed", video_hint, &app.video_output_path),
                    ("output_changed", still_hint, &app.output_path),
                ] {
                    let fields = find_view_nodes(&tree.root, &|node| {
                        matches!(&node.kind, ame_ui::view::ViewKind::TextField {
                            change_action_id: Some(id), value, placeholder, ..
                        } if id == action && placeholder == hint && value == path)
                    });
                    assert_eq!(fields.len(), 1, "{switch}: {action} -> {hint}");
                }
                for (action, expected) in [
                    ("choose_output_file", browse),
                    ("choose_video_output", browse),
                    ("render_overwrite", video),
                    ("render_still_overwrite", still),
                    ("render_cancel_overwrite", back),
                    ("render_still_cancel_overwrite", back),
                ] {
                    let buttons = find_view_nodes(&tree.root, &|node| {
                        matches!(&node.kind, ame_ui::view::ViewKind::Button {
                            action_id: Some(id), label, ..
                        } if id == action && label == expected)
                    });
                    assert_eq!(buttons.len(), 1, "{switch}: {action} -> {expected}");
                }
            }
            invoke(&mut app, "render_still_cancel_overwrite", None);
            assert!(app.video_overwrite_pending && !app.still_overwrite_pending);
            invoke(&mut app, "render_cancel_overwrite", None);
            assert!(!app.video_overwrite_pending);
            assert_eq!(
                app.ui.state("video_overwrite_pending"),
                Some(&Value::Bool(false))
            );
            invoke(&mut app, "render_start", None);
            assert!(app.video_overwrite_pending);
            invoke(
                &mut app,
                "video_output_changed",
                Some(ActionValue::Text("another.mp4".to_owned())),
            );
            assert!(!app.video_overwrite_pending);
            assert!(app.video_overwrite_identity_pending.is_none());
            assert!(app.render_status.is_empty());
            assert_eq!(std::fs::read(&video).unwrap(), b"video");
            assert_eq!(std::fs::read(&still).unwrap(), b"still");
            std::fs::remove_dir_all(dir).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn export_screen_tracks_worker_progress_without_reopening_editor() {
    use kagari_vfx::core::ffmpeg_export::ExportEvent;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "go_export", None);
    let (sender, receiver) = std::sync::mpsc::channel();
    app.render_events = Some(receiver);
    sender
        .send(ExportEvent::Progress(0.37, String::new()))
        .unwrap();
    app.on_frame_metrics(Default::default());
    assert_eq!(app.ui.state("render_running"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.state("render_progress"), Some(&Value::Int(37)));
    sender.send(ExportEvent::Finished(String::new())).unwrap();
    app.on_frame_metrics(Default::default());
    assert_eq!(app.ui.state("render_running"), Some(&Value::Bool(false)));
    assert_eq!(app.ui.state("render_progress"), Some(&Value::Int(100)));
    assert_eq!(app.screen, Screen::Export);
}

#[test]
fn export_cancellation_localizes_only_the_worker_message() {
    use kagari_vfx::core::ffmpeg_export::ExportEvent;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "go_export", None);
    for (error, expected) in [
        (
            "Export canceled by user",
            crate::ame_studio_rust_i18n::tr("書き出しをキャンセルしました。"),
        ),
        (
            "キャンセル後の削除失敗",
            "キャンセル後の削除失敗".to_owned(),
        ),
    ] {
        let (sender, receiver) = std::sync::mpsc::channel();
        app.render_events = Some(receiver);
        sender.send(ExportEvent::Error(error.into())).unwrap();
        app.on_frame_metrics(Default::default());
        assert_eq!(app.render_status, expected);
        assert!(!app.export_in_progress());
    }
}

#[test]
fn project_switch_keeps_running_export_destination_until_terminal_event() {
    use kagari_vfx::core::{ffmpeg_export::ExportEvent, timeline::Project};
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "go_export", None);
    app.video_export_codec_idx = 0;
    app.video_output_path = "/tmp/first.mp4".into();
    let (tx, rx) = std::sync::mpsc::channel();
    app.render_events = Some(rx);
    for name in ["Second", "Third"] {
        app.install_loaded_project(Project::empty_for_new_project(), name, None)
            .unwrap();
        tx.send(ExportEvent::Progress(0.4, String::new())).unwrap();
        app.on_frame_metrics(Default::default());
        assert_eq!(
            app.ui.state("video_output_path"),
            Some(&Value::String("/tmp/first.mp4".into()))
        );
        assert_eq!(app.video_output_path, format!("~/Movies/{name}.mp4"));
    }
    tx.send(ExportEvent::Finished(String::new())).unwrap();
    app.on_frame_metrics(Default::default());
    assert_eq!(
        app.ui.state("video_output_path"),
        Some(&Value::String("~/Movies/Third.mp4".into()))
    );
    assert!(app.render_status.contains("/tmp/first.mp4"));
    assert!(!app.render_status.contains("Third"));
    assert_eq!(app.render_progress, 0);

    let (tx, rx) = std::sync::mpsc::channel();
    app.still_export_events = Some(rx);
    app.install_loaded_project(Project::empty_for_new_project(), "Fourth", None)
        .unwrap();
    assert_eq!(app.video_output_path, "~/Movies/Fourth.mp4");
    tx.send(Ok("/tmp/third.png".into())).unwrap();
    app.on_frame_metrics(Default::default());
    assert_eq!(app.output_path, "~/Movies/Fourth.png");
    assert!(app.still_status.contains("/tmp/third.png"));
    assert!(!app.previous_still_running);
}

#[test]
fn sequence_and_gif_exports_do_not_replace_movie_destination() {
    use kagari_vfx::core::ffmpeg_export::ExportEvent;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "go_export", None);
    app.video_output_path = "/tmp/movie.mp4".into();
    for target in ["/tmp/frames", "/tmp/animation.gif"] {
        app.video_overwrite_pending = true;
        app.begin_alternate_export(std::path::Path::new(target));
        assert!(!app.video_overwrite_pending);
        let (tx, rx) = std::sync::mpsc::channel();
        app.render_events = Some(rx);
        tx.send(ExportEvent::Progress(0.3, String::new())).unwrap();
        app.on_frame_metrics(Default::default());
        assert_eq!(app.display_video_destination(), target);
        tx.send(ExportEvent::Finished(String::new())).unwrap();
        app.on_frame_metrics(Default::default());
        assert_eq!(app.display_video_destination(), "/tmp/movie.mp4");
        assert!(app.render_status.contains(target));
        assert_eq!(app.render_progress, 100);
    }
}

#[test]
fn idle_export_page_drains_video_and_png_without_canvas_frames() {
    use kagari_vfx::core::ffmpeg_export::ExportEvent;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "go_export", None);
    let (tx, rx) = std::sync::mpsc::channel();
    app.render_events = Some(rx);
    assert!(app.tick_interval().is_some());
    tx.send(ExportEvent::Progress(0.25, String::new())).unwrap();
    app.on_tick();
    assert_eq!(app.ui.state("render_progress"), Some(&Value::Int(25)));
    tx.send(ExportEvent::Finished(String::new())).unwrap();
    app.on_tick();
    assert_eq!(app.ui.state("render_running"), Some(&Value::Bool(false)));
    assert!(!app.export_in_progress());

    let (tx, rx) = std::sync::mpsc::channel();
    app.still_export_events = Some(rx);
    assert!(app.tick_interval().is_some());
    tx.send(Ok("/tmp/idle.png".into())).unwrap();
    app.on_tick();
    assert!(app.still_status.contains("idle.png"));
    assert!(!app.export_in_progress());
}

#[test]
fn idle_tick_finishes_proxy_and_video_import_without_canvas_metrics() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    let (tx, rx) = std::sync::mpsc::channel();
    app.proxy_generation = Some(LayerProxyGenerationJob {
        worker: None,
        receiver: rx,
        cancel: Default::default(),
        resolution: Default::default(),
        layer_id: "test".into(),
        composition_id: app.project_model.active_composition().id.clone(),
        project_file_path: None,
        project_name: app.project_name.clone(),
        project_generation: app.project_generation,
    });
    tx.send(LayerProxyGenerationMessage::Progress { done: 3, total: 4 })
        .unwrap();
    assert!(app.tick_interval().is_some());
    app.on_tick();
    assert_eq!(app.proxy_progress, 75);
    drop(tx);
    app.on_tick();
    assert!(app.proxy_generation.is_none());

    let missing = std::env::temp_dir().join(format!("missing-test-{}.mp4", std::process::id()));
    app.start_video_import(missing, None, None, false);
    assert!(app.video_import.is_some());
    assert!(app.tick_interval().is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app.video_import.is_some() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.on_tick();
    }
    assert!(app.video_import.is_none());
}
