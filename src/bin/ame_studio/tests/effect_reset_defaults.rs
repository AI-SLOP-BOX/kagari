use super::*;

fn add_blur(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    invoke(app, "add_solid_layer", None);
    invoke(app, "add_gaussian_blur", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn blur_radius(app: &KagariStudio) -> f32 {
    let layer_id = app.selected_layer_id.as_deref().expect("layer");
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .and_then(|layer| {
            layer
                .effects
                .iter()
                .find(|effect| effect.id == app.selected_effect_id.as_deref().unwrap_or_default())
        })
        .and_then(|effect| match &effect.effect_type {
            kagari_vfx::core::timeline::EffectType::GaussianBlur { blur_radius } => {
                Some(blur_radius.evaluate(app.current_frame))
            }
            _ => None,
        })
        .expect("Gaussian Blur radius")
}

#[test]
fn parameter_reset_restores_default_and_names_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    add_blur(&mut app);
    assert_eq!(blur_radius(&app), 12.0);

    assert!(app.update_selected_effect_parameter("blur_radius", "88.0"));
    assert_eq!(blur_radius(&app), 88.0);

    assert!(app.handle_effect_action(
        "effect_parameter_reset",
        None,
        Some("blur_radius".to_owned()),
    ));
    assert_eq!(blur_radius(&app), 12.0);
    assert_eq!(app.history.undo_action_name(), Some("FX パラメータをリセット"));
    assert!(app.asset_status.starts_with("エフェクトパラメータをリセット: "));

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.update_selected_effect_parameter("blur_radius", "42.0"));
    assert!(app.handle_effect_action(
        "effect_parameter_reset",
        None,
        Some("blur_radius".to_owned()),
    ));
    assert_eq!(blur_radius(&app), 12.0);
    assert_eq!(app.history.undo_action_name(), Some("Reset Effect Parameter"));
    assert!(app.asset_status.starts_with("Reset effect parameter: "));

    app.undo_project();
    assert_eq!(blur_radius(&app), 42.0);
    drop(guard);
}

#[test]
fn effect_reset_defaults_restores_all_parameters_and_undo() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_drop_shadow", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;

    assert!(app.update_selected_effect_parameter("opacity", "25.0"));
    assert!(app.update_selected_effect_parameter("direction", "210.0"));
    assert!(app.update_selected_effect_parameter("distance", "70.0"));

    assert!(app.handle_effect_action("effect_reset_defaults", None, None));
    let layer_id = app.selected_layer_id.clone().expect("layer");
    let effect = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .and_then(|layer| layer.effects.first())
        .expect("effect");
    let kagari_vfx::core::timeline::EffectType::DropShadow {
        opacity,
        direction,
        distance,
        ..
    } = &effect.effect_type
    else {
        panic!("expected DropShadow");
    };
    assert_eq!(opacity.evaluate(app.current_frame), 65.0);
    assert_eq!(direction.evaluate(app.current_frame), 135.0);
    assert_eq!(distance.evaluate(app.current_frame), 12.0);
    assert_eq!(app.history.undo_action_name(), Some("FX を既定値にリセット"));
    assert!(app.asset_status.starts_with("エフェクトを既定値にリセット: "));

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.update_selected_effect_parameter("opacity", "40.0"));
    assert!(app.handle_effect_action("effect_reset_defaults", None, None));
    assert_eq!(app.history.undo_action_name(), Some("Reset Effect"));
    assert!(app.asset_status.starts_with("Reset effect to defaults: "));

    app.undo_project();
    let effect = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .and_then(|layer| layer.effects.first())
        .expect("effect");
    let kagari_vfx::core::timeline::EffectType::DropShadow { opacity, .. } = &effect.effect_type
    else {
        panic!("expected DropShadow");
    };
    assert_eq!(opacity.evaluate(app.current_frame), 40.0);
    drop(guard);
}

#[test]
fn effect_reset_respects_locked_layer_and_unknown_parameter() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    add_blur(&mut app);
    assert!(app.update_selected_effect_parameter("blur_radius", "55.0"));
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;

    // No matching default parameter: no edit, no dirty state.
    assert!(app.handle_effect_action(
        "effect_parameter_reset",
        None,
        Some("no_such_param".to_owned()),
    ));
    assert_eq!(blur_radius(&app), 55.0);
    assert!(!app.project_is_dirty);

    let layer_id = app.selected_layer_id.clone().expect("layer");
    if let Some(layer) = app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|layer| layer.id == layer_id)
    {
        layer.locked = true;
    }
    assert!(app.handle_effect_action(
        "effect_parameter_reset",
        None,
        Some("blur_radius".to_owned()),
    ));
    assert!(app.handle_effect_action("effect_reset_defaults", None, None));
    assert_eq!(blur_radius(&app), 55.0);
    assert!(!app.project_is_dirty);
    drop(guard);
}
