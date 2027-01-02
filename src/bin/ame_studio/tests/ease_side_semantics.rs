use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

fn keyed_opacity() -> Animatable<f32> {
    Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(10, 100.0, InterpolationType::Linear),
        Keyframe::new(20, 0.0, InterpolationType::Linear),
    ])
}

fn app_with_selected_opacity_key() -> (KagariStudio, String) {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id = app.project_model.active_composition().layers[0].id.clone();
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = keyed_opacity();
    app.selected_layer_id = Some(id.clone());
    app.selected_keyframe_frames = [(id.clone(), 10)].into_iter().collect();
    (app, id)
}

#[test]
fn easy_ease_in_and_out_edit_only_the_selected_side() {
    // Easy Ease In at key 10 eases the arriving segment, stored on key 0.
    let (mut app, id) = app_with_selected_opacity_key();
    invoke(&mut app, "set_selected_keyframes_ease_in", None);
    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    assert!(matches!(
        kfs[0].interpolation,
        InterpolationType::Bezier {
            incoming,
            custom_bezier: Some([x1, y1, x2, y2]),
            ..
        } if (incoming.influence - 1.0 / 3.0).abs() < 1e-4
            && incoming.speed.abs() < 1e-4
            && (x1 - 1.0 / 3.0).abs() < 1e-4
            && (y1 - 1.0 / 3.0).abs() < 1e-4
            && (x2 - 2.0 / 3.0).abs() < 1e-4
            && (y2 - 1.0).abs() < 1e-4
    ));
    assert_eq!(kfs[1].interpolation, InterpolationType::Linear);
    assert_eq!(kfs[2].interpolation, InterpolationType::Linear);

    // Easy Ease Out at key 10 eases the departing segment, stored on key 10.
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = keyed_opacity();
    app.selected_keyframe_frames = [(id, 10)].into_iter().collect();
    invoke(&mut app, "set_selected_keyframes_ease_out", None);
    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    assert_eq!(kfs[0].interpolation, InterpolationType::Linear);
    assert!(matches!(
        kfs[1].interpolation,
        InterpolationType::Bezier {
            outgoing,
            custom_bezier: Some([x1, y1, x2, y2]),
            ..
        } if (outgoing.influence - 1.0 / 3.0).abs() < 1e-4
            && outgoing.speed.abs() < 1e-4
            && (x1 - 1.0 / 3.0).abs() < 1e-4
            && y1.abs() < 1e-4
            && (x2 - 2.0 / 3.0).abs() < 1e-4
            && (y2 - 2.0 / 3.0).abs() < 1e-4
    ));
    assert_eq!(kfs[2].interpolation, InterpolationType::Linear);
}

#[test]
fn ae_ease_shortcuts_map_to_incoming_and_outgoing_sides() {
    // Shift+F9 -> Easy Ease In (incoming side only).
    let (mut app, id) = app_with_selected_opacity_key();
    assert!(app.on_shortcut(
        "F9",
        ame_ui::event::KeyModifiers {
            shift: true,
            ..Default::default()
        }
    ));
    {
        let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
            .transform
            .opacity
        else {
            panic!("opacity should be animated");
        };
        assert!(matches!(
            kfs[0].interpolation,
            InterpolationType::Bezier {
                custom_bezier: Some([_, _, x2, y2]),
                ..
            } if (x2 - 2.0 / 3.0).abs() < 1e-4 && (y2 - 1.0).abs() < 1e-4
        ));
        assert_eq!(kfs[1].interpolation, InterpolationType::Linear);
    }

    // Ctrl+Shift+F9 -> Easy Ease Out (outgoing side only).
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = keyed_opacity();
    app.selected_keyframe_frames = [(id, 10)].into_iter().collect();
    assert!(app.on_shortcut(
        "F9",
        ame_ui::event::KeyModifiers {
            control: true,
            shift: true,
            ..Default::default()
        }
    ));
    {
        let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
            .transform
            .opacity
        else {
            panic!("opacity should be animated");
        };
        assert_eq!(kfs[0].interpolation, InterpolationType::Linear);
        assert!(matches!(
            kfs[1].interpolation,
            InterpolationType::Bezier {
                custom_bezier: Some([x1, y1, _, _]),
                ..
            } if (x1 - 1.0 / 3.0).abs() < 1e-4 && y1.abs() < 1e-4
        ));
    }

    // Plain F9 stays Easy Ease with both sides.
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = keyed_opacity();
    app.selected_keyframe_frames = [(
        app.project_model.active_composition().layers[0].id.clone(),
        10,
    )]
    .into_iter()
    .collect();
    assert!(app.on_shortcut("F9", ame_ui::event::KeyModifiers::default()));
    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    assert!(matches!(
        kfs[0].interpolation,
        InterpolationType::Bezier {
            custom_bezier: Some([x1, y1, x2, y2]),
            ..
        } if (x1 - 1.0 / 3.0).abs() < 1e-4
            && (y1 - 1.0 / 3.0).abs() < 1e-4
            && (x2 - 2.0 / 3.0).abs() < 1e-4
            && (y2 - 1.0).abs() < 1e-4
    ));
    assert!(matches!(
        kfs[1].interpolation,
        InterpolationType::Bezier {
            custom_bezier: Some([x1, y1, x2, y2]),
            ..
        } if (x1 - 1.0 / 3.0).abs() < 1e-4
            && y1.abs() < 1e-4
            && (x2 - 2.0 / 3.0).abs() < 1e-4
            && (y2 - 2.0 / 3.0).abs() < 1e-4
    ));
    assert_eq!(kfs[2].interpolation, InterpolationType::Linear);
}

#[test]
fn selected_key_easing_reaches_masks_shapes_and_trim_paths() {
    use kagari_vfx::core::timeline::{LayerType, ShapeType, TrimPaths};

    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(id.clone());
    invoke(&mut app, "add_rect_mask", None);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        let LayerType::Shape { shape_type, .. } = &mut layer.layer_type else {
            panic!("shape layer expected");
        };
        let ShapeType::Rectangle { width, .. } = shape_type else {
            panic!("rectangle shape expected");
        };
        *width = keyed_opacity();
    }
    app.project_model.active_composition_mut().layers[0].trim_paths = Some(TrimPaths {
        start: keyed_opacity(),
        end: Animatable::new_constant(100.0),
        offset: Animatable::new_constant(0.0),
    });
    app.project_model.active_composition_mut().layers[0].masks[0].feather = keyed_opacity();
    app.selected_keyframe_frames = [(id, 10)].into_iter().collect();

    invoke(&mut app, "ease_selected_layer", None);

    let layer = &app.project_model.active_composition().layers[0];
    for (label, track) in [
        ("mask feather", &layer.masks[0].feather),
        ("trim path start", &layer.trim_paths.as_ref().unwrap().start),
        (
            "shape width",
            match &layer.layer_type {
                LayerType::Shape {
                    shape_type: ShapeType::Rectangle { width, .. },
                    ..
                } => width,
                _ => panic!("rectangle expected"),
            },
        ),
    ] {
        let Animatable::Animated(kfs) = track else {
            panic!("{label} should be animated");
        };
        let key = kfs
            .iter()
            .find(|key| key.frame == 10)
            .unwrap_or_else(|| panic!("{label} key at frame 10"));
        assert!(
            matches!(
                key.interpolation,
                InterpolationType::Bezier {
                    outgoing,
                    incoming,
                    custom_bezier: Some([x1, y1, x2, y2]),
                } if (outgoing.influence - 1.0 / 3.0).abs() < 1e-4
                    && outgoing.speed.abs() < 1e-4
                    && (incoming.influence - 1.0 / 3.0).abs() < 1e-4
                    && (incoming.speed + 1.0 / 3.0).abs() < 1e-4
                    && (x1 - 1.0 / 3.0).abs() < 1e-4
                    && y1.abs() < 1e-4
                    && (x2 - 2.0 / 3.0).abs() < 1e-4
                    && (y2 - 2.0 / 3.0).abs() < 1e-4
            ),
            "{label} key was {:?}",
            key.interpolation
        );
    }
}

fn moving_opacity() -> Animatable<f32> {
    Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(10, 100.0, InterpolationType::Linear),
        Keyframe::new(20, 300.0, InterpolationType::Linear),
    ])
}

fn approx_auto(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn selected_key_auto_bezier_smooths_speed_through_the_key() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id = app.project_model.active_composition().layers[0].id.clone();
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = moving_opacity();
    app.selected_layer_id = Some(id.clone());
    app.selected_keyframe_frames = [(id, 10)].into_iter().collect();

    invoke(&mut app, "set_selected_keyframes_bezier", None);

    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    let InterpolationType::Bezier {
        incoming,
        custom_bezier,
        ..
    } = kfs[0].interpolation
    else {
        panic!("arriving segment should be Auto Bezier");
    };
    approx_auto(incoming.speed, 450.0);
    let [_, _, _, y2] = custom_bezier.unwrap();
    approx_auto(y2, 0.5);
    let InterpolationType::Bezier {
        outgoing,
        custom_bezier,
        ..
    } = kfs[1].interpolation
    else {
        panic!("departing segment should be Auto Bezier");
    };
    approx_auto(outgoing.speed, 450.0);
    let [x1, y1, _, _] = custom_bezier.unwrap();
    approx_auto(x1, 1.0 / 3.0);
    approx_auto(y1, 0.25);
    assert_eq!(kfs[2].interpolation, InterpolationType::Linear);
}

#[test]
fn whole_channel_auto_bezier_smooths_every_segment() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = moving_opacity();
    app.graph_channel = GraphChannel::Opacity;

    invoke(&mut app, "graph_set_bezier_keyframes", None);

    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    assert!(kfs
        .iter()
        .all(|key| matches!(key.interpolation, InterpolationType::Bezier { .. })));
    let InterpolationType::Bezier { custom_bezier, .. } = kfs[0].interpolation else {
        panic!("first segment should be Bezier");
    };
    let [_, y1, x2, y2] = custom_bezier.unwrap();
    approx_auto(y1, 1.0 / 3.0);
    approx_auto(x2, 2.0 / 3.0);
    approx_auto(y2, 0.5);
    let InterpolationType::Bezier { custom_bezier, .. } = kfs[1].interpolation else {
        panic!("second segment should be Bezier");
    };
    let [x1, y1, _, y2] = custom_bezier.unwrap();
    approx_auto(x1, 1.0 / 3.0);
    approx_auto(y1, 0.25);
    approx_auto(y2, 2.0 / 3.0);
}

#[test]
fn graph_cycle_linear_key_uses_auto_bezier_handles() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    app.project_model.active_composition_mut().layers[0]
        .transform
        .rotation = moving_opacity();
    app.graph_channel = GraphChannel::Rotation;
    app.current_frame = 10;

    invoke(&mut app, "graph_cycle_interpolation", None);

    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .rotation
    else {
        panic!("rotation should be animated");
    };
    let InterpolationType::Bezier { custom_bezier, .. } = kfs[0].interpolation else {
        panic!("arriving segment should be Auto Bezier");
    };
    let [_, _, _, y2] = custom_bezier.unwrap();
    approx_auto(y2, 0.5);
    let InterpolationType::Bezier { custom_bezier, .. } = kfs[1].interpolation else {
        panic!("departing segment should be Auto Bezier");
    };
    let [_, y1, _, _] = custom_bezier.unwrap();
    approx_auto(y1, 0.25);
    assert_eq!(kfs[2].interpolation, InterpolationType::Linear);
}
