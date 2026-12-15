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

impl KagariStudio {
    pub(crate) fn canvas_state_fingerprint(&self, canvas_id: &str) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        if self.is_playing
            || self.viewport_preview_inflight
            || self.render_refresh_ticks > 0
            || self.viewport_text_editing
            || self.motion_sketch_recording
            || self.viewport_wipe_dragging
            || self.viewport_drag.is_some()
            || self.viewport_scale_drag.is_some()
            || self.viewport_rotation_drag.is_some()
            || self.viewport_pan_drag.is_some()
            || self.mask_vertex_drag.is_some()
            || self.bezier_shape_vertex_drag.is_some()
            || self.corner_pin_drag.is_some()
            || self.puppet_pin_drag.is_some()
            || self.light_gizmo_drag.is_some()
            || self.camera_nav_drag.is_some()
            || self.roto_live_stroke.is_some()
            || self.roto_analysis_job.is_some()
            || self.roto_propagation_job.is_some()
            || self.viewport_pen_current.is_some()
            || self.timeline_scrubbing
            || self.timeline_clip_drag.is_some()
            || self.timeline_work_area_drag.is_some()
            || self.timeline_pan_drag.is_some()
            || self.timeline_prop_drag.is_some()
            || self.timeline_marquee.is_some()
            || self.graph_scrubbing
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
        self.node_graph_selected_id.hash(&mut h);
        self.node_graph_pan[0].to_bits().hash(&mut h);
        self.node_graph_pan[1].to_bits().hash(&mut h);
        self.node_graph_zoom.to_bits().hash(&mut h);
        self.flowchart_pan[0].to_bits().hash(&mut h);
        self.flowchart_pan[1].to_bits().hash(&mut h);
        self.flowchart_zoom.to_bits().hash(&mut h);
        (self.timeline_view as u8).hash(&mut h);
        if matches!(canvas_id, "kagari.timeline" | "kagari.graph") {
            self.timeline_zoom.to_bits().hash(&mut h);
            self.timeline_start_frame.to_bits().hash(&mut h);
            self.timeline_snap_frame.hash(&mut h);
            self.selected_keyframe_frames.hash(&mut h);
            self.graph_speed_mode.hash(&mut h);
            (self.graph_channel as u8).hash(&mut h);
            self.graph_effect_parameter_id.hash(&mut h);
        }
        if canvas_id == "kagari.timeline" {
            self.timeline_vertical_scroll.to_bits().hash(&mut h);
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
        }
        self.viewport_wipe_enabled.hash(&mut h);
        self.viewport_wipe_split.to_bits().hash(&mut h);
        self.viewport_split_wipe_enabled.hash(&mut h);
        self.viewport_split_wipe_pos.to_bits().hash(&mut h);
        self.timeline_snap_enabled.hash(&mut h);
        self.hide_shy_layers.hash(&mut h);
        self.ui_theme.hash(&mut h);
        self.ui_scale.hash(&mut h);
        self.ui_locale.hash(&mut h);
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
            if let Some([hx, hy]) = self.timeline_hover_pos {
                if self.timeline_snap_frame.is_none()
                    && (x..=x + width).contains(&hx)
                    && (y..=y + height).contains(&hy)
                {
                    draw_graph_hover_crosshair(
                        scene,
                        context,
                        &bounds,
                        x,
                        y,
                        width,
                        height,
                        hx,
                        hy,
                        timeline_start,
                        visible_frames,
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
                    scene.stroke(
                        &Stroke::new(3.5),
                        Affine::IDENTITY,
                        Color::from_rgba8(100, 238, 208, 48),
                        None,
                        &line,
                    );
                    scene.stroke(
                        &Stroke::new(1.5),
                        Affine::IDENTITY,
                        Color::from_rgb8(100, 238, 208),
                        None,
                        &line,
                    );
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
                    start: d.start_pos,
                    current: d.current_pos,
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
            let segments = 12usize;
            let seg_w = ((width - 6.0) / segments as f64).max(2.0);
            let ch_h = ((height - 5.0) * 0.5).max(3.0);
            for (ch_idx, level) in [peak_l, peak_r].into_iter().enumerate() {
                let norm = level.clamp(0.0, 1.0);
                let active_segs = (norm * segments as f32).round() as usize;
                let cy = y + 2.0 + ch_idx as f64 * (ch_h + 1.5);
                for s in 0..segments {
                    let sx = x + 3.0 + s as f64 * seg_w;
                    let color = if s < active_segs {
                        if s >= 10 {
                            Color::from_rgb8(239, 68, 68)
                        } else if s >= 7 {
                            Color::from_rgb8(245, 158, 11)
                        } else {
                            Color::from_rgb8(34, 197, 94)
                        }
                    } else {
                        Color::from_rgb8(28, 32, 40)
                    };
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        color,
                        None,
                        &Rect::new(sx, cy, (sx + seg_w - 1.5).max(sx + 1.0), cy + ch_h),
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
                );
                return;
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
            draw_timeline_with_expanded(
                scene,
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
                &self.waveform_cache,
                fps,
                self.audio_playback.live_peaks(),
                &self.expanded_timeline_layers,
                self.timeline_prop_filter,
                &self.selected_keyframe_frames,
            );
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
            draw_timeline_ruler_labels(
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
            );
            draw_playback_range_labels(
                scene,
                context,
                &bounds,
                x,
                y,
                width,
                self.playback_range,
                timeline_start,
                visible_frames,
                fps,
            );
            draw_playhead_timecode_badge(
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
            );
            if self.timeline_clip_drag.is_some() {
                if let Some(layer) = self
                    .selected_layer_id
                    .as_deref()
                    .and_then(|id| layers.iter().find(|l| l.id == id))
                {
                    draw_timeline_clip_drag_hud(
                        scene,
                        context,
                        &bounds,
                        x,
                        y,
                        layer.in_frame,
                        layer.out_frame,
                        fps,
                    );
                }
            }
            if let Some((mx0, my0, mx1, my1)) = self.timeline_marquee {
                let rect = Rect::new(
                    mx0.min(mx1).max(x),
                    my0.min(my1).max(y),
                    mx0.max(mx1).min(x + width),
                    my0.max(my1).min(y + height),
                );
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
            }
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
            if let Some([hx, hy]) = self.timeline_hover_pos {
                if self.timeline_snap_frame.is_none()
                    && (x..=x + width).contains(&hx)
                    && (y..=y + height).contains(&hy)
                {
                    draw_graph_hover_crosshair(
                        scene,
                        context,
                        &bounds,
                        x,
                        y,
                        width,
                        height,
                        hx,
                        hy,
                        timeline_start,
                        visible_frames,
                    );
                }
            }
            if let Some(snap_frame) = self.timeline_snap_frame {
                let guide_x =
                    x + width * (f64::from(snap_frame) - timeline_start) / visible_frames.max(1.0);
                if guide_x >= x && guide_x <= x + width {
                    let line = Line::new((guide_x, y), (guide_x, y + height));
                    scene.stroke(
                        &Stroke::new(3.5),
                        Affine::IDENTITY,
                        Color::from_rgba8(100, 238, 208, 48),
                        None,
                        &line,
                    );
                    scene.stroke(
                        &Stroke::new(1.5),
                        Affine::IDENTITY,
                        Color::from_rgb8(100, 238, 208),
                        None,
                        &line,
                    );
                }
            }
            return;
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
        self.draw_viewport_inline_text_overlay(scene, context, bounds);
        if self.viewport_drag.is_some()
            || self.viewport_scale_drag.is_some()
            || self.viewport_rotation_drag.is_some()
        {
            if let Some(layer_id) = self.selected_layer_id.as_deref() {
                if let Some(layer) = self
                    .project_model
                    .active_composition()
                    .layers
                    .iter()
                    .find(|l| l.id == layer_id)
                {
                    let hud_label = if self.viewport_rotation_drag.is_some() {
                        format!(
                            "R: {:.1}°",
                            layer.transform.rotation.evaluate(self.current_frame)
                        )
                    } else if self.viewport_scale_drag.is_some() {
                        let s = layer.transform.scale.evaluate(self.current_frame);
                        format!("S: {:.0}% × {:.0}%", s[0] * 100.0, s[1] * 100.0)
                    } else {
                        let p = layer.transform.position.evaluate(self.current_frame);
                        format!("X: {:.0}   Y: {:.0}", p[0], p[1])
                    };
                    let hud_w = (hud_label.len() as f64 * 7.2 + 18.0).max(92.0);
                    let hud_rect =
                        RoundedRect::new(x + 12.0, y + 12.0, x + 12.0 + hud_w, y + 34.0, 5.0);
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::from_rgba8(14, 17, 22, 225),
                        None,
                        &hud_rect,
                    );
                    scene.stroke(
                        &Stroke::new(1.0),
                        Affine::IDENTITY,
                        Color::from_rgba8(80, 160, 255, 185),
                        None,
                        &hud_rect,
                    );
                    context.draw_text(
                        scene,
                        &bounds,
                        &hud_label,
                        x + 21.0,
                        y + 16.0,
                        12.0,
                        Color::from_rgb8(236, 242, 250),
                        None,
                    );
                }
            }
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
    }
}

#[path = "app_canvas_draw_preview.rs"]
mod app_canvas_draw_preview;
