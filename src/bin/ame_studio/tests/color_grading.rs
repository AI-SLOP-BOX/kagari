use super::*;

fn find_slider_nodes(
    node: &ame_ui::view::ViewNode,
    action_name: &str,
    out: &mut Vec<ame_ui::view::ViewNode>,
) {
    if matches!(
        &node.kind,
        ame_ui::view::ViewKind::Slider {
            action_id: Some(id),
            ..
        } if id == action_name
    ) {
        out.push(node.clone());
    }
    for child in &node.children {
        find_slider_nodes(child, action_name, out);
    }
}

#[test]
fn color_workspace_scopes_color_wheels_and_effect_sliders_e2e() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().unwrap();
            invoke(&mut app, "new_project", None);
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "workspace_color", None);

            let mut scene = vello::Scene::new();
            app.draw_scopes_canvas(&mut scene, 0.0, 0.0, 320.0, 112.0);
            assert!(!scene.encoding().is_empty());

            let mut wheel_scene = vello::Scene::new();
            app.draw_color_wheels_canvas(&mut wheel_scene, 0.0, 0.0, 320.0, 148.0);
            assert!(!wheel_scene.encoding().is_empty());

            let make_pointer = |phase, x, y| ame_ui::app::CanvasPointerEvent {
                phase,
                kind: ame_ui::CanvasPointerKind::Mouse,
                pointer_id: None,
                click_count: 1,
                x,
                y,
                button: Some(ame_ui::event::PointerButton::Primary),
                modifiers: Default::default(),
                pressure: None,
                tilt: None,
                coalesced_samples: Vec::new(),
                space_pressed: false,
                delta_x: 0.0,
                delta_y: 0.0,
                locked: false,
            };
            assert_eq!(
                App::state_json(&app, "color_scope_mode"),
                Some(serde_json::Value::String("parade".to_owned()))
            );
            assert!(app.on_canvas_pointer_event(
                "kagari.scopes",
                make_pointer(ame_ui::app::CanvasPointerPhase::Down, 40.0, 40.0),
            ));
            assert!(app.on_canvas_pointer_event(
                "kagari.scopes",
                make_pointer(ame_ui::app::CanvasPointerPhase::Up, 40.0, 40.0),
            ));
            assert_eq!(
                App::state_json(&app, "color_scope_mode"),
                Some(serde_json::Value::String("waveform".to_owned()))
            );
            assert!(app.on_canvas_pointer_event(
                "kagari.scopes",
                make_pointer(ame_ui::app::CanvasPointerPhase::Down, 40.0, 40.0),
            ));
            assert!(app.on_canvas_pointer_event(
                "kagari.scopes",
                make_pointer(ame_ui::app::CanvasPointerPhase::Up, 40.0, 40.0),
            ));
            assert_eq!(
                App::state_json(&app, "color_scope_mode"),
                Some(serde_json::Value::String("vectorscope".to_owned()))
            );

            assert!(app.on_canvas_pointer_event(
                "kagari.color_wheels",
                make_pointer(ame_ui::app::CanvasPointerPhase::Down, 50.0, 80.0),
            ));
            assert!(app.on_canvas_pointer_event(
                "kagari.color_wheels",
                make_pointer(ame_ui::app::CanvasPointerPhase::Moved, 50.0, 40.0),
            ));
            assert!(app.on_canvas_pointer_event(
                "kagari.color_wheels",
                make_pointer(ame_ui::app::CanvasPointerPhase::Up, 50.0, 40.0),
            ));
            let (lift, _, _, _) = app.current_color_wheel_values();
            assert!(
                lift > 0.1,
                "expected Lift wheel drag to raise lift, got {lift}"
            );

            invoke(&mut app, "reset_color_wheels", None);
            let (lift_after_reset, _, _, _) = app.current_color_wheel_values();
            assert!(lift_after_reset.abs() < 1e-4);

            invoke(&mut app, "add_gaussian_blur", None);
            let blur_tree = app.shared_view_tree().unwrap();
            let mut slider_nodes = Vec::new();
            find_slider_nodes(
                &blur_tree.root,
                "effect_parameter_slider_changed",
                &mut slider_nodes,
            );
            assert!(!slider_nodes.is_empty());
            app.handle_action(HostAction {
                name: "effect_parameter_slider_changed".to_owned(),
                value: Some(ame_ui::event::ActionValue::Number(0.25)),
                target: Some(slider_nodes[0].identity.clone()),
            })
            .unwrap();
            let layer_id = app.selected_layer_id.as_deref().unwrap();
            let blur_effect = app
                .project_model
                .active_composition()
                .layers
                .iter()
                .find(|l| l.id == layer_id)
                .unwrap()
                .effects
                .last()
                .unwrap();
            let blur_val = match &blur_effect.effect_type {
                kagari_vfx::core::timeline::EffectType::GaussianBlur { blur_radius } => {
                    blur_radius.evaluate(0)
                }
                other => panic!("unexpected effect type: {other:?}"),
            };
            assert!(
                (blur_val - 50.0).abs() < 0.1,
                "expected 50.0, got {blur_val}"
            );

            invoke(&mut app, "add_color_tint", None);
            app.handle_action(HostAction {
                name: "effect_color_changed".to_owned(),
                value: Some(ame_ui::event::ActionValue::Text("#12AB34".to_owned())),
                target: None,
            })
            .unwrap();
            assert_eq!(
                App::state_json(&app, "selected_effect_color"),
                Some(serde_json::Value::String("#12AB34".to_owned()))
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn hue_saturation_slider_spans_negative_and_positive_hue() {
    use kagari_vfx::core::timeline::Animatable;
    use kagari_vfx::core::timeline::EffectType;

    let effect = EffectType::HueSaturation {
        hue_shift: Animatable::new_constant(0.0),
        saturation: Animatable::new_constant(0.0),
        lightness: Animatable::new_constant(0.0),
    };
    let range = effect_parameter_range(&effect, "hue_shift");
    assert_eq!(range, (-180.0, 180.0));
    let quarter_position = range.0 + 0.25 * (range.1 - range.0);
    assert_eq!(quarter_position, -90.0);

    let hsl = EffectType::HslAdjust {
        hue_deg: Animatable::new_constant(0.0),
        saturation: Animatable::new_constant(0.0),
        lightness: Animatable::new_constant(0.0),
    };
    assert_eq!(effect_parameter_range(&hsl, "saturation"), (-100.0, 100.0));

    let fractal = EffectType::FractalNoise {
        fractal_type: Animatable::new_constant(0.0),
        contrast: Animatable::new_constant(90.0),
        brightness: Animatable::new_constant(0.0),
        complexity: Animatable::new_constant(2.0),
        evolution: Animatable::new_constant(0.0),
    };
    assert_eq!(effect_parameter_range(&fractal, "fractal_type"), (0.0, 3.0));
    assert_eq!(effect_parameter_range(&fractal, "complexity"), (1.0, 10.0));

    let minimax = EffectType::Minimax {
        operation: Animatable::new_constant(0.0),
        radius: Animatable::new_constant(3.0),
    };
    assert_eq!(effect_parameter_range(&minimax, "operation"), (0.0, 1.0));
    assert_eq!(effect_parameter_range(&minimax, "radius"), (0.0, 16.0));

    let letterbox = EffectType::Letterbox {
        frac: Animatable::new_constant(0.12),
    };
    assert_eq!(effect_parameter_range(&letterbox, "frac"), (0.0, 0.5));
}

#[test]
fn glow_and_vignette_ranges_match_their_render_units() {
    use kagari_vfx::core::timeline::{Animatable, EffectType};

    let glow = EffectType::Glow {
        threshold: Animatable::new_constant(65.0),
        radius: Animatable::new_constant(12.0),
        intensity: Animatable::new_constant(60.0),
        color: Animatable::new_constant([1.0, 1.0, 1.0, 1.0]),
    };
    assert_eq!(effect_parameter_range(&glow, "threshold"), (0.0, 100.0));
    assert_eq!(effect_parameter_range(&glow, "intensity"), (0.0, 100.0));

    let vignette = EffectType::Vignette {
        intensity: Animatable::new_constant(40.0),
        roundness: Animatable::new_constant(1.0),
        feather: Animatable::new_constant(70.0),
        color: Animatable::new_constant([0.0, 0.0, 0.0, 1.0]),
    };
    assert_eq!(effect_parameter_range(&vignette, "roundness"), (0.1, 2.0));
}

#[test]
fn discrete_effect_choices_are_keyframed_as_hold() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::timeline::{Animatable, EffectType};

    let effect = EffectType::Minimax {
        operation: Animatable::new_constant(0.0),
        radius: Animatable::new_constant(3.0),
    };
    assert_eq!(
        effect_parameter_choice_kind(&effect, "operation"),
        Some("minimax_operation")
    );

    let mut track =
        Animatable::new_animated(vec![Keyframe::new(0, 0.0, InterpolationType::Linear)]);
    add_current_keyframe_with_interpolation(&mut track, 12, InterpolationType::Hold);
    assert_eq!(
        track.keyframes().unwrap()[1].interpolation,
        InterpolationType::Hold
    );
}
