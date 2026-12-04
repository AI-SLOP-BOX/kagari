use super::*;
use ame_ui::app::{App, CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};

fn mouse_event(
    phase: CanvasPointerPhase,
    x: f64,
    y: f64,
    click_count: u32,
    modifiers: KeyModifiers,
) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers,
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

#[test]
fn canvas_accessibility_items_and_dock_rearrangement_work() {
    let mut app = AfterEffectsStudio::new().unwrap();
    app.viewport_mapping = Some((0.0, 0.0, 1.0, 1.0));
    app.timeline_width = 800.0;
    invoke(&mut app, "add_shape_layer", None);
    let shape_id = app.selected_layer_id.clone().unwrap();

    let vp_items = app.canvas_accessibility_items("kagari.viewport");
    assert!(
        vp_items
            .iter()
            .any(|item| item.action.as_deref() == Some(&format!("select_layer_id:{shape_id}"))),
        "viewport accessibility items should expose select_layer_id action"
    );
    assert!(
        vp_items
            .iter()
            .any(|item| item.label.contains("Rotation") && item.action.is_some()),
        "selected layer should expose interactive rotation handle item"
    );

    let tl_items = app.canvas_accessibility_items("kagari.timeline");
    assert!(
        tl_items
            .iter()
            .any(|item| item.action.as_deref() == Some(&format!("select_layer_id:{shape_id}"))),
        "timeline accessibility items should expose select_layer_id action"
    );

    let gizmo = {
        let comp = app.project_model.active_composition();
        let layer = comp.layers.iter().find(|l| l.id == shape_id).unwrap();
        compute_layer_screen_gizmo(comp, layer, app.current_frame, (0.0, 0.0, 1.0, 1.0))
    };
    assert!(app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Moved,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            0,
            KeyModifiers::default(),
        ),
    ));
    let hovered_items = app.canvas_accessibility_items("kagari.viewport");
    assert!(
        hovered_items.iter().any(|item| {
            item.label.contains("Rotation")
                && item
                    .tooltip
                    .as_deref()
                    .is_some_and(|tip| tip.starts_with("Rotation "))
        }),
        "hovering rotation handle should keep a tooltip-bearing Rotation accessibility item"
    );
    assert_eq!(
        app.viewport_hover_pos,
        Some([gizmo.rotation_handle.0, gizmo.rotation_handle.1]),
        "hover position should follow the rotation handle after a Moved event"
    );
    assert!(!app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Leave,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            0,
            KeyModifiers::default(),
        ),
    ));
    assert_eq!(app.viewport_hover_pos, None, "Leave should clear hover");
    assert!(!app.on_canvas_pointer_event(
        "kagari.viewport",
        mouse_event(
            CanvasPointerPhase::Enter,
            gizmo.rotation_handle.0,
            gizmo.rotation_handle.1,
            0,
            KeyModifiers::default(),
        ),
    ));
    assert_eq!(
        app.viewport_hover_pos,
        Some([gizmo.rotation_handle.0, gizmo.rotation_handle.1]),
        "Enter should restore hover without starting a drag"
    );

    app.selected_layer_id = None;
    invoke(&mut app, &format!("select_layer_id:{shape_id}"), None);
    assert_eq!(app.selected_layer_id.as_deref(), Some(shape_id.as_str()));

    assert!(!app.dock_swap_sides);
    assert!(!app.dock_timeline_top);
    assert_eq!(app.dock_left_panel, "project");
    assert_eq!(app.dock_right_panel, "properties");
    invoke(&mut app, "dock_toggle_swap_sides", None);
    assert!(app.dock_swap_sides);
    invoke(&mut app, "dock_toggle_timeline_top", None);
    assert!(app.dock_timeline_top);
    invoke(&mut app, "dock_left_scene", None);
    assert_eq!(app.dock_left_panel, "scene");
    invoke(&mut app, "dock_right_effects", None);
    assert_eq!(app.dock_right_panel, "effects");
    invoke(&mut app, "dock_right_color", None);
    assert_eq!(app.dock_right_panel, "color");
    invoke(&mut app, "dock_reset_layout", None);
    assert!(!app.dock_swap_sides);
    assert!(!app.dock_timeline_top);
    assert_eq!(app.dock_left_panel, "project");
    assert_eq!(app.dock_right_panel, "properties");
}
