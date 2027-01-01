use super::*;

#[test]
fn glow_title_ken_burns_and_select_expression_layers_work() {
    use kagari_vfx::core::timeline::{Expression, LayerType};

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;

    // 1. Neon Glow Title creates a Text layer with glow effect and Kinetic Pop keyframes
    invoke(&mut app, "create_glow_title_preset", None);
    let glow_id = app.selected_layer_id.clone().unwrap();
    {
        let comp = app.project_model.active_composition();
        let title = comp.layers.iter().find(|l| l.id == glow_id).unwrap();
        assert!(matches!(title.layer_type, LayerType::Text { .. }));
        assert_eq!(title.name, "Glow Title");
        assert!(!title.effects.is_empty());
        assert_eq!(title.transform.scale.keyframes().unwrap().len(), 3);
    }

    // 2. Ken Burns Pan & Zoom across 10..=90
    {
        let comp = app.project_model.active_composition_mut();
        let title = comp.layers.iter_mut().find(|l| l.id == glow_id).unwrap();
        title.in_frame = 10;
        title.out_frame = 90;
    }
    invoke(&mut app, "apply_ken_burns_pan_and_zoom", None);
    {
        let comp = app.project_model.active_composition();
        let title = comp.layers.iter().find(|l| l.id == glow_id).unwrap();
        let pos_kfs = title.transform.position.keyframes().unwrap();
        let scl_kfs = title.transform.scale.keyframes().unwrap();
        assert_eq!((pos_kfs[0].frame, pos_kfs[1].frame), (10, 90));
        assert!((pos_kfs[1].value[0] - pos_kfs[0].value[0] - 60.0).abs() < 1e-2);
        assert!((scl_kfs[1].value[0] - scl_kfs[0].value[0] * 1.10).abs() < 1e-2);
    }

    // 3. Select layers with expressions picks only layers that have an expression
    invoke(&mut app, "add_shape_layer", None);
    let shape_id = app.selected_layer_id.clone().unwrap();
    {
        let comp = app.project_model.active_composition_mut();
        let title = comp.layers.iter_mut().find(|l| l.id == glow_id).unwrap();
        title.transform.rotation_expression = Some(Expression::LoopOut);
    }
    invoke(&mut app, "select_layers_with_expressions", None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(glow_id.as_str()));
    assert!(app.align_selected_layer_ids.contains(&glow_id));
    assert!(!app.align_selected_layer_ids.contains(&shape_id));
}

#[test]
fn z_depth_stagger_soft_bloom_and_beat_pulse_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);

    // 1. 3D Z-Depth Stagger places layers at Z = 0, -150, -300
    invoke(&mut app, "apply_3d_z_stagger_150", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(comp.layers.len(), 3);
        assert!(comp.layers.iter().all(|l| l.is_3d));
        let zs: Vec<f32> = comp
            .layers
            .iter()
            .map(|l| l.transform_3d.position.evaluate(0)[2])
            .collect();
        assert_eq!(zs, vec![0.0, -150.0, -300.0]);
    }

    // 2. Soft Bloom Stack adds Blur + Glow effects
    let target_id = app.selected_layer_id.clone().unwrap();
    invoke(&mut app, "apply_soft_bloom_effect_stack", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == target_id).unwrap();
        assert_eq!(layer.effects.len(), 2);
    }

    // 3. Beat Scale Pulse 6F inserts 3 keys at t0, t0+2, t0+6
    app.current_frame = 24;
    invoke(&mut app, "apply_beat_scale_pulse_6f", None);
    {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == target_id).unwrap();
        let kfs = layer.transform.scale.keyframes().unwrap();
        let k24 = kfs.iter().find(|k| k.frame == 24).expect("key at 24");
        let k26 = kfs.iter().find(|k| k.frame == 26).expect("key at 26");
        let k30 = kfs.iter().find(|k| k.frame == 30).expect("key at 30");
        assert!((k26.value[0] - k24.value[0] * 1.18).abs() < 1e-2);
        assert!((k30.value[0] - k24.value[0]).abs() < 1e-2);
    }
}

#[test]
fn typewriter_animator_lower_third_rig_and_spin_in_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;

    // 1. Lower Third Rig creates plate + parented title
    invoke(&mut app, "create_lower_third_rig", None);
    let title_id = app.selected_layer_id.clone().unwrap();
    {
        let comp = app.project_model.active_composition();
        let title = comp.layers.iter().find(|l| l.id == title_id).unwrap();
        assert_eq!(title.name, "Lower Third Title");
        let plate_id = title.parent_id.clone().expect("title parented to plate");
        let plate = comp.layers.iter().find(|l| l.id == plate_id).unwrap();
        assert_eq!(plate.name, "Lower Third Plate");
        assert!(plate.transform.position.keyframes().is_some());
    }

    // 2. Typewriter Text Animator enables animator with -100 opacity & linear expression
    invoke(&mut app, "enable_typewriter_text_animator", None);
    {
        let comp = app.project_model.active_composition();
        let title = comp.layers.iter().find(|l| l.id == title_id).unwrap();
        let anim = title.text_animator.as_ref().expect("text animator enabled");
        assert!(anim.enabled);
        assert_eq!(anim.opacity, -100.0);
        assert!(anim.selector.expression.is_some());
    }

    // 3. Spin In 16F sets Rotation/Scale/Opacity keyframes
    app.current_frame = 12;
    invoke(&mut app, "apply_spin_in_16f", None);
    {
        let comp = app.project_model.active_composition();
        let title = comp.layers.iter().find(|l| l.id == title_id).unwrap();
        let rot = title.transform.rotation.keyframes().unwrap();
        assert_eq!((rot[0].frame, rot[1].frame), (12, 28));
        assert!((rot[1].value - rot[0].value - 90.0).abs() < 1e-2);
    }
}

#[test]
fn radial_gradient_fill_type_roundtrips_canonical_label() {
    use kagari_vfx::core::timeline::{LayerType, ShapeFillType};

    let mut app = KagariStudio::new().unwrap();
    invoke(&mut app, "back_to_editor", None);
    app.add_shape_layer();
    invoke(
        &mut app,
        "select_shape_fill_type",
        Some(ActionValue::Text("放射グラデーション".to_owned())),
    );
    app.sync_bindings().unwrap();

    let comp = app.project_model.active_composition();
    assert!(matches!(
        comp.layers[0].layer_type,
        LayerType::Shape {
            fill_type: ShapeFillType::RadialGradient { .. },
            ..
        }
    ));
    assert_eq!(
        app.ui.binding("shape_fill_type_label"),
        Some(&Value::String("放射グラデーション".to_owned()))
    );
}

#[test]
fn all_seven_cinematic_looks_are_reachable_and_report_added_effects() {
    let looks = [
        ("apply_look_teal_orange", "ティール＆オレンジ"),
        ("apply_look_film_halation", "フィルムハレーション"),
        ("apply_look_cyberpunk", "サイバーパンク"),
        ("apply_look_clean_commercial", "クリーン商用"),
        ("apply_look_electric_arc", "エレクトリックアーク"),
        ("apply_look_analog_glitch", "アナロググリッチ"),
        ("apply_look_dream_bloom", "ドリームブルーム"),
    ];
    let palette = include_str!("../../../ui/ame/kagari_studio.ame");
    let panel = include_str!("../../../ui/ame/components/effect_panel.ame");
    let actions = include_str!("../../../ui/ame/state/pro_actions.ame");
    let en = include_str!("../../../ui/locales/en.json");
    let ja = include_str!("../../../ui/locales/ja.json");
    for (action, _) in looks {
        assert!(actions.contains(&format!("action {action};")), "{action} declared");
        assert!(palette.contains(&format!("Command(\"{action}\",")), "{action} in palette");
        assert!(
            panel.contains(&format!("action: {action},")),
            "{action} in effect panel"
        );
    }
    for key in [
        "fx_preset_clean_commercial",
        "fx_preset_electric_arc",
        "fx_preset_analog_glitch",
        "fx_preset_dream_bloom",
        "palette_apply_look_clean_commercial",
        "palette_apply_look_electric_arc",
        "palette_apply_look_analog_glitch",
        "palette_apply_look_dream_bloom",
    ] {
        assert!(en.contains(&format!("\"{key}\":")), "{key} in en.json");
        assert!(ja.contains(&format!("\"{key}\":")), "{key} in ja.json");
    }

    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    let layer_id = app.selected_layer_id.clone().expect("selected layer");
    for (action, label) in looks {
        let before = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .unwrap()
            .effects
            .len();
        invoke(&mut app, action, None);
        let after = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .unwrap()
            .effects
            .len();
        assert!(after > before, "{action} must add effects");
        assert!(
            app.asset_status.contains(label),
            "{action} coach must name the look, got: {}",
            app.asset_status
        );
    }
}

#[test]
fn all_seven_look_buttons_appear_in_effects_workspace_tree() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::UiTestHarness;
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "workspace_effects", None);
            app.effect_browser_expanded = false;
            app.sync_bindings().expect("sync");
            let harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            fn collect(node: &ame_ui::view::ViewNode, out: &mut Vec<String>) {
                if let ame_ui::view::ViewKind::Button { label, .. } = &node.kind {
                    out.push(label.clone());
                }
                for c in &node.children {
                    collect(c, out);
                }
            }
            let mut labels = Vec::new();
            collect(&harness.tree().root, &mut labels);
            for label in [
                "ティール＆オレンジ",
                "ハレーション",
                "サイバーパンク",
                "クリーン商用",
                "エレクトリックアーク",
                "アナロググリッチ",
                "ドリームブルーム",
            ] {
                assert!(labels.iter().any(|l| l == label), "{label} button missing from tree");
            }
        })
        .expect("spawn")
        .join()
        .expect("join");
}
