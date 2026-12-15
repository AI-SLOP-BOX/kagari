/// Pre-warms decoded frames for multiple active video/image layers in parallel
/// before compositing so multi-4K layer stacks decode concurrently across CPU cores.
pub(crate) fn prefetch_active_video_layers_parallel(
    composition: &kagari_vfx::core::timeline::Composition,
    frame: u32,
) {
    use kagari_vfx::core::timeline::LayerType;
    use rayon::prelude::*;

    let mut frame_paths: Vec<std::path::PathBuf> = Vec::new();
    for layer in &composition.layers {
        if !layer.visible || frame < layer.in_frame || frame > layer.out_frame {
            continue;
        }
        if let LayerType::Video {
            frames_dir,
            frame_count,
            ..
        } = &layer.layer_type
        {
            if *frame_count == 0 || frames_dir.is_empty() {
                continue;
            }
            // On-demand streams have no frame files. The renderer chooses
            // their decode resolution after evaluating the layer transform.
            if kagari_vfx::core::video_decode::ondemand_dimensions(frames_dir).is_some() {
                continue;
            }
            let dir = std::path::Path::new(frames_dir);
            for lookahead in 0..=2u32 {
                let target_f = frame.saturating_add(lookahead);
                if target_f > layer.out_frame {
                    break;
                }
                let local_frame = target_f
                    .saturating_sub(layer.in_frame)
                    .min(frame_count.saturating_sub(1));
                let webp = dir.join(format!("frame_{:05}.webp", local_frame));
                if webp.is_file() {
                    frame_paths.push(webp);
                } else {
                    let png5 = dir.join(format!("frame_{:05}.png", local_frame));
                    if png5.is_file() {
                        frame_paths.push(png5);
                    } else {
                        let png6 =
                            dir.join(format!("frame_{:06}.png", local_frame.saturating_add(1)));
                        if png6.is_file() {
                            frame_paths.push(png6);
                        }
                    }
                }
            }
        }
    }

    if frame_paths.is_empty() {
        return;
    }

    frame_paths.sort_unstable();
    frame_paths.dedup();

    // Touch OS page cache and pre-warm decoded image cache in parallel across active 4K layers.
    frame_paths.par_iter().for_each(|path| {
        let _ = kagari_vfx::core::image_cache::load_image_shared(&path.to_string_lossy());
    });
}

/// Number of parallel background preview worker threads used for 4K composition scrubbing
/// and lookahead RAM preview caching.
pub(crate) fn viewport_preview_worker_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 4))
        .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_worker_count_is_at_least_two() {
        assert!(viewport_preview_worker_count() >= 2);
    }
}
