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

#[cfg(test)]
mod tests {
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
