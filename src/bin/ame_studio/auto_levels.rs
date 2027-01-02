//! 「自動露光（Auto Levels）」— いまの実フレームを解析して 1 クリックで黒点・白点を締める。
//!
//! 彩色や構図は一切変えず、ヒストグラムの 1% / 99% パーセンタイルから
//! 露光レンジだけを整える。専用の調整レイヤーに載せるため、目玉アイコンで
//! before / after を瞬時に比較でき、1 回の押下＝1 つの Undo で戻せる。

use super::*;
use kagari_vfx::core::timeline::{Animatable, Effect, EffectType, Layer, LayerType};

pub(crate) const AUTO_LEVELS_LAYER_ID: &str = "kagari_auto_levels";

/// 実フレームの輝度ヒストグラムから 1% / 50% / 99% パーセンタイルを返す。
pub(crate) fn luma_percentiles(rgba: &[u8]) -> (f32, f32, f32) {
    let mut hist = [0u64; 256];
    for px in rgba.chunks_exact(4) {
        let luma = (0.2126 * f64::from(px[0])
            + 0.7152 * f64::from(px[1])
            + 0.0722 * f64::from(px[2]))
        .round()
        .clamp(0.0, 255.0) as usize;
        hist[luma.min(255)] += 1;
    }
    let total: u64 = hist.iter().sum();
    if total == 0 {
        return (0.0, 0.5, 1.0);
    }
    let percentile = |p: f64| -> f32 {
        let target = (total as f64 * p).floor() as u64;
        let mut acc = 0u64;
        for (i, &count) in hist.iter().enumerate() {
            acc += count;
            if acc >= target {
                return i as f32 / 255.0;
            }
        }
        1.0
    };
    (percentile(0.01), percentile(0.50), percentile(0.99))
}

/// 実フレームの 1% / 99% / 50% 輝度から、品位を保った露光パラメータを推定する。
fn estimate_levels(rgba: &[u8]) -> (f32, f32, f32) {
    let (p01, p50, p99) = luma_percentiles(rgba);
    let spread = p99 - p01;
    // 1% の少し下を黒点、99% の少し上を白点にして、ディテールを潰さない。
    let black = (p01 - 0.02).clamp(0.0, 0.10);
    let white = if spread < 0.25 {
        (p99 + 0.02).clamp(0.85, 1.0)
    } else {
        (p99 + 0.02).clamp(0.65, 1.0)
    };
    let median_norm = ((p50 - black) / (white - black).max(0.05)).clamp(0.02, 0.98);
    // pow(t, 1/gamma) で中央値を 0.42 付近へ寄せる。破綻を避け緩やかに制限。
    let gamma = ((f64::from(median_norm).ln() / 0.42f64.ln()) as f32).clamp(0.85, 1.80);
    (black, white, gamma)
}

impl KagariStudio {
    /// 現在フレームの実ピクセルから自動露光を計算し、調整レイヤーへ適用する。
    pub(crate) fn auto_levels_current_frame(&mut self) {
        self.capture_flip_before("自動露光");
        let (w, h) = (160u32, 90u32);
        // 既存の自動露光を一時的に外して「元の絵」を解析する。
        // これで何回押しても同じパラメータへ収束し、露出が暴れない。
        let previous_visible = {
            let comp = self.project_model.active_composition_mut();
            if let Some(layer) = comp.layers.iter_mut().find(|l| l.id == AUTO_LEVELS_LAYER_ID) {
                let was = layer.visible;
                layer.visible = false;
                Some(was)
            } else {
                None
            }
        };
        let comp = self.project_model.active_composition().clone();
        let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(
            &comp,
            self.current_frame,
            w,
            h,
            0.0,
            0,
        );
        let (black, white, gamma) = estimate_levels(&rgba);
        if let Some(was) = previous_visible {
            if let Some(layer) = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|l| l.id == AUTO_LEVELS_LAYER_ID)
            {
                layer.visible = was;
            }
        }
        self.apply_levels_layer(black, white, gamma, "自動露光");
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "自動露光 · 黒点 {b} / 白点 {w} / ガンマ {g}（目玉アイコンで比較できます）",
            &[
                &format!("{black:.2}"),
                &format!("{white:.2}"),
                &format!("{gamma:.2}"),
            ],
        );
        self.sync_bindings_logged();
    }

    /// 算出済みの Levels を専用調整レイヤーへ 1 Undo で適用する。
    pub(crate) fn apply_levels_layer(
        &mut self,
        black: f32,
        white: f32,
        gamma: f32,
        undo_label: &str,
    ) {
        let effects = vec![Effect {
            id: "kagari_auto_levels_kernel".to_string(),
            name: "Auto Levels".to_string(),
            effect_type: EffectType::Levels {
                input_black: Animatable::new_constant(black),
                input_white: Animatable::new_constant(white),
                gamma: Animatable::new_constant(gamma),
                output_black: Animatable::new_constant(0.0),
                output_white: Animatable::new_constant(1.0),
            },
            enabled: true,
        }];
        self.apply_adjustment_effects("自動露光 (Auto Levels)", effects, undo_label);
    }

    /// 専用の露出／色合わせ調整レイヤーへ効果を 1 Undo で適用する。
    pub(crate) fn apply_adjustment_effects(
        &mut self,
        layer_name: &str,
        effects: Vec<Effect>,
        undo_label: &str,
    ) {
        let comp = self.project_model.active_composition_mut();
        if let Some(layer) = comp.layers.iter_mut().find(|l| l.id == AUTO_LEVELS_LAYER_ID) {
            layer.name = layer_name.to_string();
            layer.effects = effects;
            layer.visible = true;
            layer.locked = false;
            layer.effects_enabled = true;
        } else {
            let mut layer = Layer::new(
                AUTO_LEVELS_LAYER_ID.to_string(),
                layer_name.to_string(),
                LayerType::AdjustmentLayer,
                comp.duration_frames,
            );
            layer.is_adjustment_layer = true;
            layer.transform.position =
                Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);
            layer.effects = effects;
            comp.layers.push(layer);
        }
        self.mark_project_changed();
        self.history.rename_current_action(undo_label);
        self.advance_tour("auto_levels_current_frame");
        self.refresh_reference_delta();
        self.refresh_flip_delta();
        self.sync_bindings_logged();
    }
}
