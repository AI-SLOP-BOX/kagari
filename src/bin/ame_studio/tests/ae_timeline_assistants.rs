use super::*;

#[test]
fn trim_comp_to_work_area_trims_duration_layers_keyframes_and_markers() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::TimelineMarker;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 20;
        comp.layers[0].out_frame = 80;
        comp.layers[0].transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(20, 0.0, InterpolationType::Linear),
            Keyframe::new(60, 100.0, InterpolationType::Linear),
        ]);
        comp.markers.push(TimelineMarker {
            frame: 10,
            label: "before".to_owned(),
            color: [1.0, 1.0, 1.0],
        });
        comp.markers.push(TimelineMarker {
            frame: 40,
            label: "inside".to_owned(),
            color: [1.0, 1.0, 1.0],
        });
    }
    app.current_frame = 20;
    invoke(&mut app, "set_playback_range_start", None);
    app.current_frame = 69;
    invoke(&mut app, "set_playback_range_end", None);
    assert_eq!(app.playback_range, Some((20, 69)));

    app.current_frame = 35;
    invoke(&mut app, "trim_comp_to_work_area", None);

    let comp = app.project_model.active_composition();
    assert_eq!(comp.duration_frames, 50);
    assert_eq!((comp.layers[0].in_frame, comp.layers[0].out_frame), (0, 50));
    let kfs = comp.layers[0].transform.opacity.keyframes().unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame), (0, 40));
    assert_eq!(comp.markers.len(), 1);
    assert_eq!(comp.markers[0].frame, 20);
    assert_eq!(comp.markers[0].label, "inside");
    assert_eq!(app.current_frame, 15);
    assert_eq!(app.playback_range, None);
}

#[test]
fn exponential_scale_generates_geometric_midpoint_keyframes() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::ScaleX;
    app.project_model.active_composition_mut().layers[0]
        .transform
        .scale = Animatable::new_animated(vec![
        Keyframe::new(0, [10.0, 10.0], InterpolationType::Linear),
        Keyframe::new(24, [1000.0, 1000.0], InterpolationType::Linear),
    ]);

    invoke(&mut app, "graph_exponential_scale", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .scale
        .keyframes()
        .unwrap();
    assert!(kfs.len() >= 10);
    let mid = kfs
        .iter()
        .find(|k| k.frame == 12)
        .expect("midpoint frame 12");
    // Geometric mean of 10 and 1000 is 100 (whereas linear midpoint would be 505).
    assert!(
        (mid.value[0] - 100.0).abs() < 1e-2,
        "mid scale={}",
        mid.value[0]
    );
}

#[test]
fn center_anchor_point_preserves_screen_position_under_rotation() {
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);

    {
        let comp = app.project_model.active_composition_mut();
        let layer = &mut comp.layers[0];
        layer.transform.anchor_point = Animatable::Constant([40.0, 20.0]);
        layer.transform.position = Animatable::Constant([200.0, 150.0]);
        layer.transform.rotation = Animatable::Constant(90.0);
        layer.transform.scale = Animatable::Constant([200.0, 200.0]);
    }
    let before_gizmo = compute_layer_screen_gizmo(
        app.project_model.active_composition(),
        &app.project_model.active_composition().layers[0],
        0,
        (0.0, 0.0, 1.0, 1.0),
    );

    invoke(&mut app, "center_anchor_point", None);

    let layer = &app.project_model.active_composition().layers[0];
    assert_eq!(layer.transform.anchor_point.evaluate(0), [0.0, 0.0]);
    let after_gizmo = compute_layer_screen_gizmo(
        app.project_model.active_composition(),
        layer,
        0,
        (0.0, 0.0, 1.0, 1.0),
    );
    for (a, b) in before_gizmo.corners.iter().zip(after_gizmo.corners.iter()) {
        assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3);
    }
}

#[test]
fn fit_to_comp_scales_and_centers_layer_to_composition() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
    }
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);

    invoke(&mut app, "fit_to_comp", None);

    let comp = app.project_model.active_composition();
    let layer = &comp.layers[0];
    let ((lw, lh), _) = layer_gizmo_dimensions(comp, layer, 0);
    let pos = layer.transform.position.evaluate(0);
    let scale = layer.transform.scale.evaluate(0);
    assert!((pos[0] - 960.0).abs() < 1e-3);
    assert!((pos[1] - 540.0).abs() < 1e-3);
    assert!((scale[0] - (1920.0 / lw * 100.0) as f32).abs() < 1e-2);
    assert!((scale[1] - (1080.0 / lh * 100.0) as f32).abs() < 1e-2);
}

#[test]
fn shortcuts_i_and_o_jump_playhead_to_selected_layer_in_and_out() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 24;
        layer.out_frame = 88;
    }

    assert!(app.on_shortcut("o", ame_ui::event::KeyModifiers::default()));
    assert_eq!(app.current_frame, 88);
    assert!(app.on_shortcut("i", ame_ui::event::KeyModifiers::default()));
    assert_eq!(app.current_frame, 24);
}

#[test]
fn fit_to_comp_width_and_height_preserve_aspect_ratio() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
    }
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);

    invoke(&mut app, "fit_to_comp_width", None);
    let comp = app.project_model.active_composition();
    let ((lw, lh), _) = layer_gizmo_dimensions(comp, &comp.layers[0], 0);
    let scale_w = comp.layers[0].transform.scale.evaluate(0);
    assert!((scale_w[0] - scale_w[1]).abs() < 1e-3);
    assert!((scale_w[0] - (1920.0 / lw * 100.0) as f32).abs() < 1e-2);

    invoke(&mut app, "fit_to_comp_height", None);
    let scale_h = app.project_model.active_composition().layers[0]
        .transform
        .scale
        .evaluate(0);
    assert!((scale_h[0] - scale_h[1]).abs() < 1e-3);
    assert!((scale_h[1] - (1080.0 / lh * 100.0) as f32).abs() < 1e-2);
}

#[test]
fn slide_layer_in_and_out_to_playhead_keeps_duration_and_shifts_keyframes() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 200;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 10;
        layer.out_frame = 40;
        layer.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(10, 0.0, InterpolationType::Linear),
            Keyframe::new(40, 100.0, InterpolationType::Linear),
        ]);
    }

    app.current_frame = 50;
    invoke(&mut app, "slide_layer_in_to_playhead", None);
    let comp = app.project_model.active_composition();
    assert_eq!(
        (comp.layers[0].in_frame, comp.layers[0].out_frame),
        (50, 80)
    );
    let kfs = comp.layers[0].transform.opacity.keyframes().unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame), (50, 80));

    app.current_frame = 120;
    invoke(&mut app, "slide_layer_out_to_playhead", None);
    let comp = app.project_model.active_composition();
    assert_eq!(
        (comp.layers[0].in_frame, comp.layers[0].out_frame),
        (90, 120)
    );
    let kfs = comp.layers[0].transform.opacity.keyframes().unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame), (90, 120));
}

#[test]
fn unlock_all_layers_unlocks_every_locked_layer() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    for layer in &mut app.project_model.active_composition_mut().layers {
        layer.locked = true;
    }

    invoke(&mut app, "unlock_all_layers", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| !l.locked));
}

#[test]
fn reset_layer_transform_restores_comp_center_and_defaults() {
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    {
        let comp = app.project_model.active_composition_mut();
        comp.width = 1920;
        comp.height = 1080;
    }
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.transform.position = Animatable::Constant([123.0, 456.0]);
        layer.transform.scale = Animatable::Constant([250.0, 50.0]);
        layer.transform.rotation = Animatable::Constant(42.0);
        layer.transform.opacity = Animatable::Constant(35.0);
    }

    invoke(&mut app, "reset_layer_transform", None);
    let layer = &app.project_model.active_composition().layers[0];
    assert_eq!(layer.transform.position.evaluate(0), [960.0, 540.0]);
    assert_eq!(layer.transform.scale.evaluate(0), [100.0, 100.0]);
    assert_eq!(layer.transform.rotation.evaluate(0), 0.0);
    assert_eq!(layer.transform.opacity.evaluate(0), 100.0);
}

#[test]
fn work_area_to_selected_layer_and_reset_work_area_roundtrip() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 150;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 25;
        layer.out_frame = 75;
    }

    invoke(&mut app, "work_area_to_selected_layer", None);
    assert_eq!(app.playback_range, Some((25, 74)));

    invoke(&mut app, "reset_work_area", None);
    assert_eq!(app.playback_range, None);
}

#[test]
fn graph_clear_keyframes_removes_animation_and_keeps_current_value() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::Opacity;
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(20, 100.0, InterpolationType::Linear),
    ]);

    app.current_frame = 10;
    invoke(&mut app, "graph_clear_keyframes", None);
    let op = &app.project_model.active_composition().layers[0]
        .transform
        .opacity;
    assert!(op.keyframes().is_none());
    assert!((op.evaluate(0) - 50.0).abs() < 1e-3);
}

#[test]
fn exclusive_solo_unsolo_all_and_show_all_layers_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let id0 = app.project_model.active_composition().layers[0].id.clone();
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].visible = false;
        comp.layers[1].visible = false;
        comp.layers[1].solo = true;
    }
    app.selected_layer_id = Some(id0);

    invoke(&mut app, "solo_selected_layer_exclusive", None);
    let comp = app.project_model.active_composition();
    assert!(comp.layers[0].solo && !comp.layers[1].solo);

    // Calling again when exclusively soloed clears all solos.
    invoke(&mut app, "solo_selected_layer_exclusive", None);
    let comp = app.project_model.active_composition();
    assert!(!comp.layers[0].solo && !comp.layers[1].solo);

    app.project_model.active_composition_mut().layers[1].solo = true;
    invoke(&mut app, "unsolo_all_layers", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| !l.solo));

    invoke(&mut app, "show_all_layers", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| l.visible));
}

#[test]
fn reverse_layer_order_flips_selected_or_all_layers() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let ids: Vec<String> = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .map(|l| l.id.clone())
        .collect();

    // Reverse only indices 0 and 2 while keeping index 1 in place.
    app.align_selected_layer_ids = [ids[0].clone(), ids[2].clone()].into_iter().collect();
    invoke(&mut app, "reverse_layer_order", None);
    let after: Vec<String> = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .map(|l| l.id.clone())
        .collect();
    assert_eq!(after, vec![ids[2].clone(), ids[1].clone(), ids[0].clone()]);
}

#[test]
fn shortcut_f2_deselects_all_layers_and_alt_brackets_slide_layer() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 200;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.align_selected_layer_ids.insert(layer_id);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 10;
        layer.out_frame = 40;
    }

    app.current_frame = 60;
    assert!(app.on_shortcut(
        "[",
        ame_ui::event::KeyModifiers {
            alt: true,
            ..ame_ui::event::KeyModifiers::default()
        },
    ));
    let layer = &app.project_model.active_composition().layers[0];
    assert_eq!((layer.in_frame, layer.out_frame), (60, 90));

    assert!(app.on_shortcut("Named(F2)", ame_ui::event::KeyModifiers::default()));
    assert!(app.selected_layer_id.is_none());
    assert!(app.align_selected_layer_ids.is_empty());
}

#[test]
fn shortcuts_home_end_and_alt_page_keys_and_clear_markers_work() {
    use kagari_vfx::core::timeline::TimelineMarker;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 20;
        comp.layers[0].out_frame = 50;
        comp.markers.push(TimelineMarker {
            frame: 30,
            label: "beat".to_owned(),
            color: [1.0, 1.0, 1.0],
        });
    }

    assert!(app.on_shortcut("Named(End)", ame_ui::event::KeyModifiers::default()));
    assert_eq!(app.current_frame, 119);
    assert!(app.on_shortcut("Named(Home)", ame_ui::event::KeyModifiers::default()));
    assert_eq!(app.current_frame, 0);

    assert!(app.on_shortcut(
        "Named(PageDown)",
        ame_ui::event::KeyModifiers {
            alt: true,
            ..ame_ui::event::KeyModifiers::default()
        },
    ));
    let l = &app.project_model.active_composition().layers[0];
    assert_eq!((l.in_frame, l.out_frame), (21, 51));

    invoke(&mut app, "nudge_layer_left_10", None);
    let l = &app.project_model.active_composition().layers[0];
    assert_eq!((l.in_frame, l.out_frame), (11, 41));

    invoke(&mut app, "clear_comp_markers", None);
    assert!(app.project_model.active_composition().markers.is_empty());
}

#[test]
fn work_area_jump_duplicate_at_playhead_and_layer_stepping_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 200;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let id0 = app.project_model.active_composition().layers[0].id.clone();
    let id1 = app.project_model.active_composition().layers[1].id.clone();
    app.selected_layer_id = Some(id0.clone());

    invoke(&mut app, "select_next_layer", None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(id1.as_str()));
    invoke(&mut app, "select_previous_layer", None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(id0.as_str()));

    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 0;
        layer.out_frame = 30;
    }
    app.current_frame = 50;
    invoke(&mut app, "duplicate_layer_at_playhead", None);
    let comp = app.project_model.active_composition();
    assert_eq!(comp.layers.len(), 3);
    let dup_id = app.selected_layer_id.as_deref().unwrap();
    let dup = comp.layers.iter().find(|l| l.id == dup_id).unwrap();
    assert_eq!((dup.in_frame, dup.out_frame), (50, 80));

    app.playback_range = Some((20, 70));
    invoke(&mut app, "jump_to_work_area_start", None);
    assert_eq!(app.current_frame, 20);
    invoke(&mut app, "jump_to_work_area_end", None);
    assert_eq!(app.current_frame, 70);
}

#[test]
fn select_label_group_flip_layer_and_lock_others_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::LabelColor;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let ids: Vec<String> = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .map(|l| l.id.clone())
        .collect();
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].label = LabelColor::Red;
        comp.layers[1].label = LabelColor::Blue;
        comp.layers[2].label = LabelColor::Red;
        comp.layers[0].transform.scale = Animatable::new_animated(vec![
            Keyframe::new(0, [100.0, 50.0], InterpolationType::Linear),
            Keyframe::new(20, [200.0, 100.0], InterpolationType::Linear),
        ]);
    }
    app.selected_layer_id = Some(ids[0].clone());

    invoke(&mut app, "select_label_group", None);
    assert_eq!(app.align_selected_layer_ids.len(), 2);
    assert!(app.align_selected_layer_ids.contains(&ids[0]));
    assert!(app.align_selected_layer_ids.contains(&ids[2]));

    invoke(&mut app, "flip_layer_horizontal", None);
    invoke(&mut app, "flip_layer_vertical", None);
    let scale_kfs = app.project_model.active_composition().layers[0]
        .transform
        .scale
        .keyframes()
        .unwrap();
    assert_eq!(scale_kfs[0].value, [-100.0, -50.0]);
    assert_eq!(scale_kfs[1].value, [-200.0, -100.0]);

    app.align_selected_layer_ids.clear();
    app.selected_layer_id = Some(ids[0].clone());
    invoke(&mut app, "lock_other_layers", None);
    let comp = app.project_model.active_composition();
    assert!(!comp.layers[0].locked);
    assert!(comp.layers[1].locked);
    assert!(comp.layers[2].locked);
}

#[test]
fn graph_time_and_amplitude_scaling_and_invert_work() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 200;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);
    app.graph_channel = GraphChannel::Opacity;
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(10, 20.0, InterpolationType::Linear),
        Keyframe::new(30, 80.0, InterpolationType::Linear),
    ]);

    invoke(&mut app, "graph_time_scale_double", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame), (10, 50));

    invoke(&mut app, "graph_time_scale_half", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert_eq!((kfs[0].frame, kfs[1].frame), (10, 30));

    // Center is 50.0; 0.5x amplitude turns [20, 80] -> [35, 65]
    invoke(&mut app, "graph_amplitude_half", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert!((kfs[0].value - 35.0).abs() < 1e-3);
    assert!((kfs[1].value - 65.0).abs() < 1e-3);

    // Invert around center 50.0 turns [35, 65] -> [65, 35]
    invoke(&mut app, "graph_invert_values", None);
    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert!((kfs[0].value - 65.0).abs() < 1e-3);
    assert!((kfs[1].value - 35.0).abs() < 1e-3);
}

#[test]
fn bake_expression_stagger_and_copy_paste_transform_work() {
    use kagari_vfx::core::timeline::Expression;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let id0 = app.project_model.active_composition().layers[0].id.clone();
    let id1 = app.project_model.active_composition().layers[1].id.clone();

    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 10;
        comp.layers[0].out_frame = 20;
        comp.layers[1].in_frame = 10;
        comp.layers[1].out_frame = 20;
        comp.layers[0].transform.opacity_expression = Some(Expression::Wiggle {
            frequency: 2.0,
            amplitude: 20.0,
        });
    }
    app.selected_layer_id = Some(id0.clone());
    app.graph_channel = GraphChannel::Opacity;
    invoke(&mut app, "bake_expression_to_keyframes", None);
    let layer0 = &app.project_model.active_composition().layers[0];
    assert!(layer0.transform.opacity_expression.is_none());
    assert_eq!(layer0.transform.opacity.keyframes().unwrap().len(), 10);

    app.align_selected_layer_ids.clear();
    invoke(&mut app, "stagger_layers_3f", None);
    let comp = app.project_model.active_composition();
    assert_eq!(
        (comp.layers[0].in_frame, comp.layers[0].out_frame),
        (10, 20)
    );
    assert_eq!(
        (comp.layers[1].in_frame, comp.layers[1].out_frame),
        (13, 23)
    );

    app.selected_layer_id = Some(id0);
    app.current_frame = 10;
    {
        let l0 = &mut app.project_model.active_composition_mut().layers[0];
        l0.transform.rotation = kagari_vfx::core::property::Animatable::Constant(33.0);
    }
    invoke(&mut app, "copy_layer_transform", None);
    app.selected_layer_id = Some(id1);
    invoke(&mut app, "paste_layer_transform", None);
    let rot1 = app.project_model.active_composition().layers[1]
        .transform
        .rotation
        .evaluate(10);
    assert!((rot1 - 33.0).abs() < 1e-3);
}

#[test]
fn clear_effects_invert_clear_masks_and_bring_front_send_back_work() {
    use kagari_vfx::core::mask::Mask;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let ids: Vec<String> = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .map(|l| l.id.clone())
        .collect();
    app.selected_layer_id = Some(ids[1].clone());
    app.add_effect("blur");
    {
        let layer = &mut app.project_model.active_composition_mut().layers[1];
        layer.masks.push(Mask::new_rect(
            "m1".to_owned(),
            "Mask 1".to_owned(),
            10.0,
            10.0,
            100.0,
            100.0,
        ));
    }
    assert!(!app.project_model.active_composition().layers[1]
        .effects
        .is_empty());

    invoke(&mut app, "invert_selected_layer_masks", None);
    assert!(app.project_model.active_composition().layers[1].masks[0].inverted);
    invoke(&mut app, "clear_selected_layer_masks", None);
    assert!(app.project_model.active_composition().layers[1]
        .masks
        .is_empty());

    invoke(&mut app, "clear_selected_layer_effects", None);
    assert!(app.project_model.active_composition().layers[1]
        .effects
        .is_empty());

    assert!(app.on_shortcut(
        "]",
        ame_ui::event::KeyModifiers {
            control: true,
            shift: true,
            ..ame_ui::event::KeyModifiers::default()
        },
    ));
    assert_eq!(app.project_model.active_composition().layers[0].id, ids[1]);

    assert!(app.on_shortcut(
        "[",
        ame_ui::event::KeyModifiers {
            control: true,
            shift: true,
            ..ame_ui::event::KeyModifiers::default()
        },
    ));
    assert_eq!(app.project_model.active_composition().layers[2].id, ids[1]);
}
