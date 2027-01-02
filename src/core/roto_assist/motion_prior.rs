use crate::core::roto_brush_engine::filter::squared_distance_transform_1d_into;
use crate::core::roto_brush_engine::{RotoStroke, RotoStrokeType};

const ROTO_MOTION_PRIOR_MARGIN_RATIO: f32 = 0.005;

pub(super) fn try_filled_vec<T: Clone>(len: usize, value: T) -> Option<Vec<T>> {
    let mut values = Vec::new();
    values.try_reserve_exact(len).ok()?;
    values.resize(len, value);
    Some(values)
}

pub(super) fn roto_motion_prior_margin(width: u32, height: u32) -> u32 {
    ((width.max(height) as f32 * ROTO_MOTION_PRIOR_MARGIN_RATIO).ceil() as u32).max(2)
}

#[cfg(test)]
pub(super) fn constrain_matte_to_dilated_boundary(
    matte: &mut [u8],
    width: u32,
    height: u32,
    boundary: &[[f32; 2]],
    margin: u32,
    correction_strokes: &[RotoStroke],
) -> bool {
    constrain_matte_to_dilated_boundary_cancellable(
        matte,
        width,
        height,
        boundary,
        margin,
        correction_strokes,
        &mut || false,
    )
}

pub(super) fn constrain_matte_to_dilated_boundary_cancellable(
    matte: &mut [u8],
    width: u32,
    height: u32,
    boundary: &[[f32; 2]],
    margin: u32,
    correction_strokes: &[RotoStroke],
    is_cancelled: &mut impl FnMut() -> bool,
) -> bool {
    if is_cancelled() {
        return false;
    }
    let Some(pixel_count) = (width as usize).checked_mul(height as usize) else {
        return false;
    };
    if width == 0
        || height == 0
        || matte.len() != pixel_count
        || boundary.len() < 3
        || boundary
            .iter()
            .flatten()
            .any(|coordinate| !coordinate.is_finite())
    {
        return false;
    }

    let w = width as usize;
    let h = height as usize;
    let Some(mut inside) = try_filled_vec(pixel_count, 0u8) else {
        return false;
    };
    let mut intersections = Vec::new();
    if intersections.try_reserve_exact(boundary.len()).is_err() {
        return false;
    }
    for y in 0..h {
        if is_cancelled() {
            return false;
        }
        intersections.clear();
        let scan_y = y as f32 + 0.5;
        for (index, point) in boundary.iter().enumerate() {
            let next = boundary[(index + 1) % boundary.len()];
            if (point[1] > scan_y) != (next[1] > scan_y) {
                let x =
                    point[0] + (scan_y - point[1]) * (next[0] - point[0]) / (next[1] - point[1]);
                if x.is_finite() {
                    intersections.push(x);
                }
            }
        }
        intersections.sort_by(f32::total_cmp);
        for pair in intersections.as_chunks::<2>().0 {
            let left = (pair[0].ceil() as i64).clamp(0, width as i64) as usize;
            let right = (pair[1].ceil() as i64).clamp(0, width as i64) as usize;
            if left < right {
                inside[y * w + left..y * w + right].fill(1);
            }
        }
    }

    let foreground_correction_count = correction_strokes
        .iter()
        .filter(|stroke| stroke.stroke_type == RotoStrokeType::Foreground)
        .count();
    let mut foreground_corrections = Vec::new();
    if foreground_corrections
        .try_reserve_exact(foreground_correction_count)
        .is_err()
    {
        return false;
    }
    foreground_corrections.extend(
        correction_strokes
            .iter()
            .filter(|stroke| stroke.stroke_type == RotoStrokeType::Foreground)
            .cloned(),
    );
    let correction_support = if !foreground_corrections.is_empty() {
        let Some(mut correction_support) = try_filled_vec(pixel_count, 0u8) else {
            return false;
        };
        if crate::core::roto_brush_engine::matte::apply_stroke_constraints(
            &mut correction_support,
            width,
            height,
            &foreground_corrections,
            is_cancelled,
        )
        .is_none()
        {
            return false;
        }
        Some(correction_support)
    } else {
        None
    };

    let radius = margin.min(width.max(height)) as f32;
    let radius_squared = radius * radius;
    let max_dimension = w.max(h);
    let Some(mut line_input) = try_filled_vec(max_dimension, f32::INFINITY) else {
        return false;
    };
    let Some(mut line_output) = try_filled_vec(max_dimension, f32::INFINITY) else {
        return false;
    };
    let Some(mut sites) = try_filled_vec(max_dimension, 0usize) else {
        return false;
    };
    let Some(boundary_count) = max_dimension.checked_add(1) else {
        return false;
    };
    let Some(mut boundaries) = try_filled_vec(boundary_count, 0.0f64) else {
        return false;
    };
    let Some(mut squared_distances) = try_filled_vec(pixel_count, f32::INFINITY) else {
        return false;
    };
    for y in 0..h {
        if is_cancelled() {
            return false;
        }
        for x in 0..w {
            line_input[x] = if inside[y * w + x] > 0 {
                0.0
            } else {
                f32::INFINITY
            };
        }
        squared_distance_transform_1d_into(
            &line_input[..w],
            &mut squared_distances[y * w..(y + 1) * w],
            &mut sites[..w],
            &mut boundaries[..=w],
        );
    }
    drop(inside);

    for x in 0..w {
        if is_cancelled() {
            return false;
        }
        for y in 0..h {
            line_input[y] = squared_distances[y * w + x];
        }
        squared_distance_transform_1d_into(
            &line_input[..h],
            &mut line_output[..h],
            &mut sites[..h],
            &mut boundaries[..=h],
        );
        for (y, &distance_squared) in line_output[..h].iter().enumerate() {
            let index = y * w + x;
            let prior_allows = distance_squared <= radius_squared;
            let correction_allows = correction_support
                .as_ref()
                .is_some_and(|support| support[index] > 0);
            if !prior_allows && !correction_allows {
                matte[index] = 0;
            }
        }
    }
    true
}

fn median_f32(values: &mut [f32]) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1] + values[mid]) * 0.5)
    }
}

pub(super) fn warp_points_with_flow_consensus(
    points: &[[f32; 2]],
    flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    reverse_flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    width: u32,
    height: u32,
    fallback_flow: Option<[f32; 2]>,
) -> (Vec<[f32; 2]>, Option<[f32; 2]>) {
    if width == 0
        || height == 0
        || flow.width == 0
        || flow.height == 0
        || reverse_flow.width != flow.width
        || reverse_flow.height != flow.height
    {
        return (points.to_vec(), fallback_flow);
    }
    let scale_x = width as f32 / flow.width as f32;
    let scale_y = height as f32 / flow.height as f32;
    let mut reliable_dx = Vec::new();
    let mut reliable_dy = Vec::new();
    let mut candidates = Vec::with_capacity(points.len());
    for point in points {
        let forward =
            super::warp_helpers::sample_dense_flow(flow, point[0], point[1], width, height);
        let dx = forward[0] * scale_x;
        let dy = forward[1] * scale_y;
        let mapped = [point[0] + dx, point[1] + dy];
        let backward = super::warp_helpers::sample_dense_flow(
            reverse_flow,
            mapped[0],
            mapped[1],
            width,
            height,
        );
        let round_trip_error = (forward[0] + backward[0]).hypot(forward[1] + backward[1]);
        let tolerance = 1.5 + forward[0].hypot(forward[1]) * 0.5;
        let reliable = round_trip_error.is_finite()
            && round_trip_error <= tolerance
            && dx.is_finite()
            && dy.is_finite();
        if reliable {
            reliable_dx.push(dx);
            reliable_dy.push(dy);
            candidates.push(Some(mapped));
        } else {
            candidates.push(None);
        }
    }
    // Vertex samples sit on the boundary, which often straddles the subject
    // edge or open background; their median under-reports the subject's own
    // motion (a small moving subject against a dominant static background can
    // collapse the consensus to ~0 and strand the matte). Sample the flow over
    // the polygon interior instead: interior cells move with the subject, so
    // their median is a much stronger rigid-motion consensus.
    let interior_consensus = polygon_interior_flow_consensus(
        points,
        flow,
        reverse_flow,
        width,
        height,
        scale_x,
        scale_y,
        fallback_flow,
    );
    let consensus = interior_consensus.or_else(|| {
        match (median_f32(&mut reliable_dx), median_f32(&mut reliable_dy)) {
            (Some(dx), Some(dy)) => Some([dx, dy]),
            _ => fallback_flow,
        }
    });
    if let Some([cdx, cdy]) = interior_consensus {
        // Rigid consensus warp: the re-segmentation pass reshapes the boundary
        // every frame anyway, so translating the whole polygon by the
        // subject-interior motion is more robust than trusting per-vertex
        // flow on edge vertices.
        let warped = points
            .iter()
            .map(|point| {
                [
                    (point[0] + cdx).clamp(0.0, width as f32),
                    (point[1] + cdy).clamp(0.0, height as f32),
                ]
            })
            .collect();
        return (warped, consensus);
    }
    let warped = points
        .iter()
        .zip(candidates)
        .map(|(point, mapped)| match (mapped, consensus) {
            (Some(pos), _) => pos,
            (None, Some([dx, dy])) => [
                (point[0] + dx).clamp(0.0, width as f32),
                (point[1] + dy).clamp(0.0, height as f32),
            ],
            (None, None) => *point,
        })
        .collect();
    (warped, consensus)
}

/// Median forward flow over reliable samples inside the polygon interior.
/// Returns `None` when too few interior samples are reliable (tiny or
/// degenerate polygons keep the previous behaviour).
#[allow(clippy::too_many_arguments)]
fn polygon_interior_flow_consensus(
    points: &[[f32; 2]],
    flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    reverse_flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    width: u32,
    height: u32,
    scale_x: f32,
    scale_y: f32,
    preferred_velocity: Option<[f32; 2]>,
) -> Option<[f32; 2]> {
    if points.len() < 3 || flow.width == 0 || flow.height == 0 {
        return None;
    }
    let mut samples_x = Vec::new();
    let mut samples_y = Vec::new();
    for gy in 0..flow.height {
        let py = (gy as f32 + 0.5) * height as f32 / flow.height as f32;
        for gx in 0..flow.width {
            let px = (gx as f32 + 0.5) * width as f32 / flow.width as f32;
            if !point_in_polygon(points, px, py) {
                continue;
            }
            let forward = flow.get(gx, gy);
            let backward = reverse_flow.get(gx, gy);
            let round_trip_error = (forward[0] + backward[0]).hypot(forward[1] + backward[1]);
            let tolerance = 1.5 + forward[0].hypot(forward[1]) * 0.5;
            if round_trip_error.is_finite() && round_trip_error <= tolerance {
                // Flow vectors are in flow-grid pixels; convert to full-res.
                samples_x.push(forward[0] * scale_x);
                samples_y.push(forward[1] * scale_y);
            }
        }
    }
    if samples_x.len() < 8 {
        return None;
    }
    // During a crossing the interior mixture contains two motion clusters
    // (subject and occluder). Prefer the cluster that agrees with the
    // subject's established velocity; a raw median over both is meaningless.
    if let Some([vx, vy]) = preferred_velocity {
        let speed_sq = vx * vx + vy * vy;
        if speed_sq >= 0.25 {
            let mut agreeing_x = Vec::new();
            let mut agreeing_y = Vec::new();
            for (&fx, &fy) in samples_x.iter().zip(&samples_y) {
                if fx * vx + fy * vy > 0.0 {
                    agreeing_x.push(fx);
                    agreeing_y.push(fy);
                }
            }
            if agreeing_x.len() >= 8 {
                samples_x = agreeing_x;
                samples_y = agreeing_y;
            }
        }
    }
    match (median_f32(&mut samples_x), median_f32(&mut samples_y)) {
        (Some(dx), Some(dy)) if dx.is_finite() && dy.is_finite() => Some([dx, dy]),
        _ => None,
    }
}

pub(super) fn point_in_polygon_pub(polygon: &[[f32; 2]], x: f32, y: f32) -> bool {
    point_in_polygon(polygon, x, y)
}

fn point_in_polygon(polygon: &[[f32; 2]], x: f32, y: f32) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut prev = polygon.len() - 1;
    for curr in 0..polygon.len() {
        let a = polygon[curr];
        let b = polygon[prev];
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        prev = curr;
    }
    inside
}

pub(super) fn rgb_at_public(
    pixels: &[u8],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
) -> Option<[u8; 3]> {
    rgb_at(pixels, width, height, x, y)
}

fn rgb_at(pixels: &[u8], width: u32, height: u32, x: f32, y: f32) -> Option<[u8; 3]> {
    if width == 0 || height == 0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let px = (x.round() as i64).clamp(0, width as i64 - 1) as usize;
    let py = (y.round() as i64).clamp(0, height as i64 - 1) as usize;
    let idx = (py * width as usize + px) * 4;
    let rgb = pixels.get(idx..idx + 3)?;
    Some([rgb[0], rgb[1], rgb[2]])
}

pub(super) fn sample_anchor_foreground_palette(
    pixels: &[u8],
    width: u32,
    height: u32,
    boundary: &[[f32; 2]],
    strokes: &[RotoStroke],
) -> Vec<[u8; 3]> {
    let mut palette = Vec::new();
    for stroke in strokes
        .iter()
        .filter(|s| s.stroke_type == RotoStrokeType::Foreground)
    {
        for pt in &stroke.points {
            if let Some(rgb) = rgb_at(pixels, width, height, pt[0], pt[1]) {
                if !palette.contains(&rgb) {
                    palette.push(rgb);
                }
            }
        }
    }
    if boundary.len() >= 3 && palette.len() < 48 {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for pt in boundary {
            min_x = min_x.min(pt[0]);
            max_x = max_x.max(pt[0]);
            min_y = min_y.min(pt[1]);
            max_y = max_y.max(pt[1]);
        }
        let step_x = ((max_x - min_x) / 6.0).max(1.0);
        let step_y = ((max_y - min_y) / 6.0).max(1.0);
        let mut y = min_y + step_y * 0.5;
        while y < max_y && palette.len() < 48 {
            let mut x = min_x + step_x * 0.5;
            while x < max_x && palette.len() < 48 {
                if point_in_polygon(boundary, x, y) {
                    if let Some(rgb) = rgb_at(pixels, width, height, x, y) {
                        if !palette.contains(&rgb) {
                            palette.push(rgb);
                        }
                    }
                }
                x += step_x;
            }
            y += step_y;
        }
    }
    palette
}

pub(super) fn filter_occluded_propagated_strokes(
    strokes: &[RotoStroke],
    pixels: &[u8],
    width: u32,
    height: u32,
    boundary: &[[f32; 2]],
    palette: &[[u8; 3]],
    max_rgb_distance: f32,
) -> Vec<RotoStroke> {
    if palette.is_empty() {
        return strokes.to_vec();
    }
    let max_dist_sq = max_rgb_distance * max_rgb_distance;
    let mut filtered = Vec::with_capacity(strokes.len());
    for stroke in strokes {
        let mut kept_points = Vec::new();
        let mut kept_pressures = Vec::new();
        for (idx, &pt) in stroke.points.iter().enumerate() {
            let Some(rgb) = rgb_at(pixels, width, height, pt[0], pt[1]) else {
                continue;
            };
            let matches_palette = palette.iter().any(|&p| {
                let dr = rgb[0] as f32 - p[0] as f32;
                let dg = rgb[1] as f32 - p[1] as f32;
                let db = rgb[2] as f32 - p[2] as f32;
                dr * dr + dg * dg + db * db <= max_dist_sq
            });
            let keep = match stroke.stroke_type {
                RotoStrokeType::Foreground => matches_palette,
                RotoStrokeType::Background => {
                    !(point_in_polygon(boundary, pt[0], pt[1]) && matches_palette)
                }
            };
            if keep {
                kept_points.push(pt);
                if let Some(&pressure) = stroke.pressures.get(idx) {
                    kept_pressures.push(pressure);
                }
            }
        }
        if !kept_points.is_empty() {
            let mut next = stroke.clone();
            next.points = kept_points;
            next.pressures = kept_pressures;
            filtered.push(next);
        }
    }
    filtered
}

pub(super) fn polygon_centroid(polygon: &[[f32; 2]]) -> Option<[f32; 2]> {
    if polygon.is_empty() {
        return None;
    }
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    for &[x, y] in polygon {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        sx += x;
        sy += y;
    }
    let inv = 1.0 / polygon.len() as f32;
    Some([sx * inv, sy * inv])
}

pub(super) fn translate_polygon(
    polygon: &[[f32; 2]],
    delta: [f32; 2],
    width: u32,
    height: u32,
) -> Vec<[f32; 2]> {
    polygon
        .iter()
        .map(|&[x, y]| {
            [
                (x + delta[0]).clamp(0.0, width as f32),
                (y + delta[1]).clamp(0.0, height as f32),
            ]
        })
        .collect()
}

pub(super) fn ensure_foreground_seed_in_boundary(
    strokes: &mut [RotoStroke],
    boundary: &[[f32; 2]],
    pixels: &[u8],
    width: u32,
    height: u32,
    palette: &[[u8; 3]],
    max_rgb_distance: f32,
) {
    let Some([cx, cy]) = polygon_centroid(boundary) else {
        return;
    };
    if !point_in_polygon(boundary, cx, cy) {
        return;
    }
    let Some(rgb) = rgb_at(pixels, width, height, cx, cy) else {
        return;
    };
    let max_dist_sq = max_rgb_distance * max_rgb_distance;
    let matches = palette.is_empty()
        || palette.iter().any(|&p| {
            let dr = rgb[0] as f32 - p[0] as f32;
            let dg = rgb[1] as f32 - p[1] as f32;
            let db = rgb[2] as f32 - p[2] as f32;
            dr * dr + dg * dg + db * db <= max_dist_sq
        });
    if !matches {
        return;
    }
    for stroke in strokes.iter_mut() {
        if stroke.stroke_type == RotoStrokeType::Foreground && stroke.frame.is_none() {
            stroke.points = vec![[cx, cy]];
            stroke.pressures.clear();
            return;
        }
    }
}
