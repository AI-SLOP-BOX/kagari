fn apply_extended_gpu_effects_a(c_in: vec4<f32>, tc: vec2<f32>, local_pos: vec2<f32>) -> vec4<f32> {
    var c = c_in;
    let vp = max(globals.viewport_size, vec2<f32>(1.0, 1.0));
    let texel = vec2<f32>(1.0) / vp;
        if (layer.sim_type == 0u) {
            // Mosaic
            let blocks = max(vec2<f32>(layer.sim_p1, layer.sim_p2), vec2<f32>(1.0, 1.0));
            let cell = blocks * texel;
            let q_uv = clamp((floor(tc / cell) + vec2<f32>(0.5)) * cell, vec2<f32>(0.0), vec2<f32>(1.0));
            c = sample_diffuse(q_uv);
        } else if (layer.sim_type == 1u) {
            // Sharpen
            let n = sample_diffuse(clamp(tc - vec2<f32>(0.0, texel.y), vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let s = sample_diffuse(clamp(tc + vec2<f32>(0.0, texel.y), vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let w = sample_diffuse(clamp(tc - vec2<f32>(texel.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let e = sample_diffuse(clamp(tc + vec2<f32>(texel.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let lap = 4.0 * c.rgb - (n + s + w + e);
            c = vec4<f32>(clamp(c.rgb + lap * layer.sim_p1, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 2u) {
            // Solarize
            let thr = layer.sim_p1;
            let sol = select(c.rgb, vec3<f32>(1.0) - c.rgb, c.rgb > vec3<f32>(thr));
            c = vec4<f32>(clamp(sol, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 3u) {
            // LinearWipe (normalized corner-to-corner projection, keep <= completion)
            if (layer.sim_p1 >= 1.0) {
                c = vec4<f32>(c.rgb, 0.0);
            } else if (layer.sim_p1 > 0.0) {
                let dir = vec2<f32>(cos(layer.sim_p2), sin(layer.sim_p2));
                let w = max(vp.x - 1.0, 1.0);
                let h = max(vp.y - 1.0, 1.0);
                let p1 = w * dir.x;
                let p2 = h * dir.y;
                let p3 = p1 + p2;
                let min_p = min(min(0.0, p1), min(p2, p3));
                let max_p = max(max(0.0, p1), max(p2, p3));
                let px = tc * vp - vec2<f32>(0.5);
                let proj = dot(px, dir);
                let norm = (proj - min_p) / max(max_p - min_p, 0.0001);
                let mask = select(0.0, 1.0, norm <= layer.sim_p1);
                c = vec4<f32>(c.rgb, c.a * mask);
            }
        } else if (layer.sim_type == 4u) {
            // ChromaKey (YCbCr chroma distance + clip_black/clip_white + despill)
            let key = clamp(vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b), vec3<f32>(0.0), vec3<f32>(1.0));
            let k_cb = 0.5 - 0.16873589 * key.r - 0.3312641 * key.g + 0.5 * key.b;
            let k_cr = 0.5 + 0.5 * key.r - 0.4186876 * key.g - 0.08131241 * key.b;
            let cb = 0.5 - 0.16873589 * c.r - 0.3312641 * c.g + 0.5 * c.b;
            let cr = 0.5 + 0.5 * c.r - 0.4186876 * c.g - 0.08131241 * c.b;
            let dist = length(vec2<f32>(cb - k_cb, cr - k_cr));
            let raw_matte = clamp((dist - 0.15) * 3.0 * layer.sim_p1, 0.0, 1.0);
            let matte = select(
                raw_matte,
                clamp((raw_matte - layer.sim_p2) / max(layer.sim_p3 - layer.sim_p2, 0.001), 0.0, 1.0),
                layer.sim_p3 > layer.sim_p2 + 0.001
            );
            let is_green = key.g >= key.r && key.g >= key.b;
            var rgb = c.rgb;
            if (is_green) {
                let max_allowed = max(rgb.r, rgb.b);
                if (rgb.g > max_allowed) {
                    rgb.g = rgb.g - (rgb.g - max_allowed) * 0.8;
                }
            } else {
                let max_allowed = max(rgb.r, rgb.g);
                if (rgb.b > max_allowed) {
                    rgb.b = rgb.b - (rgb.b - max_allowed) * 0.8;
                }
            }
            c = vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a * matte);
        } else if (layer.sim_type == 5u) {
            // Vibrance
            let amt = clamp(layer.sim_p1, -1.0, 1.0);
            let max_c = max(c.r, max(c.g, c.b));
            let min_c = min(c.r, min(c.g, c.b));
            let sat = (max_c - min_c) / (max_c + 0.000001);
            let skin_guard = select(0.0, 1.0, c.r > c.g && c.g >= c.b);
            let boost = select(amt, amt * (1.0 - sat) * (1.0 - 0.5 * skin_guard), amt >= 0.0);
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            c = vec4<f32>(clamp(mix(vec3<f32>(luma), c.rgb, 1.0 + boost), vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 6u) {
            // WhiteBalance
            let temp = clamp(layer.sim_p1, -1.0, 1.0) * 0.25;
            let gshift = -clamp(layer.sim_p2, -1.0, 1.0) * 0.20;
            let wb = vec3<f32>(c.r * (1.0 + temp), c.g * (1.0 + gshift), c.b * (1.0 - temp));
            c = vec4<f32>(clamp(wb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 7u) {
            // SobelEdges / FindEdges (3x3 Sobel on interior pixels; 1px border preserved)
            let px = floor(tc * vp);
            if (px.x >= 1.0 && px.x < vp.x - 1.0 && px.y >= 1.0 && px.y < vp.y - 1.0) {
                let luma_w = vec3<f32>(1.0 / 3.0);
                let tl = dot(sample_diffuse(tc + vec2<f32>(-texel.x, -texel.y)).rgb, luma_w);
                let tm = dot(sample_diffuse(tc + vec2<f32>(0.0, -texel.y)).rgb, luma_w);
                let tr = dot(sample_diffuse(tc + vec2<f32>(texel.x, -texel.y)).rgb, luma_w);
                let ml = dot(sample_diffuse(tc + vec2<f32>(-texel.x, 0.0)).rgb, luma_w);
                let mr = dot(sample_diffuse(tc + vec2<f32>(texel.x, 0.0)).rgb, luma_w);
                let bl = dot(sample_diffuse(tc + vec2<f32>(-texel.x, texel.y)).rgb, luma_w);
                let bm = dot(sample_diffuse(tc + vec2<f32>(0.0, texel.y)).rgb, luma_w);
                let br = dot(sample_diffuse(tc + vec2<f32>(texel.x, texel.y)).rgb, luma_w);
                let gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
                let gy = (bl + 2.0 * bm + br) - (tl + 2.0 * tm + tr);
                var edge = clamp(sqrt(gx * gx + gy * gy), 0.0, 1.0);
                if (layer.sim_p1 > 0.5) {
                    edge = 1.0 - edge;
                }
                c = vec4<f32>(vec3<f32>(edge), c.a);
            }
        } else if (layer.sim_type == 8u) {
            // Letterbox
            let bar = layer.sim_p1;
            if (tc.y < bar || tc.y > 1.0 - bar) {
                c = vec4<f32>(0.0, 0.0, 0.0, c.a);
            }
        } else if (layer.sim_type == 9u) {
            // Checkerboard
            let px = floor((tc * vp) / max(layer.sim_p1, 1.0));
            let parity = (i32(px.x) + i32(px.y)) & 1;
            let c1 = vec4<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b, 1.0);
            let c2 = vec4<f32>(layer.tint_white_r, layer.tint_white_g, layer.tint_white_b, 1.0);
            c = select(c1, c2, parity != 0);
        } else if (layer.sim_type == 10u) {
            // GradientRamp
            let t_grad = select(tc.y, clamp(length(tc - vec2<f32>(0.5)) * 2.0, 0.0, 1.0), layer.sim_p1 > 0.5);
            let c1 = vec3<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b);
            let c2 = vec3<f32>(layer.tint_white_r, layer.tint_white_g, layer.tint_white_b);
            c = vec4<f32>(mix(c1, c2, t_grad), c.a);
        } else if (layer.sim_type == 11u) {
            // RadialBlur / RadialBlurZoom / RadialFastBlur (24-sample smooth zoom)
            let dir = tc - vec2<f32>(0.5);
            let amt = layer.sim_p1 * 0.25;
            var acc = vec4<f32>(0.0);
            for (var s = 0u; s < 24u; s = s + 1u) {
                let scale = 1.0 - amt * (f32(s) / 23.0);
                let uv = clamp(vec2<f32>(0.5) + dir * scale, vec2<f32>(0.0), vec2<f32>(1.0));
                acc += sample_diffuse(uv);
            }
            c = acc / 24.0;
        } else if (layer.sim_type == 12u) {
            // VenetianBlinds
            let blind_w = max(floor(layer.sim_p2), 1.0);
            let cut_w = floor(blind_w * layer.sim_p1);
            let px_x = floor(max(tc.x * vp.x - 0.5, 0.0));
            let stripe_px = px_x - floor(px_x / blind_w) * blind_w;
            let mask = select(0.0, 1.0, stripe_px >= cut_w);
            c = vec4<f32>(c.rgb, c.a * mask);
        } else if (layer.sim_type == 13u) {
            // IrisWipe
            let px = tc * vp - vec2<f32>(0.5);
            let center_px = vp * 0.5;
            let r_px = length(px - center_px);
            let max_r = length(center_px);
            let cut_r = max_r * layer.sim_p1;
            let mask = select(0.0, 1.0, r_px >= cut_r);
            c = vec4<f32>(c.rgb, c.a * mask);
        } else if (layer.sim_type == 14u) {
            // RadialWipe
            let px = tc * vp - vec2<f32>(0.5);
            let rel = px - vp * 0.5;
            var ang = 1.57079632679;
            if (abs(rel.x) >= 0.001 || abs(rel.y) >= 0.001) {
                ang = atan2(rel.y, rel.x) + 1.57079632679;
            }
            if (ang < 0.0) {
                ang = ang + 6.28318530718;
            }
            let max_ang = layer.sim_p1 * 6.28318530718;
            let mask = select(1.0, 0.0, layer.sim_p1 > 0.0 && ang < max_ang);
            c = vec4<f32>(c.rgb, c.a * mask);
        } else if (layer.sim_type == 15u) {
            // RGBSplit
            let r_uv = clamp(tc + vec2<f32>(layer.corner_top_left_x, layer.corner_top_left_y) * texel, vec2<f32>(0.0), vec2<f32>(1.0));
            let g_uv = clamp(tc + vec2<f32>(layer.corner_top_right_x, layer.corner_top_right_y) * texel, vec2<f32>(0.0), vec2<f32>(1.0));
            let b_uv = clamp(tc + vec2<f32>(layer.corner_bottom_left_x, layer.corner_bottom_left_y) * texel, vec2<f32>(0.0), vec2<f32>(1.0));
            let cr = sample_diffuse(r_uv).r;
            let cg = sample_diffuse(g_uv);
            let cb = sample_diffuse(b_uv).b;
            c = vec4<f32>(cr, cg.g, cb, cg.a);
        } else if (layer.sim_type == 16u) {
            // CCKaleida
            let p = tc - vec2<f32>(0.5);
            let r = length(p);
            let sides = max(layer.sim_p1, 2.0);
            let slice = 6.2831853 / sides;
            var a = atan2(p.y, p.x);
            a = abs(fract(a / slice) * slice - slice * 0.5);
            let kuv = clamp(vec2<f32>(0.5) + vec2<f32>(cos(a), sin(a)) * r, vec2<f32>(0.0), vec2<f32>(1.0));
            c = sample_diffuse(kuv);
        } else if (layer.sim_type == 17u) {
            // Halftone
            let cell = max(layer.sim_p1, 2.0);
            let pos_px = tc * vp;
            let center_px = (floor(pos_px / cell) + vec2<f32>(0.5)) * cell;
            let sample_c = sample_diffuse(clamp(center_px * texel, vec2<f32>(0.0), vec2<f32>(1.0)));
            let luma = dot(sample_c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let d = length(pos_px - center_px) / (cell * 0.5);
            let dot_on = step(d, sqrt(luma));
            c = vec4<f32>(sample_c.rgb * dot_on, sample_c.a);
        } else if (layer.sim_type == 18u) {
            // Flicker
            c = vec4<f32>(clamp(c.rgb * layer.sim_p1, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 19u) {
            // LumaKeyRange
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let in_range = step(layer.sim_p1, luma) * (1.0 - step(layer.sim_p2, luma));
            let matte = select(1.0 - in_range, in_range, layer.sim_p3 > 0.5);
            c = vec4<f32>(c.rgb, c.a * matte);
        } else if (layer.sim_type == 20u) {
            // AlphaFromLuminance
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let a_out = select(luma, 1.0 - luma, layer.sim_p1 > 0.5);
            c = vec4<f32>(c.rgb, c.a * a_out);
        } else if (layer.sim_type == 21u) {
            // NightVision
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let noise = (fract(sin(dot(tc * vp + vec2<f32>(layer.sim_p2), vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.15;
            let g = clamp(luma * layer.sim_p1 + noise, 0.0, 1.0);
            c = vec4<f32>(g * 0.15, g, g * 0.25, c.a);
        } else if (layer.sim_type == 22u) {
            // ColorBalance (quadratic Bernstein weights + 127/25500 scale + preserve_luminosity)
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let inv_l = 1.0 - luma;
            let w_sh = inv_l * inv_l;
            let w_hi = luma * luma;
            let w_mid = 2.0 * luma * inv_l;
            let sh = vec3<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b);
            let mid = vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b);
            let hi = vec3<f32>(layer.tint_white_r, layer.tint_white_g, layer.tint_white_b);
            let shift = (sh * w_sh + mid * w_mid + hi * w_hi) * (127.0 / 25500.0);
            var out_rgb = clamp(c.rgb + shift, vec3<f32>(0.0), vec3<f32>(1.0));
            if (layer.sim_p1 > 0.5) {
                let luma_out = dot(out_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
                out_rgb = clamp(out_rgb + vec3<f32>(luma - luma_out), vec3<f32>(0.0), vec3<f32>(1.0));
            }
            c = vec4<f32>(out_rgb, c.a);
        } else if (layer.sim_type == 23u) {
            // SimpleChoker
            let r_px = clamp(abs(layer.sim_p1), 0.5, 8.0);
            var ext_a = c.a;
            for (var iy = -2; iy <= 2; iy = iy + 1) {
                for (var ix = -2; ix <= 2; ix = ix + 1) {
                    let suv = clamp(tc + vec2<f32>(f32(ix), f32(iy)) * (r_px * 0.5) * texel, vec2<f32>(0.0), vec2<f32>(1.0));
                    let sa = sample_diffuse(suv).a;
                    ext_a = select(max(ext_a, sa), min(ext_a, sa), layer.sim_p1 > 0.0);
                }
            }
            c = vec4<f32>(c.rgb, ext_a);
        } else if (layer.sim_type == 24u) {
            // Offset
            let uv = fract(tc - vec2<f32>(layer.sim_p1, layer.sim_p2) * texel + vec2<f32>(1.0));
            c = sample_diffuse(uv);
        } else if (layer.sim_type == 25u) {
            // Tiler
            let scaled = tc * layer.sim_p1;
            var uv = fract(scaled);
            if (layer.sim_p2 > 0.5) {
                let tile = floor(scaled);
                if ((i32(tile.x) & 1) != 0) { uv.x = 1.0 - uv.x; }
                if ((i32(tile.y) & 1) != 0) { uv.y = 1.0 - uv.y; }
            }
            c = sample_diffuse(uv);
        } else if (layer.sim_type == 26u) {
            // Fisheye / CcLens
            let p = (tc - vec2<f32>(0.5)) * 2.0;
            let r2 = dot(p, p);
            let zoom = select(1.0, layer.sim_p2, layer.sim_p2 > 0.05);
            let fuv = clamp(vec2<f32>(0.5) + (p * (1.0 + layer.sim_p1 * r2) / zoom) * 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
            c = sample_diffuse(fuv);
        } else if (layer.sim_type == 27u) {
            // PolarCoordinates
            let p = tc - vec2<f32>(0.5);
            var target_uv = tc;
            if (layer.sim_p2 > 0.5) {
                let r = length(p) * 2.0;
                let a = fract((atan2(p.y, p.x) + 3.14159265) / 6.2831853);
                target_uv = vec2<f32>(a, clamp(r, 0.0, 1.0));
            } else {
                let a = tc.x * 6.2831853 - 3.14159265;
                let r = tc.y * 0.5;
                target_uv = vec2<f32>(0.5) + vec2<f32>(cos(a), sin(a)) * r;
            }
            let puv = clamp(mix(tc, target_uv, layer.sim_p1), vec2<f32>(0.0), vec2<f32>(1.0));
            c = sample_diffuse(puv);
        } else if (layer.sim_type == 28u) {
            // Vortex
            let rel = tc - vec2<f32>(0.5);
            let dist = length(rel);
            let rad = max(layer.sim_p1, 0.01);
            if (dist < rad) {
                let f = 1.0 - dist / rad;
                let ang = layer.sim_p2 * f * f;
                let ca = cos(ang);
                let sa = sin(ang);
                let vuv = clamp(vec2<f32>(0.5) + vec2<f32>(rel.x * ca - rel.y * sa, rel.x * sa + rel.y * ca), vec2<f32>(0.0), vec2<f32>(1.0));
                c = sample_diffuse(vuv);
            }
        } else if (layer.sim_type == 29u) {
            // FilmEmulation (ASC CDL lift/gamma/gain)
            let graded = pow(max(c.rgb * layer.sim_p3 + vec3<f32>(layer.sim_p1), vec3<f32>(0.0)), vec3<f32>(1.0 / max(layer.sim_p2, 0.05)));
            c = vec4<f32>(clamp(graded, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 30u) {
            // PinchPunch
            let rel = tc - vec2<f32>(0.5);
            let dist = length(rel);
            let rad = max(layer.sim_p1, 0.01);
            if (dist < rad && dist > 0.0001) {
                let f = dist / rad;
                let p_factor = pow(f, max(1.0 + layer.sim_p2, 0.1));
                let puv = clamp(vec2<f32>(0.5) + normalize(rel) * (p_factor * rad), vec2<f32>(0.0), vec2<f32>(1.0));
                c = sample_diffuse(puv);
            }
        } else if (layer.sim_type == 31u) {
            // ScanlineGlitch
            let row = floor(tc.y * vp.y * 0.25);
            let rnd = fract(sin(row * 12.9898 + layer.sim_p2 * 78.233) * 43758.5453) - 0.5;
            let shift = rnd * layer.sim_p1 * texel.x;
            c = sample_diffuse(clamp(vec2<f32>(tc.x + shift, tc.y), vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 32u) {
            // LightSweep
            let dir = vec2<f32>(cos(layer.sim_p1), sin(layer.sim_p1));
            let pos = dot(tc - vec2<f32>(0.5), dir) + 0.5;
            let dist = abs(pos - layer.sim_p2);
            let sweep = exp(- (dist * dist) / max(layer.sim_p3 * layer.sim_p3, 0.0001)) * layer.tint_amount;
            c = vec4<f32>(clamp(c.rgb + vec3<f32>(sweep) * c.a, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 33u) {
            // ShiftChannels
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            c = vec4<f32>(
                pick_shift_channel(c, luma, layer.sim_p1, c.r),
                pick_shift_channel(c, luma, layer.sim_p2, c.g),
                pick_shift_channel(c, luma, layer.sim_p3, c.b),
                pick_shift_channel(c, luma, layer.sim_p4, c.a)
            );
        } else if (layer.sim_type == 34u || layer.sim_type == 35u) {
            // 34 = OpticsCompensation, 35 = LensCorrection
            let p = (tc - vec2<f32>(0.5)) * 2.0;
            let r2 = dot(p, p);
            let factor = select(
                1.0 + layer.sim_p1 * r2 * 0.5,
                1.0 + layer.sim_p1 * r2 + layer.sim_p2 * r2 * r2,
                layer.sim_type == 35u
            );
            let zoom = select(1.0, max(layer.sim_p2, 0.1), layer.sim_type == 34u);
            let ouv = clamp(vec2<f32>(0.5) + (p * factor / zoom) * 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
            c = sample_diffuse(ouv);
        } else if (layer.sim_type == 36u) {
            // TiltShift
            let dist = max(abs(tc.y - layer.sim_p1) - layer.sim_p2 * 0.5, 0.0);
            let rad = clamp(dist * layer.sim_p3 * 2.0, 0.0, 12.0);
            if (rad > 0.25) {
                let step_uv = rad * texel;
                var sum = vec4<f32>(0.0);
                for (var iy = -1; iy <= 1; iy = iy + 1) {
                    for (var ix = -1; ix <= 1; ix = ix + 1) {
                        sum += sample_diffuse(clamp(tc + vec2<f32>(f32(ix), f32(iy)) * step_uv, vec2<f32>(0.0), vec2<f32>(1.0)));
                    }
                }
                c = sum / 9.0;
            }
        } else if (layer.sim_type == 37u) {
            // Emboss
            let off = vec2<f32>(cos(layer.sim_p1), sin(layer.sim_p1)) * texel;
            let c1 = dot(sample_diffuse(clamp(tc + off, vec2<f32>(0.0), vec2<f32>(1.0))).rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let c2 = dot(sample_diffuse(clamp(tc - off, vec2<f32>(0.0), vec2<f32>(1.0))).rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let v = clamp(0.5 + (c1 - c2) * layer.sim_p2, 0.0, 1.0);
            c = vec4<f32>(vec3<f32>(v), c.a);
        } else if (layer.sim_type == 38u) {
            // BlockGlitch
            let blk = floor((tc * vp) / max(layer.sim_p1, 4.0));
            let rnd = fract(sin(dot(blk, vec2<f32>(12.9898, 78.233)) + layer.sim_p3) * 43758.5453);
            if (rnd > 0.75) {
                let shift = (rnd - 0.875) * 8.0 * layer.sim_p2 * texel.x;
                c = sample_diffuse(clamp(vec2<f32>(tc.x + shift, tc.y), vec2<f32>(0.0), vec2<f32>(1.0)));
            }
        } else if (layer.sim_type == 39u) {
            // SliceTear
            let coord = select(tc.y, tc.x, layer.sim_p4 > 0.5);
            let slice_id = floor(coord * layer.sim_p1);
            let rnd = fract(sin(slice_id * 19.13 + layer.sim_p3 * 41.7) * 43758.5453) - 0.5;
            let off = rnd * layer.sim_p2 * texel;
            let suv = select(vec2<f32>(tc.x + off.x, tc.y), vec2<f32>(tc.x, tc.y + off.y), layer.sim_p4 > 0.5);
            c = sample_diffuse(clamp(suv, vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 40u) {
            // LightLeak
            let d = length(tc - vec2<f32>(layer.sim_p1, layer.sim_p2));
            let leak = exp(-d * d * 4.5) * layer.sim_p3;
            let warm = vec3<f32>(1.0, 0.58, 0.22) * leak;
            c = vec4<f32>(clamp(c.rgb + warm * c.a, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 41u) {
            // StrobeLight
            if (layer.sim_p1 > 0.5) {
                let sc = vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b);
                c = vec4<f32>(mix(c.rgb, sc, layer.effect_shadow_color_a), c.a);
            }
        } else if (layer.sim_type == 42u) {
            // ChannelMixer
            let r_row = vec3<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b);
            let g_row = vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b);
            let b_row = vec3<f32>(layer.tint_white_r, layer.tint_white_g, layer.tint_white_b);
            if (layer.sim_p1 > 0.5) {
                let m = clamp(dot(c.rgb, r_row), 0.0, 1.0);
                c = vec4<f32>(vec3<f32>(m), c.a);
            } else {
                let out_rgb = clamp(vec3<f32>(dot(c.rgb, r_row), dot(c.rgb, g_row), dot(c.rgb, b_row)), vec3<f32>(0.0), vec3<f32>(1.0));
                c = vec4<f32>(out_rgb, c.a);
            }
        } else if (layer.sim_type == 43u) {
            // HslAdjust
            var hsl = rgb_to_hsl(c.rgb);
            hsl.x = fract(hsl.x + layer.sim_p1 + 1.0);
            hsl.y = clamp(hsl.y * layer.sim_p2, 0.0, 1.0);
            hsl.z = clamp(hsl.z + layer.sim_p3, 0.0, 1.0);
            c = vec4<f32>(hsl_to_rgb(hsl), c.a);
        } else if (layer.sim_type == 44u) {
            // DirectionalSharpen
            let dir = vec2<f32>(cos(layer.sim_p1), sin(layer.sim_p1)) * texel;
            let c1 = sample_diffuse(clamp(tc + dir, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let c2 = sample_diffuse(clamp(tc - dir, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let sharp = c.rgb + (c.rgb - (c1 + c2) * 0.5) * layer.sim_p2;
            c = vec4<f32>(clamp(sharp, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 45u) {
            // BevelAlpha
            let d = max(layer.sim_p1, 1.0) * texel;
            let ldir = vec2<f32>(cos(layer.sim_p2), sin(layer.sim_p2));
            let a1 = sample_diffuse(clamp(tc + ldir * d, vec2<f32>(0.0), vec2<f32>(1.0))).a;
            let a2 = sample_diffuse(clamp(tc - ldir * d, vec2<f32>(0.0), vec2<f32>(1.0))).a;
            let diff = clamp((a2 - a1) * 0.8, -1.0, 1.0);
            c = vec4<f32>(clamp(c.rgb + vec3<f32>(diff * 0.6), vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 46u) {
            // GlassEdgeBevel
            let d = layer.sim_p1 * texel;
            let gx = sample_diffuse(clamp(tc + vec2<f32>(d.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).a
                   - sample_diffuse(clamp(tc - vec2<f32>(d.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).a;
            let gy = sample_diffuse(clamp(tc + vec2<f32>(0.0, d.y), vec2<f32>(0.0), vec2<f32>(1.0))).a
                   - sample_diffuse(clamp(tc - vec2<f32>(0.0, d.y), vec2<f32>(0.0), vec2<f32>(1.0))).a;
            let refr = clamp(tc + vec2<f32>(gx, gy) * layer.sim_p2 * 0.05, vec2<f32>(0.0), vec2<f32>(1.0));
            let rc = sample_diffuse(refr);
            let spec = clamp(length(vec2<f32>(gx, gy)) * 0.4, 0.0, 0.6);
            c = vec4<f32>(clamp(rc.rgb + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 47u) {
            // MatteChoker / MatteChokeSpread
            let rad = abs(layer.sim_p1);
            if (rad > 0.01) {
                let d = rad * texel;
                var a_min = c.a;
                var a_max = c.a;
                for (var i = 0; i < 8; i = i + 1) {
                    let ang = f32(i) * 0.785398;
                    let sa = sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * d, vec2<f32>(0.0), vec2<f32>(1.0))).a;
                    a_min = min(a_min, sa);
                    a_max = max(a_max, sa);
                }
                let target_a = select(a_min, a_max, layer.sim_p1 < 0.0);
                c = vec4<f32>(c.rgb, mix(c.a, target_a, 0.85));
            }
        } else if (layer.sim_type == 48u) {
            // AlphaFeather (16-tap 2-ring smooth alpha feather)
            if (layer.sim_p1 > 0.01) {
                let d = layer.sim_p1 * texel;
                var a_sum = c.a;
                var wsum = 1.0;
                for (var ring = 1; ring <= 2; ring = ring + 1) {
                    let rf = f32(ring) * 0.5;
                    let rw = select(0.6, 1.0, ring == 1);
                    let phase = f32(ring) * 0.392699;
                    for (var i = 0; i < 8; i = i + 1) {
                        let ang = f32(i) * 0.785398 + phase;
                        a_sum += sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * d * rf, vec2<f32>(0.0), vec2<f32>(1.0))).a * rw;
                        wsum += rw;
                    }
                }
                c = vec4<f32>(c.rgb, a_sum / wsum);
            }
        } else if (layer.sim_type == 49u) {
            // Minimax
            let d = max(layer.sim_p2, 0.5) * texel;
            var best = c;
            let use_max = layer.sim_p1 < 0.5;
            for (var i = 0; i < 8; i = i + 1) {
                let ang = f32(i) * 0.785398;
                let s = sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * d, vec2<f32>(0.0), vec2<f32>(1.0)));
                if (use_max) {
                    best = max(best, s);
                } else {
                    best = min(best, s);
                }
            }
            c = best;
    }
    return c;
}
