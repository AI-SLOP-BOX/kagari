use super::*;

#[test]
fn duplicate_active_composition_creates_independent_copy_and_activates() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let orig_count = app.project_model.compositions.len();
    let orig_id = app.project_model.active_composition().id.clone();
    let orig_name = app.project_model.active_composition().name.clone();
    let orig_layers = app.project_model.active_composition().layers.len();

    invoke(&mut app, "duplicate_active_composition", None);

    assert_eq!(app.project_model.compositions.len(), orig_count + 1);
    let active = app.project_model.active_composition();
    assert_ne!(active.id, orig_id);
    assert_eq!(active.name, format!("{orig_name} copy"));
    assert_eq!(active.layers.len(), orig_layers);
}

#[test]
fn lift_and_extract_work_area_split_and_ripple_layers_keyframes_and_markers() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::TimelineMarker;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers.clear();
        let mut main = kagari_vfx::core::timeline::Layer::new(
            "l_main".to_owned(),
            "Main".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            120,
        );
        main.in_frame = 0;
        main.out_frame = 100;
        main.transform.opacity =
            Animatable::new_animated(vec![Keyframe::new(60, 1.0, InterpolationType::Linear)]);
        let mut locked = kagari_vfx::core::timeline::Layer::new(
            "l_locked".to_owned(),
            "Locked".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            120,
        );
        locked.in_frame = 0;
        locked.out_frame = 100;
        locked.locked = true;
        comp.layers.push(main);
        comp.layers.push(locked);
        comp.markers.push(TimelineMarker {
            frame: 70,
            label: "Beat".to_owned(),
            color: [1.0, 0.38, 0.08],
        });
    }

    // Lift [20, 40): l_main splits into [0, 20) and [40, 100); l_locked stays intact.
    app.playback_range = Some((20, 40));
    invoke(&mut app, "lift_work_area", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers.len(), 3);
        assert_eq!((comp.layers[0].in_frame, comp.layers[0].out_frame), (0, 20));
        assert_eq!(
            (comp.layers[1].in_frame, comp.layers[1].out_frame),
            (40, 100)
        );
        assert_eq!(
            (comp.layers[2].in_frame, comp.layers[2].out_frame),
            (0, 100)
        );
        assert_eq!(comp.duration_frames, 120);
    }

    // Extract [20, 40): [40, 100) ripples left to [20, 80), keyframe 60 -> 40, marker 70 -> 50, duration 120 -> 100.
    app.playback_range = Some((20, 40));
    invoke(&mut app, "extract_work_area", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(
            (comp.layers[1].in_frame, comp.layers[1].out_frame),
            (20, 80)
        );
        assert_eq!(
            comp.layers[1].transform.opacity.keyframes().unwrap()[0].frame,
            40
        );
        assert_eq!(comp.markers[0].frame, 50);
        assert_eq!(comp.duration_frames, 100);
    }
}

#[test]
fn sequence_layers_with_crossfade_overlaps_and_generates_opacity_ramps() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers.clear();
        let mut a = kagari_vfx::core::timeline::Layer::new(
            "la".to_owned(),
            "Shot A".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            60,
        );
        a.in_frame = 0;
        a.out_frame = 60;
        let mut b = kagari_vfx::core::timeline::Layer::new(
            "lb".to_owned(),
            "Shot B".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            60,
        );
        b.in_frame = 0;
        b.out_frame = 60;
        comp.layers.push(a);
        comp.layers.push(b);
    }

    invoke(&mut app, "sequence_layers_crossfade_15f", None);
    let comp = app.project_model.active_composition();
    assert_eq!((comp.layers[0].in_frame, comp.layers[0].out_frame), (0, 60));
    assert_eq!(
        (comp.layers[1].in_frame, comp.layers[1].out_frame),
        (45, 105)
    );

    let kfs_a = comp.layers[0].transform.opacity.keyframes().unwrap();
    assert_eq!((kfs_a[0].frame, kfs_a[0].value), (45, 100.0));
    assert_eq!((kfs_a[1].frame, kfs_a[1].value), (60, 0.0));

    let kfs_b = comp.layers[1].transform.opacity.keyframes().unwrap();
    assert_eq!((kfs_b[0].frame, kfs_b[0].value), (45, 0.0));
    assert_eq!((kfs_b[1].frame, kfs_b[1].value), (60, 100.0));
}

#[test]
fn keyframe_velocity_influence_and_motion_presets_work() {
    use kagari_vfx::core::keyframe::InterpolationType;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    app.current_frame = 10;

    // 1. Overshoot Pop bakes 4 keyframes starting at frame 10
    invoke(&mut app, "apply_overshoot_pop_scale", None);
    {
        let layer_id = app.selected_layer_id.clone().unwrap();
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.scale.keyframes().unwrap();
        assert_eq!(kfs.len(), 4);
        assert_eq!(kfs[0].frame, 10);
        assert_eq!(kfs[0].value, [0.0, 0.0]);
        assert!(kfs[1].value[0] > kfs[3].value[0]); // overshoot peak > target
        assert_eq!(kfs[3].frame, 30);
    }

    // 2. Keyframe Velocity (85%) updates BezierControlPoint influence and custom_bezier
    app.selected_keyframe_frames.clear();
    invoke(&mut app, "keyframe_influence_85", None);
    {
        let layer_id = app.selected_layer_id.clone().unwrap();
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.scale.keyframes().unwrap();
        match kfs[0].interpolation {
            InterpolationType::Bezier {
                outgoing,
                incoming,
                custom_bezier,
            } => {
                assert!((outgoing.influence - 0.85).abs() < 1e-4);
                assert!((incoming.influence - 0.85).abs() < 1e-4);
                assert!(custom_bezier.is_some());
            }
            other => panic!("expected Bezier interpolation, got {other:?}"),
        }
    }

    // 3. Slide-Up Snap In bakes 16F Position + Opacity keyframes
    invoke(&mut app, "apply_slide_up_snap_in", None);
    {
        let layer_id = app.selected_layer_id.clone().unwrap();
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let pos_kfs = layer.transform.position.keyframes().unwrap();
        let op_kfs = layer.transform.opacity.keyframes().unwrap();
        assert_eq!((pos_kfs[0].frame, pos_kfs[1].frame), (10, 26));
        assert!((pos_kfs[0].value[1] - (pos_kfs[1].value[1] + 80.0)).abs() < 1e-3);
        assert_eq!((op_kfs[0].frame, op_kfs[0].value), (10, 0.0));
        assert_eq!(op_kfs[1].frame, 26);
    }
}

#[test]
fn rove_position_2d_and_gravity_bounce_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.selected_layer_id.clone().unwrap();

    // Segment 1: (0,0) -> (300,0) [len 300], Segment 2: (300,0) -> (300,100) [len 100]
    // Total = 400 over frames 0..=80 -> middle keyframe should land at frame 60.
    {
        let comp = app.project_model.active_composition_mut();
        let layer = comp.layers.iter_mut().find(|l| l.id == layer_id).unwrap();
        layer.transform.position = Animatable::new_animated(vec![
            Keyframe::new(0, [0.0, 0.0], InterpolationType::Linear),
            Keyframe::new(10, [300.0, 0.0], InterpolationType::Linear),
            Keyframe::new(80, [300.0, 100.0], InterpolationType::Linear),
        ]);
    }
    invoke(&mut app, "rove_position_2d_across_time", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.position.keyframes().unwrap();
        assert_eq!((kfs[0].frame, kfs[1].frame, kfs[2].frame), (0, 60, 80));
    }

    // Gravity bounce generates 6 keyframes from playhead 5 to 35
    app.current_frame = 5;
    invoke(&mut app, "apply_gravity_bounce_landing", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.position.keyframes().unwrap();
        assert_eq!(kfs.len(), 6);
        assert_eq!(kfs[0].frame, 5);
        assert_eq!(kfs[5].frame, 35);
        assert!(kfs[0].value[1] < kfs[1].value[1]); // starts higher (-Y) than ground
    }
}

#[test]
fn align_layers_in_comp_and_exponential_scale_2d_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
    }
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.selected_layer_id.clone().unwrap();

    invoke(&mut app, "align_comp_left", None);
    invoke(&mut app, "align_comp_bottom", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        assert_eq!(
            layer.transform.position.evaluate(app.current_frame),
            [0.0, 1080.0]
        );
    }

    // Exponential Scale from 10% to 1000% over 0..=20 -> midpoint frame 10 must be geometric mean = 100%
    {
        let comp = app.project_model.active_composition_mut();
        let layer = comp.layers.iter_mut().find(|l| l.id == layer_id).unwrap();
        layer.transform.scale = Animatable::new_animated(vec![
            Keyframe::new(0, [10.0, 10.0], InterpolationType::Linear),
            Keyframe::new(20, [1000.0, 1000.0], InterpolationType::Linear),
        ]);
    }
    invoke(&mut app, "bake_exponential_scale_2d", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let mid = layer.transform.scale.evaluate(10);
        assert!((mid[0] - 100.0).abs() < 1e-2);
        assert!((mid[1] - 100.0).abs() < 1e-2);
    }
}

#[test]
fn time_reverse_stepped_hold_and_work_area_to_new_comp_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.selected_layer_id.clone().unwrap();

    // 1. Time-reverse keyframes: (10, 0.0) -> (30, 100.0) becomes (10, 100.0) -> (30, 0.0)
    {
        let comp = app.project_model.active_composition_mut();
        let layer = comp.layers.iter_mut().find(|l| l.id == layer_id).unwrap();
        layer.in_frame = 0;
        layer.out_frame = 80;
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(30, 100.0, InterpolationType::Linear),
        ]);
    }
    invoke(&mut app, "time_reverse_transform_keyframes", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.opacity.keyframes().unwrap();
        assert_eq!((kfs[0].frame, kfs[0].value), (10, 100.0));
        assert_eq!((kfs[1].frame, kfs[1].value), (30, 0.0));
    }

    // 2. Stepped Hold 3F: 10..=30 becomes Hold keyframes spaced by 3F
    invoke(&mut app, "bake_stepped_hold_3f", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.opacity.keyframes().unwrap();
        assert!(kfs
            .iter()
            .all(|k| k.interpolation == InterpolationType::Hold));
        assert_eq!(kfs[1].frame - kfs[0].frame, 3);
    }

    // 3. Work Area [20, 60) to new comp: new comp duration 40, layer clamped to [0, 40], keyframe 22 -> 2
    app.playback_range = Some((20, 60));
    let orig_count = app.project_model.compositions.len();
    invoke(&mut app, "extract_work_area_to_new_comp", None);
    assert_eq!(app.project_model.compositions.len(), orig_count + 1);
    let new_comp = app.project_model.active_composition();
    assert_eq!(new_comp.duration_frames, 40);
    assert_eq!(
        (new_comp.layers[0].in_frame, new_comp.layers[0].out_frame),
        (0, 40)
    );
}

#[test]
fn duplicate_layer_hierarchy_and_stagger_fade_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers.clear();
        let parent = kagari_vfx::core::timeline::Layer::new(
            "p_root".to_owned(),
            "Rig Root".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            80,
        );
        let mut child = kagari_vfx::core::timeline::Layer::new(
            "c_arm".to_owned(),
            "Arm".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            80,
        );
        child.parent_id = Some("p_root".to_owned());
        comp.layers.push(parent);
        comp.layers.push(child);
    }
    app.selected_layer_id = Some("p_root".to_owned());

    // Duplicate hierarchy -> 4 layers total, cloned child points to cloned parent (not p_root)
    invoke(&mut app, "duplicate_layer_hierarchy", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers.len(), 4);
        let new_root_id = app.selected_layer_id.clone().unwrap();
        assert_ne!(new_root_id, "p_root");
        let cloned_child = comp
            .layers
            .iter()
            .find(|l| l.name == "Arm Copy")
            .expect("cloned child");
        assert_eq!(
            cloned_child.parent_id.as_deref(),
            Some(new_root_id.as_str())
        );
    }

    // Stagger + Fade In 5F / 12F
    app.current_frame = 10;
    invoke(&mut app, "stagger_layers_fade_5f", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers[0].in_frame, 10);
        assert_eq!(comp.layers[1].in_frame, 15);
        assert_eq!(comp.layers[2].in_frame, 20);
        assert_eq!(comp.layers[3].in_frame, 25);
        let kfs = comp.layers[1].transform.opacity.keyframes().unwrap();
        assert_eq!((kfs[0].frame, kfs[0].value), (15, 0.0));
        assert_eq!((kfs[1].frame, kfs[1].value), (27, 100.0));
    }
}

#[test]
fn shift_keyframes_to_playhead_impact_shake_and_marker_snap_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::TimelineMarker;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.selected_layer_id.clone().unwrap();

    {
        let comp = app.project_model.active_composition_mut();
        comp.markers.push(TimelineMarker {
            frame: 48,
            label: "Drop".to_owned(),
            color: [1.0, 0.5, 0.0],
        });
        let layer = comp.layers.iter_mut().find(|l| l.id == layer_id).unwrap();
        layer.in_frame = 35;
        layer.out_frame = 95;
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(40, 0.0, InterpolationType::Linear),
            Keyframe::new(50, 100.0, InterpolationType::Linear),
        ]);
    }

    // 1. Snap layer in_frame (35) to nearest marker (48) -> +13F shift
    invoke(&mut app, "snap_selected_layer_to_nearest_marker", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        assert_eq!((layer.in_frame, layer.out_frame), (48, 108));
        let kfs = layer.transform.opacity.keyframes().unwrap();
        assert_eq!((kfs[0].frame, kfs[1].frame), (53, 63));
    }

    // 2. Shift keyframes to playhead (10) -> earliest (53) moves to 10, 63 -> 20
    app.current_frame = 10;
    invoke(&mut app, "shift_layer_keyframes_to_playhead", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.opacity.keyframes().unwrap();
        assert_eq!((kfs[0].frame, kfs[1].frame), (10, 20));
    }

    // 3. Impact camera shake bakes 7 keyframes across 10..=22 and returns to base at 22
    invoke(&mut app, "apply_impact_camera_shake", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.position.keyframes().unwrap();
        assert_eq!(kfs.len(), 7);
        assert_eq!(kfs[0].frame, 10);
        assert_eq!(kfs[6].frame, 22);
        assert_eq!(kfs[0].value, kfs[6].value);
    }
}

#[test]
fn continuous_spin_floating_bob_and_bpm_markers_work() {
    use kagari_vfx::core::timeline::Expression;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.fps = 60;
        comp.duration_frames = 120;
    }
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.selected_layer_id.clone().unwrap();
    app.current_frame = 0;

    // 1. Continuous Spin -> 0..=60 frames, 0 -> 360 deg + LoopOut expression
    invoke(&mut app, "apply_continuous_spin_rotation", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.rotation.keyframes().unwrap();
        assert_eq!((kfs[0].frame, kfs[1].frame), (0, 60));
        assert!((kfs[1].value - kfs[0].value - 360.0).abs() < 1e-3);
        assert_eq!(
            layer.transform.rotation_expression,
            Some(Expression::LoopOut)
        );
    }

    // 2. Floating Bob Hover -> 3 keyframes over 0..=60 + LoopOut expression
    invoke(&mut app, "apply_floating_bob_hover", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == layer_id).unwrap();
        let kfs = layer.transform.position.keyframes().unwrap();
        assert_eq!(kfs.len(), 3);
        assert_eq!((kfs[0].frame, kfs[1].frame, kfs[2].frame), (0, 30, 60));
        assert!((kfs[1].value[1] - (kfs[0].value[1] - 14.0)).abs() < 1e-3);
        assert_eq!(
            layer.transform.position_expression,
            Some(Expression::LoopOut)
        );
    }

    // 3. Generate Beat Markers at 120 BPM (60fps -> 30F per beat across 120F -> 0, 30, 60, 90)
    invoke(&mut app, "generate_bpm_markers_120", None);
    {
        let comp = app.project_model.active_composition();
        let frames: Vec<u32> = comp.markers.iter().map(|m| m.frame).collect();
        assert_eq!(frames, vec![0, 30, 60, 90]);
    }
}

#[test]
fn camera_rig_beat_marker_sequence_and_kinetic_pop_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.fps = 60;
        comp.duration_frames = 120;
    }

    // 1. 3D Camera + Null Rig creates Camera parented to 3D Null
    invoke(&mut app, "create_3d_camera_rig", None);
    {
        let comp = app.project_model.active_composition();
        let null_id = app.selected_layer_id.clone().unwrap();
        let null_layer = comp.layers.iter().find(|l| l.id == null_id).unwrap();
        assert!(null_layer.is_3d);
        let cam_layer = comp
            .layers
            .iter()
            .find(|l| l.parent_id.as_deref() == Some(null_id.as_str()))
            .expect("camera parented to null");
        assert!(cam_layer.is_3d);
    }

    // 2. Kinetic Pop In bakes Scale (3), Position (2), Opacity (2)
    app.current_frame = 10;
    invoke(&mut app, "apply_kinetic_pop_in", None);
    {
        let comp = app.project_model.active_composition();
        let id = app.selected_layer_id.clone().unwrap();
        let layer = comp.layers.iter().find(|l| l.id == id).unwrap();
        assert_eq!(layer.transform.scale.keyframes().unwrap().len(), 3);
        assert_eq!(layer.transform.position.keyframes().unwrap().len(), 2);
        assert_eq!(layer.transform.opacity.keyframes().unwrap().len(), 2);
    }

    // 3. Generate Beat Markers (120 BPM -> 0, 30, 60, 90) & sequence layers onto them
    invoke(&mut app, "generate_bpm_markers_120", None);
    invoke(&mut app, "sequence_layers_to_comp_markers", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!((comp.layers[0].in_frame, comp.layers[0].out_frame), (0, 30));
        assert_eq!(
            (comp.layers[1].in_frame, comp.layers[1].out_frame),
            (30, 60)
        );
    }
}

#[test]
fn glitch_flicker_fit_work_area_and_layer_step_move_work() {
    use kagari_vfx::core::keyframe::InterpolationType;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers.clear();
        let mut a = kagari_vfx::core::timeline::Layer::new(
            "la".to_owned(),
            "Layer A".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            120,
        );
        a.in_frame = 15;
        a.out_frame = 55;
        let mut b = kagari_vfx::core::timeline::Layer::new(
            "lb".to_owned(),
            "Layer B".to_owned(),
            kagari_vfx::core::timeline::LayerType::Null,
            120,
        );
        b.in_frame = 40;
        b.out_frame = 95;
        comp.layers.push(a);
        comp.layers.push(b);
    }

    // 1. Fit work area to all layers -> (15, 95)
    invoke(&mut app, "fit_work_area_to_all_layers", None);
    assert_eq!(app.playback_range, Some((15, 95)));

    // 2. Move Layer B forward (index 1 -> 0) and back (0 -> 1)
    app.selected_layer_id = Some("lb".to_owned());
    invoke(&mut app, "move_selected_layer_forward", None);
    assert_eq!(app.project_model.active_composition().layers[0].id, "lb");
    invoke(&mut app, "move_selected_layer_backward", None);
    assert_eq!(app.project_model.active_composition().layers[1].id, "lb");

    // 3. Glitch flicker in bakes 6 stepped Hold opacity keys and 4 Position jitter keys
    app.current_frame = 5;
    invoke(&mut app, "apply_glitch_flicker_in", None);
    let comp = app.project_model.active_composition();
    let lb = comp.layers.iter().find(|l| l.id == "lb").unwrap();
    let op_kfs = lb.transform.opacity.keyframes().unwrap();
    assert_eq!(op_kfs.len(), 6);
    assert!(op_kfs
        .iter()
        .all(|k| k.interpolation == InterpolationType::Hold));
    assert_eq!(lb.transform.position.keyframes().unwrap().len(), 4);
}

#[test]
fn unprecompose_auto_fade_in_out_and_loop_to_comp_work() {
    use kagari_vfx::core::timeline::Expression;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    invoke(&mut app, "add_shape_layer", None);
    let orig_id = app.selected_layer_id.clone().unwrap();
    {
        let comp = app.project_model.active_composition_mut();
        let l = comp.layers.iter_mut().find(|l| l.id == orig_id).unwrap();
        l.in_frame = 0;
        l.out_frame = 50;
    }

    // 1. Precompose, shift PreComp in_frame to 20, then Un-Precompose -> inner layer extracted at 20..70
    invoke(&mut app, "precompose_selected_layers", None);
    let pre_id = app.selected_layer_id.clone().unwrap();
    {
        let comp = app.project_model.active_composition_mut();
        let pre = comp.layers.iter_mut().find(|l| l.id == pre_id).unwrap();
        pre.in_frame = 20;
        pre.out_frame = 70;
    }
    invoke(&mut app, "unprecompose_selected_layer", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers.len(), 1);
        assert!(comp.sub_compositions.is_empty());
        assert_eq!(
            (comp.layers[0].in_frame, comp.layers[0].out_frame),
            (20, 70)
        );
    }

    // 2. Auto Fade In & Out (15F) across 20..70 -> keyframes at 20, 35, 55, 70
    invoke(&mut app, "apply_auto_fade_in_out_15f", None);
    {
        let comp = app.project_model.active_composition();
        let kfs = comp.layers[0].transform.opacity.keyframes().unwrap();
        let pairs: Vec<(u32, f32)> = kfs.iter().map(|k| (k.frame, k.value)).collect();
        assert_eq!(pairs, vec![(20, 0.0), (35, 100.0), (55, 100.0), (70, 0.0)]);
    }

    // 3. Loop to Comp extends out_frame to 100 and attaches LoopOut to animated opacity
    invoke(&mut app, "loop_selected_layer_to_comp", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers[0].out_frame, 100);
        assert_eq!(
            comp.layers[0].transform.opacity_expression,
            Some(Expression::LoopOut)
        );
    }
}

#[test]
fn cinematic_vignette_mask_wipe_reveal_and_slow_push_in_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
        comp.fps = 60;
        comp.duration_frames = 120;
    }

    // 1. Create Cinematic Vignette Adjustment Layer with vignette effect attached
    invoke(&mut app, "create_cinematic_vignette_adjustment", None);
    {
        let comp = app.project_model.active_composition();
        let top = &comp.layers[0];
        assert!(top.is_adjustment_layer);
        assert_eq!(top.name, "Cinematic Vignette");
        assert!(!top.effects.is_empty());
    }

    // 2. Add Shape Layer and apply Mask Wipe Reveal (20F) + Slow Push-In Scale
    invoke(&mut app, "add_shape_layer", None);
    app.current_frame = 10;
    invoke(&mut app, "apply_mask_wipe_reveal_20f", None);
    invoke(&mut app, "apply_slow_push_in_scale", None);
    {
        let comp = app.project_model.active_composition();
        let id = app.selected_layer_id.clone().unwrap();
        let layer = comp.layers.iter().find(|l| l.id == id).unwrap();
        assert_eq!(layer.masks.len(), 1);
        let mask_exp = layer.masks[0].expansion.keyframes().unwrap();
        assert_eq!((mask_exp[0].frame, mask_exp[1].frame), (10, 30));
        assert!(mask_exp[0].value < 0.0);
        assert_eq!(mask_exp[1].value, 0.0);

        let scale_kfs = layer.transform.scale.keyframes().unwrap();
        assert_eq!((scale_kfs[0].frame, scale_kfs[1].frame), (10, 70));
        assert!((scale_kfs[1].value[0] - scale_kfs[0].value[0] * 1.08).abs() < 1e-2);
    }
}

#[test]
fn live_work_area_label_canvas_tracks_drag_without_leaf_binding() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::PointerButton;
    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    let fps = app.project_model.active_composition().fps;
    app.playback_range = None;
    let whole = app.live_work_area_label();
    assert_eq!(whole, crate::ame_studio_rust_i18n::tr("全体"));
    let fp_whole = app.canvas_state_fingerprint("kagari.live_work_area_label");
    app.playback_range = Some((10, 40));
    let ranged = app.live_work_area_label();
    assert_ne!(ranged, whole);
    assert!(ranged.contains(&format_timecode(10, fps)));
    assert!(ranged.contains(&format_timecode(40, fps)));
    assert_ne!(app.canvas_state_fingerprint("kagari.live_work_area_label"), fp_whole);

    let duration = app.project_model.active_composition().duration_frames.max(120);
    app.project_model.active_composition_mut().duration_frames = duration;
    app.timeline_width = 400.0;
    app.timeline_start_frame = 0.0;
    app.timeline_zoom = 1.0;
    app.playback_range = Some((0, 20));
    let before_drag = app.live_work_area_label();
    let ev = |phase, x, y| CanvasPointerEvent {
        phase, kind: CanvasPointerKind::Mouse, pointer_id: None, click_count: 1, x, y,
        button: Some(PointerButton::Primary), pressure: None, tilt: None,
        coalesced_samples: Vec::new(), modifiers: ame_ui::KeyModifiers::default(),
        space_pressed: false, delta_x: 0.0, delta_y: 0.0, locked: false,
    };
    assert!(app.on_canvas_pointer_event("kagari.timeline", ev(CanvasPointerPhase::Down, 4.0, 6.0)));
    assert!(app.on_canvas_pointer_event("kagari.timeline", ev(CanvasPointerPhase::Moved, 200.0, 6.0)));
    let during_drag = app.live_work_area_label();
    assert_ne!(during_drag, before_drag, "live label must follow work-area drag");
    let (start, end) = app.playback_range.unwrap();
    assert!(during_drag.contains(&format_timecode(start, fps)));
    assert!(during_drag.contains(&format_timecode(end, fps)));
    assert!(app.on_canvas_pointer_event("kagari.timeline", ev(CanvasPointerPhase::Up, 200.0, 6.0)));
    assert_eq!(app.live_work_area_label(), during_drag);

    let bindings = include_str!("../../../ui/ame/state/bindings.ame");
    assert!(!bindings.contains("bind work_area_label"), "stale bound label must be removed");
    let timeline = include_str!("../../../ui/ame/components/timeline.ame");
    assert!(timeline.contains("Canvas(\"kagari.live_work_area_label\")"));
    assert!(!timeline.contains("{work_area_label}"));
}
