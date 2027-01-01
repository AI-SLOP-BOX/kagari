use super::*;

impl KagariStudio {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_asset_preview_canvas(
        &mut self,
        scene: &mut Scene,
        _bounds: &CanvasBounds,
        _context: &mut CanvasContext<'_>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        if self.update_audio_waveforms(&[]) {
            self.sync_bindings_logged();
        }
        let bounds_rect = Rect::new(x, y, x + width, y + height);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(10, 11, 13),
            None,
            &bounds_rect,
        );
        let selected = self.selected_project_asset_id.as_deref().and_then(|id| {
            self.project_model
                .assets
                .iter()
                .find(|item| item.id == id)
                .map(|item| (item.id.clone(), item.item_type.clone()))
        });
        let selected_render_key = selected.as_ref().and_then(|(asset_id, item_type)| {
            use kagari_vfx::core::timeline::ProjectItemType;
            match item_type {
                ProjectItemType::Image { path, .. } => {
                    Some(asset_image_preview_cache_key(asset_id, path))
                }
                ProjectItemType::Video { path, .. } => {
                    find_video_preview_frame(&self.project_model.compositions, path).map(|frame| {
                        asset_image_preview_cache_key(asset_id, &frame.to_string_lossy())
                    })
                }
                ProjectItemType::Model3D { path } => Some(model_preview_cache_key(path)),
                ProjectItemType::Composition { comp_idx } => {
                    Some(composition_asset_preview_cache_key(
                        asset_id,
                        self.preview_revision,
                        self.project_model.compositions.get(*comp_idx),
                    ))
                }
                _ => None,
            }
        });
        // The grid shares this queue with the selected asset preview.
        if !self.project_asset_grid_mode {
            self.asset_render_preview_pending
                .retain(|key, _| selected_render_key.as_ref() == Some(key));
        }
        if self.update_asset_preview_results() {
            self.sync_bindings_logged();
        }
        if let Some((asset_id, item_type)) = selected {
            use kagari_vfx::core::timeline::ProjectItemType;
            match item_type {
                ProjectItemType::Audio { path, .. } => {
                    self.asset_preview_image = None;
                    self.asset_preview_failed_asset_id = None;
                    if self.show_audio_peaks {
                        if let Some(waveform) = self.waveform_cache.get(&path) {
                            draw_asset_waveform(scene, x, y, width, height, waveform);
                        }
                    }
                }
                ProjectItemType::Model3D { path } => {
                    let cache_key = model_preview_cache_key(&path);
                    match self.asset_render_preview_cache.get(&cache_key) {
                        Some(Some(preview)) => {
                            let image = vello::peniko::ImageData {
                                data: vello::peniko::Blob::new(preview.pixels.clone()),
                                format: vello::peniko::ImageFormat::Rgba8,
                                alpha_type: vello::peniko::ImageAlphaType::Alpha,
                                width: preview.width,
                                height: preview.height,
                            };
                            self.asset_preview_image = Some((cache_key, Some(image)));
                            self.asset_preview_failed_asset_id = None;
                        }
                        Some(None) => {
                            self.asset_preview_image = Some((cache_key, None));
                            self.asset_preview_failed_asset_id = Some(asset_id.clone());
                        }
                        None => {
                            self.asset_preview_image = Some((cache_key.clone(), None));
                            self.asset_preview_failed_asset_id =
                                self.asset_preview_worker_failed.then(|| asset_id.clone());
                            if self.asset_preview_worker_failed {
                                self.asset_render_preview_cache.insert(cache_key, None);
                            } else if !self.asset_render_preview_requested.contains(&cache_key)
                                && !self.asset_render_preview_pending.contains_key(&cache_key)
                            {
                                let job = AssetPreviewJob::Model3D(path);
                                if self
                                    .asset_render_preview_request_tx
                                    .try_send((cache_key.clone(), job.clone()))
                                    .is_ok()
                                {
                                    self.asset_render_preview_requested.insert(cache_key);
                                } else {
                                    self.asset_render_preview_pending.insert(cache_key, job);
                                }
                            }
                        }
                    }
                }
                ProjectItemType::Solid { color } => {
                    let rgba =
                        color.map(|component| (component.clamp(0.0, 1.0) * 255.0).round() as u8);
                    let cache_key = format!(
                        "solid:{asset_id}:{}:{}:{}:{}",
                        rgba[0], rgba[1], rgba[2], rgba[3]
                    );
                    let needs_refresh = self
                        .asset_preview_image
                        .as_ref()
                        .is_none_or(|(key, _)| key != &cache_key);
                    if needs_refresh {
                        let pixels = rgba.repeat(160 * 90);
                        let image = vello::peniko::ImageData {
                            data: vello::peniko::Blob::new(std::sync::Arc::new(pixels)),
                            format: vello::peniko::ImageFormat::Rgba8,
                            alpha_type: vello::peniko::ImageAlphaType::Alpha,
                            width: 160,
                            height: 90,
                        };
                        self.asset_preview_image = Some((cache_key, Some(image)));
                        self.asset_preview_failed_asset_id = None;
                    }
                }
                ProjectItemType::Composition { comp_idx } => {
                    let cache_key = composition_asset_preview_cache_key(
                        &asset_id,
                        self.preview_revision,
                        self.project_model.compositions.get(comp_idx),
                    );
                    match self.asset_render_preview_cache.get(&cache_key) {
                        Some(Some(preview)) => {
                            let image = vello::peniko::ImageData {
                                data: vello::peniko::Blob::new(preview.pixels.clone()),
                                format: vello::peniko::ImageFormat::Rgba8,
                                alpha_type: vello::peniko::ImageAlphaType::Alpha,
                                width: preview.width,
                                height: preview.height,
                            };
                            self.asset_preview_image = Some((cache_key, Some(image)));
                            self.asset_preview_failed_asset_id = None;
                        }
                        Some(None) => {
                            self.asset_preview_image = Some((cache_key, None));
                            self.asset_preview_failed_asset_id = Some(asset_id.clone());
                        }
                        None => {
                            self.asset_preview_image = Some((cache_key.clone(), None));
                            self.asset_preview_failed_asset_id =
                                self.asset_preview_worker_failed.then(|| asset_id.clone());
                            if self.asset_preview_worker_failed {
                                self.asset_render_preview_cache.insert(cache_key, None);
                            } else if !self.asset_render_preview_requested.contains(&cache_key)
                                && !self.asset_render_preview_pending.contains_key(&cache_key)
                            {
                                if let Some(composition) =
                                    self.project_model.compositions.get(comp_idx).cloned()
                                {
                                    let job = AssetPreviewJob::Composition(Box::new(composition));
                                    if self
                                        .asset_render_preview_request_tx
                                        .try_send((cache_key.clone(), job.clone()))
                                        .is_ok()
                                    {
                                        self.asset_render_preview_requested.insert(cache_key);
                                    } else {
                                        self.asset_render_preview_pending.insert(cache_key, job);
                                    }
                                } else {
                                    self.asset_preview_failed_asset_id = Some(asset_id.clone());
                                }
                            }
                        }
                    }
                }
                item_type => {
                    let path = match item_type {
                        ProjectItemType::Image { path, .. } => Some(std::path::PathBuf::from(path)),
                        ProjectItemType::Video { path, .. } => {
                            find_video_preview_frame(&self.project_model.compositions, &path)
                        }
                        _ => None,
                    };
                    if let Some(path) = path {
                        let path = path.to_string_lossy().into_owned();
                        let cache_key = asset_image_preview_cache_key(&asset_id, &path);
                        match self.asset_render_preview_cache.get(&cache_key) {
                            Some(Some(preview)) => {
                                let image = vello::peniko::ImageData {
                                    data: vello::peniko::Blob::new(preview.pixels.clone()),
                                    format: vello::peniko::ImageFormat::Rgba8,
                                    alpha_type: vello::peniko::ImageAlphaType::Alpha,
                                    width: preview.width,
                                    height: preview.height,
                                };
                                self.asset_preview_image = Some((cache_key, Some(image)));
                                self.asset_preview_failed_asset_id = None;
                            }
                            Some(None) => {
                                self.asset_preview_image = Some((cache_key, None));
                                self.asset_preview_failed_asset_id = Some(asset_id.clone());
                            }
                            None => {
                                self.asset_preview_image = Some((cache_key.clone(), None));
                                self.asset_preview_failed_asset_id =
                                    self.asset_preview_worker_failed.then(|| asset_id.clone());
                                if self.asset_preview_worker_failed {
                                    self.asset_render_preview_cache.insert(cache_key, None);
                                } else if !self.asset_render_preview_requested.contains(&cache_key)
                                    && !self.asset_render_preview_pending.contains_key(&cache_key)
                                {
                                    let job = AssetPreviewJob::Image(path);
                                    if self
                                        .asset_render_preview_request_tx
                                        .try_send((cache_key.clone(), job.clone()))
                                        .is_ok()
                                    {
                                        self.asset_render_preview_requested.insert(cache_key);
                                    } else {
                                        self.asset_render_preview_pending.insert(cache_key, job);
                                    }
                                }
                            }
                        }
                    } else {
                        self.asset_preview_image = None;
                        self.asset_preview_failed_asset_id = None;
                    }
                }
            }
        } else {
            self.asset_preview_image = None;
            self.asset_preview_failed_asset_id = None;
        }
        if let Some((_, Some(image))) = &self.asset_preview_image {
            let fit = ((width - 24.0).max(1.0) / f64::from(image.width.max(1)))
                .min((height - 24.0).max(1.0) / f64::from(image.height.max(1)));
            let draw_width = f64::from(image.width) * fit;
            let draw_height = f64::from(image.height) * fit;
            let left = x + (width - draw_width) * 0.5;
            let top = y + (height - draw_height) * 0.5;
            scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &bounds_rect);
            scene.draw_image(image, Affine::translate((left, top)) * Affine::scale(fit));
            scene.pop_layer();
            scene.stroke(
                &Stroke::new(1.0),
                Affine::IDENTITY,
                Color::from_rgb8(56, 62, 69),
                None,
                &Rect::new(left, top, left + draw_width, top + draw_height),
            );
        }
    }
}
