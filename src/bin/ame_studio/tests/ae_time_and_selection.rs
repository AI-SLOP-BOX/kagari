use super::*;

#[test]
fn freeze_frame_time_reverse_and_reset_timing_work() {
    use kagari_vfx::core::keyframe::InterpolationType;
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 10;
        comp.layers[0].out_frame = 70;
    }

    // Time-reverse layer
    invoke(&mut app, "time_reverse_selected_layer", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Some(Animatable::Animated(kfs)) = &layer.time_remap else {
            panic!("time_remap should be enabled");
        };
        assert_eq!(kfs.len(), 2);
        assert_eq!(kfs[0].frame, 10);
        assert!((kfs[0].value - 70.0).abs() < 0.01);
        assert_eq!(kfs[1].frame, 70);
        assert!((kfs[1].value - 10.0).abs() < 0.01);
    }

    // Freeze frame at playhead (frame 25)
    app.current_frame = 25;
    invoke(&mut app, "freeze_frame_at_playhead", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Some(Animatable::Animated(kfs)) = &layer.time_remap else {
            panic!("time_remap should hold frozen frame");
        };
        assert_eq!(kfs.len(), 1);
        assert_eq!(kfs[0].frame, 25);
        assert_eq!(kfs[0].interpolation, InterpolationType::Hold);
        assert!((kfs[0].value - 55.0).abs() < 0.01);
    }

    // Reset layer timing to full comp duration
    invoke(&mut app, "reset_selected_layer_timing", None);
    let layer = &app.project_model.active_composition().layers[0];
    assert_eq!(layer.in_frame, 0);
    assert_eq!(layer.out_frame, 120);
}

#[test]
fn invert_selection_select_children_and_shy_unselected_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        let id0 = comp.layers[0].id.clone();
        let id1 = comp.layers[1].id.clone();
        let id2 = comp.layers[2].id.clone();
        comp.layers[0].parent_id = Some(id2.clone());
        comp.layers[1].parent_id = Some(id2.clone());
        (id0, id1, id2)
    };

    // Select parent (id2) and shy unselected (id0, id1)
    app.selected_layer_id = Some(id2.clone());
    app.align_selected_layer_ids = [id2.clone()].into_iter().collect();
    invoke(&mut app, "shy_unselected_layers", None);
    {
        let comp = app.project_model.active_composition();
        assert!(comp.layers[0].is_shy);
        assert!(comp.layers[1].is_shy);
        assert!(!comp.layers[2].is_shy);
    }

    // Select children of id2 -> id0, id1
    invoke(&mut app, "select_layer_children", None);
    let expected_children: std::collections::HashSet<String> =
        [id0.clone(), id1.clone()].into_iter().collect();
    assert_eq!(app.align_selected_layer_ids, expected_children);
    assert_eq!(app.selected_layer_id.as_deref(), Some(id0.as_str()));

    // Invert selection -> id2
    invoke(&mut app, "invert_layer_selection", None);
    let expected_inverted: std::collections::HashSet<String> = [id2.clone()].into_iter().collect();
    assert_eq!(app.align_selected_layer_ids, expected_inverted);
    assert_eq!(app.selected_layer_id.as_deref(), Some(id2.as_str()));
}

#[test]
fn align_distribute_and_layer_switches_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 0;
        comp.layers[0].out_frame = 20;
        comp.layers[1].in_frame = 5;
        comp.layers[1].out_frame = 25;
        comp.layers[2].in_frame = 40;
        comp.layers[2].out_frame = 60;
        (
            comp.layers[0].id.clone(),
            comp.layers[1].id.clone(),
            comp.layers[2].id.clone(),
        )
    };

    // Distribute evenly across [0, 40] -> 0, 20, 40
    app.align_selected_layer_ids = [id0.clone(), id1.clone(), id2.clone()]
        .into_iter()
        .collect();
    app.selected_layer_id = Some(id0.clone());
    invoke(&mut app, "distribute_layers_evenly", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers[1].in_frame, 20);
        assert_eq!(comp.layers[1].out_frame, 40);
    }

    // Align selected layers to playhead (frame 15)
    app.current_frame = 15;
    invoke(&mut app, "align_layers_to_playhead", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers[0].in_frame, 15);
        assert_eq!(comp.layers[0].out_frame, 35);
        assert_eq!(comp.layers[1].in_frame, 15);
        assert_eq!(comp.layers[2].in_frame, 15);
    }

    // Toggle adjustment, guide, 3D, and enable motion blur for all
    invoke(&mut app, "toggle_selected_layer_adjustment", None);
    invoke(&mut app, "toggle_selected_layer_guide", None);
    invoke(&mut app, "toggle_selected_layer_3d", None);
    invoke(&mut app, "enable_motion_blur_all_layers", None);
    let comp = app.project_model.active_composition();
    assert!(comp.layers[0].is_adjustment_layer);
    assert!(comp.layers[0].is_guide_layer);
    assert!(comp.layers[0].is_3d);
    assert!(comp.layers.iter().all(|l| l.motion_blur));
}

#[test]
fn layer_switches_and_channel_interpolation_converters_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(0, 0.0, InterpolationType::Linear),
            Keyframe::new(30, 100.0, InterpolationType::Linear),
        ]);
    }
    let before_fx = app.project_model.active_composition().layers[0].effects_enabled;
    let before_mb = app.project_model.active_composition().layers[0].motion_blur;
    let before_fb = app.project_model.active_composition().layers[0].frame_blending;
    let before_col = app.project_model.active_composition().layers[0].is_collapsed;

    invoke(&mut app, "toggle_selected_layer_effects_enabled", None);
    invoke(&mut app, "toggle_selected_layer_motion_blur", None);
    invoke(&mut app, "toggle_selected_layer_frame_blending", None);
    invoke(&mut app, "toggle_selected_layer_collapsed", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        assert_eq!(layer.effects_enabled, !before_fx);
        assert_eq!(layer.motion_blur, !before_mb);
        assert_eq!(layer.frame_blending, !before_fb);
        assert_eq!(layer.is_collapsed, !before_col);
    }

    app.graph_channel = GraphChannel::Opacity;
    invoke(&mut app, "graph_set_hold_keyframes", None);
    if let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    {
        assert!(kfs
            .iter()
            .all(|k| k.interpolation == InterpolationType::Hold));
    } else {
        panic!("opacity should remain animated");
    }

    invoke(&mut app, "graph_set_bezier_keyframes", None);
    if let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    {
        assert!(kfs
            .iter()
            .all(|k| matches!(k.interpolation, InterpolationType::Bezier { .. })));
    } else {
        panic!("opacity should remain animated");
    }

    invoke(&mut app, "graph_set_linear_keyframes", None);
    if let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    {
        assert!(kfs
            .iter()
            .all(|k| k.interpolation == InterpolationType::Linear));
    } else {
        panic!("opacity should remain animated");
    }
}

#[test]
fn markers_audio_mute_animated_and_rig_solo_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        let id0 = comp.layers[0].id.clone();
        let id1 = comp.layers[1].id.clone();
        let id2 = comp.layers[2].id.clone();
        // Hierarchy: id2 -> id1 -> id0; id1 is animated
        comp.layers[1].parent_id = Some(id2.clone());
        comp.layers[0].parent_id = Some(id1.clone());
        comp.layers[1].transform.rotation = Animatable::new_animated(vec![
            Keyframe::new(0, 0.0, InterpolationType::Linear),
            Keyframe::new(20, 90.0, InterpolationType::Linear),
        ]);
        (id0, id1, id2)
    };

    // Toggle audio mute on selected layer
    app.selected_layer_id = Some(id0.clone());
    let before_mute = app.project_model.active_composition().layers[0].audio_muted;
    invoke(&mut app, "toggle_selected_layer_audio_muted", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].audio_muted,
        !before_mute
    );

    // Select animated layers -> only id1
    invoke(&mut app, "select_animated_layers", None);
    assert_eq!(
        app.align_selected_layer_ids,
        [id1.clone()].into_iter().collect()
    );

    // Select unparented layers -> only id2
    invoke(&mut app, "select_unparented_layers", None);
    assert_eq!(
        app.align_selected_layer_ids,
        [id2.clone()].into_iter().collect()
    );

    // Solo id1 with children -> solos id1 and id0, not id2
    app.selected_layer_id = Some(id1.clone());
    invoke(&mut app, "solo_selected_with_children", None);
    {
        let comp = app.project_model.active_composition();
        assert!(comp.layers[0].solo);
        assert!(comp.layers[1].solo);
        assert!(!comp.layers[2].solo);
    }

    // Add comp markers at 12 and 45, then jump next / prev
    app.current_frame = 12;
    invoke(&mut app, "add_comp_marker_at_playhead", None);
    app.current_frame = 45;
    invoke(&mut app, "add_comp_marker_at_playhead", None);
    assert_eq!(app.project_model.active_composition().markers.len(), 2);

    app.current_frame = 0;
    invoke(&mut app, "jump_to_next_comp_marker", None);
    assert_eq!(app.current_frame, 12);
    invoke(&mut app, "jump_to_next_comp_marker", None);
    assert_eq!(app.current_frame, 45);
    invoke(&mut app, "jump_to_prev_comp_marker", None);
    assert_eq!(app.current_frame, 12);
}

#[test]
fn time_stretch_batch_parenting_and_trim_to_work_area_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 0;
        comp.layers[0].out_frame = 40;
        (
            comp.layers[0].id.clone(),
            comp.layers[1].id.clone(),
            comp.layers[2].id.clone(),
        )
    };

    // Time stretch 50% (out_frame 40 -> 20), then 200% (20 -> 40)
    app.selected_layer_id = Some(id0.clone());
    invoke(&mut app, "time_stretch_selected_layer_half", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].out_frame,
        20
    );
    invoke(&mut app, "time_stretch_selected_layer_double", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].out_frame,
        40
    );

    // Batch parent id1, id2 to active id0, then select parent from id1, then unparent
    app.selected_layer_id = Some(id0.clone());
    app.align_selected_layer_ids = [id0.clone(), id1.clone(), id2.clone()]
        .into_iter()
        .collect();
    invoke(&mut app, "parent_selected_layers_to_active", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers[0].parent_id, None);
        assert_eq!(comp.layers[1].parent_id.as_deref(), Some(id0.as_str()));
        assert_eq!(comp.layers[2].parent_id.as_deref(), Some(id0.as_str()));
    }
    app.selected_layer_id = Some(id1.clone());
    invoke(&mut app, "select_parent_layer", None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(id0.as_str()));

    app.align_selected_layer_ids = [id1.clone(), id2.clone()].into_iter().collect();
    invoke(&mut app, "unparent_selected_layers", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers[1].parent_id, None);
        assert_eq!(comp.layers[2].parent_id, None);
    }

    // Trim selected layers to work area [15, 75]
    app.playback_range = Some((15, 75));
    app.align_selected_layer_ids = [id0, id1].into_iter().collect();
    invoke(&mut app, "trim_selected_layers_to_work_area", None);
    let comp = app.project_model.active_composition();
    assert_eq!(comp.layers[0].in_frame, 15);
    assert_eq!(comp.layers[0].out_frame, 75);
    assert_eq!(comp.layers[1].in_frame, 15);
    assert_eq!(comp.layers[1].out_frame, 75);
}

#[test]
fn timeline_reveal_animated_expand_collapse_and_shift_layer_keys_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1) = {
        let comp = app.project_model.active_composition_mut();
        let id0 = comp.layers[0].id.clone();
        let id1 = comp.layers[1].id.clone();
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(30, 100.0, InterpolationType::Linear),
        ]);
        (id0, id1)
    };

    // Expand all, then collapse all
    invoke(&mut app, "expand_all_timeline_layers", None);
    assert!(app.expanded_timeline_layers.contains(&id0));
    assert!(app.expanded_timeline_layers.contains(&id1));
    invoke(&mut app, "collapse_all_timeline_layers", None);
    assert!(app.expanded_timeline_layers.is_empty());

    // Reveal animated layers -> expands only id0, then toggles it off
    invoke(&mut app, "reveal_animated_timeline_layers", None);
    assert!(app.expanded_timeline_layers.contains(&id0));
    assert!(!app.expanded_timeline_layers.contains(&id1));
    invoke(&mut app, "reveal_animated_timeline_layers", None);
    assert!(!app.expanded_timeline_layers.contains(&id0));

    // Shift all keyframes on id0 by +10F, then -1F
    app.selected_layer_id = Some(id0);
    invoke(&mut app, "shift_layer_keyframes_right_10f", None);
    invoke(&mut app, "shift_layer_keyframes_left_1f", None);
    if let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    {
        assert_eq!(kfs[0].frame, 19);
        assert_eq!(kfs[1].frame, 39);
    } else {
        panic!("opacity should remain animated");
    }
}

#[test]
fn whole_layer_keyframe_scale_reverse_clear_and_select_at_playhead_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, _id1) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 10;
        comp.layers[0].out_frame = 50;
        comp.layers[1].in_frame = 60;
        comp.layers[1].out_frame = 90;
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(30, 100.0, InterpolationType::Linear),
        ]);
        comp.layers[0].transform.rotation = Animatable::new_animated(vec![
            Keyframe::new(20, 0.0, InterpolationType::Linear),
            Keyframe::new(40, 180.0, InterpolationType::Linear),
        ]);
        (comp.layers[0].id.clone(), comp.layers[1].id.clone())
    };

    // Select layers at playhead (frame 25 -> only id0)
    app.current_frame = 25;
    invoke(&mut app, "select_layers_at_playhead", None);
    assert_eq!(
        app.align_selected_layer_ids,
        [id0.clone()].into_iter().collect()
    );

    // Scale layer keyframes 0.5x around global min (10):
    // opacity: [10, 30] -> [10, 20]; rotation: [20, 40] -> [15, 25]
    app.selected_layer_id = Some(id0);
    invoke(&mut app, "scale_layer_keyframes_half", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Animatable::Animated(ok) = &layer.transform.opacity else {
            panic!("opacity should be animated");
        };
        let Animatable::Animated(rk) = &layer.transform.rotation else {
            panic!("rotation should be animated");
        };
        assert_eq!((ok[0].frame, ok[1].frame), (10, 20));
        assert_eq!((rk[0].frame, rk[1].frame), (15, 25));
    }

    // Scale layer keyframes 2.0x -> back to [10, 30] and [20, 40]
    invoke(&mut app, "scale_layer_keyframes_double", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Animatable::Animated(ok) = &layer.transform.opacity else {
            panic!("opacity should be animated");
        };
        let Animatable::Animated(rk) = &layer.transform.rotation else {
            panic!("rotation should be animated");
        };
        assert_eq!((ok[0].frame, ok[1].frame), (10, 30));
        assert_eq!((rk[0].frame, rk[1].frame), (20, 40));
    }

    // Time-reverse all layer keyframes across global [10, 40]:
    // opacity [10(0), 30(100)] -> [20(100), 40(0)]
    invoke(&mut app, "reverse_layer_keyframes", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Animatable::Animated(ok) = &layer.transform.opacity else {
            panic!("opacity should be animated");
        };
        assert_eq!((ok[0].frame, ok[1].frame), (20, 40));
        assert!((ok[0].value - 100.0).abs() < 0.01);
        assert!((ok[1].value - 0.0).abs() < 0.01);
    }

    // Clear all layer keyframes at playhead (frame 25) -> becomes Constant
    app.current_frame = 25;
    invoke(&mut app, "clear_layer_keyframes", None);
    let layer = &app.project_model.active_composition().layers[0];
    assert!(matches!(layer.transform.opacity, Animatable::Constant(_)));
    assert!(matches!(layer.transform.rotation, Animatable::Constant(_)));
}

#[test]
fn reset_3d_clear_mattes_filter_selections_and_snap_keyframe_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::mask::Mask;
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::TrackMatteMode;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].is_3d = true;
        comp.layers[0].transform_3d.position = Animatable::new_constant([100.0, 200.0, 300.0]);
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(40, 100.0, InterpolationType::Linear),
        ]);
        comp.layers[1].masks.push(Mask::new_rect(
            "m1".to_owned(),
            "Mask 1".to_owned(),
            10.0,
            10.0,
            100.0,
            100.0,
        ));
        comp.layers[1].track_matte = TrackMatteMode::AlphaMatte;
        (
            comp.layers[0].id.clone(),
            comp.layers[1].id.clone(),
            comp.layers[2].id.clone(),
        )
    };
    app.selected_layer_id = Some(id2.clone());
    app.add_effect("blur");

    // Snap playhead from 32 -> nearest keyframe (40)
    app.selected_layer_id = Some(id0.clone());
    app.current_frame = 32;
    invoke(&mut app, "snap_playhead_to_nearest_keyframe", None);
    assert_eq!(app.current_frame, 40);

    // Reset 3D transform on id0
    invoke(&mut app, "reset_selected_layer_3d_transform", None);
    assert_eq!(
        app.project_model.active_composition().layers[0]
            .transform_3d
            .position
            .evaluate(0),
        [0.0, 0.0, 0.0]
    );

    // Clear all track mattes
    invoke(&mut app, "clear_all_track_mattes", None);
    assert_eq!(
        app.project_model.active_composition().layers[1].track_matte,
        TrackMatteMode::None
    );

    // Select 3D / Masked / Effected layers
    invoke(&mut app, "select_3d_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id0].into_iter().collect());

    invoke(&mut app, "select_masked_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id1].into_iter().collect());

    invoke(&mut app, "select_effected_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id2].into_iter().collect());
}

#[test]
fn fades_blend_reset_auto_orient_and_batch_hide_lock_work() {
    use kagari_vfx::core::auto_orient::AutoOrientMode;
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::BlendMode;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 10;
        comp.layers[0].out_frame = 60;
        comp.layers[0].blend_mode = BlendMode::Screen;
        comp.layers[1].blend_mode = BlendMode::Multiply;
        (comp.layers[0].id.clone(), comp.layers[1].id.clone())
    };

    // 15F fade-in & fade-out on id0 -> keyframes at 10(0), 25(100), 45(100), 60(0)
    app.selected_layer_id = Some(id0.clone());
    invoke(&mut app, "fade_in_selected_layer_opacity", None);
    invoke(&mut app, "fade_out_selected_layer_opacity", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Animatable::Animated(kfs) = &layer.transform.opacity else {
            panic!("opacity should be animated");
        };
        assert_eq!(
            kfs.iter()
                .map(|k| (k.frame, k.value as i32))
                .collect::<Vec<_>>(),
            vec![(10, 0), (25, 100), (45, 100), (60, 0)]
        );
    }

    // Toggle auto-orient along path
    invoke(&mut app, "toggle_auto_orient_along_path", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].auto_orient,
        AutoOrientMode::OrientAlongPath
    );

    // Reset blend mode, hide, and lock across both selected layers
    app.align_selected_layer_ids = [id0, id1].into_iter().collect();
    invoke(&mut app, "reset_selected_layer_blend_mode", None);
    invoke(&mut app, "hide_selected_layers", None);
    invoke(&mut app, "lock_selected_layers", None);
    let comp = app.project_model.active_composition();
    assert!(comp
        .layers
        .iter()
        .all(|l| l.blend_mode == BlendMode::Normal));
    assert!(comp.layers.iter().all(|l| !l.visible));
    assert!(comp.layers.iter().all(|l| l.locked));
}

#[test]
fn select_nudge_scale_and_deselect_selected_keyframes_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id0 = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(30, 100.0, InterpolationType::Linear),
        ]);
        comp.layers[0].transform.rotation = Animatable::new_animated(vec![
            Keyframe::new(20, 0.0, InterpolationType::Linear),
            Keyframe::new(50, 90.0, InterpolationType::Linear),
        ]);
        comp.layers[0].id.clone()
    };

    // Select all keyframes on layer -> 10, 20, 30, 50
    app.selected_layer_id = Some(id0.clone());
    invoke(&mut app, "select_all_layer_keyframes", None);
    assert_eq!(app.selected_keyframe_frames.len(), 4);

    // Narrow selection to only (id0, 30) and (id0, 50), then nudge +10F -> 40, 60 (10 and 20 stay put)
    app.selected_keyframe_frames = [(id0.clone(), 30), (id0.clone(), 50)].into_iter().collect();
    invoke(&mut app, "nudge_selected_keyframes_right_10f", None);
    invoke(&mut app, "nudge_selected_keyframes_left_1f", None);
    {
        let layer = &app.project_model.active_composition().layers[0];
        let Animatable::Animated(ok) = &layer.transform.opacity else {
            panic!("opacity should be animated");
        };
        let Animatable::Animated(rk) = &layer.transform.rotation else {
            panic!("rotation should be animated");
        };
        assert_eq!((ok[0].frame, ok[1].frame), (10, 39));
        assert_eq!((rk[0].frame, rk[1].frame), (20, 59));
    }

    // Scale selected keyframes (39, 59) by 0.5x around 39 -> (39, 49), then 2.0x -> (39, 59)
    invoke(&mut app, "scale_selected_keyframes_half", None);
    assert!(app.selected_keyframe_frames.contains(&(id0.clone(), 39)));
    assert!(app.selected_keyframe_frames.contains(&(id0, 49)));
    invoke(&mut app, "scale_selected_keyframes_double", None);

    // Deselect all keyframes
    invoke(&mut app, "deselect_all_keyframes", None);
    assert!(app.selected_keyframe_frames.is_empty());
}

#[test]
fn reverse_and_interpolate_selected_keyframes_and_anchor_scale_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id0 = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(20, 50.0, InterpolationType::Linear),
            Keyframe::new(40, 100.0, InterpolationType::Linear),
        ]);
        comp.layers[0].id.clone()
    };

    // Select only (20, 40), set interpolation -> Hold -> Bezier -> Linear (leaving 10 untouched)
    app.selected_keyframe_frames = [(id0.clone(), 20), (id0.clone(), 40)].into_iter().collect();
    invoke(&mut app, "set_selected_keyframes_hold", None);
    {
        let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
            .transform
            .opacity
        else {
            panic!("opacity should be animated");
        };
        assert_eq!(kfs[0].interpolation, InterpolationType::Linear);
        assert_eq!(kfs[1].interpolation, InterpolationType::Hold);
        assert_eq!(kfs[2].interpolation, InterpolationType::Hold);
    }

    invoke(&mut app, "set_selected_keyframes_bezier", None);
    {
        let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
            .transform
            .opacity
        else {
            panic!("opacity should be animated");
        };
        assert!(matches!(
            kfs[1].interpolation,
            InterpolationType::Bezier { .. }
        ));
        assert!(matches!(
            kfs[2].interpolation,
            InterpolationType::Bezier { .. }
        ));
    }

    invoke(&mut app, "set_selected_keyframes_linear", None);
    // Reverse selected (20, 40) -> 20 gets 100.0 and 40 gets 50.0
    invoke(&mut app, "reverse_selected_keyframes", None);
    {
        let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
            .transform
            .opacity
        else {
            panic!("opacity should be animated");
        };
        assert!((kfs[1].value - 100.0).abs() < 0.01);
        assert!((kfs[2].value - 50.0).abs() < 0.01);
    }

    // Anchor-based scale (Alt+Drag around frame 20 with factor 2.0 -> 40 becomes 60)
    assert!(app.scale_selected_keyframes_around(20, 2.0));
    let Animatable::Animated(kfs) = &app.project_model.active_composition().layers[0]
        .transform
        .opacity
    else {
        panic!("opacity should be animated");
    };
    assert_eq!((kfs[0].frame, kfs[1].frame, kfs[2].frame), (10, 20, 60));
}
