//! ショットプリセット — 1 クリックで別の美術設計の VFX ショットを組み立てる。
//!
//! 既存の VFX サンプルシーン（Saber + 3D 押し出し + 光の粒 + フレア +
//! タイトル + SfM カメラ + DAG）を土台に、背景・ライトリーク・粒子・
//! レンズフレア・タイトル・仕上げルックをまとめて着せ替える。
//! 初回起動直後に「絵が違う」を体感できることが目的。

use super::*;
use kagari_vfx::core::timeline::{Animatable, EffectType, Layer, LayerType};

struct ShotPalette {
    id: &'static str,
    ja: &'static str,
    en: &'static str,
    bg: [[f32; 3]; 3],
    leak: [[f32; 3]; 3],
    sweep: [f32; 5],
    particle_color: [[f32; 4]; 2],
    particle_rate: f32,
    particle_speed: f32,
    particle_gravity: [f32; 2],
    flare_color: [f32; 4],
    flare_intensity: f32,
    title: &'static str,
    title_color: [f32; 4],
    title_glow: [f32; 3],
    look: u32,
    shape_color: [f32; 4],
    shape_stroke: [f32; 4],
}

fn palettes() -> [ShotPalette; 3] {
    [
        ShotPalette {
            id: "shot_neon",
            ja: "ネオン東京",
            en: "Neon Tokyo",
            bg: [
                [0.005, 0.005, 0.020],
                [0.050, 0.012, 0.140],
                [0.200, 0.070, 0.450],
            ],
            leak: [
                [0.050, 0.000, 0.040],
                [1.000, 0.140, 0.550],
                [1.000, 0.550, 0.900],
            ],
            sweep: [24.0, 0.22, 0.09, 0.42, 0.16],
            particle_color: [
                [0.250, 0.850, 1.000, 0.95],
                [0.850, 0.250, 1.000, 0.0],
            ],
            particle_rate: 130.0,
            particle_speed: 95.0,
            particle_gravity: [4.0, -4.0],
            flare_color: [0.90, 0.30, 1.00, 1.0],
            flare_intensity: 1.45,
            title: "NEON",
            title_color: [0.85, 0.95, 1.00, 1.0],
            title_glow: [0.55, 26.0, 1.80],
            look: 4,
            shape_color: [0.22, 0.08, 0.55, 0.92],
            shape_stroke: [0.95, 0.30, 1.00, 1.0],
        },
        ShotPalette {
            id: "shot_embers",
            ja: "黄金の火の粉",
            en: "Golden Embers",
            bg: [
                [0.020, 0.008, 0.003],
                [0.090, 0.032, 0.008],
                [0.300, 0.130, 0.035],
            ],
            leak: [
                [0.060, 0.020, 0.000],
                [0.950, 0.420, 0.080],
                [1.000, 0.820, 0.350],
            ],
            sweep: [38.0, 0.26, 0.14, 0.46, 0.18],
            particle_color: [
                [1.000, 0.850, 0.350, 0.95],
                [1.000, 0.250, 0.050, 0.0],
            ],
            particle_rate: 180.0,
            particle_speed: 76.0,
            particle_gravity: [0.0, -14.0],
            flare_color: [1.00, 0.65, 0.25, 1.0],
            flare_intensity: 1.30,
            title: "IGNITE",
            title_color: [1.00, 0.88, 0.65, 1.0],
            title_glow: [0.58, 26.0, 1.60],
            look: 2,
            shape_color: [0.45, 0.18, 0.04, 0.92],
            shape_stroke: [1.00, 0.70, 0.25, 1.0],
        },
        ShotPalette {
            id: "shot_noir",
            ja: "鋼のノワール",
            en: "Steel Noir",
            bg: [
                [0.006, 0.008, 0.012],
                [0.025, 0.035, 0.048],
                [0.100, 0.150, 0.200],
            ],
            leak: [
                [0.010, 0.020, 0.030],
                [0.450, 0.620, 0.780],
                [0.850, 0.940, 1.000],
            ],
            sweep: [18.0, 0.30, 0.07, 0.35, 0.12],
            particle_color: [
                [0.750, 0.850, 0.950, 0.70],
                [0.300, 0.400, 0.500, 0.0],
            ],
            particle_rate: 65.0,
            particle_speed: 45.0,
            particle_gravity: [0.0, -3.0],
            flare_color: [0.65, 0.82, 1.00, 1.0],
            flare_intensity: 1.00,
            title: "NOIR",
            title_color: [0.90, 0.94, 1.00, 1.0],
            title_glow: [0.70, 22.0, 0.90],
            look: 3,
            shape_color: [0.10, 0.14, 0.20, 0.92],
            shape_stroke: [0.65, 0.80, 0.95, 1.0],
        },
    ]
}

impl KagariStudio {
    /// `1..=3` のショットプリセットを読み込む。既存レイヤーは置き換える。
    pub(crate) fn load_shot_preset(&mut self, preset: u32) {
        let Some(p) = palettes().into_iter().nth((preset.saturating_sub(1)) as usize) else {
            return;
        };
        self.capture_flip_before("ショットプリセット");
        // デモシーン構築中の複数 mark_project_changed を 1 つの Undo に束ねる。
        let before = self.project_model.clone();
        self.history_interaction_snapshot = Some(before);
        self.history_interaction_cancel_state =
            Some((self.project_is_dirty, self.save_status.clone()));
        self.project_model.active_composition_mut().layers.clear();
        self.variation_state = VariationState::default();
        self.look_index = 0;
        self.load_demo_vfx_scene();

        let comp = self.project_model.active_composition_mut();
        for layer in &mut comp.layers {
            if layer.name.contains("背景グラデーション") {
                for effect in &mut layer.effects {
                    if let EffectType::GradientMap {
                        low_color,
                        mid_color,
                        high_color,
                    } = &mut effect.effect_type
                    {
                        *low_color = Animatable::new_constant(p.bg[0]);
                        *mid_color = Animatable::new_constant(p.bg[1]);
                        *high_color = Animatable::new_constant(p.bg[2]);
                    }
                }
            } else if layer.name.contains("ライトリーク") {
                for effect in &mut layer.effects {
                    match &mut effect.effect_type {
                        EffectType::GradientMap {
                            low_color,
                            mid_color,
                            high_color,
                        } => {
                            *low_color = Animatable::new_constant(p.leak[0]);
                            *mid_color = Animatable::new_constant(p.leak[1]);
                            *high_color = Animatable::new_constant(p.leak[2]);
                        }
                        EffectType::LightSweep {
                            direction_deg,
                            center,
                            width,
                            sweep_intensity,
                            edge_intensity,
                        } => {
                            *direction_deg = Animatable::new_constant(p.sweep[0]);
                            *center = Animatable::new_constant(p.sweep[1]);
                            *width = Animatable::new_constant(p.sweep[2]);
                            *sweep_intensity = Animatable::new_constant(p.sweep[3]);
                            *edge_intensity = Animatable::new_constant(p.sweep[4]);
                        }
                        EffectType::GlowPro {
                            threshold,
                            radius,
                            intensity,
                        } => {
                            *threshold = Animatable::new_constant(0.72);
                            *radius = Animatable::new_constant(28.0);
                            *intensity = Animatable::new_constant(0.6);
                        }
                        _ => {}
                    }
                }
            } else if layer.name.contains("レンズフレア") {
                for effect in &mut layer.effects {
                    if let EffectType::LensFlare {
                        color, intensity, ..
                    } = &mut effect.effect_type
                    {
                        *color = Animatable::new_constant(p.flare_color);
                        *intensity = Animatable::new_constant(p.flare_intensity);
                    }
                }
            }

            match &mut layer.layer_type {
                LayerType::Particle { emitter } => {
                    emitter.rate = p.particle_rate;
                    emitter.speed = p.particle_speed;
                    emitter.color_start = p.particle_color[0];
                    emitter.color_end = p.particle_color[1];
                    emitter.gravity = p.particle_gravity;
                }
                LayerType::Text { text, color, .. } => {
                    *text = p.title.to_string();
                    *color = p.title_color;
                }
                LayerType::Shape {
                    color,
                    stroke_color,
                    extrusion_depth,
                    ..
                } if *extrusion_depth > 0.0 => {
                    *color = p.shape_color;
                    *stroke_color = p.shape_stroke;
                }
                _ => {}
            }
            if matches!(layer.layer_type, LayerType::Text { .. }) {
                for effect in &mut layer.effects {
                    if let EffectType::GlowPro {
                        threshold,
                        radius,
                        intensity,
                    } = &mut effect.effect_type
                    {
                        *threshold = Animatable::new_constant(p.title_glow[0]);
                        *radius = Animatable::new_constant(p.title_glow[1]);
                        *intensity = Animatable::new_constant(p.title_glow[2]);
                    }
                }
            }
        }

        // 仕上げルックも 1 枚の調整レイヤーとして同じ Undo にまとめる。
        let (ja, en) = crate::ame_studio_look_feel::look_name(p.look);
        let mut look_layer = Layer::new(
            "kagari_look_grade".to_string(),
            format!("ルック · {ja} / {en}"),
            LayerType::AdjustmentLayer,
            comp.duration_frames,
        );
        look_layer.is_adjustment_layer = true;
        look_layer.transform.position =
            Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);
        look_layer.effects = crate::ame_studio_look_feel::look_effects(p.look);
        comp.layers.push(look_layer);
        self.look_index = p.look;

        self.mark_project_changed_without_history();
        self.finish_history_interaction(&format!("ショットプリセット · {}", p.ja));
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "ショットプリセット · {}（{}）を読み込みました",
            &[p.ja, p.en],
        );
        self.engine_hub_status = self.asset_status.clone();
        self.refresh_reference_delta();
        self.refresh_flip_delta();
        self.sync_bindings_logged();
    }
}
