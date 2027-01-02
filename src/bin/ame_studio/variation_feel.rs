//! 「変奏（Variation）」— 1 回の操作で構図と光を品位よく切り替える。
//!
//! VFX 編集で「実際に触っていて楽しい」瞬間は、値を一つずつ埋める作業ではなく
//! 「今の絵の別の表情を一発で見て、気に入ったら微調整する」探索のループにある。
//! 変奏は起点スナップショットから毎回再計算するため、何回押してもドリフト／破綻
//! せず、1 回の操作＝1 つの Undo で戻せる。テキストの可読性と露出も保護する。

use super::*;
use kagari_vfx::core::timeline::{EffectType, LayerType};

/// 変奏の起点。プロジェクト generation が変わったら再取得する。
#[derive(Clone, Default)]
pub(crate) struct VariationState {
    pub(crate) index: u32,
    pub(crate) base_generation: u64,
    base: Vec<VariationLayerBase>,
}

#[derive(Clone)]
struct VariationParticleBase {
    rate: f32,
    speed: f32,
    size_start: f32,
    color_start: [f32; 4],
    color_end: [f32; 4],
}

#[derive(Clone)]
struct VariationLayerBase {
    id: String,
    is_text: bool,
    is_backdrop: bool,
    position: [f32; 2],
    scale: [f32; 2],
    rotation: f32,
    opacity: f32,
    light_sweep: Option<[f32; 5]>,
    tint_intensity: Option<f32>,
    glow_pro: Option<[f32; 2]>,
    glow: Option<[f32; 2]>,
    hue_sat: Option<[f32; 2]>,
    lens_flare: Option<[f32; 3]>,
    lens_flare_color: Option<[f32; 4]>,
    particle: Option<VariationParticleBase>,
    color: Option<[f32; 4]>,
}

/// 既存キーフレームのあるトラックは、自動キーが無効な間は触らない
/// （変奏が元のアニメーション曲線を壊さないようにする）。
fn variation_track_editable<T: Clone>(track: &kagari_vfx::core::timeline::Animatable<T>, auto_key: bool) -> bool {
    auto_key || track.keyframes().is_none()
}

/// 決定論的 0..1 乱数。同じ `index` + `layer_id` なら常に同じ表情になる。
fn variation_unit(seed: u32, tag: u32) -> f64 {
    let mut x = (seed ^ tag.wrapping_mul(0x9E37_79B9)).wrapping_add(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    f64::from(x) / f64::from(u32::MAX)
}

fn variation_signed(seed: u32, tag: u32) -> f64 {
    variation_unit(seed, tag) * 2.0 - 1.0
}

fn variation_layer_tag(id: &str) -> u32 {
    let mut h = 2_166_136_261u32;
    for byte in id.bytes() {
        h ^= u32::from(byte);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

fn clamp_f32(v: f64, lo: f32, hi: f32) -> f32 {
    (v.clamp(f64::from(lo), f64::from(hi))) as f32
}

/// 輝度を保ったまま色相を回す（SVG feColorMatrix の hueRotate と同じ行列）。
fn rotate_hue(rgb: [f32; 3], degrees: f32) -> [f32; 3] {
    let angle = f64::from(degrees).to_radians();
    let (sin, cos) = angle.sin_cos();
    let m = [
        [0.213 + cos * 0.787 - sin * 0.213, 0.715 - cos * 0.715 - sin * 0.715, 0.072 - cos * 0.072 + sin * 0.928],
        [0.213 - cos * 0.213 + sin * 0.143, 0.715 + cos * 0.285 + sin * 0.140, 0.072 - cos * 0.072 - sin * 0.283],
        [0.213 - cos * 0.213 - sin * 0.787, 0.715 - cos * 0.715 + sin * 0.715, 0.072 + cos * 0.928 + sin * 0.072],
    ];
    let r = f64::from(rgb[0]);
    let g = f64::from(rgb[1]);
    let b = f64::from(rgb[2]);
    [
        (m[0][0] * r + m[0][1] * g + m[0][2] * b).clamp(0.0, 1.0) as f32,
        (m[1][0] * r + m[1][1] * g + m[1][2] * b).clamp(0.0, 1.0) as f32,
        (m[2][0] * r + m[2][1] * g + m[2][2] * b).clamp(0.0, 1.0) as f32,
    ]
}

impl KagariStudio {
    fn capture_variation_base(&mut self) {
        if self.variation_state.base_generation == self.project_generation
            && !self.variation_state.base.is_empty()
        {
            return;
        }
        let frame = self.current_frame;
        let base = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|layer| layer.visible && !layer.locked && !layer.is_adjustment_layer)
            .map(|layer| VariationLayerBase {
                id: layer.id.clone(),
                is_text: matches!(layer.layer_type, LayerType::Text { .. }),
                is_backdrop: matches!(layer.layer_type, LayerType::Solid { .. })
                    && layer.transform.scale.value_at(frame)[0] >= 99.0,
                position: layer.transform.position.value_at(frame),
                scale: layer.transform.scale.value_at(frame),
                rotation: layer.transform.rotation.value_at(frame),
                opacity: layer.transform.opacity.value_at(frame),
                light_sweep: layer.effects.iter().find_map(|effect| {
                    if let EffectType::LightSweep {
                        direction_deg,
                        center,
                        width,
                        sweep_intensity,
                        edge_intensity,
                    } = &effect.effect_type
                    {
                        Some([
                            direction_deg.value_at(frame),
                            center.value_at(frame),
                            width.value_at(frame),
                            sweep_intensity.value_at(frame),
                            edge_intensity.value_at(frame),
                        ])
                    } else {
                        None
                    }
                }),
                tint_intensity: layer.effects.iter().find_map(|effect| {
                    if let EffectType::ColorTint { intensity, .. } = &effect.effect_type {
                        Some(intensity.value_at(frame))
                    } else {
                        None
                    }
                }),
                glow_pro: layer.effects.iter().find_map(|effect| {
                    if let EffectType::GlowPro {
                        radius, intensity, ..
                    } = &effect.effect_type
                    {
                        Some([intensity.value_at(frame), radius.value_at(frame)])
                    } else {
                        None
                    }
                }),
                hue_sat: layer.effects.iter().find_map(|effect| {
                    if let EffectType::HueSaturation {
                        hue_shift,
                        saturation,
                        ..
                    } = &effect.effect_type
                    {
                        Some([hue_shift.value_at(frame), saturation.value_at(frame)])
                    } else {
                        None
                    }
                }),
                glow: layer.effects.iter().find_map(|effect| {
                    if let EffectType::Glow {
                        radius, intensity, ..
                    } = &effect.effect_type
                    {
                        Some([intensity.value_at(frame), radius.value_at(frame)])
                    } else {
                        None
                    }
                }),
                lens_flare: layer.effects.iter().find_map(|effect| {
                    if let EffectType::LensFlare {
                        position_x,
                        position_y,
                        intensity,
                        ..
                    } = &effect.effect_type
                    {
                        Some([
                            position_x.value_at(frame),
                            position_y.value_at(frame),
                            intensity.value_at(frame),
                        ])
                    } else {
                        None
                    }
                }),
                lens_flare_color: layer.effects.iter().find_map(|effect| {
                    if let EffectType::LensFlare { color, .. } = &effect.effect_type {
                        Some(color.value_at(frame))
                    } else {
                        None
                    }
                }),
                particle: match &layer.layer_type {
                    LayerType::Particle { emitter } => Some(VariationParticleBase {
                        rate: emitter.rate,
                        speed: emitter.speed,
                        size_start: emitter.size_start,
                        color_start: emitter.color_start,
                        color_end: emitter.color_end,
                    }),
                    _ => None,
                },
                color: match &layer.layer_type {
                    LayerType::Shape { color, .. } if !matches!(layer.layer_type, LayerType::Text { .. }) => Some(*color),
                    LayerType::Solid { color } if !matches!(layer.layer_type, LayerType::Text { .. }) => Some(*color),
                    _ => None,
                },
            })
            .collect();
        self.variation_state.base = base;
        self.variation_state.base_generation = self.project_generation;
    }

    /// 1 回のクリックで「別の表情」へ切り替える。ベースから毎回再計算するので
    /// 押し続けても構図が暴れない。
    pub(crate) fn cycle_variation(&mut self) {
        self.capture_variation_base();
        if self.variation_state.base.is_empty() {
            self.asset_status = crate::ame_studio_rust_i18n::tr(
                "変奏できる表示レイヤーがありません",
            );
            self.sync_bindings_logged();
            return;
        }
        self.capture_flip_before("変奏");
        let index = self.variation_state.index.wrapping_add(1).max(1);
        let frame = self.current_frame;
        let auto_key = self.auto_keyframe_enabled;
        let comp = self.project_model.active_composition();
        let center = [f64::from(comp.width) * 0.5, f64::from(comp.height) * 0.5];
        let max_shift = f64::from(comp.width.min(comp.height)) * 0.045;
        let base = self.variation_state.base.clone();

        for item in &base {
            let seed = index ^ variation_layer_tag(&item.id);
            let Some(layer) = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == item.id && !layer.locked)
            else {
                continue;
            };

            let position = if item.is_backdrop {
                item.position
            } else if item.is_text {
                // 文字は可読性を守るため、わずかな位置揺れだけに留める。
                [
                    clamp_f32(
                        f64::from(item.position[0]) + variation_signed(seed, 11) * 2.0,
                        -100_000.0,
                        100_000.0,
                    ),
                    clamp_f32(
                        f64::from(item.position[1]) + variation_signed(seed, 12) * 2.0,
                        -100_000.0,
                        100_000.0,
                    ),
                ]
            } else {
                let dx = f64::from(item.position[0]) - center[0];
                let dy = f64::from(item.position[1]) - center[1];
                let angle = variation_signed(seed, 1) * 0.18;
                let radius = 1.0 + variation_signed(seed, 2) * 0.16;
                let (s, c) = angle.sin_cos();
                let rx = (dx * c - dy * s) * radius;
                let ry = (dx * s + dy * c) * radius;
                let len = rx.hypot(ry).max(1e-6);
                let damp = (len.min(max_shift)) / len;
                let drift_x = variation_signed(seed, 13) * max_shift;
                let drift_y = variation_signed(seed, 14) * max_shift;
                [
                    clamp_f32(center[0] + rx * damp + drift_x, -100_000.0, 100_000.0),
                    clamp_f32(center[1] + ry * damp + drift_y, -100_000.0, 100_000.0),
                ]
            };
            if variation_track_editable(&layer.transform.position, auto_key) {
                set_animatable_at_frame_auto_key(
                    &mut layer.transform.position,
                    frame,
                    position,
                    auto_key,
                );
            }

            if item.is_backdrop {
                // フルフレーム背景は拡大のみ（縮小・回転で端を見せない）。
                if variation_track_editable(&layer.transform.scale, auto_key) {
                    let grow = 1.0 + variation_unit(seed, 3) * 0.06;
                    set_animatable_at_frame_auto_key(
                        &mut layer.transform.scale,
                        frame,
                        [
                            clamp_f32(f64::from(item.scale[0]) * grow, 100.0, 400.0),
                            clamp_f32(f64::from(item.scale[1]) * grow, 100.0, 400.0),
                        ],
                        auto_key,
                    );
                }
            } else if !item.is_text {
                if variation_track_editable(&layer.transform.scale, auto_key) {
                    let scale_factor = 1.0 + variation_signed(seed, 3) * 0.10;
                    set_animatable_at_frame_auto_key(
                        &mut layer.transform.scale,
                        frame,
                        [
                            clamp_f32(f64::from(item.scale[0]) * scale_factor, 10.0, 400.0),
                            clamp_f32(f64::from(item.scale[1]) * scale_factor, 10.0, 400.0),
                        ],
                        auto_key,
                    );
                }
                if variation_track_editable(&layer.transform.rotation, auto_key) {
                    set_animatable_at_frame_auto_key(
                        &mut layer.transform.rotation,
                        frame,
                        clamp_f32(f64::from(item.rotation) + variation_signed(seed, 4) * 14.0, -360.0, 360.0),
                        auto_key,
                    );
                }
                if variation_track_editable(&layer.transform.opacity, auto_key) {
                    set_animatable_at_frame_auto_key(
                        &mut layer.transform.opacity,
                        frame,
                        clamp_f32(f64::from(item.opacity) * (1.0 - variation_unit(seed, 5) * 0.08), 40.0, 100.0),
                        auto_key,
                    );
                }
            }

            if let Some(base_color) = item.color {
                if !item.is_backdrop {
                    let hue = variation_signed(seed, 15) * 40.0;
                    let rgb = rotate_hue([base_color[0], base_color[1], base_color[2]], hue as f32);
                    let new_color = [rgb[0], rgb[1], rgb[2], base_color[3]];
                    match &mut layer.layer_type {
                        LayerType::Shape { color, .. } => *color = new_color,
                        LayerType::Solid { color } => *color = new_color,
                        _ => {}
                    }
                }
            }

            if let Some(base_ls) = item.light_sweep {
                for effect in &mut layer.effects {
                    if let EffectType::LightSweep {
                        direction_deg,
                        width,
                        sweep_intensity,
                        edge_intensity,
                        ..
                    } = &mut effect.effect_type
                    {
                        set_animatable_at_frame_auto_key(
                            direction_deg,
                            frame,
                            (f64::from(base_ls[0]) + variation_signed(seed, 6) * 22.0)
                                .rem_euclid(360.0) as f32,
                            auto_key,
                        );
                        set_animatable_at_frame_auto_key(
                            width,
                            frame,
                            clamp_f32(f64::from(base_ls[2]) * (1.0 + variation_signed(seed, 7) * 0.35), 0.06, 0.42),
                            auto_key,
                        );
                        set_animatable_at_frame_auto_key(
                            sweep_intensity,
                            frame,
                            clamp_f32(f64::from(base_ls[3]) * (1.0 + variation_signed(seed, 8) * 0.25), 0.45, 1.0),
                            auto_key,
                        );
                        set_animatable_at_frame_auto_key(
                            edge_intensity,
                            frame,
                            clamp_f32(f64::from(base_ls[4]) * (1.0 + variation_signed(seed, 9) * 0.35), 0.10, 0.55),
                            auto_key,
                        );
                    }
                }
            }

            if let Some(base_tint) = item.tint_intensity {
                for effect in &mut layer.effects {
                    if let EffectType::ColorTint { intensity, .. } = &mut effect.effect_type {
                        set_animatable_at_frame_auto_key(
                            intensity,
                            frame,
                            clamp_f32(f64::from(base_tint) * (1.0 + variation_signed(seed, 10) * 0.25), 0.0, 1.0),
                            auto_key,
                        );
                    }
                }
            }

            if let Some(base_gp) = item.glow_pro {
                for effect in &mut layer.effects {
                    if let EffectType::GlowPro {
                        radius, intensity, ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(intensity, auto_key) {
                            set_animatable_at_frame_auto_key(
                                intensity,
                                frame,
                                clamp_f32(f64::from(base_gp[0]) * (1.0 + variation_signed(seed, 16) * 0.28), 0.6, 5.0),
                                auto_key,
                            );
                        }
                        if variation_track_editable(radius, auto_key) {
                            set_animatable_at_frame_auto_key(
                                radius,
                                frame,
                                clamp_f32(f64::from(base_gp[1]) * (1.0 + variation_signed(seed, 17) * 0.22), 8.0, 72.0),
                                auto_key,
                            );
                        }
                    }
                }
            }

            if let Some(base_hs) = item.hue_sat {
                for effect in &mut layer.effects {
                    if let EffectType::HueSaturation {
                        hue_shift,
                        saturation,
                        ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(hue_shift, auto_key) {
                            let shifted = (f64::from(base_hs[0]) + variation_signed(seed, 18) * 18.0 + 180.0)
                                .rem_euclid(360.0)
                                - 180.0;
                            set_animatable_at_frame_auto_key(hue_shift, frame, shifted as f32, auto_key);
                        }
                        if variation_track_editable(saturation, auto_key) {
                            set_animatable_at_frame_auto_key(
                                saturation,
                                frame,
                                clamp_f32(f64::from(base_hs[1]) * (1.0 + variation_signed(seed, 19) * 0.18), 0.0, 2.0),
                                auto_key,
                            );
                        }
                    }
                }
            }

            if let Some(base_glow) = item.glow {
                for effect in &mut layer.effects {
                    if let EffectType::Glow {
                        radius, intensity, ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(intensity, auto_key) {
                            set_animatable_at_frame_auto_key(
                                intensity,
                                frame,
                                clamp_f32(f64::from(base_glow[0]) * (1.0 + variation_signed(seed, 20) * 0.25), 0.0, 100.0),
                                auto_key,
                            );
                        }
                        if variation_track_editable(radius, auto_key) {
                            set_animatable_at_frame_auto_key(
                                radius,
                                frame,
                                clamp_f32(f64::from(base_glow[1]) * (1.0 + variation_signed(seed, 21) * 0.20), 0.0, 200.0),
                                auto_key,
                            );
                        }
                    }
                }
            }

            if let Some(base_flare) = item.lens_flare {
                for effect in &mut layer.effects {
                    if let EffectType::LensFlare {
                        position_x,
                        position_y,
                        intensity,
                        link_to_light,
                        ..
                    } = &mut effect.effect_type
                    {
                        if link_to_light.is_none() {
                            if variation_track_editable(position_x, auto_key) {
                                set_animatable_at_frame_auto_key(
                                    position_x,
                                    frame,
                                    clamp_f32(f64::from(base_flare[0]) + variation_signed(seed, 22) * 0.06, 0.05, 0.95),
                                    auto_key,
                                );
                            }
                            if variation_track_editable(position_y, auto_key) {
                                set_animatable_at_frame_auto_key(
                                    position_y,
                                    frame,
                                    clamp_f32(f64::from(base_flare[1]) + variation_signed(seed, 23) * 0.06, 0.05, 0.95),
                                    auto_key,
                                );
                            }
                        }
                        if variation_track_editable(intensity, auto_key) {
                            set_animatable_at_frame_auto_key(
                                intensity,
                                frame,
                                clamp_f32(f64::from(base_flare[2]) * (1.0 + variation_signed(seed, 24) * 0.25), 0.1, 3.0),
                                auto_key,
                            );
                        }
                    }
                }
            }

            if let Some(base_flare_color) = item.lens_flare_color {
                let hue = variation_signed(seed, 25) * 30.0;
                let rgb = rotate_hue(
                    [base_flare_color[0], base_flare_color[1], base_flare_color[2]],
                    hue as f32,
                );
                let new_color = [rgb[0], rgb[1], rgb[2], base_flare_color[3]];
                for effect in &mut layer.effects {
                    if let EffectType::LensFlare { color, .. } = &mut effect.effect_type {
                        if variation_track_editable(color, auto_key) {
                            set_animatable_at_frame_auto_key(color, frame, new_color, auto_key);
                        }
                    }
                }
            }

            if let Some(base_particle) = &item.particle {
                if let LayerType::Particle { emitter } = &mut layer.layer_type {
                    emitter.rate = clamp_f32(
                        f64::from(base_particle.rate) * (1.0 + variation_signed(seed, 26) * 0.20),
                        1.0,
                        5000.0,
                    );
                    emitter.speed = clamp_f32(
                        f64::from(base_particle.speed) * (1.0 + variation_signed(seed, 27) * 0.20),
                        0.0,
                        2000.0,
                    );
                    emitter.size_start = clamp_f32(
                        f64::from(base_particle.size_start) * (1.0 + variation_signed(seed, 28) * 0.20),
                        0.5,
                        200.0,
                    );
                    let hue_start = variation_signed(seed, 29) * 35.0;
                    let rgb_s = rotate_hue(
                        [
                            base_particle.color_start[0],
                            base_particle.color_start[1],
                            base_particle.color_start[2],
                        ],
                        hue_start as f32,
                    );
                    emitter.color_start = [rgb_s[0], rgb_s[1], rgb_s[2], base_particle.color_start[3]];
                    let hue_end = variation_signed(seed, 30) * 35.0;
                    let rgb_e = rotate_hue(
                        [
                            base_particle.color_end[0],
                            base_particle.color_end[1],
                            base_particle.color_end[2],
                        ],
                        hue_end as f32,
                    );
                    emitter.color_end = [rgb_e[0], rgb_e[1], rgb_e[2], base_particle.color_end[3]];
                }
            }
        }

        self.variation_state.index = index;
        self.mark_project_changed();
        let label = crate::ame_studio_rust_i18n::trf("変奏 {n}", &[&index.to_string()]);
        self.history.rename_current_action(&label);
        self.asset_status = crate::ame_studio_rust_i18n::trf(
            "変奏 {n} · 光と構図を再構成（Undo で戻せます）",
            &[&index.to_string()],
        );
        self.advance_tour("variation_cycle");
        self.refresh_reference_delta();
        self.refresh_flip_delta();
        self.sync_bindings_logged();
    }

    /// 変奏の起点へ正確に戻す（Undo とは別の明示リセット）。
    pub(crate) fn reset_variation(&mut self) {
        if self.variation_state.base.is_empty() {
            self.asset_status = crate::ame_studio_rust_i18n::tr("変奏の起点がありません");
            self.sync_bindings_logged();
            return;
        }
        self.capture_flip_before("変奏リセット");
        let frame = self.current_frame;
        let auto_key = self.auto_keyframe_enabled;
        let base = self.variation_state.base.clone();
        for item in &base {
            let Some(layer) = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|layer| layer.id == item.id && !layer.locked)
            else {
                continue;
            };
            if variation_track_editable(&layer.transform.position, auto_key) {
                set_animatable_at_frame_auto_key(&mut layer.transform.position, frame, item.position, auto_key);
            }
            if !item.is_text {
                if variation_track_editable(&layer.transform.scale, auto_key) {
                    set_animatable_at_frame_auto_key(&mut layer.transform.scale, frame, item.scale, auto_key);
                }
                if variation_track_editable(&layer.transform.rotation, auto_key) {
                    set_animatable_at_frame_auto_key(&mut layer.transform.rotation, frame, item.rotation, auto_key);
                }
                if variation_track_editable(&layer.transform.opacity, auto_key) {
                    set_animatable_at_frame_auto_key(&mut layer.transform.opacity, frame, item.opacity, auto_key);
                }
            }
            if let Some(base_color) = item.color {
                match &mut layer.layer_type {
                    LayerType::Shape { color, .. } => *color = base_color,
                    LayerType::Solid { color } => *color = base_color,
                    _ => {}
                }
            }
            if let Some(ls) = item.light_sweep {
                for effect in &mut layer.effects {
                    if let EffectType::LightSweep {
                        direction_deg,
                        center,
                        width,
                        sweep_intensity,
                        edge_intensity,
                    } = &mut effect.effect_type
                    {
                        set_animatable_at_frame_auto_key(direction_deg, frame, ls[0], auto_key);
                        set_animatable_at_frame_auto_key(center, frame, ls[1], auto_key);
                        set_animatable_at_frame_auto_key(width, frame, ls[2], auto_key);
                        set_animatable_at_frame_auto_key(sweep_intensity, frame, ls[3], auto_key);
                        set_animatable_at_frame_auto_key(edge_intensity, frame, ls[4], auto_key);
                    }
                }
            }
            if let Some(tint) = item.tint_intensity {
                for effect in &mut layer.effects {
                    if let EffectType::ColorTint { intensity, .. } = &mut effect.effect_type {
                        set_animatable_at_frame_auto_key(intensity, frame, tint, auto_key);
                    }
                }
            }
            if let Some(gp) = item.glow_pro {
                for effect in &mut layer.effects {
                    if let EffectType::GlowPro {
                        radius, intensity, ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(intensity, auto_key) {
                            set_animatable_at_frame_auto_key(intensity, frame, gp[0], auto_key);
                        }
                        if variation_track_editable(radius, auto_key) {
                            set_animatable_at_frame_auto_key(radius, frame, gp[1], auto_key);
                        }
                    }
                }
            }
            if let Some(hs) = item.hue_sat {
                for effect in &mut layer.effects {
                    if let EffectType::HueSaturation {
                        hue_shift,
                        saturation,
                        ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(hue_shift, auto_key) {
                            set_animatable_at_frame_auto_key(hue_shift, frame, hs[0], auto_key);
                        }
                        if variation_track_editable(saturation, auto_key) {
                            set_animatable_at_frame_auto_key(saturation, frame, hs[1], auto_key);
                        }
                    }
                }
            }
            if let Some(g) = item.glow {
                for effect in &mut layer.effects {
                    if let EffectType::Glow {
                        radius, intensity, ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(intensity, auto_key) {
                            set_animatable_at_frame_auto_key(intensity, frame, g[0], auto_key);
                        }
                        if variation_track_editable(radius, auto_key) {
                            set_animatable_at_frame_auto_key(radius, frame, g[1], auto_key);
                        }
                    }
                }
            }
            if let Some(f) = item.lens_flare {
                for effect in &mut layer.effects {
                    if let EffectType::LensFlare {
                        position_x,
                        position_y,
                        intensity,
                        ..
                    } = &mut effect.effect_type
                    {
                        if variation_track_editable(position_x, auto_key) {
                            set_animatable_at_frame_auto_key(position_x, frame, f[0], auto_key);
                        }
                        if variation_track_editable(position_y, auto_key) {
                            set_animatable_at_frame_auto_key(position_y, frame, f[1], auto_key);
                        }
                        if variation_track_editable(intensity, auto_key) {
                            set_animatable_at_frame_auto_key(intensity, frame, f[2], auto_key);
                        }
                    }
                }
            }
            if let Some(fc) = item.lens_flare_color {
                for effect in &mut layer.effects {
                    if let EffectType::LensFlare { color, .. } = &mut effect.effect_type {
                        if variation_track_editable(color, auto_key) {
                            set_animatable_at_frame_auto_key(color, frame, fc, auto_key);
                        }
                    }
                }
            }
            if let Some(p) = &item.particle {
                if let LayerType::Particle { emitter } = &mut layer.layer_type {
                    emitter.rate = p.rate;
                    emitter.speed = p.speed;
                    emitter.size_start = p.size_start;
                    emitter.color_start = p.color_start;
                    emitter.color_end = p.color_end;
                }
            }
        }
        self.variation_state.index = 0;
        self.mark_project_changed();
        self.name_last_history_action("変奏をリセット");
        self.asset_status = crate::ame_studio_rust_i18n::tr("変奏をリセットしました");
        self.refresh_reference_delta();
        self.refresh_flip_delta();
        self.sync_bindings_logged();
    }
}
