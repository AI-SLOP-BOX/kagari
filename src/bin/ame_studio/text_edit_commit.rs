use super::*;

impl KagariStudio {
    /// Begin (or continue) a text-field edit transaction. Every keystroke in
    /// the same field calls this before mutating the project so
    /// `mark_project_changed()` sees an active interaction and coalesces the
    /// whole edit into one undo step instead of one per character.
    pub(crate) fn begin_text_edit(&mut self, source_action: &str, action_name: &'static str) {
        if self.text_edit_last_at.is_some() && self.text_edit_source != source_action {
            self.settle_text_edit();
        }
        self.text_edit_last_at = Some(std::time::Instant::now());
        self.text_edit_action = action_name;
        self.text_edit_source.clear();
        self.text_edit_source.push_str(source_action);
    }

    /// Finalize a pending text edit as one named undo step.
    pub(crate) fn settle_text_edit(&mut self) {
        if self.text_edit_last_at.take().is_none() {
            return;
        }
        self.finish_history_interaction(self.text_edit_action);
        self.request_ui_redraw();
    }

    /// Any action other than the one currently being typed ends the pending
    /// text edit first, so unrelated edits never merge into it.
    pub(crate) fn settle_text_edit_before(&mut self, next_action: &str) {
        if self.text_edit_last_at.is_some() && self.text_edit_source != next_action {
            self.settle_text_edit();
        }
    }
}
