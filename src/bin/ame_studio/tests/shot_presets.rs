use super::*;
use kagari_vfx::core::timeline::{EffectType, LayerType};

fn app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app
}

fn render_frame(app: &KagariStudio) -> (Vec<u8>, f64, f64, f64) {
    let (w, h) = (640, 360);
    let comp = app.project_model.active_composition().clone();
    let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, 60, w, h, 0.0, 0);
    let npx = (rgba.len() / 4).max(1) as f64;
    let luma = rgba
        .chunks_exact(4)
        .map(|p| 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
        .sum::<f64>()
        / npx;
    let clipped = rgba
        .chunks_exact(4)
        .filter(|p| p[0] >= 250 && p[1] >= 250 && p[2] >= 250)
        .count() as f64
        / npx;
    let black = rgba
        .chunks_exact(4)
        .filter(|p| p[0] <= 4 && p[1] <= 4 && p[2] <= 4)
        .count() as f64
        / npx;
    (rgba, luma, clipped, black)
}

fn title_of(app: &KagariStudio) -> String {
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find_map(|l| {
            if let LayerType::Text { text, .. } = &l.layer_type {
                Some(text.clone())
            } else {
                None
            }
        })
        .unwrap_or_default()
}

#[test]
fn shot_presets_build_distinct_scenes_as_one_undo_each() {
    let mut app = app();
    let expected = [
        (1u32, "NEON", 4u32),
        (2u32, "IGNITE", 2u32),
        (3u32, "NOIR", 3u32),
    ];
    let mut prev_layers: Option<usize> = None;
    for (preset, title, look) in expected {
        let history = app.history.len();
        app.load_shot_preset(preset);
        assert_eq!(app.history.len(), history + 1, "one preset = one undo");
        assert_eq!(title_of(&app), title);
        assert_eq!(app.look_index, look);
        assert!(app
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|l| l.id == "kagari_look_grade" && l.is_adjustment_layer));
        assert!(app
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|l| matches!(l.layer_type, LayerType::Particle { .. })));
        assert_eq!(app.variation_state.index, 0);
        let count = app.project_model.active_composition().layers.len();
        if let Some(prev) = prev_layers {
            assert_eq!(count, prev, "presets replace rather than stack layers");
        }
        prev_layers = Some(count);
    }
    assert!(prev_layers.is_some_and(|n| n >= 9), "full showcase layers present");
}

#[test]
fn shot_presets_render_distinct_frames_with_safe_exposure() {
    let mut app = app();
    let mut frames = Vec::new();
    for preset in 1..=3 {
        app.load_shot_preset(preset);
        let (rgba, luma, clipped, black) = render_frame(&app);
        assert!((20.0..=120.0).contains(&luma), "preset {preset} luma {luma:.2}");
        assert!(clipped < 0.02, "preset {preset} clipped {clipped:.4}");
        assert!(black < 0.05, "preset {preset} black {black:.4}");
        frames.push(rgba);
    }
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            let diff = frames[i]
                .chunks_exact(4)
                .zip(frames[j].chunks_exact(4))
                .map(|(a, b)| {
                    (f64::from(a[0]) - f64::from(b[0])).abs()
                        + (f64::from(a[1]) - f64::from(b[1])).abs()
                        + (f64::from(a[2]) - f64::from(b[2])).abs()
                })
                .sum::<f64>()
                / (frames[i].len() / 4).max(1) as f64;
            assert!(diff > 8.0, "presets {i} and {j} must look distinct: {diff:.2}");
        }
    }
}

#[test]
fn shot_preset_undo_restores_previous_look() {
    let mut app = app();
    app.load_shot_preset(1);
    assert_eq!(title_of(&app), "NEON");
    app.load_shot_preset(3);
    assert_eq!(title_of(&app), "NOIR");
    app.undo_project();
    assert_eq!(title_of(&app), "NEON");
    assert_eq!(app.look_index, 4);
}

#[test]
fn shot_preset_dispatch_from_engine_hub() {
    let mut app = app();
    assert!(app.handle_engine_hub_action("shot_preset_embers"));
    assert_eq!(title_of(&app), "IGNITE");
    let bg = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.name.contains("背景グラデーション"))
        .expect("bg layer");
    assert!(bg.effects.iter().any(|e| matches!(
        &e.effect_type,
        EffectType::GradientMap { high_color, .. } if high_color.value_at(0)[0] >= 0.3
    )));
}

#[test]
#[ignore]
fn shot_preset_gallery() {
    let dir = std::path::Path::new("/tmp/shot_presets_qc");
    std::fs::create_dir_all(dir).expect("create dir");
    let mut app = app();
    for preset in 0..=3 {
        if preset == 0 {
            app.load_demo_vfx_scene();
        } else {
            app.load_shot_preset(preset);
        }
        let (rgba, luma, clipped, black) = render_frame(&app);
        let img = image::RgbaImage::from_raw(640, 360, rgba).expect("rgba");
        let path = dir.join(format!("shot_{preset:02}.png"));
        image::DynamicImage::ImageRgba8(img)
            .save_with_format(&path, image::ImageFormat::Png)
            .expect("save png");
        println!(
            "SHOT_QC preset={preset} title={} luma={luma:.2} clipped={clipped:.4} black={black:.4} path={}",
            title_of(&app),
            path.display()
        );
    }
}
