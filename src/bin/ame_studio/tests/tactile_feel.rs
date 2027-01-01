use super::*;
use ame_ui::app::{CanvasPointerPhase, Viewport};
use ame_ui::event::KeyModifiers;
use ame_ui::testing::{compare_snapshots, UiTestHarness};

fn layer_pos(app: &KagariStudio, index: usize) -> [f32; 2] {
    app.project_model.active_composition().layers[index]
        .transform
        .position
        .evaluate(app.current_frame)
}

#[test]
fn viewport_snap_guides_cover_center_thirds_edges_and_other_layers() {
    let mut comp = kagari_vfx::core::timeline::Composition::new(
        "c".to_owned(),
        "C".to_owned(),
        1920,
        1080,
        30,
        120,
    );
    let mut layer = kagari_vfx::core::timeline::Layer::new(
        "other".to_owned(),
        "Other".to_owned(),
        kagari_vfx::core::timeline::LayerType::Solid {
            color: [0.2, 0.4, 0.8, 1.0],
        },
        120,
    );
    layer.transform.position =
        kagari_vfx::core::timeline::Animatable::new_constant([410.0, 275.0]);
    comp.layers.push(layer);

    let (xs, ys) = crate::ame_studio_viewport_gizmos::viewport_snap_guides(&comp, 0, Some("drag"));
    assert!(xs.iter().any(|g| g.coord == 960.0 && g.label == "CENTER"));
    assert!(xs.iter().any(|g| (g.coord - 640.0).abs() < 0.01 && g.label == "1/3"));
    assert!(xs.iter().any(|g| g.coord == 1920.0 && g.label == "EDGE"));
    assert!(xs.iter().any(|g| g.coord == 410.0 && g.label == "LAYER"));
    assert!(ys.iter().any(|g| g.coord == 275.0 && g.label == "LAYER"));
    // The dragged layer itself is excluded from its own guides.
    let (xs_self, _) = crate::ame_studio_viewport_gizmos::viewport_snap_guides(&comp, 0, Some("other"));
    assert!(!xs_self.iter().any(|g| g.label == "LAYER"));
}

#[test]
fn harness_shift_precision_drag_is_fine_and_rebases_without_jump() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport { width: 1440, height: 900 },
            )
            .expect("UiTestHarness should build for KagariStudio");
            let _ = harness.capture_snapshot().expect("initial draw");
            let (left, top, scale_x, scale_y) =
                harness.app().viewport_mapping.expect("viewport mapping");
            let start_x = left + 960.0 * scale_x + 40.0;
            let start_y = top + 540.0 * scale_y + 40.0;
            let initial = layer_pos(harness.app(), 0);
            let shift = KeyModifiers { shift: true, ..Default::default() };

            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Down, start_x, start_y, shift,
            ).expect("fine drag down"));
            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved, start_x + 100.0, start_y, shift,
            ).expect("fine drag move"));
            let fine = layer_pos(harness.app(), 0);
            let expected_fine_dx = 100.0 / scale_x * 0.2;
            assert!(
                (fine[0] - initial[0] - expected_fine_dx as f32).abs() < 1.0,
                "Shift drag should move 0.2x: delta={} expected={expected_fine_dx}",
                fine[0] - initial[0]
            );
            assert!((fine[1] - initial[1]).abs() < 0.5);

            // Toggle Shift off at the same point: must rebase without any jump.
            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved, start_x + 100.0, start_y,
                KeyModifiers::default(),
            ).expect("precision toggle rebase"));
            let rebased = layer_pos(harness.app(), 0);
            assert!(
                (rebased[0] - fine[0]).abs() < 0.5 && (rebased[1] - fine[1]).abs() < 0.5,
                "releasing Shift must not jump: {fine:?} -> {rebased:?}"
            );

            // Now a full-speed move from the rebased anchor.
            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved, start_x + 200.0, start_y + 50.0 / scale_y,
                KeyModifiers::default(),
            ).expect("normal move"));
            let normal = layer_pos(harness.app(), 0);
            assert!(
                (normal[0] - rebased[0] - (100.0 / scale_x) as f32).abs() < 1.0,
                "normal drag should move full delta: {}",
                normal[0] - rebased[0]
            );

            let _ = harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Up, start_x + 200.0, start_y + 50.0 / scale_y,
                KeyModifiers::default(),
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_magnetic_other_layer_center_snap_draws_guides() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            {
                let comp = app.project_model.active_composition_mut();
                comp.layers[0].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([400.0, 300.0]);
                comp.layers[1].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([297.0, 197.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");

            let mut harness = UiTestHarness::new(
                app,
                Viewport { width: 1440, height: 900 },
            )
            .expect("UiTestHarness should build for KagariStudio");
            let _ = harness.capture_snapshot().expect("initial draw");
            let (left, top, scale_x, scale_y) =
                harness.app().viewport_mapping.expect("viewport mapping");
            let start_x = left + 297.0 * scale_x + 40.0;
            let start_y = top + 197.0 * scale_y + 40.0;

            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Down, start_x, start_y,
                KeyModifiers::default(),
            ).expect("drag down"));
            // Off-guide position first.
            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved, start_x + 60.0 * scale_x, start_y,
                KeyModifiers::default(),
            ).expect("off-guide move"));
            let off = harness.capture_snapshot().expect("off-guide snapshot");

            // Move to within 3 comp px of the other layer's center (400,300).
            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved,
                start_x + 100.0 * scale_x, start_y + 100.0 * scale_y,
                KeyModifiers::default(),
            ).expect("layer snap move"));
            let snapped = layer_pos(harness.app(), 1);
            assert_eq!(snapped, [400.0, 300.0], "must snap to other layer center");

            let on = harness.capture_snapshot().expect("snapped snapshot");
            let diff = compare_snapshots(&off, &on, 0).expect("diff");
            assert!(diff.changed_pixels > 0, "magnetic guide + SNAP LAYER HUD must render");

            let _ = harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Up,
                start_x + 100.0 * scale_x, start_y + 100.0 * scale_y,
                KeyModifiers::default(),
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn effect_slider_coaches_parameter_name_and_value_in_both_locales() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert!(app.handle_effect_action(
        "effect_parameter_slider_changed",
        Some(ActionValue::Number(0.5)),
        Some("blur_radius".to_owned()),
    ));
    assert!(
        app.asset_status.contains("Gaussian Blur · 半径 ="),
        "JA slider coaching should name parameter and value: {}",
        app.asset_status
    );

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_effect_action(
        "effect_parameter_slider_changed",
        Some(ActionValue::Number(0.75)),
        Some("blur_radius".to_owned()),
    ));
    assert!(
        app.asset_status.contains("Effect parameter changed: Gaussian Blur · Radius ="),
        "EN slider coaching should name parameter and value: {}",
        app.asset_status
    );
    app.settle_param_slider_edit();
    assert_eq!(
        app.history.undo_action_name(),
        Some("FX Parameter: Gaussian Blur · Radius")
    );
}

#[test]
#[ignore]
fn tactile_drag_shots() {
    std::thread::Builder::new()
        .stack_size(24 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            {
                let comp = app.project_model.active_composition_mut();
                comp.layers[0].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([400.0, 300.0]);
                comp.layers[1].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([297.0, 197.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1440, height: 900 })
                .expect("harness");
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            let (left, top, scale_x, scale_y) = harness.app().viewport_mapping.expect("mapping");
            let start_x = left + 297.0 * scale_x + 40.0;
            let start_y = top + 197.0 * scale_y + 40.0;
            let _ = harness.canvas_pointer("kagari.viewport", CanvasPointerPhase::Down, start_x, start_y, KeyModifiers::default());
            let _ = harness.canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved,
                start_x + 100.0 * scale_x, start_y + 100.0 * scale_y, KeyModifiers::default());
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            harness.render_frame_png(std::path::Path::new("/tmp/tactile_snap.png")).expect("snap png");
            let _ = harness.canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved,
                start_x + 100.0 * scale_x + 45.0, start_y + 100.0 * scale_y,
                KeyModifiers { shift: true, ..Default::default() });
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            harness.render_frame_png(std::path::Path::new("/tmp/tactile_fine.png")).expect("fine png");
            println!("TACTILE_SHOTS ok");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn harness_hover_near_magnetic_guide_previews_snap_before_press() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio should initialize");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            {
                let comp = app.project_model.active_composition_mut();
                comp.layers[0].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([400.0, 300.0]);
                comp.layers[1].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([297.0, 197.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync bindings");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1440, height: 900 })
                .expect("harness");
            let _ = harness.capture_snapshot().expect("initial draw");
            let (left, top, scale_x, scale_y) =
                harness.app().viewport_mapping.expect("mapping");
            let away = (left + 297.0 * scale_x, top + 197.0 * scale_y);
            let on_guide = (left + 400.0 * scale_x, top + 300.0 * scale_y);

            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved, away.0, away.1,
                KeyModifiers::default(),
            ).expect("away hover"));
            let off = harness.capture_snapshot().expect("away snapshot");
            assert!(harness.canvas_pointer(
                "kagari.viewport", CanvasPointerPhase::Moved, on_guide.0, on_guide.1,
                KeyModifiers::default(),
            ).expect("guide hover"));
            let on = harness.capture_snapshot().expect("guide snapshot");
            assert!(harness.app().viewport_drag.is_none(), "hover must not begin a drag");
            let diff = compare_snapshots(&off, &on, 0).expect("diff");
            assert!(diff.changed_pixels > 0, "pre-grab magnetic guide + SNAP pill must render");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn escape_during_fine_drag_clears_precision_state() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    let id = app.selected_layer_id.clone().expect("layer");
    app.viewport_drag = Some((id, [960.0, 540.0], [100.0, 100.0]));
    app.viewport_drag_fine = true;
    assert!(app.has_active_pointer_drag());
    assert!(app.cancel_active_drag());
    assert!(app.viewport_drag.is_none());
    assert!(!app.viewport_drag_fine, "cancel must clear precision-drag state");
}

#[test]
#[ignore]
fn tactile_hover_shot() {
    std::thread::Builder::new()
        .stack_size(24 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "add_solid_layer", None);
            {
                let comp = app.project_model.active_composition_mut();
                comp.layers[0].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([400.0, 300.0]);
                comp.layers[1].transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant([297.0, 197.0]);
            }
            app.mark_project_changed();
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1440, height: 900 }).unwrap();
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            let (left, top, scale_x, scale_y) = harness.app().viewport_mapping.unwrap();
            let _ = harness.canvas_pointer("kagari.viewport", CanvasPointerPhase::Moved,
                left + 400.0 * scale_x, top + 300.0 * scale_y, KeyModifiers::default());
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            harness.render_frame_png(std::path::Path::new("/tmp/tactile_hover.png")).unwrap();
            println!("HOVER_SHOT ok");
        })
        .unwrap()
        .join()
        .unwrap();
}
