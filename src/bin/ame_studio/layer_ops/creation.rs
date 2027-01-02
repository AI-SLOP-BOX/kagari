use super::*;

impl KagariStudio {
    pub(crate) fn add_utility_layer(
        &mut self,
        name: &str,
        layer_type: kagari_vfx::core::timeline::LayerType,
    ) {
        let composition = self.project_model.active_composition_mut();
        let id = format!(
            "ameui_utility_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        );
        let mut layer = kagari_vfx::core::timeline::Layer::new(
            id.clone(),
            name.to_owned(),
            layer_type,
            composition.duration_frames,
        );
        layer.transform.position = kagari_vfx::core::timeline::Animatable::new_constant([
            composition.width as f32 * 0.5,
            composition.height as f32 * 0.5,
        ]);
        layer.is_adjustment_layer = matches!(
            &layer.layer_type,
            kagari_vfx::core::timeline::LayerType::AdjustmentLayer
        );
        composition.add_layer(layer);
        self.select_layer_for_editing(Some(id));
        self.sync_selected_layer_controls();
        self.mark_project_changed();
    }

    pub(crate) fn add_canvas_layer(
        &mut self,
        name: String,
        layer_type: kagari_vfx::core::timeline::LayerType,
        position: [f64; 2],
    ) {
        let composition = self.project_model.active_composition_mut();
        let id = format!(
            "ameui_canvas_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        );
        let mut layer = kagari_vfx::core::timeline::Layer::new(
            id.clone(),
            name,
            layer_type,
            composition.duration_frames,
        );
        use kagari_vfx::core::timeline::{LabelColor, LayerType, ShapeType};
        layer.label = match layer.layer_type {
            LayerType::Solid { .. } => LabelColor::Blue,
            LayerType::Text { .. } => LabelColor::Peach,
            LayerType::Shape { .. } => LabelColor::Aqua,
            _ => LabelColor::None,
        };
        if matches!(layer.layer_type, LayerType::Solid { .. }) {
            layer.transform.anchor_point = kagari_vfx::core::timeline::Animatable::new_constant([
                composition.width as f32 * 0.5,
                composition.height as f32 * 0.5,
            ]);
        }
        layer.shape_pixel_units = matches!(
            layer.layer_type,
            LayerType::Shape {
                shape_type: ShapeType::Rectangle { .. }
                    | ShapeType::Ellipse { .. }
                    | ShapeType::Star { .. }
                    | ShapeType::Polygon { .. },
                ..
            }
        );
        layer.transform.position = kagari_vfx::core::timeline::Animatable::new_constant([
            position[0] as f32,
            position[1] as f32,
        ]);
        composition.add_layer(layer);
        self.select_layer_for_editing(Some(id));
        self.sync_selected_layer_controls();
        self.mark_project_changed();
    }

    pub(crate) fn add_text_at(&mut self, position: [f64; 2]) {
        self.insert_default_text(Some(position));
    }

    pub(crate) fn add_text_layer(&mut self) {
        self.insert_default_text(None);
    }

    fn insert_default_text(&mut self, point: Option<[f64; 2]>) {
        use kagari_vfx::core::timeline::LayerType;
        let text = "新しいテキスト";
        let family = "Inter";
        let mut font_size = 48;
        // A canvas click specifies the bitmap origin. Toolbar insertion centers visible ink.
        let position = point.unwrap_or_else(|| {
            let comp = self.project_model.active_composition();
            kagari_vfx::core::font_rasterizer::with_font_rasterizer(|fonts| {
                let resolved = fonts.resolve_text_family(family, text);
                loop {
                    let (w, h, pixels) = fonts
                        .rasterize_text(&resolved, text, font_size as f32, [1.0; 4], 0.0)
                        .unwrap_or((
                            font_size * text.chars().count() as u32,
                            font_size,
                            Vec::new(),
                        ));
                    let fit = (comp.width as f64 / w.max(1) as f64)
                        .min(comp.height as f64 / h.max(1) as f64)
                        * 0.9;
                    if fit >= 1.0 || font_size <= 1 {
                        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
                        for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                            if pixel[3] != 0 {
                                let (x, y) = (i as u32 % w, i as u32 / w);
                                left = left.min(x);
                                top = top.min(y);
                                right = right.max(x + 1);
                                bottom = bottom.max(y + 1);
                            }
                        }
                        return [
                            (comp.width as f64 - f64::from(left + right)) * 0.5,
                            (comp.height as f64 - f64::from(top + bottom)) * 0.5,
                        ];
                    }
                    font_size = ((font_size as f64 * fit) as u32).clamp(1, font_size - 1);
                }
            })
        });
        self.add_canvas_layer(
            "テキスト".to_owned(),
            LayerType::Text {
                text: text.to_owned(),
                font_size,
                color: [1.0, 1.0, 1.0, 1.0],
                font_family: family.to_owned(),
                tracking: 0.0,
                leading: 1.2,
                align: 0,
                stroke_color: [0.0, 0.0, 0.0, 1.0],
                stroke_width: 0.0,
                text_on_path: false,
                vertical: false,
            },
            position,
        );
        self.name_last_history_action("テキストレイヤーを追加");
        self.begin_viewport_text_edit();
        self.sync_bindings_logged();
    }

    pub(crate) fn cycle_layer_blend_mode(&mut self) {
        use kagari_vfx::core::timeline::BlendMode;
        const MODES: &[BlendMode] = &[
            BlendMode::Normal,
            BlendMode::Multiply,
            BlendMode::Screen,
            BlendMode::Overlay,
            BlendMode::Add,
            BlendMode::Darken,
            BlendMode::Lighten,
            BlendMode::SoftLight,
            BlendMode::HardLight,
            BlendMode::Difference,
            BlendMode::Exclusion,
            BlendMode::Divide,
            BlendMode::Subtract,
            BlendMode::ColorBurn,
            BlendMode::LinearBurn,
            BlendMode::VividLight,
            BlendMode::ColorDodge,
            BlendMode::LinearDodge,
            BlendMode::Color,
            BlendMode::Hue,
            BlendMode::Saturation,
            BlendMode::Luminosity,
            BlendMode::StencilAlpha,
            BlendMode::StencilLuma,
            BlendMode::SilhouetteAlpha,
            BlendMode::SilhouetteLuma,
            BlendMode::Behind,
            BlendMode::AlphaAdd,
            BlendMode::LinearLight,
        ];
        if let Some(id) = self.selected_layer_id.as_deref() {
            let selected = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == id && !layer.locked);
            if let Some(layer) = selected {
                let index = MODES
                    .iter()
                    .position(|mode| *mode == layer.blend_mode)
                    .unwrap_or(0);
                layer.blend_mode = MODES[(index + 1) % MODES.len()];
                self.mark_project_changed();
            }
        }
    }

    pub(crate) fn cycle_layer_track_matte(&mut self) {
        use kagari_vfx::core::timeline::TrackMatteMode as Matte;
        const MODES: &[Matte] = &[
            Matte::None,
            Matte::AlphaMatte,
            Matte::AlphaMatteInverted,
            Matte::LumaMatte,
            Matte::LumaMatteInverted,
        ];
        if let Some(id) = self.selected_layer_id.as_deref() {
            let selected = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == id && !layer.locked);
            if let Some(layer) = selected {
                let index = MODES
                    .iter()
                    .position(|mode| *mode == layer.track_matte)
                    .unwrap_or(0);
                layer.track_matte = MODES[(index + 1) % MODES.len()];
                if layer.track_matte == Matte::None {
                    layer.track_matte_layer_id = None;
                }
                self.mark_project_changed();
            }
        }
    }

    pub(crate) fn blend_mode_key(mode: kagari_vfx::core::timeline::BlendMode) -> &'static str {
        use kagari_vfx::core::timeline::BlendMode;
        match mode {
            BlendMode::Normal => "Normal",
            BlendMode::Multiply => "Multiply",
            BlendMode::Screen => "Screen",
            BlendMode::Overlay => "Overlay",
            BlendMode::Add => "Add",
            BlendMode::Darken => "Darken",
            BlendMode::Lighten => "Lighten",
            BlendMode::SoftLight => "SoftLight",
            BlendMode::HardLight => "HardLight",
            BlendMode::Difference => "Difference",
            BlendMode::Exclusion => "Exclusion",
            BlendMode::Divide => "Divide",
            BlendMode::Subtract => "Subtract",
            BlendMode::ColorBurn => "ColorBurn",
            BlendMode::LinearBurn => "LinearBurn",
            BlendMode::VividLight => "VividLight",
            BlendMode::ColorDodge => "ColorDodge",
            BlendMode::LinearDodge => "LinearDodge",
            BlendMode::Color => "Color",
            BlendMode::Hue => "Hue",
            BlendMode::Saturation => "Saturation",
            BlendMode::Luminosity => "Luminosity",
            BlendMode::StencilAlpha => "StencilAlpha",
            BlendMode::StencilLuma => "StencilLuma",
            BlendMode::SilhouetteAlpha => "SilhouetteAlpha",
            BlendMode::SilhouetteLuma => "SilhouetteLuma",
            BlendMode::Behind => "Behind",
            BlendMode::AlphaAdd => "AlphaAdd",
            BlendMode::LinearLight => "LinearLight",
        }
    }

    pub(crate) fn track_matte_key(
        mode: kagari_vfx::core::timeline::TrackMatteMode,
    ) -> &'static str {
        use kagari_vfx::core::timeline::TrackMatteMode as Matte;
        match mode {
            Matte::None => "None",
            Matte::AlphaMatte => "AlphaMatte",
            Matte::AlphaMatteInverted => "AlphaMatteInverted",
            Matte::LumaMatte => "LumaMatte",
            Matte::LumaMatteInverted => "LumaMatteInverted",
        }
    }

    pub(crate) fn set_layer_blend_mode(&mut self, key: &str) {
        use kagari_vfx::core::timeline::BlendMode;
        let mode = match key {
            "Normal" => BlendMode::Normal,
            "Multiply" => BlendMode::Multiply,
            "Screen" => BlendMode::Screen,
            "Overlay" => BlendMode::Overlay,
            "Add" => BlendMode::Add,
            "Darken" => BlendMode::Darken,
            "Lighten" => BlendMode::Lighten,
            "SoftLight" => BlendMode::SoftLight,
            "HardLight" => BlendMode::HardLight,
            "Difference" => BlendMode::Difference,
            "Exclusion" => BlendMode::Exclusion,
            "Divide" => BlendMode::Divide,
            "Subtract" => BlendMode::Subtract,
            "ColorBurn" => BlendMode::ColorBurn,
            "LinearBurn" => BlendMode::LinearBurn,
            "VividLight" => BlendMode::VividLight,
            "ColorDodge" => BlendMode::ColorDodge,
            "LinearDodge" => BlendMode::LinearDodge,
            "Color" => BlendMode::Color,
            "Hue" => BlendMode::Hue,
            "Saturation" => BlendMode::Saturation,
            "Luminosity" => BlendMode::Luminosity,
            "StencilAlpha" => BlendMode::StencilAlpha,
            "StencilLuma" => BlendMode::StencilLuma,
            "SilhouetteAlpha" => BlendMode::SilhouetteAlpha,
            "SilhouetteLuma" => BlendMode::SilhouetteLuma,
            "Behind" => BlendMode::Behind,
            "AlphaAdd" => BlendMode::AlphaAdd,
            "LinearLight" => BlendMode::LinearLight,
            _ => return,
        };
        if let Some(id) = self.selected_layer_id.as_deref() {
            let selected = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == id && !layer.locked);
            if let Some(layer) = selected {
                if layer.blend_mode != mode {
                    layer.blend_mode = mode;
                    self.mark_project_changed();
                }
            }
        }
    }

    pub(crate) fn set_layer_track_matte(&mut self, key: &str) {
        use kagari_vfx::core::timeline::TrackMatteMode as Matte;
        let mode = match key {
            "None" => Matte::None,
            "AlphaMatte" => Matte::AlphaMatte,
            "AlphaMatteInverted" => Matte::AlphaMatteInverted,
            "LumaMatte" => Matte::LumaMatte,
            "LumaMatteInverted" => Matte::LumaMatteInverted,
            _ => return,
        };
        if let Some(id) = self.selected_layer_id.as_deref() {
            let selected = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == id && !layer.locked);
            if let Some(layer) = selected {
                if layer.track_matte != mode {
                    layer.track_matte = mode;
                    if layer.track_matte == Matte::None {
                        layer.track_matte_layer_id = None;
                    }
                    self.mark_project_changed();
                }
            }
        }
    }

    pub(crate) fn select_track_matte_source(&mut self, source_id_opt: Option<&str>) {
        if let (Some(layer_id), Some(source_id)) =
            (self.selected_layer_id.as_deref(), source_id_opt)
        {
            if layer_id != source_id {
                let selected = self
                    .project_model
                    .active_composition_mut()
                    .layers
                    .iter_mut()
                    .find(|layer| layer.id == layer_id && !layer.locked);
                if let Some(layer) = selected {
                    layer.track_matte_layer_id = Some(source_id.to_owned());
                    self.mark_project_changed();
                }
            }
        }
    }

    pub(crate) fn clear_track_matte_source(&mut self) {
        if let Some(layer_id) = self.selected_layer_id.as_deref() {
            let selected = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == layer_id && !layer.locked);
            if let Some(layer) = selected {
                if layer.track_matte_layer_id.take().is_some() {
                    self.mark_project_changed();
                }
            }
        }
    }
}
