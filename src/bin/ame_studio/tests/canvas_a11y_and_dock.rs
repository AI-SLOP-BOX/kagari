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
    let mut app = KagariStudio::new().unwrap();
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

#[test]
fn viewport_guides_cache_shortcuts_and_node_presets_work() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;

    assert!(!app.thirds_guide_visible);
    invoke(&mut app, "toggle_thirds_guide", None);
    assert!(app.thirds_guide_visible);

    assert!(!app.checkerboard_visible);
    invoke(&mut app, "toggle_checkerboard", None);
    assert!(app.checkerboard_visible);

    invoke(&mut app, "composition_zoom_50", None);
    assert_eq!(app.zoom, "50%");
    invoke(&mut app, "composition_zoom_200", None);
    assert_eq!(app.zoom, "200%");

    let before_rev = app.preview_revision;
    invoke(&mut app, "purge_ram_cache", None);
    assert!(app.preview_revision > before_rev);
    assert_eq!(app.ram_cache_status_label(), "RAM 0%");

    let base_nodes = app.compositor_graph.nodes.len();
    invoke(&mut app, "node_graph_preset_key_grade", None);
    assert_eq!(app.compositor_graph.nodes.len(), base_nodes + 2);
    invoke(&mut app, "node_graph_preset_cinematic_glow", None);
    assert_eq!(app.compositor_graph.nodes.len(), base_nodes + 4);

    assert!(app.handle_global_key(
        "5",
        KeyModifiers {
            alt: true,
            ..Default::default()
        },
    ));
    assert_eq!(app.workspace, Workspace::Color);

    assert!(app.handle_global_key(
        "1",
        KeyModifiers {
            alt: true,
            ..Default::default()
        },
    ));
    assert_eq!(app.workspace, Workspace::Default);

    assert!(app.handle_global_key(
        "l",
        KeyModifiers {
            shift: true,
            ..Default::default()
        },
    ));
    assert!(app.shuttle_speed > 0.0);
    assert!(app.handle_global_key(
        "k",
        KeyModifiers {
            shift: true,
            ..Default::default()
        },
    ));
    assert_eq!(app.shuttle_speed, 0.0);

    invoke(&mut app, "toggle_timeline_nle_mode", None);
    assert!(app.timeline_nle_mode);
    invoke(&mut app, "add_solid_layer", None);
    let first_id = app.selected_layer_id.clone().unwrap();
    invoke(&mut app, "add_solid_layer", None);
    let second_id = app.selected_layer_id.clone().unwrap();
    {
        let comp = app.project_model.active_composition_mut();
        let l1 = comp.layers.iter_mut().find(|l| l.id == first_id).unwrap();
        l1.in_frame = 0;
        l1.out_frame = 60;
        let l2 = comp.layers.iter_mut().find(|l| l.id == second_id).unwrap();
        l2.in_frame = 60;
        l2.out_frame = 120;
    }
    app.selected_layer_id = Some(first_id.clone());
    invoke(&mut app, "apply_cross_dissolve_15f", None);
    let comp = app.project_model.active_composition();
    let l1 = comp.layers.iter().find(|l| l.id == first_id).unwrap();
    let l2 = comp.layers.iter().find(|l| l.id == second_id).unwrap();
    assert_eq!(l2.in_frame, 45);
    assert!((l1.transform.opacity.evaluate(60) - 0.0).abs() < 1e-3);
    assert!((l2.transform.opacity.evaluate(45) - 0.0).abs() < 1e-3);
    assert!((l2.transform.opacity.evaluate(60) - 100.0).abs() < 1e-3);

    assert!(app.handle_global_key(
        "7",
        KeyModifiers {
            alt: true,
            ..Default::default()
        },
    ));
    assert_eq!(app.workspace, Workspace::Dock);
    assert!(app.dock_workspace_layout.contains("\"viewer_dock\""));
}
