use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::timeline::TimelineMarker;

fn marker_event(phase: CanvasPointerPhase, x: f64, click_count: u32) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count,
        x,
        y: 6.0,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

fn setup_comp(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_zoom = 1.0;
    app.timeline_start_frame = 0.0;
    app.timeline_snap_enabled = false;
    app.project_model.active_composition_mut().duration_frames = 300;
    app.project_model.active_composition_mut().markers.clear();
}

#[test]
fn cycling_comp_marker_color_glosses_history_and_restores() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_comp(&mut app);
    app.project_model.active_composition_mut().markers.push(TimelineMarker {
        frame: 60,
        label: "Impact".to_owned(),
        color: crate::ame_studio_marker_colors::MARKER_COLORS[0].1,
    });
    app.selected_marker_frame = Some(60);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;
    let before_action = app.history.undo_action_name().map(str::to_owned);

    assert!(app.handle_timeline_marker_action("cycle_timeline_marker_color", None, None));
    assert_eq!(
        app.project_model.active_composition().markers[0].color,
        crate::ame_studio_marker_colors::MARKER_COLORS[1].1
    );
    assert_eq!(app.history.undo_action_name(), Some("マーカー色を変更"));
    assert_eq!(app.asset_status, "マーカー色を変更しました: シアン");
    assert_eq!(
        app.ui.binding("selected_marker_color_label"),
        Some(&Value::String("● シアン".to_owned()))
    );

    crate::ame_studio_rust_i18n::set_active_locale("en");
    assert!(app.handle_timeline_marker_action("cycle_timeline_marker_color", None, None));
    assert_eq!(app.history.undo_action_name(), Some("Change Marker Color"));
    assert_eq!(app.asset_status, "Changed marker color: Green");
    assert_eq!(
        app.ui.binding("selected_marker_color_label"),
        Some(&Value::String("● Green".to_owned()))
    );

    app.undo_project();
    app.undo_project();
    assert_eq!(
        app.project_model.active_composition().markers[0].color,
        crate::ame_studio_marker_colors::MARKER_COLORS[0].1
    );
    assert_eq!(app.history.undo_action_name().map(str::to_owned), before_action);
    drop(guard);
}

#[test]
fn cycling_layer_marker_color_respects_lock() {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio");
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    setup_comp(&mut app);
    invoke(&mut app, "add_solid_layer", None);
    let layer_id = app.selected_layer_id.clone().expect("layer");
    {
        let comp = app.project_model.active_composition_mut();
        let layer = comp.layers.iter_mut().find(|l| l.id == layer_id).unwrap();
        layer.markers.push(TimelineMarker {
            frame: 42,
            label: "Hit".to_owned(),
            color: crate::ame_studio_marker_colors::MARKER_COLORS[0].1,
        });
    }
    app.selected_layer_marker_frame = Some(42);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;

    assert!(app.handle_timeline_marker_action("cycle_layer_marker_color", None, None));
    assert_eq!(
        app.project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .unwrap()
            .markers[0]
            .color,
        crate::ame_studio_marker_colors::MARKER_COLORS[1].1
    );
    assert_eq!(app.history.undo_action_name(), Some("レイヤーマーカー色を変更"));

    app.project_model.active_composition_mut().layers.iter_mut()
        .find(|l| l.id == layer_id).unwrap().locked = true;
    let before = app.project_model.active_composition().layers.iter()
        .find(|l| l.id == layer_id).unwrap().markers[0].color;
    assert!(app.handle_timeline_marker_action("cycle_layer_marker_color", None, None));
    assert_eq!(
        app.project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .unwrap()
            .markers[0]
            .color,
        before
    );
    drop(guard);
}

#[test]
fn ruler_double_click_adds_composition_marker_at_clicked_frame() {
    let mut app = KagariStudio::new().expect("studio");
    setup_comp(&mut app);
    app.history.commit(app.project_model.clone());
    app.project_is_dirty = false;

    // 300-frame comp over 600px -> x=240 is frame 120.
    assert!(app.handle_timeline_canvas_pointer(marker_event(
        CanvasPointerPhase::Down,
        240.0,
        2,
    )));
    let frames = app.project_model.active_composition().markers.iter()
        .map(|m| m.frame).collect::<Vec<_>>();
    assert_eq!(frames, [120]);
    assert_eq!(app.selected_marker_frame, Some(120));
    assert_eq!(app.current_frame, 120);

    // Double-clicking the same frame selects the existing marker, no duplicate.
    assert!(app.handle_timeline_canvas_pointer(marker_event(
        CanvasPointerPhase::Down,
        240.0,
        2,
    )));
    assert_eq!(app.project_model.active_composition().markers.len(), 1);
}

#[test]
fn playhead_snap_includes_layer_markers() {
    let mut app = KagariStudio::new().expect("studio");
    setup_comp(&mut app);
    app.timeline_snap_enabled = true;
    invoke(&mut app, "add_solid_layer", None);
    let layer_id = app.selected_layer_id.clone().expect("layer");
    app.project_model.active_composition_mut().layers.iter_mut()
        .find(|l| l.id == layer_id).unwrap().markers.push(TimelineMarker {
            frame: 42,
            label: "Hit".to_owned(),
            color: crate::ame_studio_marker_colors::MARKER_COLORS[0].1,
        });
    assert_eq!(app.snap_playhead_frame_to_timeline(44), Some(42));
}
