use super::*;

#[test]
fn timeline_property_filter_p_a_s_r_t_u_works() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    let id0 = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.opacity =
            Animatable::new_animated(vec![Keyframe::new(10, 0.0, InterpolationType::Linear)]);
        comp.layers[0].transform.rotation =
            Animatable::new_animated(vec![Keyframe::new(20, 90.0, InterpolationType::Linear)]);
        comp.layers[0].id.clone()
    };

    app.selected_layer_id = Some(id0.clone());
    // Solo Position (P): expands layer0, shows 1 property row (Position), syncs GraphChannel::PositionX
    invoke(&mut app, "timeline_solo_prop_position", None);
    let rows = build_timeline_display_rows_filtered(
        &app.timeline_layers(),
        &app.expanded_timeline_layers,
        app.timeline_prop_filter,
    );
    assert_eq!(rows.len(), 2); // 1 Layer + 1 Property
    assert_eq!(app.graph_channel, GraphChannel::PositionX);

    // Pressing P again collapses layer0 and resets filter to All
    invoke(&mut app, "timeline_solo_prop_position", None);
    assert!(!app.expanded_timeline_layers.contains(&id0));
    assert_eq!(app.timeline_prop_filter, TimelinePropFilter::All);

    // AnimatedOnly (U): expands layer0, shows only Rotation and Opacity (2 property rows)
    invoke(&mut app, "timeline_filter_animated", None);
    let rows = build_timeline_display_rows_filtered(
        &app.timeline_layers(),
        &app.expanded_timeline_layers,
        app.timeline_prop_filter,
    );
    assert_eq!(rows.len(), 3); // 1 Layer + 2 animated Properties

    // Show All: shows all 5 transform property rows
    invoke(&mut app, "timeline_filter_all", None);
    let rows = build_timeline_display_rows_filtered(
        &app.timeline_layers(),
        &app.expanded_timeline_layers,
        app.timeline_prop_filter,
    );
    assert_eq!(rows.len(), 6); // 1 Layer + 5 Properties
}

#[test]
fn pro_editor_shortcuts_mask_modes_and_status_filters_work() {
    use ame_ui::event::KeyModifiers;
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::mask::{Mask, MaskMode};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].masks.push(Mask::new_rect(
            "m0".to_owned(),
            "Mask 0".to_owned(),
            0.0,
            0.0,
            50.0,
            50.0,
        ));
        comp.layers[0].transform.opacity =
            Animatable::new_animated(vec![Keyframe::new(20, 50.0, InterpolationType::Linear)]);
        comp.layers[1].visible = false;
        comp.layers[2].solo = true;
        comp.layers[2].locked = true;
        (
            comp.layers[0].id.clone(),
            comp.layers[1].id.clone(),
            comp.layers[2].id.clone(),
        )
    };

    // Shortcuts: a -> Anchor, s -> Scale, Shift+R -> Rotation, Shift+T -> Opacity
    app.selected_layer_id = Some(id0.clone());
    assert!(app.on_shortcut("a", KeyModifiers::default()));
    assert_eq!(
        app.timeline_prop_filter,
        TimelinePropFilter::Single(TimelinePropKind::Anchor)
    );
    assert!(app.on_shortcut("s", KeyModifiers::default()));
    assert_eq!(
        app.timeline_prop_filter,
        TimelinePropFilter::Single(TimelinePropKind::Scale)
    );
    let shift_only = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_shortcut("r", shift_only));
    assert_eq!(
        app.timeline_prop_filter,
        TimelinePropFilter::Single(TimelinePropKind::Rotation)
    );
    assert!(app.on_shortcut("t", shift_only));
    assert_eq!(
        app.timeline_prop_filter,
        TimelinePropFilter::Single(TimelinePropKind::Opacity)
    );

    // Alt+Shift+ArrowRight nudges selected keyframe (20 -> 21)
    app.selected_keyframe_frames = [(id0.clone(), 20)].into_iter().collect();
    let alt_shift = KeyModifiers {
        alt: true,
        shift: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_shortcut("arrowright", alt_shift));
    assert!(app.selected_keyframe_frames.contains(&(id0, 21)));

    // Mask modes: Subtract -> Intersect -> Add
    invoke(&mut app, "set_all_masks_subtract", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].masks[0].mode,
        MaskMode::Subtract
    );
    invoke(&mut app, "set_all_masks_intersect", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].masks[0].mode,
        MaskMode::Intersect
    );
    invoke(&mut app, "set_all_masks_add", None);
    assert_eq!(
        app.project_model.active_composition().layers[0].masks[0].mode,
        MaskMode::Add
    );

    // Status filters: hidden -> id1, solo -> id2, locked -> id2
    invoke(&mut app, "select_hidden_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id1].into_iter().collect());
    invoke(&mut app, "select_solo_layers", None);
    assert_eq!(
        app.align_selected_layer_ids,
        [id2.clone()].into_iter().collect()
    );
    invoke(&mut app, "select_locked_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id2].into_iter().collect());
}

#[test]
fn timeline_zoom_shortcuts_unlock_show_selected_and_type_filters_work() {
    use ame_ui::event::KeyModifiers;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1, id2) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].is_adjustment_layer = true;
        comp.layers[0].locked = true;
        comp.layers[0].visible = false;
        comp.layers[1].is_guide_layer = true;
        comp.layers[2].enable_time_remapping();
        (
            comp.layers[0].id.clone(),
            comp.layers[1].id.clone(),
            comp.layers[2].id.clone(),
        )
    };

    // Timeline zoom shortcuts (= / - / fit)
    app.timeline_zoom = 1.0;
    assert!(app.on_shortcut("=", KeyModifiers::default()));
    assert!(app.timeline_zoom > 1.0);
    let zoomed = app.timeline_zoom;
    assert!(app.on_shortcut("-", KeyModifiers::default()));
    assert!(app.timeline_zoom < zoomed);
    app.timeline_zoom = 4.0;
    invoke(&mut app, "zoom_timeline_fit", None);
    assert!((app.timeline_zoom - 1.0).abs() < 1e-6);

    // Unlock & Show selected layers
    app.align_selected_layer_ids = [id0.clone()].into_iter().collect();
    invoke(&mut app, "unlock_selected_layers", None);
    invoke(&mut app, "show_selected_layers", None);
    assert!(!app.project_model.active_composition().layers[0].locked);
    assert!(app.project_model.active_composition().layers[0].visible);

    // Filter selections: adjustment -> id0, guide -> id1, time-remapped -> id2
    invoke(&mut app, "select_adjustment_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id0].into_iter().collect());
    invoke(&mut app, "select_guide_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id1].into_iter().collect());
    invoke(&mut app, "select_time_remapped_layers", None);
    assert_eq!(app.align_selected_layer_ids, [id2].into_iter().collect());
}

#[test]
fn batch_solo_mute_extend_to_comp_and_align_out_to_playhead_work() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    invoke(&mut app, "add_shape_layer", None);
    invoke(&mut app, "add_shape_layer", None);
    let (id0, id1) = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 10;
        comp.layers[0].out_frame = 30;
        comp.layers[1].in_frame = 20;
        comp.layers[1].out_frame = 50;
        (comp.layers[0].id.clone(), comp.layers[1].id.clone())
    };

    app.selected_layer_id = Some(id0.clone());
    app.align_selected_layer_ids = [id0, id1].into_iter().collect();

    // Batch solo & unsolo
    invoke(&mut app, "solo_selected_layers_batch", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| l.solo));
    invoke(&mut app, "unsolo_selected_layers", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| !l.solo));

    // Batch mute & unmute
    invoke(&mut app, "mute_selected_layers", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| l.audio_muted));
    invoke(&mut app, "unmute_selected_layers", None);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| !l.audio_muted));

    // Align out points to playhead (frame 60 -> [40, 60] and [30, 60])
    app.current_frame = 60;
    invoke(&mut app, "align_layers_out_to_playhead", None);
    {
        let comp = app.project_model.active_composition();
        assert_eq!(
            (comp.layers[0].in_frame, comp.layers[0].out_frame),
            (40, 60)
        );
        assert_eq!(
            (comp.layers[1].in_frame, comp.layers[1].out_frame),
            (30, 60)
        );
    }

    // Extend selected layers to full comp [0, 100]
    invoke(&mut app, "expand_selected_layers_to_comp", None);
    let comp = app.project_model.active_composition();
    assert_eq!(
        (comp.layers[0].in_frame, comp.layers[0].out_frame),
        (0, 100)
    );
    assert_eq!(
        (comp.layers[1].in_frame, comp.layers[1].out_frame),
        (0, 100)
    );
}

#[test]
fn ameui_117_shortcut_repeat_and_modifiers_changed_work() {
    use ame_ui::app::App;
    use ame_ui::event::KeyModifiers;
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 100;
    invoke(&mut app, "add_shape_layer", None);
    let id0 = {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].transform.opacity =
            Animatable::new_animated(vec![Keyframe::new(10, 0.0, InterpolationType::Linear)]);
        comp.layers[0].id.clone()
    };

    // Repeat frame step forward
    app.current_frame = 5;
    assert!(app.on_shortcut_repeat("arrowright", KeyModifiers::default()));
    assert_eq!(app.current_frame, 6);

    // Repeat Alt+Shift+ArrowRight nudges selected keyframes
    app.selected_keyframe_frames = [(id0.clone(), 10)].into_iter().collect();
    let alt_shift = KeyModifiers {
        alt: true,
        shift: true,
        ..KeyModifiers::default()
    };
    assert!(app.on_shortcut_repeat("arrowright", alt_shift));
    assert!(app.selected_keyframe_frames.contains(&(id0.clone(), 11)));

    // User remaps a repeated editor command; held-key events follow the same mapping.
    app.shortcut_preset = "custom".to_owned();
    app.custom_shortcuts.insert(
        "nudge_selected_keyframes_right_1f".to_owned(),
        "Alt+Shift+E".to_owned(),
    );
    assert!(app.on_shortcut_repeat("e", alt_shift));
    assert!(app.selected_keyframe_frames.contains(&(id0, 12)));

    // Repeat zoom in (=)
    app.timeline_zoom = 1.0;
    assert!(app.on_shortcut_repeat("=", KeyModifiers::default()));
    assert!(app.timeline_zoom > 1.0);

    // Modifiers changed triggers redraw in Editor
    assert!(app.on_modifiers_changed(KeyModifiers {
        alt: true,
        ..KeyModifiers::default()
    }));
}

#[test]
fn test_native_menus_dynamic_state_and_dispatch() {
    let mut app = KagariStudio::new().expect("studio should initialize");
    app.screen = Screen::Editor;
    app.selected_layer_id = None;

    let menus_no_layer = app.build_native_menus();
    let titles: Vec<&str> = menus_no_layer.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["File", "Edit", "Layer", "Animation", "Timeline", "View"]
    );

    // Without a selected layer, layer-dependent items are disabled.
    let edit_menu = &menus_no_layer[1];
    let dup = edit_menu
        .items
        .iter()
        .find(|i| i.id == "duplicate_selected_layer")
        .expect("duplicate_selected_layer item");
    assert!(!dup.enabled);
    assert!(dup.shortcut.is_some());

    // Add a layer and verify switches/tools/filters reflect live state & dispatch works.
    invoke(&mut app, "add_shape_layer", None);
    assert!(app.selected_layer_id.is_some());

    app.handle_native_menu_action("toggle_selected_layer_3d");
    app.handle_native_menu_action("toggle_comp_shy_switch");
    app.handle_native_menu_action("timeline_solo_prop_position");
    app.handle_native_menu_action("tool_pen");

    let menus_with_layer = app.build_native_menus();
    let layer_switches = menus_with_layer[2]
        .items
        .iter()
        .find(|i| i.label == "Switches")
        .expect("Switches submenu");
    let item_3d = layer_switches
        .submenu
        .iter()
        .find(|i| i.id == "toggle_selected_layer_3d")
        .expect("3D Layer item");
    assert_eq!(item_3d.checked, Some(true));

    let shy_item = menus_with_layer[4]
        .items
        .iter()
        .find(|i| i.id == "toggle_comp_shy_switch")
        .expect("Hide Shy Layers item");
    assert_eq!(shy_item.checked, Some(true));

    let prop_filter = menus_with_layer[4]
        .items
        .iter()
        .find(|i| i.label == "Timeline Property Filter")
        .expect("Timeline Property Filter submenu");
    let pos_item = prop_filter
        .submenu
        .iter()
        .find(|i| i.id == "timeline_solo_prop_position")
        .expect("Position item");
    assert_eq!(pos_item.checked, Some(true));

    let tools_sub = menus_with_layer[5]
        .items
        .iter()
        .find(|i| i.label == "Tools")
        .expect("Tools submenu");
    let pen_item = tools_sub
        .submenu
        .iter()
        .find(|i| i.id == "tool_pen")
        .expect("Pen tool item");
    assert_eq!(pen_item.checked, Some(true));
}
