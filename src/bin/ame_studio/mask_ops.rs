use super::*;

impl KagariStudio {
    pub(crate) fn update_selected_mask_value(&mut self, input: &str, channel: MaskValueChannel) {
        let Ok(mut value) = input.trim().parse::<f32>() else {
            return;
        };
        if !value.is_finite() {
            return;
        }
        value = match channel {
            MaskValueChannel::Feather => value.clamp(0.0, 5000.0),
            MaskValueChannel::Opacity => value.clamp(0.0, 100.0),
            MaskValueChannel::Expansion => value.clamp(-5000.0, 5000.0),
        };
        let (Some(layer_id), Some(mask_id)) = (
            self.selected_layer_id.as_deref(),
            self.selected_mask_id.as_deref(),
        ) else {
            return;
        };
        let frame = self.current_frame;
        if let Some(mask) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == mask_id))
        {
            let track = match channel {
                MaskValueChannel::Feather => &mut mask.feather,
                MaskValueChannel::Opacity => &mut mask.opacity,
                MaskValueChannel::Expansion => &mut mask.expansion,
            };
            track.set_value_at_frame(frame, value);
            self.mark_project_changed();
        }
    }

    pub(crate) fn add_selected_mask_keyframe(&mut self, property: &str) {
        let (Some(layer_id), Some(mask_id)) = (
            self.selected_layer_id.as_deref(),
            self.selected_mask_id.as_deref(),
        ) else {
            return;
        };
        let frame = self.current_frame;
        let changed = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked)
            .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == mask_id))
            .is_some_and(|mask| {
                match property {
                    "path" => add_current_keyframe(&mut mask.path.vertices, frame),
                    "feather" => add_current_keyframe(&mut mask.feather, frame),
                    "opacity" => add_current_keyframe(&mut mask.opacity, frame),
                    "expansion" => add_current_keyframe(&mut mask.expansion, frame),
                    _ => return false,
                }
                true
            });
        if changed {
            self.mark_project_changed();
        }
    }

    pub(crate) fn update_mask_vertex(&mut self, point: [f64; 2]) {
        let Some(drag) = self.mask_vertex_drag.clone() else {
            return;
        };
        let frame = self.current_frame;
        if let Some(mask) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == drag.layer_id && !layer.locked)
            .and_then(|layer| layer.masks.iter_mut().find(|mask| mask.id == drag.mask_id))
        {
            let mut vertices = mask.path.get_vertices(frame);
            if let Some(vertex) = vertices.get_mut(drag.vertex_index) {
                vertex[0] = point[0] as f32;
                vertex[1] = point[1] as f32;
                mask.path.vertices.set_value_at_frame(frame, vertices);
                self.mark_project_changed();
            }
        }
    }

    pub(crate) fn add_mask_shape(&mut self, ellipse: bool) {
        let Some(layer_id) = self.selected_layer_id.clone() else {
            return;
        };
        let (width, height) = {
            let composition = self.project_model.active_composition();
            (composition.width as f32, composition.height as f32)
        };
        let layer = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id && !layer.locked);
        let Some(layer) = layer else {
            return;
        };
        let mut index = layer.masks.len() + 1;
        let id = loop {
            let candidate = format!("mask_{index}");
            if layer.masks.iter().all(|mask| mask.id != candidate) {
                break candidate;
            }
            index += 1;
        };
        let name = if ellipse {
            format!("楕円マスク {index}")
        } else {
            format!("矩形マスク {index}")
        };
        let mask = if ellipse {
            kagari_vfx::core::mask::Mask::new_ellipse(
                id.clone(),
                name,
                width * 0.5,
                height * 0.5,
                width * 0.25,
                height * 0.25,
            )
        } else {
            kagari_vfx::core::mask::Mask::new_rect(
                id.clone(),
                name,
                width * 0.25,
                height * 0.25,
                width * 0.5,
                height * 0.5,
            )
        };
        layer.masks.push(mask);
        self.selected_mask_id = Some(id);
        self.mark_project_changed();
    }

    pub(crate) fn auto_trace_selected_layer_mask(&mut self) -> bool {
        use kagari_vfx::core::auto_trace::{auto_trace_to_layer_mask, AutoTraceChannel};

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let (width, height, pixels) = {
            let comp = self.project_model.active_composition();
            let Some(layer_idx) = comp
                .layers
                .iter()
                .position(|layer| layer.id == layer_id && !layer.locked)
            else {
                return false;
            };
            let pixels = kagari_vfx::core::software_renderer::render_frame_to_pixels_filtered(
                comp,
                self.current_frame,
                comp.width,
                comp.height,
                0.0,
                0,
                Some(layer_idx),
            );
            (comp.width, comp.height, pixels)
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
        let threshold = (self.mask_auto_trace_threshold as f32).clamp(0.05, 0.95);
        let traced = auto_trace_to_layer_mask(
            layer,
            &pixels,
            width,
            height,
            threshold,
            2.0,
            AutoTraceChannel::Alpha,
        ) || auto_trace_to_layer_mask(
            layer,
            &pixels,
            width,
            height,
            threshold,
            2.0,
            AutoTraceChannel::Luminance,
        );
        if traced {
            if let Some(mask) = layer.masks.last() {
                self.selected_mask_id = Some(mask.id.clone());
            }
            self.mark_project_changed();
            true
        } else {
            false
        }
    }

    pub(crate) fn content_aware_fill_selected_layer(&mut self) -> bool {
        use kagari_vfx::core::content_aware_fill::{
            generate_content_aware_fill, ContentAwareFillOptions,
        };
        use kagari_vfx::core::mask::point_in_polygon;
        use kagari_vfx::core::timeline::{Layer, LayerType};

        let Some(layer_id) = self.selected_layer_id.clone() else {
            return false;
        };
        let frame = self.current_frame;
        let (width, height, duration, layer_name, hole_mask, mut pixels) = {
            let comp = self.project_model.active_composition_mut();
            let Some(layer_idx) = comp
                .layers
                .iter()
                .position(|l| l.id == layer_id && !l.locked && !l.masks.is_empty())
            else {
                return false;
            };
            let width = comp.width.max(1);
            let height = comp.height.max(1);
            let duration = comp.duration_frames.max(1);
            let layer_name = comp.layers[layer_idx].name.clone();

            let mut hole_mask = vec![0u8; (width as usize) * (height as usize)];
            let polygons: Vec<Vec<[f32; 2]>> = comp.layers[layer_idx]
                .masks
                .iter()
                .filter(|m| m.enabled)
                .map(|m| m.path.vertices.evaluate(frame))
                .filter(|v| v.len() >= 3)
                .collect();
            if polygons.is_empty() {
                return false;
            }
            for y in 0..height {
                for x in 0..width {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    if polygons.iter().any(|poly| point_in_polygon(px, py, poly)) {
                        hole_mask[(y * width + x) as usize] = 255;
                    }
                }
            }

            let saved_enabled: Vec<bool> = comp.layers[layer_idx]
                .masks
                .iter()
                .map(|m| m.enabled)
                .collect();
            for m in &mut comp.layers[layer_idx].masks {
                m.enabled = false;
            }
            let pixels = kagari_vfx::core::software_renderer::render_frame_to_pixels_filtered(
                comp,
                frame,
                width,
                height,
                0.0,
                0,
                Some(layer_idx),
            );
            for (m, was_enabled) in comp.layers[layer_idx].masks.iter_mut().zip(saved_enabled) {
                m.enabled = was_enabled;
            }
            (width, height, duration, layer_name, hole_mask, pixels)
        };

        let caf_mode = match self.mask_caf_mode.as_str() {
            "表面" => kagari_vfx::core::content_aware_fill::ContentAwareFillMode::Surface,
            "エッジブレンド" => {
                kagari_vfx::core::content_aware_fill::ContentAwareFillMode::EdgeBlend
            }
            _ => kagari_vfx::core::content_aware_fill::ContentAwareFillMode::Object,
        };
        generate_content_aware_fill(
            &mut pixels,
            &hole_mask,
            width,
            height,
            &ContentAwareFillOptions {
                mode: caf_mode,
                ..ContentAwareFillOptions::default()
            },
        );
        let expected_pixels = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if pixels.len() < expected_pixels {
            return false;
        }
        for (idx, &mask_alpha) in hole_mask.iter().enumerate() {
            if idx * 4 + 3 >= pixels.len() {
                break;
            }
            pixels[idx * 4 + 3] = mask_alpha;
        }

        let base_dir = self
            .active_project_path
            .as_deref()
            .map(std::path::Path::new)
            .and_then(|p| p.parent())
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        let fill_path = base_dir.join(format!("kagari_caf_fill_{layer_id}_{frame}.png"));
        let Some(img) = image::RgbaImage::from_raw(width, height, pixels) else {
            return false;
        };
        if img.save(&fill_path).is_err() {
            return false;
        }
        let fill_path_str = fill_path.to_string_lossy().into_owned();
        let comp = self.project_model.active_composition_mut();
        let mut idx = comp.layers.len() + 1;
        let fill_id = loop {
            let candidate = format!("caf_fill_{idx}");
            if comp.layers.iter().all(|l| l.id != candidate) {
                break candidate;
            }
            idx += 1;
        };
        let mut fill_layer = Layer::new(
            fill_id.clone(),
            format!("CAF 塗りつぶし ({layer_name})"),
            LayerType::Image {
                path: fill_path_str,
            },
            duration,
        );
        fill_layer.transform.position = kagari_vfx::core::timeline::Animatable::new_constant([
            width as f32 * 0.5,
            height as f32 * 0.5,
        ]);
        comp.add_layer(fill_layer);
        self.select_layer_for_editing(Some(fill_id));
        self.mark_project_changed();
        true
    }
}
