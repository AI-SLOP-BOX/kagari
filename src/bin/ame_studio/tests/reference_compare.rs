use super::*;

fn demo_app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    app
}

#[test]
fn pin_reference_captures_real_frame_without_touching_undo_history() {
    let mut app = demo_app();
    app.current_frame = 60;
    let history = app.history.len();
    assert!(app.pin_reference_frame());
    let pin = app.reference_frame.as_ref().expect("pinned frame");
    assert_eq!(pin.frame, 60);
    assert_eq!(pin.width, 320);
    assert_eq!(pin.pixels.len(), 320 * pin.height as usize * 4);
    assert!((30.0..=160.0).contains(&pin.mean_luma), "luma {}", pin.mean_luma);
    assert!(app.reference_compare_enabled);
    assert_eq!(app.history.len(), history, "pinning is a viewport-only action");
    assert_eq!(
        app.ui.state("reference_compare_enabled"),
        Some(&Value::Bool(true))
    );
}

#[test]
fn reference_delta_tracks_look_and_variation_and_converges_on_reset() {
    let mut app = demo_app();
    app.current_frame = 60;
    assert!(app.pin_reference_frame());
    assert!(app.reference_delta.abs() < 0.001);

    app.cycle_look();
    assert!(app.look_index > 0);
    let look_delta = app.reference_delta;
    assert!(look_delta > 0.5, "look must visibly change the frame: {look_delta:.2}");

    app.reset_look();
    assert!(app.reference_delta < 0.01, "reset should converge: {:.3}", app.reference_delta);

    app.cycle_variation();
    assert!(app.reference_delta > 0.5, "variation must change the frame: {:.2}", app.reference_delta);
}

#[test]
fn reference_toggle_and_clear_are_reversible() {
    let mut app = demo_app();
    assert!(!app.clear_reference_frame());
    assert!(app.toggle_reference_compare());
    assert!(app.reference_compare_enabled);
    assert!(app.toggle_reference_compare());
    assert!(!app.reference_compare_enabled);
    assert!(app.reference_frame.is_some(), "toggling off keeps the pin");
    assert!(app.toggle_reference_compare());
    assert!(app.reference_compare_enabled);
    assert!(app.clear_reference_frame());
    assert!(app.reference_frame.is_none());
    assert!(!app.reference_compare_enabled);
    assert_eq!(
        app.ui.state("reference_compare_enabled"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn shift_c_and_shift_x_dispatch_reference_compare() {
    let mut app = demo_app();
    let shift_only = ame_ui::event::KeyModifiers {
        shift: true,
        ..Default::default()
    };
    assert!(app.handle_global_key("C", shift_only));
    assert!(app.reference_compare_enabled);
    assert!(app.reference_frame.is_some());
    assert!(app.handle_global_key("X", shift_only));
    assert!(app.reference_frame.is_none());
}

#[test]
fn engine_hub_reference_actions_dispatch() {
    let mut app = demo_app();
    assert!(app.handle_engine_hub_action("reference_compare"));
    assert!(app.reference_compare_enabled);
    assert!(app.handle_engine_hub_action("reference_clear"));
    assert!(app.reference_frame.is_none());
}

#[test]
fn match_reference_grade_reduces_delta_as_one_undo() {
    let mut app = demo_app();
    app.current_frame = 60;
    assert!(app.pin_reference_frame());
    app.cycle_look();
    app.cycle_look();
    let before = app.reference_delta;
    assert!(before > 3.0, "expect a visible grade gap: {before:.2}");
    let history = app.history.len();
    assert!(app.match_reference_grade());
    assert_eq!(app.history.len(), history + 1, "one undo");
    let after = app.reference_delta;
    assert!(after < before * 0.75, "match should reduce delta: {before:.2} -> {after:.2}");
    app.undo_project();
    assert!((app.reference_delta - before).abs() < 0.05, "undo restores delta");
}

#[test]
fn match_reference_grade_without_pin_is_noop() {
    let mut app = demo_app();
    let history = app.history.len();
    assert!(!app.match_reference_grade());
    assert_eq!(app.history.len(), history);
}

#[test]
fn match_reference_grade_shortcut_and_engine_hub() {
    let mut app = demo_app();
    assert!(app.pin_reference_frame());
    app.cycle_look();
    let before = app.reference_delta;
    let alt_shift = ame_ui::event::KeyModifiers {
        shift: true,
        alt: true,
        ..Default::default()
    };
    assert!(app.handle_global_key("G", alt_shift));
    assert!(
        app.reference_delta < before * 0.85,
        "shortcut must reduce delta: {before:.2} -> {:.2}",
        app.reference_delta
    );
    assert!(app.handle_engine_hub_action("match_reference_grade"));
}

#[test]
#[ignore]
fn reference_compare_gallery() {
    let dir = std::path::Path::new("/tmp/reference_compare_qc");
    std::fs::create_dir_all(dir).expect("create dir");
    let mut app = demo_app();
    app.current_frame = 60;
    assert!(app.pin_reference_frame());
    let pinned = app.reference_frame.as_ref().expect("pin").pixels.clone();
    let (w, h) = (320, 180);
    app.cycle_look();
    app.cycle_look();
    let graded_delta = app.reference_delta;
    let comp = app.project_model.active_composition().clone();
    let graded = kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, 60, w, h, 0.0, 0);
    assert!(app.match_reference_grade());
    let matched_delta = app.reference_delta;
    let comp = app.project_model.active_composition().clone();
    let matched = kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, 60, w, h, 0.0, 0);
    let mut combined = vec![0u8; (w * 3) as usize * h as usize * 4];
    for (panel, frame) in [&pinned, &graded, &matched].iter().enumerate() {
        for row in 0..h as usize {
            for col in 0..w as usize {
                let src = (row * w as usize + col) * 4;
                let dst = (row * (w * 3) as usize + panel * w as usize + col) * 4;
                combined[dst..dst + 4].copy_from_slice(&frame[src..src + 4]);
            }
        }
    }
    let img = image::RgbaImage::from_raw(w * 3, h, combined).expect("rgba");
    let path = dir.join("reference_vs_match.png");
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&path, image::ImageFormat::Png)
        .expect("save png");
    println!(
        "REF_QC graded_delta={graded_delta:.2} matched_delta={matched_delta:.2} path={}",
        path.display()
    );
}
