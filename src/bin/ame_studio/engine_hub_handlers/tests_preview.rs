#[cfg(test)]
use super::*;

#[test]
fn demo_vfx_scene_renders_non_black_preview() {
    let mut app = KagariStudio::new().expect("studio app");
    app.load_demo_vfx_scene();
    let comp = app.project_model.active_composition();
    let bright = |p: &[u8]| p[0] > 150 && p[1] > 165 && p[2] > 175;
    for software in [true, false] {
        let render = |frame| {
            if software {
                kagari_vfx::core::software_renderer::render_frame_to_pixels_preview(
                    comp, frame, 320, 180, 0.0, 0,
                )
            } else {
                crate::render_preview_pixels_gpu_or_cpu(comp, frame, 320, 180, 0.0, 0)
            }
        };
        let start = render(0);
        let turn = render(74);
        for pixels in [&start, &turn] {
            assert_eq!(pixels.len(), 320 * 180 * 4);
            let count = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| bright(*p))
                .count();
            assert!(
                (80..5000).contains(&count),
                "software={software}, glow pixels={count}"
            );
        }
        let changed = start
            .as_chunks::<4>()
            .0
            .iter()
            .zip(turn.as_chunks::<4>().0.iter())
            .filter(|(a, b)| bright(*a) != bright(*b))
            .count();
        assert!(
            changed > 100,
            "software={software}, changed glow pixels={changed}"
        );
    }
}

#[test]
fn centered_studio_shape_keeps_pixel_size_after_save_and_preview_scaling() {
    let mut app = KagariStudio::new().unwrap();
    app.add_shape_layer();
    let comp = app.project_model.active_composition();
    let encoded = serde_json::to_vec(comp).unwrap();
    let comp: kagari_vfx::core::timeline::Composition = serde_json::from_slice(&encoded).unwrap();
    assert!(comp.layers[0].shape_pixel_units);
    let pixels = kagari_vfx::core::software_renderer::render_frame_to_pixels_preview(
        &comp, 0, 480, 270, 0.0, 0,
    );
    let export =
        kagari_vfx::core::software_renderer::render_frame_to_pixels(&comp, 0, 480, 270, 0.0, 0);
    assert!(
        pixels == export,
        "scaled export cropped or shifted the rectangle"
    );
    // Measure the opaque interior, excluding the SDF antialiasing fringe.
    let row = &pixels[135 * 480 * 4..136 * 480 * 4];
    let orange: Vec<_> = row
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] > 245)
        .map(|(x, _)| x)
        .collect();
    assert!(orange.len() == 25, "{orange:?}");
    assert!(orange.contains(&240));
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
    // A second point effect must own the gizmo when selected. Its drag must
    // update the current keyframe while leaving the other effect and future
    // animation intact.
    app.add_effect("mesh_warp");
    let selected_effect_id = app.selected_effect_id.clone().expect("selected mesh warp");
    let layer_id = app.selected_layer_id.clone().expect("selected layer");
    let selected_layer = app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|layer| layer.id == layer_id)
        .expect("selected layer exists");
    let corner_pin = selected_layer
        .effects
        .iter()
        .find(|effect| {
            matches!(
                &effect.effect_type,
                kagari_vfx::core::timeline::EffectType::CornerPin { .. }
            )
        })
        .expect("corner pin exists");
    let corner_pin_id = corner_pin.id.clone();
    let mesh_warp = selected_layer
        .effects
        .iter_mut()
        .find(|effect| effect.id == selected_effect_id)
        .expect("selected mesh warp exists");
    if let kagari_vfx::core::timeline::EffectType::MeshWarp { top_left, .. } =
        &mut mesh_warp.effect_type
    {
        top_left.add_keyframe(kagari_vfx::core::keyframe::Keyframe::new(
            10,
            [0.2, 0.2],
            kagari_vfx::core::keyframe::InterpolationType::Linear,
        ));
    } else {
        panic!("selected effect should be Mesh Warp");
    }
    app.current_frame = 0;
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
    let layer = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .expect("selected layer remains");
    let corner_pin = layer
        .effects
        .iter()
        .find(|effect| effect.id == corner_pin_id)
        .expect("corner pin remains");
    if let kagari_vfx::core::timeline::EffectType::CornerPin { top_left, .. } =
        &corner_pin.effect_type
    {
        assert_eq!(top_left.evaluate(0), [0.0, 0.0]);
    }
    let mesh_warp = layer
        .effects
        .iter()
        .find(|effect| effect.id == selected_effect_id)
        .expect("mesh warp remains");
    if let kagari_vfx::core::timeline::EffectType::MeshWarp { top_left, .. } =
        &mesh_warp.effect_type
    {
        assert_eq!(top_left.evaluate(0), [0.1, 0.1]);
        assert_eq!(top_left.evaluate(10), [0.2, 0.2]);
        assert_eq!(top_left.keyframes().expect("animated point").len(), 2);
    }

    // Live compositor viewport helper check
    let sample = vec![128u8; 8 * 8 * 4];
    let out = app.evaluate_compositor_graph_rgba8(8, 8, sample.clone(), 30, 1.0);
    assert_eq!(out.len(), sample.len());
}
