use super::*;

impl KagariStudio {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let ui = compile_with_sources(
            "src/ui/ame/kagari_studio.ame",
            ame_sources::STUDIO_ROOT,
            ame_sources::STUDIO_MODULES,
        )?;
        let recents = load_recent_items();
        let saved = read_preferences();
        let mut recent_effect_ids: Vec<String> = Vec::with_capacity(4);
        if let Some(saved_effects) = saved
            .get("recent_effects")
            .and_then(serde_json::Value::as_array)
        {
            for id in saved_effects.iter().filter_map(serde_json::Value::as_str) {
                if !id.is_empty()
                    && id.len() <= 64
                    && !recent_effect_ids.iter().any(|recent| recent == id)
                {
                    recent_effect_ids.push(id.to_owned());
                }
                if recent_effect_ids.len() == 4 {
                    break;
                }
            }
        }
        let mut favorite_effect_ids: Vec<String> = Vec::new();
        if let Some(saved_favorites) = saved
            .get("favorite_effects")
            .and_then(serde_json::Value::as_array)
        {
            for id in saved_favorites.iter().filter_map(serde_json::Value::as_str) {
                if !id.is_empty()
                    && id.len() <= 64
                    && !favorite_effect_ids.iter().any(|favorite| favorite == id)
                {
                    favorite_effect_ids.push(id.to_owned());
                }
            }
        }
        let workspace_left_ratios = read_workspace_ratios(
            &saved,
            "workspace_left_ratios",
            Some("workspace_left_ratio"),
            WORKSPACE_LEFT_DEFAULTS,
            0.16,
            0.36,
        );
        let workspace_center_ratios = read_workspace_ratios(
            &saved,
            "workspace_center_ratios",
            Some("workspace_center_ratio"),
            WORKSPACE_CENTER_DEFAULTS,
            0.54,
            0.84,
        );
        let workspace_vertical_ratios = read_workspace_ratios(
            &saved,
            "workspace_vertical_ratios",
            None,
            [WORKSPACE_VERTICAL_DEFAULT; 16],
            0.20,
            0.80,
        );
        let show_home_on_startup = saved
            .get("startup_home")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let autosave_secs = normalize_autosave_secs(
            saved
                .get("autosave_secs")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(300),
        );
        let memory_limit_gb = saved
            .get("cache_mb")
            .and_then(serde_json::Value::as_u64)
            .map(|mb| (mb as f64 / 1024.0).clamp(1.0, 64.0))
            .unwrap_or(12.0);
        let undo_steps = saved
            .get("undo_steps")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(50)
            .clamp(10, 500) as usize;
        let recovery_slots = saved
            .get("recovery_slots")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(10)
            .clamp(1, 50) as usize;
        let restore_previous_state = saved
            .get("restore_previous_state")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let confirm_close_project = saved
            .get("confirm_close_project")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let confirm_exit = saved
            .get("confirm_exit")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let adaptive_preview = saved
            .get("adaptive_preview")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let audio_preview = saved
            .get("audio_preview")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let gpu_enabled = saved
            .get("gpu_compute_enabled")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let saved_string = |key: &str, fallback: String| {
            saved
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
                .unwrap_or(fallback)
        };
        let saved_bool = |key: &str, fallback: bool| {
            saved
                .get(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(fallback)
        };
        let saved_f64 = |key: &str, fallback: f64| {
            saved
                .get(key)
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite())
                .unwrap_or(fallback)
        };
        let saved_select = |key: &str, fallback: &str, allowed: &[&str]| {
            let value = saved_string(key, fallback.to_owned());
            if allowed.contains(&value.as_str()) {
                value
            } else {
                fallback.to_owned()
            }
        };
        let accent_color = saved_string("accent_color", default_accent_color());
        let accent_color = if parse_hex_color(&accent_color).is_some() {
            accent_color
        } else {
            default_accent_color()
        };
        let ui_locale = saved_string("ui_locale", "ja".to_owned());
        let ui_locale = if ame_sources::i18n::is_supported_locale(&ui_locale) {
            ui_locale
        } else {
            "ja".to_owned()
        };
        // In test builds, process-global locale is owned by tests holding
        // `locale_lock()`. Applying the persisted preference here would let any
        // parallel `KagariStudio::new()` clobber an explicit test locale.
        #[cfg(not(test))]
        crate::ame_studio_rust_i18n::set_active_locale(&ui_locale);
        let auto_project_names = saved_bool("auto_project_names", true);
        let renderer = saved_select(
            "renderer",
            if gpu_enabled { "gpu" } else { "cpu" },
            &["gpu", "cpu"],
        );
        let background_render = saved_bool("background_render", true);
        let preview_quality = saved_select(
            "preview_quality",
            "auto",
            &["auto", "performance", "quality", "full", "high", "balanced"],
        );
        let high_quality_preview = saved_bool("high_quality_preview", true);
        let preview_resolution = saved_select(
            "preview_resolution",
            "auto",
            &["auto", "full", "half", "quarter"],
        );
        let still_duration_secs = saved_f64("still_duration_secs", 5.0).clamp(0.1, 600.0);
        let image_sequence_detect = saved_bool("image_sequence_detect", true);
        let proxy_auto_generate = saved_bool("proxy_auto_generate", false);
        let hardware_decode = saved_bool("hardware_decode", true);
        let preferred_decoder =
            saved_select("preferred_decoder", "auto", &["auto", "ffmpeg", "software"]);
        let media_color_space = saved_select(
            "media_color_space",
            "project",
            &["project", "srgb", "rec709"],
        );
        let grid_visible = saved_bool("grid_visible", false);
        let motion_path_visible = saved_bool("motion_path_visible", true);
        let grid_spacing = saved_f64("grid_spacing", 100.0).clamp(8.0, 512.0);
        let safe_area_visible = saved_bool("safe_area_visible", false);
        let color_management = saved_select(
            "color_management",
            "project",
            &["project", "aces", "rec709", "srgb"],
        );
        let gamma = saved_select("gamma", "2.2", &["2.2", "2.4", "1.8", "1.0"]);
        let hdr_enabled = saved_bool("hdr_enabled", false);
        let playback_quality = saved_select(
            "playback_quality",
            "auto",
            &["auto", "performance", "quality", "full", "high", "balanced"],
        );
        let playback_start_mode =
            saved_select("playback_start_mode", "current", &["current", "beginning"]);
        let pre_roll_secs = saved_f64("pre_roll_secs", 1.0).clamp(0.0, 10.0);
        let post_roll_secs = saved_f64("post_roll_secs", 1.0).clamp(0.0, 10.0);
        let playback_volume = saved_f64("playback_volume", 100.0).clamp(0.0, 100.0);
        let playback_cache = saved_bool("playback_cache", true);
        let scrub_audio = saved_bool("scrub_audio", false);
        let show_audio_peaks = saved_bool("show_audio_peaks", true);
        let project_dir = saved_string("project_dir", default_project_dir());
        let preview_cache_dir = saved_string("preview_cache_dir", default_preview_cache_dir());
        let temp_dir = saved_string("temp_dir", default_temp_dir());
        let autosave_dir = saved_string("autosave_dir", default_autosave_dir());
        let backup_dir = saved_string("backup_dir", default_backup_dir());
        let backup_generations = saved
            .get("backup_generations")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(10)
            .clamp(1, 100);
        let asset_library_dir = saved_string("asset_library_dir", default_asset_library_dir());
        let shortcut_filter = saved_select(
            "shortcut_filter",
            "all",
            &[
                "all", "file", "edit", "playback", "timeline", "view", "tools",
            ],
        );
        let ui_theme = match saved_string("ui_theme", "dark".to_owned()).as_str() {
            "light" => "light".to_owned(),
            _ => "dark".to_owned(),
        };
        let ui_scale = match saved_string("ui_scale", "100".to_owned()).as_str() {
            s @ ("85" | "100" | "115" | "125") => s.to_owned(),
            _ => "100".to_owned(),
        };
        let shortcut_preset = match saved_string("shortcut_preset", "default".to_owned()).as_str() {
            s @ ("default" | "after_effects" | "custom") => s.to_owned(),
            _ => "default".to_owned(),
        };
        let custom_shortcuts: std::collections::HashMap<String, String> = saved
            .get("custom_shortcuts")
            .and_then(serde_json::Value::as_object)
            .map(|map| {
                map.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        let configured_cache_path = saved
            .get("disk_cache_directory")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let cache_path = if configured_cache_path.is_empty() {
            kagari_vfx::core::frame_cache::disk_cache::cache_directory()
                .display()
                .to_string()
        } else {
            configured_cache_path.clone()
        };
        let cache_limit = saved
            .get("disk_cache_gb")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(100)
            .clamp(10, 500)
            .to_string();
        kagari_vfx::core::frame_cache::disk_cache::set_max_disk_bytes(
            cache_limit.parse::<u64>().unwrap_or(100) * 1024 * 1024 * 1024,
        );
        let cache_directory = if configured_cache_path.trim().is_empty() {
            None
        } else {
            Some(expand_home_path(&configured_cache_path))
        };
        let _ = kagari_vfx::core::frame_cache::disk_cache::set_cache_directory(cache_directory);
        let cache_usage_bytes = kagari_vfx::core::frame_cache::disk_cache::current_disk_usage();
        let mut assets = AssetStore::default();
        for index in 0..4 {
            let preview = recent_preview(recents.get(index).map(|item| item.path.as_path()), index);
            assets.insert(
                AssetKey::new(format!("kagari.home.recent.{}", index + 1), 1)?,
                Ok(AssetData::new(preview.0, preview.1)?),
            );
        }
        assets.insert(
            AssetKey::new("kagari.logo", 1)?,
            Ok(AssetData::new(
                AssetMime::Png,
                include_bytes!("../../../assets/kagari_logo_transparent.png").as_slice(),
            )?),
        );
        assets.insert(
            AssetKey::new("kagari.home.vfx_showcase", 1)?,
            Ok(AssetData::new(
                AssetMime::Png,
                include_bytes!("../../../assets/home/kagari_vfx_showcase_hero.png").as_slice(),
            )?),
        );
        ame_studio_app_icon_assets::insert_ui_icons(&mut assets)?;
        let (waveform_request_tx, waveform_result_rx) = spawn_waveform_decoder();
        let (asset_render_preview_request_tx, asset_render_preview_result_rx) =
            spawn_asset_preview_renderer();
        let (viewport_preview_request_tx, viewport_preview_result_rx) =
            spawn_viewport_preview_renderer();
        let text_font_families =
            kagari_vfx::core::font_rasterizer::with_font_rasterizer(|rasterizer| {
                rasterizer.available_families()
            });
        let mut app = Self {
            ui,
            app_event_sender: None,
            assets,
            asset_preview_image: None,
            asset_preview_failed_asset_id: None,
            asset_render_preview_cache: std::collections::HashMap::new(),
            asset_render_preview_requested: std::collections::HashSet::new(),
            asset_render_preview_pending: std::collections::HashMap::new(),
            asset_render_preview_request_tx,
            asset_render_preview_result_rx,
            asset_preview_worker_failed: false,
            text_font_families,
            viewport_preview_request_tx,
            viewport_preview_result_rx,
            viewport_preview_inflight: false,
            viewport_preview_active_key: None,
            viewport_preview_cancel: None,
            viewport_preview_worker_failed: false,
            viewport_preview_failed: None,
            screen: if show_home_on_startup {
                Screen::Home
            } else {
                Screen::Editor
            },
            docs_detail_page: false,
            docs_title: "基本操作".to_owned(),
            docs_body: "プロジェクトの作成、コンポジションの設定、レイヤーの追加について"
                .to_owned(),
            clear_cache_confirm: false,
            settings_category: 0,
            openfx_plugins: Vec::new(),
            openfx_search_paths: String::new(),
            openfx_status: "再スキャンで検出済み OpenFX バンドルを検査できます。".to_owned(),
            frei0r_plugins: Vec::new(),
            frei0r_search_paths: String::new(),
            frei0r_status: "再スキャンで Frei0r 1.x プラグインを検出できます。".to_owned(),
            aegp_status: "待機中 (C-ABI PF_Cmd_RENDER ブリッジ準備完了)".to_owned(),
            settings_open: false,
            command_palette_open: false,
            workspace_picker_open: false,
            exit_confirm_open: false,
            project_switch_confirm_open: false,
            composition_remove_confirm_open: false,
            layer_remove_confirm_open: false,
            history_panel_open: false,
            pending_project_path: None,
            pending_new_project: false,
            composition_settings_status: String::new(),
            settings_snapshot: None,
            restore_previous_state,
            confirm_close_project,
            confirm_exit,
            adaptive_preview,
            audio_preview,
            show_home_on_startup,
            autosave_secs,
            gpu_enabled,
            memory_limit_gb,
            undo_steps,
            recovery_slots,
            cache_path,
            cache_path_status: String::new(),
            settings_feedback: String::new(),
            settings_defaults_confirm_open: false,
            settings_search: String::new(),
            cache_limit,
            cache_usage_bytes,
            accent_color,
            ui_theme,
            ui_scale,
            ui_locale,
            auto_project_names,
            renderer,
            background_render,
            preview_quality,
            high_quality_preview,
            preview_resolution,
            still_duration_secs,
            image_sequence_detect,
            proxy_auto_generate,
            hardware_decode,
            preferred_decoder,
            media_color_space,
            grid_visible,
            grid_spacing,
            safe_area_visible,
            thirds_guide_visible: false,
            checkerboard_visible: false,
            color_management,
            gamma,
            hdr_enabled,
            playback_quality,
            playback_start_mode,
            pre_roll_secs,
            post_roll_secs,
            playback_volume,
            playback_cache,
            scrub_audio,
            show_audio_peaks,
            project_dir,
            preview_cache_dir,
            temp_dir,
            autosave_dir,
            backup_dir,
            backup_generations,
            asset_library_dir,
            shortcut_filter,
            shortcut_search: String::new(),
            shortcut_preset,
            custom_shortcuts,
            compact: false,
            narrow: false,
            tiny_height: false,
            home_hero_large: true,
            home_hero_xlarge: true,
            medium: false,
            wide: true,
            home_scroll_tier: "full".to_owned(),
            render_queue: false,
            workspace: Workspace::Default,
            selected_tool: "Selection",
            roto_foreground: true,
            roto_brush_radius: 8.0,
            roto_feather_radius: 3.0,
            roto_status: "前景をなぞってマットを作成".to_owned(),
            layer_name: String::new(),
            search: String::new(),
            timeline_search: String::new(),
            project_search: String::new(),
            project_sort: "updated".to_owned(),
            project_sort_desc: true,
            selected_project_paths: std::collections::BTreeSet::new(),
            active_project_path: None,
            current_time: format_timecode(0, 30),
            zoom_manually_adjusted: false,
            current_frame: 0,
            timeline_width: 0.0,
            timeline_canvas_height: 0.0,
            graph_canvas_width: 0.0,
            graph_canvas_height: 180.0,
            timeline_zoom: 1.0,
            timeline_start_frame: 0.0,
            timeline_vertical_scroll: 0.0,
            timeline_scrollbar_hover: false,
            timeline_scrollbar_drag: None,
            virtual_list_ranges: std::collections::HashMap::new(),
            workspace_left_ratios,
            workspace_center_ratios,
            workspace_vertical_ratios,
            dock_workspace_layout: DEFAULT_DOCK_WORKSPACE_LAYOUT.to_owned(),
            dock_swap_sides: saved
                .get("dock_swap_sides")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            dock_timeline_top: saved
                .get("dock_timeline_top")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            dock_left_panel: saved
                .get("dock_left_panel")
                .and_then(|value| value.as_str())
                .filter(|s| matches!(*s, "project" | "scene" | "assets"))
                .unwrap_or("project")
                .to_owned(),
            dock_right_panel: saved
                .get("dock_right_panel")
                .and_then(|value| value.as_str())
                .filter(|s| matches!(*s, "properties" | "effects" | "color" | "scene"))
                .unwrap_or("properties")
                .to_owned(),
            viewport_channel_mode: "RGBA".to_string(),
            viewport_exposure_ev: 0.0,
            viewport_wipe_enabled: false,
            viewport_wipe_split: 0.5,
            viewport_wipe_dragging: false,
            motion_sketch_armed: false,
            motion_sketch_recording: false,
            motion_sketch_samples: Vec::new(),
            puppet_pin_drag: None,
            graph_smoother_tolerance: 2.0,
            graph_wiggle_freq: 2.5,
            graph_wiggle_amp: 18.0,
            graph_speed_mode: false,
            mask_auto_trace_threshold: 0.5,
            mask_caf_mode: "オブジェクト".to_owned(),
            viewport_scale_drag: None, viewport_anchor_drag: None, key_nav_feedback: None,
            viewport_scale_axis: ScaleGizmoAxis::Both,
            viewport_rotation_drag: None,
            viewport_hover_pos: None,
            timeline_hover_pos: None,
            preview_revision: 0,
            preview_cache: Default::default(), preview_cache_synced_generation: 0,
            viewport_mapping: None,
            viewport_drag: None, viewport_drag_fine: false,
            mask_vertex_drag: None,
            viewport_pan: [0.0, 0.0],
            viewport_pan_drag: None,
            viewport_pen_start: None,
            viewport_pen_current: None,
            viewport_pen_nodes: Vec::new(),
            viewport_pen_dragging_handle: false,
            bezier_shape_vertex_drag: None,
            roto_live_stroke: None,
            roto_analysis_job: None,
            roto_propagation_job: None,
            light_gizmo_drag: None,
            camera_nav_drag: None,
            timeline_scrubbing: false,
            scrub_last_move_at: None, gesture_start_frame: None, gesture_start_range: None, primary_pointer_down: false, transform_scrub_last_at: None, param_slider_last_at: None, param_slider_action: String::new(), text_edit_last_at: None, text_edit_action: "", text_edit_source: String::new(),
            timeline_clip_drag: None,
            timeline_layer_reorder: None,
            timeline_marker_drag: None,
            layer_range_anchor: None,
            timeline_work_area_drag: None,
            timeline_snap_frame: None,
            expanded_timeline_layers: std::collections::HashSet::new(),
            timeline_prop_filter: TimelinePropFilter::All,
            timeline_prop_drag: None,
            copied_layer: None,
            copied_layers: Vec::new(),
            selected_keyframe_frames: std::collections::BTreeSet::new(),
            timeline_marquee: None,
            git_commit_message: String::new(),
            git_branch_input: String::new(),
            git_status_feedback: String::new(),
            git_repo_status: kagari_vfx::core::project_git::GitRepoStatus::default(),
            timeline_view: TimelineView::All,
            properties_section: PropertiesSection::Transform,
            timeline_snap_enabled: true,
            graph_channel: GraphChannel::PositionX,
            graph_key_drag: None, graph_marquee: None, graph_marquee_additive: false, graph_marquee_selection_before: None,
            graph_bezier_drag: None,
            copied_graph_keyframe: None, copied_graph_keys: None,
            copied_layer_transform: None,
            copied_layer_effects: Vec::new(),
            copied_layer_masks: Vec::new(),
            flowchart_wire_drag: None,
            color_scope_mode: ColorScopeMode::Parade,
            color_scope_hover: false,
            engine_hub_status: "エンジン統合ハブ待機中".to_owned(),
            compositor_graph: {
                let mut g = kagari_vfx::core::compositor_node_graph::CompositorNodeGraph::new();
                g.add_node(
                    1,
                    "MediaIn",
                    kagari_vfx::core::compositor_node_graph::NodeKind::MediaIn,
                );
                g.add_node(
                    2,
                    "ColorWheel",
                    kagari_vfx::core::compositor_node_graph::NodeKind::ColorWheelGrade(
                        Default::default(),
                    ),
                );
                g.add_node(
                    999,
                    "MediaOut",
                    kagari_vfx::core::compositor_node_graph::NodeKind::MediaOut,
                );
                let _ = g.connect(1, 2, 0);
                let _ = g.connect(2, 999, 0);
                g
            },
            node_graph_selected_id: Some(2),
            node_graph_hover: None,
            node_graph_next_id: 3,
            node_graph_status: "DAG準備完了 (3ノード: MediaIn → ColorWheel → MediaOut)".to_owned(),
            node_graph_bounds: None,
            node_graph_positions: std::collections::HashMap::new(),
            node_graph_drag_node: None,
            node_graph_pan_drag: None,
            graph_pan_drag: None,
            graph_scrubbing: false,
            timeline_pan_drag: None,
            flowchart_pan_drag: None,
            flowchart_pan: [0.0, 0.0],
            flowchart_hover: None,
            flowchart_zoom: 1.0,
            node_graph_pan: [0.0, 0.0],
            node_graph_zoom: 1.0,
            node_graph_drag_wire: None,
            node_graph_live_preview: false,
            node_graph_viewer_1: None,
            node_graph_viewer_2: Some(2),
            node_graph_bypassed_ids: std::collections::HashSet::new(),
            node_graph_groups: Vec::new(),
            audio_console_bounds: None,
            audio_console_hover: None,
            audio_console_drag_layer_id: None,
            audio_console_scroll: 0.0,
            audio_plugin_status: String::new(),
            detected_audio_plugins: Vec::new(),
            local_ai_status: String::new(),
            local_ai_models: Vec::new(),
            engine_hub_expanded: false,
            corner_pin_drag: None,
            tutorial_step: 0,
            effect_category: "all",
            color_wheel_drag: None,
            color_wheels_bounds: None,
            color_wheels_hover: None, accent_swatches_hover: None, accent_swatches_size: (0.0, 0.0),
            hide_shy_layers: false,
            waveform_cache: std::collections::HashMap::new(),
            waveform_cache_revisions: std::collections::HashMap::new(),
            waveform_cache_last_used: std::collections::HashMap::new(),
            waveform_cache_use_clock: 0,
            waveform_requested: std::collections::HashMap::new(),
            waveform_failed: std::collections::HashMap::new(),
            waveform_worker_failed: false,
            waveform_request_tx,
            waveform_result_rx,
            playback_anchor: None,
            last_autosave_at: std::time::Instant::now(),
            autosave_job: None,
            last_snapshot: None,
            zoom: "100%".to_owned(),
            position_x: 960.0,
            position_y: 540.0,
            anchor_x: 0.0,
            anchor_y: 0.0,
            rotation_degrees: 0.0,
            scale_x: 20.0,
            scale_y: 20.0,
            opacity: 100.0,
            effect_search: String::new(),
            effect_parameter_search: String::new(), effect_parameter_animated_only: false, effect_parameter_modified_only: false, layer_rename_open: false, layer_rename_draft: String::new(),
            recent_effect_ids,
            favorite_effect_ids,
            effect_catalog_expanded: false,
            effect_browser_expanded: false,
            animation_preset_search: String::new(),
            animation_preset_status: String::new(),
            text_font_search: String::new(),
            asset_status: "素材を読み込むとシーンに追加されます。".to_owned(),
            asset_folder_id: None,
            new_asset_folder_name: String::new(),
            project_asset_search: String::new(),
            project_asset_search_all_folders: false,
            project_assets_missing_only: false,
            project_assets_sort_by_type: false,
            timeline_nle_mode: false,
            timeline_height_expanded: false,
            project_asset_grid_mode: false,
            asset_grid_scroll: 0.0,
            asset_grid_total_height: 0.0,
            asset_grid_width: 0.0,
            asset_grid_height: 0.0,
            asset_grid_hover: None,
            asset_grid_scrollbar_hover: false,
            asset_grid_scrollbar_drag: None,
            shuttle_speed: 0.0,
            layer_attribute_clipboard: None,
            clean_feed_enabled: false, motion_path_visible, auto_keyframe_enabled: false,
            auto_key_last_property: None,
            viewport_split_wipe_enabled: false,
            variation_state: VariationState::default(),
            look_index: 0, reference_frame: None, reference_compare_enabled: false, reference_delta: 0.0,
            flip_before: None, flip_show_before: false, flip_delta: 0.0,
            creative_console_area: None,
            tour_active: false, tour_step: 0, tour_seen: false,
            viewport_split_wipe_pos: 0.5,
            export_lufs_normalize: true,
            export_auto_ducking: false,
            selected_project_asset_id: None,
            selected_layer: false,
            selected_layer_id: None,
            selected_mask_id: None,
            selected_tracker_idx: 0,
            selected_tracker_target_id: None,
            tracker_status: "トラッカーを追加して解析を開始".to_owned(),
            collapsed_scene_layers: std::collections::HashSet::new(),
            align_selected_layer_ids: std::collections::HashSet::new(),
            align_to_composition: false,
            selected_effect_id: None,
            effect_clipboard: None,
            graph_effect_parameter_id: None,
            selected_marker_frame: None,
            selected_layer_marker_frame: None,
            output_path: "~/Movies/Particle_Study.png".to_owned(),
            still_overwrite_pending: false,
            still_overwrite_identity_pending: None,
            still_status: String::new(),
            still_export_events: None,
            video_output_path: "~/Movies/Kagari_export.mp4".to_owned(),
            active_render_destination: None,
            batch_export_state: None,
            previous_render_running: false,
            previous_still_running: false,
            video_export_codec_idx: 0,
            video_export_quality: 85,
            video_export_audio_enabled: true,
            video_overwrite_pending: false,
            video_overwrite_identity_pending: None,
            project_name: "無題のエフェクト".to_owned(),
            project_file_path: None,
            save_status: String::new(),
            project_is_dirty: false,
            setup_name: "無題のプロジェクト".to_owned(),
            setup_location: "~/Documents/Kagari Studio/Projects".to_owned(),
            setup_comp_name: "コンポジション 1".to_owned(),
            setup_create_initial_comp: true,
            setup_advanced_open: false,
            setup_width: "1920".to_owned(),
            setup_height: "1080".to_owned(),
            setup_fps: "60".to_owned(),
            setup_duration_seconds: "10".to_owned(),
            setup_error: String::new(),
            setup_return_screen: if show_home_on_startup {
                Screen::Home
            } else {
                Screen::Editor
            },
            project_model: kagari_vfx::core::timeline::Project::empty_for_new_project(),
            project_generation: 0,
            project_fps: 30,
            history: kagari_vfx::core::history::ProjectHistory::new(
                kagari_vfx::core::timeline::Project::empty_for_new_project(),
            ),
            history_interaction_snapshot: None, history_interaction_cancel_state: None,
            is_playing: false,
            playback_loop: false,
            playback_range: None,
            render_progress: 0,
            render_status: crate::ame_studio_rust_i18n::tr("未実行"),
            render_events: None,
            render_terminal_event: None,
            render_cancel: None,
            render_worker: None,
            render_refresh_ticks: 0,
            still_export_worker: None,
            still_export_cancel: None,
            video_import: None,
            proxy_generation: None,
            proxy_status: String::new(),
            proxy_progress: 0,
            recent_projects: recents,
            exit_requested: false,
            viewport_text_editing: false,
            viewport_ime_preedit: String::new(),
            viewport_text_cursor: 0,
            viewport_text_anchor: None,
            canvas_last_fingerprints: std::collections::HashMap::new(),
            audio_playback: if cfg!(test) {
                kagari_vfx::core::audio_playback::AudioPlaybackEngine::new_headless(48_000)
            } else {
                kagari_vfx::core::audio_playback::AudioPlaybackEngine::new()
            },
        };
        app.history.set_max_history_entries(app.undo_steps);
        if !app.show_home_on_startup && app.restore_previous_state {
            let recent_paths = app
                .recent_projects
                .iter()
                .map(|item| item.path.clone())
                .collect::<Vec<_>>();
            for path in recent_paths {
                let name = path
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Project");
                if app.load_project_file(&path, name).is_ok() {
                    app.screen = Screen::Editor;
                    break;
                }
            }
        }
        kagari_vfx::core::compute_pipeline::set_gpu_effects_enabled(app.gpu_enabled);
        kagari_vfx::core::video_decode::set_hardware_decode_config(
            app.hardware_decode,
            &app.preferred_decoder,
        );
        app.sync_bindings()?;
        app.sync_recent_projects_bindings()?;
        if std::env::var_os("KAGARI_OPEN_DEMO").is_some() {
            app.load_demo_vfx_scene();
            app.start_first_run_tour();
            app.sync_bindings()?;
        }
        Ok(app)
    }
}
