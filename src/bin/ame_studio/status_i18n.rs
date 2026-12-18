//! English translations for status messages assembled by Rust handlers.

use crate::ame_studio_rust_i18n::{active_locale_is_en, tr};

pub(crate) fn translate_status(status: &str) -> Option<String> {
    if !active_locale_is_en() {
        return Some(status.to_owned());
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
    if status.is_ascii() {
        Some(status.to_owned())
    } else {
        None
    }
}
