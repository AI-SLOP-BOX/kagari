//! Real-footage Roto Brush acceptance probe (docs gap matrix, slice 1).
//!
//! Uses `tests/fixtures/roto_tokyo_walk.webm` — a public-domain (AI-generated,
//! no human authorship, Wikimedia Commons) photoreal clip: a woman in a black
//! leather jacket and red dress walks toward the camera down a neon-lit Tokyo
//! street at night, with dozens of background pedestrians, saturated signage,
//! a wet reflective street that mirrors her silhouette, and a subtle camera
//! drift. This is the same failure surface as the real pedestrian footage the
//! original Roto Brush regression came from, and it is freely redistributable,
//! unlike the original clip.
//!
//! The test imports the clip through the normal FFmpeg video-import path,
//! paints one foreground seed on the subject plus background strokes around
//! her, propagates the optical-flow matte across all 60 frames, and asserts:
//!   * every frame yields a matte polygon,
//!   * the matte never leaks to the scene (area stays within sane bounds),
//!   * the matte stays on the subject corridor for the whole clip,
//!   * the anchor and final frames stay close to hand-annotated subject
//!     ellipses (IoU gate).
//!
//! Set `KAGARI_ROTO_DUMP=/tmp/dir` to write per-frame matte overlay PNGs for
//! visual review. The test skips silently when the fixture or FFmpeg is
//! missing so cold checkouts and CI without the fixture still pass.

use kagari_vfx::core::mask::Mask;
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::roto_assist::bake_optical_flow_roto_matte;
use kagari_vfx::core::roto_brush_engine::{RotoBrushSettings, RotoStroke, RotoStrokeType};
use kagari_vfx::core::software_renderer::render_frame_to_pixels_preview;
use kagari_vfx::core::timeline::{Composition, Layer, LayerType};
use kagari_vfx::core::video_import::{ffmpeg_available, import_video};
use std::path::{Path, PathBuf};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FRAME_COUNT: u32 = 60;

/// Hand-annotated subject ellipse per the first and last fixture frames:
/// she starts centred at (597, 395) and ends closer to the camera at (572, 405),
/// growing from ~70x235 px to ~80x265 px semi-axes.
const ANCHOR_ELLIPSE: (f32, f32, f32, f32) = (597.0, 395.0, 70.0, 235.0);
const FINAL_ELLIPSE: (f32, f32, f32, f32) = (572.0, 405.0, 80.0, 265.0);

/// Corridor the subject stays inside for the whole clip (generous: she drifts
/// slightly left while approaching the camera). A matte that leaks into the
/// scene or attaches to a background pedestrian lands far outside this.
const CORRIDOR: (f32, f32, f32, f32) = (440.0, 110.0, 710.0, 690.0);

fn fixture_path() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("tests/fixtures/roto_tokyo_walk.webm"),
        PathBuf::from("../tests/fixtures/roto_tokyo_walk.webm"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn polygon_area(polygon: &[[f32; 2]]) -> f32 {
    let n = polygon.len();
    if n < 3 {
        return 0.0;
    }
    let mut area = 0.0f32;
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        area += a[0] * b[1] - b[0] * a[1];
    }
    (area / 2.0).abs()
}

fn polygon_vertex_centroid(polygon: &[[f32; 2]]) -> [f32; 2] {
    let n = polygon.len().max(1) as f32;
    [
        polygon.iter().map(|p| p[0]).sum::<f32>() / n,
        polygon.iter().map(|p| p[1]).sum::<f32>() / n,
    ]
}

fn polygon_contains(polygon: &[[f32; 2]], point: [f32; 2]) -> bool {
    let n = polygon.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut prev = n - 1;
    for curr in 0..n {
        let a = polygon[curr];
        let b = polygon[prev];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        prev = curr;
    }
    inside
}

/// IoU between the matte polygon (rasterised on a scanline grid) and a
/// hand-annotated subject ellipse.
fn iou_against_ellipse(polygon: &[[f32; 2]], ellipse: (f32, f32, f32, f32)) -> f32 {
    let (cx, cy, ax, ay) = ellipse;
    let (min_x, max_x) = (cx - ax - 2.0, cx + ax + 2.0);
    let (min_y, max_y) = (cy - ay - 2.0, cy + ay + 2.0);
    let mut hit = 0usize;
    let mut truth = 0usize;
    let mut poly_only = 0usize;
    let step = 2.0f32;
    let mut y = min_y;
    while y < max_y {
        let mut x = min_x;
        while x < max_x {
            let in_ellipse = ((x + 0.5 - cx) / ax).powi(2) + ((y + 0.5 - cy) / ay).powi(2) <= 1.0;
            let in_poly = polygon_contains(polygon, [x + 0.5, y + 0.5]);
            if in_ellipse {
                truth += 1;
                if in_poly {
                    hit += 1;
                }
            } else if in_poly {
                poly_only += 1;
            }
            x += step;
        }
        y += step;
    }
    hit as f32 / (truth + poly_only).max(1) as f32
}

#[test]
fn roto_brush_holds_subject_on_real_footage_walk_clip() {
    let Some(clip) = fixture_path() else {
        eprintln!("[roto-real] fixture missing; skipping");
        return;
    };
    if !ffmpeg_available() {
        eprintln!("[roto-real] ffmpeg unavailable; skipping");
        return;
    }

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let workspace =
        std::env::temp_dir().join(format!("kagari_roto_real_{}_{}", std::process::id(), nonce));
    std::fs::create_dir_all(&workspace).expect("workspace should be writable");

    let footage = import_video(
        clip.to_str().expect("fixture path should be UTF-8"),
        &workspace.join("media"),
        30.0,
    )
    .expect("public-domain walk clip should import as WebP footage");
    assert_eq!(
        footage.frame_count, FRAME_COUNT,
        "fixture should import at its full frame count"
    );

    let mut layer = Layer::new(
        "walk".into(),
        "Tokyo Walk".into(),
        LayerType::Video {
            source: footage.source_path,
            frames_dir: footage.frames_dir,
            frame_count: footage.frame_count,
            audio_wav: footage.audio_wav,
            audio_volume: Animatable::new_constant(0.0),
            speed: 1.0,
        },
        FRAME_COUNT,
    );
    layer.roto_brush_strokes = vec![
        // One foreground seed down her torso; radius covers the jacket and
        // dress width without spilling into the background.
        RotoStroke {
            stroke_type: RotoStrokeType::Foreground,
            points: vec![
                [597.0, 240.0],
                [592.0, 330.0],
                [587.0, 430.0],
                [578.0, 530.0],
            ],
            pressures: Vec::new(),
            radius: 14.0,
            frame: Some(0),
        },
        // Background strokes fence the scene: streets on both sides, sky,
        // the road in front of her, and the crowd further away.
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[480.0, 300.0], [470.0, 470.0], [500.0, 620.0]],
            pressures: Vec::new(),
            radius: 14.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[700.0, 300.0], [690.0, 470.0], [660.0, 620.0]],
            pressures: Vec::new(),
            radius: 14.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[560.0, 130.0], [640.0, 130.0]],
            pressures: Vec::new(),
            radius: 12.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[540.0, 690.0], [640.0, 690.0]],
            pressures: Vec::new(),
            radius: 12.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[420.0, 360.0], [780.0, 320.0]],
            pressures: Vec::new(),
            radius: 12.0,
            frame: Some(0),
        },
    ];
    let strokes = layer.roto_brush_strokes.clone();
    let mut mask = Mask::new_rect(
        "roto".into(),
        "Roto Brush Matte".into(),
        ANCHOR_ELLIPSE.0 - ANCHOR_ELLIPSE.2,
        ANCHOR_ELLIPSE.1 - ANCHOR_ELLIPSE.3,
        ANCHOR_ELLIPSE.2 * 2.0,
        ANCHOR_ELLIPSE.3 * 2.0,
    );

    let mut comp = Composition::new("main".into(), "Main".into(), WIDTH, HEIGHT, 30, FRAME_COUNT);
    comp.background_color = [0.0; 4];
    let mut source_comp = comp.clone();
    source_comp.layers.push(layer.clone());

    let settings = RotoBrushSettings {
        feather_radius: 0.0,
        contrast: 1.0,
        ..Default::default()
    };

    let dump_dir = std::env::var("KAGARI_ROTO_DUMP").ok().map(PathBuf::from);
    if let Some(dir) = &dump_dir {
        let _ = std::fs::create_dir_all(dir);
    }

    let propagated = bake_optical_flow_roto_matte(
        &mask,
        &strokes,
        &settings,
        0,
        0,
        FRAME_COUNT - 1,
        WIDTH,
        HEIGHT,
        |frame| {
            Some(render_frame_to_pixels_preview(
                &source_comp,
                frame,
                WIDTH,
                HEIGHT,
                0.0,
                0,
            ))
        },
    )
    .expect("real-footage propagation should bake");
    let Animatable::Animated(keyframes) = propagated else {
        panic!("expected one matte key per footage frame");
    };
    assert_eq!(keyframes.len(), FRAME_COUNT as usize);

    let frame_area = (WIDTH * HEIGHT) as f32;
    let mut metrics = Vec::new();
    for key in &keyframes {
        let area = polygon_area(&key.value);
        let [cx, cy] = polygon_vertex_centroid(&key.value);
        metrics.push((key.frame, area, cx, cy));
        if let Some(dir) = &dump_dir {
            dump_matte_overlay(dir, &source_comp, key.frame, &key.value);
        }
    }

    for (frame, area, cx, cy) in &metrics {
        assert!(
            *area > frame_area * 0.002,
            "frame {frame}: matte collapsed to {area:.0}px (leak protection ate the subject)"
        );
        assert!(
            *area < frame_area * 0.35,
            "frame {frame}: matte leaked to {area:.0}px ({:.0}% of the frame)",
            100.0 * area / frame_area
        );
        assert!(
            *cx >= CORRIDOR.0 && *cx <= CORRIDOR.2 && *cy >= CORRIDOR.1 && *cy <= CORRIDOR.3,
            "frame {frame}: matte centroid ({cx:.0},{cy:.0}) left the subject corridor"
        );
    }
    eprintln!(
        "[roto-real] frame areas: first={:.0} last={:.0} max={:.0} (frame {frame_area:.0})",
        metrics[0].1,
        metrics[metrics.len() - 1].1,
        metrics.iter().map(|m| m.1).fold(0.0f32, f32::max)
    );

    let anchor_iou = iou_against_ellipse(&keyframes[0].value, ANCHOR_ELLIPSE);
    let final_iou = iou_against_ellipse(&keyframes[FRAME_COUNT as usize - 1].value, FINAL_ELLIPSE);
    eprintln!("[roto-real] anchor IoU={anchor_iou:.3} final IoU={final_iou:.3}");
    assert!(
        anchor_iou >= 0.55,
        "anchor matte missed the hand-annotated subject: IoU {anchor_iou:.3}"
    );
    assert!(
        final_iou >= 0.55,
        "final matte drifted off the hand-annotated subject: IoU {final_iou:.3}"
    );

    for keyframe in &keyframes {
        assert!(kagari_vfx::core::roto_assist::set_roto_matte_keyframe(
            &mut mask,
            keyframe.frame,
            keyframe.value.clone()
        ));
    }
    layer.masks.push(mask);
    let mut rendered = comp;
    rendered.layers.push(layer);
    let preview = render_frame_to_pixels_preview(&rendered, 0, WIDTH, HEIGHT, 0.0, 0);
    // Her torso centre should be opaque in the final composite.
    let sample = |x: usize, y: usize| {
        &preview[(y * WIDTH as usize + x) * 4..(y * WIDTH as usize + x + 1) * 4]
    };
    let torso = sample(597usize, 400usize);
    assert!(
        torso[3] > 128,
        "composited subject torso should be visible, got alpha {}",
        torso[3]
    );

    let _ = std::fs::remove_dir_all(&workspace);
}

/// Writes a matte overlay PNG (subject highlighted red) for visual review.
fn dump_matte_overlay(dir: &Path, comp: &Composition, frame: u32, polygon: &[[f32; 2]]) {
    let pixels = render_frame_to_pixels_preview(comp, frame, WIDTH, HEIGHT, 0.0, 0);
    let mut image = image::RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let index = ((y * WIDTH + x) * 4) as usize;
        image::Rgba([pixels[index], pixels[index + 1], pixels[index + 2], 255])
    });
    let mut stroke = |a: [f32; 2], b: [f32; 2]| {
        let steps = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).ceil() as i32;
        for s in 0..=steps {
            let t = s as f32 / steps.max(1) as f32;
            let x = (a[0] + (b[0] - a[0]) * t).round() as i32;
            let y = (a[1] + (b[1] - a[1]) * t).round() as i32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let px = x + dx;
                    let py = y + dy;
                    if px >= 0 && py >= 0 && (px as u32) < WIDTH && (py as u32) < HEIGHT {
                        image.put_pixel(px as u32, py as u32, image::Rgba([255, 40, 40, 255]));
                    }
                }
            }
        }
    };
    let n = polygon.len();
    if n >= 3 {
        for i in 0..n {
            stroke(polygon[i], polygon[(i + 1) % n]);
        }
    }
    let path = dir.join(format!("roto_real_{frame:04}.png"));
    let _ = image.save(&path);
}
