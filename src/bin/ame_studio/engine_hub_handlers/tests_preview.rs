#[cfg(test)]
use super::*;

#[test]
fn demo_vfx_scene_renders_non_black_preview() {
    let mut app = KagariStudio::new().expect("studio app");
    app.load_demo_vfx_scene();
    let comp = app.project_model.active_composition();
    let pixels = crate::render_preview_pixels_gpu_or_cpu(comp, 0, 320, 180, 0.0, 0);
    assert_eq!(pixels.len(), 320 * 180 * 4);
    let max_rgb = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0].max(p[1]).max(p[2]))
        .max()
        .unwrap_or(0);
    let non_black = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 5 || p[1] > 5 || p[2] > 5)
        .count();
    assert!(
        max_rgb > 40 && non_black > 100,
        "expected visible demo VFX preview, got max_rgb={max_rgb}, non_black={non_black}"
    );
}

#[test]
fn corner_pin_viewport_gizmo_drag_and_tutorial_work() {
    let mut app = KagariStudio::new().expect("studio app");
    app.handle_action(HostAction {
        name: "load_demo_vfx_scene".to_owned(),
        value: None,
        target: None,
    })
    .unwrap();
    assert_eq!(app.tutorial_step, 1);
    for expected in [2usize, 3, 4, 0] {
        app.handle_action(HostAction {
            name: "tutorial_next".to_owned(),
            value: None,
            target: None,
        })
        .unwrap();
        assert_eq!(app.tutorial_step, expected);
    }

    app.handle_action(HostAction {
        name: "add_solid_layer".to_owned(),
        value: None,
        target: None,
    })
    .unwrap();
    app.handle_action(HostAction {
        name: "add_corner_pin".to_owned(),
        value: None,
        target: None,
    })
    .unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    let make_event = |phase, x, y| ame_ui::CanvasPointerEvent {
        phase,
        kind: ame_ui::CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(ame_ui::event::PointerButton::Primary),
        modifiers: ame_ui::event::KeyModifiers::default(),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };
    // Grab top-left corner at (0, 0) and drag to (192, 108)
    assert!(app.handle_viewport_canvas_pointer(make_event(CanvasPointerPhase::Down, 0.0, 0.0,)));
    assert_eq!(app.corner_pin_drag, Some(0));
    assert!(app.handle_viewport_canvas_pointer(make_event(
        CanvasPointerPhase::Moved,
        192.0,
        108.0,
    )));
    assert!(app.handle_viewport_canvas_pointer(make_event(CanvasPointerPhase::Up, 192.0, 108.0,)));
    assert_eq!(app.corner_pin_drag, None);

    // Live compositor viewport helper check
    let sample = vec![128u8; 8 * 8 * 4];
    let out = app.evaluate_compositor_graph_rgba8(8, 8, sample.clone(), 30, 1.0);
    assert_eq!(out.len(), sample.len());
}
