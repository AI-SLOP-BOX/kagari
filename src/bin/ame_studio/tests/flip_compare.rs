use super::*;

fn demo_app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    app
}

#[test]
fn creative_actions_capture_real_before_frames() {
    let mut app = demo_app();
    app.current_frame = 60;
    app.cycle_variation();
    let flip = app.flip_before.as_ref().expect("variation captured before");
    assert_eq!(flip.label, "変奏");
    assert_eq!(flip.frame, 60);
    assert_eq!(flip.width, 320);
    assert_eq!(flip.pixels.len(), 320 * flip.height as usize * 4);
    assert!((30.0..=160.0).contains(&flip.mean_luma), "luma {}", flip.mean_luma);
    assert!(!app.flip_show_before);

    app.refresh_flip_delta();
    let variation_delta = app.flip_delta;
    assert!(variation_delta > 0.5, "variation must diverge: {variation_delta:.2}");

    app.cycle_look();
    let flip = app.flip_before.as_ref().expect("look captured before");
    assert_eq!(flip.label, "ルック", "latest action overwrites the memory");
}

#[test]
fn flip_toggle_shows_before_then_returns_to_live() {
    let mut app = demo_app();
    app.current_frame = 60;
    assert!(!app.toggle_flip_compare(), "no memory yet -> noop");
    assert!(!app.flip_show_before);

    app.cycle_variation();
    app.refresh_flip_delta();
    let delta = app.flip_delta;
    assert!(delta > 0.5, "expect divergence: {delta:.2}");

    assert!(app.toggle_flip_compare());
    assert!(app.flip_show_before);
    assert!(
        (app.flip_delta - delta).abs() < 0.01,
        "delta stays stable while showing before: {} vs {delta:.2}",
        app.flip_delta
    );
    assert_eq!(
        app.ui.state("flip_show_before"),
        Some(&Value::Bool(true))
    );

    assert!(app.toggle_flip_compare());
    assert!(!app.flip_show_before);
    assert_eq!(
        app.ui.state("flip_show_before"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn shift_f_dispatches_flip_compare() {
    let mut app = demo_app();
    app.current_frame = 60;
    app.cycle_variation();
    let shift_only = ame_ui::event::KeyModifiers {
        shift: true,
        ..Default::default()
    };
    assert!(app.handle_global_key("F", shift_only));
    assert!(app.flip_show_before);
    assert!(app.handle_global_key("F", shift_only));
    assert!(!app.flip_show_before);
}

#[test]
fn engine_hub_flip_action_dispatch() {
    let mut app = demo_app();
    app.cycle_look();
    assert!(app.handle_engine_hub_action("flip_compare"));
    assert!(app.flip_show_before);
    assert!(app.handle_engine_hub_action("flip_compare"));
    assert!(!app.flip_show_before);
}

#[test]
fn undo_and_redo_capture_their_pre_state() {
    let mut app = demo_app();
    app.current_frame = 60;
    app.cycle_look();
    assert!(app.look_index > 0);
    app.undo_project();
    let flip = app.flip_before.as_ref().expect("undo captured pre state");
    assert_eq!(flip.label, "Undo");
    assert_eq!(flip.frame, 60);
    app.refresh_flip_delta();
    let undo_delta = app.flip_delta;
    assert!(undo_delta > 0.5, "undo must diverge from pre state: {undo_delta:.2}");

    app.redo_project();
    let flip = app.flip_before.as_ref().expect("redo captured pre state");
    assert_eq!(flip.label, "Redo");
    app.refresh_flip_delta();
    assert!(app.flip_delta > 0.5, "redo must diverge: {:.2}", app.flip_delta);
}

#[test]
fn match_grade_and_shot_preset_capture_labels() {
    let mut app = demo_app();
    app.current_frame = 60;
    assert!(app.pin_reference_frame());
    app.cycle_look();
    app.cycle_look();
    assert!(app.match_reference_grade());
    let flip = app.flip_before.as_ref().expect("match grade captured before");
    assert_eq!(flip.label, "リファレンスに合わせる");

    app.load_shot_preset(1);
    let flip = app.flip_before.as_ref().expect("preset captured before");
    assert_eq!(flip.label, "ショットプリセット");
}

#[test]
#[ignore]
fn flip_compare_gallery() {
    let dir = std::path::Path::new("/tmp/flip_compare_qc");
    std::fs::create_dir_all(dir).expect("create dir");
    let mut app = demo_app();
    app.current_frame = 60;
    app.cycle_look();
    app.cycle_look();
    app.refresh_flip_delta();
    let delta = app.flip_delta;
    let (w, h) = (320, 180);
    let comp = app.project_model.active_composition().clone();
    let after = kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, 60, w, h, 0.0, 0);
    let before = app.flip_before.as_ref().expect("flip").pixels.clone();
    let mut combined = vec![0u8; (w * 2) as usize * h as usize * 4];
    for (panel, frame) in [&before, &after].iter().enumerate() {
        for row in 0..h as usize {
            for col in 0..w as usize {
                let src = (row * w as usize + col) * 4;
                let dst = (row * (w * 2) as usize + panel * w as usize + col) * 4;
                combined[dst..dst + 4].copy_from_slice(&frame[src..src + 4]);
            }
        }
    }
    let img = image::RgbaImage::from_raw(w * 2, h, combined).expect("rgba");
    let path = dir.join("flip_before_after.png");
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&path, image::ImageFormat::Png)
        .expect("save png");
    println!("FLIP_QC delta={delta:.2} path={}", path.display());
}
