use kagari_vfx::core::mask::Mask;
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::roto_assist::{bake_optical_flow_roto_matte, set_roto_matte_keyframe};
use kagari_vfx::core::roto_brush_engine::{RotoBrushSettings, RotoStroke, RotoStrokeType};
use kagari_vfx::core::timeline::{Composition, Layer, LayerType};
use kagari_vfx::core::video_import::{ffmpeg_available, import_video};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct TestWorkspace(PathBuf);

impl TestWorkspace {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "kagari_roto_footage_{}_{}",
            std::process::id(),
            nonce
        ));
        std::fs::create_dir_all(&path).expect("test workspace should be writable");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_subject_frame(path: &Path, left: u32, occluded: bool) {
    let mut image = image::RgbaImage::from_pixel(128, 96, image::Rgba([0, 0, 0, 255]));
    for y in 28..69 {
        for x in left..left + 45 {
            image.put_pixel(x, y, image::Rgba([230, 35, 20, 255]));
        }
    }
    if occluded {
        for y in 20..77 {
            for x in 70..79 {
                image.put_pixel(x, y, image::Rgba([20, 220, 20, 255]));
            }
        }
    }
    image
        .save_with_format(path, image::ImageFormat::Png)
        .expect("subject frame should be writable");
}

fn polygon_contains(polygon: &[[f32; 2]], point: [f32; 2]) -> bool {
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

#[test]
fn imported_webp_footage_roto_propagates_persists_and_previews() {
    if !ffmpeg_available() {
        eprintln!("skipping roto footage workflow: FFmpeg is not installed");
        return;
    }
    let workspace = TestWorkspace::new();
    let source_dir = workspace.path().join("source");
    std::fs::create_dir_all(&source_dir).expect("source directory should be writable");
    let first_frame = source_dir.join("subject_0001.png");
    write_subject_frame(&first_frame, 40, false);
    write_subject_frame(&source_dir.join("subject_0002.png"), 46, false);
    write_subject_frame(&source_dir.join("subject_0003.png"), 52, true);
    let source_video = workspace.path().join("subject.mp4");
    let encoded = Command::new("ffmpeg")
        .args(["-y", "-framerate", "24", "-i"])
        .arg(source_dir.join("subject_%04d.png"))
        .args(["-frames:v", "3", "-c:v", "mpeg4", "-q:v", "2"])
        .arg(&source_video)
        .output()
        .expect("FFmpeg should encode the test footage");
    assert!(
        encoded.status.success(),
        "test video encoding failed: {}",
        String::from_utf8_lossy(&encoded.stderr)
    );

    let footage = import_video(
        source_video
            .to_str()
            .expect("test video path should be UTF-8"),
        &workspace.path().join("media"),
        24.0,
    )
    .expect("encoded subject clip should import as WebP footage");
    assert_eq!(footage.frame_count, 3);
    assert!(
        Path::new(&footage.frames_dir)
            .join("frame_00002.webp")
            .is_file()
            || Path::new(&footage.frames_dir)
                .join("frame_00002.png")
                .is_file(),
        "FFmpeg import should produce a decoded third frame"
    );

    let mut layer = Layer::new(
        "subject".into(),
        "Moving Subject".into(),
        LayerType::Video {
            source: footage.source_path,
            frames_dir: footage.frames_dir,
            frame_count: footage.frame_count,
            audio_wav: footage.audio_wav,
            audio_volume: Animatable::new_constant(0.0),
            speed: 1.0,
        },
        3,
    );
    layer.roto_brush_strokes = vec![
        RotoStroke {
            stroke_type: RotoStrokeType::Foreground,
            points: vec![[52.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[30.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[92.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[74.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(2),
        },
    ];
    let mut mask = Mask::new_rect(
        "roto".into(),
        "Roto Brush Matte".into(),
        36.0,
        24.0,
        52.0,
        48.0,
    );
    let strokes = layer.roto_brush_strokes.clone();
    let mut comp = Composition::new("main".into(), "Main".into(), 128, 96, 24, 3);
    comp.background_color = [0.0; 4];
    let mut source_comp = comp.clone();
    source_comp.background_color = [0.0; 4];
    source_comp.layers.push(layer.clone());
    let settings = RotoBrushSettings {
        feather_radius: 0.0,
        contrast: 1.0,
        ..Default::default()
    };
    let propagated =
        bake_optical_flow_roto_matte(&mask, &strokes, &settings, 0, 0, 2, 128, 96, |frame| {
            Some(
                kagari_vfx::core::software_renderer::render_frame_to_pixels_preview(
                    &source_comp,
                    frame,
                    128,
                    96,
                    0.0,
                    0,
                ),
            )
        })
        .expect("roto propagation should consume the imported footage frames");
    let Animatable::Animated(keyframes) = propagated else {
        panic!("propagation should create one matte key per footage frame");
    };
    assert_eq!(
        keyframes.iter().map(|key| key.frame).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    let vertex_count = keyframes[0].value.len();
    assert!(keyframes.iter().all(|key| key.value.len() == vertex_count));
    let last_polygon = &keyframes[2].value;
    assert!(polygon_contains(last_polygon, [60.0, 48.0]));
    assert!(!polygon_contains(last_polygon, [74.0, 48.0]));

    for keyframe in keyframes {
        assert!(set_roto_matte_keyframe(
            &mut mask,
            keyframe.frame,
            keyframe.value
        ));
    }
    layer.masks.push(mask);
    let mut rendered_comp = comp;
    rendered_comp.layers.push(layer);
    let serialized = serde_json::to_vec(&rendered_comp).expect("roto project should serialize");
    let reopened: Composition =
        serde_json::from_slice(&serialized).expect("roto project should reopen");
    let preview = kagari_vfx::core::software_renderer::render_frame_to_pixels_preview(
        &reopened, 2, 128, 96, 0.0, 0,
    );
    let pixel = |x: usize, y: usize| &preview[(y * 128 + x) * 4..(y * 128 + x + 1) * 4];
    assert!(
        pixel(60, 48)[3] > 200,
        "propagated subject should remain visible"
    );
    assert!(
        pixel(74, 48)[3] < 5,
        "background should be removed by the matte"
    );
}

fn write_crossing_pedestrian_frame(path: &Path, frame: u32) {
    let mut image = image::RgbaImage::from_fn(128, 96, |x, y| {
        let tex = (((x * 7 + y * 13) % 17) as u8).saturating_sub(4);
        image::Rgba([16 + tex / 2, 20 + tex / 2, 26 + tex / 2, 255])
    });
    // Subject ("pedestrian A"): textured jacket/body moving left-to-right +2 px/frame across 24 frames.
    let subj_left = 20 + frame * 2;
    let subj_right = (subj_left + 22).min(128);
    for y in 26..70 {
        for x in subj_left..subj_right {
            let local_x = x - subj_left;
            let local_y = y - 26;
            let stripe = (((local_x * 5 + local_y * 3) % 11) as i32 - 5) * 6;
            let r = (220 + stripe).clamp(160, 255) as u8;
            let g = (48 + stripe / 2).clamp(20, 90) as u8;
            let b = (32 + stripe / 2).clamp(15, 70) as u8;
            image.put_pixel(x, y, image::Rgba([r, g, b, 255]));
        }
    }
    // Crossing occluder ("pedestrian B"): moves right-to-left -3 px/frame, crossing A around frames 8..16.
    let occ_left = 96i32 - frame as i32 * 3;
    let occ_right = occ_left + 14;
    for y in 20..76 {
        for x in occ_left.max(0)..occ_right.min(128) {
            image.put_pixel(x as u32, y, image::Rgba([25, 195, 65, 255]));
        }
    }
    image
        .save_with_format(path, image::ImageFormat::Png)
        .expect("crossing frame should be writable");
}

#[test]
fn roto_24_frame_crossing_occlusion_resists_background_and_occluder_leakage() {
    if !ffmpeg_available() {
        eprintln!("skipping 24-frame crossing roto test: FFmpeg is not installed");
        return;
    }
    let workspace = TestWorkspace::new();
    let source_dir = workspace.path().join("crossing_source");
    std::fs::create_dir_all(&source_dir).expect("source directory should be writable");
    for frame in 0..24u32 {
        write_crossing_pedestrian_frame(
            &source_dir.join(format!("frame_{:04}.png", frame + 1)),
            frame,
        );
    }
    let source_video = workspace.path().join("crossing.mp4");
    let encoded = Command::new("ffmpeg")
        .args(["-y", "-framerate", "24", "-i"])
        .arg(source_dir.join("frame_%04d.png"))
        .args(["-frames:v", "24", "-c:v", "mpeg4", "-q:v", "2"])
        .arg(&source_video)
        .output()
        .expect("FFmpeg should encode the 24-frame crossing clip");
    assert!(
        encoded.status.success(),
        "crossing video encoding failed: {}",
        String::from_utf8_lossy(&encoded.stderr)
    );

    let footage = import_video(
        source_video
            .to_str()
            .expect("crossing video path should be UTF-8"),
        &workspace.path().join("media"),
        24.0,
    )
    .expect("24-frame crossing clip should import");
    assert_eq!(footage.frame_count, 24);

    let mut layer = Layer::new(
        "pedestrian".into(),
        "Crossing Pedestrian".into(),
        LayerType::Video {
            source: footage.source_path,
            frames_dir: footage.frames_dir,
            frame_count: footage.frame_count,
            audio_wav: footage.audio_wav,
            audio_volume: Animatable::new_constant(0.0),
            speed: 1.0,
        },
        24,
    );
    // Anchor strokes only at frame 0 (no per-frame manual correction during crossing).
    layer.roto_brush_strokes = vec![
        RotoStroke {
            stroke_type: RotoStrokeType::Foreground,
            points: vec![[31.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[10.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        },
        RotoStroke {
            stroke_type: RotoStrokeType::Background,
            points: vec![[55.0, 48.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        },
    ];
    let mut mask = Mask::new_rect("roto".into(), "Roto Matte".into(), 19.0, 25.0, 24.0, 46.0);
    // Roto Brush mattes have dense contours (>= 16 vertices); 4-vertex rects cannot
    // represent arbitrary re-segmented contours without losing area during resampling.
    let mut dense_poly = Vec::with_capacity(24);
    for i in 0..6 {
        let t = i as f32 / 6.0;
        dense_poly.push([19.0 + 24.0 * t, 25.0]);
    }
    for i in 0..6 {
        let t = i as f32 / 6.0;
        dense_poly.push([43.0, 25.0 + 46.0 * t]);
    }
    for i in 0..6 {
        let t = i as f32 / 6.0;
        dense_poly.push([43.0 - 24.0 * t, 71.0]);
    }
    for i in 0..6 {
        let t = i as f32 / 6.0;
        dense_poly.push([19.0, 71.0 - 46.0 * t]);
    }
    mask.path = kagari_vfx::core::mask::MaskPath::new_closed(dense_poly);
    let strokes = layer.roto_brush_strokes.clone();
    let mut source_comp = Composition::new("main".into(), "Main".into(), 128, 96, 24, 24);
    source_comp.background_color = [0.0; 4];
    source_comp.layers.push(layer);
    let settings = RotoBrushSettings {
        feather_radius: 0.0,
        contrast: 1.0,
        ..Default::default()
    };

    let propagated =
        bake_optical_flow_roto_matte(&mask, &strokes, &settings, 0, 0, 23, 128, 96, |frame| {
            Some(
                kagari_vfx::core::software_renderer::render_frame_to_pixels_preview(
                    &source_comp,
                    frame,
                    128,
                    96,
                    0.0,
                    0,
                ),
            )
        })
        .expect("24-frame crossing roto propagation should succeed");
    let Animatable::Animated(keyframes) = propagated else {
        panic!("propagation should create one matte keyframe per frame");
    };
    assert_eq!(keyframes.len(), 24);

    // Measure background/occluder leakage across frames 12..=23 (crossing & post-crossing).
    let mut non_subject_samples = 0usize;
    let mut leaked_samples = 0usize;
    for key in &keyframes[12..] {
        let frame = key.frame;
        let subj_left = (20 + frame * 2) as f32;
        let subj_right = subj_left + 22.0;
        for y in (12..84).step_by(4) {
            for x in (8..120).step_by(4) {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let in_subject =
                    px >= subj_left - 2.0 && px <= subj_right + 2.0 && (24.0..=72.0).contains(&py);
                if !in_subject {
                    non_subject_samples += 1;
                    if polygon_contains(&key.value, [px, py]) {
                        leaked_samples += 1;
                    }
                }
            }
        }
    }
    let leakage_rate = leaked_samples as f32 / non_subject_samples.max(1) as f32;
    let bbox = |poly: &[[f32; 2]]| -> (f32, f32, f32, f32) {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &[x, y] in poly {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        (min_x, max_x, min_y, max_y)
    };
    assert!(
        leakage_rate < 0.02,
        "24-frame crossing roto leaked into background/occluder: {leaked_samples}/{non_subject_samples} ({:.2}%), f3={:?}, f6={:?}, f9={:?}, f12={:?}, f23={:?}",
        leakage_rate * 100.0,
        bbox(&keyframes[3].value),
        bbox(&keyframes[6].value),
        bbox(&keyframes[9].value),
        bbox(&keyframes[12].value),
        bbox(&keyframes[23].value)
    );

    // At frame 23, the subject center (x = 20 + 46 + 11 = 77, y = 48) must still be tracked.
    let final_poly = &keyframes[23].value;
    assert!(
        polygon_contains(final_poly, [77.0, 48.0]),
        "subject center at frame 23 should remain tracked after crossing occlusion"
    );
}
