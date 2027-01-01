use super::*;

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

fn drag_effect_blur_slider(app: &mut KagariStudio, ticks: &[f64]) {
    for norm in ticks {
        assert!(app.handle_effect_action(
            "effect_parameter_slider_changed",
            Some(ActionValue::Number(*norm)),
            Some("blur_radius".to_owned()),
        ));
    }
}

#[test]
fn effect_parameter_slider_drag_is_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    assert_eq!(blur_radius(&app), 12.0);

    drag_effect_blur_slider(&mut app, &[0.1, 0.25, 0.4, 0.55, 0.7]);
    let dragged = blur_radius(&app);
    assert!(dragged > 12.0, "slider drag should change radius, got {dragged}");
    // Mid-drag the transaction is still open: no history entry is committed yet.
    assert_ne!(app.history.undo_action_name(), Some("FX パラメータ: Gaussian Blur · 半径"));

    // Pointer release (or timeout) settles the drag as a single undo step.
    app.settle_param_slider_edit();
    assert_eq!(app.history.undo_action_name(), Some("FX パラメータ: Gaussian Blur · 半径"));

    app.undo_project();
    assert_eq!(blur_radius(&app), 12.0);
    // Only one step was recorded for the entire drag.
    assert_ne!(app.history.undo_action_name(), Some("FX パラメータ: Gaussian Blur · 半径"));
    drop(guard);
}

#[test]
fn effect_parameter_slider_drag_english_history_and_settle_noop() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;

    drag_effect_blur_slider(&mut app, &[0.3, 0.6]);
    app.settle_param_slider_edit();
    assert_eq!(app.history.undo_action_name(), Some("FX Parameter: Gaussian Blur · Radius"));

    // Settling again with nothing pending is a no-op.
    let before = blur_radius(&app);
    app.settle_param_slider_edit();
    assert_eq!(blur_radius(&app), before);
    assert_eq!(app.history.undo_action_name(), Some("FX Parameter: Gaussian Blur · Radius"));
    drop(guard);
}

#[test]
fn slider_drag_does_not_create_intermediate_history_entries() {
    let mut app = KagariStudio::new().expect("studio");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;

    let before_drag_action = app.history.undo_action_name().map(str::to_owned);
    drag_effect_blur_slider(&mut app, &[0.2, 0.35, 0.5, 0.65, 0.8, 0.9]);
    app.settle_param_slider_edit();

    // A single undo returns all the way to the pre-drag value and lands on the
    // action that preceded the drag (no intermediate slider ticks were recorded).
    app.undo_project();
    assert_eq!(blur_radius(&app), 12.0);
    assert_eq!(
        app.history.undo_action_name().map(str::to_owned),
        before_drag_action,
        "drag must collapse into one undo step"
    );
}
