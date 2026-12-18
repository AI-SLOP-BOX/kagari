use super::*;
use ame_studio_preferences_storage::format_cache_size;

impl KagariStudio {
    pub(crate) fn sync_environment_bindings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.screen != Screen::Editor || self.settings_open {
            self.workspace_picker_open = false;
        }
        let shortcut_for_action = |action: &str, fallback: &str| {
            let keys = super::ame_studio_shortcuts::SHORTCUT_DEFS
                .iter()
                .find(|def| def.action == action)
                .map(|def| {
                    super::ame_studio_prefs_runtime::resolve_shortcut_keys(
                        def,
                        &self.shortcut_preset,
                        &self.custom_shortcuts,
                    )
                })
                .unwrap_or_else(|| fallback.to_owned());
            super::ame_studio_prefs_runtime::display_shortcut_keys(&keys)
        };
        let shortcut_labels = [
            (
                "shortcut_primary_prefix",
                if cfg!(target_os = "macos") {
                    "⌘"
                } else {
                    "Ctrl+"
                }
                .to_owned(),
            ),
            (
                "shortcut_primary_k",
                if cfg!(target_os = "macos") {
                    "⌘K"
                } else {
                    "Ctrl+K"
                }
                .to_owned(),
            ),
            (
                "shortcut_undo",
                shortcut_for_action("undo_project", "Ctrl+Z"),
            ),
            (
                "shortcut_redo",
                shortcut_for_action("redo_project", "Ctrl+Shift+Z"),
            ),
            (
                "shortcut_duplicate",
                shortcut_for_action("duplicate_selected_layer", "Ctrl+D"),
            ),
            (
                "shortcut_split",
                shortcut_for_action("split_selected_layer_at_playhead", "Ctrl+Shift+D"),
            ),
            (
                "shortcut_precompose",
                shortcut_for_action("precompose_selected_layers", "Ctrl+Shift+C"),
            ),
        ];
        for (name, label) in shortcut_labels {
            self.ui.set_binding(name, Value::String(label))?;
        }
        for (name, screen) in [
            ("home_page", Screen::Home),
            ("projects_page", Screen::Projects),
            ("activity_page", Screen::Activity),
            ("documents_page", Screen::Documents),
            ("project_setup_page", Screen::ProjectSetup),
            ("editor_page", Screen::Editor),
            ("export_page", Screen::Export),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.screen == screen))?;
        }
        self.ui
            .set_binding("settings_page", Value::Bool(self.settings_open))?;
        self.ui.set_binding(
            "command_palette_open",
            Value::Bool(self.command_palette_open),
        )?;
        self.ui.set_binding(
            "workspace_picker_open",
            Value::Bool(self.workspace_picker_open),
        )?;
        self.ui.set_binding(
            "modal_open",
            Value::Bool(
                self.settings_open
                    || self.command_palette_open
                    || self.project_switch_confirm_open
                    || self.composition_remove_confirm_open
                    || self.layer_remove_confirm_open
                    || self.exit_confirm_open,
            ),
        )?;
        self.ui
            .set_binding("exit_confirm_open", Value::Bool(self.exit_confirm_open))?;
        self.ui
            .set_binding("layer_name", Value::String(self.layer_name.clone()))?;
        self.ui.set_binding(
            "project_switch_confirm_open",
            Value::Bool(self.project_switch_confirm_open),
        )?;
        self.ui.set_binding(
            "composition_remove_confirm_open",
            Value::Bool(self.composition_remove_confirm_open),
        )?;
        self.ui.set_binding(
            "layer_remove_confirm_open",
            Value::Bool(self.layer_remove_confirm_open),
        )?;
        self.ui
            .set_binding("settings_nav_active", Value::Bool(self.settings_open))?;
        self.ui.set_binding(
            "restore_previous_state",
            Value::Bool(self.restore_previous_state),
        )?;
        self.ui.set_binding(
            "confirm_close_project",
            Value::Bool(self.confirm_close_project),
        )?;
        self.ui
            .set_binding("confirm_exit", Value::Bool(self.confirm_exit))?;
        self.ui
            .set_binding("adaptive_preview", Value::Bool(self.adaptive_preview))?;
        self.ui
            .set_binding("audio_preview", Value::Bool(self.audio_preview))?;

        let cache_limit_bytes = self
            .cache_limit
            .parse::<u64>()
            .unwrap_or(100)
            .saturating_mul(1024 * 1024 * 1024);
        let usage_percent = self
            .cache_usage_bytes
            .saturating_mul(100)
            .checked_div(cache_limit_bytes)
            .unwrap_or(0)
            .min(100) as i64;
        self.ui
            .set_binding("cache_usage_progress", Value::Int(usage_percent))?;
        self.ui.set_binding(
            "cache_usage_text",
            Value::String(format_cache_size(self.cache_usage_bytes)),
        )?;
        self.ui.set_binding("compact", Value::Bool(self.compact))?;
        self.ui.set_binding("narrow", Value::Bool(self.narrow))?;
        self.ui
            .set_binding("tiny_height", Value::Bool(self.tiny_height))?;
        self.ui
            .set_binding("home_hero_large", Value::Bool(self.home_hero_large))?;
        self.ui
            .set_binding("home_hero_xlarge", Value::Bool(self.home_hero_xlarge))?;
        self.ui
            .set_binding("home_hero_asset_ready", Value::Bool(true))?;
        self.ui.set_binding("medium", Value::Bool(self.medium))?;
        self.ui.set_binding("wide", Value::Bool(self.wide))?;
        self.ui.set_binding(
            "home_scroll_tier",
            Value::String(self.home_scroll_tier.clone()),
        )?;
        self.ui
            .set_binding("docs_detail_page", Value::Bool(self.docs_detail_page))?;
        self.ui
            .set_binding("docs_title", Value::String(self.docs_title.clone()))?;
        self.ui
            .set_binding("docs_body", Value::String(self.docs_body.clone()))?;
        self.ui
            .set_binding("clear_cache_confirm", Value::Bool(self.clear_cache_confirm))?;
        self.ui.set_binding(
            "settings_search",
            Value::String(self.settings_search.clone()),
        )?;
        let settings_search_has_results = (0..9).any(|index| {
            crate::ame_studio_preferences::settings_category_matches(index, &self.settings_search)
        });
        self.ui.set_binding(
            "settings_search_no_results",
            Value::Bool(!settings_search_has_results),
        )?;
        for (name, show_name, index) in [
            ("settings_general", "settings_show_general", 0),
            ("settings_performance", "settings_show_performance", 1),
            ("settings_media", "settings_show_media", 2),
            ("settings_display", "settings_show_display", 3),
            ("settings_playback", "settings_show_playback", 4),
            ("settings_shortcuts", "settings_show_shortcuts", 5),
            ("settings_filepath", "settings_show_filepath", 6),
            ("settings_external", "settings_show_external", 7),
            ("settings_experimental", "settings_show_experimental", 8),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.settings_category == index))?;
            self.ui.set_binding(
                show_name,
                Value::Bool(crate::ame_studio_preferences::settings_category_matches(
                    index,
                    &self.settings_search,
                )),
            )?;
        }

        let openfx_plugins = self
            .openfx_plugins
            .iter()
            .map(|plugin| {
                Value::Record(std::collections::BTreeMap::from([
                    ("name".to_owned(), Value::String(plugin.name.clone())),
                    ("path".to_owned(), Value::String(plugin.path.clone())),
                    ("status".to_owned(), Value::String(plugin.status.clone())),
                ]))
            })
            .collect();
        self.ui
            .set_binding("openfx_plugins", Value::List(openfx_plugins))?;
        self.ui.set_binding(
            "has_openfx_plugins",
            Value::Bool(!self.openfx_plugins.is_empty()),
        )?;
        self.ui.set_binding(
            "openfx_search_paths",
            Value::String(self.openfx_search_paths.clone()),
        )?;
        self.ui
            .set_binding("openfx_status", Value::String(self.openfx_status.clone()))?;
        let frei0r_plugins = self
            .frei0r_plugins
            .iter()
            .map(|plugin| {
                Value::Record(std::collections::BTreeMap::from([
                    ("name".to_owned(), Value::String(plugin.name.clone())),
                    ("path".to_owned(), Value::String(plugin.path.clone())),
                    ("status".to_owned(), Value::String(plugin.status.clone())),
                ]))
            })
            .collect();
        self.ui
            .set_binding("frei0r_plugins", Value::List(frei0r_plugins))?;
        self.ui.set_binding(
            "has_frei0r_plugins",
            Value::Bool(!self.frei0r_plugins.is_empty()),
        )?;
        self.ui.set_binding(
            "frei0r_search_paths",
            Value::String(self.frei0r_search_paths.clone()),
        )?;
        self.ui
            .set_binding("frei0r_status", Value::String(self.frei0r_status.clone()))?;
        self.ui
            .set_binding("aegp_status", Value::String(self.aegp_status.clone()))?;
        self.ui.set_binding(
            "show_home_on_startup",
            Value::Bool(self.show_home_on_startup),
        )?;
        self.ui.set_binding(
            "autosave_interval",
            Value::String(self.autosave_secs.to_string()),
        )?;
        self.ui
            .set_binding("memory_limit_gb", Value::Float(self.memory_limit_gb))?;
        self.ui
            .set_binding("undo_steps", Value::Float(self.undo_steps as f64))?;
        self.ui
            .set_binding("recovery_slots", Value::Float(self.recovery_slots as f64))?;
        self.ui
            .set_binding("gpu_enabled", Value::Bool(self.gpu_enabled))?;
        self.ui
            .set_binding("cache_path", Value::String(self.cache_path.clone()))?;
        self.ui.set_binding(
            "cache_path_status",
            Value::String(self.cache_path_status.clone()),
        )?;
        self.ui.set_binding(
            "settings_feedback",
            Value::String(self.settings_feedback.clone()),
        )?;
        self.ui.set_binding(
            "settings_defaults_confirm_open",
            Value::Bool(self.settings_defaults_confirm_open),
        )?;
        self.ui
            .set_binding("cache_limit", Value::String(self.cache_limit.clone()))?;
        self.ui
            .set_binding("accent_color", Value::String(self.accent_color.clone()))?;
        self.ui
            .set_binding("ui_theme", Value::String(self.ui_theme.clone()))?;
        self.ui
            .set_binding("ui_scale", Value::String(self.ui_scale.clone()))?;
        self.ui
            .set_binding("ui_locale", Value::String(self.ui_locale.clone()))?;
        self.ui
            .set_binding("auto_project_names", Value::Bool(self.auto_project_names))?;
        self.ui
            .set_binding("renderer", Value::String(self.renderer.clone()))?;
        self.ui
            .set_binding("background_render", Value::Bool(self.background_render))?;
        self.ui.set_binding(
            "preview_quality",
            Value::String(self.preview_quality.clone()),
        )?;
        self.ui.set_binding(
            "high_quality_preview",
            Value::Bool(self.high_quality_preview),
        )?;
        self.ui.set_binding(
            "preview_resolution",
            Value::String(self.preview_resolution.clone()),
        )?;
        self.ui.set_binding(
            "still_duration_secs",
            Value::Float(self.still_duration_secs),
        )?;
        self.ui.set_binding(
            "image_sequence_detect",
            Value::Bool(self.image_sequence_detect),
        )?;
        self.ui
            .set_binding("proxy_auto_generate", Value::Bool(self.proxy_auto_generate))?;
        self.ui
            .set_binding("hardware_decode", Value::Bool(self.hardware_decode))?;
        self.ui.set_binding(
            "preferred_decoder",
            Value::String(self.preferred_decoder.clone()),
        )?;
        self.ui.set_binding(
            "media_color_space",
            Value::String(self.media_color_space.clone()),
        )?;
        self.ui
            .set_binding("grid_visible", Value::Bool(self.grid_visible))?;
        self.ui
            .set_binding("grid_spacing", Value::Float(self.grid_spacing))?;
        self.ui
            .set_binding("safe_area_visible", Value::Bool(self.safe_area_visible))?;
        self.ui.set_binding(
            "thirds_guide_visible",
            Value::Bool(self.thirds_guide_visible),
        )?;
        self.ui.set_binding(
            "checkerboard_visible",
            Value::Bool(self.checkerboard_visible),
        )?;
        self.ui.set_binding(
            "color_management",
            Value::String(self.color_management.clone()),
        )?;
        self.ui
            .set_binding("gamma", Value::String(self.gamma.clone()))?;
        self.ui
            .set_binding("hdr_enabled", Value::Bool(self.hdr_enabled))?;
        self.ui.set_binding(
            "playback_quality",
            Value::String(self.playback_quality.clone()),
        )?;
        self.ui.set_binding(
            "playback_start_mode",
            Value::String(self.playback_start_mode.clone()),
        )?;
        self.ui
            .set_binding("pre_roll_secs", Value::Float(self.pre_roll_secs))?;
        self.ui
            .set_binding("post_roll_secs", Value::Float(self.post_roll_secs))?;
        self.ui
            .set_binding("playback_volume", Value::Float(self.playback_volume))?;
        self.ui
            .set_binding("playback_cache", Value::Bool(self.playback_cache))?;
        self.ui
            .set_binding("scrub_audio", Value::Bool(self.scrub_audio))?;
        self.ui
            .set_binding("show_audio_peaks", Value::Bool(self.show_audio_peaks))?;
        self.ui
            .set_binding("project_dir", Value::String(self.project_dir.clone()))?;
        self.ui.set_binding(
            "preview_cache_dir",
            Value::String(self.preview_cache_dir.clone()),
        )?;
        self.ui
            .set_binding("temp_dir", Value::String(self.temp_dir.clone()))?;
        self.ui
            .set_binding("autosave_dir", Value::String(self.autosave_dir.clone()))?;
        self.ui
            .set_binding("backup_dir", Value::String(self.backup_dir.clone()))?;
        self.ui.set_binding(
            "backup_generations",
            Value::Float(self.backup_generations as f64),
        )?;
        self.ui.set_binding(
            "asset_library_dir",
            Value::String(self.asset_library_dir.clone()),
        )?;
        self.ui.set_binding(
            "shortcut_filter",
            Value::String(self.shortcut_filter.clone()),
        )?;
        self.ui.set_binding(
            "shortcut_search",
            Value::String(self.shortcut_search.clone()),
        )?;
        self.ui.set_binding(
            "shortcut_preset",
            Value::String(self.shortcut_preset.clone()),
        )?;
        let shortcut_items: Vec<Value> = super::ame_studio_shortcuts::SHORTCUT_DEFS
            .iter()
            .filter_map(|def| {
                let keys = super::ame_studio_prefs_runtime::resolve_shortcut_keys(
                    def,
                    &self.shortcut_preset,
                    &self.custom_shortcuts,
                );
                let keys = super::ame_studio_prefs_runtime::display_shortcut_keys(&keys);
                let label = crate::ame_studio_rust_i18n::tr(def.label);
                let category = crate::ame_studio_rust_i18n::tr(def.category_label);
                let category_matches =
                    self.shortcut_filter == "all" || self.shortcut_filter == def.category;
                let search_matches = super::ame_studio_shortcuts::shortcut_matches_search(
                    def,
                    &self.shortcut_search,
                    &label,
                    &category,
                    &keys,
                );
                if !category_matches || !search_matches {
                    return None;
                }
                Some(Value::Record(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::String(def.id.to_owned())),
                    ("category".to_owned(), Value::String(category)),
                    ("label".to_owned(), Value::String(label)),
                    ("keys".to_owned(), Value::String(keys)),
                ])))
            })
            .collect();
        self.ui.set_binding(
            "has_shortcut_items",
            Value::Bool(!shortcut_items.is_empty()),
        )?;
        self.ui
            .set_binding("shortcut_items", Value::List(shortcut_items))?;
        self.ui
            .set_binding("output_path", Value::String(self.output_path.clone()))?;
        self.ui.set_binding(
            "still_overwrite_pending",
            Value::Bool(self.still_overwrite_pending),
        )?;
        self.ui.set_binding(
            "still_status",
            Value::String(Self::export_status_label(
                &self.still_status,
                self.previous_still_running,
            )),
        )?;
        self.ui
            .set_binding("project_name", Value::String(self.project_name.clone()))?;
        self.ui
            .set_binding("save_status", Value::String(self.save_status.clone()))?;
        self.ui
            .set_binding("project_is_dirty", Value::Bool(self.project_is_dirty))?;

        // Setup page bindings
        self.ui
            .set_binding("setup_name", Value::String(self.setup_name.clone()))?;
        self.ui
            .set_binding("setup_location", Value::String(self.setup_location.clone()))?;
        self.ui.set_binding(
            "setup_comp_name",
            Value::String(self.setup_comp_name.clone()),
        )?;
        self.ui.set_binding(
            "setup_create_initial_comp",
            Value::Bool(self.setup_create_initial_comp),
        )?;
        let setup_preset = match (
            self.setup_width.as_str(),
            self.setup_height.as_str(),
            self.setup_fps.as_str(),
        ) {
            ("1920", "1080", "60") => "full_hd",
            ("3840", "2160", "24") => "4k",
            ("1080", "1920", "60") => "vertical",
            ("1080", "1080", "30") => "square",
            _ => "custom",
        };
        self.ui
            .set_binding("setup_preset", Value::String(setup_preset.to_owned()))?;
        self.ui
            .set_binding("setup_advanced_open", Value::Bool(self.setup_advanced_open))?;
        self.ui
            .set_binding("setup_width", Value::String(self.setup_width.clone()))?;
        self.ui
            .set_binding("setup_height", Value::String(self.setup_height.clone()))?;
        self.ui
            .set_binding("setup_fps", Value::String(self.setup_fps.clone()))?;
        self.ui.set_binding(
            "setup_duration_seconds",
            Value::String(self.setup_duration_seconds.clone()),
        )?;
        self.ui
            .set_binding("setup_error", Value::String(self.setup_error.clone()))?;
        self.ui.set_binding(
            "setup_hd_selected",
            Value::Bool(self.setup_width == "1280" && self.setup_height == "720"),
        )?;
        self.ui.set_binding(
            "setup_full_hd_selected",
            Value::Bool(self.setup_width == "1920" && self.setup_height == "1080"),
        )?;
        self.ui.set_binding(
            "setup_uhd_selected",
            Value::Bool(self.setup_width == "3840" && self.setup_height == "2160"),
        )?;
        self.ui.set_binding(
            "setup_qhd_selected",
            Value::Bool(self.setup_width == "2560" && self.setup_height == "1440"),
        )?;
        self.ui.set_binding(
            "setup_vertical_selected",
            Value::Bool(self.setup_width == "1080" && self.setup_height == "1920"),
        )?;
        self.ui.set_binding(
            "setup_square_selected",
            Value::Bool(self.setup_width == "1080" && self.setup_height == "1080"),
        )?;
        self.ui.set_binding(
            "setup_portrait_4_5_selected",
            Value::Bool(self.setup_width == "1080" && self.setup_height == "1350"),
        )?;
        for (name, rate) in [
            ("setup_fps_24_selected", "24"),
            ("setup_fps_25_selected", "25"),
            ("setup_fps_30_selected", "30"),
            ("setup_fps_50_selected", "50"),
            ("setup_fps_60_selected", "60"),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.setup_fps.trim() == rate))?;
        }

        // Workspace layouts and tab views
        self.ui.set_binding(
            "workspace_left_ratio",
            Value::Float(self.workspace_left_ratios[self.workspace.index()]),
        )?;
        self.ui.set_binding(
            "workspace_center_ratio",
            Value::Float(self.workspace_center_ratios[self.workspace.index()]),
        )?;
        self.ui.set_binding(
            "workspace_vertical_ratio",
            Value::Float(self.workspace_vertical_ratios[self.workspace.index()]),
        )?;
        self.ui
            .set_binding("dock_swap_sides", Value::Bool(self.dock_swap_sides))?;
        self.ui
            .set_binding("dock_timeline_top", Value::Bool(self.dock_timeline_top))?;
        self.ui.set_binding(
            "dock_left_is_project",
            Value::Bool(self.dock_left_panel == "project"),
        )?;
        self.ui.set_binding(
            "dock_left_is_scene",
            Value::Bool(self.dock_left_panel == "scene"),
        )?;
        self.ui.set_binding(
            "dock_left_is_assets",
            Value::Bool(self.dock_left_panel == "assets"),
        )?;
        self.ui.set_binding(
            "dock_right_is_properties",
            Value::Bool(self.dock_right_panel == "properties"),
        )?;
        self.ui.set_binding(
            "dock_right_is_effects",
            Value::Bool(self.dock_right_panel == "effects"),
        )?;
        self.ui.set_binding(
            "dock_right_is_color",
            Value::Bool(self.dock_right_panel == "color"),
        )?;
        self.ui.set_binding(
            "dock_right_is_scene",
            Value::Bool(self.dock_right_panel == "scene"),
        )?;
        self.ui.set_binding(
            "viewport_channel_mode",
            Value::String(self.viewport_channel_mode.clone()),
        )?;
        let ev_label = match self.viewport_exposure_ev as i32 {
            1 => "+1EV",
            2 => "+2EV",
            -1 => "-1EV",
            -2 => "-2EV",
            _ => "0EV",
        };
        self.ui.set_binding(
            "viewport_exposure_label",
            Value::String(ev_label.to_string()),
        )?;
        self.ui.set_binding(
            "viewport_wipe_enabled",
            Value::Bool(self.viewport_wipe_enabled),
        )?;
        let ofx_params = kagari_vfx::core::openfx_bridge::list_defined_ofx_params();
        self.ui
            .set_binding("has_ofx_params", Value::Bool(!ofx_params.is_empty()))?;
        let ofx_items = ofx_params
            .into_iter()
            .map(|p| {
                let mut m = std::collections::BTreeMap::new();
                m.insert("id".to_string(), Value::String(p.name.clone()));
                m.insert("name".to_string(), Value::String(p.name));
                m.insert("param_type".to_string(), Value::String(p.param_type));
                Value::Record(m)
            })
            .collect();
        self.ui
            .set_binding("ofx_param_items", Value::List(ofx_items))?;
        for (name, workspace) in [
            ("is_default_workspace", Workspace::Default),
            ("is_composition_workspace", Workspace::Composition),
            ("is_scene_workspace", Workspace::Scene),
            ("is_timeline_workspace", Workspace::Timeline),
            ("is_animation_workspace", Workspace::Animation),
            ("is_graph_workspace", Workspace::Graph),
            ("is_effects_workspace", Workspace::Effects),
            ("is_audio_workspace", Workspace::Audio),
            ("is_time_remap_workspace", Workspace::TimeRemap),
            ("is_mask_workspace", Workspace::Mask),
            ("is_assets_workspace", Workspace::Assets),
            ("is_text_workspace", Workspace::Text),
            ("is_layer_style_workspace", Workspace::LayerStyle),
            ("is_color_workspace", Workspace::Color),
            ("is_camera_light_workspace", Workspace::CameraLight),
            ("is_dock_workspace", Workspace::Dock),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.workspace == workspace))?;
        }
        self.ui.set_binding(
            "dock_workspace_layout",
            Value::String(self.dock_workspace_layout.clone()),
        )?;
        for (name, view) in [
            ("timeline_view_all", TimelineView::All),
            ("timeline_view_animation", TimelineView::Animation),
            (
                "timeline_view_current_keyframes",
                TimelineView::CurrentKeyframes,
            ),
            ("timeline_view_audio", TimelineView::Audio),
            ("timeline_view_media", TimelineView::Media),
            ("timeline_view_text", TimelineView::Text),
            ("timeline_view_shapes", TimelineView::Shapes),
            ("timeline_view_3d", TimelineView::ThreeD),
            ("timeline_view_cameras", TimelineView::Cameras),
            ("timeline_view_lights", TimelineView::Lights),
            ("timeline_view_markers", TimelineView::Markers),
            ("timeline_view_graph", TimelineView::Graph),
            ("timeline_view_flowchart", TimelineView::Flowchart),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.timeline_view == view))?;
        }
        self.ui
            .set_binding("motion_sketch_armed", Value::Bool(self.motion_sketch_armed))?;
        self.ui.set_binding(
            "graph_smoother_tolerance",
            Value::Float(self.graph_smoother_tolerance),
        )?;
        self.ui
            .set_binding("graph_wiggle_freq", Value::Float(self.graph_wiggle_freq))?;
        self.ui
            .set_binding("graph_wiggle_amp", Value::Float(self.graph_wiggle_amp))?;
        self.ui
            .set_binding("graph_speed_mode", Value::Bool(self.graph_speed_mode))?;
        self.ui.set_binding(
            "mask_auto_trace_threshold",
            Value::Float(self.mask_auto_trace_threshold),
        )?;
        self.ui
            .set_binding("mask_caf_mode", Value::String(self.mask_caf_mode.clone()))?;
        let timeline_filter_mode = match self.timeline_view {
            TimelineView::Animation => "animation",
            TimelineView::CurrentKeyframes => "current_keyframes",
            TimelineView::Audio => "audio",
            TimelineView::Media => "media",
            TimelineView::Text => "text",
            TimelineView::Shapes => "shapes",
            TimelineView::ThreeD => "3d",
            TimelineView::Cameras => "cameras",
            TimelineView::Lights => "lights",
            TimelineView::Markers => "markers",
            TimelineView::All | TimelineView::Graph | TimelineView::Flowchart => "all",
        };
        self.ui.set_binding(
            "timeline_filter_mode",
            Value::String(timeline_filter_mode.to_owned()),
        )?;
        self.ui.set_binding(
            "timeline_search",
            Value::String(self.timeline_search.clone()),
        )?;
        self.ui.set_binding(
            "timeline_search_active",
            Value::Bool(!self.timeline_search.trim().is_empty()),
        )?;
        for (name, section) in [
            ("properties_section_transform", PropertiesSection::Transform),
            ("properties_section_content", PropertiesSection::Content),
            ("properties_section_composite", PropertiesSection::Composite),
            ("properties_section_advanced", PropertiesSection::Advanced),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.properties_section == section))?;
        }
        self.ui
            .set_binding("can_undo", Value::Bool(self.history.can_undo()))?;
        self.ui
            .set_binding("can_redo", Value::Bool(self.history.can_redo()))?;
        self.ui.set_binding(
            "timeline_snap_enabled",
            Value::Bool(self.timeline_snap_enabled),
        )?;
        for (name, tool) in [
            ("selected_tool_select", "Selection"),
            ("selected_tool_hand", "Hand"),
            ("selected_tool_zoom", "Zoom"),
            ("selected_tool_text", "Text"),
            ("selected_tool_shape", "Shape"),
            ("selected_tool_pen", "Pen"),
            ("selected_tool_roto", "RotoBrush"),
        ] {
            self.ui
                .set_binding(name, Value::Bool(self.selected_tool == tool))?;
        }
        self.ui.set_binding(
            "selected_tool",
            Value::String(self.selected_tool.to_owned()),
        )?;
        self.ui
            .set_binding("roto_foreground", Value::Bool(self.roto_foreground))?;
        self.ui.set_binding(
            "roto_brush_radius",
            Value::Float(self.roto_brush_radius.clamp(1.0, 128.0)),
        )?;
        self.ui.set_binding(
            "roto_feather_radius",
            Value::Float(self.roto_feather_radius.clamp(0.0, 32.0)),
        )?;
        self.ui.set_binding(
            "roto_analysis_busy",
            Value::Bool(self.roto_analysis_job.is_some() || self.roto_propagation_job.is_some()),
        )?;
        self.ui
            .set_binding("roto_status", Value::String(self.roto_status.clone()))?;
        self.ui.set_binding(
            "ram_cache_status",
            Value::String(self.ram_cache_status_label()),
        )?;

        Ok(())
    }
}
