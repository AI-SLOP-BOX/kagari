//! Regression probe for the real-footage Roto Brush failure: a second
//! pedestrian in near-identical clothing crosses the subject mid-clip. The
//! propagated matte must keep tracking the subject instead of absorbing the
//! distractor (see docs/ae_feature_gap_matrix.md, priority slice 1).

use kagari_vfx::core::mask::Mask;
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::roto_assist::bake_optical_flow_roto_matte;
use kagari_vfx::core::roto_brush_engine::{RotoBrushSettings, RotoStroke, RotoStrokeType};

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
                let noise = (hash_noise(((x as f32 - cx) as i32) as u32, y as u32, seed) % 36) as u8;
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
        person_blob(&mut pixels, W, H, subject_cx, [150, 45, 50], [40, 38, 42], 1);
        person_blob(&mut pixels, W, H, distractor_cx, [170, 60, 64], [54, 50, 54], 2);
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
        let mut total = 0usize;
        let mut y = min_y;
        while y < max_y {
            let mut x = min_x;
            while x < max_x {
                total += 1;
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

    let anchor = frame(subject_center(0), distractor_center(0));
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
        points: vec![[8.0, 48.0], [48.0, 48.0], [24.0, 20.0], [24.0, 78.0], [100.0, 48.0]],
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
        |frame_index| Some(frame(subject_center(frame_index), distractor_center(frame_index))),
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
