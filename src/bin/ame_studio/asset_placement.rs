use super::*;

impl KagariStudio {
    /// Keep source-space anchors independent of composition and preview scale.
    pub(crate) fn center_new_media(
        layer: &mut kagari_vfx::core::timeline::Layer,
        source: [u32; 2],
        canvas: [u32; 2],
        fill: bool,
    ) {
        use kagari_vfx::core::timeline::Animatable;
        let [width, height] = canvas.map(|v| v as f32);
        layer.transform.position = Animatable::new_constant([width * 0.5, height * 0.5]);
        if source.contains(&0) {
            return;
        }
        let [sw, sh] = source.map(|v| v as f32);
        layer.transform.anchor_point = Animatable::new_constant([sw * 0.5, sh * 0.5]);
        let scale = if fill {
            (width / sw).max(height / sh)
        } else {
            (width / sw).min(height / sh).min(1.0)
        } * 100.0;
        layer.transform.scale = Animatable::new_constant([scale; 2]);
    }

    pub(crate) fn place_project_asset(&mut self, item_id: &str, fill_image: bool) {
        self.place_project_asset_at(item_id, fill_image, None);
    }

    pub(crate) fn place_project_asset_at(
        &mut self,
        item_id: &str,
        fill_image: bool,
        start_frame: Option<u32>,
    ) {
        use kagari_vfx::core::timeline::{Layer, LayerType, ProjectItemType};
        let Some(item) = self
            .project_model
            .assets
            .iter()
            .find(|item| item.id == item_id)
            .cloned()
        else {
            return;
        };
        if item.is_media_missing() {
            self.asset_status = crate::ame_studio_rust_i18n::tr("素材が見つかりません。再リンクしてください。").to_owned();
            return;
        }
        if let ProjectItemType::Video { path, .. } = &item.item_type {
            self.start_video_import(std::path::PathBuf::from(path), None, None, false);
            return;
        }
        if let ProjectItemType::Composition { comp_idx } = &item.item_type {
            self.place_project_composition_asset(*comp_idx, item.name);
            return;
        }
        let composition = self.project_model.active_composition();
        let (width, height, duration) = (
            composition.width as f32,
            composition.height as f32,
            composition.duration_frames,
        );
        let id = format!(
            "ameui_asset_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default(),
        );
        let item_name = item.name.clone();
        let stored_image_dimensions = match &item.item_type {
            ProjectItemType::Image { width, height, .. } => (*width, *height),
            _ => (0, 0),
        };
        let layer_type = match item.item_type {
            ProjectItemType::Image { path, .. } => LayerType::Image { path },
            ProjectItemType::Model3D { path } => LayerType::Model3D { path },
            ProjectItemType::Audio { path, .. } => LayerType::Audio {
                path,
                volume: kagari_vfx::core::timeline::Animatable::new_constant(0.0),
            },
            ProjectItemType::Solid { color } => LayerType::Solid { color },
            ProjectItemType::Video { .. }
            | ProjectItemType::Composition { .. }
            | ProjectItemType::Folder { .. } => return,
        };
        let is_model = matches!(&layer_type, LayerType::Model3D { .. });
        let is_image = matches!(&layer_type, LayerType::Image { .. });
        let mut layer = Layer::new(id.clone(), item_name.clone(), layer_type, duration);
        if let Some(frame) = start_frame {
            let clamped = frame.min(duration.saturating_sub(1));
            layer.in_frame = clamped;
            layer.out_frame = duration.max(clamped + 1);
        }
        layer.is_3d = is_model;
        layer.transform.position =
            kagari_vfx::core::timeline::Animatable::new_constant([width * 0.5, height * 0.5]);
        if is_image {
            let image_dimensions = if stored_image_dimensions.0 > 0 && stored_image_dimensions.1 > 0
            {
                stored_image_dimensions
            } else if let LayerType::Image { path } = &layer.layer_type {
                kagari_vfx::core::image_cache::image_dimensions(path).unwrap_or((0, 0))
            } else {
                (0, 0)
            };
            Self::center_new_media(
                &mut layer,
                [image_dimensions.0, image_dimensions.1],
                [composition.width, composition.height],
                fill_image,
            );
        } else if matches!(layer.layer_type, LayerType::Solid { .. }) {
            layer.transform.anchor_point =
                kagari_vfx::core::timeline::Animatable::new_constant([width * 0.5, height * 0.5]);
        }
        self.project_model.active_composition_mut().add_layer(layer);
        self.select_layer_for_editing(Some(id));
        self.sync_selected_layer_controls();
        self.asset_status = format!("素材をシーンに配置しました: {}", item_name);
        self.mark_project_changed();
    }
}
