use super::*;
use std::path::Path;

fn save_rgba_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec()).expect("rgba size");
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(path, image::ImageFormat::Png)
        .expect("save png");
}

/// (mean_luma, max_luma, mean_alpha, clipped_white_ratio, pure_black_ratio)
fn frame_stats(rgba: &[u8]) -> (f64, f64, f64, f64, f64) {
    let n = (rgba.len() / 4).max(1) as f64;
    let mut luma_sum = 0.0;
    let mut alpha_sum = 0.0;
    let mut max_luma = 0.0_f64;
    let mut clipped = 0;
    let mut black = 0;
    for px in rgba.chunks_exact(4) {
        let l = 0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]);
        luma_sum += l;
        alpha_sum += f64::from(px[3]);
        if l > max_luma {
            max_luma = l;
        }
        if px[0] >= 250 && px[1] >= 250 && px[2] >= 250 {
            clipped += 1;
        }
        if px[0] <= 2 && px[1] <= 2 && px[2] <= 2 {
            black += 1;
        }
    }
    (
        luma_sum / n,
        max_luma,
        alpha_sum / n,
        clipped as f64 / n,
        black as f64 / n,
    )
}

fn frame_diff(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len().min(b.len()).max(1) as f64;
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| f64::from(x.abs_diff(*y)))
        .sum::<f64>()
        / n
}

fn render_and_report(
    dir: &Path,
    scene: &str,
    comp: &kagari_vfx::core::timeline::Composition,
    frames: &[u32],
    w: u32,
    h: u32,
) {
    let mut prev: Option<Vec<u8>> = None;
    for &frame in frames {
        let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(
            comp, frame, w, h, 0.0, 0,
        );
        assert_eq!(rgba.len(), (w * h * 4) as usize, "rgba buffer size");
        let (mean_l, max_l, mean_a, clipped, black) = frame_stats(&rgba);
        let diff = prev.as_ref().map_or(0.0, |p| frame_diff(p, &rgba));
        let path = dir.join(format!("{scene}_f{frame:03}.png"));
        save_rgba_png(&path, w, h, &rgba);
        println!(
            "VFX_QC {scene} f={frame} mean_luma={mean_l:.2} max_luma={max_l:.1} mean_alpha={mean_a:.1} clipped={clipped:.4} black={black:.4} diff_prev={diff:.2} path={}",
            path.display()
        );
        prev = Some(rgba);
    }
}

#[test]
fn demo_shot_adds_cinematic_layers_while_keeping_exposure_and_title_readable() {
    use kagari_vfx::core::timeline::{EffectType, LayerType};
    let mut app = KagariStudio::new().expect("studio");
    app.load_demo_vfx_scene();
    let comp = app.project_model.active_composition();
    let has = |needle: &str| comp.layers.iter().any(|l| l.name.contains(needle));
    assert!(has("ライトリーク"), "demo shot needs a light leak");
    assert!(has("パーティクル"), "demo shot needs drifting particles");
    assert!(has("レンズフレア"), "demo shot needs an anamorphic flare");
    let title = comp
        .layers
        .iter()
        .find(|l| matches!(&l.layer_type, LayerType::Text { text, .. } if text == "KAGARI"))
        .expect("demo shot title layer");
    assert!(
        title
            .effects
            .iter()
            .any(|e| matches!(e.effect_type, EffectType::GlowPro { .. })),
        "title needs a glow so it reads over the leak"
    );
    let leak = comp
        .layers
        .iter()
        .find(|l| l.name.contains("ライトリーク"))
        .expect("leak");
    let sweep_ok = leak.effects.iter().any(|e| match &e.effect_type {
        EffectType::LightSweep {
            width,
            sweep_intensity,
            edge_intensity,
            ..
        } => {
            width.evaluate(0) <= 0.2
                && sweep_intensity.evaluate(0) <= 0.6
                && edge_intensity.evaluate(0) <= 0.3
        }
        _ => false,
    });
    assert!(sweep_ok, "demo leak must stay a narrow accent, not a wash");
    let (w, h) = (640u32, 360u32);
    let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(comp, 60, w, h, 0.0, 0);
    let (mean_l, _, _, clipped, black) = frame_stats(&rgba);
    assert!((25.0..110.0).contains(&mean_l), "demo shot mean luma out of range: {mean_l}");
    assert!(clipped < 0.02, "demo shot clips highlights: {clipped}");
    assert!(black < 0.05, "demo shot has crushed blacks: {black}");
    // Warm drifting particles should be visible below the horizon.
    let warm = rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, p)| {
            let y = *i as u32 / w;
            y > h / 2 && p[0] > 150 && p[1] > 110 && p[2] < 150
        })
        .count();
    assert!(warm >= 20, "expected warm particle pixels, got {warm}");
    // Title ink: near-white pixels in the lower-center title band.
    let title_ink = rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, p)| {
            let (x, y) = (*i as u32 % w, *i as u32 / w);
            (w * 35 / 100..w * 65 / 100).contains(&x)
                && (h * 74 / 100..h * 88 / 100).contains(&y)
                && p[0] > 180
                && p[1] > 180
                && p[2] > 180
        })
        .count();
    assert!(title_ink >= 150, "title should render legible ink, got {title_ink}");
}

#[test]
#[ignore]
fn demo_shot_gallery() {
    let dir = std::path::Path::new("/tmp/demo_shot_qc");
    std::fs::create_dir_all(dir).expect("create demo shot dir");
    let (w, h) = (640, 360);
    let mut app = KagariStudio::new().expect("studio");
    app.load_demo_vfx_scene();
    let names: Vec<String> = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .map(|l| l.name.clone())
        .collect();
    println!("DEMO_SHOT_LAYERS {names:?}");
    let comp = app.project_model.active_composition().clone();
    render_and_report(dir, "demo_shot", &comp, &[0, 30, 60, 90, 120, 150, 179], w, h);
    // Variation frames on top of the richer demo shot.
    for n in 1..=3 {
        app.cycle_variation();
        let comp = app.project_model.active_composition().clone();
        let frame = app.current_frame;
        let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, frame, w, h, 0.0, 0);
        let (mean_l, _, _, clipped, _) = frame_stats(&rgba);
        let path = dir.join(format!("demo_shot_var{n}.png"));
        save_rgba_png(&path, w, h, &rgba);
        println!("DEMO_SHOT_VAR n={n} mean_luma={mean_l:.2} clipped={clipped:.4} path={}", path.display());
    }
}

#[test]
#[ignore]
fn vfx_frame_qc_gallery() {
    let dir = std::path::Path::new("/tmp/vfx_qc");
    std::fs::create_dir_all(dir).expect("create qc dir");
    let (w, h) = (640, 360);

    // 1. Full demo VFX scene: gradient + saber + 3D extrusion + tracked camera + DAG
    let mut app = KagariStudio::new().expect("studio");
    app.load_demo_vfx_scene();
    render_and_report(
        dir,
        "demo",
        app.project_model.active_composition(),
        &[0, 30, 60, 120, 180],
        w,
        h,
    );

    // 2. Saber beam + Glow Pro
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_saber_beam_layer", None);
    invoke(&mut app, "add_glow_pro", None);
    render_and_report(
        dir,
        "saber_glow",
        app.project_model.active_composition(),
        &[0, 24, 48],
        w,
        h,
    );

    // 3. Particles over time
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_particle_layer", None);
    render_and_report(
        dir,
        "particles",
        app.project_model.active_composition(),
        &[0, 15, 30, 45],
        w,
        h,
    );

    // 4. Text + glow + light leak generator
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_text_layer", None);
    invoke(&mut app, "add_glow", None);
    invoke(&mut app, "add_generator_light_leak", None);
    render_and_report(
        dir,
        "text_glow_leak",
        app.project_model.active_composition(),
        &[0, 30, 60],
        w,
        h,
    );

    // 5. Shape + 3D extrusion + anamorphic flare
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_3d_extruded_shape", None);
    invoke(&mut app, "add_generator_anamorphic_flare", None);
    render_and_report(
        dir,
        "shape3d_flare",
        app.project_model.active_composition(),
        &[0, 30, 60],
        w,
        h,
    );
}


#[test]
fn light_sweep_clamps_out_of_range_intensities() {
    let make = |intensity: f32| {
        let mut px = vec![10u8, 20, 30, 255];
        kagari_vfx::core::ae_effects_pack_v28::apply_light_sweep(
            &mut px,
            1,
            1,
            &kagari_vfx::core::ae_effects_pack_v28::LightSweepParams {
                direction_deg: 0.0,
                center: 0.5,
                width: 1.0,
                sweep_intensity: intensity,
                edge_intensity: 0.0,
            },
        );
        px
    };
    assert_eq!(make(88.0), make(1.0), "percentage intensity must clamp to 1.0");
    assert_eq!(make(0.35), make(0.35));
}

#[test]
fn light_leak_generator_uses_normalized_sweep_params_and_keeps_text_visible() {
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_text_layer", None);
    invoke(&mut app, "add_generator_light_leak", None);
    let comp = app.project_model.active_composition();
    let leak = comp
        .layers
        .iter()
        .find(|l| l.name.contains("ライトリーク"))
        .expect("light leak layer");
    assert!(leak.effects.iter().any(|e| match &e.effect_type {
        kagari_vfx::core::timeline::EffectType::LightSweep {
            width,
            sweep_intensity,
            edge_intensity,
            ..
        } => {
            width.evaluate(0) <= 1.0
                && sweep_intensity.evaluate(0) <= 1.0
                && edge_intensity.evaluate(0) <= 1.0
        }
        _ => false,
    }));
    let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(
        comp, 0, 320, 180, 0.0, 0,
    );
    let (mean_luma, _, _, clipped, _) = frame_stats(&rgba);
    assert!(mean_luma < 100.0, "light leak must not wash out the frame: {mean_luma}");
    assert!(clipped < 0.02, "light leak must not blow out highlights: {clipped}");
}

#[test]
fn particle_layer_preview_scale_keeps_emitter_centered() {
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_particle_layer", None);
    let comp = app.project_model.active_composition();
    // 1920x1080 composition rendered at 1/3 resolution must place the
    // centered emitter near (320, 180), not double-scaled at (107, 60).
    let (w, h) = (640u32, 360u32);
    let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(
        comp, 30, w, h, 0.0, 0,
    );
    let mut count = 0usize;
    let mut sx = 0f64;
    let mut sy = 0f64;
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            if rgba[i] > 40 || rgba[i + 1] > 40 || rgba[i + 2] > 40 {
                count += 1;
                sx += f64::from(x);
                sy += f64::from(y);
            }
        }
    }
    assert!(count >= 20, "particles must be visible, got {count} bright pixels");
    let (cx, cy) = (sx / count as f64, sy / count as f64);
    assert!(
        (cx - 320.0).abs() < 140.0 && (cy - 200.0).abs() < 140.0,
        "emitter must be centered in render space, got centroid ({cx:.1}, {cy:.1})"
    );
}

#[test]
fn extruded_3d_shape_is_visible_without_tracked_camera() {
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "add_3d_extruded_shape", None);
    let comp = app.project_model.active_composition();
    println!("TEST_CAM {:?} cams={} layers={:?}", comp.resolve_camera_at().transform.position, comp.cameras.len(), comp.layers.iter().map(|l| (&l.name, l.is_3d, &l.scene_object)).collect::<Vec<_>>());
    assert!(
        comp.resolve_camera_at().transform.position.evaluate(0)[2] < -1.0,
        "default camera must be behind the z=0 3D layer"
    );
    let (w, h) = (640u32, 360u32);
    let rgba =
        kagari_vfx::core::software_renderer::render_frame_to_pixels(comp, 0, w, h, 0.0, 0);
    let blue = rgba
        .chunks_exact(4)
        .filter(|px| px[2] > 80 && u16::from(px[2]) > u16::from(px[0]) + 25)
        .count();
    assert!(blue >= 1000, "3D extruded shape must be visible, got {blue} blue pixels");
}

#[test]
fn tracked_3d_camera_starts_at_authored_frame_zero_pose() {
    let mut app = KagariStudio::new().expect("studio");
    app.load_demo_vfx_scene();
    let comp = app.project_model.active_composition();
    let cam = comp.resolve_camera_at().transform.position.evaluate(0);
    assert!(
        cam[2] < -1.0,
        "tracked camera frame-0 keyframe must not be shadowed by a synthetic constant: {cam:?}"
    );
    let (w, h) = (640u32, 360u32);
    let rgba =
        kagari_vfx::core::software_renderer::render_frame_to_pixels(comp, 0, w, h, 0.0, 0);
    let blue = rgba
        .chunks_exact(4)
        .filter(|px| px[2] > 80 && u16::from(px[2]) > u16::from(px[0]) + 25)
        .count();
    assert!(blue >= 1000, "demo 3D extruded shape must be visible, got {blue} blue pixels");
}
