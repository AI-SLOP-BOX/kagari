fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = layer.transform_matrix * vec4<f32>(model.position, 0.0, 1.0);
    out.tex_coords = model.tex_coords;
    out.local_pos = model.position; // Ranges in [-0.5, 0.5]
    return out;
}

fn pick_shift_channel(c: vec4<f32>, luma: f32, code: f32, def: f32) -> f32 {
    let idx = i32(round(code));
    if (idx == 0) { return c.r; }
    if (idx == 1) { return c.g; }
    if (idx == 2) { return c.b; }
    if (idx == 3) { return c.a; }
    if (idx == 4) { return luma; }
    if (idx == 5) { return 1.0; }
    if (idx == 6) { return 0.0; }
    return def;
}

fn rgb_to_hsl(c: vec3<f32>) -> vec3<f32> {
    let max_c = max(c.r, max(c.g, c.b));
    let min_c = min(c.r, min(c.g, c.b));
    let l = (max_c + min_c) * 0.5;
    let d = max_c - min_c;
    if (d < 0.00001) {
        return vec3<f32>(0.0, 0.0, l);
    }
    let s = select(d / (2.0 - max_c - min_c), d / (max_c + min_c), l < 0.5);
    var h = 0.0;
    if (max_c == c.r) {
        h = (c.g - c.b) / d + select(0.0, 6.0, c.g < c.b);
    } else if (max_c == c.g) {
        h = (c.b - c.r) / d + 2.0;
    } else {
        h = (c.r - c.g) / d + 4.0;
    }
    return vec3<f32>(h / 6.0, s, l);
}

fn hue_to_rgb(p: f32, q: f32, t_in: f32) -> f32 {
    var t = fract(t_in + 1.0);
    if (t < 1.0 / 6.0) { return p + (q - p) * 6.0 * t; }
    if (t < 0.5) { return q; }
    if (t < 2.0 / 3.0) { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
    return p;
}

fn hsl_to_rgb(hsl: vec3<f32>) -> vec3<f32> {
    if (hsl.y < 0.00001) {
        return vec3<f32>(hsl.z);
    }
    let q = select(hsl.z + hsl.y - hsl.z * hsl.y, hsl.z * (1.0 + hsl.y), hsl.z < 0.5);
    let p = 2.0 * hsl.z - q;
    return vec3<f32>(
        hue_to_rgb(p, q, hsl.x + 1.0 / 3.0),
        hue_to_rgb(p, q, hsl.x),
        hue_to_rgb(p, q, hsl.x - 1.0 / 3.0)
    );
}

fn trim_shape_alpha(angle: f32, trim_start: f32, trim_end: f32, trim_offset: f32) -> f32 {
    if (trim_start == 0.0 && trim_end == 1.0) {
        return 1.0;
    }
    let normalized = fract(angle / 6.2831853 + 1.0);
    let start = fract(trim_start + trim_offset);
    let end = fract(trim_end + trim_offset);
    // AE treats a zero-length trim as an empty path, not a wrapped full path.
    if (abs(start - end) < 0.000001) {
        return 0.0;
    }
    if (start < end) {
        return select(0.0, 1.0, normalized >= start && normalized <= end);
    } else {
        return select(0.0, 1.0, normalized >= start || normalized <= end);
    }
}

// Helper: signed distance in local [-0.5, 0.5] space for Shape layers (layer_type == 2u).
fn shape_sdf_distance(local_pos_in: vec2<f32>) -> f32 {
    if (layer.shape_type == 0u) {
        if (layer.shape_params_y > 0.001) {
            let half_sz = vec2<f32>(0.5, 0.5);
            let q = abs(local_pos_in) - (half_sz - layer.shape_params_y);
            return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - layer.shape_params_y;
        }
        let d_x = abs(local_pos_in.x) - 0.5;
        let d_y = abs(local_pos_in.y) - 0.5;
        return max(d_x, d_y);
    } else if (layer.shape_type == 1u) {
        return length(local_pos_in) - 0.5;
    } else if (layer.shape_type == 2u) {
        // Procedural N-Point Star SDF
        let p = local_pos_in * 2.0;
        let r = length(p);
        let angle = atan2(p.y, p.x);
        let n = max(layer.shape_params_x, 3.0);
        let angle_mod = abs(fract((angle / 6.2831853) * n + 0.5) - 0.5) * (6.2831853 / n);
        return r * cos(angle_mod - 0.314159) - 0.45;
    } else if (layer.shape_type == 3u) {
        // Procedural Regular N-Gon Polygon SDF
        let p = local_pos_in * 2.0;
        let r = length(p);
        let angle = atan2(p.y, p.x);
        let n = max(layer.shape_params_x, 3.0);
        let angle_mod = abs(fract((angle / 6.2831853) * n + 0.5) - 0.5) * (6.2831853 / n);
        return r * cos(angle_mod) - 0.45;
    }
    return -1.0;
}

// Helper: SDF-based alpha coverage for Shape layers (layer_type == 2u).
// Shared between the layer fill and the drop-shadow mask so all four
// shape types (rect / ellipse / star / polygon) cast correct shadows.
fn shape_sdf_alpha(local_pos_in: vec2<f32>, blur_extend: f32) -> f32 {
    var alpha = 0.0;
    let d = shape_sdf_distance(local_pos_in);
    if (layer.shape_type == 0u) {
        alpha = 1.0 - smoothstep(-0.02 - blur_extend, 0.02 + blur_extend, d);
    } else if (layer.shape_type == 1u) {
        alpha = 1.0 - smoothstep(-0.02 - blur_extend, blur_extend, d);
    } else if (layer.shape_type == 2u || layer.shape_type == 3u) {
        alpha = 1.0 - smoothstep(-0.04 - blur_extend, 0.04 + blur_extend, d);
    } else if (layer.shape_type == 4u) {
        // Particular-style soft volumetric smoke/fire/glow sprite
        let r = length(local_pos_in) * 2.0;
        let radial = exp(-r * r * 3.2) * (1.0 - smoothstep(0.65, 1.0, r));
        let seed = layer.shape_params_x;
        let wisp = 0.65 + 0.35 * sin(local_pos_in.x * 11.0 + seed) * cos(local_pos_in.y * 11.0 - seed * 0.7);
        alpha = clamp(radial * wisp, 0.0, 1.0);
    } else {
        alpha = 1.0;
    }
    let angle = atan2(local_pos_in.y, local_pos_in.x);
    return alpha * trim_shape_alpha(angle, layer.trim_start, layer.trim_end, layer.trim_offset);
}

// ─── GPU Procedural Noise & fBM Helpers ───

fn gpu_hash21(p: vec2<f32>) -> f32 {
    let q = fract(sin(vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)))) * 43758.5453);
    return fract(q.x + q.y);
}

fn gpu_noise2d(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = gpu_hash21(i + vec2<f32>(0.0, 0.0));
    let b = gpu_hash21(i + vec2<f32>(1.0, 0.0));
    let c = gpu_hash21(i + vec2<f32>(0.0, 1.0));
    let d = gpu_hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn gpu_fbm2d(p: vec2<f32>, octaves: i32) -> f32 {
    var v = 0.0;
    var amp = 0.5;
    var freq = 1.0;
    var pt = p;
    for (var i = 0; i < 6; i = i + 1) {
        if (i >= octaves) { break; }
        v += gpu_noise2d(pt * freq) * amp;
        freq *= 2.0;
        amp *= 0.5;
    }
    return v;
}

// Helper: sample layer color at a given local_pos and tex_coords
fn sample_diffuse(tc: vec2<f32>) -> vec4<f32> {
    // Diffuse textures are stored premultiplied so hardware bilinear filtering
    // cannot pull hidden RGB from transparent texels into visible edges.
    var premultiplied = textureSample(t_diffuse, s_diffuse, tc);
    if (layer.video_frame_blend > 0.0) {
        let second = textureSample(t_diffuse_next, s_diffuse_next, tc);
        premultiplied = mix(premultiplied, second, clamp(layer.video_frame_blend, 0.0, 1.0));
    }
    if (premultiplied.a <= 0.000001) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(premultiplied.rgb / premultiplied.a, premultiplied.a);
}

fn fn_sample_backdrop_uv(uv: vec2<f32>) -> vec4<f32> {
    let premul = textureSampleLevel(t_backdrop, s_matte, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
    if (premul.a <= 0.000001) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(premul.rgb / premul.a, premul.a);
}

fn sample_layer_color(local_pos_in: vec2<f32>, tc_in: vec2<f32>, blur_extend: f32, clip_pos: vec2<f32>) -> vec4<f32> {
    // Mesh Warp / Corner Pin: bilinear corner-offset displacement field.
    // Corners are pixel offsets from each quad corner; normalize by viewport to get UV deltas.
    var tc = tc_in;
    var local_pos = local_pos_in;

    // ── GPU Spatial Simulation Distortion (Twirl, Bulge, Spherize, Wave Warp, Turbulent Displace) ──
    if (layer.sim_enabled == 1u) {
        let center = vec2<f32>(0.5, 0.5);
        let uv_rel = tc - center;
        let dist = length(uv_rel);

        if (layer.sim_type == 2u) { // Turbulent Displace
            let amount = layer.sim_p1 * 0.05;
            let size = max(layer.sim_p2, 1.0);
            let n_x = gpu_noise2d((tc + vec2<f32>(layer.sim_p3, 0.0)) * size) - 0.5;
            let n_y = gpu_noise2d((tc + vec2<f32>(0.0, layer.sim_p3 + 12.3)) * size) - 0.5;
            tc += vec2<f32>(n_x, n_y) * amount;
        } else if (layer.sim_type == 3u) { // Wave Warp
            let freq = layer.sim_p1;
            let amp = layer.sim_p2 * 0.01;
            let phase = layer.sim_p3;
            tc.x += sin(tc.y * freq + phase) * amp;
        } else if (layer.sim_type == 4u) { // Twirl
            let radius = max(layer.sim_p1, 0.001);
            let angle = layer.sim_p2 * 0.0174533; // deg to rad
            if (dist < radius) {
                let factor = (1.0 - dist / radius);
                let a = angle * factor * factor;
                let sin_a = sin(a);
                let cos_a = cos(a);
                let rotated = vec2<f32>(
                    uv_rel.x * cos_a - uv_rel.y * sin_a,
                    uv_rel.x * sin_a + uv_rel.y * cos_a
                );
                tc = center + rotated;
            }
        } else if (layer.sim_type == 5u) { // Bulge
            let radius = max(layer.sim_p1, 0.001);
            let amount = layer.sim_p2;
            if (dist < radius) {
                let factor = 1.0 - dist / radius;
                let displace = 1.0 - amount * factor * factor;
                tc = center + uv_rel * displace;
            }
        } else if (layer.sim_type == 6u) { // Spherize
            let radius = max(layer.sim_p1, 0.001);
            if (dist < radius) {
                let d_norm = dist / radius;
                let z = sqrt(max(1.0 - d_norm * d_norm, 0.0));
                let r = (1.0 - z) * 0.5 + d_norm * 0.5;
                tc = center + normalize(uv_rel) * (r * radius);
            }
        } else if (layer.sim_type == 7u) { // Heat Distortion
            let strength = layer.sim_p1 * 0.02;
            let speed = layer.sim_p2;
            let n = sin(tc.y * 40.0 + speed * 6.0) * cos(tc.x * 30.0 + speed * 4.0);
            tc.x += n * strength;
        }
    }

    if (layer.meshwarp_enabled == 1u) {
        let vp = max(globals.viewport_size, vec2<f32>(1.0, 1.0));
        let d_tl = vec2<f32>(layer.corner_top_left_x, layer.corner_top_left_y) / vp;
        let d_tr = vec2<f32>(layer.corner_top_right_x, layer.corner_top_right_y) / vp;
        let d_bl = vec2<f32>(layer.corner_bottom_left_x, layer.corner_bottom_left_y) / vp;
        let d_br = vec2<f32>(layer.corner_bottom_right_x, layer.corner_bottom_right_y) / vp;
        let u = tc.x;
        let v = tc.y;
        let top = mix(d_tl, d_tr, u);
        let bot = mix(d_bl, d_br, u);
        let disp = mix(top, bot, v);
        // One-step inverse approximation: sample opposite the displacement
        tc = vec2<f32>(tc.x - disp.x, tc.y + disp.y);
        local_pos = vec2<f32>(local_pos.x - disp.x * 2.0, local_pos.y + disp.y * 2.0);
    }
    var c = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    if (layer.layer_type == 0u) {
        let layer_color = vec4<f32>(layer.color_r, layer.color_g, layer.color_b, layer.color_a);
        if (layer.effect_blur_enabled == 1u) {
            let d_x = abs(local_pos.x) - 0.5;
            let d_y = abs(local_pos.y) - 0.5;
            let d = max(d_x, d_y);
            let alpha = 1.0 - smoothstep(-0.02 - blur_extend, 0.0 + blur_extend, d);
            c = vec4<f32>(layer_color.rgb, layer_color.a * alpha);
        } else if (layer.shape_params_y > 0.001) {
            // Rounded-corner solid via SDF
            let half_sz = vec2<f32>(0.5, 0.5);
            let q = abs(local_pos) - (half_sz - layer.shape_params_y);
            let d = length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - layer.shape_params_y;
            let alpha = 1.0 - smoothstep(-0.02 - blur_extend, 0.02 + blur_extend, d);
            c = vec4<f32>(layer_color.rgb, layer_color.a * alpha);
        } else {
            c = layer_color;
        }
    } else if (layer.layer_type == 1u) {
        if (layer.effect_blur_enabled == 1u) {
            // --- Gaussian Blur (13-tap single-pass separable approximation) ---
            let texel_size = 1.0 / globals.viewport_size;
            let offset = layer.effect_blur_radius * texel_size;

            var color_sum = sample_diffuse(tc) * 0.1111;
            color_sum += sample_diffuse(tc + vec2<f32>(offset.x, 0.0)) * 0.1053;
            color_sum += sample_diffuse(tc - vec2<f32>(offset.x, 0.0)) * 0.1053;
            color_sum += sample_diffuse(tc + vec2<f32>(offset.x * 2.0, 0.0)) * 0.0877;
            color_sum += sample_diffuse(tc - vec2<f32>(offset.x * 2.0, 0.0)) * 0.0877;
            color_sum += sample_diffuse(tc + vec2<f32>(offset.x * 3.0, 0.0)) * 0.0660;
            color_sum += sample_diffuse(tc - vec2<f32>(offset.x * 3.0, 0.0)) * 0.0660;
            color_sum += sample_diffuse(tc + vec2<f32>(offset.x * 4.0, 0.0)) * 0.0440;
            color_sum += sample_diffuse(tc - vec2<f32>(offset.x * 4.0, 0.0)) * 0.0440;
            color_sum += sample_diffuse(tc + vec2<f32>(offset.x * 5.0, 0.0)) * 0.0252;
            color_sum += sample_diffuse(tc - vec2<f32>(offset.x * 5.0, 0.0)) * 0.0252;
            color_sum += sample_diffuse(tc + vec2<f32>(offset.x * 6.0, 0.0)) * 0.0128;
            color_sum += sample_diffuse(tc - vec2<f32>(offset.x * 6.0, 0.0)) * 0.0128;
            color_sum += sample_diffuse(tc + vec2<f32>(0.0, offset.y)) * 0.1053;
            color_sum += sample_diffuse(tc - vec2<f32>(0.0, offset.y)) * 0.1053;
            color_sum += sample_diffuse(tc + vec2<f32>(0.0, offset.y * 2.0)) * 0.0877;
            color_sum += sample_diffuse(tc - vec2<f32>(0.0, offset.y * 2.0)) * 0.0877;
            color_sum += sample_diffuse(tc + vec2<f32>(0.0, offset.y * 3.0)) * 0.0660;
            color_sum += sample_diffuse(tc - vec2<f32>(0.0, offset.y * 3.0)) * 0.0660;
            color_sum += sample_diffuse(tc + vec2<f32>(0.0, offset.y * 4.0)) * 0.0440;
            color_sum += sample_diffuse(tc - vec2<f32>(0.0, offset.y * 4.0)) * 0.0440;
            color_sum += sample_diffuse(tc + vec2<f32>(0.0, offset.y * 5.0)) * 0.0252;
            color_sum += sample_diffuse(tc - vec2<f32>(0.0, offset.y * 5.0)) * 0.0252;
            color_sum += sample_diffuse(tc + vec2<f32>(0.0, offset.y * 6.0)) * 0.0128;
            color_sum += sample_diffuse(tc - vec2<f32>(0.0, offset.y * 6.0)) * 0.0128;
            c = color_sum;
        } else {
            c = sample_diffuse(tc);
        }
    } else if (layer.layer_type == 2u) {
        let alpha = shape_sdf_alpha(local_pos, blur_extend);
        let layer_color = vec4<f32>(layer.color_r, layer.color_g, layer.color_b, layer.color_a);
        var shape_color = layer_color;
        if (layer.fill_type == 1u) {
            let d = vec2<f32>(layer.grad_end_x - layer.grad_start_x, layer.grad_end_y - layer.grad_start_y);
            let len_sq = dot(d, d);
            if (len_sq > 0.001) {
                let t = clamp(dot(local_pos - vec2<f32>(layer.grad_start_x, layer.grad_start_y), d) / len_sq, 0.0, 1.0);
                shape_color = mix(vec4<f32>(layer.grad_color1_r, layer.grad_color1_g, layer.grad_color1_b, layer.grad_color1_a), vec4<f32>(layer.grad_color2_r, layer.grad_color2_g, layer.grad_color2_b, layer.grad_color2_a), t);
            }
        } else if (layer.fill_type == 2u) {
            let center = vec2<f32>(layer.grad_center_x, layer.grad_center_y);
            let dist = length(local_pos - center);
            let t = clamp(dist / max(layer.grad_radius, 0.001), 0.0, 1.0);
            shape_color = mix(vec4<f32>(layer.grad_color1_r, layer.grad_color1_g, layer.grad_color1_b, layer.grad_color1_a), vec4<f32>(layer.grad_color2_r, layer.grad_color2_g, layer.grad_color2_b, layer.grad_color2_a), t);
        }
        c = vec4<f32>(shape_color.rgb, shape_color.a * alpha);

        // GPU Shape Stroke (over fill along SDF boundary)
        if (layer.shape_stroke_width > 0.0 && layer.shape_stroke_a > 0.001) {
            let d = shape_sdf_distance(local_pos);
            let min_dim = max(min(layer.shape_size_x, layer.shape_size_y), 1.0);
            let sw_local = (layer.shape_stroke_width * 0.5) / min_dim;
            let aa = max(1.0 / min_dim, 0.006) + blur_extend;
            let angle = atan2(local_pos.y, local_pos.x);
            let stroke_cov = (1.0 - smoothstep(max(sw_local - aa, 0.0), sw_local + aa, abs(d)))
                * trim_shape_alpha(angle, layer.trim_start, layer.trim_end, layer.trim_offset);
            let sa = layer.shape_stroke_a * stroke_cov;
            let out_a = sa + c.a * (1.0 - sa);
            if (out_a > 0.0001) {
                let srgb = vec3<f32>(layer.shape_stroke_r, layer.shape_stroke_g, layer.shape_stroke_b);
                let out_rgb = (srgb * sa + c.rgb * c.a * (1.0 - sa)) / out_a;
                c = vec4<f32>(out_rgb, out_a);
            }
        }

        // 3D Extrusion: pseudo-3D depth shading based on distance from shape edge
        if ((layer.extrusion_depth > 0.01 || layer.bevel_depth > 0.01) && alpha > 0.01) {
            var edge_dist = 0.0;
            if (layer.shape_type == 0u) {
                let d_x = abs(local_pos.x) - 0.5;
                let d_y = abs(local_pos.y) - 0.5;
                edge_dist = -max(d_x, d_y);
            } else if (layer.shape_type == 1u) {
                edge_dist = 0.5 - length(local_pos);
            } else {
                edge_dist = 0.1;
            }
            edge_dist = clamp(edge_dist * 2.0, 0.0, 1.0);

            let depth_factor = 1.0 - layer.extrusion_depth * 0.003;
            let extrusion_shade = mix(depth_factor, 1.0, edge_dist);

            let bevel_factor = 1.0 + layer.bevel_depth * 0.02 * (1.0 - smoothstep(0.0, 0.3, edge_dist));

            let final_shade = clamp(extrusion_shade * bevel_factor, 0.2, 1.0);
            c = vec4<f32>(c.rgb * final_shade, c.a);
        }
    } else if (layer.layer_type == 3u) {
        c = vec4<f32>(layer.color_r, layer.color_g, layer.color_b, layer.color_a);
    } else if (layer.layer_type == 7u) {
        let vp = max(globals.viewport_size, vec2<f32>(1.0, 1.0));
        let screen_uv = clamp(clip_pos / vp, vec2<f32>(0.0), vec2<f32>(1.0));
        let sample_backdrop = fn_sample_backdrop_uv(screen_uv);
        if (layer.effect_blur_enabled == 1u) {
            let texel = 1.0 / vp;
            let offset = layer.effect_blur_radius * texel;
            var sum = fn_sample_backdrop_uv(screen_uv) * 0.1111;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(offset.x, 0.0)) * 0.1053;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(offset.x, 0.0)) * 0.1053;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(offset.x * 2.0, 0.0)) * 0.0877;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(offset.x * 2.0, 0.0)) * 0.0877;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(offset.x * 3.0, 0.0)) * 0.0660;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(offset.x * 3.0, 0.0)) * 0.0660;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(offset.x * 4.0, 0.0)) * 0.0440;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(offset.x * 4.0, 0.0)) * 0.0440;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(offset.x * 5.0, 0.0)) * 0.0252;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(offset.x * 5.0, 0.0)) * 0.0252;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(offset.x * 6.0, 0.0)) * 0.0128;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(offset.x * 6.0, 0.0)) * 0.0128;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(0.0, offset.y)) * 0.1053;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(0.0, offset.y)) * 0.1053;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(0.0, offset.y * 2.0)) * 0.0877;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(0.0, offset.y * 2.0)) * 0.0877;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(0.0, offset.y * 3.0)) * 0.0660;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(0.0, offset.y * 3.0)) * 0.0660;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(0.0, offset.y * 4.0)) * 0.0440;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(0.0, offset.y * 4.0)) * 0.0440;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(0.0, offset.y * 5.0)) * 0.0252;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(0.0, offset.y * 5.0)) * 0.0252;
            sum += fn_sample_backdrop_uv(screen_uv + vec2<f32>(0.0, offset.y * 6.0)) * 0.0128;
            sum += fn_sample_backdrop_uv(screen_uv - vec2<f32>(0.0, offset.y * 6.0)) * 0.0128;
            c = sum;
        } else {
            c = sample_backdrop;
        }
    } else if (layer.layer_type == 8u) {
        c = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // ── GPU Procedural Fractal Noise Generator ──
    if (layer.sim_enabled == 1u && layer.sim_type == 1u) {
        let contrast = layer.sim_p1;
        let brightness = layer.sim_p2;
        let evolution = layer.sim_p3;
        let complexity = clamp(i32(layer.sim_p4), 1, 6);
        let n_val = gpu_fbm2d(tc * 6.0 + vec2<f32>(evolution * 0.5, evolution * 0.3), complexity);
        let f_col = clamp((n_val - 0.5) * contrast + 0.5 + brightness, 0.0, 1.0);
        c = vec4<f32>(f_col, f_col, f_col, 1.0);
    }

    // ── Chromatic Aberration: radial RGB separation ──
    if (layer.effect_ca_enabled == 1u) {
        let center = vec2<f32>(0.5, 0.5);
        let dir = normalize(tc - center);
        let shift_r = tc + dir * vec2<f32>(layer.effect_ca_shift_r / globals.viewport_size.x);
        let shift_b = tc + dir * vec2<f32>(layer.effect_ca_shift_b / globals.viewport_size.y);
        let r = sample_diffuse(shift_r).r;
        let b = sample_diffuse(shift_b).b;
        c = vec4<f32>(r, c.g, b, c.a);
    }

    // ── Motion Blur: directional blur based on per-pixel velocity ──
    if (layer.motionblur_enabled == 1u) {
        let vel = vec2<f32>(layer.motionblur_velocity_x, layer.motionblur_velocity_y);
        if (layer.blend_mode == 255u) {
            let samples = max(layer.motionblur_samples, 2u);
            let phase = clamp(layer.motionblur_shutter, -1.0, 1.0);
            let texel = vec2<f32>(1.0) / globals.viewport_size;
            var blur_color = vec4<f32>(0.0);
            for (var s = 0u; s < samples; s = s + 1u) {
                let t = (f32(s) / f32(samples - 1u)) - 0.5 + phase;
                let uv = clamp(tc + vel * texel * t, vec2<f32>(0.0), vec2<f32>(1.0));
                blur_color += sample_diffuse(uv);
            }
            c = blur_color / f32(samples);
        } else {
            let speed = length(vel);
            if (speed > 0.01) {
                let texel = vec2<f32>(1.0) / globals.viewport_size;
                let dir = normalize(vel) * texel;
                let max_offset = speed * layer.motionblur_shutter;
                let samples = max(layer.motionblur_samples, 1u);
                var blur_color = c;
                var blur_weight = 1.0;
                for (var s = 1u; s <= samples; s = s + 1u) {
                    let t = f32(s) / f32(samples);
                    let offset = dir * max_offset * t;
                    blur_color += sample_diffuse(tc + offset);
                    blur_weight += 1.0;
                }
                for (var s = 1u; s <= samples; s = s + 1u) {
                    let t = f32(s) / f32(samples);
                    let offset = dir * max_offset * t;
                    blur_color += sample_diffuse(tc - offset);
                    blur_weight += 1.0;
                }
                c = blur_color / blur_weight;
            }
        }
    }

    // ── GPU Layer Styles (sim_enabled == 2u) ──
    if (layer.sim_enabled == 2u) {
        let texel = vec2<f32>(1.0) / max(globals.viewport_size, vec2<f32>(1.0, 1.0));
        let shadow_rgb = vec3<f32>(
            layer.effect_shadow_color_r,
            layer.effect_shadow_color_g,
            layer.effect_shadow_color_b
        );
        if (layer.sim_type == 0u || layer.sim_type == 1u) {
            // 0 = Drop Shadow, 1 = Outer Glow
            let shadow_offset = select(vec2<f32>(0.0), vec2<f32>(layer.sim_p1, layer.sim_p2) * texel, layer.sim_type == 0u);
            let radius = max(layer.sim_p3, 0.5);
            let step_uv = (radius / 3.0) * texel;
            var alpha_sum = 0.0;
            var weight_sum = 0.0;
            for (var iy = -3; iy <= 3; iy = iy + 1) {
                for (var ix = -3; ix <= 3; ix = ix + 1) {
                    let d2 = f32(ix * ix + iy * iy);
                    let w = exp(-d2 / 4.5);
                    let suv = clamp(
                        tc - shadow_offset + vec2<f32>(f32(ix), f32(iy)) * step_uv,
                        vec2<f32>(0.0),
                        vec2<f32>(1.0)
                    );
                    alpha_sum += sample_diffuse(suv).a * w;
                    weight_sum += w;
                }
            }
            let shadow_a = clamp(
                (alpha_sum / max(weight_sum, 0.0001)) * layer.effect_shadow_opacity,
                0.0,
                1.0
            );
            let out_a = c.a + shadow_a * (1.0 - c.a);
            let out_rgb = select(
                vec3<f32>(0.0),
                (c.rgb * c.a + shadow_rgb * shadow_a * (1.0 - c.a)) / out_a,
                out_a > 0.0001
            );
            c = vec4<f32>(out_rgb, out_a);
        } else if (layer.sim_type == 2u || layer.sim_type == 3u) {
            // 2 = Inner Glow, 3 = Inner Shadow
            let shadow_offset = select(vec2<f32>(0.0), vec2<f32>(layer.sim_p1, layer.sim_p2) * texel, layer.sim_type == 3u);
            let radius = max(layer.sim_p3, 0.5);
            let step_uv = (radius / 3.0) * texel;
            var inv_sum = 0.0;
            var weight_sum = 0.0;
            for (var iy = -3; iy <= 3; iy = iy + 1) {
                for (var ix = -3; ix <= 3; ix = ix + 1) {
                    let d2 = f32(ix * ix + iy * iy);
                    let w = exp(-d2 / 4.5);
                    let suv = clamp(
                        tc - shadow_offset + vec2<f32>(f32(ix), f32(iy)) * step_uv,
                        vec2<f32>(0.0),
                        vec2<f32>(1.0)
                    );
                    inv_sum += (1.0 - sample_diffuse(suv).a) * w;
                    weight_sum += w;
                }
            }
            let inner_factor = clamp(
                (inv_sum / max(weight_sum, 0.0001)) * layer.effect_shadow_opacity,
                0.0,
                1.0
            ) * step(0.01, c.a);
            c = vec4<f32>(mix(c.rgb, shadow_rgb, inner_factor), c.a);
        } else if (layer.sim_type == 4u) {
            // 4 = Layer Style Stroke
            let radius = clamp(layer.sim_p3, 0.5, 32.0);
            let step_uv = (radius / 3.0) * texel;
            var max_a = c.a;
            for (var iy = -3; iy <= 3; iy = iy + 1) {
                for (var ix = -3; ix <= 3; ix = ix + 1) {
                    if (f32(ix * ix + iy * iy) <= 10.0) {
                        let suv = clamp(
                            tc + vec2<f32>(f32(ix), f32(iy)) * step_uv,
                            vec2<f32>(0.0),
                            vec2<f32>(1.0)
                        );
                        max_a = max(max_a, sample_diffuse(suv).a);
                    }
                }
            }
            let stroke_a = clamp((max_a - c.a) * layer.effect_shadow_opacity, 0.0, 1.0);
            let out_a = c.a + stroke_a * (1.0 - c.a);
            let out_rgb = select(
                vec3<f32>(0.0),
                (c.rgb * c.a + shadow_rgb * stroke_a * (1.0 - c.a)) / out_a,
                out_a > 0.0001
            );
            c = vec4<f32>(out_rgb, out_a);
        } else if (layer.sim_type == 5u) {
            // 5 = Satin
            let off = vec2<f32>(layer.sim_p1, layer.sim_p2) * texel;
            let a1 = sample_diffuse(clamp(tc + off, vec2<f32>(0.0), vec2<f32>(1.0))).a;
            let a2 = sample_diffuse(clamp(tc - off, vec2<f32>(0.0), vec2<f32>(1.0))).a;
            let satin_factor = clamp(abs(a1 - a2) * layer.effect_shadow_opacity, 0.0, 1.0) * step(0.01, c.a);
            c = vec4<f32>(mix(c.rgb, shadow_rgb, satin_factor), c.a);
        }
    }

    // ── Extended GPU Effects (sim_enabled == 3u) ──
    if (layer.sim_enabled == 3u) {
        if (layer.sim_type <= 49u) {
            c = apply_extended_gpu_effects_a(c, tc, local_pos);
        } else {
            c = apply_extended_gpu_effects_b(c, tc, local_pos);
        }
    }

    // ── Glow: resolution-independent Gaussian disk bloom (including outer halo on transparent pixels) ──
    if (layer.glow_enabled == 1u) {
        let vp = max(globals.viewport_size, vec2<f32>(1.0, 1.0));
        let aspect = max(vp.x / vp.y, 0.1);
        let radius_y = clamp(layer.glow_radius / 540.0, 0.002, 0.14);
        let gr = vec2<f32>(radius_y / aspect, radius_y);
        let thresh = max(layer.glow_threshold, 0.001);

        var bloom = vec3<f32>(0.0);
        var weight_sum = 0.0;

        // Center sample
        let l_center = dot(c.rgb, vec3<f32>(0.299, 0.587, 0.114)) * c.a;
        weight_sum += 1.0;
        if (l_center > thresh) {
            bloom += c.rgb * c.a * ((l_center - thresh) / max(l_center, 0.001));
        }

        // 7 concentric rings x 16 staggered angles eliminates discrete parallel stripes on thin beams
        for (var r = 0; r < 7; r = r + 1) {
            let t = (f32(r) + 0.5) / 7.0;
            let ring_w = exp(-3.2 * t * t);
            let ring_r = gr * t;
            let phase = f32(r) * 0.19634954; // pi / 16 stagger
            for (var s = 0; s < 16; s = s + 1) {
                let ang = f32(s) * 0.39269908 + phase;
                let offset = vec2<f32>(cos(ang), sin(ang)) * ring_r;
                let sc = sample_diffuse(clamp(tc + offset, vec2<f32>(0.0), vec2<f32>(1.0)));
                let lum = dot(sc.rgb, vec3<f32>(0.299, 0.587, 0.114)) * sc.a;
                weight_sum += ring_w;
                if (lum > thresh) {
                    bloom += sc.rgb * sc.a * ((lum - thresh) / max(lum, 0.001)) * ring_w;
                }
            }
        }
        bloom = (bloom / max(weight_sum, 0.001)) * layer.glow_intensity * 2.4;

        let gc = vec3<f32>(layer.glow_color_r, layer.glow_color_g, layer.glow_color_b);
        let gc_lum = max(dot(gc, vec3<f32>(0.333)), 0.001);
        let added = bloom * (gc / gc_lum);
        let added_peak = clamp(max(added.r, max(added.g, added.b)), 0.0, 1.0);
        if (added_peak > 0.001 || c.a > 0.01) {
            let out_a = clamp(c.a + added_peak * (1.0 - c.a), 0.0, 1.0);
            c = vec4<f32>(clamp(c.rgb * c.a + added, vec3<f32>(0.0), vec3<f32>(1.0)), out_a);
        }
    }

    // ── Lens Flare ──
    if (layer.flare_enabled == 1u && layer.flare_intensity > 0.0) {
        let flare_center = clamp(
            vec2<f32>(layer.flare_pos_x, layer.flare_pos_y),
            vec2<f32>(0.0),
            vec2<f32>(1.0)
        );
        let d_norm = distance(tc_in, flare_center) * 2.0;

        let core_radius = 0.02;
        let core = exp(-d_norm * d_norm / (core_radius * core_radius)) * layer.flare_intensity;
        let ring_phase = d_norm * 12.0;
        let ring = sin(ring_phase) * 0.3 + 0.5;
        let ring_mask = exp(-d_norm * 3.0);
        let rings = ring * ring_mask * layer.flare_intensity * 0.3;
        let to_center = tc_in - flare_center;
        let streak_h = exp(-abs(to_center.y) * 80.0) * exp(-abs(to_center.x) * 8.0);
        let streak_v = exp(-abs(to_center.x) * 80.0) * exp(-abs(to_center.y) * 8.0);
        let streaks = (streak_h + streak_v) * layer.flare_intensity * 0.4;
        let flare_total = min((core + rings + streaks) * layer.flare_threshold, 4.0);

        if (flare_total >= 0.002) {
            let flare_color = floor(
                clamp(
                    vec3<f32>(layer.flare_color_r, layer.flare_color_g, layer.flare_color_b),
                    vec3<f32>(0.0),
                    vec3<f32>(1.0)
                ) * 255.0
            );
            let flare_pixels = floor(clamp(c.rgb * 255.0 + flare_color * flare_total, vec3<f32>(0.0), vec3<f32>(255.0)));
            c = vec4<f32>(flare_pixels / 255.0, c.a);
        }
    }

    return c;
}

// ── Layer Style Helpers ────────────────────────────────────────────────────

