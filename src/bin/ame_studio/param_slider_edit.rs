use super::*;

impl KagariStudio {
    /// Begin (or continue) a slider drag transaction. Every slider tick calls
    /// this before mutating the project so `mark_project_changed()` sees an
    /// active interaction and coalesces the whole drag into one undo step.
    pub(crate) fn begin_param_slider_edit(&mut self, action_name: &str) {
        self.param_slider_last_at = Some(std::time::Instant::now());
        self.param_slider_action = action_name.to_owned();
    }

    /// Finalize a pending slider drag as one named undo step.
    pub(crate) fn settle_param_slider_edit(&mut self) {
        if self.param_slider_last_at.take().is_none() {
            return;
        }
        let action = self.param_slider_action.clone();
        self.finish_history_interaction(&action);
        self.request_ui_redraw();
    }

    /// AME `ColorPicker` emits its `Text` action on every pointer move, just
    /// like `Slider` emits `Number`. Fold the whole drag into one undo step.
    pub(crate) fn begin_color_picker_edit(&mut self, action: &str, value: &str) {
        if let Some(label) = color_picker_edit_label(action, value) {
            self.begin_param_slider_edit(label);
        }
    }
}

pub(crate) fn color_picker_edit_label(action: &str, value: &str) -> Option<&'static str> {
    if !is_hex_color_text(value) {
        return None;
    }
    match action {
        "effect_color_changed" | "effect_color_parameter_changed" => Some("FX カラー"),
        "layer_style_parameter_changed" => Some("レイヤースタイル"),
        "selected_light_color_changed" => Some("ライトカラーを変更"),
        "solid_color_changed" => Some("ソリッドカラーを変更"),
        "shape_color_changed"
        | "shape_gradient_start_color_changed"
        | "shape_gradient_end_color_changed"
        | "shape_stroke_color_changed" => Some("シェイプカラーを変更"),
        _ => None,
    }
}

fn is_hex_color_text(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}
