use super::*;

/// Per-drag exclusions for shared editorial snap point collection.
#[derive(Clone, Copy, Default)]
pub(crate) struct TimelineSnapOptions<'a> {
    pub(crate) current_frame: Option<u32>,
    pub(crate) playback_range: Option<(u32, u32)>,
    pub(crate) exclude_layer_edges: Option<&'a str>,
    pub(crate) exclude_layer_keys: Option<&'a str>,
    pub(crate) exclude_marker: Option<(Option<&'a str>, usize)>,
}

/// Collect every meaningful editorial frame in a composition: composition and
/// layer markers, playhead, work-area bounds, layer in/out, layer keyframes,
/// and camera keyframes. Shared so every timeline drag has the same snap feel.
pub(crate) fn timeline_snap_points(
    composition: &kagari_vfx::core::timeline::Composition,
    options: TimelineSnapOptions<'_>,
) -> Vec<u32> {
    let mut points = Vec::new();
    for (index, marker) in composition.markers.iter().enumerate() {
        if options.exclude_marker != Some((None, index)) {
            points.push(marker.frame);
        }
    }
    if let Some(frame) = options.current_frame {
        points.push(frame);
    }
    if let Some((start, end)) = options.playback_range {
        points.push(start);
        points.push(end);
    }
    for layer in &composition.layers {
        if options.exclude_layer_edges != Some(layer.id.as_str()) {
            points.push(layer.in_frame);
            points.push(layer.out_frame);
        }
        if options.exclude_layer_keys != Some(layer.id.as_str()) {
            points.extend(layer_keyframe_frames_for_composition(composition, layer));
        }
        for (index, marker) in layer.markers.iter().enumerate() {
            if options.exclude_marker != Some((Some(layer.id.as_str()), index)) {
                points.push(marker.frame);
            }
        }
    }
    for camera in &composition.cameras {
        points.extend(camera_keyframe_frames(camera));
    }
    points.sort_unstable();
    points.dedup();
    points
}

/// Nearest snap point within `snap_distance` of `target`, capped at `max_frame`.
pub(crate) fn nearest_timeline_snap(
    points: &[u32],
    target: u32,
    snap_distance: u32,
    max_frame: u32,
) -> Option<u32> {
    points
        .iter()
        .copied()
        .filter(|candidate| *candidate <= max_frame)
        .map(|candidate| (candidate, target.abs_diff(candidate)))
        .filter(|(_, distance)| *distance <= snap_distance)
        .min_by_key(|(_, distance)| *distance)
        .map(|(candidate, _)| candidate)
}
