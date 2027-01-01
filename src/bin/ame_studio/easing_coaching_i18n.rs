//! Coaching feedback shown in the status bar after high-frequency studio
//! actions. Authored in Japanese and translated by the shared Rust glossary.

pub(crate) const EASING_COACHING_GLOSS_TABLE: &[(&str, &str)] = &[
    ("{label}: {count} 件のキーフレームに適用しました", "{label}: applied to {count} keyframes"),
    ("選択キーに適用できるアニメーションがありません", "No animation on the selected keyframes"),
    ("全キーをイージーイーズ: {layer_name}", "Easy Ease on all keys: {layer_name}"),
    ("キーフレームまたはレイヤーを選択してください (F9)", "Select a keyframe or layer first (F9)"),
    ("イージーイーズ", "Easy Ease"),
    ("イージーイーズイン", "Easy Ease In"),
    ("イージーイーズアウト", "Easy Ease Out"),
    ("自動ベジェ", "Auto Bezier"),
    ("リニア", "Linear"),
    ("オーバースイング", "Overshoot"),
    ("バウンス", "Bounce"),
    ("サイン波", "Sine"),
    ("作業領域: {start}f – {end}f ({len}f)", "Work area: {start}f - {end}f ({len}f)"),
    ("元に戻しました", "Undid last change"),
    ("やり直しました", "Redid last change"),
    ("元に戻す操作はありません", "Nothing to undo"),
    ("やり直す操作はありません", "Nothing to redo"),
    ("レイヤー属性をコピーしました: {layer_name}", "Copied layer attributes: {layer_name}"),
    ("属性をコピーするレイヤーを選択してください", "Select a layer to copy attributes from"),
    ("レイヤー属性を貼り付けました: {layer_name}", "Pasted layer attributes: {layer_name}"),
    ("貼り付ける属性がありません (C でコピー)", "No copied attributes (C to copy)"),
    ("貼り付け先レイヤーを選択してください", "Select a target layer to paste onto"),
    ("貼り付け先レイヤーがロック中です: {layer_name}", "Target layer is locked: {layer_name}"),
    ("アンカーポイントを中心にしました: {layer_name}", "Centered anchor point: {layer_name}"),
    ("アンカーポイントを中心にするレイヤーを選択してください", "Select an unlocked layer to center its anchor"),
    ("作業領域をレイヤーに合わせました: {start}f – {end}f", "Work area fitted to layer: {start}f - {end}f"),
    ("作業領域: レイヤーを選択してください", "Work area: select a layer first"),
    ("作業領域を全フレームに戻しました", "Work area reset to full composition"),
    ("コンポを作業領域にトリムしました", "Trimmed composition to work area"),
    ("作業領域を設定してください", "Set a work area first"),
    ("削除するレイヤーを選択してください", "Select a layer to delete"),
    ("ロック中のレイヤーは削除できません。", "Cannot delete a locked layer."),
    ("レイヤーを削除しました: {layer_name}", "Deleted layer: {layer_name}"),
    ("コピーするレイヤーを選択してください", "Select a layer to copy"),
    ("レイヤーをコピーしました: {layer_name}", "Copied layer: {layer_name}"),
    ("{count} レイヤーをコピーしました", "Copied {count} layers"),
    ("貼り付けるレイヤーがありません (C でコピー)", "No copied layer (C to copy)"),
    ("レイヤーを貼り付けました: {layer_name}", "Pasted layer: {layer_name}"),
    ("{count} レイヤーを貼り付けました", "Pasted {count} layers"),
    ("複製するレイヤーを選択してください", "Select a layer to duplicate"),
    ("複製できるレイヤーを選択してください", "Select an unlocked layer to duplicate"),
    ("ロック中のレイヤーは複製できません。", "Cannot duplicate a locked layer."),
    ("レイヤーを複製しました: {layer_name}", "Duplicated layer: {layer_name}"),
    ("{count} レイヤーを複製しました", "Duplicated {count} layers"),
    ("レイヤーの開始点を {frame}f に設定しました: {layer_name}", "Layer in point set to {frame}f: {layer_name}"),
    ("レイヤーの終了点を {frame}f に設定しました: {layer_name}", "Layer out point set to {frame}f: {layer_name}"),
    ("{count} レイヤーの開始点を {frame}f に設定しました", "In point set to {frame}f on {count} layers"),
    ("{count} レイヤーの終了点を {frame}f に設定しました", "Out point set to {frame}f on {count} layers"),
    ("開始点を設定するレイヤーを選択してください", "Select a layer to set its in point"),
    ("開始点を設定できるレイヤーを選択してください", "Select an unlocked layer to set its in point"),
    ("開始点はレイヤーの終了点より前に置いてください", "In point must be before the layer out point"),
    ("終了点を設定するレイヤーを選択してください", "Select a layer to set its out point"),
    ("終了点を設定できるレイヤーを選択してください", "Select an unlocked layer to set its out point"),
    ("終了点はレイヤーの開始点より後に置いてください", "Out point must be after the layer in point"),
    ("{count} レイヤーを削除しました", "Deleted {count} layers"),
    ("削除できるレイヤーを選択してください", "Select an unlocked layer to delete"),
    ("{count} 件のキーフレームを削除しました", "Deleted {count} keyframes"),
    ("削除できるキーフレームを選択してください", "Select keyframes to delete"),
    ("{count} レイヤーを選択しました", "Selected {count} layers"),
    ("選択できるレイヤーがありません", "No layers to select"),
    ("選択を解除しました", "Cleared selection"),
    ("全レイヤーを表示しました", "Showed all layers"),
    ("全レイヤーを非表示にしました", "Hid all layers"),
    ("リップルトリムするレイヤーを選択してください", "Select a layer to ripple trim"),
    ("ロック解除済みレイヤーの範囲内に再生位置を置いてください (Q)", "Place the playhead inside an unlocked layer (Q)"),
    ("ロック解除済みレイヤーの範囲内に再生位置を置いてください (W)", "Place the playhead inside an unlocked layer (W)"),
    ("リップルトリム開始: {frame}f ({delta}f 短縮)", "Ripple trimmed in: {frame}f (-{delta}f)"),
    ("リップルトリム終了: {frame}f ({delta}f 短縮)", "Ripple trimmed out: {frame}f (-{delta}f)"),
    ("リップル削除するレイヤーを選択してください", "Select a layer to ripple delete"),
    ("リップル削除できるレイヤーを選択してください", "Select an unlocked layer to ripple delete"),
    ("リップル削除しました: {layer_name}", "Ripple deleted: {layer_name}"),
    ("リップル削除しました", "Ripple deleted layer"),
    // Concise action names attached to the current history entry so Edit >
    // Undo / Redo read "Undo Delete Layer" instead of a generic "Undo Edit".
    ("レイヤーを削除", "Delete Layer"),
    ("レイヤーを複製", "Duplicate Layer"),
    ("レイヤーをコピー", "Copy Layer"),
    ("レイヤーを貼り付け", "Paste Layer"),
    ("レイヤー開始点を設定", "Set Layer In Point"),
    ("レイヤー終了点を設定", "Set Layer Out Point"),
    ("リップルトリム", "Ripple Trim"),
    ("リップル削除", "Ripple Delete"),
    ("キーフレームを削除", "Delete Keyframes"),
    ("イージングを適用", "Apply Easing"),
    ("全キーにイージーイーズ", "Easy Ease All Keys"),
    ("レイヤーをロックしました: {layer_name}", "Locked layer: {layer_name}"),
    ("レイヤーのロックを解除しました: {layer_name}", "Unlocked layer: {layer_name}"),
    ("現在の状態です", "Already at this state"),
    ("履歴を復元しました: {}", "Restored history: {}"),
    ("この履歴へは移動できません", "Cannot jump to this history entry"),
];

/// True when a coaching message is a "no layer selected" dead end that can be
/// resolved in one click by selecting the topmost unlocked layer.
pub(crate) fn is_selection_coaching(status: &str) -> bool {
    const MESSAGES: &[&str] = &[
        "削除するレイヤーを選択してください",
        "削除できるレイヤーを選択してください",
        "コピーするレイヤーを選択してください",
        "複製するレイヤーを選択してください",
        "複製できるレイヤーを選択してください",
        "開始点を設定するレイヤーを選択してください",
        "開始点を設定できるレイヤーを選択してください",
        "終了点を設定するレイヤーを選択してください",
        "終了点を設定できるレイヤーを選択してください",
        "リップルトリムするレイヤーを選択してください",
        "リップル削除するレイヤーを選択してください",
        "リップル削除できるレイヤーを選択してください",
    ];
    MESSAGES.iter().any(|msg| status.starts_with(msg))
}

impl crate::KagariStudio {
    /// Write a localized action-coaching template into the status bar.
    pub(crate) fn coach_action(&mut self, template: &str, parts: &[&str]) {
        self.asset_status = crate::ame_studio_rust_i18n::trf(template, parts);
        self.sync_bindings_logged();
    }

    /// Write a localized literal coaching message into the status bar.
    pub(crate) fn coach_text(&mut self, ja: &str) {
        self.asset_status = crate::ame_studio_rust_i18n::tr(ja);
        self.sync_bindings_logged();
    }

    /// Map an Auto-Keyframe property key to its Japanese gloss label.
    pub(crate) fn auto_key_property_ja(key: &str) -> &'static str {
        match key {
            "position_2d" | "viewport_position" => "位置",
            "anchor_point" => "アンカーポイント",
            "scale_2d" => "スケール",
            "rotation_2d" => "回転",
            "opacity" => "不透明度",
            "position_3d" => "3D位置",
            "rotation_3d" => "3D回転",
            "scale_3d" => "3Dスケール",
            _ => "プロパティ",
        }
    }

    /// Coach the recorded Auto-Keyframe property/frame and name the pending
    /// history entry, so Undo/Redo menus describe the exact keyed property.
    pub(crate) fn coach_auto_key_recorded(&mut self, property_ja: &'static str, frame: u32) {
        let frame_str = frame.to_string();
        let property_en = crate::ame_studio_rust_i18n::tr(property_ja);
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "自動キーフレームを記録: {} (F{})",
            &[&property_en, &frame_str],
        );
        self.auto_key_last_property = Some(property_ja);
        if self.history_interaction_snapshot.is_none() {
            self.name_last_history_action(&format!("自動キーフレーム: {property_ja}"));
            self.auto_key_last_property = None;
        }
    }

    /// Name the just-committed history entry with a localized action label.
    /// Call immediately after `mark_project_changed()` on a successful edit.
    pub(crate) fn name_last_history_action(&mut self, label_ja: &str) {
        let label = crate::ame_studio_rust_i18n::tr(label_ja);
        self.history.rename_current_action(&label);
    }

    /// Unconditionally name the just-committed history entry with a localized
    /// action label. Use when a composite edit already named its commit.
    pub(crate) fn set_last_history_action(&mut self, label_ja: &str) {
        let label = crate::ame_studio_rust_i18n::tr(label_ja);
        self.history.set_current_action_name(&label);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn easing_coaching_messages_translate_to_english() {
        let _guard = crate::ame_studio_rust_i18n::locale_lock();
        crate::ame_studio_rust_i18n::set_active_locale("en");
        for (ja, en) in
            crate::ame_studio_rust_i18n::easing_coaching_i18n::EASING_COACHING_GLOSS_TABLE
        {
            assert_eq!(
                crate::ame_studio_rust_i18n::tr(ja),
                *en,
                "untranslated: {ja}"
            );
        }
        crate::ame_studio_rust_i18n::set_active_locale("");
    }
}
