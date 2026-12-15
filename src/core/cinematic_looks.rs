//! Curated one-click VFX and cinematic look stacks.

use crate::core::property::Animatable;
use crate::core::timeline::{Effect, EffectType, Layer};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CinematicLookPreset {
    TealAndOrange,
    FilmHalation35mm,
    CyberpunkNeon,
    CleanCommercial,
    ElectricArc,
    AnalogGlitch,
    DreamBloom,
}

static LOOK_EFFECT_NONCE: AtomicU64 = AtomicU64::new(0);

fn make_effect(layer_id: &str, suffix: &str, name: &str, effect_type: EffectType) -> Effect {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let nonce = LOOK_EFFECT_NONCE.fetch_add(1, Ordering::Relaxed);
    Effect {
        id: format!("look_{layer_id}_{suffix}_{timestamp}_{nonce}"),
        name: name.to_owned(),
        effect_type,
        enabled: true,
    }
}

/// Applies a curated multi-effect cinematic look stack onto `layer`.
/// Returns the number of effects appended.
pub fn apply_cinematic_look_to_layer(layer: &mut Layer, preset: CinematicLookPreset) -> usize {
    let before = layer.effects.len();
    match preset {
        CinematicLookPreset::TealAndOrange => {
            layer.effects.push(make_effect(
                &layer.id,
                "teal_orange_levels",
                "Look: Teal & Orange Contrast",
                EffectType::Levels {
                    input_black: Animatable::new_constant(0.03),
                    input_white: Animatable::new_constant(0.96),
                    gamma: Animatable::new_constant(1.06),
                    output_black: Animatable::new_constant(0.02),
                    output_white: Animatable::new_constant(0.98),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "teal_orange_tint",
                "Look: Warm Highlight Tint",
                EffectType::ColorTint {
                    color: Animatable::new_constant([1.0, 0.62, 0.34, 1.0]),
                    intensity: Animatable::new_constant(18.0),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "teal_orange_vignette",
                "Look: Cinema Vignette",
                EffectType::Vignette {
                    intensity: Animatable::new_constant(28.0),
                    roundness: Animatable::new_constant(0.55),
                    feather: Animatable::new_constant(65.0),
                    color: Animatable::new_constant([0.02, 0.08, 0.12, 1.0]),
                },
            ));
        }
        CinematicLookPreset::FilmHalation35mm => {
            layer.effects.push(make_effect(
                &layer.id,
                "halation_glow",
                "Look: 35mm Red Halation",
                EffectType::Glow {
                    threshold: Animatable::new_constant(0.74),
                    radius: Animatable::new_constant(18.0),
                    intensity: Animatable::new_constant(0.65),
                    color: Animatable::new_constant([1.0, 0.35, 0.18, 1.0]),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "halation_ca",
                "Look: Vintage Lens Fringing",
                EffectType::ChromaticAberration {
                    shift_r: Animatable::new_constant(1.5),
                    shift_b: Animatable::new_constant(-1.5),
                    edge_falloff: Animatable::new_constant(0.7),
                    iris_linked: true,
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "halation_vignette",
                "Look: 35mm Gate Vignette",
                EffectType::Vignette {
                    intensity: Animatable::new_constant(22.0),
                    roundness: Animatable::new_constant(0.6),
                    feather: Animatable::new_constant(70.0),
                    color: Animatable::new_constant([0.0, 0.0, 0.0, 1.0]),
                },
            ));
        }
        CinematicLookPreset::CyberpunkNeon => {
            layer.effects.push(make_effect(
                &layer.id,
                "neon_glow",
                "Look: Cyan-Magenta Neon Bloom",
                EffectType::Glow {
                    threshold: Animatable::new_constant(0.55),
                    radius: Animatable::new_constant(24.0),
                    intensity: Animatable::new_constant(1.15),
                    color: Animatable::new_constant([0.25, 0.85, 1.0, 1.0]),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "neon_ca",
                "Look: Anamorphic Aberration",
                EffectType::ChromaticAberration {
                    shift_r: Animatable::new_constant(3.0),
                    shift_b: Animatable::new_constant(-3.0),
                    edge_falloff: Animatable::new_constant(0.5),
                    iris_linked: false,
                },
            ));
        }
        CinematicLookPreset::CleanCommercial => {
            layer.effects.push(make_effect(
                &layer.id,
                "clean_levels",
                "Look: Crisp Commercial Punch",
                EffectType::Levels {
                    input_black: Animatable::new_constant(0.02),
                    input_white: Animatable::new_constant(0.98),
                    gamma: Animatable::new_constant(1.03),
                    output_black: Animatable::new_constant(0.0),
                    output_white: Animatable::new_constant(1.0),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "clean_sat",
                "Look: Broadcast Saturation",
                EffectType::HueSaturation {
                    hue_shift: Animatable::new_constant(0.0),
                    saturation: Animatable::new_constant(12.0),
                    lightness: Animatable::new_constant(2.0),
                },
            ));
        }
        CinematicLookPreset::ElectricArc => {
            layer.effects.push(make_effect(
                &layer.id,
                "electric_glow",
                "Look: Electric Arc Bloom",
                EffectType::GlowPro {
                    threshold: Animatable::new_constant(0.28),
                    radius: Animatable::new_constant(32.0),
                    intensity: Animatable::new_constant(2.6),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "electric_sweep",
                "Look: Electric Light Sweep",
                EffectType::LightSweep {
                    direction_deg: Animatable::new_constant(-18.0),
                    center: Animatable::new_constant(0.46),
                    width: Animatable::new_constant(0.12),
                    sweep_intensity: Animatable::new_constant(68.0),
                    edge_intensity: Animatable::new_constant(24.0),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "electric_fringe",
                "Look: Electric Lens Fringe",
                EffectType::ChromaticAberration {
                    shift_r: Animatable::new_constant(3.5),
                    shift_b: Animatable::new_constant(-3.5),
                    edge_falloff: Animatable::new_constant(0.45),
                    iris_linked: false,
                },
            ));
        }
        CinematicLookPreset::AnalogGlitch => {
            layer.effects.push(make_effect(
                &layer.id,
                "analog_displace",
                "Look: Analog Signal Tear",
                EffectType::GlitchDisplacement {
                    seed: Animatable::new_constant(3.0),
                    amount: Animatable::new_constant(2.5),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "analog_flicker",
                "Look: Analog Flicker",
                EffectType::Flicker {
                    amount: Animatable::new_constant(18.0),
                    speed: Animatable::new_constant(9.0),
                    seed: Animatable::new_constant(7.0),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "analog_scanlines",
                "Look: CRT Scanlines",
                EffectType::CrtScanlines {
                    line_spacing: Animatable::new_constant(3.0),
                    intensity: Animatable::new_constant(18.0),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "analog_fringe",
                "Look: Analog Color Fringing",
                EffectType::ChromaticAberration {
                    shift_r: Animatable::new_constant(2.5),
                    shift_b: Animatable::new_constant(-2.5),
                    edge_falloff: Animatable::new_constant(0.55),
                    iris_linked: true,
                },
            ));
        }
        CinematicLookPreset::DreamBloom => {
            layer.effects.push(make_effect(
                &layer.id,
                "dream_glow",
                "Look: Dream Bloom",
                EffectType::GlowPro {
                    threshold: Animatable::new_constant(0.72),
                    radius: Animatable::new_constant(28.0),
                    intensity: Animatable::new_constant(1.25),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "dream_tint",
                "Look: Lavender Dream Tint",
                EffectType::ColorTint {
                    color: Animatable::new_constant([0.72, 0.52, 1.0, 1.0]),
                    intensity: Animatable::new_constant(10.0),
                },
            ));
            layer.effects.push(make_effect(
                &layer.id,
                "dream_vignette",
                "Look: Soft Dream Vignette",
                EffectType::Vignette {
                    intensity: Animatable::new_constant(16.0),
                    roundness: Animatable::new_constant(0.72),
                    feather: Animatable::new_constant(78.0),
                    color: Animatable::new_constant([0.08, 0.03, 0.18, 1.0]),
                },
            ));
        }
    }
    layer.effects.len() - before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeline::LayerType;

    #[test]
    fn cinematic_looks_append_native_effects() {
        let mut layer = Layer::new(
            "v".into(),
            "V".into(),
            LayerType::Solid { color: [1.0; 4] },
            60,
        );
        let added =
            apply_cinematic_look_to_layer(&mut layer, CinematicLookPreset::FilmHalation35mm);
        assert_eq!(added, 3);
        assert_eq!(layer.effects.len(), 3);
    }
}
