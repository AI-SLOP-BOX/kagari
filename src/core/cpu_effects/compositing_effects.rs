use super::*;

pub(super) fn apply(
    pixels: &mut [u8],
    effect_type: &EffectType,
    context: LayerEffectRenderContext<'_>,
) -> bool {
    if !matches!(
        effect_type,
        EffectType::SetMatte { .. } | EffectType::Echo { .. } | EffectType::FindEdges { .. }
    ) {
        return false;
    }
    let LayerEffectRenderContext {
        comp,
        layer_idx,
        width,
        height,
        frame,
        fps,
        ..
    } = context;
    match effect_type {
        EffectType::SetMatte {
            source_layer_idx,
            source_channel,
            invert_matte,
            composite_mode,
        } => {
            let params = crate::core::set_matte::SetMatteParams {
                source_layer_idx: *source_layer_idx,
                source_channel: *source_channel,
                invert_matte: *invert_matte,
                composite_mode: *composite_mode,
            };
            let src_pixels = comp.map(|c| {
                crate::core::software_renderer::render_single_layer_pixels(
                    c,
                    *source_layer_idx,
                    frame,
                    width,
                    height,
                )
            });
            match src_pixels {
                Some(src) => {
                    crate::core::set_matte::apply_set_matte(
                        pixels, width, height, &src, width, height, &params,
                    );
                }
                None => {
                    let Some(fallback) = crate::core::software_renderer::try_clone_buffer(pixels)
                    else {
                        return true;
                    };
                    crate::core::set_matte::apply_set_matte(
                        pixels, width, height, &fallback, width, height, &params,
                    );
                }
            }
        }
        EffectType::Echo {
            echo_time_seconds,
            num_echoes,
            starting_intensity,
            decay,
            operator,
        } => {
            let start_w = starting_intensity.evaluate(frame);
            let dec = decay.evaluate(frame);
            let echo_dt = echo_time_seconds.evaluate(frame).abs();
            let n = (*num_echoes as i32).max(1);
            let fps_val = fps as f32;
            let current_layer = layer_idx.unwrap_or(0);
            // When the effect buffer is a crop of a larger render frame, echo
            // samples must be produced in the full frame's coordinate space
            // and then cropped: rendering at the crop dimensions misaligns the
            // echo trail and drops it entirely for moving layers.
            let crop = context.crop_geometry;
            for i in 1..=n {
                let offset_secs = echo_dt * i as f32;
                let offset_frames = (offset_secs * fps_val).round() as i32;
                let echo_frame = (frame as i32 - offset_frames).max(0) as u32;
                let weight = start_w * dec.powi(i);
                if weight < 0.001 {
                    continue;
                }
                if let Some(c) = comp {
                    match crop {
                        Some(geom) => {
                            let (full_w, full_h) = (geom.size[0], geom.size[1]);
                            let full = {
                                let _guard = crate::core::cpu_effects::EchoSampleGuard::enter();
                                crate::core::software_renderer::render_single_layer_pixels(
                                    c,
                                    current_layer,
                                    echo_frame,
                                    full_w,
                                    full_h,
                                )
                            };
                            let Some(mut cropped) = (|| {
                                let mut v = Vec::new();
                                v.try_reserve_exact((width as usize) * (height as usize) * 4)
                                    .ok()?;
                                v.resize((width as usize) * (height as usize) * 4, 0u8);
                                Some(v)
                            })() else {
                                continue;
                            };
                            let (ox, oy) = (geom.origin[0] as usize, geom.origin[1] as usize);
                            let (w_us, h_us) = (width as usize, height as usize);
                            let full_stride = full_w as usize;
                            for row in 0..h_us {
                                let src_row = oy + row;
                                if src_row >= full_h as usize {
                                    continue;
                                }
                                let src_start = (src_row * full_stride + ox) * 4;
                                let src_end = src_start + w_us * 4;
                                if src_end > full.len() {
                                    continue;
                                }
                                let dst_start = row * w_us * 4;
                                cropped[dst_start..dst_start + w_us * 4]
                                    .copy_from_slice(&full[src_start..src_end]);
                            }
                            crate::core::echo_effect::blend_echo_frame(
                                pixels,
                                &cropped,
                                width,
                                height,
                                weight,
                                *operator,
                            );
                        }
                        None => {
                            let echo_pixels = {
                                let _guard = crate::core::cpu_effects::EchoSampleGuard::enter();
                                crate::core::software_renderer::render_single_layer_pixels(
                                    c,
                                    current_layer,
                                    echo_frame,
                                    width,
                                    height,
                                )
                            };
                            crate::core::echo_effect::blend_echo_frame(
                                pixels,
                                &echo_pixels,
                                width,
                                height,
                                weight,
                                *operator,
                            );
                        }
                    }
                } else {
                    let Some(echo_copy) = crate::core::software_renderer::try_clone_buffer(pixels)
                    else {
                        return true;
                    };
                    crate::core::echo_effect::blend_echo_frame(
                        pixels, &echo_copy, width, height, weight, *operator,
                    );
                }
            }
        }
        EffectType::FindEdges { invert } => {
            let params = crate::core::find_edges::FindEdgesParams { invert: *invert };
            let edges = crate::core::find_edges::apply_find_edges(pixels, width, height, &params);
            pixels.copy_from_slice(&edges);
        }
        _ => unreachable!(),
    }
    true
}
