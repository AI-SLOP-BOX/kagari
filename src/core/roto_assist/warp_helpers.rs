//! Geometry and stroke helpers shared by the Roto optical-flow bake:
//! foreground seed reconstruction, stroke warping, re-segmentation,
//! plausibility gates, polygon resampling, and flow sampling.

use super::flow_bake::{ROTO_MAX_CORRECTED_AREA_RATIO, ROTO_MAX_RESEGMENT_AREA_RATIO};
use super::motion_prior::{
    constrain_matte_to_dilated_boundary_cancellable, roto_motion_prior_margin, try_filled_vec,
};
use super::segmentation::{retain_component_at_seed, trace_contour_to_polygon};
use crate::core::roto_brush_engine::RotoStrokeType;

/// Builds foreground seed strokes from a grid of boundary-interior points
/// whose color matches the anchor foreground palette. Used after occlusion
/// riding, where a single centroid seed loses full-body color coverage.
pub(super) fn seed_strokes_from_palette(
    boundary: &[[f32; 2]],
    pixels: &[u8],
    width: u32,
    height: u32,
    palette: &[[u8; 3]],
    max_rgb_distance: f32,
) -> Vec<crate::core::roto_brush_engine::RotoStroke> {
    use crate::core::roto_brush_engine::RotoStrokeType;
    if palette.is_empty() || boundary.len() < 3 {
        return Vec::new();
    }
    let (mut min_x, mut max_x, mut min_y, mut max_y) =
        (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
    for p in boundary {
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let max_dist_sq = max_rgb_distance * max_rgb_distance;
    let mut points = Vec::new();
    let step = 4.0f32;
    let mut y = min_y + step * 0.5;
    while y < max_y {
        let mut x = min_x + step * 0.5;
        while x < max_x {
            if super::motion_prior::point_in_polygon_pub(boundary, x, y) {
                if let Some(rgb) = super::motion_prior::rgb_at_public(pixels, width, height, x, y) {
                    let matched = palette.iter().any(|p| {
                        let dr = rgb[0] as f32 - p[0] as f32;
                        let dg = rgb[1] as f32 - p[1] as f32;
                        let db = rgb[2] as f32 - p[2] as f32;
                        dr * dr + dg * dg + db * db <= max_dist_sq
                    });
                    if matched {
                        points.push([x, y]);
                    }
                }
            }
            x += step;
        }
        y += step;
    }
    if points.is_empty() {
        return Vec::new();
    }
    vec![crate::core::roto_brush_engine::RotoStroke {
        stroke_type: RotoStrokeType::Foreground,
        points,
        pressures: Vec::new(),
        radius: 4.0,
        frame: None,
    }]
}

pub(crate) fn warp_roto_strokes(
    strokes: &[crate::core::roto_brush_engine::RotoStroke],
    flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    reverse_flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    width: u32,
    height: u32,
    foreground_consensus: Option<[f32; 2]>,
) -> Vec<crate::core::roto_brush_engine::RotoStroke> {
    strokes
        .iter()
        .cloned()
        .map(|mut stroke| {
            // Foreground strokes carry the subject's identity. During a
            // crossing their points can land on the occluder, whose own
            // (reliable, opposite) flow then hijacks the seed and drags the
            // matte off the subject. Translate them rigidly with the
            // subject's consensus motion instead of trusting local flow.
            if stroke.stroke_type == crate::core::roto_brush_engine::RotoStrokeType::Foreground {
                if let Some([dx, dy]) = foreground_consensus {
                    stroke.points = stroke
                        .points
                        .iter()
                        .map(|point| {
                            [
                                (point[0] + dx).clamp(0.0, width as f32),
                                (point[1] + dy).clamp(0.0, height as f32),
                            ]
                        })
                        .collect();
                    stroke.frame = None;
                    return stroke;
                }
            }
            let fallback = match stroke.stroke_type {
                crate::core::roto_brush_engine::RotoStrokeType::Foreground => foreground_consensus,
                crate::core::roto_brush_engine::RotoStrokeType::Background => None,
            };
            stroke.points = super::motion_prior::warp_points_with_flow_consensus(
                &stroke.points,
                flow,
                reverse_flow,
                width,
                height,
                fallback,
            )
            .0;
            stroke.frame = None;
            stroke
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resegment_propagated_boundary(
    pixels: &[u8],
    width: u32,
    height: u32,
    previous_boundary: &[[f32; 2]],
    strokes: &[crate::core::roto_brush_engine::RotoStroke],
    correction_strokes: &[crate::core::roto_brush_engine::RotoStroke],
    settings: &crate::core::roto_brush_engine::RotoBrushSettings,
    is_cancelled: &mut impl FnMut() -> bool,
    margin_scale: u32,
) -> Option<Vec<[f32; 2]>> {
    if is_cancelled() {
        return None;
    }
    let has_user_correction = !correction_strokes.is_empty();
    let mut geometry_settings = settings.clone();
    geometry_settings.feather_radius = 0.0;
    let foreground_seed = latest_foreground_seed(strokes)?;
    let alpha = crate::core::roto_brush_engine::generate_rotobrush_matte_cancellable(
        pixels,
        width,
        height,
        strokes,
        &geometry_settings,
        &mut *is_cancelled,
    )?;
    if is_cancelled() {
        return None;
    }
    if width == 0 || height == 0 || alpha.len() != (width as usize).checked_mul(height as usize)? {
        return None;
    }
    let mut binary = alpha;
    for row in binary.chunks_exact_mut(width as usize) {
        if is_cancelled() {
            return None;
        }
        for value in row {
            *value = if *value >= 128 { 255 } else { 0 };
        }
    }
    if !constrain_matte_to_dilated_boundary_cancellable(
        &mut binary,
        width,
        height,
        previous_boundary,
        roto_motion_prior_margin(width, height).saturating_mul(margin_scale.max(1)),
        correction_strokes,
        &mut *is_cancelled,
    ) {
        return None;
    }
    if is_cancelled() {
        return None;
    }
    retain_component_at_seed(&mut binary, width, height, foreground_seed)?;

    let polygon = trace_contour_to_polygon(&binary, width, height, 1.5);
    if polygon.len() < 3 {
        return None;
    }
    let max_area_ratio = if has_user_correction {
        ROTO_MAX_CORRECTED_AREA_RATIO
    } else {
        ROTO_MAX_RESEGMENT_AREA_RATIO
    };
    if !is_plausible_resegment_area_with_limit(
        previous_boundary,
        &polygon,
        max_area_ratio,
        true,
    ) {
        let pa = polygon_area(previous_boundary);
        let ca = polygon_area(&polygon);
        return None;
    }
    Some(resample_closed_polygon(
        &polygon,
        previous_boundary.len().max(3),
    ))
}

pub(super) fn latest_foreground_seed(
    strokes: &[crate::core::roto_brush_engine::RotoStroke],
) -> Option<[f32; 2]> {
    strokes
        .iter()
        .rev()
        .filter(|stroke| {
            stroke.stroke_type == crate::core::roto_brush_engine::RotoStrokeType::Foreground
        })
        .find_map(|stroke| {
            stroke
                .points
                .iter()
                .copied()
                .find(|point| point.iter().all(|coordinate| coordinate.is_finite()))
        })
}

pub(super) fn is_plausible_resegment_area(previous: &[[f32; 2]], candidate: &[[f32; 2]]) -> bool {
    is_plausible_resegment_area_with_limit(
        previous,
        candidate,
        ROTO_MAX_RESEGMENT_AREA_RATIO,
        false,
    )
}

pub(super) fn is_plausible_resegment_area_with_limit(
    previous: &[[f32; 2]],
    candidate: &[[f32; 2]],
    max_ratio: f32,
    allow_shrink: bool,
) -> bool {
    let previous_area = polygon_area(previous);
    let candidate_area = polygon_area(candidate);
    if !previous_area.is_finite()
        || !candidate_area.is_finite()
        || previous_area <= f32::EPSILON
        || candidate_area <= f32::EPSILON
    {
        return false;
    }
    let ratio = candidate_area / previous_area;
    ratio <= max_ratio && (allow_shrink || ratio >= 1.0 / max_ratio)
}

pub(super) fn polygon_area(points: &[[f32; 2]]) -> f32 {
    if points.len() < 3 {
        return 0.0;
    }
    let twice_area: f32 = points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let next = points[(index + 1) % points.len()];
            point[0] * next[1] - next[0] * point[1]
        })
        .sum();
    twice_area.abs() * 0.5
}

pub(crate) fn resample_closed_polygon(points: &[[f32; 2]], count: usize) -> Vec<[f32; 2]> {
    if points.len() < 3 || count < 3 {
        return points.to_vec();
    }
    let lengths: Vec<f32> = (0..points.len())
        .map(|index| {
            let next = points[(index + 1) % points.len()];
            (next[0] - points[index][0]).hypot(next[1] - points[index][1])
        })
        .collect();
    let perimeter: f32 = lengths.iter().sum();
    if !perimeter.is_finite() || perimeter <= f32::EPSILON {
        return points[..count.min(points.len())].to_vec();
    }
    let mut output = Vec::with_capacity(count);
    let mut edge = 0;
    let mut edge_start = 0.0;
    for sample in 0..count {
        let distance = perimeter * sample as f32 / count as f32;
        while edge + 1 < lengths.len() && edge_start + lengths[edge] < distance {
            edge_start += lengths[edge];
            edge += 1;
        }
        let length = lengths[edge].max(f32::EPSILON);
        let amount = ((distance - edge_start) / length).clamp(0.0, 1.0);
        let a = points[edge];
        let b = points[(edge + 1) % points.len()];
        output.push([a[0] + (b[0] - a[0]) * amount, a[1] + (b[1] - a[1]) * amount]);
    }
    output
}

pub(super) fn downsample_rgba(
    source: &[u8],
    width: u32,
    height: u32,
    out_w: u32,
    out_h: u32,
    is_cancelled: &mut impl FnMut() -> bool,
) -> Option<Vec<u8>> {
    let source_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))?;
    let output_len = (out_w as usize)
        .checked_mul(out_h as usize)
        .and_then(|pixels| pixels.checked_mul(4))?;
    if width == 0 || height == 0 || out_w == 0 || out_h == 0 || source.len() != source_len {
        return None;
    }

    let mut output = try_filled_vec(output_len, 0u8)?;
    let scale_x = width as f64 / out_w as f64;
    let scale_y = height as f64 / out_h as f64;
    for y in 0..out_h {
        if is_cancelled() {
            return None;
        }
        let top = y as f64 * scale_y;
        let bottom = (y + 1) as f64 * scale_y;
        let first_y = top.floor() as u32;
        let last_y = bottom.ceil().min(height as f64) as u32;
        for x in 0..out_w {
            let left = x as f64 * scale_x;
            let right = (x + 1) as f64 * scale_x;
            let first_x = left.floor() as u32;
            let last_x = right.ceil().min(width as f64) as u32;
            let area = (right - left) * (bottom - top);
            let mut sums = [0.0f64; 4];
            for sy in first_y..last_y {
                let weight_y = (bottom.min(sy as f64 + 1.0) - top.max(sy as f64)).max(0.0);
                for sx in first_x..last_x {
                    let weight_x = (right.min(sx as f64 + 1.0) - left.max(sx as f64)).max(0.0);
                    let weight = weight_x * weight_y;
                    let src = (sy as usize * width as usize + sx as usize) * 4;
                    for channel in 0..4 {
                        sums[channel] += source[src + channel] as f64 * weight;
                    }
                }
            }
            let dst = ((y * out_w + x) * 4) as usize;
            for (channel, sum) in sums.into_iter().enumerate() {
                output[dst + channel] = (sum / area).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Some(output)
}

pub(crate) fn sample_dense_flow(
    flow: &crate::core::optical_flow_timewarp::DenseFlowField,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
) -> [f32; 2] {
    let fx = (x * flow.width as f32 / width as f32).clamp(0.0, flow.width.saturating_sub(1) as f32);
    let fy =
        (y * flow.height as f32 / height as f32).clamp(0.0, flow.height.saturating_sub(1) as f32);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(flow.width - 1);
    let y1 = (y0 + 1).min(flow.height - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let a = flow.get(x0, y0);
    let b = flow.get(x1, y0);
    let c = flow.get(x0, y1);
    let d = flow.get(x1, y1);
    [
        (a[0] * (1.0 - tx) + b[0] * tx) * (1.0 - ty) + (c[0] * (1.0 - tx) + d[0] * tx) * ty,
        (a[1] * (1.0 - tx) + b[1] * tx) * (1.0 - ty) + (c[1] * (1.0 - tx) + d[1] * tx) * ty,
    ]
}
