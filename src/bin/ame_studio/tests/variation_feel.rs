use super::*;
use kagari_vfx::core::timeline::{EffectType, LayerType};

type LayerSnapshot = (
    String,
    [f32; 2],
    [f32; 2],
    f32,
    f32,
    Option<[f32; 5]>,
    Option<f32>,
);

fn snapshot_layers(app: &KagariStudio) -> Vec<LayerSnapshot> {
    let frame = app.current_frame;
    app.project_model
        .active_composition()
        .layers
        .iter()
        .filter(|l| l.visible && !l.locked)
        .map(|l| {
            let light_sweep = l.effects.iter().find_map(|e| {
                if let EffectType::LightSweep {
                    direction_deg,
                    center,
                    width,
                    sweep_intensity,
                    edge_intensity,
                } = &e.effect_type
                {
                    Some([
                        direction_deg.value_at(frame),
                        center.value_at(frame),
                        width.value_at(frame),
                        sweep_intensity.value_at(frame),
                        edge_intensity.value_at(frame),
                    ])
                } else {
                    None
                }
            });
            let tint = l.effects.iter().find_map(|e| {
                if let EffectType::ColorTint { intensity, .. } = &e.effect_type {
                    Some(intensity.value_at(frame))
                } else {
                    None
                }
            });
            (
                l.id.clone(),
                l.transform.position.value_at(frame),
                l.transform.scale.value_at(frame),
                l.transform.rotation.value_at(frame),
                l.transform.opacity.value_at(frame),
                light_sweep,
                tint,
            )
        })
        .collect()
}

fn demo_app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    app
}

fn pin_layer_ids(app: &mut KagariStudio) {
    for (i, layer) in app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .enumerate()
    {
        layer.id = format!("variation_layer_{i}");
    }
}

fn layer_is_text(app: &KagariStudio, id: &str) -> bool {
    app.project_model
        .active_composition()
        .layers
        .iter()
        .any(|l| l.id == id && matches!(l.layer_type, LayerType::Text { .. }))
}

#[test]
fn variation_cycle_is_deterministic_for_the_same_index() {
    let mut a = demo_app();
    let mut b = demo_app();
    pin_layer_ids(&mut a);
    pin_layer_ids(&mut b);
    a.cycle_variation();
    b.cycle_variation();
    assert_eq!(a.variation_state.index, 1);
    assert_eq!(snapshot_layers(&a), snapshot_layers(&b));
}

#[test]
fn variation_cycle_recomputes_from_base_without_drift() {
    let mut app = demo_app();
    let base = snapshot_layers(&app);
    app.cycle_variation();
    let first = snapshot_layers(&app);
    assert_ne!(first, base, "variation should visibly change the composition");
    app.cycle_variation();
    let second = snapshot_layers(&app);
    assert_ne!(second, first, "each variation should produce a fresh look");
    // Returning to index 1 must reproduce the exact first look (no accumulation).
    app.variation_state.index = 0;
    app.cycle_variation();
    assert_eq!(snapshot_layers(&app), first, "variations must not drift");
}

#[test]
fn variation_cycle_is_one_undo_step_with_named_action() {
    let mut app = demo_app();
    let before = app.history.len();
    app.cycle_variation();
    assert_eq!(app.history.len(), before + 1, "one gesture = one undo");
    assert_eq!(app.history.undo_action_name(), Some("変奏 1"));
    app.cycle_variation();
    assert_eq!(app.history.len(), before + 2);
    assert_eq!(app.history.undo_action_name(), Some("変奏 2"));
}

#[test]
fn variation_reset_restores_base_exactly() {
    let mut app = demo_app();
    let base = snapshot_layers(&app);
    app.cycle_variation();
    app.cycle_variation();
    assert_ne!(snapshot_layers(&app), base);
    app.reset_variation();
    assert_eq!(snapshot_layers(&app), base);
    assert_eq!(app.variation_state.index, 0);
    assert_eq!(app.history.undo_action_name(), Some("変奏をリセット"));
}

#[test]
fn variation_cycle_preserves_text_legibility_and_normalized_light_sweep() {
    let mut app = demo_app();
    let base = snapshot_layers(&app);
    for _ in 0..8 {
        app.cycle_variation();
        let now = snapshot_layers(&app);
        for (before, after) in base.iter().zip(now.iter()) {
            assert_eq!(before.0, after.0);
            if layer_is_text(&app, &before.0) {
                assert_eq!(before.2, after.2, "text scale must stay fixed");
                assert_eq!(before.3, after.3, "text rotation must stay fixed");
                assert_eq!(before.4, after.4, "text opacity must stay fixed");
                assert!((after.1[0] - before.1[0]).abs() <= 2.01);
                assert!((after.1[1] - before.1[1]).abs() <= 2.01);
            }
            if let Some(ls) = after.5 {
                assert!((0.06..=0.42).contains(&ls[2]), "width normalized");
                assert!((0.45..=1.0).contains(&ls[3]), "sweep_intensity normalized");
                assert!((0.10..=0.55).contains(&ls[4]), "edge_intensity normalized");
            }
        }
    }
}

#[test]
fn shift_v_shortcut_triggers_variation_and_auto_keyframe_is_not_required() {
    let mut app = demo_app();
    let before = app.history.len();
    let shift_only = ame_ui::event::KeyModifiers {
        shift: true,
        ..Default::default()
    };
    assert!(app.handle_global_key("V", shift_only));
    assert_eq!(app.variation_state.index, 1);
    assert_eq!(app.history.len(), before + 1);
    assert_eq!(app.history.undo_action_name(), Some("変奏 1"));
    // Auto-Keyframe OFF must still record a variation as one undo step.
    assert!(!app.auto_keyframe_enabled);
}

#[test]
fn variation_preserves_existing_keyframe_animation() {
    let mut app = demo_app();
    let snapshot = |app: &KagariStudio| -> Vec<(String, Option<Vec<(u32, f32)>>)> {
        app.project_model
            .active_composition()
            .layers
            .iter()
            .map(|l| {
                (
                    l.id.clone(),
                    l.transform
                        .rotation
                        .keyframes()
                        .map(|ks| ks.iter().map(|k| (k.frame, k.value)).collect()),
                )
            })
            .collect()
    };
    let before = snapshot(&app);
    assert!(
        before.iter().any(|(_, ks)| ks.as_ref().is_some_and(|k| k.len() >= 3)),
        "demo scene should contain an animated rotation track"
    );
    app.cycle_variation();
    app.cycle_variation();
    assert_eq!(snapshot(&app), before, "variation must not disturb existing animation curves");
    app.reset_variation();
    assert_eq!(snapshot(&app), before);
}

#[test]
fn variation_cycle_records_auto_keyframes_when_enabled() {
    let mut app = demo_app();
    app.auto_keyframe_enabled = true;
    app.current_frame = 24;
    app.cycle_variation();
    let comp = app.project_model.active_composition();
    assert!(
        comp.layers
            .iter()
            .any(|l| l.transform.position.keyframes().is_some()),
        "auto-key should record varied positions"
    );
}

#[test]
#[ignore]
fn variation_gallery() {
    let dir = std::path::Path::new("/tmp/variation_qc");
    std::fs::create_dir_all(dir).expect("create dir");
    let (w, h) = (640, 360);
    let mut app = demo_app();
    for n in 0..=4 {
        if n > 0 {
            app.cycle_variation();
        }
        let comp = app.project_model.active_composition().clone();
        let frame = app.current_frame;
        let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(
            &comp, frame, w, h, 0.0, 0,
        );
        let path = dir.join(format!("variation_{n:02}.png"));
        let img = image::RgbaImage::from_raw(w, h, rgba.clone()).expect("rgba");
        image::DynamicImage::ImageRgba8(img)
            .save_with_format(&path, image::ImageFormat::Png)
            .expect("save png");
        let npx = (rgba.len() / 4).max(1) as f64;
        let mean_luma = rgba
            .chunks_exact(4)
            .map(|p| 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
            .sum::<f64>()
            / npx;
        let clipped = rgba
            .chunks_exact(4)
            .filter(|p| p[0] >= 250 && p[1] >= 250 && p[2] >= 250)
            .count() as f64
            / npx;
        println!(
            "VARIATION_QC n={n} mean_luma={mean_luma:.2} clipped={clipped:.4} path={}",
            path.display()
        );
    }
}
