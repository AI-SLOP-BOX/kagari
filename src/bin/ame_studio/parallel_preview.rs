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
            let local_frame = frame.saturating_sub(layer.in_frame).min(frame_count.saturating_sub(1));
            let dir = std::path::Path::new(frames_dir);
            let candidate_png = dir.join(format!("frame_{:06}.png", local_frame.saturating_add(1)));
            if candidate_png.is_file() {
                frame_paths.push(candidate_png);
            } else {
                let candidate_jpg =
                    dir.join(format!("frame_{:06}.jpg", local_frame.saturating_add(1)));
                if candidate_jpg.is_file() {
                    frame_paths.push(candidate_jpg);
                }
            }
        }
    }

    if frame_paths.len() < 2 {
        return;
    }

    // Touch OS page cache / decode headers in parallel across active 4K video layers.
    frame_paths.par_iter().for_each(|path| {
        let _ = std::fs::read(path);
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
