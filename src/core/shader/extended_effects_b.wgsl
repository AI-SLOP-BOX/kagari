fn apply_extended_gpu_effects_b(c_in: vec4<f32>, tc: vec2<f32>, local_pos: vec2<f32>) -> vec4<f32> {
    var c = c_in;
    let vp = max(globals.viewport_size, vec2<f32>(1.0, 1.0));
    let texel = vec2<f32>(1.0) / vp;
        if (layer.sim_type == 50u) {
            // MedianFilter / BilateralFilter (16-tap 2-ring edge-preserving filter)
            let d = layer.sim_p1 * texel;
            var acc = c;
            var wsum = 1.0;
            let is_bilat = layer.sim_p3 > 0.5;
            let sigma2 = max(layer.sim_p2 * layer.sim_p2, 0.001);
            for (var ring = 1; ring <= 2; ring = ring + 1) {
                let rf = f32(ring) * 0.5;
                let phase = f32(ring) * 0.392699;
                for (var i = 0; i < 8; i = i + 1) {
                    let ang = f32(i) * 0.785398 + phase;
                    let s = sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * d * rf, vec2<f32>(0.0), vec2<f32>(1.0)));
                    var w = select(0.6, 1.0, ring == 1);
                    if (is_bilat) {
                        let dc = s.rgb - c.rgb;
                        w *= exp(-dot(dc, dc) / sigma2);
                    }
                    acc += s * w;
                    wsum += w;
                }
            }
            c = acc / wsum;
        } else if (layer.sim_type == 51u) {
            // MotionTile
            let center = vec2<f32>(layer.sim_p1, layer.sim_p2);
            let out_scale = vec2<f32>(layer.sim_p3, layer.sim_p4);
            let tile_scale = vec2<f32>(layer.tint_black_r, layer.tint_black_g);
            let rel = (tc - 0.5) * out_scale / tile_scale + center + vec2<f32>(layer.tint_black_a, 0.0);
            var tuv = fract(rel);
            if (layer.tint_black_b > 0.5) {
                let fl = floor(rel);
                if (i32(abs(fl.x)) % 2 == 1) { tuv.x = 1.0 - tuv.x; }
                if (i32(abs(fl.y)) % 2 == 1) { tuv.y = 1.0 - tuv.y; }
            }
            c = sample_diffuse(clamp(tuv, vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 52u) {
            // Transform
            let anc = vec2<f32>(layer.tint_black_r, layer.tint_black_g);
            let pos = vec2<f32>(layer.sim_p1, layer.sim_p2);
            let scl = vec2<f32>(layer.sim_p3, layer.sim_p4);
            let ang = -layer.tint_black_b;
            let p = tc - pos;
            let ca = cos(ang);
            let sa = sin(ang);
            var rot = vec2<f32>(p.x * ca - p.y * sa, p.x * sa + p.y * ca);
            rot.x -= tan(layer.tint_white_r) * rot.y;
            let uv = rot / scl + anc;
            if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
                c = vec4<f32>(0.0);
            } else {
                c = sample_diffuse(uv);
                c.a *= layer.tint_black_a;
            }
        } else if (layer.sim_type == 53u) {
            // PageTurn
            let fp = vec2<f32>(layer.sim_p1, layer.sim_p2);
            let dir = vec2<f32>(cos(layer.sim_p4), sin(layer.sim_p4));
            let d = dot(tc - fp, dir);
            if (d > 0.0) {
                if (d < layer.sim_p3) {
                    let shade = 0.7 + 0.3 * sin(d / layer.sim_p3 * 3.14159);
                    c = vec4<f32>(vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b) * shade, layer.effect_shadow_color_a);
                } else {
                    c = vec4<f32>(0.0);
                }
            }
        } else if (layer.sim_type == 54u) {
            // BendIt
            let off = mix(layer.sim_p1, layer.sim_p2, tc.y) * 0.002;
            let buv = vec2<f32>(tc.x - off * sin(tc.y * 3.14159), tc.y);
            if (buv.x < 0.0 || buv.x > 1.0) {
                c = vec4<f32>(0.0);
            } else {
                c = sample_diffuse(buv);
            }
        } else if (layer.sim_type == 55u) {
            // GlitchDisplacement
            let band = floor(tc.y * 32.0);
            let rnd = fract(sin(band * 91.7 + layer.sim_p2 * 13.3) * 43758.5453) - 0.5;
            let disp = rnd * layer.sim_p1 * 0.002;
            let r = sample_diffuse(clamp(vec2<f32>(tc.x + disp * 1.4, tc.y), vec2<f32>(0.0), vec2<f32>(1.0))).r;
            let g = sample_diffuse(clamp(vec2<f32>(tc.x + disp, tc.y), vec2<f32>(0.0), vec2<f32>(1.0))).g;
            let b = sample_diffuse(clamp(vec2<f32>(tc.x - disp * 1.4, tc.y), vec2<f32>(0.0), vec2<f32>(1.0))).b;
            c = vec4<f32>(r, g, b, c.a);
        } else if (layer.sim_type == 56u) {
            // PixelSort
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            if (luma > layer.sim_p1) {
                var acc = c;
                for (var i = 1; i <= 4; i = i + 1) {
                    let suv = clamp(tc + vec2<f32>(f32(i) * 2.0 * texel.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
                    acc = max(acc, sample_diffuse(suv));
                }
                c = vec4<f32>(acc.rgb, c.a);
            }
        } else if (layer.sim_type == 57u) {
            // CrossHatch
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let px = tc * vp;
            let gap = layer.sim_p1;
            let d1 = abs(((px.x + px.y) % gap) - gap * 0.5);
            let d2 = abs(((px.x - px.y + 4096.0) % gap) - gap * 0.5);
            var ink = 1.0;
            if (luma < layer.sim_p2 && d1 < 1.0) { ink = 0.15; }
            if (luma < layer.sim_p2 * 0.5 && d2 < 1.0) { ink = 0.05; }
            c = vec4<f32>(c.rgb * ink, c.a);
        } else if (layer.sim_type == 58u) {
            // GodRays (24-sample volumetric shafts)
            let sun = vec2<f32>(layer.sim_p1, layer.sim_p2);
            var delta = (tc - sun) / 24.0;
            var suv = tc;
            var illum = 1.0;
            var ray = vec3<f32>(0.0);
            for (var i = 0; i < 24; i = i + 1) {
                suv -= delta;
                let s = sample_diffuse(clamp(suv, vec2<f32>(0.0), vec2<f32>(1.0)));
                ray += s.rgb * illum * layer.sim_p4 * 0.04;
                illum *= layer.sim_p3;
            }
            c = vec4<f32>(clamp(c.rgb + ray, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 59u) {
            // OpticalFlares
            let fc = vec2<f32>(layer.sim_p1, layer.sim_p2);
            let d = length((tc - fc) * vec2<f32>(vp.x / vp.y, 1.0)) / layer.sim_p4;
            let glow = exp(-d * d * 24.0) * layer.sim_p3;
            let streak = exp(-abs(tc.y - fc.y) * 90.0) * exp(-abs(tc.x - fc.x) * 4.0) * layer.sim_p3 * 0.5;
            let fl = vec3<f32>(1.0, 0.85, 0.65) * (glow + streak);
            c = vec4<f32>(clamp(c.rgb + fl, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 60u) {
            // StarField
            let grid = floor(tc * (20.0 + sqrt(layer.sim_p1)));
            let rnd = fract(sin(dot(grid, vec2<f32>(127.1, 311.7)) + layer.sim_p2) * 43758.5453);
            if (rnd > 0.96) {
                let star = (rnd - 0.96) * 25.0;
                c = vec4<f32>(clamp(c.rgb + vec3<f32>(star), vec3<f32>(0.0), vec3<f32>(1.0)), max(c.a, star));
            }
        } else if (layer.sim_type == 61u) {
            // LightningArc
            let a = vec2<f32>(layer.sim_p1, layer.sim_p2);
            let b = vec2<f32>(layer.sim_p3, layer.sim_p4);
            let ab = b - a;
            let t = clamp(dot(tc - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
            let jitter = (fract(sin(floor(t * 24.0) * 47.3 + layer.tint_black_r) * 43758.5453) - 0.5) * 0.04 * sin(t * 3.14159);
            let perp = normalize(vec2<f32>(-ab.y, ab.x) + vec2<f32>(0.0001));
            let p_arc = a + ab * t + perp * jitter;
            let d = length(tc - p_arc);
            let arc = exp(-d * 180.0) + exp(-d * 40.0) * layer.tint_black_g * 0.4;
            let col = vec3<f32>(0.65, 0.85, 1.0) * arc;
            c = vec4<f32>(clamp(c.rgb + col, vec3<f32>(0.0), vec3<f32>(1.0)), max(c.a, clamp(arc, 0.0, 1.0)));
        } else if (layer.sim_type == 62u) {
            // LaserBeam
            let a = vec2<f32>(layer.sim_p1, layer.sim_p2);
            let b = mix(a, vec2<f32>(layer.sim_p3, layer.sim_p4), layer.tint_white_r);
            let ab = b - a;
            let t = clamp(dot(tc - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
            let d = length(tc - (a + ab * t)) * min(vp.x, vp.y);
            let thick = mix(layer.tint_white_g, layer.tint_white_b, t);
            let core_m = smoothstep(thick, 0.0, d);
            let glow_m = exp(-d / max(thick * 2.0, 1.0));
            let beam = vec3<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b) * core_m
                     + vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b) * glow_m;
            c = vec4<f32>(clamp(c.rgb + beam, vec3<f32>(0.0), vec3<f32>(1.0)), max(c.a, clamp(core_m + glow_m * 0.5, 0.0, 1.0)));
        } else if (layer.sim_type == 63u) {
            // PerlinFlow
            let p = tc * (layer.sim_p1 * 0.1 + 2.0) + vec2<f32>(layer.sim_p2, layer.sim_p2 * 0.7);
            let nx = sin(p.x * 3.1 + cos(p.y * 2.7)) * 0.015;
            let ny = cos(p.y * 3.3 + sin(p.x * 2.3)) * 0.015;
            c = sample_diffuse(clamp(tc + vec2<f32>(nx, ny), vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 64u) {
            // FbmTurbulence
            var n = 0.0;
            var freq = 4.0;
            var amp = 0.5;
            let octs = i32(layer.sim_p1);
            for (var i = 0; i < 6; i = i + 1) {
                if (i >= octs) { break; }
                let q = tc * freq + vec2<f32>(layer.sim_p3 * f32(i + 1));
                n += (sin(q.x) * cos(q.y) * 0.5 + 0.5) * amp;
                freq *= 2.0;
                amp *= 0.5;
            }
            let off = (n - 0.5) * layer.sim_p2 * 0.002;
            c = sample_diffuse(clamp(tc + vec2<f32>(off, off), vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 65u) {
            // VRHorizon
            let d = tc - 0.5;
            let ca = cos(layer.sim_p3);
            let sa = sin(layer.sim_p3);
            let rot = vec2<f32>(d.x * ca - d.y * sa, d.x * sa + d.y * ca);
            let uv = fract(rot + 0.5 + vec2<f32>(layer.sim_p2 / 6.2831853, layer.sim_p1 / 3.1415926));
            c = sample_diffuse(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 66u) {
            // CCPixelPolly
            let cell = floor(tc * 12.0);
            let rnd = vec2<f32>(
                fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5,
                fract(sin(dot(cell, vec2<f32>(39.346, 11.135))) * 43758.5453) - 0.5
            );
            let suv = tc - rnd * layer.sim_p1 * 0.35;
            if (suv.x < 0.0 || suv.x > 1.0 || suv.y < 0.0 || suv.y > 1.0) {
                c = vec4<f32>(0.0);
            } else {
                c = sample_diffuse(suv);
            }
        } else if (layer.sim_type == 67u) {
            // Colorama
            let luma = fract(dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) + layer.sim_p2 + layer.sim_p1 * 0.1);
            let pal = 0.5 + 0.5 * cos(6.2831853 * (luma + vec3<f32>(0.0, 0.33, 0.67)));
            c = vec4<f32>(pal, c.a);
        } else if (layer.sim_type == 68u) {
            // GradientMap
            let luma = clamp(dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
            let low = vec3<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b);
            let mid = vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b);
            let hi = vec3<f32>(layer.tint_white_r, layer.tint_white_g, layer.tint_white_b);
            let mapped = select(mix(mid, hi, (luma - 0.5) * 2.0), mix(low, mid, luma * 2.0), luma < 0.5);
            c = vec4<f32>(mapped, c.a);
        } else if (layer.sim_type == 69u) {
            // RefractionLens
            let d = tc - 0.5;
            let dist = length(d);
            if (dist < layer.sim_p1 && dist > 0.0001) {
                let k = (1.0 - dist / layer.sim_p1) * (layer.sim_p2 - 1.0);
                c = sample_diffuse(clamp(tc - d * k, vec2<f32>(0.0), vec2<f32>(1.0)));
            }
        } else if (layer.sim_type == 70u) {
            // ChannelCombiner
            let luma = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let hsl = rgb_to_hsl(c.rgb);
            var val = luma;
            let f_idx = i32(round(layer.sim_p1));
            if (f_idx == 0) { val = c.r; }
            else if (f_idx == 1) { val = c.g; }
            else if (f_idx == 2) { val = c.b; }
            else if (f_idx == 3) { val = c.a; }
            else if (f_idx == 5) { val = hsl.x; }
            else if (f_idx == 6) { val = hsl.z; }
            else if (f_idx == 7) { val = hsl.y; }
            else if (f_idx == 8) { val = min(c.r, min(c.g, c.b)); }
            else if (f_idx == 9) { val = max(c.r, max(c.g, c.b)); }
            if (layer.sim_p3 > 0.5) { val = 1.0 - val; }
            let t_idx = i32(round(layer.sim_p2));
            if (t_idx == 0) { c.r = val; }
            else if (t_idx == 1) { c.g = val; }
            else if (t_idx == 2) { c.b = val; }
            else if (t_idx == 3) { c.a = val; }
            else if (t_idx == 4) { c = vec4<f32>(val, val, val, c.a); }
            else if (t_idx == 5) { c = vec4<f32>(val, val, val, val); }
            else if (t_idx == 6) { c = vec4<f32>(hsl_to_rgb(vec3<f32>(hsl.x, hsl.y, val)), c.a); }
        } else if (layer.sim_type == 71u) {
            // CameraLensBlur (24-tap 3-ring bokeh disk + highlight bloom)
            if (layer.sim_p1 > 0.1) {
                let r = layer.sim_p1 * texel;
                var acc = c;
                var wsum = 1.0;
                for (var ring = 1; ring <= 3; ring = ring + 1) {
                    let rf = f32(ring) / 3.0;
                    let phase = f32(ring) * 0.392699;
                    for (var i = 0; i < 8; i = i + 1) {
                        let ang = f32(i) * 0.785398 + phase;
                        var s = sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * r * rf, vec2<f32>(0.0), vec2<f32>(1.0)));
                        let lum = dot(s.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
                        if (lum > layer.sim_p3) {
                            s = vec4<f32>(s.rgb * (1.0 + layer.sim_p2), s.a);
                        }
                        acc += s;
                        wsum += 1.0;
                    }
                }
                c = clamp(acc / wsum, vec4<f32>(0.0), vec4<f32>(1.0));
            }
        } else if (layer.sim_type == 72u) {
            // VRSphericalBlur
            if (layer.sim_p1 > 0.1) {
                let lat_scale = 1.0 / max(cos((tc.y - 0.5) * 3.14159), 0.2);
                let r = vec2<f32>(layer.sim_p1 * lat_scale, layer.sim_p1) * texel;
                var acc = c;
                for (var i = 0; i < 8; i = i + 1) {
                    let ang = f32(i) * 0.785398;
                    let suv = vec2<f32>(fract(tc.x + cos(ang) * r.x + 1.0), clamp(tc.y + sin(ang) * r.y, 0.0, 1.0));
                    acc += sample_diffuse(suv);
                }
                c = acc / 9.0;
            }
        } else if (layer.sim_type == 73u) {
            // AudioSpectrum (samples real FFT bands from t_matte)
            let rx = (tc.x - layer.sim_p3) / layer.tint_white_r;
            let ry = (tc.y - layer.sim_p4) / layer.tint_white_g;
            if (rx >= 0.0 && rx <= 1.0 && ry >= 0.0 && ry <= 1.0) {
                let band_idx = floor(rx * layer.sim_p1);
                let band_u = fract(rx * layer.sim_p1);
                let fft_val = textureSample(t_matte, s_matte, vec2<f32>((band_idx + 0.5) / max(layer.sim_p1, 1.0), 0.5)).r;
                let proc_val = 0.2 + 0.75 * fract(sin(band_idx * 17.3 + layer.tint_white_b) * 43758.5453);
                let amp = max(fft_val, proc_val * 0.15);
                if (band_u > 0.15 && band_u < 0.85 && (1.0 - ry) <= amp) {
                    let bar_col = mix(
                        vec3<f32>(layer.tint_black_r, layer.tint_black_g, layer.tint_black_b),
                        vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b),
                        1.0 - ry
                    );
                    c = vec4<f32>(mix(c.rgb, bar_col, layer.sim_p2), max(c.a, layer.sim_p2));
                }
            }
        } else if (layer.sim_type == 74u) {
            // FireAutomaton
            let fy = 1.0 - tc.y;
            let n1 = sin(tc.x * 18.0 + layer.sim_p2 * 3.1) * cos(tc.y * 12.0 + layer.sim_p2 * 4.7);
            let n2 = sin(tc.x * 37.0 - layer.sim_p2 * 5.3) * 0.5;
            let heat = clamp((1.0 - fy * 1.35) + (n1 + n2) * 0.25, 0.0, 1.0) * layer.sim_p1;
            if (heat > 0.05) {
                let flame = vec3<f32>(clamp(heat * 1.8, 0.0, 1.0), clamp(heat * 0.85, 0.0, 1.0), clamp(heat * 0.2, 0.0, 1.0));
                c = vec4<f32>(clamp(c.rgb + flame * 0.75, vec3<f32>(0.0), vec3<f32>(1.0)), max(c.a, clamp(heat, 0.0, 1.0)));
            }
        } else if (layer.sim_type == 75u) {
            // Curves (smooth S-curve contrast by channel)
            let ch = i32(round(layer.sim_p1));
            let s = c.rgb * c.rgb * (3.0 - 2.0 * c.rgb);
            if (ch == 0) { c = vec4<f32>(s, c.a); }
            else if (ch == 1) { c.r = s.r; }
            else if (ch == 2) { c.g = s.g; }
            else if (ch == 3) { c.b = s.b; }
        } else if (layer.sim_type == 76u) {
            // ColorGradeLUT (analytic filmic grade)
            let graded = clamp(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(0.95)) * 1.04 - vec3<f32>(0.01, 0.005, 0.0), vec3<f32>(0.0), vec3<f32>(1.0));
            c = vec4<f32>(mix(c.rgb, graded, layer.sim_p1), c.a);
        } else if (layer.sim_type == 77u) {
            // ZDepthFog
            let depth = 1.0 - dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let f = clamp((depth - layer.sim_p1) / max(layer.sim_p2 - layer.sim_p1, 0.001), 0.0, 1.0);
            let fc = vec3<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g, layer.effect_shadow_color_b);
            c = vec4<f32>(mix(c.rgb, fc, f * layer.effect_shadow_color_a), c.a);
        } else if (layer.sim_type == 78u) {
            // SSAO
            let r = layer.sim_p1 * texel;
            let l0 = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            var occ = 0.0;
            for (var i = 0; i < 8; i = i + 1) {
                let ang = f32(i) * 0.785398;
                let sc = sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * r, vec2<f32>(0.0), vec2<f32>(1.0)));
                let ls = dot(sc.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
                occ += max(ls - l0, 0.0);
            }
            let ao = clamp(1.0 - (occ / 8.0) * layer.sim_p2 * 2.0, 0.0, 1.0);
            c = vec4<f32>(c.rgb * ao, c.a);
        } else if (layer.sim_type == 79u) {
            // ReflectionMap
            if (tc.y > layer.sim_p1) {
                let dy = tc.y - layer.sim_p1;
                let ry = clamp(layer.sim_p1 - dy, 0.0, 1.0);
                let refl = sample_diffuse(vec2<f32>(tc.x, ry));
                let fade = clamp(1.0 - dy / layer.sim_p2, 0.0, 1.0) * layer.sim_p3;
                c = vec4<f32>(mix(c.rgb, refl.rgb, fade * refl.a), max(c.a, fade * refl.a));
            }
        } else if (layer.sim_type == 80u) {
            // CompoundBlur (samples source_layer via t_matte when available)
            let map_c = textureSample(t_matte, s_matte, clamp(tc, vec2<f32>(0.0), vec2<f32>(1.0)));
            let luma = dot(map_c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) * map_c.a;
            let r = layer.sim_p1 * luma * texel;
            if (layer.sim_p1 * luma > 0.1) {
                var acc = c;
                for (var i = 0; i < 8; i = i + 1) {
                    let ang = f32(i) * 0.785398;
                    acc += sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * r, vec2<f32>(0.0), vec2<f32>(1.0)));
                }
                c = acc / 9.0;
            }
        } else if (layer.sim_type == 81u) {
            // DisplacementMap (samples source_layer via t_matte)
            let map_c = textureSample(t_matte, s_matte, clamp(tc, vec2<f32>(0.0), vec2<f32>(1.0)));
            let off = vec2<f32>((map_c.r - 0.5) * layer.sim_p1, (map_c.g - 0.5) * layer.sim_p2) * texel;
            c = sample_diffuse(clamp(tc + off, vec2<f32>(0.0), vec2<f32>(1.0)));
        } else if (layer.sim_type == 82u) {
            // TemporalDenoise (edge-preserving spatial denoise)
            let r = (1.0 + layer.sim_p1 * 2.0) * texel;
            let thresh2 = max(layer.sim_p2 * layer.sim_p2, 0.0005);
            var acc = c;
            var wsum = 1.0;
            for (var i = 0; i < 8; i = i + 1) {
                let ang = f32(i) * 0.785398;
                let s = sample_diffuse(clamp(tc + vec2<f32>(cos(ang), sin(ang)) * r, vec2<f32>(0.0), vec2<f32>(1.0)));
                let dc = s.rgb - c.rgb;
                let w = exp(-dot(dc, dc) / thresh2) * layer.sim_p1;
                acc += s * w;
                wsum += w;
            }
            c = acc / wsum;
        } else if (layer.sim_type == 83u) {
            // PuppetPin IDW mesh warp (up to 4 pins in UV space)
            let pin_count = i32(round(layer.tint_white_b));
            var disp = vec2<f32>(0.0);
            var wsum = 0.0;
            if (pin_count >= 1) {
                let s0 = vec2<f32>(layer.sim_p1, layer.sim_p2);
                let d0 = vec2<f32>(layer.sim_p3, layer.sim_p4);
                let dist = distance(tc, d0);
                let w = 1.0 / (dist * dist + 0.002);
                disp += (s0 - d0) * w;
                wsum += w;
            }
            if (pin_count >= 2) {
                let s1 = vec2<f32>(layer.sim_p5, layer.sim_p6);
                let d1 = vec2<f32>(layer.tint_black_r, layer.tint_black_g);
                let dist = distance(tc, d1);
                let w = 1.0 / (dist * dist + 0.002);
                disp += (s1 - d1) * w;
                wsum += w;
            }
            if (pin_count >= 3) {
                let s2 = vec2<f32>(layer.tint_black_b, layer.tint_black_a);
                let d2 = vec2<f32>(layer.effect_shadow_color_r, layer.effect_shadow_color_g);
                let dist = distance(tc, d2);
                let w = 1.0 / (dist * dist + 0.002);
                disp += (s2 - d2) * w;
                wsum += w;
            }
            if (pin_count >= 4) {
                let s3 = vec2<f32>(layer.effect_shadow_color_b, layer.effect_shadow_color_a);
                let d3 = vec2<f32>(layer.tint_white_r, layer.tint_white_g);
                let dist = distance(tc, d3);
                let w = 1.0 / (dist * dist + 0.002);
                disp += (s3 - d3) * w;
                wsum += w;
            }
            if (wsum > 0.0) {
                let wuv = tc + disp / wsum;
                if (wuv.x < 0.0 || wuv.x > 1.0 || wuv.y < 0.0 || wuv.y > 1.0) {
                    c = vec4<f32>(0.0);
                } else {
                    c = sample_diffuse(wuv);
                }
            }
        } else if (layer.sim_type == 84u) {
            // CloneStamp circular brush dab sampling offset layer texture
            let d = length(local_pos);
            let cov = 1.0 - smoothstep(0.45, 0.5, d);
            let suv = clamp(tc + vec2<f32>(layer.sim_p1, layer.sim_p2), vec2<f32>(0.0), vec2<f32>(1.0));
            let sc = sample_diffuse(suv);
            c = vec4<f32>(sc.rgb, sc.a * cov);
        } else if (layer.sim_type == 85u) {
            // ColorSpaceConvert: 1=LogCToLinear, 2=LinearToLogC, 3=SLog3ToLinear, 4=LinearToSLog3
            let m = i32(round(layer.sim_p1));
            var out_rgb = c.rgb;
            if (m == 1) {
                // ARRI LogC3 to Linear
                let cut = 0.1496582;
                let lo = (c.rgb - 0.092809) / 5.367655;
                let hi = (pow(vec3<f32>(10.0), (c.rgb - 0.385537) / 0.247190) - 0.052272) / 5.555556;
                out_rgb = select(hi, lo, c.rgb <= vec3<f32>(cut));
            } else if (m == 2) {
                // Linear to ARRI LogC3
                let cut = 0.010591;
                let lo = 5.367655 * c.rgb + 0.092809;
                let hi = 0.247190 * log2(max(c.rgb * 5.555556 + 0.052272, vec3<f32>(0.0001))) / log2(10.0) + 0.385537;
                out_rgb = select(hi, lo, c.rgb <= vec3<f32>(cut));
            } else if (m == 3) {
                // Sony S-Log3 to Linear
                let cut = 171.2102946929 / 1023.0;
                let lo = (c.rgb * 1023.0 - 95.0) * 0.01125 / (171.2102946929 - 95.0);
                let hi = pow(vec3<f32>(10.0), (c.rgb * 1023.0 - 420.0) / 261.5) * (0.18 + 0.01) - 0.01;
                out_rgb = select(hi, lo, c.rgb <= vec3<f32>(cut));
            } else if (m == 4) {
                // Linear to Sony S-Log3
                let cut = 0.01125;
                let lo = (c.rgb * (171.2102946929 - 95.0) / 0.01125 + 95.0) / 1023.0;
                let hi = (420.0 + (log2(max((c.rgb + 0.01) / (0.18 + 0.01), vec3<f32>(0.0001))) / log2(10.0)) * 261.5) / 1023.0;
                out_rgb = select(hi, lo, c.rgb < vec3<f32>(cut));
            }
            c = vec4<f32>(clamp(out_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
        } else if (layer.sim_type == 86u || layer.sim_type == 87u) {
            // 2-Pass Separable Gaussian Blur (86u = Horizontal, 87u = Vertical)
            let radius = max(layer.sim_p1, 0.0);
            if (radius > 0.05) {
                let step_px = max(radius / 6.0, 1.0);
                let axis = select(vec2<f32>(0.0, step_px), vec2<f32>(step_px, 0.0), layer.sim_type == 86u) * texel;
                var sum = c * 0.148;
                sum += sample_diffuse(clamp(tc + axis * 1.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.138;
                sum += sample_diffuse(clamp(tc - axis * 1.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.138;
                sum += sample_diffuse(clamp(tc + axis * 2.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.114;
                sum += sample_diffuse(clamp(tc - axis * 2.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.114;
                sum += sample_diffuse(clamp(tc + axis * 3.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.083;
                sum += sample_diffuse(clamp(tc - axis * 3.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.083;
                sum += sample_diffuse(clamp(tc + axis * 4.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.053;
                sum += sample_diffuse(clamp(tc - axis * 4.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.053;
                sum += sample_diffuse(clamp(tc + axis * 5.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.028;
                sum += sample_diffuse(clamp(tc - axis * 5.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.028;
                sum += sample_diffuse(clamp(tc + axis * 6.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.010;
                sum += sample_diffuse(clamp(tc - axis * 6.0, vec2<f32>(0.0), vec2<f32>(1.0))) * 0.010;
                c = sum;
            }
        }
    return c;
}
