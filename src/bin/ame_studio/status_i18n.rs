//! English translations for status messages assembled by Rust handlers.

use crate::ame_studio_rust_i18n::{active_locale_is_en, tr};

pub(crate) fn localized_status(status: &str) -> String {
    translate_status(status).unwrap_or_else(|| status.to_owned())
}

/// Match a formatted status string against a `{}`-placeholder template and
/// return its English counterpart with the captured parts substituted.
fn translate_template(status: &str) -> Option<String> {
    use crate::ame_studio_rust_i18n::status_template_i18n::STATUS_TEMPLATE_TABLE;
    let mut best: Option<(usize, &str, Vec<String>)> = None;
    for (ja, en) in STATUS_TEMPLATE_TABLE {
        let mut parts = ja.split("{}");
        let Some(prefix) = parts.next() else { continue };
        if !status.starts_with(prefix) {
            continue;
        }
        let mut cursor = prefix.len();
        let mut captures = Vec::new();
        let mut ok = true;
        for segment in parts {
            let Some(pos) = status[cursor..].find(segment) else {
                ok = false;
                break;
            };
            captures.push(status[cursor..cursor + pos].to_owned());
            cursor += pos + segment.len();
        }
        if ok && cursor == status.len() {
            let score = prefix.len() + captures.len();
            if best.as_ref().is_none_or(|(prev, _, _)| score > *prev) {
                best = Some((score, en, captures));
            }
        }
    }
    let (_, en, captures) = best?;
    let mut out = en.to_owned();
    let mut cursor = 0;
    for part in captures {
        let Some(offset) = out[cursor..].find("{}") else {
            break;
        };
        let start = cursor + offset;
        out.replace_range(start..start + 2, &part);
        cursor = start + part.len();
    }
    Some(out)
}

pub(crate) fn translate_status(status: &str) -> Option<String> {
    if !active_locale_is_en() {
        return Some(status.to_owned());
    }
    if let Some(translated) = translate_template(status) {
        return Some(translated);
    }
    let exact = tr(status);
    if exact != status {
        return Some(exact);
    }
    const PREFIXES: &[(&str, &str)] = &[
        ("3Dモデルを追加しました: ", "Added 3D model: "),
        ("追加しました: ", "Added asset: "),
        (
            "素材をシーンに配置しました: ",
            "Placed asset in the scene: ",
        ),
        ("PSD から ", "Imported "),
        ("PSD 解析エラー: ", "PSD parse error: "),
        (
            "連番画像の読み込みを開始できませんでした: ",
            "Could not start image sequence import: ",
        ),
        (
            "動画の読み込みを開始できませんでした: ",
            "Could not start video import: ",
        ),
        (
            "連番画像を読み込めませんでした: ",
            "Could not import image sequence: ",
        ),
        ("動画を読み込めませんでした: ", "Could not import video: "),
        ("連番画像を展開中: ", "Importing image sequence: "),
        ("動画を展開中: ", "Importing video: "),
        ("連番画像を追加しました: ", "Added image sequence: "),
        ("動画を追加しました: ", "Added video: "),
        (
            "プロジェクト動画を再指定しました: ",
            "Relinked project video: ",
        ),
        ("動画を再指定しました: ", "Relinked video: "),
        (
            "プロジェクト素材を再指定しました: ",
            "Relinked project asset: ",
        ),
        ("素材を再指定しました: ", "Relinked asset: "),
        (
            "素材をプロジェクトから登録解除しました（元ファイルは保持）: ",
            "Removed asset from project (source file kept): ",
        ),
        ("DAG評価完了: ", "DAG evaluation finished: "),
        ("DAG評価エラー: ", "DAG evaluation error: "),
        (
            "DAG結果をレイヤーへ書き出し完了: ",
            "Baked DAG output to layer: ",
        ),
        ("DAGノードを自動整列しました (", "Arranged DAG nodes ("),
        ("ノード追加: #", "Added node #"),
        ("ノード選択: #", "Selected node #"),
        ("ノード #", "Node #"),
        ("ノード更新: ", "Updated node: "),
        ("DAGライブ合成モード: ", "DAG live compositing: "),
        ("Viewer 1 割り当て: ", "Viewer 1 assignment: "),
        ("Viewer 2 割り当て: ", "Viewer 2 assignment: "),
        ("結線接続: #", "Connected nodes #"),
        ("3Dカメラを追加し、アクティブにしました: ", "Added and activated 3D camera: "),
        ("3Dライトを追加しました: ", "Added 3D light: "),
        ("Audio Amplitude レイヤーを作成しました: ", "Created Audio Amplitude layer: "),
        ("音声をキーフレームへ変換できませんでした: ", "Could not convert audio to keyframes: "),
        ("ファイルが見つかりません: ", "File not found: "),
        ("字幕を読み込みました: ", "Loaded subtitles: "),
    ];
    for (japanese, english) in PREFIXES {
        if let Some(detail) = status.strip_prefix(japanese) {
            let detail = detail
                .replace(" 音声を取り込めませんでした: ", " Audio was not imported: ")
                .replace("ノード", "nodes")
                .replace("接続", "connections")
                .replace("ノード数", "nodes")
                .replace("の順序を移動しました", " order changed")
                .replace("をバイパスしました", " bypassed")
                .replace("のバイパスを解除しました", " bypass removed")
                .replace("のグループを解除しました", " ungrouped")
                .replace("を削除", " removed")
                .replace("を作成しました", " created")
                .replace(" 件", " cues")
                .replace("更新:", " updated:")
                .replace("から結線ドラッグ中...", " wire drag from")
                .replace(
                    " (ビューポート/QCへリアルタイム適用)",
                    " (applied to the viewer and QC in real time)",
                );
            if *japanese == "PSD から " {
                if let Some(count) = detail.strip_suffix(" レイヤーを読み込みました。")
                {
                    return Some(format!("Imported {count} PSD layers."));
                }
            }
            return Some(format!("{english}{detail}"));
        }
    }
    // Never hide user-facing feedback just because a layer name or detail is
    // non-ASCII; show the original text when no English gloss applies.
    Some(status.to_owned())
}
