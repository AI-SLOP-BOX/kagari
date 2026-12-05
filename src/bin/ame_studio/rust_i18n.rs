//! Rust-side user-facing string glossary (JA source text -> EN display).
//!
//! Strings that originate in Rust (effect names, parameter labels, layer
//! style labels, …) are authored in Japanese and shown as-is in the JA
//! locale. When the active UI locale is `en`, [`tr`] swaps them for the
//! English gloss below. Unknown strings pass through unchanged.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

static UI_LOCALE: RwLock<String> = RwLock::new(String::new());

/// Mirrors the app's `ui_locale` preference into the glossary.
pub(crate) fn set_active_locale(locale: &str) {
    if let Ok(mut active) = UI_LOCALE.write() {
        *active = locale.to_ascii_lowercase();
    }
}

fn active_locale_is_en() -> bool {
    UI_LOCALE.read().map(|l| l.as_str() == "en").unwrap_or(false)
}

const GLOSS_TABLE: &[(&str, &str)] = &[
    ("CRT スキャンライン", "CRT Scanlines"),
    ("しきい値", "Threshold"),
    ("その他", "Other"),
    ("なし", "None"),
    ("ぼかし", "Blur"),
    ("アルファ", "Alpha"),
    ("アルファベベル", "Alpha Bevel"),
    ("アルファ反転", "Alpha Inverted"),
    ("エッジ強度", "Edge Strength"),
    ("エンボス", "Emboss"),
    ("オフセット", "Offset"),
    ("カラー", "Color"),
    ("カラーオーバーレイ", "Color Overlay"),
    ("カラー不透明度", "Color Opacity"),
    ("ガンマ", "Gamma"),
    ("クロマキー", "Chroma Key"),
    ("グラデーションオーバーレイ", "Gradient Overlay"),
    ("グラデーションマップ", "Gradient Map"),
    ("グラデーション不透明度", "Gradient Opacity"),
    ("グラデーション範囲", "Gradient Extent"),
    ("グラデーション角度", "Gradient Angle"),
    ("グリッチディスプレイス", "Glitch Displace"),
    ("グローサイズ", "Glow Size"),
    ("グロー不透明度", "Glow Opacity"),
    ("ゲイン", "Gain"),
    ("コントラスト", "Contrast"),
    ("コンパウンドブラー", "Compound Blur"),
    ("サイズ", "Size"),
    ("サテン", "Satin"),
    ("サテンサイズ", "Satin Size"),
    ("サテン不透明度", "Satin Opacity"),
    ("サテン色", "Satin Color"),
    ("サテン角度", "Satin Angle"),
    ("サテン距離", "Satin Distance"),
    ("シャッター角", "Shutter Angle"),
    ("シャドウ", "Shadow"),
    ("シャドウ色", "Shadow Color"),
    ("シャープ", "Sharpen"),
    ("シード", "Seed"),
    ("スイープ強度", "Sweep Strength"),
    ("スケール", "Scale"),
    ("ズーム", "Zoom"),
    ("タイル", "Tile"),
    ("タービュレント", "Turbulent Displace"),
    ("タービュレントディスプレイス", "Turbulent Displace"),
    ("チャンネル", "Channels"),
    ("チャンネルシフト", "Shift Channels"),
    ("ディスプレイスメントマップ", "Displacement Map"),
    ("トライトーン", "Tritone"),
    ("トーンカーブ", "Curves"),
    ("ドロップシャドウ", "Drop Shadow"),
    ("ハイライト", "Highlight"),
    ("ハイライト色", "Highlight Color"),
    ("ビネット", "Vignette"),
    ("フィルムグレイン", "Film Grain"),
    ("フラクタルノイズ", "Fractal Noise"),
    ("フリッカー", "Flicker"),
    ("ベネチアンブラインド", "Venetian Blinds"),
    ("ベベルとエンボス", "Bevel & Emboss"),
    ("ベベルサイズ", "Bevel Size"),
    ("ベベル深さ", "Bevel Depth"),
    ("ベベル角度", "Bevel Angle"),
    ("ホワイトバランス", "White Balance"),
    ("ポスタライズ", "Posterize"),
    ("ミニマックス", "Minimax"),
    ("メディアンフィルター", "Median Filter"),
    ("モザイク", "Mosaic"),
    ("モーションブラー", "Motion Blur"),
    ("ライトスイープ", "Light Sweep"),
    ("ライト角度", "Light Angle"),
    ("ラジアル高速ぼかし", "Fast Radial Blur"),
    ("リニアワイプ", "Linear Wipe"),
    ("レターボックス", "Letterbox"),
    ("レンズ補正", "Lens Correction"),
    ("上オフセット", "Upper Offset"),
    ("下オフセット", "Lower Offset"),
    ("丸み", "Roundness"),
    ("低しきい値", "Low Threshold"),
    ("内側グロー", "Inner Glow"),
    ("内側グローサイズ", "Inner Glow Size"),
    ("内側グロー不透明度", "Inner Glow Opacity"),
    ("内側グロー色", "Inner Glow Color"),
    ("内側シャドウ", "Inner Shadow"),
    ("内側影サイズ", "Inner Shadow Size"),
    ("境界線", "Stroke"),
    ("外側グロー", "Outer Glow"),
    ("影のぼかし", "Shadow Softness"),
    ("影の不透明度", "Shadow Opacity"),
    ("影の色", "Shadow Color"),
    ("影の角度", "Shadow Angle"),
    ("影の距離", "Shadow Distance"),
    ("放射状ぼかし", "Radial Blur"),
    ("方向ぼかし", "Directional Blur"),
    ("方向シャープ", "Directional Sharpen"),
    ("明るさ", "Brightness"),
    ("曲げ", "Bend"),
    ("最大ぼかし", "Max Blur"),
    ("波の幅", "Wave Width"),
    ("波の高さ", "Wave Height"),
    ("波形ワープ", "Wave Warp"),
    ("渦巻き", "Twirl"),
    ("白クリップ", "White Clip"),
    ("端の減衰", "Edge Feather"),
    ("自然な彩度", "Vibrance"),
    ("複雑さ", "Complexity"),
    ("赤シフト", "Red Shift"),
    ("輝度", "Luma"),
    ("輝度キー", "Luma Key"),
    ("輝度反転", "Luma Inverted"),
    ("通常", "Normal"),
    ("長さ", "Length"),
    ("青シフト", "Blue Shift"),
    ("高さ", "Height"),
    ("高しきい値", "High Threshold"),
    ("魚眼レンズ", "Fisheye"),
    ("黒クリップ", "Black Clip"),
    ("{:.1} 秒{}", "{:.1} s{}"),
    ("{} 秒", "{} s"),
    ("{} レイヤー", "{} layers"),
    ("3Dモデル · {size}", "3D Model · {size}"),
    ("色 #{:02X}{:02X}{:02X}", "Color #{:02X}{:02X}{:02X}"),
    ("プロジェクト素材", "Project Assets"),
    ("プロジェクト素材を選択するとプレビューします。", "Select a project asset to preview it."),
    ("コンポジション", "Composition"),
    ("フォルダー", "Folder"),
    ("フォルダーを開いて素材を選択してください。", "Open the folder to choose an asset."),
    ("平面素材の色プレビュー。配置後に色を調整できます。", "Color preview of the solid. Adjust the color after placing it."),
    ("素材プレビュー処理が停止しました。アプリを再起動してください。", "Asset preview processing stopped. Restart the app."),
    ("プレビューを読み込めません。ファイル形式とパスを確認してください。詳細はアプリのログに記録されています。", "Could not load the preview. Check the file format and path; details are in the app log."),
    ("画像ファイルが見つかりません。素材を再指定してください。", "Image file not found. Relink the asset."),
    ("画像・SVGのプレビュー", "Image / SVG preview"),
    ("画像・SVGを読み込めません。ファイル形式とパスを確認してください。", "Could not read the image / SVG. Check the file format and path."),
    ("画像・SVGのプレビューを読み込み中…", "Loading image / SVG preview…"),
    ("動画ファイルが見つかりません。素材を再指定してください。", "Video file not found. Relink the asset."),
    ("動画の先頭フレームをプレビュー中。配置すると再生できます。", "Previewing the video's first frame. Playback starts once placed."),
    ("動画の先頭フレームを読み込めません。素材を再指定してください。", "Could not read the video's first frame. Relink the asset."),
    ("動画の先頭フレームを読み込み中…", "Loading the video's first frame…"),
    ("動画はシーンへ配置するとコンポジションプレビューで確認できます。", "Place the video in the scene to check it in the composition preview."),
    ("音声ファイルが見つかりません。素材を再指定してください。", "Audio file not found. Relink the asset."),
    ("音声波形をプレビュー中。配置するとタイムラインでも編集できます。", "Previewing the audio waveform. Edit it on the timeline once placed."),
    ("音声波形の読み込み処理を開始できません。アプリを再起動してください。", "Could not start waveform loading. Restart the app."),
    ("音声をデコードできません。ファイル形式と音声トラックを確認してください。", "Could not decode the audio. Check the file format and audio track."),
    ("音声波形をプレビューします。読み込み後に波形が表示されます。", "The audio waveform will be previewed once loaded."),
    ("3Dモデルファイルが見つかりません。素材を再指定してください。", "3D model file not found. Relink the asset."),
    ("3Dモデルのサムネイルを表示中。配置後はシーンで調整できます。", "Showing the 3D model thumbnail. Adjust it in the scene after placing."),
    ("3Dモデルのプレビューを読み込めません。形式とパスを確認してください。詳細はアプリのログに記録されています。", "Could not load the 3D model preview. Check the format and path; details are in the app log."),
    ("3Dモデルのサムネイルを読み込み中…", "Loading the 3D model thumbnail…"),
    ("コンポジションの1フレーム目を表示中。「開く」または「配置」を選べます。", "Showing frame 1 of the composition. Use Open or Place."),
    ("コンポジションのプレビューを作成できませんでした。", "Could not create the composition preview."),
    ("コンポジションの1フレーム目を読み込み中…", "Loading frame 1 of the composition…"),
    ("コンポジションが見つかりません。プロジェクト項目を更新してください。", "Composition not found. Refresh the project items."),
    ("3Dモデル", "3D Model"),
    ("カメラ", "Camera"),
    ("ライト", "Light"),
    ("パーティクル", "Particle"),
    ("テキスト", "Text"),
    ("シェイプ", "Shape"),
    ("プリコンポーズ", "Pre-comp"),
    ("ヌル", "Null"),
    ("調整レイヤー", "Adjustment Layer"),
    ("画像", "Image"),
    ("動画", "Video"),
    ("音声", "Audio"),
    ("平面", "Solid"),
];

fn gloss() -> &'static HashMap<&'static str, &'static str> {
    static GLOSS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    GLOSS.get_or_init(|| GLOSS_TABLE.iter().copied().collect())
}

/// Translates a user-facing string authored in Japanese for the active
/// locale. JA locale (and unknown strings) pass through unchanged.
pub(crate) fn tr(ja: &str) -> String {
    if active_locale_is_en() {
        if let Some(en) = gloss().get(ja) {
            return (*en).to_owned();
        }
    }
    ja.to_owned()
}

/// Translate a format template and substitute its `{…}` placeholders in order
/// with pre-formatted parts. Needed because `format!` requires its template
/// to be a literal, which a translated template cannot be. Placeholder
/// contents (e.g. `{}`, `{:.1}`) are ignored: callers pass parts formatted
/// already, and each placeholder consumes one part in order.
pub(crate) fn trf(template: &str, parts: &[&str]) -> String {
    let mut out = tr(template);
    for part in parts {
        let Some(start) = out.find('{') else { break };
        let Some(rel) = out[start..].find('}') else { break };
        let end = start + rel + 1;
        out.replace_range(start..end, part);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn trf_substitutes_placeholders_in_order() {
        set_active_locale("en");
        assert_eq!(
            trf("{:.1} 秒{}", &["3.5", " · 2 MB"]),
            "3.5 s · 2 MB"
        );
        assert_eq!(trf("{} 秒", &["12.0"]), "12.0 s");
        assert_eq!(trf("色 #{:02X}{:02X}{:02X}", &["FF", "80", "00"]), "Color #FF8000");
        set_active_locale("ja");
        assert_eq!(trf("{:.1} 秒{}", &["3.5", ""]), "3.5 秒");
        set_active_locale("");
    }

    use super::*;

    #[test]
    fn ja_locale_passes_through_and_en_glosses() {
        set_active_locale("ja");
        assert_eq!(tr("しきい値"), "しきい値");
        set_active_locale("en");
        assert_eq!(tr("しきい値"), "Threshold");
        assert_eq!(tr("存在しない文字列"), "存在しない文字列");
        set_active_locale("ja");
    }
}
