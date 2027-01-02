use super::*;
use kagari_vfx::core::timeline::EffectType;

#[test]
fn applied_effect_stack_count_tracks_added_effects() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id);

    app.sync_effect_bindings().expect("sync empty effect stack");
    assert_eq!(app.ui.binding("effect_item_count"), Some(&Value::Int(0)));

    app.add_effect("glow");
    app.sync_effect_bindings().expect("sync one effect");
    assert_eq!(app.ui.binding("effect_item_count"), Some(&Value::Int(1)));
    assert_eq!(
        app.ui.binding("selected_effect_name"),
        Some(&Value::String("Glow".to_owned()))
    );
    assert_eq!(
        app.ui.binding("selected_effect_position"),
        Some(&Value::String("1 / 1".to_owned()))
    );

    app.add_effect("curves");
    app.sync_effect_bindings().expect("sync two effects");
    assert_eq!(app.ui.binding("effect_item_count"), Some(&Value::Int(2)));
    assert_eq!(
        app.ui.binding("selected_effect_position"),
        Some(&Value::String("2 / 2".to_owned()))
    );
    assert_eq!(
        app.ui.binding("selected_effect_can_move_up"),
        Some(&Value::Bool(true))
    );
    assert!(app.handle_effect_action("toggle_effect", None, None));
    app.sync_effect_bindings()
        .expect("sync toggled selected effect");
    assert_eq!(
        app.ui.binding("selected_effect_enabled"),
        Some(&Value::Bool(false))
    );
    assert!(app.handle_effect_action("move_effect_up", None, None));
    app.sync_effect_bindings()
        .expect("sync moved selected effect");
    assert_eq!(
        app.ui.binding("selected_effect_position"),
        Some(&Value::String("1 / 2".to_owned()))
    );
    assert!(app.handle_effect_action("remove_effect", None, None));
    app.sync_effect_bindings()
        .expect("sync removed selected effect");
    assert_eq!(app.ui.binding("effect_item_count"), Some(&Value::Int(1)));
    assert_eq!(
        app.ui.binding("has_selected_effect"),
        Some(&Value::Bool(true))
    );
    assert!(app.handle_effect_action("remove_effect", None, None));
    assert!(app.selected_effect_id.is_none());
}

#[test]
fn solarize_is_discoverable_addable_and_editable() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app
        .project_model
        .active_composition()
        .layers
        .first()
        .expect("initial layer")
        .id
        .clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.effect_search = "solarize".to_owned();
    app.sync_effect_bindings().expect("sync effect browser");
    match app.ui.binding("effect_catalog_items") {
        Some(Value::List(items)) => assert!(items.iter().any(|item| matches!(
            item,
            Value::Record(record)
                if record.get("id") == Some(&Value::String("solarize".to_owned()))
        ))),
        other => panic!("expected solarize catalog entry, got {other:?}"),
    }

    app.add_effect("solarize");

    let effect = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .and_then(|layer| layer.effects.last())
        .expect("added Solarize effect");
    assert!(matches!(effect.effect_type, EffectType::Solarize { .. }));
    assert_eq!(
        effect_parameter_range(&effect.effect_type, "threshold"),
        (0.0, 255.0)
    );
    assert_eq!(effect_parameter_specs(&effect.effect_type, 0).len(), 1);
    app.selected_effect_id = Some(effect.id.clone());

    app.update_selected_effect_parameter("threshold", "999");

    let updated = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .and_then(|layer| layer.effects.last())
        .expect("updated Solarize effect");
    match &updated.effect_type {
        EffectType::Solarize { threshold } => {
            assert_eq!(threshold.evaluate(0), 255.0);
        }
        other => panic!("expected Solarize, got {other:?}"),
    }
}

#[test]
fn integer_effect_controls_round_values_and_seed_inputs_use_full_range() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.add_shape_layer();
    app.selected_layer_id = Some(layer_id.clone());

    for (effect_kind, parameter_id, choice_kind, input, expected, range) in [
        (
            "posterize",
            "levels",
            "integer",
            "250.7",
            251.0,
            (2.0, 256.0),
        ),
        (
            "rain_ripples",
            "drop_count",
            "integer",
            "11.7",
            12.0,
            (0.0, 100.0),
        ),
        ("cc_kaleida", "sides", "integer", "7.6", 8.0, (2.0, 64.0)),
        ("halftone", "cell_size", "integer", "9.7", 10.0, (2.0, 64.0)),
        (
            "pixel_sort",
            "threshold",
            "integer",
            "180.6",
            181.0,
            (0.0, 255.0),
        ),
        (
            "cross_hatch",
            "line_gap",
            "integer",
            "20.6",
            21.0,
            (2.0, 64.0),
        ),
        (
            "cross_hatch",
            "threshold",
            "integer",
            "200.6",
            201.0,
            (0.0, 255.0),
        ),
        (
            "cmyk_halftone",
            "dot_size",
            "integer",
            "12.7",
            13.0,
            (2.0, 64.0),
        ),
        (
            "median_filter",
            "radius",
            "integer",
            "7.6",
            8.0,
            (1.0, 16.0),
        ),
        (
            "bilateral_filter",
            "radius",
            "integer",
            "5.6",
            6.0,
            (1.0, 32.0),
        ),
        ("minimax", "radius", "integer", "9.6", 10.0, (0.0, 16.0)),
        ("mosaic", "block_w", "integer", "36.8", 37.0, (1.0, 256.0)),
        ("mosaic", "block_h", "integer", "48.8", 49.0, (1.0, 256.0)),
        (
            "compound_blur",
            "max_blur",
            "integer",
            "23.6",
            24.0,
            (0.0, 32.0),
        ),
        (
            "compound_blur",
            "source_layer_idx",
            "integer",
            "9.6",
            1.0,
            (0.0, 100.0),
        ),
        (
            "displacement_map",
            "source_layer_idx",
            "integer",
            "9.6",
            1.0,
            (0.0, 100.0),
        ),
        (
            "luma_key_range",
            "low_threshold",
            "integer",
            "80.6",
            81.0,
            (0.0, 255.0),
        ),
        (
            "fractal_noise",
            "complexity",
            "integer",
            "7.6",
            8.0,
            (1.0, 10.0),
        ),
        (
            "glitch_displacement",
            "seed",
            "seed",
            "100002.3",
            99_999.0,
            (0.0, 99_999.0),
        ),
        ("flicker", "seed", "seed", "63.4", 63.0, (0.0, 99_999.0)),
    ] {
        app.add_effect(effect_kind);
        let effect_id = app.project_model.active_composition().layers[0]
            .effects
            .last()
            .expect("added effect")
            .id
            .clone();
        app.selected_effect_id = Some(effect_id.clone());
        let effect = app.project_model.active_composition().layers[0]
            .effects
            .last()
            .expect("added effect");
        if parameter_id != "source_layer_idx" {
            assert_eq!(
                effect_parameter_range(&effect.effect_type, parameter_id),
                range
            );
        }

        app.sync_effect_bindings().expect("sync effect parameters");
        let Some(Value::List(parameters)) = app.ui.binding("effect_parameters") else {
            panic!("missing effect parameters for {effect_kind}");
        };
        let Some(Value::Record(parameter)) = parameters.iter().find(|item| {
            matches!(
                item,
                Value::Record(record)
                    if record.get("id") == Some(&Value::String(parameter_id.to_owned()))
            )
        }) else {
            panic!("missing {effect_kind}.{parameter_id} control");
        };
        assert_eq!(
            parameter.get("choice_kind"),
            Some(&Value::String(choice_kind.to_owned()))
        );

        app.update_selected_effect_parameter(parameter_id, input);
        let effect = app.project_model.active_composition().layers[0]
            .effects
            .iter()
            .find(|effect| effect.id == effect_id)
            .expect("edited effect");
        let value = effect_parameter_specs(&effect.effect_type, 0)
            .into_iter()
            .find(|(id, _, _, _)| *id == parameter_id)
            .expect("editable parameter")
            .2;
        assert_eq!(value, expected, "{effect_kind}.{parameter_id}");

        app.sync_effect_bindings().expect("sync edited parameter");
        let Some(Value::List(parameters)) = app.ui.binding("effect_parameters") else {
            panic!("missing updated effect parameters for {effect_kind}");
        };
        let Some(Value::Record(parameter)) = parameters.iter().find(|item| {
            matches!(
                item,
                Value::Record(record)
                    if record.get("id") == Some(&Value::String(parameter_id.to_owned()))
            )
        }) else {
            panic!("missing updated {effect_kind}.{parameter_id} control");
        };
        assert_eq!(
            parameter.get("value"),
            Some(&Value::String(expected.to_string()))
        );
        if parameter_id == "source_layer_idx" {
            assert_eq!(parameter.get("normalized"), Some(&Value::Float(1.0)));
        }
    }
}

#[test]
fn effect_catalog_parameters_are_exposed_once_and_cover_scalar_tracks() {
    use kagari_vfx::core::effect_params::ParamRefRef;

    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.effect_category = "all";
    app.sync_effect_bindings().expect("sync effect catalog");

    let effect_ids = match app.ui.binding("effect_browser_items") {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::Record(record) => match record.get("id") {
                    Some(Value::String(id)) => Some(id.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>(),
        other => panic!("expected effect catalog, got {other:?}"),
    };
    assert!(effect_ids.len() >= 70, "catalog unexpectedly small");
    let mut unmapped_specs = Vec::new();

    for effect_id in effect_ids {
        app.add_effect(&effect_id);
        let effect = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == layer_id)
            .and_then(|layer| layer.effects.last())
            .expect("catalog effect added");
        let effect_type = effect.effect_type.clone();
        let effect_instance_id = effect.id.clone();
        let specs = effect_parameter_specs(&effect_type, 0);
        for (parameter_id, _, value, _) in &specs {
            let (min, max) = if *parameter_id == "source_layer_idx" {
                (
                    0.0,
                    app.project_model
                        .active_composition()
                        .layers
                        .len()
                        .saturating_sub(1) as f32,
                )
            } else {
                effect_parameter_range(&effect_type, parameter_id)
            };
            assert!(
                value.is_finite() && min.is_finite() && max.is_finite() && min <= max,
                "{effect_id}.{parameter_id} has invalid control data: value={value}, range={min}..={max}"
            );
            assert!(
                (min..=max).contains(value),
                "{effect_id}.{parameter_id} starts at {value}, outside its UI range {min}..={max}"
            );
        }
        let reflected_ids = effect_type
            .animatable_params_ref()
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>();
        let spec_ids = specs
            .iter()
            .map(|(id, _, _, _)| norm_param_id(id))
            .collect::<Vec<_>>();
        let unique_spec_ids = spec_ids
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(
            spec_ids.len(),
            unique_spec_ids.len(),
            "{effect_id} exposes duplicate parameter rows: {spec_ids:?}"
        );
        for (parameter_id, _, _, _) in &specs {
            if !(reflected_ids
                .iter()
                .any(|reflected_id| effect_param_id_matches(reflected_id, parameter_id))
                || matches!(*parameter_id, "invert" | "expand"))
            {
                unmapped_specs.push(format!("{effect_id}.{parameter_id}"));
            }
        }

        for (parameter_id, parameter) in effect_type.animatable_params_ref() {
            if matches!(parameter, ParamRefRef::Scalar(_)) {
                assert!(
                    unique_spec_ids.contains(&norm_param_id(parameter_id)),
                    "{effect_id}.{parameter_id} is missing from effect controls"
                );
            }
        }

        app.selected_effect_id = Some(effect_instance_id.clone());
        for (parameter_id, _, _, _) in &specs {
            for input in ["-999999", "999999"] {
                app.update_selected_effect_parameter(parameter_id, input);
                let updated = app
                    .project_model
                    .active_composition()
                    .layers
                    .iter()
                    .find(|layer| layer.id == layer_id)
                    .and_then(|layer| {
                        layer
                            .effects
                            .iter()
                            .find(|effect| effect.id == effect_instance_id)
                    })
                    .expect("catalog effect remains after parameter edit");
                let (min, max) = if *parameter_id == "source_layer_idx" {
                    (
                        0.0,
                        app.project_model
                            .active_composition()
                            .layers
                            .len()
                            .saturating_sub(1) as f32,
                    )
                } else {
                    effect_parameter_range(&updated.effect_type, parameter_id)
                };
                let value = effect_parameter_specs(&updated.effect_type, 0)
                    .into_iter()
                    .find(|(id, _, _, _)| id == parameter_id)
                    .expect("parameter remains visible after edit")
                    .2;
                assert!(
                    (min..=max).contains(&value),
                    "{effect_id}.{parameter_id} input {input} produced {value} outside {min}..={max}"
                );
            }
        }

        app.project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == layer_id)
            .expect("test layer")
            .effects
            .clear();
    }
    assert!(
        unmapped_specs.is_empty(),
        "shown effect controls do not map to editable tracks: {unmapped_specs:?}"
    );
}

#[test]
fn multi_color_effects_expose_editable_keyframeable_colors() {
    use kagari_vfx::core::effect_params::ParamRefRef;

    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());

    for (effect_kind, expected_ids) in [
        ("chroma_key", vec!["Screen Color"]),
        (
            "tritone",
            vec!["Shadow Color", "Mid Color", "Highlight Color"],
        ),
        ("gradient_map", vec!["Low Color", "Mid Color", "High Color"]),
    ] {
        app.add_effect(effect_kind);
        let effect_id = app.selected_effect_id.clone().expect("new effect selected");
        app.sync_effect_bindings().expect("sync effect colors");
        let Some(Value::List(colors)) = app.ui.binding("selected_effect_colors") else {
            panic!("missing color controls for {effect_kind}");
        };
        let color_ids = colors
            .iter()
            .filter_map(|color| match color {
                Value::Record(record) => match record.get("id") {
                    Some(Value::String(id)) => Some(id.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            color_ids,
            expected_ids
                .iter()
                .map(|id| (*id).to_owned())
                .collect::<Vec<_>>(),
            "{effect_kind}"
        );

        for color_id in expected_ids {
            app.handle_effect_action(
                "effect_color_picker_toggle",
                None,
                Some(color_id.to_owned()),
            );
            assert_eq!(
                app.ui.binding("active_effect_color_picker"),
                Some(&Value::String(color_id.to_owned()))
            );
            app.handle_effect_action(
                "effect_color_picker_toggle",
                None,
                Some(color_id.to_owned()),
            );
            assert_eq!(
                app.ui.binding("active_effect_color_picker"),
                Some(&Value::String(String::new()))
            );

            app.update_selected_effect_color_parameter(color_id, "#CC2233");
            app.keyframe_selected_effect_parameter(color_id);
            let effect_type = app
                .project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == layer_id)
                .and_then(|layer| layer.effects.iter().find(|effect| effect.id == effect_id))
                .expect("selected effect")
                .effect_type
                .clone();
            let color = effect_type
                .animatable_params_ref()
                .into_iter()
                .find_map(|(id, parameter)| {
                    effect_param_id_matches(id, color_id).then_some(parameter)
                })
                .expect("reflected color track");
            let ParamRefRef::Vec3(track) = color else {
                panic!("expected RGB color track for {effect_kind}.{color_id}");
            };
            let value = track.evaluate(app.current_frame);
            assert!(track.keyframes().is_some(), "{effect_kind}.{color_id}");
            assert!((value[0] - 0.8).abs() < 0.005, "{effect_kind}.{color_id}");
            assert!((value[1] - 0.133).abs() < 0.005, "{effect_kind}.{color_id}");
            assert!((value[2] - 0.2).abs() < 0.005, "{effect_kind}.{color_id}");
        }
    }
}

#[test]
fn alpha_matte_cleanup_effects_are_addable_and_clamp_parameters() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());

    for (kind, parameter, value, expected_label) in [
        ("alpha_feather", "radius", "999", "アルファフェザー"),
        (
            "simple_choker",
            "choke_amount",
            "-999",
            "シンプルチョーカー",
        ),
        ("matte_choker", "gray_level", "60", "マットチョーカー"),
    ] {
        app.add_effect(kind);
        let effect = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == layer_id)
            .and_then(|layer| layer.effects.last())
            .expect("added alpha cleanup effect");
        assert_eq!(effect_type_label(&effect.effect_type), expected_label);
        app.selected_effect_id = Some(effect.id.clone());
        app.update_selected_effect_parameter(parameter, value);
    }

    let alpha_id = app.project_model.active_composition().layers[0].effects[0]
        .id
        .clone();
    app.selected_effect_id = Some(alpha_id);
    app.update_selected_effect_parameter("radius", "0");

    let effects = &app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .expect("selected layer")
        .effects;
    match &effects[0].effect_type {
        EffectType::AlphaFeather { radius } => assert_eq!(radius.evaluate(0), 1.0),
        other => panic!("expected Alpha Feather, got {other:?}"),
    }
    match &effects[1].effect_type {
        EffectType::SimpleChoker { choke_amount } => {
            assert_eq!(choke_amount.evaluate(0), -100.0)
        }
        other => panic!("expected Simple Choker, got {other:?}"),
    }
    match &effects[2].effect_type {
        EffectType::MatteChoker { gray_level, .. } => assert_eq!(gray_level.evaluate(0), 0.6),
        other => panic!("expected Matte Choker, got {other:?}"),
    }
}

#[test]
fn luminance_alpha_and_matte_spread_modes_are_editable() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());

    app.add_effect("alpha_from_luminance");
    let alpha_effect = app.project_model.active_composition().layers[0]
        .effects
        .last()
        .expect("alpha from luminance");
    app.selected_effect_id = Some(alpha_effect.id.clone());
    app.update_selected_effect_parameter("invert", "1");
    assert!(matches!(
        app.project_model.active_composition().layers[0]
            .effects
            .last()
            .unwrap()
            .effect_type,
        EffectType::AlphaFromLuminance { invert: true }
    ));

    app.add_effect("matte_choke_spread");
    let matte_effect = app.project_model.active_composition().layers[0]
        .effects
        .last()
        .expect("matte choke spread");
    app.selected_effect_id = Some(matte_effect.id.clone());
    app.update_selected_effect_parameter("expand", "1");
    app.update_selected_effect_parameter("radius", "999");
    match &app.project_model.active_composition().layers[0]
        .effects
        .last()
        .unwrap()
        .effect_type
    {
        EffectType::MatteChokeSpread { radius, expand } => {
            assert!(*expand);
            assert_eq!(radius.evaluate(0), 64.0);
        }
        other => panic!("expected Matte Choke / Spread, got {other:?}"),
    }
}

#[test]
fn bilateral_filter_exposes_tunable_noise_reduction_controls() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());
    app.add_effect("bilateral_filter");
    let effect = app.project_model.active_composition().layers[0]
        .effects
        .last()
        .expect("bilateral filter");
    assert_eq!(effect_parameter_specs(&effect.effect_type, 0).len(), 3);
    app.selected_effect_id = Some(effect.id.clone());

    app.update_selected_effect_parameter("radius", "999");
    app.update_selected_effect_parameter("spatial_sigma", "0");
    app.update_selected_effect_parameter("color_sigma", "999");

    match &app.project_model.active_composition().layers[0]
        .effects
        .last()
        .unwrap()
        .effect_type
    {
        EffectType::BilateralFilter {
            radius,
            spatial_sigma,
            color_sigma,
        } => {
            assert_eq!(radius.evaluate(0), 32.0);
            assert_eq!(spatial_sigma.evaluate(0), 0.1);
            assert_eq!(color_sigma.evaluate(0), 100.0);
        }
        other => panic!("expected Bilateral Filter, got {other:?}"),
    }
}

#[test]
fn creative_effects_are_searchable_addable_and_range_checked() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.selected_layer_id = Some(layer_id.clone());

    for (effect_id, parameter_id) in [
        ("night_vision", "amplification"),
        ("halftone", "cell_size"),
        ("pixel_sort", "threshold"),
        ("cross_hatch", "line_gap"),
        ("cmyk_halftone", "dot_size"),
        ("heat_distortion", "strength"),
        ("rain_ripples", "drop_count"),
        ("cc_kaleida", "sides"),
        // These controls are edited through the reflected scalar fallback,
        // so verify the shared range clamp as well as discoverability.
        ("fisheye", "strength"),
        ("turbulent_displace", "amount"),
        ("cc_lens", "convergence"),
        ("vortex", "radius"),
        ("hsl_adjust", "hue_deg"),
        ("fractal_noise", "contrast"),
        ("curves", "channel"),
        ("bevel_alpha", "depth"),
        ("letterbox", "frac"),
        ("bend_it", "top_offset"),
        ("fire_automaton", "intensity"),
        ("star_field", "num_stars"),
        ("pinch_punch", "amount"),
        ("glass_edge_bevel", "bevel_size"),
        ("refraction_lens", "ior"),
        ("light_leak", "pos_x"),
        ("perlin_flow", "scale"),
        ("fbm_turbulence", "octaves"),
        ("reflection_map", "reflect_y"),
        ("scanline_glitch", "seed"),
        ("checkerboard", "box_size"),
        ("strobe_light", "interval_frames"),
    ] {
        app.effect_search = effect_id.to_owned();
        app.sync_effect_bindings().expect("sync effect search");
        let Some(Value::List(items)) = app.ui.binding("effect_catalog_items") else {
            panic!("missing effect search results for {effect_id}");
        };
        assert!(items.iter().any(|item| matches!(
            item,
            Value::Record(record)
                if record.get("id") == Some(&Value::String(effect_id.to_owned()))
        )));

        app.add_effect(effect_id);
        let effect = app.project_model.active_composition().layers[0]
            .effects
            .last()
            .expect("added creative effect");
        assert_ne!(effect_type_label(&effect.effect_type), "その他");
        assert!(effect_parameter_specs(&effect.effect_type, 0)
            .iter()
            .any(|(id, _, _, _)| *id == parameter_id));
        app.selected_effect_id = Some(effect.id.clone());
        app.update_selected_effect_parameter(parameter_id, "999");

        let updated = app.project_model.active_composition().layers[0]
            .effects
            .last()
            .expect("updated creative effect");
        let (min, max) = effect_parameter_range(&updated.effect_type, parameter_id);
        let value = effect_parameter_specs(&updated.effect_type, 0)
            .into_iter()
            .find(|(id, _, _, _)| *id == parameter_id)
            .expect("editable parameter")
            .2;
        assert!(
            (min..=max).contains(&value),
            "{effect_id}.{parameter_id}={value} outside {min}..={max}"
        );
    }
}
