use super::*;

#[test]
fn duplicate_selected_keyframes_range_select_delete_and_jump_extremes_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id0 = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(20, 100.0, InterpolationType::Linear),
            Keyframe::new(80, 50.0, InterpolationType::Linear),
        ]);
        comp.layers[0].transform.rotation =
            Animatable::new_animated(vec![Keyframe::new(15, 45.0, InterpolationType::Linear)]);
        comp.layers[0].id.clone()
    };

    // Jump to first / last keyframe on selected layer
    app.selected_layer_id = Some(id0.clone());
    app.current_frame = 30;
    invoke(&mut app, "jump_to_first_keyframe", None);
    assert_eq!(app.current_frame, 10);
    invoke(&mut app, "jump_to_last_keyframe", None);
    assert_eq!(app.current_frame, 80);

    // Select keyframes in work area [10, 25] -> 10, 15, 20 (excludes 80)
    app.playback_range = Some((10, 25));
    invoke(&mut app, "select_keyframes_in_work_area", None);
    assert_eq!(app.selected_keyframe_frames.len(), 3);
    assert!(!app.selected_keyframe_frames.contains(&(id0.clone(), 80)));

    // Duplicate selected (10, 15, 20) at playhead (frame 40) -> 40, 45, 50
    app.current_frame = 40;
    invoke(&mut app, "duplicate_selected_keyframes_at_playhead", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Animatable::Animated(ok) = &layer.transform.opacity else {
            panic!("opacity should remain animated");
        };
        assert_eq!(
            ok.iter().map(|k| k.frame).collect::<Vec<_>>(),
            vec![10, 20, 40, 50, 80]
        );
        let Animatable::Animated(rk) = &layer.transform.rotation else {
            panic!("rotation should remain animated");
        };
        assert_eq!(rk.iter().map(|k| k.frame).collect::<Vec<_>>(), vec![15, 45]);
    }

    // Select keyframes at playhead (frame 40 -> only (id0, 40)) and delete it
    app.current_frame = 40;
    invoke(&mut app, "select_keyframes_at_playhead", None);
    assert_eq!(
        app.selected_keyframe_frames,
        [(id0.clone(), 40)].into_iter().collect()
    );
    invoke(&mut app, "delete_selected_keyframes", None);
    let Animatable::Animated(ok) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should remain animated");
    };
    assert_eq!(
        ok.iter().map(|k| k.frame).collect::<Vec<_>>(),
        vec![10, 20, 50, 80]
    );
}

#[test]
fn center_in_comp_single_prop_resets_and_expression_presets_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::Expression;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
    }
    invoke(&mut app, "add_shape_layer", None);
    let id0 = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.position = Animatable::new_constant([100.0, 200.0]);
        comp.layers[0].transform.scale = Animatable::new_animated(vec![Keyframe::new(
            0,
            [50.0, 50.0],
            InterpolationType::Linear,
        )]);
        comp.layers[0].transform.rotation = Animatable::new_constant(45.0);
        comp.layers[0].transform.opacity = Animatable::new_constant(25.0);
        comp.layers[0].id.clone()
    };

    app.selected_layer_id = Some(id0);
    invoke(&mut app, "center_selected_layer_in_comp", None);
    invoke(&mut app, "reset_selected_layer_scale", None);
    invoke(&mut app, "reset_selected_layer_rotation", None);
    invoke(&mut app, "reset_selected_layer_opacity", None);
    {
        let t = &app.project_model.active_composition().layers[0].transform;
        assert_eq!(t.position.evaluate(0), [960.0, 540.0]);
        assert_eq!(t.scale.evaluate(0), [100.0, 100.0]);
        assert!(matches!(t.scale, Animatable::Constant(_)));
        assert!((t.rotation.evaluate(0) - 0.0).abs() < 0.01);
        assert!((t.opacity.evaluate(0) - 100.0).abs() < 0.01);
    }

    // Apply expression presets to active channels, then clear all
    app.graph_channel = GraphChannel::Opacity;
    invoke(&mut app, "apply_loop_out_expression", None);
    assert!(matches!(
        app.project_model.active_composition().layers[0]
            .transform
            .opacity_expression,
        Some(Expression::LoopOut)
    ));
    invoke(&mut app, "apply_pingpong_expression", None);
    assert!(matches!(
        app.project_model.active_composition().layers[0]
            .transform
            .opacity_expression,
        Some(Expression::PingPong)
    ));
    app.graph_channel = GraphChannel::Rotation;
    invoke(&mut app, "apply_wiggle_expression", None);
    assert!(matches!(
        app.project_model.active_composition().layers[0]
            .transform
            .rotation_expression,
        Some(Expression::Wiggle { .. })
    ));

    invoke(&mut app, "clear_selected_layer_expressions", None);
    let t = &app.project_model.active_composition().layers[0].transform;
    assert!(t.opacity_expression.is_none());
    assert!(t.rotation_expression.is_none());
}

#[test]
fn parent_to_new_null_anchor_position_reset_and_time_driver_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::{Expression, LayerType};

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
    }
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.position = Animatable::new_constant([100.0, 200.0]);
        comp.layers[1].transform.position = Animatable::new_constant([300.0, 400.0]);
        comp.layers[0].transform.anchor_point = Animatable::new_constant([50.0, 60.0]);
        (comp.layers[0].id.clone(), comp.layers[1].id.clone())
    };

    // Parent both layers to a newly created Null at centroid [200, 300]
    app.selected_layer_id = Some(id0.clone());
    app.align_selected_layer_ids = [id0.clone(), id1].into_iter().collect();
    invoke(&mut app, "create_null_parent_for_selected_layers", None);
    let null_id = app
        .selected_layer_id
        .clone()
        .expect("new null should be selected");
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers.len(), 3);
        assert!(matches!(comp.layers[0].layer_type, LayerType::Null));
        assert_eq!(comp.layers[0].id, null_id);
        assert_eq!(
            comp.layers[0].transform.position.evaluate(0),
            [200.0, 300.0]
        );
        assert_eq!(comp.layers[1].parent_id.as_deref(), Some(null_id.as_str()));
        assert_eq!(comp.layers[2].parent_id.as_deref(), Some(null_id.as_str()));
    }

    // Reset anchor & position (clearing position keyframes) on id0
    app.selected_layer_id = Some(id0);
    app.project_model.active_composition_mut().layers[1]
        .transform
        .position = Animatable::new_animated(vec![Keyframe::new(
        0,
        [10.0, 20.0],
        InterpolationType::Linear,
    )]);
    invoke(&mut app, "reset_selected_layer_anchor_point", None);
    invoke(&mut app, "reset_selected_layer_position", None);
    {
        let t = &app.project_model.active_composition().layers[1].transform;
        assert_eq!(t.anchor_point.evaluate(0), [0.0, 0.0]);
        assert_eq!(t.position.evaluate(0), [960.0, 540.0]);
        assert!(matches!(t.position, Animatable::Constant(_)));
    }

    // Apply time * 360 expression to Rotation
    app.graph_channel = GraphChannel::Rotation;
    invoke(&mut app, "apply_time_driver_expression", None);
    assert!(matches!(
        app.project_model.active_composition().layers[1]
            .transform
            .rotation_expression,
        Some(Expression::TimeDriver {
            multiplier: 360.0,
            offset: 0.0
        })
    ));
}

#[test]
fn copy_paste_layer_effects_before_after_keys_and_ease_in_out_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(25, 50.0, InterpolationType::Linear),
            Keyframe::new(40, 100.0, InterpolationType::Linear),
        ]);
        (comp.layers[0].id.clone(), comp.layers[1].id.clone())
    };

    // Add blur effect to id0, copy it, paste onto id1
    app.selected_layer_id = Some(id0.clone());
    app.add_effect("blur");
    invoke(&mut app, "copy_selected_layer_effects", None);
    app.selected_layer_id = Some(id1.clone());
    app.align_selected_layer_ids = [id1].into_iter().collect();
    invoke(&mut app, "paste_layer_effects", None);
    assert_eq!(
        app.project_model.active_composition().layers[1]
            .effects
            .len(),
        1
    );
    assert_ne!(
        app.project_model.active_composition().layers[0].effects[0].id,
        app.project_model.active_composition().layers[1].effects[0].id
    );

    // Select keyframes before playhead (frame 25 -> 10, 25) and apply Easy Ease In
    app.selected_layer_id = Some(id0.clone());
    app.current_frame = 25;
    invoke(&mut app, "select_keyframes_before_playhead", None);
    assert_eq!(
        app.selected_keyframe_frames,
        [(id0.clone(), 10), (id0.clone(), 25)].into_iter().collect()
    );
    invoke(&mut app, "set_selected_keyframes_ease_in", None);
    {
        let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
            .transform
            .opacity
        else {
            panic!("opacity should be animated");
        };
        // Easy Ease In edits the segment arriving at key 25, which in
        // Kagari's segment model is stored on the previous key (frame 10).
        // Its outgoing side stays linear and only the incoming side eases.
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
    }

    // Select keyframes after playhead (frame 25 -> 25, 40) and apply Easy Ease Out
    invoke(&mut app, "select_keyframes_after_playhead", None);
    assert_eq!(
        app.selected_keyframe_frames,
        [(id0.clone(), 25), (id0, 40)].into_iter().collect()
    );
    invoke(&mut app, "set_selected_keyframes_ease_out", None);
    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    // Easy Ease Out edits only the segment leaving each selected key.
    for key in &kfs[1..] {
        assert!(matches!(
            &key.interpolation,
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
    }
}

#[test]
fn property_marquee_selection_mask_copy_paste_and_switches_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::mask::Mask;
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    app.timeline_width = 500.0;
    app.timeline_vertical_scroll = 0.0;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1) = {
        let comp = app.project_model.active_composition_mut();
        // Expand layer 0: Opacity is the 5th property row (y = 22 + 28 + 4*20 = 130..150, center=140)
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(20, 100.0, InterpolationType::Linear),
            Keyframe::new(80, 0.0, InterpolationType::Linear),
        ]);
        comp.layers[0].masks.push(Mask::new_rect(
            "m0".to_owned(),
            "Mask 0".to_owned(),
            0.0,
            0.0,
            50.0,
            50.0,
        ));
        (comp.layers[0].id.clone(), comp.layers[1].id.clone())
    };

    app.expanded_timeline_layers.insert(id0.clone());
    // Marquee over x=[25.0, 125.0] (frames 5..25) and y=[132.0, 148.0] (Opacity row only)
    app.apply_timeline_marquee_selection(25.0, 132.0, 125.0, 148.0);
    assert_eq!(
        app.selected_keyframe_frames,
        [(id0.clone(), 10), (id0.clone(), 20)].into_iter().collect()
    );

    // Copy masks from id0 and paste onto id1
    app.selected_layer_id = Some(id0.clone());
    invoke(&mut app, "copy_selected_layer_masks", None);
    app.selected_layer_id = Some(id1.clone());
    app.align_selected_layer_ids = [id1.clone()].into_iter().collect();
    invoke(&mut app, "paste_layer_masks", None);
    assert_eq!(
        app.project_model.active_composition().layers[1].masks.len(),
        1
    );
    assert_ne!(
        app.project_model.active_composition().layers[0].masks[0].id,
        app.project_model.active_composition().layers[1].masks[0].id
    );

    // Toggle solo, visible, locked on id1
    invoke(&mut app, "toggle_selected_layer_solo", None);
    invoke(&mut app, "toggle_selected_layer_visible", None);
    invoke(&mut app, "toggle_selected_layer_locked", None);
    let layer1 = &app.project_model.active_composition().layers[1];
    assert!(layer1.solo);
    assert!(!layer1.visible);
    assert!(layer1.locked);
}

#[test]
fn unmute_unshy_comp_shy_enable_3d_descendants_and_slide_wa_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        let id0 = comp.layers[0].id.clone();
        let id1 = comp.layers[1].id.clone();
        let id2 = comp.layers[2].id.clone();
        // Hierarchy: id2 -> id1 -> id0
        comp.layers[1].parent_id = Some(id2.clone());
        comp.layers[0].parent_id = Some(id1.clone());
        comp.layers[0].audio_muted = true;
        comp.layers[1].is_shy = true;
        comp.layers[0].in_frame = 0;
        comp.layers[0].out_frame = 20;
        comp.layers[1].in_frame = 0;
        comp.layers[1].out_frame = 30;
        (id0, id1, id2)
    };

    // Unmute & unshy all, toggle comp shy switch
    invoke(&mut app, "unmute_all_layers", None);
    invoke(&mut app, "unshy_all_layers", None);
    let before_shy = app.hide_shy_layers;
    invoke(&mut app, "toggle_comp_shy_switch", None);
    assert_eq!(app.hide_shy_layers, !before_shy);
    {
        let comp = app.project_model.active_composition();
        assert!(comp.layers.iter().all(|l| !l.audio_muted));
        assert!(comp.layers.iter().all(|l| !l.is_shy));
    }

    // Select recursive descendants of id2 -> id0 and id1
    app.selected_layer_id = Some(id2);
    invoke(&mut app, "select_descendant_layers", None);
    assert_eq!(
        app.align_selected_layer_ids,
        [id0, id1].into_iter().collect()
    );

    // Enable 3D on selected (id0, id1) and slide them to work area [10, 70]
    invoke(&mut app, "enable_3d_selected_layers", None);
    app.playback_range = Some((10, 70));
    invoke(&mut app, "slide_selected_layers_to_work_area_start", None);
    {
        let comp = app.project_model.active_composition();
        assert!(comp.layers[0].is_3d);
        assert!(comp.layers[1].is_3d);
        assert_eq!(
            (comp.layers[0].in_frame, comp.layers[0].out_frame),
            (10, 30)
        );
        assert_eq!(
            (comp.layers[1].in_frame, comp.layers[1].out_frame),
            (10, 40)
        );
    }
    invoke(&mut app, "slide_selected_layers_to_work_area_end", None);
    let comp = app.project_model.active_composition();
    assert_eq!(
        (comp.layers[0].in_frame, comp.layers[0].out_frame),
        (50, 70)
    );
    assert_eq!(
        (comp.layers[1].in_frame, comp.layers[1].out_frame),
        (40, 70)
    );
}

#[path = "ae_keyframe_clipboard_and_range_part2.rs"]
mod ae_keyframe_clipboard_and_range_part2;
