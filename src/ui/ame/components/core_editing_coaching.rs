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
    assert_eq!(app.asset_status, "Undid last change");
    assert_eq!(app.history.redo_action_name(), Some("Delete Layer"));
    assert_eq!(menu_label(&app, "redo_project"), "Redo Delete Layer");
    assert_eq!(menu_label(&app, "undo_project"), "Undo");

    app.redo_project();
    assert_eq!(app.asset_status, "Redid last change");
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
