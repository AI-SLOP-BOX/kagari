//! VFX サンプルシーンを「シネマティックな 1 ショット」へ仕上げる追加レイヤー群。
//!
//! 背景グラデーション + Saber + 3D 押し出しだけでは「動くデモ」の域を出ない。
//! 光の粒（パーティクル）、アナモルフィックフレア、グロー付きタイトルを重ねる
//! ことで、初回起動・チュートリアル・変奏（Shift+V）の探索が一気に絵になる。

use super::*;
use kagari_vfx::core::timeline::{Animatable, Effect, EffectType, LayerType};

impl KagariStudio {
    /// `load_demo_vfx_scene` の終盤で呼ばれる。選択中レイヤーは呼び出し側で
    /// Saber に戻すため、ここでは追加レイヤーの構築だけに専念する。
    pub(crate) fn decorate_demo_shot(&mut self) {
        self.tune_demo_background();
        self.tune_demo_light_leak();
        self.decorate_demo_particles();
        self.add_ae_generator_layer(6, "アナモルフィック・レンズフレア (Add)");
        self.decorate_demo_title();
    }

    /// 背景ネビューラの GradientMap は明るい青が標準だが、1 ショットの主役を
    /// 引き立てるため深い夜空のレンジへ寄せる（GPU / CPU いずれでも露出を維持）。
    fn tune_demo_background(&mut self) {
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.name.contains("背景グラデーション"))
        else {
            return;
        };
        for effect in &mut layer.effects {
            if let EffectType::GradientMap {
                low_color,
                mid_color,
                high_color,
            } = &mut effect.effect_type
            {
                *low_color = Animatable::new_constant([0.005, 0.008, 0.018]);
                *mid_color = Animatable::new_constant([0.025, 0.065, 0.145]);
                *high_color = Animatable::new_constant([0.105, 0.225, 0.380]);
            }
        }
    }

    /// 生成直後のライトリークは帯が太く画面全体が明るくなりすぎるため、
    /// 左端を斜めに横切る細い暖色ストリークへ寄せる（主役は Saber と 3D）。
    fn tune_demo_light_leak(&mut self) {
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| l.name.contains("ライトリーク"))
        else {
            return;
        };
        for effect in &mut layer.effects {
            match &mut effect.effect_type {
                EffectType::LightSweep {
                    direction_deg,
                    center,
                    width,
                    sweep_intensity,
                    edge_intensity,
                } => {
                    *direction_deg = Animatable::new_constant(24.0);
                    *center = Animatable::new_constant(0.20);
                    *width = Animatable::new_constant(0.11);
                    *sweep_intensity = Animatable::new_constant(0.42);
                    *edge_intensity = Animatable::new_constant(0.16);
                }
                EffectType::GradientMap {
                    low_color,
                    mid_color,
                    high_color,
                } => {
                    *low_color = Animatable::new_constant([0.03, 0.015, 0.02]);
                    *mid_color = Animatable::new_constant([0.78, 0.32, 0.12]);
                    *high_color = Animatable::new_constant([1.0, 0.80, 0.46]);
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
    }

    fn decorate_demo_particles(&mut self) {
        self.add_particle_layer();
        let Some(selected) = self.selected_layer_id.clone() else {
            return;
        };
        let comp = self.project_model.active_composition_mut();
        let Some(layer) = comp.layers.iter_mut().find(|l| l.id == selected) else {
            return;
        };
        if let LayerType::Particle { emitter } = &mut layer.layer_type {
            // 画面下部から舞い上がる金〜水色の光の粒。Add ブレンドで発光させる。
            emitter.rate = 120.0;
            emitter.max_particles = 600;
            emitter.lifetime = 4.6;
            emitter.lifetime_variance = 0.45;
            emitter.speed = 82.0;
            emitter.speed_variance = 0.8;
            emitter.spread_degrees = 360.0;
            emitter.shape = kagari_vfx::core::particle_system::EmitterShape::Box;
            emitter.emitter_size = [1400.0, 360.0];
            emitter.gravity = [0.0, -6.0];
            emitter.wind = [10.0, -8.0];
            emitter.turbulence = 20.0;
            emitter.drag = 0.2;
            emitter.color_start = [1.0, 0.86, 0.55, 0.95];
            emitter.color_end = [0.35, 0.72, 1.0, 0.0];
            emitter.size_start = 6.0;
            emitter.size_end = 1.4;
            emitter.opacity_start = 0.92;
            emitter.opacity_end = 0.0;
            emitter.blend_mode = 1;
            emitter.trail_length = 3;
        }
        // 粒は画面下寄りから立ち上るよう、エミッタの中心を少し下げる。
        layer.transform.position = Animatable::new_constant([
            (comp.width as f32) * 0.5,
            (comp.height as f32) * 0.72,
        ]);
    }

    fn decorate_demo_title(&mut self) {
        let (comp_w, comp_h) = {
            let comp = self.project_model.active_composition();
            (comp.width as f64, comp.height as f64)
        };
        let text = "KAGARI";
        let family = "Inter";
        let font_size = 92u32;
        let tracking = 18.0f32;
        let center = [comp_w * 0.5, comp_h * 0.80];
        let position = kagari_vfx::core::font_rasterizer::with_font_rasterizer(|fonts| {
            let resolved = fonts.resolve_text_family(family, text);
            match fonts.rasterize_text(&resolved, text, font_size as f32, [1.0; 4], tracking) {
                Some((w, h, pixels)) => {
                    let (mut left, mut top, mut right, mut bottom) = (w, h, 0u32, 0u32);
                    for (i, px) in pixels.as_chunks::<4>().0.iter().enumerate() {
                        if px[3] != 0 {
                            let (x, y) = (i as u32 % w, i as u32 / w);
                            left = left.min(x);
                            top = top.min(y);
                            right = right.max(x + 1);
                            bottom = bottom.max(y + 1);
                        }
                    }
                    [
                        center[0] - f64::from(left + right) * 0.5,
                        center[1] - f64::from(top + bottom) * 0.5,
                    ]
                }
                None => [center[0] - comp_w * 0.5, center[1] - comp_h * 0.5],
            }
        });
        self.add_canvas_layer(
            "タイトル KAGARI".to_owned(),
            LayerType::Text {
                text: text.to_owned(),
                font_size,
                color: [0.96, 0.98, 1.0, 1.0],
                font_family: family.to_owned(),
                tracking,
                leading: 1.2,
                align: 0,
                stroke_color: [0.05, 0.12, 0.2, 1.0],
                stroke_width: 0.0,
                text_on_path: false,
                vertical: false,
            },
            position,
        );
        let Some(title_id) = self.selected_layer_id.clone() else {
            return;
        };
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == title_id)
        {
            layer.effects.push(Effect {
                id: "demo_title_glow".to_owned(),
                name: "Title Glow".to_owned(),
                effect_type: EffectType::GlowPro {
                    threshold: Animatable::new_constant(0.62),
                    radius: Animatable::new_constant(26.0),
                    intensity: Animatable::new_constant(1.7),
                },
                enabled: true,
            });
        }
        self.mark_project_changed();
    }
}
