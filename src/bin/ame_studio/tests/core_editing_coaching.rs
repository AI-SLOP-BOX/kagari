use super::*;

fn ja_locale() -> std::sync::MutexGuard<'static, ()> {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    guard
}

fn layer_name(app: &KagariStudio, index: usize) -> String {
    app.project_model.active_composition().layers[index]
        .name
        .clone()
}

#[test]
fn layer_clipboard_coaches_copy_and_paste() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    assert!(!app.copy_selected_layer());
    assert_eq!(app.asset_status, "コピーするレイヤーを選択してください");
    assert!(!app.paste_copied_layer());
    assert_eq!(
        app.asset_status,
        "貼り付けるレイヤーがありません (C でコピー)"
    );

    invoke(&mut app, "add_shape_layer", None);
    let name = layer_name(&app, 0);
    assert!(app.copy_selected_layer());
    assert_eq!(
        app.asset_status,
        format!("レイヤーをコピーしました: {name}")
    );
    assert!(app.paste_copied_layer());
    assert_eq!(
        app.asset_status,
        format!("レイヤーを貼り付けました: {name} copy")
    );
    assert_eq!(app.project_model.active_composition().layers.len(), 2);

    app.select_all_layers();
    assert!(app.copy_selected_layer());
    assert_eq!(app.asset_status, "2 レイヤーをコピーしました");
    assert!(app.paste_copied_layer());
    assert_eq!(app.asset_status, "2 レイヤーを貼り付けました");
    assert_eq!(app.project_model.active_composition().layers.len(), 4);
}

#[test]
fn delete_and_duplicate_coach_name_and_lock() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    app.remove_selected_layer();
    assert_eq!(app.asset_status, "削除するレイヤーを選択してください");
    app.duplicate_selected_layer();
    assert_eq!(app.asset_status, "複製するレイヤーを選択してください");

    invoke(&mut app, "add_shape_layer", None);
    let name = layer_name(&app, 0);
    app.duplicate_selected_layer();
    assert_eq!(
        app.asset_status,
        format!("レイヤーを複製しました: {name} copy")
    );
    assert_eq!(app.project_model.active_composition().layers.len(), 2);

    let copy_name = layer_name(&app, 1);
    app.project_model.active_composition_mut().layers[1].locked = true;
    app.duplicate_selected_layer();
    assert_eq!(app.asset_status, "ロック中のレイヤーは複製できません。");
    app.remove_selected_layer();
    assert_eq!(app.asset_status, "ロック中のレイヤーは削除できません。");

    app.project_model.active_composition_mut().layers[1].locked = false;
    app.remove_selected_layer();
    assert_eq!(
        app.asset_status,
        format!("レイヤーを削除しました: {copy_name}")
    );
    assert_eq!(app.project_model.active_composition().layers.len(), 1);
}

#[test]
fn layer_in_out_points_coach_effective_frame() {
    use kagari_vfx::core::property::Animatable;

    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    app.set_selected_layer_in_to_playhead();
    assert_eq!(
        app.asset_status,
        "開始点を設定するレイヤーを選択してください"
    );
    app.set_selected_layer_out_to_playhead();
    assert_eq!(
        app.asset_status,
        "終了点を設定するレイヤーを選択してください"
    );

    invoke(&mut app, "add_shape_layer", None);
    let name = layer_name(&app, 0);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 0;
        layer.out_frame = 100;
        layer.transform.opacity = Animatable::new_constant(100.0);
    }

    app.current_frame = 24;
    app.set_selected_layer_in_to_playhead();
    assert_eq!(
        app.asset_status,
        format!("レイヤーの開始点を 24f に設定しました: {name}")
    );
    assert_eq!(
        app.project_model.active_composition().layers[0].in_frame,
        24
    );

    app.current_frame = 80;
    app.set_selected_layer_out_to_playhead();
    assert_eq!(
        app.asset_status,
        format!("レイヤーの終了点を 80f に設定しました: {name}")
    );
    assert_eq!(
        app.project_model.active_composition().layers[0].out_frame,
        80
    );

    app.current_frame = 90;
    app.set_selected_layer_in_to_playhead();
    assert_eq!(
        app.asset_status,
        "開始点はレイヤーの終了点より前に置いてください"
    );

    app.current_frame = 0;
    app.set_selected_layer_out_to_playhead();
    assert_eq!(
        app.asset_status,
        "終了点はレイヤーの開始点より後に置いてください"
    );
}

#[test]
fn selection_and_bulk_actions_coach_counts() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    app.select_all_layers();
    assert_eq!(app.asset_status, "選択できるレイヤーがありません");

    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_text_layer", None);
    app.select_all_layers();
    assert_eq!(app.asset_status, "2 レイヤーを選択しました");

    app.clear_editor_selection();
    assert_eq!(app.asset_status, "選択を解除しました");

    app.set_all_scene_layer_visibility(false);
    assert_eq!(app.asset_status, "全レイヤーを非表示にしました");
    app.set_all_scene_layer_visibility(true);
    assert_eq!(app.asset_status, "全レイヤーを表示しました");

    app.select_all_layers();
    app.remove_selected_layers_or_current();
    assert_eq!(app.asset_status, "2 レイヤーを削除しました");
    assert_eq!(app.project_model.active_composition().layers.len(), 0);
}

#[test]
fn keyframe_delete_coaches_affected_count() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let layer_id = app.project_model.active_composition().layers[0].id.clone();
    app.project_model.active_composition_mut().layers[0]
        .transform
        .opacity = Animatable::new_animated(vec![
        Keyframe::new(10, 0.0, InterpolationType::Linear),
        Keyframe::new(20, 100.0, InterpolationType::Linear),
    ]);
    app.selected_keyframe_frames.insert((layer_id.clone(), 10));
    app.selected_keyframe_frames.insert((layer_id, 20));

    app.remove_selected_keyframes_or_layers();
    assert_eq!(app.asset_status, "2 件のキーフレームを削除しました");
}

#[test]
fn ripple_trim_and_markers_coach_effective_values() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;

    assert!(!app.ripple_trim_start_to_playhead());
    assert_eq!(
        app.asset_status,
        "リップルトリムするレイヤーを選択してください"
    );
    assert!(!app.ripple_delete_selected_layer());
    assert_eq!(
        app.asset_status,
        "リップル削除するレイヤーを選択してください"
    );

    invoke(&mut app, "add_shape_layer", None);
    let name = layer_name(&app, 0);
    {
        let layer = &mut app.project_model.active_composition_mut().layers[0];
        layer.in_frame = 10;
        layer.out_frame = 100;
    }

    app.current_frame = 34;
    assert!(app.ripple_trim_start_to_playhead());
    assert_eq!(app.asset_status, "リップルトリム開始: 34f (24f 短縮)");

    app.current_frame = 70;
    assert!(app.ripple_trim_end_to_playhead());
    assert_eq!(app.asset_status, "リップルトリム終了: 70f (6f 短縮)");

    app.current_frame = 12;
    app.mark_timeline_in_point();
    assert_eq!(app.asset_status, "作業領域: 12f – 119f (108f)");
    app.current_frame = 60;
    app.mark_timeline_out_point();
    assert_eq!(app.asset_status, "作業領域: 12f – 60f (49f)");

    assert!(app.ripple_delete_selected_layer());
    assert_eq!(app.asset_status, format!("リップル削除しました: {name}"));
}

#[test]
fn undo_redo_menu_labels_name_the_last_edit() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;

    let menu_label = |app: &KagariStudio, id: &str| -> String {
        app.build_native_menus()
            .iter()
            .flat_map(|m| m.items.iter())
            .find(|i| i.id == id)
            .map(|i| i.label.clone())
            .unwrap_or_default()
    };
    assert_eq!(menu_label(&app, "undo_project"), "Undo");

    invoke(&mut app, "add_shape_layer", None);
    app.remove_selected_layer();
    assert_eq!(app.history.undo_action_name(), Some("Delete Layer"));
    assert_eq!(menu_label(&app, "undo_project"), "Undo Delete Layer");
    assert_eq!(menu_label(&app, "redo_project"), "Redo");

    app.undo_project();
    assert_eq!(app.asset_status, "Undid Delete Layer");
    assert_eq!(app.history.redo_action_name(), Some("Delete Layer"));
    assert_eq!(menu_label(&app, "redo_project"), "Redo Delete Layer");
    assert_eq!(menu_label(&app, "undo_project"), "Undo Add Rectangle Layer");

    app.redo_project();
    assert_eq!(app.asset_status, "Redid Delete Layer");
    assert_eq!(menu_label(&app, "undo_project"), "Undo Delete Layer");
    drop(guard);
}

#[test]
fn locked_layer_rejection_offers_one_click_unlock() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    invoke(&mut app, "add_shape_layer", None);
    app.project_model.active_composition_mut().layers[0].locked = true;
    app.remove_selected_layer();
    assert_eq!(app.asset_status, "ロック中のレイヤーは削除できません。");
    assert_eq!(
        app.ui.binding("status_unlock_offer"),
        Some(&Value::Bool(true))
    );

    invoke(&mut app, "toggle_selected_layer_locked", None);
    assert_eq!(
        app.ui.binding("status_unlock_offer"),
        Some(&Value::Bool(false))
    );
    assert!(!app.project_model.active_composition().layers[0].locked);

    app.remove_selected_layer();
    assert_eq!(
        app.ui.binding("status_unlock_offer"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn selection_rejection_offers_one_click_layer_selection() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    assert!(!app.copy_selected_layer());
    assert_eq!(app.asset_status, "コピーするレイヤーを選択してください");
    assert_eq!(
        app.ui.binding("status_select_offer"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        app.ui.binding("status_unlock_offer"),
        Some(&Value::Bool(false))
    );

    invoke(&mut app, "add_shape_layer", None);
    let mut locked = app.project_model.active_composition().layers[0].clone();
    locked.id = "locked_top".to_owned();
    locked.locked = true;
    app.project_model
        .active_composition_mut()
        .layers
        .push(locked);
    app.selected_layer_id = None;

    invoke(&mut app, "select_first_unlocked_layer", None);
    assert_eq!(
        app.selected_layer_id.as_deref(),
        Some(app.project_model.active_composition().layers[0].id.as_str())
    );
    assert!(app.copy_selected_layer());
    assert_eq!(
        app.ui.binding("status_select_offer"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn japanese_named_undo_menu_uses_localized_verb() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    app.remove_selected_layer();
    let label = app
        .build_native_menus()
        .iter()
        .flat_map(|m| m.items.iter())
        .find(|i| i.id == "undo_project")
        .map(|i| i.label.clone())
        .unwrap_or_default();
    assert_eq!(label, "元に戻す: レイヤーを削除");
    drop(guard);
}

#[test]
fn fx_switch_coaches_bypass_and_history_in_both_locales() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    let name = layer_name(&app, 0);
    let mods = ame_ui::event::KeyModifiers::default();
    assert!(app.handle_global_key("\\", mods));
    assert_eq!(app.asset_status, format!("エフェクトを無効化しました: {name}"));
    assert_eq!(app.history.undo_action_name(), Some("FX スイッチ"));
    assert!(app.handle_global_key("\\", mods));
    assert_eq!(app.asset_status, format!("エフェクトを有効化しました: {name}"));
    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_global_key("\\", mods));
    assert_eq!(app.asset_status, format!("Bypassed effects on {name}"));
    assert_eq!(app.history.undo_action_name(), Some("FX Switch"));
    drop(guard);
}

#[test]
fn effect_reorder_shortcut_coaches_and_names_history() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    invoke(&mut app, "add_vignette", None);
    let id = app.selected_layer_id.clone().unwrap();
    let names = |app: &KagariStudio| {
        app.project_model.active_composition().layers.iter()
            .find(|l| l.id == id.as_str()).unwrap()
            .effects.iter().map(|e| e.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&app), vec!["Gaussian Blur", "Vignette"]);
    let mods = ame_ui::event::KeyModifiers { control: true, shift: true, ..Default::default() };
    assert!(app.on_shortcut("ArrowUp", mods));
    assert_eq!(names(&app), vec!["Vignette", "Gaussian Blur"]);
    assert_eq!(app.asset_status, "エフェクトを上へ移動: Vignette");
    assert_eq!(app.history.undo_action_name(), Some("エフェクト順を変更"));
    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.on_shortcut("ArrowDown", mods));
    assert_eq!(names(&app), vec!["Gaussian Blur", "Vignette"]);
    assert_eq!(app.asset_status, "Moved effect down: Vignette");
    drop(guard);
}

#[test]
fn effect_parameter_keyframe_coaches_and_names_history() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    app.current_frame = 12;
    let layer_id = app.selected_layer_id.clone().unwrap();
    let effect_id = app.project_model.active_composition().layers.iter()
        .find(|l| l.id == layer_id).unwrap().effects[0].id.clone();
    app.selected_effect_id = Some(effect_id);
    app.keyframe_selected_effect_parameter("blur_radius");
    assert_eq!(app.asset_status, "エフェクトにキーフレームを追加: Gaussian Blur · 半径");
    assert_eq!(app.history.undo_action_name(), Some("FX キーフレーム"));
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.current_frame = 20;
    app.keyframe_selected_effect_parameter("blur_radius");
    assert_eq!(app.asset_status, "Added effect keyframe: Gaussian Blur · Radius");
    assert_eq!(app.history.undo_action_name(), Some("FX Keyframe"));
    drop(guard);
}

#[test]
fn add_and_remove_effect_coach_and_name_history() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert_eq!(app.asset_status, "エフェクトを追加しました: Gaussian Blur");
    assert_eq!(app.history.undo_action_name(), Some("FX を追加"));
    invoke(&mut app, "remove_effect", None);
    assert_eq!(app.asset_status, "エフェクトを削除しました: Gaussian Blur");
    assert_eq!(app.history.undo_action_name(), Some("FX を削除"));
    crate::ame_studio_rust_i18n::set_active_locale("en");
    invoke(&mut app, "add_vignette", None);
    assert_eq!(app.asset_status, "Added effect: Vignette");
    assert_eq!(app.history.undo_action_name(), Some("Add Effect"));
    invoke(&mut app, "remove_effect", None);
    assert_eq!(app.asset_status, "Removed effect: Vignette");
    assert_eq!(app.history.undo_action_name(), Some("Remove Effect"));
    drop(guard);
}

#[test]
fn effect_parameter_edit_coaches_and_names_history() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert!(app.handle_effect_action(
        "effect_parameter_changed",
        Some(ActionValue::Text("24".to_owned())),
        Some("blur_radius".to_owned()),
    ));
    assert_eq!(app.asset_status, "エフェクトパラメータを変更: Gaussian Blur · 半径");
    assert_eq!(app.history.undo_action_name(), Some("FX パラメータ"));
    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_effect_action(
        "effect_parameter_changed",
        Some(ActionValue::Text("36".to_owned())),
        Some("blur_radius".to_owned()),
    ));
    assert_eq!(app.asset_status, "Changed effect parameter: Gaussian Blur · Radius");
    assert_eq!(app.history.undo_action_name(), Some("FX Parameter"));
    drop(guard);
}

#[test]
fn toggle_single_effect_coaches_and_names_history() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert!(app.handle_effect_action("toggle_effect", None, None));
    assert_eq!(app.asset_status, "エフェクトをオフにしました: Gaussian Blur");
    assert_eq!(app.history.undo_action_name(), Some("FX 切り替え"));
    assert!(app.handle_effect_action("toggle_effect", None, None));
    assert_eq!(app.asset_status, "エフェクトをオンにしました: Gaussian Blur");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_effect_action("toggle_effect", None, None));
    assert_eq!(app.asset_status, "Disabled effect: Gaussian Blur");
    assert_eq!(app.history.undo_action_name(), Some("FX Toggle"));
    assert!(app.handle_effect_action("toggle_effect", None, None));
    assert_eq!(app.asset_status, "Enabled effect: Gaussian Blur");
    drop(guard);
}

#[test]
fn effect_copy_duplicate_paste_clear_coach_and_name_history() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_gaussian_blur", None);
    assert!(app.handle_effect_action("copy_selected_effect", None, None));
    assert_eq!(app.asset_status, "エフェクトをコピーしました: Gaussian Blur");
    assert!(app.handle_effect_action("duplicate_selected_effect", None, None));
    assert_eq!(app.asset_status, "エフェクトを複製しました: Gaussian Blur");
    assert_eq!(app.history.undo_action_name(), Some("FX を複製"));
    assert!(app.handle_effect_action("paste_effect_to_layer", None, None));
    assert_eq!(app.asset_status, "エフェクトを貼り付けました: Gaussian Blur");
    assert_eq!(app.history.undo_action_name(), Some("FX を貼り付け"));
    invoke(&mut app, "clear_selected_layer_effects", None);
    assert_eq!(app.asset_status, "レイヤーのエフェクトを3件削除しました");
    assert_eq!(app.history.undo_action_name(), Some("FX を全削除"));

    crate::ame_studio_rust_i18n::set_active_locale("en");
    invoke(&mut app, "add_vignette", None);
    assert!(app.handle_effect_action("copy_selected_effect", None, None));
    assert_eq!(app.asset_status, "Copied effect: Vignette");
    assert!(app.handle_effect_action("duplicate_selected_effect", None, None));
    assert_eq!(app.asset_status, "Duplicated effect: Vignette");
    assert_eq!(app.history.undo_action_name(), Some("Duplicate Effect"));
    invoke(&mut app, "clear_selected_layer_effects", None);
    assert_eq!(app.asset_status, "Removed 2 effects from layer");
    assert_eq!(app.history.undo_action_name(), Some("Clear Effects"));
    drop(guard);
}

#[test]
fn effect_color_and_reset_wheels_name_history_and_coach() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    invoke(&mut app, "add_solid_layer", None);
    invoke(&mut app, "add_color_tint", None);
    assert!(app.handle_effect_action(
        "effect_color_changed",
        Some(ActionValue::Text("#ff0000".to_owned())),
        None,
    ));
    assert_eq!(app.history.undo_action_name(), Some("FX カラー"));
    app.reset_color_wheels();
    assert_eq!(app.asset_status, "カラーホイールをリセットしました");
    assert_eq!(app.history.undo_action_name(), Some("カラーホイールをリセット"));
    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.apply_color_wheel_values(0.2, 1.3, 0.9, 8.0));
    app.mark_project_changed();
    app.reset_color_wheels();
    assert_eq!(app.asset_status, "Reset color wheels to neutral");
    assert_eq!(app.history.undo_action_name(), Some("Reset Color Wheels"));
    drop(guard);
}

#[test]
fn escape_cancels_timeline_clip_drag_and_restores_project() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::{KeyModifiers, PointerButton};
    use kagari_vfx::core::timeline::LayerType;
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;
    {
        let comp = app.project_model.active_composition_mut();
        comp.duration_frames = 300;
        comp.layers.clear();
        let mut l1 = kagari_vfx::core::timeline::Layer::new(
            "l1".to_owned(),
            "Clip A".to_owned(),
            LayerType::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            },
            300,
        );
        l1.in_frame = 20;
        l1.out_frame = 100;
        comp.layers.push(l1);
    }
    app.selected_layer_id = Some("l1".to_owned());
    app.mark_project_changed();
    // Settle derived project items before the drag so binding sync does not
    // mark the project dirty during the gesture.
    app.sync_bindings_logged();
    app.project_is_dirty = false;
    app.save_status.clear();
    let ev = |phase, x, y| CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Down, 120.0, 30.0)));
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Moved, 180.0, 30.0)));
    assert_ne!(app.project_model.active_composition().layers[0].in_frame, 20);
    assert!(app.history_interaction_snapshot.is_some());
    assert!(app.has_active_pointer_drag());
    assert!(app.handle_global_key("escape", KeyModifiers::default()));
    assert!(!app.has_active_pointer_drag());
    assert!(app.history_interaction_snapshot.is_none());
    let layer = &app.project_model.active_composition().layers[0];
    assert_eq!((layer.in_frame, layer.out_frame), (20, 100));
    assert_eq!(app.asset_status, "ドラッグをキャンセルしました");
    assert!(!app.project_is_dirty);
    assert!(app.save_status.is_empty());
    // Pointer events left over from the interrupted gesture must be inert.
    let _ = app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Moved, 260.0, 30.0));
    let layer = &app.project_model.active_composition().layers[0];
    assert_eq!((layer.in_frame, layer.out_frame), (20, 100));
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Up, 260.0, 30.0)));
    assert_eq!(app.asset_status, "ドラッグをキャンセルしました");
    // With no drag active, Escape still falls through to clearing selection.
    app.align_selected_layer_ids.insert("l1".to_owned());
    assert!(app.handle_global_key("escape", KeyModifiers::default()));
    assert!(app.align_selected_layer_ids.is_empty());
    // The same gesture cancelled in English reports the glossed status.
    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Down, 120.0, 30.0)));
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Moved, 180.0, 30.0)));
    assert!(app.handle_global_key("escape", KeyModifiers::default()));
    assert_eq!(app.asset_status, "Cancelled the drag");
    drop(guard);
}

#[test]
fn escape_cancels_timeline_scrub_and_restores_playhead() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::{KeyModifiers, PointerButton};
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_zoom = 1.0;
    app.timeline_vertical_scroll = 0.0;
    {
        let comp = app.project_model.active_composition_mut();
        comp.duration_frames = 300;
        comp.layers.clear();
    }
    app.current_frame = 12;
    app.current_time = format_timecode(12, app.project_fps);
    let ev = |phase, x, y| CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Down, 300.0, 60.0)));
    assert!(app.timeline_scrubbing);
    assert_ne!(app.current_frame, 12);
    assert_eq!(app.ui.binding("scrub_active"), Some(&Value::Bool(true)));
    assert!(app.handle_global_key("escape", KeyModifiers::default()));
    assert!(!app.timeline_scrubbing);
    assert_eq!(app.current_frame, 12);
    assert_eq!(app.current_time, format_timecode(12, app.project_fps));
    assert_eq!(app.ui.binding("scrub_active"), Some(&Value::Bool(false)));
    assert_eq!(app.asset_status, "ドラッグをキャンセルしました");
    // The trailing Up must not re-commit or change the restored frame.
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Up, 300.0, 60.0)));
    assert_eq!(app.current_frame, 12);
    drop(guard);
}

#[test]
fn escape_cancels_work_area_drag_and_restores_range() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::{KeyModifiers, PointerButton};
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_zoom = 1.0;
    app.timeline_vertical_scroll = 0.0;
    {
        let comp = app.project_model.active_composition_mut();
        comp.duration_frames = 300;
        comp.layers.clear();
    }
    app.playback_range = Some((20, 120));
    let ev = |phase, x, y| CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };
    // Start handle sits at frame 20 on a 300-frame / 600px timeline -> x = 40.
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Down, 40.0, 6.0)));
    assert!(app.timeline_work_area_drag.is_some());
    assert!(app.handle_timeline_canvas_pointer(ev(CanvasPointerPhase::Moved, 100.0, 6.0)));
    assert_eq!(app.playback_range, Some((50, 120)));
    assert!(app.handle_global_key("escape", KeyModifiers::default()));
    assert!(app.timeline_work_area_drag.is_none());
    assert_eq!(app.playback_range, Some((20, 120)));
    assert_eq!(
        app.ui.binding("work_area_start_frame"),
        Some(&Value::String("20".to_owned()))
    );
    assert_eq!(
        app.ui.binding("work_area_end_frame"),
        Some(&Value::String("120".to_owned()))
    );
    assert_eq!(app.asset_status, "ドラッグをキャンセルしました");
    drop(guard);
}
