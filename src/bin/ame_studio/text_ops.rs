use super::*;

const MAX_SUBTITLE_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SUBTITLE_CUES: usize = 20_000;

impl KagariStudio {
    pub(crate) fn toggle_selected_text_on_path(&mut self) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        use kagari_vfx::core::mask::{Mask, MaskMode};
        use kagari_vfx::core::timeline::LayerType;
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter_mut().find(|l| l.id == id && !l.locked) else {
            return;
        };
        let LayerType::Text {
            text_on_path,
            text,
            font_size,
            ..
        } = &mut layer.layer_type
        else {
            return;
        };
        *text_on_path = !*text_on_path;
        if *text_on_path && layer.masks.is_empty() {
            // Give the first toggle an editable guide. Mode None leaves straight
            // text unclipped when the user switches back or edits the curve.
            let w = comp.width.max(1) as f32;
            let h = comp.height.max(1) as f32;
            let [x, y] = layer.transform.position.evaluate(self.current_frame);
            let size = *font_size as f32;
            let span = (size * 0.6 * text.chars().count().max(6) as f32).clamp(w * 0.2, w * 0.8);
            let start = x.clamp(w * 0.05, w * 0.95 - span);
            let baseline = y.clamp(h * 0.24, h * 0.90);
            let rise = (size * 1.5).min(h * 0.16);
            let mut guide = Mask::new_closed(
                "mask_1".into(),
                layer.name.clone(),
                vec![[start, baseline], [start + span, baseline]],
            );
            guide.mode = MaskMode::None;
            guide.path.is_closed = false;
            guide.path.tangents = Some(vec![
                ([0.; 2], [span / 3., -rise]),
                ([-span / 3., -rise], [0.; 2]),
            ]);
            self.selected_mask_id = Some(guide.id.clone());
            layer.masks.push(guide);
        }
        self.mark_project_changed();
    }

    pub(crate) fn toggle_selected_text_vertical(&mut self) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        let layer = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| {
                layer.id == id
                    && !layer.locked
                    && matches!(
                        &layer.layer_type,
                        kagari_vfx::core::timeline::LayerType::Text { .. }
                    )
            });
        let Some(layer) = layer else {
            return;
        };
        if let kagari_vfx::core::timeline::LayerType::Text { vertical, .. } = &mut layer.layer_type
        {
            *vertical = !*vertical;
        }
        self.mark_project_changed();
    }

    pub(crate) fn import_subtitles(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("字幕ファイル", &["srt", "vtt"])
            .pick_file()
        else {
            return;
        };
        use std::io::Read;
        let mut file = match std::fs::File::open(&path) {
            Ok(file) => file,
            Err(_) => {
                self.asset_status = crate::ame_studio_rust_i18n::tr("字幕ファイルを読み込めませんでした。");
                return;
            }
        };
        let file_size = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(_) => {
                self.asset_status = crate::ame_studio_rust_i18n::tr("字幕ファイルのサイズを確認できませんでした。");
                return;
            }
        };
        if file_size > MAX_SUBTITLE_FILE_BYTES {
            self.asset_status = format!(
                "字幕ファイルが上限の{} MiBを超えています。",
                MAX_SUBTITLE_FILE_BYTES / (1024 * 1024)
            );
            return;
        }
        let mut content = String::new();
        if Read::take(&mut file, MAX_SUBTITLE_FILE_BYTES + 1)
            .read_to_string(&mut content)
            .is_err()
            || content.len() as u64 > MAX_SUBTITLE_FILE_BYTES
        {
            self.asset_status = format!(
                "字幕ファイルは{} MiB以内のUTF-8テキストである必要があります。",
                MAX_SUBTITLE_FILE_BYTES / (1024 * 1024)
            );
            return;
        }
        let fps = self.project_model.active_composition().fps;
        let cues = kagari_vfx::core::subtitles::parse_srt(&content, fps.max(1));
        if cues.is_empty() {
            self.asset_status = crate::ame_studio_rust_i18n::tr("字幕キューが見つかりませんでした。");
            return;
        }
        if cues.len() > MAX_SUBTITLE_CUES {
            self.asset_status =
                format!("字幕キューが上限の{}件を超えています。", MAX_SUBTITLE_CUES);
            return;
        }
        let (width, height) = {
            let comp = self.project_model.active_composition();
            (comp.width as f32, comp.height as f32)
        };
        let layers = kagari_vfx::core::subtitles::cues_to_layers(&cues, width, height, 48);
        let count = layers.len();
        let composition = self.project_model.active_composition_mut();
        for layer in layers {
            composition.add_layer(layer);
        }
        self.asset_status = format!("字幕を読み込みました: {count} 件");
        self.mark_project_changed();
    }

    pub(crate) fn toggle_selected_text_animator(&mut self) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| {
                layer.id == layer_id
                    && !layer.locked
                    && matches!(
                        layer.layer_type,
                        kagari_vfx::core::timeline::LayerType::Text { .. }
                    )
            })
        else {
            return;
        };
        let animator = layer.text_animator.get_or_insert_with(Default::default);
        animator.enabled = !animator.enabled;
        self.mark_project_changed();
    }

    pub(crate) fn cycle_selected_text_animator_shape(&mut self) {
        use kagari_vfx::core::text_animator::SelectorShape;
        const SHAPES: [SelectorShape; 9] = [
            SelectorShape::Square,
            SelectorShape::RampUp,
            SelectorShape::RampDown,
            SelectorShape::Triangle,
            SelectorShape::Round,
            SelectorShape::Smooth,
            SelectorShape::Wobble,
            SelectorShape::Random,
            SelectorShape::Expression,
        ];
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return;
        };
        let Some(animator) = layer
            .text_animator
            .as_mut()
            .filter(|animator| animator.enabled)
        else {
            return;
        };
        let index = SHAPES
            .iter()
            .position(|shape| *shape == animator.selector.shape)
            .unwrap_or(0);
        animator.selector.shape = SHAPES[(index + 1) % SHAPES.len()];
        self.mark_project_changed();
    }

    pub(crate) fn set_selected_text_animator_shape(&mut self, label: &str) {
        use kagari_vfx::core::text_animator::SelectorShape;
        let next = match label {
            "Square" => SelectorShape::Square,
            "Ramp Up" => SelectorShape::RampUp,
            "Ramp Down" => SelectorShape::RampDown,
            "Triangle" => SelectorShape::Triangle,
            "Round" => SelectorShape::Round,
            "Smooth" => SelectorShape::Smooth,
            "Wobble" => SelectorShape::Wobble,
            "Random" => SelectorShape::Random,
            "Expression" => SelectorShape::Expression,
            _ => return,
        };
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return;
        };
        let Some(animator) = layer
            .text_animator
            .as_mut()
            .filter(|animator| animator.enabled)
        else {
            return;
        };
        if animator.selector.shape != next {
            animator.selector.shape = next;
            self.mark_project_changed();
        }
    }

    pub(crate) fn toggle_selected_text_animator_random_order(&mut self) {
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(animator) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| layer.text_animator.as_mut())
        else {
            return;
        };
        animator.selector.random_order = !animator.selector.random_order;
        self.mark_project_changed();
    }

    pub(crate) fn update_selected_text_animator_expression(&mut self, input: &str) {
        let expression = input.trim().chars().take(2000).collect::<String>();
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return;
        };
        let Some(animator) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| layer.text_animator.as_mut())
        else {
            return;
        };
        if animator.selector.expression.as_deref() != Some(expression.as_str()) {
            animator.selector.expression = (!expression.is_empty()).then_some(expression);
            self.mark_project_changed();
        }
    }

    pub(crate) fn update_selected_text_animator_parameter(&mut self, field: &str, input: &str) -> bool {
        let Ok(value) = input.trim().parse::<f32>() else {
            return false;
        };
        if !value.is_finite() {
            return false;
        }
        let Some(layer_id) = self.selected_layer_id.as_deref() else {
            return false;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
        else {
            return false;
        };
        let Some(animator) = layer
            .text_animator
            .as_mut()
            .filter(|animator| animator.enabled)
        else {
            return false;
        };
        let changed = match field {
            "selector.start" => {
                set_f32_if_changed(&mut animator.selector.start, value.clamp(0.0, 100.0))
            }
            "selector.end" => {
                set_f32_if_changed(&mut animator.selector.end, value.clamp(0.0, 100.0))
            }
            "selector.offset" => {
                set_f32_if_changed(&mut animator.selector.offset, value.clamp(-100.0, 100.0))
            }
            "selector.ease_high" => {
                set_f32_if_changed(&mut animator.selector.ease_high, value.clamp(0.0, 100.0))
            }
            "selector.ease_low" => {
                set_f32_if_changed(&mut animator.selector.ease_low, value.clamp(0.0, 100.0))
            }
            "selector.char_start" => {
                let mut next = value.round().clamp(-1.0, 1_000_000.0) as i32;
                if next >= 0 && animator.selector.char_end >= 0 {
                    next = next.min(animator.selector.char_end);
                }
                let changed = animator.selector.char_start != next;
                animator.selector.char_start = next;
                changed
            }
            "selector.char_end" => {
                let mut next = value.round().clamp(-1.0, 1_000_000.0) as i32;
                if next >= 0 && animator.selector.char_start >= 0 {
                    next = next.max(animator.selector.char_start);
                }
                let changed = animator.selector.char_end != next;
                animator.selector.char_end = next;
                changed
            }
            "position_offset.x" => set_f32_if_changed(
                &mut animator.position_offset[0],
                value.clamp(-10_000.0, 10_000.0),
            ),
            "position_offset.y" => set_f32_if_changed(
                &mut animator.position_offset[1],
                value.clamp(-10_000.0, 10_000.0),
            ),
            "scale.x" => set_f32_if_changed(&mut animator.scale[0], value.clamp(0.0, 10.0)),
            "scale.y" => set_f32_if_changed(&mut animator.scale[1], value.clamp(0.0, 10.0)),
            "opacity" => set_f32_if_changed(&mut animator.opacity, value.clamp(-100.0, 100.0)),
            "tracking" => set_f32_if_changed(&mut animator.tracking, value.clamp(-1000.0, 1000.0)),
            "rotation" => set_f32_if_changed(&mut animator.rotation, value.clamp(-360.0, 360.0)),
            "blur_amount" => set_f32_if_changed(&mut animator.blur_amount, value.clamp(0.0, 500.0)),
            _ => false,
        };
        if changed {
            self.mark_project_changed();
            self.name_last_history_action("テキストアニメーターを変更");
        }
        changed
    }
}

pub(crate) fn text_animator_parameter_value(
    animator: &kagari_vfx::core::text_animator::TextAnimatorSettings,
    field: &str,
) -> Option<f32> {
    match field {
        "selector.start" => Some(animator.selector.start),
        "selector.end" => Some(animator.selector.end),
        "selector.offset" => Some(animator.selector.offset),
        "selector.ease_high" => Some(animator.selector.ease_high),
        "selector.ease_low" => Some(animator.selector.ease_low),
        "selector.char_start" => Some(animator.selector.char_start as f32),
        "selector.char_end" => Some(animator.selector.char_end as f32),
        "position_offset.x" => Some(animator.position_offset[0]),
        "position_offset.y" => Some(animator.position_offset[1]),
        "scale.x" => Some(animator.scale[0]),
        "scale.y" => Some(animator.scale[1]),
        "opacity" => Some(animator.opacity),
        "tracking" => Some(animator.tracking),
        "rotation" => Some(animator.rotation),
        "blur_amount" => Some(animator.blur_amount),
        _ => None,
    }
}

pub(crate) fn text_animator_parameter_default(field: &str) -> Option<f32> {
    text_animator_parameter_value(
        &kagari_vfx::core::text_animator::TextAnimatorSettings::default(),
        field,
    )
}

impl KagariStudio {
    pub(crate) fn reset_selected_text_animator_parameter(&mut self, field: &str) -> bool {
        let Some(default) = text_animator_parameter_default(field) else {
            return false;
        };
        let already_default = self
            .selected_layer_id
            .as_deref()
            .and_then(|id| {
                self.project_model
                    .active_composition()
                    .layers
                    .iter()
                    .find(|layer| layer.id == id)
                    .and_then(|layer| layer.text_animator.as_ref())
                    .map(|animator| text_animator_parameter_value(animator, field) == Some(default))
            })
            .unwrap_or(true);
        if already_default {
            return false;
        }
        if !self.update_selected_text_animator_parameter(field, &format!("{default}")) {
            return false;
        }
        self.set_last_history_action("テキストアニメーターをリセット");
        self.coach_text("テキストアニメーターのパラメータをリセットしました");
        true
    }
}

pub(crate) fn text_animator_parameter_range(field: &str) -> (f32, f32) {
    match field {
        "selector.start" | "selector.end" | "selector.ease_high" | "selector.ease_low" => {
            (0.0, 100.0)
        }
        "selector.offset" | "opacity" => (-100.0, 100.0),
        "selector.char_start" | "selector.char_end" => (-1.0, 200.0),
        "position_offset.x" | "position_offset.y" => (-1000.0, 1000.0),
        "scale.x" | "scale.y" => (0.0, 5.0),
        "tracking" => (-200.0, 200.0),
        "rotation" => (-360.0, 360.0),
        "blur_amount" => (0.0, 100.0),
        _ => (0.0, 100.0),
    }
}

impl KagariStudio {
    pub(crate) fn update_selected_text_property(&mut self, field: &str, input: &str) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == id && !layer.locked)
        else {
            return;
        };
        let kagari_vfx::core::timeline::LayerType::Text {
            text,
            font_size,
            color,
            font_family,
            tracking,
            leading,
            align,
            stroke_color,
            stroke_width,
            ..
        } = &mut layer.layer_type
        else {
            return;
        };
        let changed = match field {
            "content" => {
                let next = input.chars().take(10_000).collect::<String>();
                if *text == next {
                    false
                } else {
                    *text = next;
                    true
                }
            }
            "font_family" => {
                let next = input.trim().chars().take(128).collect::<String>();
                if next.is_empty() || *font_family == next {
                    false
                } else {
                    *font_family = next;
                    true
                }
            }
            "font_size" => input.trim().parse::<u32>().ok().is_some_and(|value| {
                let next = value.clamp(1, 1024);
                if *font_size == next {
                    false
                } else {
                    *font_size = next;
                    true
                }
            }),
            "color" => parse_hex_rgb(input, color[3]).is_some_and(|next| {
                if *color == next {
                    false
                } else {
                    *color = next;
                    true
                }
            }),
            "tracking" => input
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite())
                .is_some_and(|value| {
                    let next = value.clamp(-1000.0, 1000.0);
                    if *tracking == next {
                        false
                    } else {
                        *tracking = next;
                        true
                    }
                }),
            "leading" => input
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite())
                .is_some_and(|value| {
                    let next = value.clamp(0.1, 10.0);
                    if *leading == next {
                        false
                    } else {
                        *leading = next;
                        true
                    }
                }),
            "align" => input.trim().parse::<usize>().ok().is_some_and(|value| {
                let next = value.min(2);
                if *align == next {
                    false
                } else {
                    *align = next;
                    true
                }
            }),
            "stroke_width" => input
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite())
                .is_some_and(|value| {
                    let next = value.clamp(0.0, 200.0);
                    if *stroke_width == next {
                        false
                    } else {
                        *stroke_width = next;
                        true
                    }
                }),
            "stroke_color" => parse_hex_rgb(input, stroke_color[3]).is_some_and(|next| {
                if *stroke_color == next {
                    false
                } else {
                    *stroke_color = next;
                    true
                }
            }),
            _ => false,
        };
        if changed {
            if let Some(formatting) = layer.text_formatting.as_mut() {
                match field {
                    "font_family" => formatting.font_family.clone_from(font_family),
                    "tracking" => formatting.tracking = *tracking,
                    "leading" => formatting.leading = *leading,
                    "align" => formatting.alignment = *align as u32,
                    "stroke_width" => formatting.stroke_width = *stroke_width,
                    "stroke_color" => formatting.stroke_color = Some(*stroke_color),
                    _ => {}
                }
            }
            self.mark_project_changed();
        }
    }

    pub(crate) fn update_selected_text_formatting(
        &mut self,
        update: impl FnOnce(&mut kagari_vfx::core::timeline::TextFormatting) -> bool,
    ) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == id && !layer.locked)
        else {
            return;
        };
        if !matches!(
            &layer.layer_type,
            kagari_vfx::core::timeline::LayerType::Text { .. }
        ) {
            return;
        }
        let changed = if let Some(formatting) = layer.text_formatting.as_mut() {
            update(formatting)
        } else {
            let initial = match &layer.layer_type {
                kagari_vfx::core::timeline::LayerType::Text {
                    font_family,
                    tracking,
                    leading,
                    align,
                    stroke_color,
                    stroke_width,
                    ..
                } => kagari_vfx::core::timeline::TextFormatting {
                    font_family: font_family.clone(),
                    tracking: *tracking,
                    leading: *leading,
                    stroke_color: (*stroke_width > 0.0).then_some(*stroke_color),
                    stroke_width: *stroke_width,
                    alignment: *align as u32,
                    ..Default::default()
                },
                _ => return,
            };
            let mut next = initial;
            if update(&mut next) {
                layer.text_formatting = Some(next);
                true
            } else {
                false
            }
        };
        if changed {
            self.mark_project_changed();
        }
    }

    pub(crate) fn create_shapes_from_selected_text(&mut self) -> bool {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(text_idx) = comp
            .layers
            .iter()
            .position(|layer| layer.id == layer_id && !layer.locked)
        else {
            return false;
        };
        let Some(mut shape_layer) = kagari_vfx::core::text_to_shapes::convert_text_to_shapes(
            &comp.layers[text_idx],
            comp.width,
            comp.height,
        ) else {
            return false;
        };
        let mut suffix = 1usize;
        let base_id = shape_layer.id.clone();
        while comp.layers.iter().any(|l| l.id == shape_layer.id) {
            shape_layer.id = format!("{base_id}_{suffix}");
            suffix += 1;
        }
        let new_id = shape_layer.id.clone();
        comp.layers[text_idx].visible = false;
        comp.add_layer(shape_layer);
        self.select_layer_for_editing(Some(new_id));
        self.mark_project_changed();
        true
    }
}
