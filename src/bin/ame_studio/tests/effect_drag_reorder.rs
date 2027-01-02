use super::*;

fn setup_three_effects(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    invoke(app, "add_solid_layer", None);
    let layer_id = app.selected_layer_id.clone().expect("layer");
    let layer = app
        .project_model
        .active_composition_mut()
        .layers
        .iter_mut()
        .find(|l| l.id == layer_id)
        .expect("selected layer");
    layer.effects.clear();
    for (id, name) in [("fx_a", "Alpha FX"), ("fx_b", "Beta FX"), ("fx_c", "Gamma FX")] {
        layer.effects.push(kagari_vfx::core::timeline::Effect {
            id: id.to_owned(),
            name: name.to_owned(),
            effect_type: kagari_vfx::core::timeline::EffectType::GaussianBlur {
                blur_radius: kagari_vfx::core::timeline::Animatable::new_constant(4.0),
            },
            enabled: true,
        });
    }
    app.sync_bindings_logged();
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

fn effect_ids(app: &KagariStudio) -> Vec<String> {
    let layer_id = app.selected_layer_id.as_deref().expect("layer");
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == layer_id)
        .expect("layer")
        .effects
        .iter()
        .map(|e| e.id.clone())
        .collect()
}

#[test]
fn effect_row_drop_reorders_and_names_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_three_effects(&mut app);
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);

    assert!(app.handle_effect_action(
        "effect_row_drag_started",
        Some(ActionValue::Text("fx_a".to_owned())),
        None,
    ));
    assert_eq!(app.selected_effect_id.as_deref(), Some("fx_a"));

    // Drop fx_a before fx_c -> [fx_b, fx_a, fx_c].
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: DropPosition::Before,
        }),
        Some("fx_c".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_b", "fx_a", "fx_c"]);
    assert_eq!(app.asset_status, "エフェクト順を変更しました: Alpha FX");
    assert_eq!(app.history.undo_action_name(), Some("エフェクト順を変更"));
    assert_eq!(app.selected_effect_id.as_deref(), Some("fx_a"));

    // Drop fx_c after fx_b -> [fx_b, fx_c, fx_a].
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "fx_c".to_owned(),
            position: DropPosition::After,
        }),
        Some("fx_b".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_b", "fx_c", "fx_a"]);

    invoke(&mut app, "undo_project", None);
    assert_eq!(effect_ids(&app), ["fx_b", "fx_a", "fx_c"]);
    invoke(&mut app, "undo_project", None);
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "fx_c".to_owned(),
            position: DropPosition::Before,
        }),
        Some("fx_a".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_c", "fx_a", "fx_b"]);
    assert_eq!(app.asset_status, "Reordered effects: Gamma FX");
    assert_eq!(app.history.undo_action_name(), Some("Reorder Effects"));
    drop(guard);
}

#[test]
fn effect_row_drop_ignores_locked_layer_and_self_drop() {
    let mut app = KagariStudio::new().expect("studio");
    setup_three_effects(&mut app);
    let layer_id = app.selected_layer_id.clone().expect("layer");
    app.project_model.active_composition_mut().layers
        .iter_mut().find(|l| l.id == layer_id).expect("layer").locked = true;
    app.project_is_dirty = false;

    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: DropPosition::After,
        }),
        Some("fx_b".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);
    assert!(!app.project_is_dirty);

    app.project_model.active_composition_mut().layers
        .iter_mut().find(|l| l.id == layer_id).expect("layer").locked = false;
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: DropPosition::Inside,
        }),
        Some("fx_a".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);
    assert!(!app.project_is_dirty);
}

#[test]
fn catalog_drop_inserts_effect_at_position_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_three_effects(&mut app);

    assert!(app.handle_effect_action(
        "effect_catalog_drag_started",
        Some(ActionValue::Text("catalog:vignette".to_owned())),
        None,
    ));
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "catalog:vignette".to_owned(),
            position: DropPosition::Before,
        }),
        Some("fx_b".to_owned()),
    ));
    assert_eq!(app.asset_status, "エフェクトを追加しました: Vignette");
    assert_eq!(app.history.undo_action_name(), Some("FX を追加"));
    let ids = effect_ids(&app);
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0], "fx_a");
    assert!(ids[1].starts_with("ameui_effect_"));
    assert_eq!(ids[2], "fx_b");
    assert_eq!(ids[3], "fx_c");
    // A second drop with After onto fx_a lands immediately after fx_a.
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "catalog:glow".to_owned(),
            position: DropPosition::After,
        }),
        Some("fx_a".to_owned()),
    ));
    let ids2 = effect_ids(&app);
    assert_eq!(ids2.len(), 5);
    assert_eq!(ids2[0], "fx_a");
    assert!(ids2[1].starts_with("ameui_effect_"));
    assert_eq!(ids2[2], ids[1]);
    assert_eq!(ids2[3], "fx_b");
    assert_eq!(ids2[4], "fx_c");

    invoke(&mut app, "undo_project", None);
    assert_eq!(effect_ids(&app), ids);
    invoke(&mut app, "undo_project", None);
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "catalog:vignette".to_owned(),
            position: DropPosition::Before,
        }),
        Some("fx_c".to_owned()),
    ));
    assert_eq!(app.asset_status, "Added effect: Vignette");
    assert_eq!(app.history.undo_action_name(), Some("Add Effect"));
    drop(guard);
}

#[test]
fn catalog_drop_respects_locked_layer_and_unknown_kind() {
    let mut app = KagariStudio::new().expect("studio");
    setup_three_effects(&mut app);
    let layer_id = app.selected_layer_id.clone().expect("layer");
    app.project_model.active_composition_mut().layers
        .iter_mut().find(|l| l.id == layer_id).expect("layer").locked = true;
    app.project_is_dirty = false;

    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "catalog:vignette".to_owned(),
            position: DropPosition::Before,
        }),
        Some("fx_b".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);
    assert!(!app.project_is_dirty);

    app.project_model.active_composition_mut().layers
        .iter_mut().find(|l| l.id == layer_id).expect("layer").locked = false;
    assert!(app.handle_effect_action(
        "effect_row_dropped",
        Some(ActionValue::Drop {
            payload: "catalog:does_not_exist".to_owned(),
            position: DropPosition::Before,
        }),
        Some("fx_b".to_owned()),
    ));
    assert_eq!(effect_ids(&app), ["fx_a", "fx_b", "fx_c"]);
    assert!(!app.project_is_dirty);
}

fn layer_effect_ids(app: &KagariStudio, layer_id: &str) -> Vec<String> {
    app.project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == layer_id)
        .expect("layer")
        .effects
        .iter()
        .map(|e| e.id.clone())
        .collect()
}

fn setup_two_layers_with_effect(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    let comp = app.project_model.active_composition_mut();
    comp.layers.clear();
    for (id, name) in [("s1", "Source Layer"), ("s2", "Target Layer")] {
        comp.layers.push(kagari_vfx::core::timeline::Layer::new(
            id.to_owned(),
            name.to_owned(),
            kagari_vfx::core::timeline::LayerType::Solid { color: [0.5; 4] },
            300,
        ));
    }
    comp.layers[0].effects.push(kagari_vfx::core::timeline::Effect {
        id: "fx_a".to_owned(),
        name: "Alpha FX".to_owned(),
        effect_type: kagari_vfx::core::timeline::EffectType::GaussianBlur {
            blur_radius: kagari_vfx::core::timeline::Animatable::new_constant(4.0),
        },
        enabled: true,
    });
    app.selected_layer_id = Some("s1".to_owned());
    app.sync_bindings_logged();
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
}

#[test]
fn effect_drag_copies_to_another_scene_layer_as_one_undo_step() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_two_layers_with_effect(&mut app);
    assert_eq!(layer_effect_ids(&app, "s1"), ["fx_a"]);
    assert!(layer_effect_ids(&app, "s2").is_empty());

    assert!(app.handle_effect_action(
        "effect_copied_to_layer",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: ame_ui::event::DropPosition::Inside,
        }),
        Some("s2".to_owned()),
    ));
    let copied = layer_effect_ids(&app, "s2");
    assert_eq!(copied.len(), 1);
    assert!(copied[0].starts_with("ameui_effect_"));
    assert_eq!(layer_effect_ids(&app, "s1"), ["fx_a"]);
    assert_eq!(app.asset_status, "エフェクトをコピーしました: Alpha FX → Target Layer");
    assert_eq!(app.history.undo_action_name(), Some("FX をコピー"));
    assert_eq!(
        app.project_model.active_composition().layers[1].effects[0].name,
        "Alpha FX"
    );

    invoke(&mut app, "undo_project", None);
    assert!(layer_effect_ids(&app, "s2").is_empty());
    assert_eq!(layer_effect_ids(&app, "s1"), ["fx_a"]);

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_effect_action(
        "effect_copied_to_layer",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: ame_ui::event::DropPosition::Inside,
        }),
        Some("s2".to_owned()),
    ));
    assert_eq!(app.asset_status, "Copied effect: Alpha FX → Target Layer");
    assert_eq!(app.history.undo_action_name(), Some("Copy Effect"));
    drop(guard);
}

#[test]
fn effect_drag_copy_ignores_locked_self_and_unknown_effect() {
    let mut app = KagariStudio::new().expect("studio");
    setup_two_layers_with_effect(&mut app);

    // Self drop is a no-op.
    assert!(app.handle_effect_action(
        "effect_copied_to_layer",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: ame_ui::event::DropPosition::Inside,
        }),
        Some("s1".to_owned()),
    ));
    assert_eq!(layer_effect_ids(&app, "s1"), ["fx_a"]);
    assert!(!app.project_is_dirty);

    // Target locked -> no-op.
    app.project_model.active_composition_mut().layers[1].locked = true;
    assert!(app.handle_effect_action(
        "effect_copied_to_layer",
        Some(ActionValue::Drop {
            payload: "fx_a".to_owned(),
            position: ame_ui::event::DropPosition::Inside,
        }),
        Some("s2".to_owned()),
    ));
    assert!(layer_effect_ids(&app, "s2").is_empty());
    assert!(!app.project_is_dirty);

    // Unknown effect id -> no-op.
    app.project_model.active_composition_mut().layers[1].locked = false;
    assert!(app.handle_effect_action(
        "effect_copied_to_layer",
        Some(ActionValue::Drop {
            payload: "missing_fx".to_owned(),
            position: ame_ui::event::DropPosition::Inside,
        }),
        Some("s2".to_owned()),
    ));
    assert!(layer_effect_ids(&app, "s2").is_empty());
    assert!(!app.project_is_dirty);
}
