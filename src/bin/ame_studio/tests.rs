use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn invoke(app: &mut AfterEffectsStudio, name: &str, value: Option<ActionValue>) {
        app.handle_action(HostAction {
            name: name.to_owned(),
            value,
            target: None,
        })
        .unwrap();
    }

    #[path = "ameui_reload.rs"]
    mod ameui_reload;
    #[path = "camera_projects.rs"]
    mod camera_projects;
    #[path = "canvas_a11y_and_dock.rs"]
    mod canvas_a11y_and_dock;
    #[path = "canvas_navigation.rs"]
    mod canvas_navigation;
    #[path = "color_grading.rs"]
    mod color_grading;
    #[path = "gizmos_and_text.rs"]
    mod gizmos_and_text;
    #[path = "graph_and_mask_tools.rs"]
    mod graph_and_mask_tools;
    #[path = "graph_navigation_tracker.rs"]
    mod graph_navigation_tracker;
    #[path = "ime_repro.rs"]
    mod ime_repro;
    #[path = "playback_actions.rs"]
    mod playback_actions;
    #[path = "preview_cache.rs"]
    mod preview_cache;
    #[path = "roto_brush.rs"]
    mod roto_brush;
    #[path = "scene_3d_project.rs"]
    mod scene_3d_project;
    #[path = "ui_render.rs"]
    mod ui_render;
    #[path = "ui_render_e2e.rs"]
    mod ui_render_e2e;
    #[path = "vertical_and_multi_drag.rs"]
    mod vertical_and_multi_drag;
}
