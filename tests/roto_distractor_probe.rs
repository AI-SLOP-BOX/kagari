//! Regression probe for the real-footage Roto Brush failure: a second
//! pedestrian in near-identical clothing crosses the subject mid-clip. The
//! propagated matte must keep tracking the subject instead of absorbing the
//! distractor (see docs/ae_feature_gap_matrix.md, priority slice 1).

use kagari_vfx::core::mask::Mask;
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::roto_assist::bake_optical_flow_roto_matte;

#[test]
fn optical_flow_propagation_resists_similar_color_distractor() {
    // Regression probe for the real-footage failure: a second pedestrian in
    // near-identical clothing crosses the subject; the matte must keep the
    // subject instead of absorbing the distractor.
    const W: u32 = 128;
    const H: u32 = 96;
    const FRAMES: u32 = 30;

    fn hash_noise(x: u32, y: u32, seed: u32) -> u32 {
        let mut value = x
            .wrapping_mul(0x045d_9f3b)
            .wrapping_add(y.wrapping_mul(0x119d_e1f3))
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9));
        value ^= value >> 16;
        value = value.wrapping_mul(0x045d_9f3b);
        value ^= value >> 16;
        value
    }

    fn person_blob(
        pixels: &mut [u8],
        w: u32,
        h: u32,
        cx: f32,
        jacket: [u8; 3],
        pants: [u8; 3],
        seed: u32,
    ) {
        let half_w = 11.0f32;
        let top = 26.0f32;
        let bottom = 70.0f32;
        let mid = 48.0f32;
        for y in top as i32..bottom as i32 {
            for x in (cx - half_w) as i32..(cx + half_w) as i32 {
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let dx = (x as f32 + 0.5 - cx) / half_w;
                let dy = (y as f32 + 0.5 - (top + bottom) * 0.5) / ((bottom - top) * 0.5);
                if dx * dx + dy * dy > 1.0 {
                    continue;
                }
                let noise =
                    (hash_noise(((x as f32 - cx) as i32) as u32, y as u32, seed) % 36) as u8;
                let base = if (y as f32) < mid { jacket } else { pants };
                let index = ((y as u32 * w + x as u32) * 4) as usize;
                pixels[index] = base[0].saturating_add(noise);
                pixels[index + 1] = base[1].saturating_add(noise / 2);
                pixels[index + 2] = base[2].saturating_add(noise / 2);
                pixels[index + 3] = 255;
            }
        }
    }

    fn frame(subject_cx: f32, distractor_cx: f32) -> Vec<u8> {
        let mut pixels = vec![0u8; (W * H * 4) as usize];
        // Street-like textured background, static across frames.
        for y in 0..H {
            for x in 0..W {
                let n = hash_noise(x, y, 7);
                let index = ((y * W + x) * 4) as usize;
                pixels[index] = (96 + (n % 20)) as u8;
                pixels[index + 1] = (94 + (n % 24)) as u8;
                pixels[index + 2] = (92 + (n % 18)) as u8;
                pixels[index + 3] = 255;
            }
        }
        // Subject walks right, distractor walks left; they cross mid-clip.
        person_blob(
            &mut pixels,
            W,
            H,
            subject_cx,
            [150, 45, 50],
            [40, 38, 42],
            1,
        );
        person_blob(
            &mut pixels,
            W,
            H,
            distractor_cx,
            [170, 60, 64],
            [54, 50, 54],
            2,
        );
        pixels
    }

    fn subject_center(frame_index: u32) -> f32 {
        24.0 + 2.0 * frame_index as f32
    }
    fn distractor_center(frame_index: u32) -> f32 {
        104.0 - 2.0 * frame_index as f32
    }

    fn contains(polygon: &[[f32; 2]], point: [f32; 2]) -> bool {
        let mut inside = false;
        let mut previous = polygon.len() - 1;
        for current in 0..polygon.len() {
            let a = polygon[current];
            let b = polygon[previous];
            if (a[1] > point[1]) != (b[1] > point[1])
                && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                inside = !inside;
            }
            previous = current;
        }
        inside
    }

    fn iou_against_subject(polygon: &[[f32; 2]], frame_index: u32) -> f32 {
        let cx = subject_center(frame_index);
        let (min_x, max_x) = (cx - 15.0, cx + 15.0);
        let (min_y, max_y) = (24.0, 72.0);
        let mut hit = 0usize;
        let mut y = min_y;
        while y < max_y {
            let mut x = min_x;
            while x < max_x {
                let truth = (x + 0.5 - cx).abs() <= 11.0 && (26.0..70.0).contains(&y);
                if truth && contains(polygon, [x + 0.5, y + 0.5]) {
                    hit += 1;
                }
                x += 1.0;
            }
            y += 1.0;
        }
        let truth_total = 22.0 * 44.0;
        // IoU over the sampled grid region.
        let intersection = hit as f32;
        let poly_only = {
            let mut n = 0usize;
            let mut y = min_y;
            while y < max_y {
                let mut x = min_x;
                while x < max_x {
                    if contains(polygon, [x + 0.5, y + 0.5]) {
                        n += 1;
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            n as f32
        };
        let union = truth_total + poly_only - intersection;
        intersection / union.max(1.0)
    }

    let _anchor = frame(subject_center(0), distractor_center(0));
    let mask = Mask::new_rect("roto".into(), "Roto".into(), 13.0, 26.0, 22.0, 44.0);
    let fg = kagari_vfx::core::roto_brush_engine::RotoStroke {
        stroke_type: kagari_vfx::core::roto_brush_engine::RotoStrokeType::Foreground,
        points: vec![[24.0, 40.0], [26.0, 52.0], [22.0, 62.0]],
        pressures: Vec::new(),
        radius: 3.0,
        frame: Some(0),
    };
    let bg = kagari_vfx::core::roto_brush_engine::RotoStroke {
        stroke_type: kagari_vfx::core::roto_brush_engine::RotoStrokeType::Background,
        points: vec![
            [8.0, 48.0],
            [48.0, 48.0],
            [24.0, 20.0],
            [24.0, 78.0],
            [100.0, 48.0],
        ],
        pressures: Vec::new(),
        radius: 4.0,
        frame: Some(0),
    };
    let settings = kagari_vfx::core::roto_brush_engine::RotoBrushSettings {
        feather_radius: 0.0,
        contrast: 1.0,
        ..Default::default()
    };
    let baked = bake_optical_flow_roto_matte(
        &mask,
        &[fg, bg],
        &settings,
        0,
        0,
        FRAMES - 1,
        W,
        H,
        |frame_index| {
            Some(frame(
                subject_center(frame_index),
                distractor_center(frame_index),
            ))
        },
    )
    .expect("similar-color crossing probe should bake");
    let Animatable::Animated(keyframes) = baked else {
        panic!("expected per-frame keys");
    };

    let mut worst = (f32::INFINITY, 0u32);
    for key in &keyframes {
        let value = iou_against_subject(&key.value, key.frame);
        if value < worst.0 {
            worst = (value, key.frame);
        }
    }
    let end_iou = iou_against_subject(&keyframes[FRAMES as usize - 1].value, FRAMES - 1);
    assert!(
        worst.0 >= 0.55,
        "matte collapsed during the similar-color crossing: worst IoU {:.2} at frame {}; per-frame IoU {:?}",
        worst.0,
        worst.1,
        keyframes
            .iter()
            .map(|key| (key.frame, (iou_against_subject(&key.value, key.frame) * 100.0) as i32))
            .collect::<Vec<_>>()
    );
    assert!(
        end_iou >= 0.6,
        "matte did not recover after the distractor separated: final IoU {:.2}",
        end_iou
    );
}

/// Harder, more footage-like variant of the crossing probe: handheld-style
/// global background drift, per-frame temporal noise, soft subject edges and
/// a slowly breathing subject silhouette. Flat synthetic crossings are much
/// easier than real footage; this probe closes part of that gap before the
/// real-footage acceptance run (docs gap matrix, slice 1).
#[test]
fn optical_flow_propagation_survives_handheld_textured_crossing() {
    const W: u32 = 128;
    const H: u32 = 96;
    const FRAMES: u32 = 30;

    fn hash_noise(x: u32, y: u32, seed: u32) -> u32 {
        let mut value = x
            .wrapping_mul(0x045d_9f3b)
            .wrapping_add(y.wrapping_mul(0x119d_e1f3))
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9));
        value ^= value >> 16;
        value = value.wrapping_mul(0x045d_9f3b);
        value ^= value >> 16;
        value
    }

    // Handheld-style global drift: the whole scene (background included)
    // drifts right by 0.4px/frame with a small vertical bob. The KAGARI_ROTO_*,
    // env knobs isolate which ingredient drives the boundary erosion.
    fn drift_scale() -> f32 {
        std::env::var("KAGARI_ROTO_DRIFT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0)
    }
    fn soft_edge() -> bool {
        !std::env::var("KAGARI_ROTO_HARD_EDGE").is_ok()
    }
    fn grain_scale() -> f32 {
        std::env::var("KAGARI_ROTO_GRAIN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0)
    }
    fn bg_offset(frame_index: u32) -> (f32, f32) {
        (
            0.4 * drift_scale() * frame_index as f32,
            0.8 * drift_scale() * (frame_index as f32 * 0.9).sin(),
        )
    }

    fn sample_background(x: f32, y: f32, frame_index: u32) -> [u8; 3] {
        let (dx, dy) = bg_offset(frame_index);
        let sx = (x - dx).round().max(0.0).min(W as f32 - 1.0) as u32;
        let sy = (y - dy).round().max(0.0).min(H as f32 - 1.0) as u32;
        let n = hash_noise(sx, sy, 7);
        // Vertical street-to-sky gradient on top of the texture.
        let lift = ((1.0 - y / H as f32) * 18.0) as i32;
        [
            (96 + (n % 20) as i32 + lift).clamp(0, 255) as u8,
            (94 + (n % 24) as i32 + lift).clamp(0, 255) as u8,
            (92 + (n % 18) as i32 + lift).clamp(0, 255) as u8,
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn person_blob(
        pixels: &mut [u8],
        w: u32,
        h: u32,
        cx: f32,
        half_w: f32,
        jacket: [u8; 3],
        pants: [u8; 3],
        seed: u32,
        frame_index: u32,
    ) {
        let top = 26.0f32;
        let bottom = 70.0f32;
        let mid = 48.0f32;
        let bg_at = |x: f32, y: f32| sample_background(x, y, frame_index);
        for y in top as i32..bottom as i32 {
            for x in (cx - half_w - 2.0) as i32..(cx + half_w + 2.0) as i32 {
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let dx = (px - cx) / half_w;
                let dy = (py - (top + bottom) * 0.5) / ((bottom - top) * 0.5);
                let radius = (dx * dx + dy * dy).sqrt();
                if radius > 1.0 + 2.0 / half_w.min(22.0) {
                    continue;
                }
                let noise = (hash_noise(((px - cx) as i32) as u32, y as u32, seed) % 36) as u8;
                let base = if py < mid { jacket } else { pants };
                // Soft edge: blend toward the background within 2px of the
                // silhouette so the matte boundary is not a hard step.
                let edge = if soft_edge() {
                    ((radius - 1.0) * half_w.min(22.0) / 2.0).clamp(0.0, 1.0)
                } else if radius > 1.0 {
                    1.0
                } else {
                    0.0
                };
                let bgc = bg_at(px, py);
                let index = ((y as u32 * w + x as u32) * 4) as usize;
                for c in 0..3 {
                    let subject = base[c].saturating_add(if c == 0 { noise } else { noise / 2 });
                    let mixed = subject as f32 * (1.0 - edge) + bgc[c] as f32 * edge;
                    pixels[index + c] = mixed.round().clamp(0.0, 255.0) as u8;
                }
                pixels[index + 3] = 255;
            }
        }
    }

    fn frame(subject_cx: f32, distractor_cx: f32, frame_index: u32) -> Vec<u8> {
        let mut pixels = vec![0u8; (W * H * 4) as usize];
        let (dx, dy) = bg_offset(frame_index);
        for y in 0..H {
            for x in 0..W {
                let bgc = sample_background(x as f32 + 0.5, y as f32 + 0.5, frame_index);
                let index = ((y * W + x) * 4) as usize;
                // Temporal grain, +-6 per channel per frame.
                let grain = (((hash_noise(x, y, 100 + frame_index) % 13) as i32 - 6) as f32
                    * grain_scale()) as i32;
                pixels[index] = (bgc[0] as i32 + grain).clamp(0, 255) as u8;
                pixels[index + 1] = (bgc[1] as i32 + grain).clamp(0, 255) as u8;
                pixels[index + 2] = (bgc[2] as i32 + grain).clamp(0, 255) as u8;
                pixels[index + 3] = 255;
            }
        }
        let _ = (dx, dy);
        let breathe = 0.8 * (frame_index as f32 * 2.0 * std::f32::consts::PI / 15.0).sin();
        person_blob(
            &mut pixels,
            W,
            H,
            subject_cx,
            11.0 + breathe,
            [150, 45, 50],
            [40, 38, 42],
            1,
            frame_index,
        );
        person_blob(
            &mut pixels,
            W,
            H,
            distractor_cx,
            11.0 - breathe,
            [170, 60, 64],
            [54, 50, 54],
            2,
            frame_index,
        );
        pixels
    }

    // Screen-space motion includes the global drift: the subject walks right
    // at 2px/frame plus the 0.4px/frame handheld pan.
    fn subject_center(frame_index: u32) -> f32 {
        24.0 + (2.0 + 0.4 * drift_scale()) * frame_index as f32
    }
    fn distractor_center(frame_index: u32) -> f32 {
        104.0 - 2.0 * frame_index as f32
    }

    fn contains(polygon: &[[f32; 2]], point: [f32; 2]) -> bool {
        let mut inside = false;
        let mut previous = polygon.len() - 1;
        for current in 0..polygon.len() {
            let a = polygon[current];
            let b = polygon[previous];
            if (a[1] > point[1]) != (b[1] > point[1])
                && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                inside = !inside;
            }
            previous = current;
        }
        inside
    }

    fn iou_against_subject(polygon: &[[f32; 2]], frame_index: u32) -> f32 {
        let cx = subject_center(frame_index);
        let (min_x, max_x) = (cx - 15.0, cx + 15.0);
        let (min_y, max_y) = (24.0, 72.0);
        let mut hit = 0usize;
        let mut truth_total = 0usize;
        let mut poly_only = 0usize;
        let mut y = min_y;
        while y < max_y {
            let mut x = min_x;
            while x < max_x {
                let truth = (x + 0.5 - cx).abs() <= 11.0 && (26.0..70.0).contains(&y);
                let inside_poly = contains(polygon, [x + 0.5, y + 0.5]);
                if truth {
                    truth_total += 1;
                    if inside_poly {
                        hit += 1;
                    }
                } else if inside_poly {
                    poly_only += 1;
                }
                x += 1.0;
            }
            y += 1.0;
        }
        let union = truth_total + poly_only;
        hit as f32 / union.max(1) as f32
    }

    let anchor = frame(subject_center(0), distractor_center(0), 0);
    let _ = anchor;
    let mask = Mask::new_rect("roto".into(), "Roto".into(), 13.0, 26.0, 22.0, 44.0);
    let fg = kagari_vfx::core::roto_brush_engine::RotoStroke {
        stroke_type: kagari_vfx::core::roto_brush_engine::RotoStrokeType::Foreground,
        points: vec![[24.0, 40.0], [26.0, 52.0], [22.0, 62.0]],
        pressures: Vec::new(),
        radius: 3.0,
        frame: Some(0),
    };
    let bg = kagari_vfx::core::roto_brush_engine::RotoStroke {
        stroke_type: kagari_vfx::core::roto_brush_engine::RotoStrokeType::Background,
        points: vec![
            [8.0, 48.0],
            [48.0, 48.0],
            [24.0, 20.0],
            [24.0, 78.0],
            [100.0, 48.0],
        ],
        pressures: Vec::new(),
        radius: 4.0,
        frame: Some(0),
    };
    let settings = kagari_vfx::core::roto_brush_engine::RotoBrushSettings {
        feather_radius: 0.0,
        contrast: 1.0,
        ..Default::default()
    };
    let baked = bake_optical_flow_roto_matte(
        &mask,
        &[fg, bg],
        &settings,
        0,
        0,
        FRAMES - 1,
        W,
        H,
        |frame_index| {
            Some(frame(
                subject_center(frame_index),
                distractor_center(frame_index),
                frame_index,
            ))
        },
    )
    .expect("handheld crossing probe should bake");
    let Animatable::Animated(keyframes) = baked else {
        panic!("expected per-frame keys");
    };

    let per_frame: Vec<(u32, i32)> = keyframes
        .iter()
        .map(|key| {
            let cx = subject_center(key.frame);
            let xs: Vec<f32> = key.value.iter().map(|p| p[0]).collect();
            let centroid = xs.iter().sum::<f32>() / xs.len().max(1) as f32;
            let min_x = xs.iter().cloned().fold(f32::INFINITY, f32::min);
            let max_x = xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            eprintln!(
                "[roto-handheld] f={:2} centroid_off={:+.2} span_x={:.1}..{:.1} (truth {:.1}..{:.1})",
                key.frame,
                centroid - cx,
                min_x,
                max_x,
                cx - 11.0,
                cx + 11.0
            );
            (key.frame, (iou_against_subject(&key.value, key.frame) * 100.0) as i32)
        })
        .collect();
    let mut worst = (f32::INFINITY, 0u32);
    for key in &keyframes {
        let value = iou_against_subject(&key.value, key.frame);
        if value < worst.0 {
            worst = (value, key.frame);
        }
    }
    let end_iou = iou_against_subject(&keyframes[FRAMES as usize - 1].value, FRAMES - 1);
    eprintln!("[roto-handheld] per-frame IoU: {per_frame:?}");
    assert!(
        worst.0 >= 0.5,
        "matte collapsed during the handheld textured crossing: worst IoU {:.2} at frame {}; per-frame IoU {per_frame:?}",
        worst.0,
        worst.1
    );
    assert!(
        end_iou >= 0.55,
        "matte did not recover after the distractor separated: final IoU {:.2}",
        end_iou
    );
}

/// Diagnostic: measure the dense optical flow the engine would see between
/// consecutive handheld-probe frames, sampled inside the subject silhouette.
#[test]
fn diagnostic_flow_measures_subject_motion_with_drift() {
    use kagari_vfx::core::optical_flow_timewarp::compute_dense_optical_flow_cancellable;
    // Reuse the handheld frame builder by copy: minimal 2-frame scene with
    // the subject walking at 2px/frame plus 0.4px/frame background drift.
    const W: u32 = 128;
    const H: u32 = 96;

    fn hash_noise(x: u32, y: u32, seed: u32) -> u32 {
        let mut value = x
            .wrapping_mul(0x045d_9f3b)
            .wrapping_add(y.wrapping_mul(0x119d_e1f3))
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9));
        value ^= value >> 16;
        value = value.wrapping_mul(0x045d_9f3b);
        value ^= value >> 16;
        value
    }

    fn frame(subject_cx: f32, frame_index: u32) -> Vec<u8> {
        let mut pixels = vec![0u8; (W * H * 4) as usize];
        let drift = 0.4 * frame_index as f32;
        for y in 0..H {
            for x in 0..W {
                let sx = ((x as f32 + 0.5 - drift)
                    .round()
                    .max(0.0)
                    .min(W as f32 - 1.0)) as u32;
                let n = hash_noise(sx, y, 7);
                let index = ((y * W + x) * 4) as usize;
                pixels[index] = (96 + (n % 20)) as u8;
                pixels[index + 1] = (94 + (n % 24)) as u8;
                pixels[index + 2] = (92 + (n % 18)) as u8;
                pixels[index + 3] = 255;
            }
        }
        let half_w = 11.0f32;
        let (top, bottom) = (26.0f32, 70.0f32);
        for y in top as i32..bottom as i32 {
            for x in (subject_cx - half_w) as i32..(subject_cx + half_w) as i32 {
                if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
                    continue;
                }
                let dx = (x as f32 + 0.5 - subject_cx) / half_w;
                let dy = (y as f32 + 0.5 - 48.0) / 22.0;
                if dx * dx + dy * dy > 1.0 {
                    continue;
                }
                let noise =
                    (hash_noise(((x as f32 - subject_cx) as i32) as u32, y as u32, 1) % 36) as u8;
                let index = ((y as u32 * W + x as u32) * 4) as usize;
                pixels[index] = 150u8.saturating_add(noise);
                pixels[index + 1] = 45u8.saturating_add(noise / 2);
                pixels[index + 2] = 50u8.saturating_add(noise / 2);
                pixels[index + 3] = 255;
            }
        }
        pixels
    }

    let mut cancel = || false;
    for pair in [(0u32, 1u32), (5, 6), (10, 11)] {
        let a = frame(24.0 + 2.4 * pair.0 as f32, pair.0);
        let b = frame(24.0 + 2.4 * pair.1 as f32, pair.1);
        let Some(flow) = compute_dense_optical_flow_cancellable(&a, &b, W, H, 1, 8, &mut cancel)
        else {
            panic!("flow failed");
        };
        // Sample the flow inside the subject silhouette at frame `pair.0`.
        let cx = 24.0 + 2.4 * pair.0 as f32;
        let mut samples = Vec::new();
        for gy in 0..flow.height {
            for gx in 0..flow.width {
                let px = gx as f32 + 0.5;
                let py = gy as f32 + 0.5;
                if (px - cx).abs() <= 9.0 && (26.0..70.0).contains(&py) {
                    samples.push(flow.get(gx, gy));
                }
            }
        }
        let mut dxs: Vec<f32> = samples.iter().map(|v| v[0]).collect();
        dxs.sort_by(f32::total_cmp);
        let median = dxs.get(dxs.len() / 2).copied().unwrap_or(f32::NAN);
        let mean = dxs.iter().sum::<f32>() / dxs.len().max(1) as f32;
        eprintln!(
            "[flow-diag] frames {pair:?}: subject motion truth=2.40 median_dx={median:.3} mean_dx={mean:.3} samples={}",
            samples.len()
        );
    }
}
