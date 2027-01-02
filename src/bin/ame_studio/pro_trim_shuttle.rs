//! Pro NLE timeline editing: J/K/L shuttle playback, Q/W ripple trim,
//! ripple delete, I/O 3-point insert & overwrite editing.

use super::*;

impl KagariStudio {
    pub(crate) fn shuttle_j(&mut self) {
        self.shuttle_speed = match self.shuttle_speed {
            s if s >= 0.0 => -1.0,
            s if s > -8.0 => (s * 2.0).max(-8.0),
            _ => -8.0,
        };
        self.is_playing = true;
    }

    pub(crate) fn shuttle_k(&mut self) {
        self.shuttle_speed = 0.0;
        self.stop_playback();
    }

    pub(crate) fn shuttle_l(&mut self) {
        self.shuttle_speed = match self.shuttle_speed {
            s if s <= 0.0 => 1.0,
            s if s < 8.0 => (s * 2.0).min(8.0),
            _ => 8.0,
        };
        self.is_playing = true;
    }

    /// Q: Ripple trim start (`in_frame`) of the selected layer to `current_frame`
    /// and shift downstream layers earlier by the trimmed amount.
    pub(crate) fn ripple_trim_start_to_playhead(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            self.coach_text("リップルトリムするレイヤーを選択してください");
            return false;
        };
        let playhead = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter().find(|l| l.id == selected_id) else {
            self.coach_text("リップルトリムするレイヤーを選択してください");
            return false;
        };
        if layer.locked || playhead <= layer.in_frame || playhead > layer.out_frame {
            self.coach_text("ロック解除済みレイヤーの範囲内に再生位置を置いてください (Q)");
            return false;
        }
        let trim_delta = playhead - layer.in_frame;
        let old_in = layer.in_frame;
        for l in &mut comp.layers {
            if l.id == selected_id {
                l.in_frame = old_in;
                l.out_frame = l.out_frame.saturating_sub(trim_delta);
            } else if l.in_frame >= old_in {
                l.in_frame = l.in_frame.saturating_sub(trim_delta);
                l.out_frame = l.out_frame.saturating_sub(trim_delta);
            }
        }
        self.current_frame = old_in;
        self.current_time = format_timecode(self.current_frame, self.project_fps);
        self.mark_project_changed();
        self.name_last_history_action("リップルトリム");
        let frame = playhead.to_string();
        let delta = trim_delta.to_string();
        self.coach_action(
            "リップルトリム開始: {frame}f ({delta}f 短縮)",
            &[&frame, &delta],
        );
        true
    }

    /// W: Ripple trim end (`out_frame`) of the selected layer to `current_frame`
    /// and shift downstream layers earlier by the trimmed amount.
    pub(crate) fn ripple_trim_end_to_playhead(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            self.coach_text("リップルトリムするレイヤーを選択してください");
            return false;
        };
        let playhead = self.current_frame;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter().find(|l| l.id == selected_id) else {
            self.coach_text("リップルトリムするレイヤーを選択してください");
            return false;
        };
        if layer.locked || playhead < layer.in_frame || playhead >= layer.out_frame {
            self.coach_text("ロック解除済みレイヤーの範囲内に再生位置を置いてください (W)");
            return false;
        }
        let trim_delta = layer.out_frame - playhead;
        let old_out = layer.out_frame;
        for l in &mut comp.layers {
            if l.id == selected_id {
                l.out_frame = playhead;
            } else if l.in_frame > old_out {
                l.in_frame = l.in_frame.saturating_sub(trim_delta);
                l.out_frame = l.out_frame.saturating_sub(trim_delta);
            }
        }
        self.mark_project_changed();
        self.name_last_history_action("リップルトリム");
        let frame = playhead.to_string();
        let delta = trim_delta.to_string();
        self.coach_action(
            "リップルトリム終了: {frame}f ({delta}f 短縮)",
            &[&frame, &delta],
        );
        true
    }

    /// Ripple delete: removes selected layer and closes its gap by shifting downstream layers left.
    pub(crate) fn ripple_delete_selected_layer(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            self.coach_text("リップル削除するレイヤーを選択してください");
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let name = comp
            .layers
            .iter()
            .find(|l| l.id == selected_id)
            .map(|l| l.name.clone());
        let Some(next_id) = kagari_vfx::core::nle_edit::ripple_delete_layer(comp, &selected_id)
        else {
            self.coach_text("リップル削除できるレイヤーを選択してください");
            return false;
        };
        self.select_layer_for_editing(if next_id.is_empty() {
            None
        } else {
            Some(next_id)
        });
        self.mark_project_changed();
        self.name_last_history_action("リップル削除");
        if let Some(name) = name {
            self.coach_action("リップル削除しました: {layer_name}", &[&name]);
        } else {
            self.coach_text("リップル削除しました");
        }
        true
    }

    pub(crate) fn mark_timeline_in_point(&mut self) {
        let start = self.current_frame;
        let end = self
            .playback_range
            .map(|(_, e)| e.max(start))
            .unwrap_or_else(|| {
                self.project_model
                    .active_composition()
                    .duration_frames
                    .saturating_sub(1)
                    .max(start)
            });
        self.playback_range = Some((start, end));
        self.report_work_area();
    }

    pub(crate) fn mark_timeline_out_point(&mut self) {
        let end = self.current_frame;
        let start = self.playback_range.map(|(s, _)| s.min(end)).unwrap_or(0);
        self.playback_range = Some((start, end));
        self.report_work_area();
    }

    pub(crate) fn copy_selected_layer_attributes(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.as_deref() else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("属性をコピーするレイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        };
        let Some(layer) = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == selected_id)
        else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("属性をコピーするレイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        };
        let name = layer.name.clone();
        self.layer_attribute_clipboard = Some(
            kagari_vfx::core::pro_color_attrs::copy_layer_attributes(layer),
        );
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "レイヤー属性をコピーしました: {layer_name}",
            &[&name],
        );
        self.sync_bindings_logged();
        true
    }

    pub(crate) fn paste_selected_layer_attributes(&mut self) -> bool {
        let Some(snapshot) = self.layer_attribute_clipboard.clone() else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("貼り付ける属性がありません (C でコピー)");
            self.sync_bindings_logged();
            return false;
        };
        let Some(selected_id) = self.selected_layer_id.clone() else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("貼り付け先レイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(target) = comp.layers.iter_mut().find(|l| l.id == selected_id) else {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("貼り付け先レイヤーを選択してください");
            self.sync_bindings_logged();
            return false;
        };
        if target.locked {
            let name = target.name.clone();
            self.asset_status = crate::ame_studio_rust_i18n::trf(
                "貼り付け先レイヤーがロック中です: {layer_name}",
                &[&name],
            );
            self.sync_bindings_logged();
            return false;
        }
        kagari_vfx::core::pro_color_attrs::paste_layer_attributes(
            target,
            &snapshot,
            kagari_vfx::core::pro_color_attrs::PasteAttributeMask::default(),
        );
        let name = target.name.clone();
        self.mark_project_changed();
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "レイヤー属性を貼り付けました: {layer_name}",
            &[&name],
        );
        self.sync_bindings_logged();
        true
    }

    /// Apply a 15-frame opacity cross-dissolve between the selected layer and an adjacent/overlapping next clip,
    /// or fade out the selected layer's tail if no adjacent next clip exists.
    pub(crate) fn apply_cross_dissolve_15f(&mut self) -> bool {
        let Some(selected_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(sel_idx) = comp.layers.iter().position(|l| l.id == selected_id) else {
            return false;
        };
        if comp.layers[sel_idx].locked {
            return false;
        }
        let sel_in = comp.layers[sel_idx].in_frame;
        let sel_out = comp.layers[sel_idx].out_frame;
        let fade_len = 15u32.min(sel_out.saturating_sub(sel_in).max(1));
        let next_idx = comp
            .layers
            .iter()
            .enumerate()
            .filter(|(idx, l)| {
                *idx != sel_idx
                    && !l.locked
                    && l.in_frame >= sel_out.saturating_sub(fade_len + 5)
                    && l.in_frame <= sel_out.saturating_add(20)
            })
            .min_by_key(|(_, l)| l.in_frame.abs_diff(sel_out))
            .map(|(idx, _)| idx);

        let overlap_start = sel_out.saturating_sub(fade_len);
        comp.layers[sel_idx].transform.opacity.set_keyframe(
            kagari_vfx::core::keyframe::Keyframe::new(
                overlap_start,
                100.0,
                kagari_vfx::core::keyframe::InterpolationType::Linear,
            ),
        );
        comp.layers[sel_idx].transform.opacity.set_keyframe(
            kagari_vfx::core::keyframe::Keyframe::new(
                sel_out,
                0.0,
                kagari_vfx::core::keyframe::InterpolationType::Linear,
            ),
        );

        if let Some(n_idx) = next_idx {
            let next_layer = &mut comp.layers[n_idx];
            if next_layer.in_frame > overlap_start {
                next_layer.in_frame = overlap_start;
                if next_layer.out_frame < overlap_start.saturating_add(fade_len) {
                    next_layer.out_frame = overlap_start.saturating_add(fade_len);
                }
            }
            let fade_end = overlap_start
                .saturating_add(fade_len)
                .min(next_layer.out_frame);
            next_layer
                .transform
                .opacity
                .set_keyframe(kagari_vfx::core::keyframe::Keyframe::new(
                    overlap_start,
                    0.0,
                    kagari_vfx::core::keyframe::InterpolationType::Linear,
                ));
            next_layer
                .transform
                .opacity
                .set_keyframe(kagari_vfx::core::keyframe::Keyframe::new(
                    fade_end,
                    100.0,
                    kagari_vfx::core::keyframe::InterpolationType::Linear,
                ));
        }

        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.sync_bindings_logged();
        true
    }

    /// Packs unlocked layers sequentially from frame 0, closing any empty gaps between them.
    pub(crate) fn close_all_timeline_gaps(&mut self) -> bool {
        let comp = self.project_model.active_composition_mut();
        let moved = kagari_vfx::core::nle_edit::close_timeline_gaps(comp);
        if moved {
            self.mark_project_changed();
            self.sync_selected_layer_controls();
            self.sync_bindings_logged();
        }
        moved
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_audio_console_canvas(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let bg = RoundedRect::new(x, y, x + width, y + height, 5.0);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(11, 13, 18),
            None,
            &bg,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgb8(34, 40, 50),
            None,
            &bg,
        );

        let comp = self.project_model.active_composition();
        let channels: Vec<&kagari_vfx::core::timeline::Layer> = comp
            .layers
            .iter()
            .filter(|l| {
                matches!(
                    l.layer_type,
                    kagari_vfx::core::timeline::LayerType::Audio { .. }
                        | kagari_vfx::core::timeline::LayerType::Video { .. }
                )
            })
            .collect();
        let (peak_l, peak_r) = self.audio_playback.live_peaks();
        let total_strips = channels.len() + 1;
        let strip_w = ((width - 12.0) / total_strips as f64).clamp(48.0, 74.0);
        let max_scroll = (total_strips as f64 * strip_w - (width - 12.0)).max(0.0);
        let scroll_x = self.audio_console_scroll.clamp(0.0, max_scroll);
        let meter_top = y + 20.0;
        let meter_bottom = (y + height - 26.0).max(meter_top + 16.0);
        let meter_h = meter_bottom - meter_top;

        scene.push_clip_layer(
            Fill::NonZero,
            Affine::IDENTITY,
            &Rect::new(x + 2.0, y + 2.0, x + width - 2.0, y + height - 2.0),
        );
        for idx in 0..total_strips {
            let sx = x + 6.0 + idx as f64 * strip_w - scroll_x;
            if sx + strip_w < x + 2.0 || sx > x + width - 2.0 {
                continue;
            }
            let is_master = idx == channels.len();
            let layer = if is_master { None } else { Some(channels[idx]) };
            let selected =
                layer.is_some_and(|l| self.selected_layer_id.as_deref() == Some(l.id.as_str()));
            let strip_rect =
                RoundedRect::new(sx + 1.5, y + 4.0, sx + strip_w - 1.5, y + height - 4.0, 4.0);
            let strip_bg = if is_master {
                Color::from_rgb8(18, 22, 30)
            } else if selected {
                Color::from_rgb8(24, 30, 42)
            } else {
                Color::from_rgb8(16, 19, 25)
            };
            scene.fill(Fill::NonZero, Affine::IDENTITY, strip_bg, None, &strip_rect);
            scene.stroke(
                &Stroke::new(if selected { 1.4 } else { 0.8 }),
                Affine::IDENTITY,
                if selected {
                    Color::from_rgb8(96, 178, 255)
                } else {
                    Color::from_rgb8(38, 44, 56)
                },
                None,
                &strip_rect,
            );
            let title: String = if is_master {
                "MASTER".to_string()
            } else {
                layer
                    .map(|l| l.name.chars().take(7).collect())
                    .unwrap_or_default()
            };
            context.draw_text(
                scene,
                bounds,
                &title,
                sx + 5.0,
                y + 6.0,
                9.0,
                Color::from_rgb8(216, 224, 238),
                None,
            );
            if let Some(slots) = layer.map(|l| &l.audio_plugins).filter(|s| !s.is_empty()) {
                let any_active = slots.iter().any(|s| !s.bypassed);
                let fx_rect = RoundedRect::new(
                    sx + strip_w - 22.0,
                    y + 5.5,
                    sx + strip_w - 4.0,
                    y + 16.0,
                    2.5,
                );
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    if any_active {
                        Color::from_rgb8(34, 182, 235)
                    } else {
                        Color::from_rgb8(54, 60, 72)
                    },
                    None,
                    &fx_rect,
                );
                context.draw_text(
                    scene,
                    bounds,
                    "FX",
                    sx + strip_w - 19.0,
                    y + 5.5,
                    7.5,
                    if any_active {
                        Color::from_rgb8(10, 14, 20)
                    } else {
                        Color::from_rgb8(170, 180, 196)
                    },
                    None,
                );
            }

            let db = layer
                .map(|l| match &l.layer_type {
                    kagari_vfx::core::timeline::LayerType::Audio { volume, .. }
                    | kagari_vfx::core::timeline::LayerType::Video {
                        audio_volume: volume,
                        ..
                    } => volume.evaluate(self.current_frame),
                    _ => 0.0,
                })
                .unwrap_or(0.0)
                .clamp(-48.0, 12.0);
            let norm = f64::from((db + 48.0) / 60.0).clamp(0.0, 1.0);
            let track_x = sx + strip_w * 0.34;
            scene.stroke(
                &Stroke::new(2.0),
                Affine::IDENTITY,
                Color::from_rgb8(36, 42, 52),
                None,
                &Line::new((track_x, meter_top), (track_x, meter_bottom)),
            );
            let knob_y = meter_bottom - norm * meter_h;
            let knob = RoundedRect::new(
                track_x - 6.0,
                knob_y - 3.5,
                track_x + 6.0,
                knob_y + 3.5,
                1.5,
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if is_master {
                    Color::from_rgb8(245, 148, 66)
                } else {
                    Color::from_rgb8(186, 206, 232)
                },
                None,
                &knob,
            );

            let muted = layer.is_some_and(|l| l.audio_muted);
            let solo = layer.is_some_and(|l| l.solo);
            let bar_x = sx + strip_w * 0.62;
            for (ch, pk) in [peak_l, peak_r].into_iter().enumerate() {
                let bx = bar_x + ch as f64 * 5.0;
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(24, 28, 36),
                    None,
                    &Rect::new(bx, meter_top, bx + 3.5, meter_bottom),
                );
                let lvl = if muted {
                    0.0
                } else {
                    f64::from(pk).clamp(0.0, 1.0) * (0.4 + 0.6 * norm)
                };
                let fh = lvl * meter_h;
                if fh > 0.5 {
                    let col = if lvl > 0.85 {
                        Color::from_rgb8(239, 68, 68)
                    } else if lvl > 0.6 {
                        Color::from_rgb8(245, 158, 11)
                    } else {
                        Color::from_rgb8(34, 197, 94)
                    };
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        col,
                        None,
                        &Rect::new(bx, meter_bottom - fh, bx + 3.5, meter_bottom),
                    );
                }
            }
            let db_text = if is_master {
                "0.0dB".to_string()
            } else {
                format!("{db:+.0}")
            };
            context.draw_text(
                scene,
                bounds,
                &db_text,
                sx + 5.0,
                y + height - 22.0,
                8.0,
                Color::from_rgb8(146, 162, 186),
                None,
            );
            if !is_master {
                let m_rect = RoundedRect::new(
                    sx + strip_w - 27.0,
                    y + height - 22.0,
                    sx + strip_w - 16.0,
                    y + height - 11.0,
                    2.0,
                );
                let s_rect = RoundedRect::new(
                    sx + strip_w - 15.0,
                    y + height - 22.0,
                    sx + strip_w - 4.0,
                    y + height - 11.0,
                    2.0,
                );
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    if muted {
                        Color::from_rgb8(220, 68, 68)
                    } else {
                        Color::from_rgb8(36, 40, 50)
                    },
                    None,
                    &m_rect,
                );
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    if solo {
                        Color::from_rgb8(230, 178, 48)
                    } else {
                        Color::from_rgb8(36, 40, 50)
                    },
                    None,
                    &s_rect,
                );
                context.draw_text(
                    scene,
                    bounds,
                    "M",
                    sx + strip_w - 24.5,
                    y + height - 22.0,
                    7.5,
                    if muted {
                        Color::from_rgb8(255, 255, 255)
                    } else {
                        Color::from_rgb8(150, 160, 176)
                    },
                    None,
                );
                context.draw_text(
                    scene,
                    bounds,
                    "S",
                    sx + strip_w - 12.5,
                    y + height - 22.0,
                    7.5,
                    if solo {
                        Color::from_rgb8(16, 18, 22)
                    } else {
                        Color::from_rgb8(150, 160, 176)
                    },
                    None,
                );
            }
        }
        self.draw_audio_console_feedback(scene, context, bounds, x, y, width, height);
        scene.pop_layer();
    }

    pub(crate) fn handle_audio_console_scroll(&mut self, event: CanvasScrollEvent) -> bool {
        let Some((_, _, width, _)) = self.audio_console_bounds else {
            return false;
        };
        let comp = self.project_model.active_composition();
        let ch_count = comp
            .layers
            .iter()
            .filter(|l| {
                matches!(
                    l.layer_type,
                    kagari_vfx::core::timeline::LayerType::Audio { .. }
                        | kagari_vfx::core::timeline::LayerType::Video { .. }
                )
            })
            .count();
        let total_strips = ch_count + 1;
        let strip_w = ((width - 12.0) / total_strips as f64).clamp(48.0, 74.0);
        let max_scroll = (total_strips as f64 * strip_w - (width - 12.0)).max(0.0);
        if max_scroll <= 0.0 {
            self.audio_console_scroll = 0.0;
            return false;
        }
        let delta = if event.delta_x.abs() > 0.01 {
            -event.delta_x
        } else {
            -event.delta_y
        };
        self.audio_console_scroll = (self.audio_console_scroll + delta).clamp(0.0, max_scroll);
        self.audio_console_hover = None;
        true
    }

    pub(crate) fn handle_audio_console_canvas_pointer(
        &mut self,
        event: CanvasPointerEvent,
    ) -> bool {
        let Some((x, y, width, height)) = self.audio_console_bounds else {
            return false;
        };
        let px = event.x + x;
        let py = event.y + y;
        let meter_top = y + 20.0;
        let meter_bottom = (y + height - 26.0).max(meter_top + 16.0);
        let meter_h = meter_bottom - meter_top;
        let hover = if matches!(
            event.phase,
            CanvasPointerPhase::Leave | CanvasPointerPhase::Cancelled
        ) {
            None
        } else {
            self.audio_console_hit(px, py)
        };
        let hover_changed = hover != self.audio_console_hover;
        self.audio_console_hover = hover;

        match event.phase {
            CanvasPointerPhase::Down => {
                let comp = self.project_model.active_composition();
                let channels: Vec<String> = comp
                    .layers
                    .iter()
                    .filter(|l| {
                        matches!(
                            l.layer_type,
                            kagari_vfx::core::timeline::LayerType::Audio { .. }
                                | kagari_vfx::core::timeline::LayerType::Video { .. }
                        )
                    })
                    .map(|l| l.id.clone())
                    .collect();
                let total_strips = channels.len() + 1;
                let strip_w = ((width - 12.0) / total_strips as f64).clamp(48.0, 74.0);
                let max_scroll = (total_strips as f64 * strip_w - (width - 12.0)).max(0.0);
                let scroll_x = self.audio_console_scroll.clamp(0.0, max_scroll);
                let idx = ((px + scroll_x - (x + 6.0)) / strip_w).floor() as isize;
                if idx >= 0 && (idx as usize) < channels.len() {
                    let layer_id = channels[idx as usize].clone();
                    let sx = x + 6.0 + idx as f64 * strip_w - scroll_x;
                    self.select_layer_for_editing(Some(layer_id.clone()));
                    if py >= y + height - 24.0 && px >= sx + strip_w - 28.0 {
                        let is_solo_btn = px >= sx + strip_w - 15.5;
                        if is_solo_btn {
                            self.toggle_layer_flag_bulk(&layer_id, |l| l.solo, |l, v| l.solo = v);
                        } else {
                            self.toggle_layer_flag_bulk(
                                &layer_id,
                                |l| l.audio_muted,
                                |l, v| l.audio_muted = v,
                            );
                        }
                        self.sync_selected_layer_controls();
                        self.sync_bindings_logged();
                        return true;
                    }
                    self.audio_console_drag_layer_id = Some(layer_id);
                    if event.click_count >= 2 {
                        self.set_audio_console_layer_db(0.0);
                    } else {
                        self.apply_audio_console_fader_y(py, meter_top, meter_h);
                    }
                    self.sync_selected_layer_controls();
                    self.sync_bindings_logged();
                    return true;
                }
                false
            }
            CanvasPointerPhase::Moved => {
                if self.audio_console_drag_layer_id.is_some() {
                    self.apply_audio_console_fader_y(py, meter_top, meter_h);
                    return true;
                }
                hover_changed
            }
            CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled => {
                self.audio_console_drag_layer_id.take().is_some()
            }
            _ => hover_changed && event.phase == CanvasPointerPhase::Enter,
        }
    }

    fn apply_audio_console_fader_y(&mut self, py: f64, meter_top: f64, meter_h: f64) {
        let norm = (1.0 - (py - meter_top) / meter_h).clamp(0.0, 1.0);
        let db = (-48.0 + norm * 60.0) as f32;
        self.set_audio_console_layer_db(db);
    }

    fn set_audio_console_layer_db(&mut self, db: f32) {
        let Some(layer_id) = self.audio_console_drag_layer_id.clone() else {
            return;
        };
        let frame = self.current_frame;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id && !l.locked)
        {
            if let kagari_vfx::core::timeline::LayerType::Audio { ref mut volume, .. }
            | kagari_vfx::core::timeline::LayerType::Video {
                audio_volume: ref mut volume,
                ..
            } = layer.layer_type
            {
                match volume {
                    kagari_vfx::core::property::Animatable::Constant(v) => *v = db,
                    kagari_vfx::core::property::Animatable::Animated(_) => {
                        volume.set_keyframe(kagari_vfx::core::keyframe::Keyframe::new(
                            frame,
                            db,
                            kagari_vfx::core::keyframe::InterpolationType::Linear,
                        ));
                    }
                }
                self.mark_project_changed();
                self.sync_selected_layer_controls();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shuttle_speed_progression_doubles_up_to_8x() {
        let mut s = 0.0f64;
        for expected in [1.0, 2.0, 4.0, 8.0, 8.0] {
            s = if s <= 0.0 { 1.0 } else { (s * 2.0).min(8.0) };
            assert_eq!(s, expected);
        }
    }
}
