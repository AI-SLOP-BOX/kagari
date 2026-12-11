//! Layer mask evaluation for the software renderer.
//!
//! Covers [`CpuMaskEntry`] (pre-expanded mask polygons), polygon
//! offsetting, and per-pixel combined coverage with feathering.

use crate::core::mask::{point_in_polygon, MaskMode};

#[derive(Default)]
pub(crate) struct CpuMaskEntry {
    /// Vertices with mask expansion already applied (expanded once per
    /// layer render, never per pixel).
    pub(crate) vertices: Vec<[f32; 2]>,
    /// Bounds expanded by the feather radius for pixel-level early rejection.
    pub(crate) bounds: [f32; 4],
    pub(crate) feather: f32,
    pub(crate) opacity: f32,
    pub(crate) inverted: bool,
    pub(crate) mode: MaskMode,
}

pub(crate) fn polygon_bounds(vertices: &[[f32; 2]], padding: f32) -> [f32; 4] {
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for point in vertices
        .iter()
        .filter(|point| point.iter().all(|v| v.is_finite()))
    {
        bounds[0] = bounds[0].min(point[0]);
        bounds[1] = bounds[1].min(point[1]);
        bounds[2] = bounds[2].max(point[0]);
        bounds[3] = bounds[3].max(point[1]);
    }
    let padding = if padding.is_finite() {
        padding.max(0.0)
    } else {
        0.0
    };
    [
        bounds[0] - padding,
        bounds[1] - padding,
        bounds[2] + padding,
        bounds[3] + padding,
    ]
}

/// Offset a polygon's vertices along their outward normals by `expansion` pixels.
/// Positive expansion always grows the polygon regardless of vertex winding
/// (a previous version assumed one winding, silently inverting expansion
/// for the common TL,TR,BR,BL rect order).
pub(crate) fn offset_polygon_vertices(vertices: &[[f32; 2]], expansion: f32) -> Vec<[f32; 2]> {
    if vertices.len() < 3 || !expansion.is_finite() || expansion.abs() < 0.01 {
        return vertices.to_vec();
    }
    if vertices
        .iter()
        .any(|point| !point.iter().all(|value| value.is_finite()))
    {
        return vertices.to_vec();
    }
    // Signed area: > 0 means visually clockwise in y-down screen coords,
    // whose outward normal is RIGHT of the edge direction (flip of the
    // default left normal).
    let n = vertices.len();
    let mut area = 0.0f32;
    for i in 0..n {
        let p = vertices[i];
        let q = vertices[(i + 1) % n];
        area += p[0] * q[1] - q[0] * p[1];
    }
    let flip = area > 0.0;
    let mut result = Vec::with_capacity(n);
    for i in 0..n {
        let prev = vertices[(i + n - 1) % n];
        let curr = vertices[i];
        let next = vertices[(i + 1) % n];

        let e1 = [curr[0] - prev[0], curr[1] - prev[1]];
        let e2 = [next[0] - curr[0], next[1] - curr[1]];

        let len1 = (e1[0] * e1[0] + e1[1] * e1[1]).sqrt().max(1e-6);
        let len2 = (e2[0] * e2[0] + e2[1] * e2[1]).sqrt().max(1e-6);
        let (n1, n2) = if flip {
            ([e1[1] / len1, -e1[0] / len1], [e2[1] / len2, -e2[0] / len2])
        } else {
            ([-e1[1] / len1, e1[0] / len1], [-e2[1] / len2, e2[0] / len2])
        };

        let avg_n = [(n1[0] + n2[0]) * 0.5, (n1[1] + n2[1]) * 0.5];
        let avg_len = (avg_n[0] * avg_n[0] + avg_n[1] * avg_n[1]).sqrt().max(1e-6);
        let normal = [avg_n[0] / avg_len, avg_n[1] / avg_len];

        result.push([
            curr[0] + normal[0] * expansion,
            curr[1] + normal[1] * expansion,
        ]);
    }
    result
}

pub(crate) fn distance_to_polygon(px: f32, py: f32, verts: &[[f32; 2]]) -> f32 {
    let mut min_dist = f32::INFINITY;
    let n = verts.len();
    if n < 2 {
        return 0.0;
    }
    for i in 0..n {
        let p1 = verts[i];
        let p2 = verts[(i + 1) % n];

        let dx = p2[0] - p1[0];
        let dy = p2[1] - p1[1];
        let l2 = dx * dx + dy * dy;
        if l2 < 1e-5 {
            let d = ((px - p1[0]).powi(2) + (py - p1[1]).powi(2)).sqrt();
            min_dist = min_dist.min(d);
            continue;
        }
        let t = ((px - p1[0]) * dx + (py - p1[1]) * dy) / l2;
        let t = t.clamp(0.0, 1.0);
        let proj_x = p1[0] + t * dx;
        let proj_y = p1[1] + t * dy;
        let d = ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt();
        min_dist = min_dist.min(d);
    }
    min_dist
}

/// Compute combined mask coverage for a pixel using all enabled masks,
/// matching the GPU path's `combine_mask_shapes` semantics.
pub(crate) fn compute_combined_mask_coverage(px: f32, py: f32, masks: &[CpuMaskEntry]) -> f32 {
    let mut acc = 0.0f32;
    let mut first = true;
    for mask in masks {
        if mask.vertices.len() < 3 {
            continue;
        }
        let outside_bounds = px < mask.bounds[0]
            || py < mask.bounds[1]
            || px > mask.bounds[2]
            || py > mask.bounds[3];
        let inside = !outside_bounds && point_in_polygon(px, py, &mask.vertices);
        let mut cov = if outside_bounds {
            0.0
        } else if mask.feather >= 0.5 {
            let dist = distance_to_polygon(px, py, &mask.vertices);
            let signed = if inside { dist } else { -dist };
            (0.5 + signed / (2.0 * mask.feather.max(0.5))).clamp(0.0, 1.0)
        } else if inside {
            1.0
        } else {
            0.0
        };
        cov *= mask.opacity.clamp(0.0, 1.0);
        if mask.inverted {
            cov = 1.0 - cov;
        }
        if first {
            if mask.mode == MaskMode::Subtract {
                // A leading subtract mask carves from a full-frame matte.
                acc = 1.0;
            } else {
                // The first mask establishes the matte. Starting Intersect,
                // Darken, or Difference from transparent would erase it.
                acc = cov;
                first = false;
                continue;
            }
        }
        acc = match mask.mode {
            MaskMode::Add => acc + (cov * (1.0 - acc)),
            MaskMode::Lighten => acc.max(cov),
            MaskMode::Subtract => acc * (1.0 - cov),
            MaskMode::Intersect => acc * cov,
            MaskMode::Darken => acc.min(cov),
            MaskMode::Difference => (acc - cov).abs(),
            MaskMode::None => acc,
        };
        first = false;
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_mask(feather: f32, opacity: f32, inverted: bool) -> CpuMaskEntry {
        let vertices = vec![[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]];
        CpuMaskEntry {
            bounds: polygon_bounds(&vertices, feather),
            vertices,
            feather,
            opacity,
            inverted,
            mode: MaskMode::Add,
        }
    }

    #[test]
    fn feather_is_centered_on_the_mask_boundary() {
        let mask = rect_mask(2.0, 1.0, false);
        let inside = compute_combined_mask_coverage(2.5, 5.0, &[mask]);
        let boundary = compute_combined_mask_coverage(2.0, 5.0, &[rect_mask(2.0, 1.0, false)]);
        let outside = compute_combined_mask_coverage(1.5, 5.0, &[rect_mask(2.0, 1.0, false)]);

        assert!(inside > boundary, "inside={inside}, boundary={boundary}");
        assert!(boundary > outside, "boundary={boundary}, outside={outside}");
        assert!((boundary - 0.5).abs() < 0.01, "boundary={boundary}");
    }

    #[test]
    fn opacity_is_applied_before_inversion() {
        let normal = compute_combined_mask_coverage(5.0, 5.0, &[rect_mask(0.0, 0.25, false)]);
        let inverted = compute_combined_mask_coverage(5.0, 5.0, &[rect_mask(0.0, 0.25, true)]);

        assert!((normal - 0.25).abs() < f32::EPSILON);
        assert!((inverted - 0.75).abs() < f32::EPSILON);
    }

    #[test]
    fn lighten_and_intersect_differ_from_add_and_darken_at_partial_opacity() {
        let mk = |mode| {
            let m1 = rect_mask(0.0, 0.5, false);
            let mut m2 = rect_mask(0.0, 0.5, false);
            m2.mode = mode;
            [m1, m2]
        };

        let add_cov = compute_combined_mask_coverage(5.0, 5.0, &mk(MaskMode::Add));
        assert!((add_cov - 0.75).abs() < 1e-6, "add={add_cov}");

        let lighten_cov = compute_combined_mask_coverage(5.0, 5.0, &mk(MaskMode::Lighten));
        assert!((lighten_cov - 0.5).abs() < 1e-6, "lighten={lighten_cov}");

        let intersect_cov = compute_combined_mask_coverage(5.0, 5.0, &mk(MaskMode::Intersect));
        assert!(
            (intersect_cov - 0.25).abs() < 1e-6,
            "intersect={intersect_cov}"
        );

        let darken_cov = compute_combined_mask_coverage(5.0, 5.0, &mk(MaskMode::Darken));
        assert!((darken_cov - 0.5).abs() < 1e-6, "darken={darken_cov}");
    }
}
