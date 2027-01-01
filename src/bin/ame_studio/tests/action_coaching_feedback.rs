use super::*;

/// All tests in this module assert localized status strings, so serialize
/// them against the process-global UI locale used by the Rust glossary.
fn ja_locale() -> std::sync::MutexGuard<'static, ()> {
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("ja");
    guard
}

#[test]
fn work_area_shortcuts_report_the_effective_range() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.current_frame = 12;

    invoke(&mut app, "set_playback_range_start", None);
    assert!(
        app.asset_status.contains("12f"),
        "unexpected status: {}",
        app.asset_status
    );

    app.current_frame = 48;
    invoke(&mut app, "set_playback_range_end", None);
    assert_eq!(app.asset_status, "作業領域: 12f – 48f (37f)");
    assert_eq!(app.playback_range, Some((12, 48)));
}

#[test]
fn undo_redo_report_history_availability() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    app.undo_project();
    assert_eq!(app.asset_status, "元に戻す操作はありません");
    app.redo_project();
    assert_eq!(app.asset_status, "やり直す操作はありません");

    invoke(&mut app, "add_text_layer", None);
    assert_eq!(app.project_model.active_composition().layers.len(), 1);
    app.undo_project();
    assert_eq!(app.asset_status, "「テキストレイヤーを追加」を元に戻しました");
    assert_eq!(app.project_model.active_composition().layers.len(), 0);
    app.redo_project();
    assert_eq!(app.asset_status, "「テキストレイヤーを追加」をやり直しました");
    assert_eq!(app.project_model.active_composition().layers.len(), 1);
}

#[test]
fn attribute_clipboard_coaches_copy_paste_and_locked_target() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    invoke(&mut app, "paste_layer_attributes", None);
    assert_eq!(app.asset_status, "貼り付ける属性がありません (C でコピー)");
    invoke(&mut app, "copy_layer_attributes", None);
    assert_eq!(
        app.asset_status,
        "属性をコピーするレイヤーを選択してください"
    );

    invoke(&mut app, "add_shape_layer", None);
    let source_name = app.project_model.active_composition().layers[0]
        .name
        .clone();
    invoke(&mut app, "copy_layer_attributes", None);
    assert_eq!(
        app.asset_status,
        format!("レイヤー属性をコピーしました: {source_name}")
    );

    invoke(&mut app, "add_text_layer", None);
    let target_name = app.project_model.active_composition().layers[1]
        .name
        .clone();
    invoke(&mut app, "paste_layer_attributes", None);
    assert_eq!(
        app.asset_status,
        format!("レイヤー属性を貼り付けました: {target_name}")
    );

    app.project_model.active_composition_mut().layers[1].locked = true;
    invoke(&mut app, "paste_layer_attributes", None);
    assert_eq!(
        app.asset_status,
        format!("貼り付け先レイヤーがロック中です: {target_name}")
    );
}

#[test]
fn center_anchor_point_coaches_selection_and_locked_layer() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;

    invoke(&mut app, "center_anchor_point", None);
    assert_eq!(
        app.asset_status,
        "アンカーポイントを中心にするレイヤーを選択してください"
    );

    invoke(&mut app, "add_shape_layer", None);
    let name = app.project_model.active_composition().layers[0]
        .name
        .clone();
    invoke(&mut app, "center_anchor_point", None);
    assert_eq!(
        app.asset_status,
        format!("アンカーポイントを中心にしました: {name}")
    );

    app.project_model.active_composition_mut().layers[0].locked = true;
    invoke(&mut app, "center_anchor_point", None);
    assert_eq!(
        app.asset_status,
        "アンカーポイントを中心にするレイヤーを選択してください"
    );
}

#[test]
fn work_area_presets_coach_their_effect() {
    let _guard = ja_locale();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 120;

    invoke(&mut app, "work_area_to_selected_layer", None);
    assert_eq!(app.asset_status, "作業領域: レイヤーを選択してください");

    invoke(&mut app, "add_shape_layer", None);
    {
        let comp = app.project_model.active_composition_mut();
        comp.layers[0].in_frame = 20;
        comp.layers[0].out_frame = 80;
    }
    invoke(&mut app, "work_area_to_selected_layer", None);
    assert_eq!(
        app.asset_status,
        "作業領域をレイヤーに合わせました: 20f – 79f"
    );
    assert_eq!(app.playback_range, Some((20, 79)));

    invoke(&mut app, "trim_comp_to_work_area", None);
    assert_eq!(app.asset_status, "コンポを作業領域にトリムしました");
    assert_eq!(app.project_model.active_composition().duration_frames, 60);

    invoke(&mut app, "reset_work_area", None);
    assert_eq!(app.asset_status, "作業領域を全フレームに戻しました");
    assert_eq!(app.playback_range, None);

    invoke(&mut app, "trim_comp_to_work_area", None);
    assert_eq!(app.asset_status, "作業領域を設定してください");
}

#[test]
fn english_status_pill_stays_visible_with_non_ascii_layer_names() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();

    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;
    invoke(&mut app, "add_text_layer", None);
    app.project_model.active_composition_mut().layers[0].name = "新しいテキスト".to_owned();
    invoke(&mut app, "copy_layer_attributes", None);

    assert_eq!(app.asset_status, "Copied layer attributes: 新しいテキスト");
    assert_eq!(
        crate::ame_studio_status_i18n::translate_status(&app.asset_status).as_deref(),
        Some("Copied layer attributes: 新しいテキスト")
    );
    assert_eq!(
        app.ui.binding("asset_status_display"),
        Some(&Value::String(
            "Copied layer attributes: 新しいテキスト".to_owned()
        ))
    );
    assert_eq!(
        app.ui.binding("asset_status_notice"),
        Some(&Value::Bool(true))
    );
    crate::ame_studio_rust_i18n::set_active_locale("");
}

#[test]
fn rust_coaching_and_status_messages_have_english_gloss() {
    use std::path::Path;
    let guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("en");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bin/ame_studio");
    let gloss_src = ["rust_i18n.rs", "easing_coaching_i18n.rs", "effect_i18n.rs", "status_gloss_i18n.rs"].iter().map(|f| std::fs::read_to_string(root.join(f)).expect("gloss source")).collect::<String>();
    let has_jp = |s: &str| s.chars().any(|c| ('ぁ'..='ヿ').contains(&c) || ('一'..='鿿').contains(&c));
    let mut checked = 0usize;
    fn visit(dir: &Path, gloss_src: &str, has_jp: &dyn Fn(&str) -> bool, checked: &mut usize) {
        for entry in std::fs::read_dir(dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                if path.file_name().and_then(|n| n.to_str()) == Some("tests") { continue; }
                visit(&path, gloss_src, &has_jp, checked);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs")
                && path.file_name().and_then(|n| n.to_str()) != Some("rust_i18n.rs")
            {
                let src = std::fs::read_to_string(&path).expect("read source");
                for line in src.lines() {
                    for needle in ["tr(\"", "trf(\""] {
                        let mut rest = line;
                        while let Some(idx) = rest.find(needle) {
                            let after = &rest[idx + needle.len()..];
                            if let Some(end) = after.find('"') {
                                let ja = &after[..end];
                                if has_jp(ja) {
                                    assert!(gloss_src.contains(&format!("(\"{ja}\"," )), "missing gloss for {ja} in {}", path.display());
                                    *checked += 1;
                                }
                                rest = &after[end + 1..];
                            } else { break; }
                        }
                    }
                    if let Some(idx) = line.find("_status = \"") {
                        let field_start = line[..idx].rfind("self.").map(|p| p + 5).unwrap_or(idx);
                        let field = &line[field_start..idx];
                        let after = &line[idx + "_status = \"".len()..];
                        if let Some(end) = after.find('"') {
                            let ja = &after[..end];
                            if has_jp(ja) {
                                panic!("hardcoded Japanese {field}_status in {}: {ja}", path.display());
                            }
                        }
                    }
                }
            }
        }
    }
    visit(&root, &gloss_src, &has_jp, &mut checked);
    assert!(checked >= 100, "expected broad gloss coverage, checked {checked}");
    assert_eq!(crate::ame_studio_rust_i18n::tr("元に戻す操作はありません"), "Nothing to undo");
    assert_eq!(crate::ame_studio_rust_i18n::tr("作業領域を設定してください"), "Set a work area first");
    assert_eq!(crate::ame_studio_rust_i18n::tr("AmeUI ホットリロード成功"), "AmeUI hot reload succeeded");
    assert_eq!(crate::ame_studio_rust_i18n::tr("未保存の変更があります"), "Unsaved changes");
    assert_eq!(crate::ame_studio_rust_i18n::tr("保存しました"), "Saved");
    assert_eq!(
        crate::ame_studio_rust_i18n::tr("プロキシを生成するレイヤーを選択してください。"),
        "Select a layer to generate a proxy for."
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::tr("適用先ターゲットレイヤーを選択してください"),
        "Select a target layer to apply to"
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::tr("選択レイヤーがロックされているか見つかりません。"),
        "The selected layer is locked or missing."
    );
    assert_eq!(
        crate::ame_studio_status_i18n::translate_status("ロック中のレイヤーは並べ替えできません。").as_deref(),
        Some("Cannot reorder a locked layer.")
    );
    assert_eq!(
        crate::ame_studio_status_i18n::translate_status("3Dカメラを追加し、アクティブにしました: Cam").as_deref(),
        Some("Added and activated 3D camera: Cam")
    );
    assert_eq!(
        crate::ame_studio_status_i18n::translate_status("字幕を読み込みました: 12 件").as_deref(),
        Some("Loaded subtitles: 12 cues")
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::trf("{count} レイヤーを {frame} フレームで分割しました。", &["3", "24"]),
        "Split 3 layers at frame 24."
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::trf("{group_name} を作成しました", &["Group 1"]),
        "Created Group 1"
    );
    crate::ame_studio_rust_i18n::set_active_locale("");
    drop(guard);
}

#[test]
fn engine_status_fields_localize_to_english() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    crate::ame_studio_rust_i18n::set_active_locale("en");
    app.screen = Screen::Editor;
    app.selected_layer_id = None;
    invoke(&mut app, "generate_layer_proxy", None);
    assert_eq!(app.proxy_status, "Select a layer to generate a proxy for.");
    assert_eq!(
        crate::ame_studio_rust_i18n::trf("フレーム {}〜{} を解析完了", &["0", "59"]),
        "Analysed frames 0–59"
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::trf("{} プロキシを生成しています…", &["1/2"]),
        "Generating 1/2 proxy…"
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::trf("保存できませんでした: {}", &["disk full"]),
        "Could not save: disk full"
    );
    assert_eq!(
        crate::ame_studio_rust_i18n::tr("結線をキャンセルしました"),
        "Cancelled the connection."
    );
    crate::ame_studio_rust_i18n::set_active_locale("");
}

#[test]
fn formatted_status_templates_cover_all_japanese_format_statuses() {
    use crate::ame_studio_rust_i18n::status_template_i18n::STATUS_TEMPLATE_TABLE;
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    crate::ame_studio_rust_i18n::set_active_locale("en");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bin/ame_studio");
    let has_jp = |s: &str| {
        s.chars()
            .any(|c| ('\u{3041}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c))
    };
    let mut tables = std::collections::HashSet::new();
    for (ja, en) in STATUS_TEMPLATE_TABLE {
        assert!(!has_jp(en), "untranslated English template: {en}");
        assert_eq!(
            ja.matches("{}").count(),
            en.matches("{}").count(),
            "placeholder mismatch: {ja} -> {en}"
        );
        tables.insert((*ja).to_owned());
    }
    let mut found = std::collections::HashSet::new();
    for entry in std::fs::read_dir(&root).expect("read ame_studio dir") {
        let path = entry.expect("dir entry").path();
        if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("read source");
        let marker = "format!(";
        for (at, _) in src.match_indices(marker) {
            if !src[..at].rsplit('\n').next().unwrap_or("").contains("_status") {
                continue;
            }
            let Some(quote) = src[at..].find('"') else { continue };
            let tail = &src[at + quote + 1..];
            let Some(end) = tail.find('"') else { continue };
            let template = &tail[..end];
            if !has_jp(template) {
                continue;
            }
            let normalized = regex_lite_replace(template);
            found.insert(normalized);
        }
    }
    let missing: Vec<_> = found.difference(&tables).collect();
    assert!(
        missing.is_empty(),
        "Japanese formatted status templates without English gloss: {missing:#?}"
    );
    // Representative live translations
    assert_eq!(
        crate::ame_studio_status_i18n::localized_status("3 レイヤーをコンポ基準で整列しました"),
        "Aligned 3 layers to the composition"
    );
    assert_eq!(
        crate::ame_studio_status_i18n::localized_status("ノード #12 をバイパスしました"),
        "Bypassed node #12"
    );
    assert_eq!(
        crate::ame_studio_status_i18n::localized_status("PSD から 4 レイヤーを読み込みました。"),
        "Imported 4 PSD layers."
    );
    assert_eq!(
        crate::ame_studio_status_i18n::localized_status("プロキシを生成しています… 3/8 フレーム"),
        "Generating proxy… 3/8 frames"
    );
    crate::ame_studio_rust_i18n::set_active_locale("");
}

fn regex_lite_replace(template: &str) -> String {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            while let Some(&next) = chars.peek() {
                chars.next();
                if next == '}' {
                    break;
                }
            }
            out.push_str("{}");
        } else {
            out.push(c);
        }
    }
    out
}
