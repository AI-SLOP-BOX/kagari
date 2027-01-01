use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

fn linear_3() -> Animatable<f32> {
    Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(10, 50.0, InterpolationType::Linear),
        Keyframe::new(20, 100.0, InterpolationType::Linear),
    ])
}

fn assert_ae_eased(track: &Animatable<f32>) {
    let Animatable::Animated(keys) = track else {
        panic!("expected an animated track");
    };
    assert_eq!(keys.len(), 3);
    let InterpolationType::Bezier {
        incoming,
        custom_bezier,
        ..
    } = keys[0].interpolation
    else {
        panic!("arriving segment should be an AE Bezier");
    };
    assert!((incoming.influence - 1.0 / 3.0).abs() < 1e-4);
    assert!(incoming.speed.abs() < 1e-4);
    let [x1, y1, x2, y2] = custom_bezier.expect("AE Bezier handle curve");
    assert!((x1 - 1.0 / 3.0).abs() < 1e-4 && (y1 - 1.0 / 3.0).abs() < 1e-4);
    assert!((x2 - 2.0 / 3.0).abs() < 1e-4 && (y2 - 1.0).abs() < 1e-4);
    let InterpolationType::Bezier {
        outgoing,
        custom_bezier,
        ..
    } = keys[1].interpolation
    else {
        panic!("departing segment should be an AE Bezier");
    };
    assert!((outgoing.influence - 1.0 / 3.0).abs() < 1e-4);
    assert!(outgoing.speed.abs() < 1e-4);
    let [x1, y1, x2, y2] = custom_bezier.expect("AE Bezier handle curve");
    assert!((x1 - 1.0 / 3.0).abs() < 1e-4 && y1.abs() < 1e-4);
    assert!((x2 - 2.0 / 3.0).abs() < 1e-4 && (y2 - 2.0 / 3.0).abs() < 1e-4);
    assert_eq!(keys[2].interpolation, InterpolationType::Linear);
}

fn assert_whole_layer_eased(track: &Animatable<f32>) {
    let Animatable::Animated(keys) = track else {
        panic!("expected an animated track");
    };
    assert_eq!(keys.len(), 3);
    for key in keys {
        assert!(matches!(
            key.interpolation,
            InterpolationType::Bezier {
                outgoing,
                incoming,
                custom_bezier: None,
            } if (outgoing.influence - 0.333).abs() < 1e-4
                && outgoing.speed.abs() < 1e-4
                && (incoming.influence - 0.333).abs() < 1e-4
                && incoming.speed.abs() < 1e-4
        ));
    }
}

#[test]
fn selected_key_easing_reaches_linked_camera_and_light_tracks() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_scene_camera", None);
    invoke(&mut app, "add_scene_light", None);
    let camera_layer_id = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| {
            matches!(
                layer.scene_object,
                Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { .. })
            )
        })
        .expect("camera layer")
        .id
        .clone();
    let light_layer_id = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| {
            matches!(
                layer.scene_object,
                Some(kagari_vfx::core::timeline::SceneObjectRef::Light { .. })
            )
        })
        .expect("light layer")
        .id
        .clone();
    let (camera_id, light_id) = {
        let comp = app.project_model.active_composition();
        let camera_id = match comp
            .layers
            .iter()
            .find(|layer| layer.id == camera_layer_id)
            .and_then(|layer| layer.scene_object.as_ref())
        {
            Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { id }) => id.clone(),
            _ => panic!("camera ref"),
        };
        let light_id = match comp
            .layers
            .iter()
            .find(|layer| layer.id == light_layer_id)
            .and_then(|layer| layer.scene_object.as_ref())
        {
            Some(kagari_vfx::core::timeline::SceneObjectRef::Light { id }) => id.clone(),
            _ => panic!("light ref"),
        };
        (camera_id, light_id)
    };
    {
        let comp = app.project_model.active_composition_mut();
        let camera = comp
            .cameras
            .iter_mut()
            .find(|camera| camera.id == camera_id)
            .expect("camera object");
        camera.fov_animation = Some(linear_3());
        camera.focus_distance_animation = Some(linear_3());
        camera.aperture_animation = Some(linear_3());
        camera.dof_max_blur_animation = Some(linear_3());
        camera.dof_enabled_animation = Some(linear_3());
        let light = comp
            .lights
            .iter_mut()
            .find(|light| light.id == light_id)
            .expect("light object");
        light.intensity_animation = Some(linear_3());
    }
    app.selected_keyframe_frames = [(camera_layer_id.clone(), 10), (light_layer_id.clone(), 10)]
        .into_iter()
        .collect();

    assert!(app.apply_selected_keyframe_preset("easy_ease"));

    let comp = app.project_model.active_composition();
    let camera = comp
        .cameras
        .iter()
        .find(|camera| camera.id == camera_id)
        .expect("camera object");
    for track in [
        camera.fov_animation.as_ref(),
        camera.focus_distance_animation.as_ref(),
        camera.aperture_animation.as_ref(),
        camera.dof_max_blur_animation.as_ref(),
        camera.dof_enabled_animation.as_ref(),
    ] {
        assert_ae_eased(track.expect("camera lens animation"));
    }
    let light = comp
        .lights
        .iter()
        .find(|light| light.id == light_id)
        .expect("light object");
    assert_ae_eased(light.intensity_animation.as_ref().expect("light intensity"));
}

#[test]
fn selected_key_easing_reaches_text_animator_offset_and_trim_paths() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_text_layer", None);
    let id = app.project_model.active_composition().layers[0].id.clone();
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        let mut animator = kagari_vfx::core::text_animator::TextAnimatorSettings::default();
        animator.selector.offset_anim = Some(linear_3());
        layer.text_animator = Some(animator);
        let mut stack = kagari_vfx::core::text_animator_advanced::AnimatorStack::default();
        let mut advanced =
            kagari_vfx::core::text_animator_advanced::TextAnimatorAdvanced::default();
        advanced.selector.offset_anim = Some(linear_3());
        stack.animators.push(advanced);
        layer.text_animator_stack = Some(stack);
        layer.trim_paths = Some(kagari_vfx::core::timeline::TrimPaths {
            start: linear_3(),
            end: linear_3(),
            offset: linear_3(),
        });
    }
    app.selected_keyframe_frames = [(id.clone(), 10)].into_iter().collect();

    assert!(app.apply_selected_keyframe_preset("easy_ease"));

    let layer = &app.project_model.active_composition().layers[0];
    assert_ae_eased(
        layer
            .text_animator
            .as_ref()
            .unwrap()
            .selector
            .offset_anim
            .as_ref()
            .unwrap(),
    );
    assert_ae_eased(
        layer.text_animator_stack.as_ref().unwrap().animators[0]
            .selector
            .offset_anim
            .as_ref()
            .unwrap(),
    );
    let trim = layer.trim_paths.as_ref().unwrap();
    assert_ae_eased(&trim.start);
    assert_ae_eased(&trim.end);
    assert_ae_eased(&trim.offset);
}

#[test]
fn whole_layer_f9_eases_scene_object_and_text_animator_tracks() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_scene_camera", None);
    invoke(&mut app, "add_scene_light", None);
    invoke(&mut app, "add_text_layer", None);
    let camera_layer_id = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| {
            matches!(
                layer.scene_object,
                Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { .. })
            )
        })
        .expect("camera layer")
        .id
        .clone();
    let light_layer_id = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| {
            matches!(
                layer.scene_object,
                Some(kagari_vfx::core::timeline::SceneObjectRef::Light { .. })
            )
        })
        .expect("light layer")
        .id
        .clone();
    let text_layer_id = app.project_model.active_composition().layers[0].id.clone();
    let (camera_id, light_id) = {
        let comp = app.project_model.active_composition();
        let camera_id = match comp
            .layers
            .iter()
            .find(|layer| layer.id == camera_layer_id)
            .and_then(|layer| layer.scene_object.as_ref())
        {
            Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { id }) => id.clone(),
            _ => panic!("camera ref"),
        };
        let light_id = match comp
            .layers
            .iter()
            .find(|layer| layer.id == light_layer_id)
            .and_then(|layer| layer.scene_object.as_ref())
        {
            Some(kagari_vfx::core::timeline::SceneObjectRef::Light { id }) => id.clone(),
            _ => panic!("light ref"),
        };
        (camera_id, light_id)
    };
    {
        let comp = app.project_model.active_composition_mut();
        let camera = comp
            .cameras
            .iter_mut()
            .find(|camera| camera.id == camera_id)
            .expect("camera object");
        camera.fov_animation = Some(linear_3());
        camera.dof_enabled_animation = Some(linear_3());
        let light = comp
            .lights
            .iter_mut()
            .find(|light| light.id == light_id)
            .expect("light object");
        light.intensity_animation = Some(linear_3());
        let layer = &mut comp.layers[0];
        let mut animator = kagari_vfx::core::text_animator::TextAnimatorSettings::default();
        animator.selector.offset_anim = Some(linear_3());
        layer.text_animator = Some(animator);
        layer.trim_paths = Some(kagari_vfx::core::timeline::TrimPaths {
            start: linear_3(),
            end: linear_3(),
            offset: linear_3(),
        });
    }

    for layer_id in [camera_layer_id, light_layer_id, text_layer_id] {
        app.selected_layer_id = Some(layer_id);
        app.selected_keyframe_frames.clear();
        invoke(&mut app, "ease_selected_layer", None);
    }

    let comp = app.project_model.active_composition();
    let camera = comp
        .cameras
        .iter()
        .find(|camera| camera.id == camera_id)
        .unwrap();
    assert_whole_layer_eased(camera.fov_animation.as_ref().unwrap());
    assert_whole_layer_eased(camera.dof_enabled_animation.as_ref().unwrap());
    let light = comp
        .lights
        .iter()
        .find(|light| light.id == light_id)
        .unwrap();
    assert_whole_layer_eased(light.intensity_animation.as_ref().unwrap());
    let layer = &comp.layers[0];
    assert_whole_layer_eased(
        layer
            .text_animator
            .as_ref()
            .unwrap()
            .selector
            .offset_anim
            .as_ref()
            .unwrap(),
    );
    assert_whole_layer_eased(&layer.trim_paths.as_ref().unwrap().start);
}

#[test]
fn keyframe_easing_reports_contextual_coaching_feedback() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id = app.project_model.active_composition().layers[0].id.clone();
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = linear_3();
    app.selected_layer_id = Some(id.clone());
    app.selected_keyframe_frames = [(id.clone(), 10)].into_iter().collect();
    let layer_name = app.project_model.active_composition().layers[0]
        .name
        .clone();
    invoke(&mut app, "set_selected_keyframes_ease_in", None);
    assert!(
        app.asset_status.contains("イージーイーズイン"),
        "unexpected status: {}",
        app.asset_status
    );
    assert!(
        app.asset_status.contains("1 件"),
        "unexpected status: {}",
        app.asset_status
    );

    // Selected key with no animation on it should explain why nothing changed.
    app.selected_keyframe_frames = [(id.clone(), 999)].into_iter().collect();
    assert!(!app.apply_selected_keyframe_preset("easy_ease"));
    assert_eq!(
        app.asset_status,
        "選択キーに適用できるアニメーションがありません"
    );

    // Whole-layer F9 with no selection reports the layer that was eased.
    app.selected_keyframe_frames.clear();
    app.selected_layer_id = Some(id.clone());
    invoke(&mut app, "ease_selected_layer", None);
    assert_eq!(
        app.asset_status,
        format!("全キーをイージーイーズ: {layer_name}")
    );

    // F9 with nothing selected guides the user instead of failing silently.
    app.selected_layer_id = None;
    invoke(&mut app, "ease_selected_layer", None);
    assert_eq!(
        app.asset_status,
        "キーフレームまたはレイヤーを選択してください (F9)"
    );
}

#[test]
fn timeline_keyframe_diamonds_and_navigation_include_all_animated_tracks() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_text_layer", None);
    let id = app.project_model.active_composition().layers[0].id.clone();
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        let mut animator = kagari_vfx::core::text_animator::TextAnimatorSettings::default();
        animator.selector.offset_anim = Some(Animatable::new_animated(vec![Keyframe::new(
            37,
            0.0,
            InterpolationType::Linear,
        )]));
        layer.text_animator = Some(animator);
        layer.trim_paths = Some(kagari_vfx::core::timeline::TrimPaths {
            start: Animatable::new_animated(vec![Keyframe::new(
                41,
                0.0,
                InterpolationType::Linear,
            )]),
            end: Animatable::new_constant(100.0),
            offset: Animatable::new_constant(0.0),
        });
    }
    let layer = &app.project_model.active_composition().layers[0];
    let shapes = layer_keyframe_shapes(layer);
    let frames =
        layer_keyframe_frames_for_composition(app.project_model.active_composition(), layer);
    assert!(
        shapes.iter().any(|(frame, _)| *frame == 37),
        "text animator offset keyframe"
    );
    assert!(
        shapes.iter().any(|(frame, _)| *frame == 41),
        "trim path start keyframe"
    );
    assert!(frames.contains(&37));
    assert!(frames.contains(&41));

    app.selected_layer_id = Some(id);
    app.current_frame = 0;
    app.jump_to_selected_keyframe(true);
    assert_eq!(app.current_frame, 37);
    app.jump_to_selected_keyframe(true);
    assert_eq!(app.current_frame, 41);
}
