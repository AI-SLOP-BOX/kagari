use super::*;

const LOOK_LAYER_ID: &str = "kagari_look_grade";

fn demo_app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    app
}

fn look_layer(app: &KagariStudio) -> Option<&kagari_vfx::core::timeline::Layer> {
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == LOOK_LAYER_ID)
}

fn render_metrics(app: &KagariStudio, frame: u32) -> (Vec<u8>, f64, f64, f64) {
    let (w, h) = (640, 360);
    let comp = app.project_model.active_composition().clone();
    let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, frame, w, h, 0.0, 0);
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

#[test]
fn look_cycle_creates_one_adjustment_layer_and_cycles_four_looks() {
    let mut app = demo_app();
    let base_count = app.project_model.active_composition().layers.len();
    for n in 1..=8 {
        app.cycle_look();
        assert_eq!(app.look_index, if n % 4 == 0 { 4 } else { n % 4 });
        let layer = look_layer(&app).expect("look layer created");
        assert!(layer.is_adjustment_layer);
        assert!(layer.visible);
        assert!(!layer.effects.is_empty());
        assert_eq!(
            app.project_model.active_composition().layers.len(),
            base_count + 1,
            "cycling looks must reuse the same adjustment layer"
        );
    }
}

#[test]
fn look_cycle_is_one_undo_step_with_named_action() {
    let mut app = demo_app();
    let before = app.history.len();
    app.cycle_look();
    assert_eq!(app.history.len(), before + 1);
    assert_eq!(app.history.undo_action_name(), Some("ルック · シネマ"));
    app.cycle_look();
    assert_eq!(app.history.len(), before + 2);
    assert_eq!(app.history.undo_action_name(), Some("ルック · 暖色フィルム"));
    app.undo_project();
    assert_eq!(app.look_index, 1);
    assert_eq!(look_layer(&app).unwrap().effects.len(), 6);
}

#[test]
fn look_reset_removes_adjustment_layer_and_is_one_undo() {
    let mut app = demo_app();
    let base_count = app.project_model.active_composition().layers.len();
    app.cycle_look();
    app.cycle_look();
    assert_eq!(app.project_model.active_composition().layers.len(), base_count + 1);
    app.reset_look();
    assert_eq!(app.project_model.active_composition().layers.len(), base_count);
    assert!(look_layer(&app).is_none());
    assert_eq!(app.look_index, 0);
    assert_eq!(app.history.undo_action_name(), Some("ルックをリセット"));
    app.reset_look();
    assert_eq!(app.project_model.active_composition().layers.len(), base_count);
}

#[test]
fn shift_g_shortcut_triggers_look_cycle() {
    let mut app = demo_app();
    let shift_only = ame_ui::event::KeyModifiers {
        shift: true,
        ..Default::default()
    };
    assert!(app.handle_global_key("G", shift_only));
    assert_eq!(app.look_index, 1);
    assert!(look_layer(&app).is_some());
}

#[test]
fn look_grade_changes_real_frame_without_blowing_exposure() {
    let mut app = demo_app();
    let (base_rgba, _, _, _) = render_metrics(&app, 60);
    let mut saw_distinct = 0usize;
    for n in 1..=4 {
        app.cycle_look();
        let (rgba, luma, clipped, black) = render_metrics(&app, 60);
        assert_ne!(rgba, base_rgba, "look {n} should change the rendered frame");
        assert!((18.0..=110.0).contains(&luma), "look {n} mean luma {luma:.2}");
        assert!(clipped < 0.03, "look {n} clipped {clipped:.4}");
        assert!(black < 0.08, "look {n} black {black:.4}");
        saw_distinct += 1;
    }
    assert_eq!(saw_distinct, 4);
}

#[test]
fn look_layer_is_untouched_by_variation() {
    let mut app = demo_app();
    app.cycle_look();
    let before = look_layer(&app).unwrap().clone();
    let count = app.project_model.active_composition().layers.len();
    app.cycle_variation();
    app.cycle_variation();
    let after = look_layer(&app).unwrap();
    assert_eq!(after.transform.position, before.transform.position);
    assert_eq!(after.transform.scale, before.transform.scale);
    assert_eq!(after.transform.opacity, before.transform.opacity);
    assert_eq!(after.effects.len(), before.effects.len());
    assert_eq!(app.project_model.active_composition().layers.len(), count);
}

#[test]
#[ignore]
fn look_gallery() {
    let dir = std::path::Path::new("/tmp/look_qc");
    std::fs::create_dir_all(dir).expect("create dir");
    let mut app = demo_app();
    for n in 0..=4 {
        if n > 0 {
            app.cycle_look();
        }
        let (rgba, luma, clipped, black) = render_metrics(&app, 60);
        let img = image::RgbaImage::from_raw(640, 360, rgba).expect("rgba");
        let path = dir.join(format!("look_{n:02}.png"));
        image::DynamicImage::ImageRgba8(img)
            .save_with_format(&path, image::ImageFormat::Png)
            .expect("save png");
        println!(
            "LOOK_QC n={n} mean_luma={luma:.2} clipped={clipped:.4} black={black:.4} path={}",
            path.display()
        );
    }
}


#[test]
fn gpu_and_cpu_grading_kernels_stay_in_parity() {
    use kagari_vfx::core::timeline::{Animatable, Layer, LayerType};
    let mut app = demo_app();
    let mut comp = app.project_model.active_composition().clone();
    for layer in &mut comp.layers {
        layer.visible = false;
    }
    let mut solid = Layer::new(
        "parity_solid".into(),
        "parity".into(),
        LayerType::Solid {
            color: [0.22, 0.36, 0.58, 1.0],
        },
        comp.duration_frames,
    );
    solid.transform.position =
        Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);
    solid.transform.scale = Animatable::new_constant([100.0, 100.0]);
    comp.layers.push(solid);
    let (w, h) = (128, 72);
    let avg = |px: &[u8]| -> [f64; 3] {
        let n = (px.len() / 4).max(1) as f64;
        [
            px.chunks_exact(4).map(|p| f64::from(p[0])).sum::<f64>() / n,
            px.chunks_exact(4).map(|p| f64::from(p[1])).sum::<f64>() / n,
            px.chunks_exact(4).map(|p| f64::from(p[2])).sum::<f64>() / n,
        ]
    };
    for look in 1..=4 {
        let mut graded = comp.clone();
        let mut adj = Layer::new(
            "parity_adj".into(),
            "look".into(),
            LayerType::AdjustmentLayer,
            graded.duration_frames,
        );
        adj.is_adjustment_layer = true;
        adj.transform.position =
            Animatable::new_constant([graded.width as f32 * 0.5, graded.height as f32 * 0.5]);
        adj.effects = crate::ame_studio_look_feel::look_effects(look);
        graded.layers.push(adj);
        kagari_vfx::core::compute_pipeline::set_gpu_effects_enabled(false);
        let cpu = kagari_vfx::core::software_renderer::render_frame_to_pixels(&graded, 0, w, h, 0.0, 0);
        kagari_vfx::core::compute_pipeline::set_gpu_effects_enabled(true);
        let gpu = kagari_vfx::core::software_renderer::render_frame_to_pixels(&graded, 0, w, h, 0.0, 0);
        let (c, g) = (avg(&cpu), avg(&gpu));
        for ch in 0..3 {
            assert!(
                (c[ch] - g[ch]).abs() < 7.0,
                "look {look} channel {ch} CPU/GPU parity: cpu={c:?} gpu={g:?}"
            );
        }
    }
}
