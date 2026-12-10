use super::super::super::*;
use super::super::RenderKey;

impl WgpuRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_layer_mask_plan(
        &mut self,
        layer: &Layer,
        frame: u32,
        comp: &Composition,
        width: u32,
        height: u32,
        target_snapshot: bool,
        render_key: RenderKey,
    ) -> Option<Option<std::sync::Arc<crate::core::renderer::MaskRaster>>> {
        let mask_plan = if let Some((key, shapes)) = collect_mask_shapes(
            layer,
            frame,
            comp.fps,
            width,
            height,
            comp.width,
            comp.height,
        ) {
            let cached = self.mask_raster_cache.borrow_mut().get(key);
            if let Some(hit) = cached {
                Some(hit)
            } else {
                // Drop the short-lived borrow before the (possibly slow)
                // raster so we never hold the cache across heavy work.
                let Some(raster) = rasterize_from_shapes(&shapes, width, height) else {
                    log::error!(
                            "[WgpuRenderer] Could not rasterize layer mask within the allocation budget"
                        );
                    self.clear_target_after_mask_failure(target_snapshot, comp.background_color);
                    if target_snapshot {
                        self.last_snapshot_key = Some(render_key);
                    } else {
                        self.last_main_key = Some(render_key);
                    }
                    return None;
                };
                let raster = std::sync::Arc::new(raster);
                self.mask_raster_cache.borrow_mut().insert(raster.clone());
                Some(raster)
            }
        } else {
            None
        };
        Some(mask_plan)
    }
}
