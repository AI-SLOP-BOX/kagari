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

    #[path = "action_coaching_feedback.rs"]
    mod action_coaching_feedback;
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
    #[path = "canvas_coordinate_offsets.rs"]
    mod canvas_coordinate_offsets;
    #[path = "color_grading.rs"]
    mod color_grading;
    #[path = "timeline_key_journey.rs"]
    mod timeline_key_journey;
    #[path = "timeline_layer_reorder.rs"]
    mod timeline_layer_reorder;
    #[path = "timeline_marker_drag.rs"]
    mod timeline_marker_drag;
    #[path = "effect_drag_reorder.rs"]
    mod effect_drag_reorder;
    #[path = "effect_parameter_filter.rs"]
    mod effect_parameter_filter;
    #[path = "effect_reset_defaults.rs"]
    mod effect_reset_defaults;
    #[path = "param_slider_undo.rs"]
    mod param_slider_undo;
    #[path = "color_picker_undo.rs"]
    mod color_picker_undo;
    #[path = "marker_color_and_ruler.rs"]
    mod marker_color_and_ruler;
    #[path = "timeline_snap_unified.rs"]
    mod timeline_snap_unified;
    #[path = "ame_a11y_labels.rs"]
    mod ame_a11y_labels;
    #[path = "text_animator_parameter_reset.rs"]
    mod text_animator_parameter_reset;
    #[path = "playback_playhead_follow.rs"]
    mod playback_playhead_follow;
    #[path = "ame_bindings_wired.rs"]
    mod ame_bindings_wired;
    #[path = "effect_parameter_defaults.rs"]
    mod effect_parameter_defaults;
    #[path = "effect_parameter_animated_filter.rs"]
    mod effect_parameter_animated_filter;
    #[path = "text_edit_undo.rs"]
    mod text_edit_undo;
    #[path = "layer_rename_modal.rs"]
    mod layer_rename_modal;
    #[path = "effect_rename.rs"]
    mod effect_rename;
    #[path = "viewport_toggle_bindings.rs"]
    mod viewport_toggle_bindings;
    #[path = "core_editing_coaching.rs"]
    mod core_editing_coaching;
    #[path = "ease_side_semantics.rs"]
    mod ease_side_semantics;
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
    #[path = "history_panel.rs"]
    mod history_panel;
    #[path = "ime_repro.rs"]
    mod ime_repro;
    #[path = "layer_selection_scope.rs"]
    mod layer_selection_scope;
    #[path = "playback_actions.rs"]
    mod playback_actions;
    #[path = "preview_cache.rs"]
    mod preview_cache;
    #[path = "real_feel_probe.rs"]
    mod real_feel_probe;
    #[path = "roto_brush.rs"]
    mod roto_brush;
    #[path = "scene_3d_project.rs"]
    mod scene_3d_project;
    #[path = "scene_object_keyframe_easing.rs"]
    mod scene_object_keyframe_easing;
    #[path = "shortcut_search.rs"]
    mod shortcut_search;
    #[path = "ui_render.rs"]
    mod ui_render;
    #[path = "ui_render_e2e.rs"]
    mod ui_render_e2e;
    #[path = "vertical_and_multi_drag.rs"]
    mod vertical_and_multi_drag;
    #[path = "undo_action_labels.rs"]
    mod undo_action_labels;
    #[path = "auto_keyframe.rs"]
    mod auto_keyframe;
    #[path = "vfx_frame_qc.rs"]
    mod vfx_frame_qc;
    #[path = "tactile_feel.rs"]
    mod tactile_feel;
    #[path = "variation_feel.rs"]
    mod variation_feel;
    #[path = "look_feel.rs"]
    mod look_feel;
    #[path = "auto_levels.rs"]
    mod auto_levels;
    #[path = "shot_presets.rs"]
    mod shot_presets;
    #[path = "reference_compare.rs"]
    mod reference_compare;
    #[path = "flip_compare.rs"]
    mod flip_compare;
    #[path = "creative_console.rs"]
    mod creative_console;
    #[path = "first_run_tour.rs"]
    mod first_run_tour;
}
