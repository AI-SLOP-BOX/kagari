//! 「ルック（Look）」— 1 クリックで作品全体の色と空気を映画的に仕上げる。
//!
//! 調整レイヤー 1 枚に、露光・色・ビネット・粒子・光学収差をひとまとめにした
//! 仕上げスタックを載せる。1 回の押下＝1 つの Undo で、レイヤーの目玉アイコン
//! で「仕上げ前／後」をいつでも瞬時に比較できる。

use super::*;
use kagari_vfx::core::timeline::{Animatable, Effect, EffectType, Layer, LayerType};

const LOOK_LAYER_ID: &str = "kagari_look_grade";
const LOOK_COUNT: u32 = 4;

fn c(v: f32) -> Animatable<f32> {
    Animatable::new_constant(v)
}

fn c4(rgba: [f32; 4]) -> Animatable<[f32; 4]> {
    Animatable::new_constant(rgba)
}

fn fx(name: &str, effect_type: EffectType) -> Effect {
    Effect {
        id: format!("kagari_look_{name}"),
        name: name.to_string(),
        effect_type,
        enabled: true,
    }
}

/// (日本語名, English name)
pub(crate) fn look_name(index: u32) -> (&'static str, &'static str) {
    match index {
        1 => ("シネマ", "Cinema"),
        2 => ("暖色フィルム", "Warm Film"),
        3 => ("クールノワール", "Cool Noir"),
        4 => ("ドリームグロー", "Dream Glow"),
        _ => ("", ""),
    }
}

pub(crate) fn look_effects(index: u32) -> Vec<Effect> {
    match index {
        // 青みをほんの少し効かせた、締まりのあるシネマティック基調。
        1 => vec![
            fx(
                "Levels",
                EffectType::Levels {
                    input_black: c(0.015),
                    input_white: c(0.97),
                    gamma: c(1.05),
                    output_black: c(0.005),
                    output_white: c(0.99),
                },
            ),
            fx(
                "Hue / Saturation",
                EffectType::HueSaturation {
                    hue_shift: c(-6.0),
                    saturation: c(0.10),
                    lightness: c(0.0),
                },
            ),
            fx(
                "Teal Wash",
                EffectType::ColorTint {
                    color: c4([0.45, 0.72, 0.82, 1.0]),
                    intensity: c(9.0),
                },
            ),
            fx(
                "Chromatic Aberration",
                EffectType::ChromaticAberration {
                    shift_r: c(0.9),
                    shift_b: c(-0.9),
                    edge_falloff: c(1.0),
                    iris_linked: false,
                },
            ),
            fx(
                "Vignette",
                EffectType::Vignette {
                    intensity: c(24.0),
                    roundness: c(0.65),
                    feather: c(55.0),
                    color: c4([0.02, 0.03, 0.06, 1.0]),
                },
            ),
            fx(
                "Film Grain",
                EffectType::FilmGrain {
                    intensity: c(0.012),
                    grain_size: 2.0,
                    color_film: false,
                },
            ),
        ],
        // ハロゲンランプのような温かさと、柔らかなハイライトの滲み。
        2 => vec![
            fx(
                "Levels",
                EffectType::Levels {
                    input_black: c(0.01),
                    input_white: c(0.98),
                    gamma: c(1.08),
                    output_black: c(0.01),
                    output_white: c(0.97),
                },
            ),
            fx(
                "Hue / Saturation",
                EffectType::HueSaturation {
                    hue_shift: c(4.0),
                    saturation: c(0.06),
                    lightness: c(0.0),
                },
            ),
            fx(
                "Warm Tint",
                EffectType::ColorTint {
                    color: c4([1.0, 0.70, 0.40, 1.0]),
                    intensity: c(14.0),
                },
            ),
            fx(
                "Halation",
                EffectType::Glow {
                    threshold: c(72.0),
                    radius: c(12.0),
                    intensity: c(16.0),
                    color: c4([1.0, 0.85, 0.65, 1.0]),
                },
            ),
            fx(
                "Vignette",
                EffectType::Vignette {
                    intensity: c(28.0),
                    roundness: c(0.60),
                    feather: c(60.0),
                    color: c4([0.08, 0.03, 0.01, 1.0]),
                },
            ),
            fx(
                "Film Grain",
                EffectType::FilmGrain {
                    intensity: c(0.018),
                    grain_size: 2.0,
                    color_film: true,
                },
            ),
        ],
        // 彩度を落としてコントラストを立たせた、冷たいフィルムノワール。
        3 => vec![
            fx(
                "Levels",
                EffectType::Levels {
                    input_black: c(0.045),
                    input_white: c(0.93),
                    gamma: c(1.12),
                    output_black: c(0.008),
                    output_white: c(0.96),
                },
            ),
            fx(
                "Hue / Saturation",
                EffectType::HueSaturation {
                    hue_shift: c(0.0),
                    saturation: c(-0.48),
                    lightness: c(-0.01),
                },
            ),
            fx(
                "Moonlight Tint",
                EffectType::ColorTint {
                    color: c4([0.52, 0.68, 1.0, 1.0]),
                    intensity: c(14.0),
                },
            ),
            fx(
                "Chromatic Aberration",
                EffectType::ChromaticAberration {
                    shift_r: c(1.2),
                    shift_b: c(-1.2),
                    edge_falloff: c(1.0),
                    iris_linked: false,
                },
            ),
            fx(
                "Vignette",
                EffectType::Vignette {
                    intensity: c(44.0),
                    roundness: c(0.72),
                    feather: c(48.0),
                    color: c4([0.005, 0.015, 0.035, 1.0]),
                },
            ),
            fx(
                "Film Grain",
                EffectType::FilmGrain {
                    intensity: c(0.022),
                    grain_size: 1.0,
                    color_film: false,
                },
            ),
        ],
        // ハイライトが柔らかく滲む、夢見るようなドリームグロー。
        _ => vec![
            fx(
                "Glow Pro",
                EffectType::GlowPro {
                    threshold: c(0.58),
                    radius: c(24.0),
                    intensity: c(0.85),
                },
            ),
            fx(
                "Hue / Saturation",
                EffectType::HueSaturation {
                    hue_shift: c(6.0),
                    saturation: c(0.14),
                    lightness: c(0.02),
                },
            ),
            fx(
                "Pastel Tint",
                EffectType::ColorTint {
                    color: c4([1.0, 0.86, 0.96, 1.0]),
                    intensity: c(9.0),
                },
            ),
            fx(
                "Vignette",
                EffectType::Vignette {
                    intensity: c(18.0),
                    roundness: c(0.55),
                    feather: c(72.0),
                    color: c4([0.06, 0.02, 0.08, 1.0]),
                },
            ),
            fx(
                "Film Grain",
                EffectType::FilmGrain {
                    intensity: c(0.010),
                    grain_size: 2.0,
                    color_film: false,
                },
            ),
        ],
    }
}

impl KagariStudio {
    /// Undo / Redo やプロジェクト復元後、調整レイヤーの名前から適用中ルックを同期する。
    pub(crate) fn reconcile_look_index(&mut self) {
        let name = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| l.id == LOOK_LAYER_ID && l.visible)
            .map(|l| l.name.as_str());
        self.look_index = match name {
            Some(n) if n.contains("シネマ") => 1,
            Some(n) if n.contains("暖色フィルム") => 2,
            Some(n) if n.contains("クールノワール") => 3,
            Some(n) if n.contains("ドリームグロー") => 4,
            _ => 0,
        };
    }

    /// 次の仕上げルックへ切り替える。調整レイヤーが無ければ最前面に一枚作る。
    pub(crate) fn cycle_look(&mut self) {
        self.capture_flip_before("ルック");
        let index = if self.look_index >= LOOK_COUNT {
            1
        } else {
            self.look_index + 1
        };
        let (ja, en) = look_name(index);
        let effects = look_effects(index);
        let comp = self.project_model.active_composition_mut();
        if let Some(layer) = comp.layers.iter_mut().find(|l| l.id == LOOK_LAYER_ID) {
            layer.name = format!("ルック · {ja} / {en}");
            layer.effects = effects;
            layer.visible = true;
            layer.locked = false;
            layer.effects_enabled = true;
        } else {
            let mut layer = Layer::new(
                LOOK_LAYER_ID.to_string(),
                format!("ルック · {ja} / {en}"),
                LayerType::AdjustmentLayer,
                comp.duration_frames,
            );
            layer.is_adjustment_layer = true;
            layer.transform.position =
                Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);
            layer.effects = effects;
            // ソフトウェアレンダラは layers の末尾から順に合成するため、末尾が最前面。
            comp.layers.push(layer);
        }
        self.look_index = index;
        self.mark_project_changed();
        self.history.rename_current_action(&format!("ルック · {ja}"));
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "ルック {n} · {name} で仕上げました（目玉アイコンで比較できます）",
            &[&index.to_string(), ja],
        );
        self.advance_tour("look_cycle");
        self.refresh_reference_delta();
        self.refresh_flip_delta();
        self.sync_bindings_logged();
    }

    /// 仕上げルックを外して元の絵に戻す。
    pub(crate) fn reset_look(&mut self) {
        let existed = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|l| l.id == LOOK_LAYER_ID);
        if !existed && self.look_index == 0 {
            self.asset_status = crate::ame_studio_rust_i18n::tr("適用中のルックがありません");
            self.sync_bindings_logged();
            return;
        }
        self.capture_flip_before("ルックリセット");
        self.project_model
            .active_composition_mut()
            .layers
            .retain(|l| l.id != LOOK_LAYER_ID);
        if self.selected_layer_id.as_deref() == Some(LOOK_LAYER_ID) {
            self.selected_layer_id = None;
        }
        self.look_index = 0;
        self.mark_project_changed();
        self.name_last_history_action("ルックをリセット");
        self.asset_status = crate::ame_studio_rust_i18n::tr("ルックをリセットしました");
        self.refresh_reference_delta();
        self.refresh_flip_delta();
        self.sync_bindings_logged();
    }
}
