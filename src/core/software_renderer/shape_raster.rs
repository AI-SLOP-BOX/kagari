//! Shape layer rasterization (SDF fills, trims, repeaters).

use super::mask::compute_combined_mask_coverage;
use super::raster::RasterCtx;
use crate::core::sdf::{
    rasterize_shape_sdf, rasterize_shape_sdf_mapped, rasterize_shape_sdf_with_rotation,
    sdf_boolean_op,
};
use crate::core::timeline::{Animatable, LayerType, ShapeType};

/// Use a square domain large enough to avoid the SDF's unit-quad clip.
pub(super) fn pixel_span(shape: &ShapeType, frame: u32) -> f32 {
    match shape {
        ShapeType::Rectangle { width, height, .. } | ShapeType::Ellipse { width, height } => {
            width.evaluate(frame).max(height.evaluate(frame))
        }
        ShapeType::Star {
            outer_radius: radius,
            ..
        }
        | ShapeType::Polygon { radius, .. } => radius.evaluate(frame) * 2.0,
        ShapeType::FreeformBezier { .. } => 200.0,
    }
    .max(1.0)
}

pub(super) fn pixel_sdf(shape: &ShapeType, frame: u32) -> Option<ShapeType> {
    let units = 200.0 / pixel_span(shape, frame);
    let dimension = |v: &Animatable<f32>| Animatable::new_constant(v.evaluate(frame) * units);
    Some(match shape {
        ShapeType::Rectangle {
            width,
            height,
            corner_radius,
        } => ShapeType::Rectangle {
            width: dimension(width),
            height: dimension(height),
            corner_radius: dimension(corner_radius),
        },
        ShapeType::Ellipse { width, height } => ShapeType::Ellipse {
            width: dimension(width),
            height: dimension(height),
        },
        ShapeType::Star {
            points,
            inner_radius,
            outer_radius,
        } => ShapeType::Star {
            points: Animatable::new_constant(points.evaluate(frame)),
            inner_radius: dimension(inner_radius),
            outer_radius: dimension(outer_radius),
        },
        ShapeType::Polygon { sides, radius } => ShapeType::Polygon {
            sides: Animatable::new_constant(sides.evaluate(frame)),
            radius: dimension(radius),
        },
        ShapeType::FreeformBezier { .. } => return None,
    })
}

/// Rasterize a shape layer into its local buffer (plus pre-effect mask).
pub(crate) fn rasterize_shape_layer(ctx: RasterCtx<'_>) {
    if super::render_cancelled() {
        return;
    }
    let render_size = (ctx.width as f32, ctx.height as f32);
    let RasterCtx {
        layer,
        effective_frame,
        masks,
        min_x,
        min_y,
        bw,
        bh,
        cx,
        cy,
        cos_r,
        sin_r,
        bounds_x,
        bounds_y,
        base_color,
        three_d_matrix,
        layer_buf,
        ..
    } = ctx;
    let LayerType::Shape {
        shape_type,
        stroke_color,
        stroke_width,
        fill_type,
        extrusion_depth,
        ..
    } = &layer.layer_type
    else {
        return;
    };
    let normalized = if layer.shape_pixel_units {
        pixel_sdf(shape_type, effective_frame)
    } else {
        None
    };
    let shape_type = normalized.as_ref().unwrap_or(shape_type);
    let render_scale_r = super::resolution::RenderScale::from_dimensions(
        [ctx.comp.width, ctx.comp.height],
        [ctx.width, ctx.height],
    )
    .map(|s| s.radius())
    .unwrap_or(1.0);
    let sc = *stroke_color;
    let sw = *stroke_width * render_scale_r;
    let ft = fill_type;
    // Check for MergePaths effect to enable boolean operations
    let merge_op = layer.effects.iter().find_map(|e| {
        if let crate::core::timeline::EffectType::MergePaths { operation } = &e.effect_type {
            if e.enabled {
                Some(operation.evaluate(effective_frame) as u32)
            } else {
                None
            }
        } else {
            None
        }
    });
    if merge_op.is_some() {
        // MergePaths: render shape SDF into a second buffer, then combine with boolean
        let merge_op_val = merge_op.unwrap_or(0);
        let Some(second_size) = (bw as usize)
            .checked_mul(bh as usize)
            .and_then(|pixels| pixels.checked_mul(4))
        else {
            log::error!(
                "[Renderer] Merge-path raster dimensions overflow for {}",
                layer.id
            );
            super::mark_render_allocation_failed();
            return;
        };
        let Some(mut second_buf) = super::try_zeroed_buffer(second_size) else {
            log::error!(
                "[Renderer] Could not allocate {second_size} bytes for merge paths on {}",
                layer.id
            );
            return;
        };
        // Render a copy shifted by 20% for visual demonstration of boolean op
        let shift_x = bounds_x * 0.3;
        let shift_y = bounds_y * 0.2;
        rasterize_shape_sdf(
            &mut second_buf,
            bw,
            bh,
            min_x,
            min_y,
            cx + shift_x,
            cy + shift_y,
            bounds_x,
            bounds_y,
            base_color,
            ft,
            sc,
            sw,
            1.0,
            shape_type,
            effective_frame,
            layer.trim_paths.as_ref(),
        );
        // Also render primary shape
        rasterize_shape_sdf(
            &mut *layer_buf,
            bw,
            bh,
            min_x,
            min_y,
            cx,
            cy,
            bounds_x,
            bounds_y,
            base_color,
            ft,
            sc,
            sw,
            1.0,
            shape_type,
            effective_frame,
            layer.trim_paths.as_ref(),
        );
        // Combine using boolean SDF: modify layer_buf alpha based on second_buf
        for py in 0..bh {
            if super::render_cancelled() {
                return;
            }
            for px in 0..bw {
                let i = (((py * bw + px) * 4) + 3) as usize;
                if i >= layer_buf.len() {
                    continue;
                }
                let a1 = layer_buf[i] as f32 / 255.0;
                let a2 = second_buf[i] as f32 / 255.0;
                let combined = sdf_boolean_op(merge_op_val, a1, a2);
                layer_buf[i] = (combined.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    } else if let Some(repeater) = &layer.shape_repeater {
        // Repeater: render shape multiple times with transforms
        let instances = crate::core::shape_repeater::evaluate_shape_repeater_at_frame(
            repeater,
            effective_frame,
        );
        for instance in &instances {
            if super::render_cancelled() {
                return;
            }
            // Apply repeater transform to center position. The matrix
            // translation is authored in composition pixels while cx/cy are
            // render-space, so the translation is scaled into render space
            // (the factor is 1 in full renders, keeping legacy output).
            let m = &instance.transform_matrix;
            let (tsx, tsy) = super::resolution::RenderScale::from_dimensions(
                [ctx.comp.width, ctx.comp.height],
                [ctx.width, ctx.height],
            )
            .map_or((m[0][2], m[1][2]), |rs| (m[0][2] * rs.x, m[1][2] * rs.y));
            let rx = cx * m[0][0] + cy * m[0][1] + tsx;
            let ry = cx * m[1][0] + cy * m[1][1] + tsy;
            let copy_bounds_x = bounds_x * (m[0][0].hypot(m[1][0]).max(0.0001));
            let copy_bounds_y = bounds_y * (m[0][1].hypot(m[1][1]).max(0.0001));
            let mut copy_color = base_color;
            copy_color[3] *= instance.opacity;
            rasterize_shape_sdf_with_rotation(
                &mut *layer_buf,
                bw,
                bh,
                min_x,
                min_y,
                rx,
                ry,
                copy_bounds_x,
                copy_bounds_y,
                copy_color,
                ft,
                sc,
                sw,
                1.0,
                shape_type,
                effective_frame,
                layer.trim_paths.as_ref(),
                m[1][0].atan2(m[0][0]).to_degrees(),
            );
        }
    } else {
        let rotation_deg = sin_r.atan2(cos_r).to_degrees();
        // 3D layers use the same projective inverse mapping as the GPU quad so
        // perspective tilt and extrusion slices match CPU preview and export.
        let draw_slice = |buf: &mut [u8], shift: [f32; 2], color: [f32; 4]| {
            if let Some(matrix) = three_d_matrix {
                let (rw, rh) = render_size;
                rasterize_shape_sdf_mapped(
                    buf,
                    bw,
                    bh,
                    min_x,
                    min_y,
                    cx,
                    cy,
                    bounds_x,
                    bounds_y,
                    color,
                    ft,
                    sc,
                    sw,
                    1.0,
                    shape_type,
                    effective_frame,
                    layer.trim_paths.as_ref(),
                    |world_x, world_y| {
                        let [u, v] = super::projective::screen_to_uv(
                            matrix,
                            rw,
                            rh,
                            world_x as f32 + 0.5 - shift[0],
                            world_y as f32 + 0.5 - shift[1],
                        )?;
                        Some(((u - 0.5) * 2.0, (v - 0.5) * 2.0))
                    },
                );
            } else {
                rasterize_shape_sdf_with_rotation(
                    buf,
                    bw,
                    bh,
                    min_x,
                    min_y,
                    cx + shift[0],
                    cy + shift[1],
                    bounds_x,
                    bounds_y,
                    color,
                    ft,
                    sc,
                    sw,
                    1.0,
                    shape_type,
                    effective_frame,
                    layer.trim_paths.as_ref(),
                    rotation_deg,
                );
            }
        };
        if *extrusion_depth > 0.1 {
            let max_steps = if super::is_preview_render() { 8 } else { 64 };
            let steps = (*extrusion_depth as usize).min(max_steps);
            let side_col = [
                base_color[0] * 0.65,
                base_color[1] * 0.65,
                base_color[2] * 0.65,
                base_color[3],
            ];
            // Render back-to-front extrusion slices with isometric/perspective depth
            for step in (1..=steps).rev() {
                let offset_d = step as f32;
                draw_slice(&mut *layer_buf, [offset_d * 0.5, offset_d * 0.5], side_col);
            }
        }
        draw_slice(&mut *layer_buf, [0.0, 0.0], base_color);
        // Pre-effect mask (isolate): shape rasterization has no
        // baked mask, so multiply it here before effects run.
        // Solid/Text/Image bake coverage during their own raster;
        // all types get a post-effect re-mask below (contain).
        if !masks.is_empty() {
            for ly in 0..bh {
                for lx in 0..bw {
                    let lidx = ((ly * bw + lx) * 4) as usize;
                    if lidx + 3 >= layer_buf.len() || layer_buf[lidx + 3] == 0 {
                        continue;
                    }
                    let cov = compute_combined_mask_coverage(
                        (min_x + lx) as f32 + 0.5,
                        (min_y + ly) as f32 + 0.5,
                        masks,
                    );
                    layer_buf[lidx + 3] = (layer_buf[lidx + 3] as f32 * cov) as u8;
                }
            }
        }
    }
}
