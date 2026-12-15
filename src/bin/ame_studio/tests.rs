use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn invoke(app: &mut KagariStudio, name: &str, value: Option<ActionValue>) {
        app.handle_action(HostAction {
            name: name.to_owned(),
            value,
            target: None,
        })
        .unwrap();
    }

    #[path = "ae_comp_and_work_area.rs"]
    mod ae_comp_and_work_area;
    #[path = "ae_keyframe_clipboard_and_range.rs"]
    mod ae_keyframe_clipboard_and_range;
    #[path = "ae_text_and_effects_presets.rs"]
    mod ae_text_and_effects_presets;
    #[path = "ae_time_and_selection.rs"]
    mod ae_time_and_selection;
    #[path = "ae_timeline_assistants.rs"]
    mod ae_timeline_assistants;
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
    #[path = "effect_graph_color_labels.rs"]
    mod effect_graph_color_labels;
    #[cfg(feature = "studio-bench")]
    #[path = "frame_bench.rs"]
    mod frame_bench;
    #[path = "gizmos_and_text.rs"]
    mod gizmos_and_text;
    #[path = "graph_and_mask_tools.rs"]
    mod graph_and_mask_tools;
    #[path = "graph_keyframe_buttons.rs"]
    mod graph_keyframe_buttons;
    #[path = "graph_navigation_tracker.rs"]
    mod graph_navigation_tracker;
    #[path = "harness_interactions.rs"]
    mod harness_interactions;
    #[path = "harness_visual_feedback.rs"]
    mod harness_visual_feedback;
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
    #[path = "shortcut_search.rs"]
    mod shortcut_search;
    #[path = "ui_render.rs"]
    mod ui_render;
    #[path = "ui_render_e2e.rs"]
    mod ui_render_e2e;
    #[path = "vertical_and_multi_drag.rs"]
    mod vertical_and_multi_drag;
}
