use super::*;

pub(crate) fn composition_asset_preview_cache_key(
    asset_id: &str,
    preview_revision: u64,
    composition: Option<&kagari_vfx::core::timeline::Composition>,
) -> String {
    let media_revision = composition.map_or(0, |composition| {
        kagari_vfx::core::media_revision::composition_media_revision(composition, 0)
    });
    format!("composition:{asset_id}:{preview_revision}:{media_revision}")
}

static NO_WAVEFORMS: std::sync::OnceLock<std::collections::HashMap<String, std::sync::Arc<CachedAudioWaveform>>> = std::sync::OnceLock::new();
impl KagariStudio {
    pub(crate) fn canvas_state_fingerprint(&self, canvas_id: &str) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        // Viewport-only gestures change the live transform overlay and preview,
        // but leave timeline / graph / panels untouched. Scoping invalidation
        // lets those canvases reuse their cached scenes during the drag.
        let viewport_gesture = self.viewport_drag.is_some()
            || self.viewport_scale_drag.is_some()
            || self.viewport_anchor_drag.is_some()
            || self.viewport_rotation_drag.is_some()
            || self.viewport_pan_drag.is_some()
            || self.mask_vertex_drag.is_some()
            || self.bezier_shape_vertex_drag.is_some()
            || self.corner_pin_drag.is_some()
            || self.puppet_pin_drag.is_some()
            || self.light_gizmo_drag.is_some()
            || self.camera_nav_drag.is_some()
            || self.viewport_pen_current.is_some()
            || self.roto_live_stroke.is_some();
        if viewport_gesture
            && matches!(canvas_id, "kagari.viewport" | "kagari.scopes" | "kagari.vectorscope")
        {
            return None;
        }
        if self.is_playing
            || self.viewport_preview_inflight
            || self.render_refresh_ticks > 0
            || self.viewport_text_editing
            || self.motion_sketch_recording
            || self.viewport_wipe_dragging
            || self.roto_analysis_job.is_some()
            || self.roto_propagation_job.is_some()
            || self.viewport_pen_current.is_some()
            || self.timeline_scrubbing
            || self.timeline_clip_drag.is_some()
            || self.timeline_layer_reorder.is_some()
            || self.timeline_marker_drag.is_some()
            || self.timeline_work_area_drag.is_some()
            || self.timeline_pan_drag.is_some()
            || self.timeline_prop_drag.is_some()
            || self.timeline_marquee.is_some()
            || self.graph_scrubbing
            || self.graph_marquee.is_some()
            || self.graph_pan_drag.is_some()
            || self.graph_key_drag.is_some()
            || self.graph_bezier_drag.is_some()
            || self.node_graph_drag_node.is_some()
            || self.node_graph_pan_drag.is_some()
            || self.node_graph_drag_wire.is_some()
            || self.flowchart_pan_drag.is_some()
            || self.flowchart_wire_drag.is_some()
            || self.color_wheel_drag.is_some()
            || self.audio_console_drag_layer_id.is_some()
        {
            return None;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        canvas_id.hash(&mut h);
        (self.screen as u8).hash(&mut h);
        self.project_generation.hash(&mut h);
        self.preview_revision.hash(&mut h);
        self.current_frame.hash(&mut h);
        self.playback_range.hash(&mut h);
        self.project_fps.hash(&mut h);
        self.selected_layer_id.hash(&mut h);
        self.selected_mask_id.hash(&mut h);
        self.selected_effect_id.hash(&mut h);
        self.selected_tool.hash(&mut h);
        self.zoom.hash(&mut h);
        self.viewport_pan[0].to_bits().hash(&mut h);
        self.viewport_pan[1].to_bits().hash(&mut h);
        self.preview_cache.generation().hash(&mut h);
        self.asset_render_preview_cache.len().hash(&mut h);
        self.waveform_cache.len().hash(&mut h);
        self.waveform_cache_revisions.len().hash(&mut h);
        self.audio_console_scroll.to_bits().hash(&mut h);
        if canvas_id == "kagari.audio_console" { self.audio_console_hover.hash(&mut h); }
        if canvas_id == "kagari.color_wheels" { self.color_wheels_hover.hash(&mut h); }
        if canvas_id == "kagari.accent_swatches" { self.accent_color.hash(&mut h); self.accent_swatches_hover.hash(&mut h); }
        self.node_graph_selected_id.hash(&mut h); self.node_graph_hover.hash(&mut h);
        self.node_graph_pan[0].to_bits().hash(&mut h);
        self.node_graph_pan[1].to_bits().hash(&mut h);
        self.node_graph_zoom.to_bits().hash(&mut h);
        self.flowchart_pan[0].to_bits().hash(&mut h);
        self.flowchart_pan[1].to_bits().hash(&mut h);
        self.flowchart_zoom.to_bits().hash(&mut h); self.flowchart_hover.hash(&mut h);
        (self.timeline_view as u8).hash(&mut h);
        if matches!(canvas_id, "kagari.timeline" | "kagari.graph") {
            self.timeline_zoom.to_bits().hash(&mut h);
            self.timeline_start_frame.to_bits().hash(&mut h); self.key_nav_feedback_fingerprint().hash(&mut h);
            self.timeline_snap_frame.hash(&mut h);
            self.selected_keyframe_frames.hash(&mut h);
            self.graph_speed_mode.hash(&mut h);
            (self.graph_channel as u8).hash(&mut h);
            self.graph_effect_parameter_id.hash(&mut h);
        }
        if canvas_id == "kagari.timeline" {
            self.timeline_vertical_scroll.to_bits().hash(&mut h); self.timeline_scrollbar_hover.hash(&mut h); self.timeline_scrollbar_drag.map(|(a, b)| (a.to_bits(), b.to_bits())).hash(&mut h);
            self.timeline_nle_mode.hash(&mut h);
            self.timeline_prop_filter.hash(&mut h);
            self.selected_layer_marker_frame.hash(&mut h);
            for id in &self.expanded_timeline_layers {
                id.hash(&mut h);
            }
        }
        if matches!(canvas_id, "kagari.asset_grid" | "kagari.asset_preview") {
            self.selected_project_asset_id.hash(&mut h);
            self.asset_grid_scroll.to_bits().hash(&mut h);
            self.asset_folder_id.hash(&mut h);
            self.project_asset_search.hash(&mut h);
            self.project_asset_search_all_folders.hash(&mut h);
            self.project_assets_missing_only.hash(&mut h);
            self.project_assets_sort_by_type.hash(&mut h);
            if canvas_id == "kagari.asset_grid" {
                self.asset_grid_hover.hash(&mut h);
                self.asset_grid_scrollbar_hover.hash(&mut h);
                self.asset_grid_scrollbar_drag.map(|(a, b)| (a.to_bits(), b.to_bits())).hash(&mut h);
            }
        }
        self.viewport_wipe_enabled.hash(&mut h); self.reference_compare_enabled.hash(&mut h); self.reference_delta.to_bits().hash(&mut h); self.reference_frame.as_ref().map(|r| r.frame).hash(&mut h);
        self.flip_show_before.hash(&mut h); self.flip_before.is_some().hash(&mut h); self.flip_delta.to_bits().hash(&mut h);
        self.variation_state.index.hash(&mut h); self.look_index.hash(&mut h);
        self.tour_active.hash(&mut h); self.tour_step.hash(&mut h);
        self.viewport_wipe_split.to_bits().hash(&mut h);
        self.viewport_split_wipe_enabled.hash(&mut h);
        self.viewport_split_wipe_pos.to_bits().hash(&mut h);
        self.timeline_snap_enabled.hash(&mut h);
        self.hide_shy_layers.hash(&mut h);
        self.clean_feed_enabled.hash(&mut h);
        self.grid_visible.hash(&mut h);
        self.safe_area_visible.hash(&mut h);
        self.checkerboard_visible.hash(&mut h); self.grid_spacing.to_bits().hash(&mut h); self.viewport_channel_mode.hash(&mut h); self.viewport_exposure_ev.to_bits().hash(&mut h);
        self.thirds_guide_visible.hash(&mut h);
        self.motion_path_visible.hash(&mut h);
        self.ui_theme.hash(&mut h);
        self.ui_scale.hash(&mut h);
        self.ui_locale.hash(&mut h); self.color_scope_mode.as_str().hash(&mut h); self.show_audio_peaks.hash(&mut h); self.color_scope_hover.hash(&mut h);
        if let Some(pos) = self.viewport_hover_pos {
            pos[0].to_bits().hash(&mut h);
            pos[1].to_bits().hash(&mut h);
        }
        if let Some(pos) = self.timeline_hover_pos {
            pos[0].to_bits().hash(&mut h);
            pos[1].to_bits().hash(&mut h);
        }
        Some(h.finish())
    }

    pub(crate) fn canvas_scene_dirty_inner(&self, canvas_id: &str) -> bool {
        let Some(fp) = self.canvas_state_fingerprint(canvas_id) else {
            return true;
        };
        self.canvas_last_fingerprints.get(canvas_id) != Some(&fp)
    }

    pub(crate) fn draw_canvas_inner(
        &mut self,
        canvas_id: &str,
        scene: &mut Scene,
        bounds: CanvasBounds,
        context: &mut CanvasContext<'_>,
        _viewport: Viewport,
        _tree: &ViewTree,
    ) {
        if let Some(fp) = self.canvas_state_fingerprint(canvas_id) {
            self.canvas_last_fingerprints
                .insert(canvas_id.to_owned(), fp);
        } else {
            self.canvas_last_fingerprints.remove(canvas_id);
        }
        let x = f64::from(bounds.x);
        let y = f64::from(bounds.y);
        let width = f64::from(bounds.width.max(1.0));
        let height = f64::from(bounds.height.max(1.0));
        if self.try_draw_overlay_canvas(canvas_id, scene, context, &bounds, x, y, width, height) {
            return;
        }
        if canvas_id == "kagari.scopes" {
            self.draw_scopes_canvas_with_text(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.vectorscope" {
            self.draw_vectorscope_canvas(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.color_wheels" {
            self.draw_color_wheels_canvas_with_text(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.accent_swatches" {
            self.draw_accent_swatches_canvas(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.audio_console" {
            self.audio_console_bounds = Some((x, y, width, height));
            self.draw_audio_console_canvas(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.graph" {
            self.graph_canvas_width = width;
            self.graph_canvas_height = height;
            let duration = self
                .project_model
                .active_composition()
                .duration_frames
                .max(1);
            let (timeline_start, visible_frames) = self.timeline_window(duration);
            let composition = self.project_model.active_composition();
            let selected = self
                .selected_layer_id
                .as_deref()
                .and_then(|id| composition.layers.iter().find(|layer| layer.id == id));
            let camera = selected.and_then(|layer| camera_for_layer(composition, layer));
            let light = selected.and_then(|layer| light_for_layer(composition, layer));
            let keys = selected
                .map(|layer| {
                    graph_channel_keys(
                        layer,
                        camera,
                        light,
                        self.selected_mask_id.as_deref(),
                        self.selected_effect_id.as_deref(),
                        self.graph_effect_parameter_id.as_deref(),
                        self.graph_channel,
                    )
                })
                .unwrap_or_default();
            if self.graph_speed_mode {
                draw_speed_graph(
                    scene,
                    x,
                    y,
                    width,
                    height,
                    self.current_frame,
                    duration,
                    timeline_start,
                    visible_frames,
                    f64::from(self.project_fps),
                    self.graph_channel,
                    selected,
                    camera,
                    light,
                    self.selected_mask_id.as_deref(),
                    self.selected_effect_id.as_deref(),
                    self.graph_effect_parameter_id.as_deref(),
                    &keys,
                    &self.selected_keyframe_frames,
                    self.selected_layer_id.as_deref(),
                );
            } else {
                draw_value_graph(
                    scene,
                    x,
                    y,
                    width,
                    height,
                    self.current_frame,
                    duration,
                    timeline_start,
                    visible_frames,
                    self.graph_channel,
                    selected,
                    camera,
                    light,
                    self.selected_mask_id.as_deref(),
                    self.selected_effect_id.as_deref(),
                    self.graph_effect_parameter_id.as_deref(),
                    &keys,
                    &self.selected_keyframe_frames,
                    self.selected_layer_id.as_deref(),
                );
            }
            draw_graph_axis_labels(
                scene,
                context,
                &bounds,
                x,
                y,
                height,
                self.graph_speed_mode,
                selected,
                camera,
                light,
                self.selected_mask_id.as_deref(),
                self.selected_effect_id.as_deref(),
                self.graph_effect_parameter_id.as_deref(),
                self.graph_channel,
                &keys,
                f64::from(self.project_fps),
            );
            if let Some((x0, y0, x1, y1)) = self.graph_marquee {
                let (left, right) = (x + x0.min(x1), x + x0.max(x1));
                let (top, bottom) = (y + y0.min(y1), y + y0.max(y1));
                let rect = Rect::new(left, top, right, bottom);
                scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(105, 240, 220, 28), None, &rect);
                scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, Color::from_rgba8(105, 240, 220, 220), None, &rect);
            }
            if let Some([hx, hy]) = self.timeline_hover_pos {
                if !self.clean_feed_enabled && self.timeline_snap_frame.is_none()
                    && (0.0..=width).contains(&hx)
                    && (0.0..=height).contains(&hy)
                {
                    crate::ame_studio_app_canvas_overlays::draw_graph_hover_crosshair(
                        scene, context, &bounds, x, y, width, height, hx + x, hy + y,
                        timeline_start, visible_frames, self.project_fps.max(1), &keys, !self.graph_speed_mode,
                    );
                }
            }
            if let Some(snap_frame) = self.timeline_snap_frame {
                let guide_x = x
                    + 14.0
                    + (f64::from(snap_frame) - timeline_start) / visible_frames.max(1.0)
                        * (width - 28.0).max(1.0);
                if guide_x >= x + 14.0 && guide_x <= x + width - 14.0 {
                    let line = Line::new((guide_x, y + 12.0), (guide_x, y + height - 12.0));
                    scene.stroke(&Stroke::new(3.5), Affine::IDENTITY, Color::from_rgba8(100, 238, 208, 48), None, &line);
                    scene.stroke(&Stroke::new(1.5), Affine::IDENTITY, Color::from_rgb8(100, 238, 208), None, &line);
                }
            }
            return;
        }
        if canvas_id == "kagari.node_graph" {
            self.node_graph_bounds = Some((x, y, width, height));
            self.draw_node_graph_canvas(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.flowchart" {
            let composition = self.project_model.active_composition();
            let drag_wire = self
                .flowchart_wire_drag
                .as_ref()
                .map(|d| FlowchartDragWireView {
                    start: (d.start_pos.0 + x, d.start_pos.1 + y),
                    current: (d.current_pos.0 + x, d.current_pos.1 + y),
                    is_matte: d.kind == FlowchartWireKind::Matte,
                });
            draw_flowchart_with_view(
                scene,
                x,
                y,
                width,
                height,
                composition,
                self.selected_layer_id.as_deref(),
                drag_wire,
                self.flowchart_pan,
                self.flowchart_zoom,
            );
            self.draw_flowchart_feedback(scene, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.vu_meter" {
            let bg = Rect::new(x, y, x + width, y + height);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(12, 14, 18),
                None,
                &bg,
            );
            let (peak_l, peak_r) = self.audio_playback.live_peaks();
            let bar_x = x + 4.0;
            let bar_w = (width - 8.0).max(4.0);
            let bar_h = 3.5;
            let gap = 3.0;
            let total_h = bar_h * 2.0 + gap;
            let start_y = y + (height - total_h) * 0.5;
            for (ch_idx, level) in [peak_l, peak_r].into_iter().enumerate() {
                let by = start_y + ch_idx as f64 * (bar_h + gap);
                let track = RoundedRect::new(bar_x, by, bar_x + bar_w, by + bar_h, 1.75);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(28, 33, 42),
                    None,
                    &track,
                );
                let db = if level > 1e-5 {
                    20.0 * level.log10()
                } else {
                    -60.0
                };
                let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0) as f64;
                if norm > 0.01 {
                    let fill_w = (bar_w * norm).max(2.0);
                    let color = if db >= -1.0 {
                        Color::from_rgb8(239, 92, 92)
                    } else if db >= -6.0 {
                        Color::from_rgb8(240, 176, 86)
                    } else {
                        Color::from_rgb8(64, 200, 152)
                    };
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        color,
                        None,
                        &RoundedRect::new(bar_x, by, bar_x + fill_w, by + bar_h, 1.75),
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::from_rgba8(255, 255, 255, 140),
                        None,
                        &Rect::new(
                            (bar_x + fill_w - 2.0).max(bar_x),
                            by,
                            bar_x + fill_w,
                            by + bar_h,
                        ),
                    );
                }
            }
            return;
        }
        if canvas_id == "kagari.asset_grid" {
            self.draw_asset_grid_canvas(scene, context, &bounds, x, y, width, height);
            return;
        }
        if canvas_id == "kagari.timeline" {
            self.timeline_width = width;
            self.timeline_canvas_height = height;
            let layers = self.timeline_layers();
            let composition = self.project_model.active_composition();
            let (timeline_start, visible_frames) =
                self.timeline_window(composition.duration_frames);
            if self.timeline_nle_mode {
                let lanes = pack_layers_into_nle_tracks(&layers);
                let max_nle_scroll = ((lanes.len() as f64) * nle_track_row_height()
                    - (height - 22.0).max(0.0))
                .max(0.0);
                self.timeline_vertical_scroll =
                    self.timeline_vertical_scroll.clamp(0.0, max_nle_scroll);
                draw_nle_tracks_canvas(
                    scene,
                    context,
                    &bounds,
                    x,
                    y,
                    width,
                    height,
                    self.current_frame,
                    composition.duration_frames,
                    timeline_start,
                    visible_frames,
                    self.timeline_vertical_scroll,
                    &layers,
                    self.selected_layer_id.as_deref(),
                    composition.fps.max(1),
                    self.current_frame_on_selected_layer_key(),
                    self.playback_range,
                    &self.cached_preview_frames_for_current_rev(),
                );
                self.draw_timeline_hover_feedback(scene, context, &bounds, x, y, width, height, timeline_start, visible_frames, &[], &layers, self.timeline_vertical_scroll, composition.duration_frames);
                self.draw_timeline_comp_markers(scene, context, &bounds, x, y, width, height, timeline_start, visible_frames);
                draw_nle_clip_hover(
                    scene, context, &bounds, x, y, width, height,
                    timeline_start, visible_frames, self.timeline_vertical_scroll,
                    &layers, self.timeline_hover_pos, self.clean_feed_enabled,
                );
                draw_timeline_scrollbar(scene, x, y, width, height, max_nle_scroll, self.timeline_vertical_scroll, self.timeline_scrollbar_hover, self.timeline_scrollbar_drag.is_some()); return;
            }
            let display_rows = build_timeline_display_rows_filtered(
                &layers,
                &self.expanded_timeline_layers,
                self.timeline_prop_filter,
            );
            let max_scroll = self.timeline_max_vertical_scroll(height);
            self.timeline_vertical_scroll = self.timeline_vertical_scroll.clamp(0.0, max_scroll);
            let first_visible_row = (self.timeline_vertical_scroll / 28.0).floor() as usize;
            let last_visible_row =
                ((self.timeline_vertical_scroll + (height - 22.0).max(0.0)) / 28.0).ceil() as usize;
            let visible_end = last_visible_row
                .min(layers.len())
                .max(first_visible_row.min(layers.len()));
            let waveform_state_changed = self.update_audio_waveforms(
                layers
                    .get(first_visible_row.min(layers.len())..visible_end)
                    .unwrap_or_default(),
            );
            if waveform_state_changed {
                self.sync_bindings_logged();
            }
            let composition = self.project_model.active_composition();
            let fps = composition.fps.max(1);
            let (timeline_start, visible_frames) =
                self.timeline_window(composition.duration_frames);
            let bar_label_key = bar_label_key(
                x, y, width, height, composition.duration_frames, timeline_start, visible_frames,
                self.timeline_vertical_scroll,
                bounds.scale_factor,
                self.selected_layer_id.as_deref(),
                self.timeline_prop_filter,
                &self.expanded_timeline_layers,
                &layers,
            );
            static BAR_LABELS: std::sync::OnceLock<
                std::sync::Mutex<std::collections::HashMap<BarLabelKey, Scene>>,
            > = std::sync::OnceLock::new();
            let mut label_cache = BAR_LABELS
                .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::with_capacity(4)))
                .lock()
                .unwrap();
            let label_hit = label_cache.contains_key(&bar_label_key);
            let mut label_scratch = if label_hit { None } else { Some(Scene::new()) };
            draw_timeline_with_expanded(
                scene,
                if label_hit {
                    None
                } else {
                    Some((context, &bounds, label_scratch.as_mut().unwrap()))
                },
                x,
                y,
                width,
                height,
                self.current_frame,
                self.playback_range,
                composition.duration_frames,
                timeline_start,
                visible_frames,
                self.timeline_vertical_scroll,
                &layers,
                self.selected_layer_id.as_deref(),
                self.selected_layer_marker_frame,
                if self.show_audio_peaks { &self.waveform_cache } else { NO_WAVEFORMS.get_or_init(std::collections::HashMap::new) },
                fps,
                self.audio_playback.live_peaks(),
                &self.expanded_timeline_layers,
                self.timeline_prop_filter,
                &self.selected_keyframe_frames,
            );
            if let Some(scratch) = label_scratch.take() {
                scene.append(&scratch, None);
                if label_cache.len() >= 4 {
                    label_cache.clear();
                }
                label_cache.insert(bar_label_key, scratch);
            } else if let Some(cached) = label_cache.get(&bar_label_key) {
                scene.append(cached, None);
            }
            let cached_frames = self.cached_preview_frames_for_current_rev();
            draw_timeline_ram_cache_bar(
                scene,
                x,
                y,
                width,
                composition.duration_frames,
                timeline_start,
                visible_frames,
                &cached_frames,
            );
            draw_cached_timeline_ruler(
                scene,
                context,
                &bounds,
                x,
                y,
                width,
                composition.duration_frames,
                timeline_start,
                visible_frames,
                fps,
                self.playback_range,
                self.current_frame,
            );
            draw_cached_playhead_timecode_badge(
                scene,
                context,
                &bounds,
                x,
                y,
                width,
                self.current_frame,
                composition.duration_frames,
                timeline_start,
                visible_frames,
                fps,
                self.current_frame_on_selected_layer_key(),
            );
            self.draw_timeline_key_journey_overlay(scene, context, &bounds, x, y, width, height, timeline_start, visible_frames);
            if self.timeline_clip_drag.is_some() {
                if let Some(layer) = self.selected_layer_id.as_deref().and_then(|id| layers.iter().find(|l| l.id == id)) {
                    draw_timeline_clip_drag_hud(scene, context, &bounds, x, y, layer.in_frame, layer.out_frame, fps);
                }
            }
            if self.timeline_work_area_drag.is_some() {
                if let Some((ws, we)) = self.playback_range {
                    draw_timeline_work_area_drag_hud(scene, context, &bounds, x, y, ws, we, fps);
                }
            }
            if let Some((mx0, my0, mx1, my1)) = self.timeline_marquee {
                let (lx0, ly0) = (mx0.min(mx1).clamp(0.0, width), my0.min(my1).clamp(0.0, height));
                let (lx1, ly1) = (mx0.max(mx1).clamp(0.0, width), my0.max(my1).clamp(0.0, height));
                let rect = Rect::new(x + lx0, y + ly0, x + lx1, y + ly1);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(96, 224, 255, 36),
                    None,
                    &rect,
                );
                scene.stroke(
                    &Stroke::new(1.2),
                    Affine::IDENTITY,
                    Color::from_rgba8(96, 224, 255, 220),
                    None,
                    &rect,
                );
                let (n_layers, n_keys) = timeline_marquee_hits(&display_rows, &layers, self.timeline_width, timeline_start, visible_frames, self.timeline_vertical_scroll, composition, mx0, my0, mx1, my1);
                draw_timeline_marquee_hud(scene, context, &bounds, x, y, width, height, lx0, ly0, n_layers, n_keys);
            }
            self.draw_timeline_layer_reorder_indicator(scene, x, y, width, height, &display_rows, &layers);
            for drow in &display_rows {
                match drow {
                    TimelineDisplayRow::Property {
                        prop,
                        y_top,
                        height: prop_h,
                        ..
                    } => {
                        let row_y = y + 22.0 + y_top - self.timeline_vertical_scroll;
                        if row_y + prop_h >= y + 22.0 && row_y <= y + height {
                            let label = match prop {
                                TimelinePropKind::Position => "Position",
                                TimelinePropKind::Anchor => "Anchor",
                                TimelinePropKind::Scale => "Scale",
                                TimelinePropKind::Rotation => "Rotation",
                                TimelinePropKind::Opacity => "Opacity",
                            };
                            context.draw_text(
                                scene,
                                &bounds,
                                label,
                                x + 20.0,
                                row_y + 3.0,
                                11.0,
                                Color::from_rgb8(178, 192, 212),
                                None,
                            );
                        }
                    }
                    TimelineDisplayRow::Layer {
                        layer_idx,
                        y_top,
                        height: row_h,
                    } => {
                        let layer = &layers[*layer_idx];
                        let camera_id =
                            layer.scene_object.as_ref().and_then(
                                |scene_object| match scene_object {
                                    kagari_vfx::core::timeline::SceneObjectRef::Camera { id } => {
                                        Some(id.as_str())
                                    }
                                    _ => None,
                                },
                            );
                        let Some(camera) = camera_id.and_then(|id| {
                            composition.cameras.iter().find(|camera| camera.id == id)
                        }) else {
                            continue;
                        };
                        for keyframe in camera_keyframe_frames(camera) {
                            let marker_x = x + width * (f64::from(keyframe) - timeline_start)
                                / visible_frames.max(1.0);
                            if marker_x < x || marker_x > x + width {
                                continue;
                            }
                            let center_y =
                                y + 22.0 + y_top + row_h * 0.5 - self.timeline_vertical_scroll;
                            let mut diamond = BezPath::new();
                            diamond.move_to((marker_x, center_y - 4.0));
                            diamond.line_to((marker_x + 4.0, center_y));
                            diamond.line_to((marker_x, center_y + 4.0));
                            diamond.line_to((marker_x - 4.0, center_y));
                            diamond.close_path();
                            scene.fill(
                                Fill::NonZero,
                                Affine::IDENTITY,
                                Color::from_rgb8(255, 218, 174),
                                None,
                                &diamond,
                            );
                        }
                    }
                }
            }
            if let Some(snap_frame) = self.timeline_snap_frame {
                let guide_x =
                    x + width * (f64::from(snap_frame) - timeline_start) / visible_frames.max(1.0);
                if guide_x >= x && guide_x <= x + width {
                    let line = Line::new((guide_x, y), (guide_x, y + height));
                    scene.stroke(&Stroke::new(3.5), Affine::IDENTITY, Color::from_rgba8(100, 238, 208, 48), None, &line);
                    scene.stroke(&Stroke::new(1.5), Affine::IDENTITY, Color::from_rgb8(100, 238, 208), None, &line);
                }
            }
            self.draw_timeline_hover_feedback(scene, context, &bounds, x, y, width, height, timeline_start, visible_frames, &display_rows, &layers, self.timeline_vertical_scroll, composition.duration_frames);
            self.draw_timeline_comp_markers(scene, context, &bounds, x, y, width, height, timeline_start, visible_frames);
            draw_timeline_scrollbar(scene, x, y, width, height, max_scroll, self.timeline_vertical_scroll, self.timeline_scrollbar_hover, self.timeline_scrollbar_drag.is_some()); return;
        }
        if canvas_id == "kagari.asset_preview" {
            self.draw_asset_preview_canvas(scene, &bounds, context, x, y, width, height);
            return;
        }
        if canvas_id != "kagari.viewport" {
            return;
        }
        let preview_limit = self.viewport_preview_limit();
        let composition = self.project_model.active_composition();
        let source_width = f64::from(composition.width.max(1));
        let source_height = f64::from(composition.height.max(1));
        let pixel_aspect = f64::from(composition.pixel_aspect).clamp(0.1, 10.0);
        let proxy_scale = f64::from(kagari_vfx::core::proxy::composition_preview_scale(
            composition,
        ));
        let render_scale = (preview_limit / (source_width * pixel_aspect))
            .min(preview_limit / source_height)
            .min(1.0)
            * proxy_scale;
        let render_width = source_width * render_scale;
        let render_height = source_height * render_scale;
        let display_width = render_width * pixel_aspect;
        let zoom_factor = self
            .zoom
            .trim()
            .trim_end_matches('%')
            .parse::<f64>()
            .unwrap_or(100.0)
            .clamp(10.0, 800.0)
            / 100.0;
        let fit = (width - 32.0)
            .max(1.0)
            .min((height - 32.0).max(1.0) * display_width / render_height)
            / display_width
            * zoom_factor;
        let draw_width = display_width * fit;
        let draw_height = render_height * fit;
        self.viewport_mapping = Some((
            (width - draw_width) * 0.5 + self.viewport_pan[0],
            (height - draw_height) * 0.5 + self.viewport_pan[1],
            render_scale * fit * pixel_aspect,
            render_scale * fit,
        ));
        self.draw_viewport(scene, x, y, width, height);
        if !self.clean_feed_enabled {
            crate::ame_studio_app_canvas_overlays::draw_viewport_hover_layer_outline(self, scene, context, &bounds, x, y, width, height);
            crate::ame_studio_viewport_hud::draw_viewport_cursor_readout(scene, context, &bounds, x, y, width, height, self.viewport_hover_pos, self.viewport_mapping, self.project_model.active_composition().width, self.project_model.active_composition().height);
            self.draw_viewport_inline_text_overlay(scene, context, bounds);
            if self.viewport_drag.is_some() || self.viewport_scale_drag.is_some()
                || self.viewport_rotation_drag.is_some() || self.viewport_anchor_drag.is_some() {
                self.draw_viewport_drag_hud(scene, context, &bounds, x, y, width, height);
            } else {
                let comp = self.project_model.active_composition();
                crate::ame_studio_viewport_hud::draw_viewport_monitor_hud(
                    scene,
                    context,
                    &bounds,
                    x,
                    y,
                    width,
                    height,
                    self.current_frame,
                    comp.fps,
                    comp.width,
                    comp.height,
                    &self.zoom,
                );
            }
            self.draw_viewport_handle_hover(scene, context, &bounds, x, y, width, height);
            crate::ame_studio_timeline_solo_visuals::draw_viewport_solo_banner(scene, context, &bounds, x, y, width, &self.project_model.active_composition().layers, crate::ame_studio_rust_i18n::active_locale_is_en()); crate::ame_studio_timeline_solo_visuals::draw_viewport_fx_bypass_banner(scene, context, &bounds, x, y, width, &self.project_model.active_composition().layers, self.selected_layer_id.as_deref(), crate::ame_studio_rust_i18n::active_locale_is_en()); if self.auto_keyframe_enabled && !self.clean_feed_enabled { crate::ame_studio_timeline_solo_visuals::draw_viewport_auto_key_badge(scene, context, &bounds, x, y, width, height, crate::ame_studio_rust_i18n::active_locale_is_en()); } if self.flip_show_before && self.flip_before.is_some() && !self.clean_feed_enabled { let flip_label = self.flip_before.as_ref().map(|f| f.label.clone()).unwrap_or_default(); crate::ame_studio_timeline_solo_visuals::draw_viewport_flip_badge(scene, context, &bounds, x, y, width, height, &flip_label, self.flip_delta, 10.0, crate::ame_studio_rust_i18n::active_locale_is_en()); } if self.variation_state.index > 0 && !self.clean_feed_enabled { crate::ame_studio_timeline_solo_visuals::draw_viewport_variation_badge(scene, context, &bounds, x, y, width, height, self.variation_state.index, crate::ame_studio_rust_i18n::active_locale_is_en()); } if self.look_index > 0 && !self.clean_feed_enabled { let (look_ja, look_en) = crate::ame_studio_look_feel::look_name(self.look_index); crate::ame_studio_timeline_solo_visuals::draw_viewport_look_badge(scene, context, &bounds, x, y, width, height, self.look_index, look_ja, look_en, if self.variation_state.index > 0 { 58.0 } else { 34.0 }, crate::ame_studio_rust_i18n::active_locale_is_en()); } if self.reference_compare_enabled && self.reference_frame.is_some() && !self.clean_feed_enabled { crate::ame_studio_timeline_solo_visuals::draw_viewport_reference_badge(scene, context, &bounds, x, y, width, height, self.reference_frame.as_ref().map(|r| r.frame).unwrap_or(0), self.reference_delta, 34.0 + if self.variation_state.index > 0 { 24.0 } else { 0.0 } + if self.look_index > 0 { 24.0 } else { 0.0 }, crate::ame_studio_rust_i18n::active_locale_is_en()); }
            crate::ame_studio_viewport_wipe_labels::draw_viewport_wipe_labels(scene, context, &bounds, x, y, width, self.viewport_mapping, self.project_model.active_composition().width, self.project_model.active_composition().height, self.viewport_wipe_enabled, if self.reference_compare_enabled { self.reference_frame.as_ref().map(|r| (r.frame, self.current_frame, self.reference_delta)) } else { None }, self.viewport_wipe_split, self.viewport_split_wipe_enabled, self.viewport_split_wipe_pos, self.node_graph_viewer_1, self.node_graph_viewer_2, crate::ame_studio_rust_i18n::active_locale_is_en());
            if !self.clean_feed_enabled { self.draw_creative_console(scene, context, &bounds, x, y, width, height); } else { self.creative_console_area = None; }
            self.draw_tour_banner(scene, context, &bounds, x, y, width, height);
        }
    }
}

#[path = "app_canvas_draw_preview.rs"]
mod app_canvas_draw_preview;
