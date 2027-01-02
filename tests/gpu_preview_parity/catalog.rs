//! Allowlist-wide GPU/software pixel-contract sweep (gap-matrix P2).
//!
//! Every effect variant claimed by `has_wgsl_shader_effect` renders through the
//! real GPU compositor and is compared against the CPU software reference for
//! the full frame. A case that cannot hold its tolerance must either get a
//! verified shader fix or be removed from the allowlist (fail-closed).

use super::*;
use kagari_vfx::core::effect_plugin::adapter::wgsl_shader_effect_supported;

/// Audit mode for a catalog case.
enum Mode {
    /// Effect stays allowlisted; GPU must match CPU within `tolerance` 8-bit values.
    Allowlisted(f32),
    /// Effect was measured outside the pixel contract and was removed from the
    /// allowlist (fail-closed). Guards against accidental re-allowlisting.
    FailClosed,
    /// The GPU compositor drives this effect through a dedicated non-WGSL path
    /// (the Echo multi-frame sampler); the per-layer raster fallback does not
    /// apply. Covered by its dedicated GPU test.
    DedicatedPath,
}

#[test]
fn allowlisted_gpu_effect_catalog_matches_software_reference() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping GPU catalog parity test: no adapter available");
        return;
    };
    let cases = catalog_cases();
    let mut renderer = WgpuRenderer::new(device.clone(), queue.clone());
    let mut failures: Vec<String> = Vec::new();
    for (name, effect_type, mode, needs_matte) in cases {
        if matches!(mode, Mode::DedicatedPath) {
            continue;
        }
        let (tolerance, must_be_allowlisted) = match mode {
            Mode::Allowlisted(tol) => (tol, true),
            Mode::FailClosed => (2.0, false),
            // Skipped above; the match must still be exhaustive.
            Mode::DedicatedPath => unreachable!(),
        };
        assert_eq!(
            wgsl_shader_effect_supported(&effect_type),
            must_be_allowlisted,
            "{name} allowlist membership must match its audit verdict"
        );
        let comp = composition_with_effect_and_matte(name, effect_type, needs_matte);
        let cpu = render_frame_to_pixels(&comp, 0, WIDTH, HEIGHT, 0.0, 0);
        let gpu = gpu_rgba16f_pixels(&device, &queue, &mut renderer, &comp);
        let mut max_error = 0.0f32;
        let mut worst = (0usize, 0usize, 0usize);
        for (index, actual_pixel) in gpu.iter().enumerate() {
            for channel in 0..4 {
                let expected = cpu[index * 4 + channel] as f32;
                let error = (expected - actual_pixel[channel] * 255.0).abs();
                if error > max_error {
                    max_error = error;
                    worst = (index % WIDTH as usize, index / WIDTH as usize, channel);
                }
            }
        }
        if max_error > tolerance {
            failures.push(format!(
                "{name}: max error {max_error:.3} > {tolerance} 8-bit values at pixel ({}, {}, ch {})",
                worst.0, worst.1, worst.2
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "GPU allowlist effects outside pixel-contract tolerance:\n{}",
        failures.join("\n")
    );
}

fn composition_with_effect_and_matte(
    id: &str,
    effect_type: EffectType,
    needs_matte: bool,
) -> Composition {
    let mut comp = composition_with_effect(id, effect_type);
    if needs_matte {
        let mut matte = Layer::new(
            "matte-source".into(),
            "Matte Source".into(),
            LayerType::Solid {
                color: [0.85, 0.15, 0.15, 1.0],
            },
            1,
        );
        matte.transform.position =
            Animatable::new_constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
        comp.layers.insert(0, matte);
    }
    comp
}

fn catalog_cases() -> Vec<(&'static str, EffectType, Mode, bool)> {
    let cases = vec![
        (
            "GaussianBlur",
            EffectType::GaussianBlur {
                blur_radius: constant(6.0),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "ColorTint",
            EffectType::ColorTint {
                color: constant([0.9, 0.4, 0.6, 1.0]),
                intensity: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "DropShadow",
            EffectType::DropShadow {
                color: constant([0.9, 0.4, 0.6, 1.0]),
                opacity: constant(0.35),
                direction: constant(0.35),
                distance: constant(0.35),
                softness: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "ChromaticAberration",
            EffectType::ChromaticAberration {
                shift_r: constant(0.35),
                shift_b: constant(0.35),
                edge_falloff: constant(0.35),
                iris_linked: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Vignette",
            EffectType::Vignette {
                intensity: constant(0.35),
                roundness: constant(0.35),
                feather: constant(0.35),
                color: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "ColorSpaceConvert",
            EffectType::ColorSpaceConvert {
                mode: Default::default(),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "FilmGrain",
            EffectType::FilmGrain {
                intensity: constant(0.4),
                grain_size: 0.5,
                color_film: false,
            },
            Mode::Allowlisted(6.0),
            false,
        ),
        (
            "Levels",
            EffectType::Levels {
                input_black: constant(0.35),
                input_white: constant(0.35),
                gamma: constant(1.3),
                output_black: constant(0.35),
                output_white: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "HueSaturation",
            EffectType::HueSaturation {
                hue_shift: constant(0.35),
                saturation: constant(0.35),
                lightness: constant(0.35),
            },
            Mode::Allowlisted(3.0),
            false,
        ),
        (
            "Glow",
            EffectType::Glow {
                threshold: constant(0.35),
                radius: constant(0.35),
                intensity: constant(1.0),
                color: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "GlowPro",
            EffectType::GlowPro {
                threshold: constant(0.45),
                radius: constant(8.0),
                intensity: constant(1.2),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "MeshWarp",
            EffectType::MeshWarp {
                top_left: constant([0.5, 0.5]),
                top_right: constant([0.5, 0.5]),
                bottom_left: constant([0.5, 0.5]),
                bottom_right: constant([0.5, 0.5]),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "MotionBlur",
            EffectType::MotionBlur {
                shutter_angle: constant(0.35),
                samples: 1,
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "LensFlare",
            EffectType::LensFlare {
                enabled: constant(0.35),
                position_x: constant(0.35),
                position_y: constant(0.35),
                intensity: constant(0.35),
                threshold: constant(0.35),
                color: constant([0.9, 0.4, 0.6, 1.0]),
                link_to_light: None,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Invert",
            EffectType::Invert {
                invert_alpha: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Posterize",
            EffectType::Posterize {
                levels: constant(4.0),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Threshold",
            EffectType::Threshold {
                threshold: constant(0.5),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Tritone",
            EffectType::Tritone {
                shadow_color: constant([0.25, 0.55, 0.85]),
                mid_color: constant([0.25, 0.55, 0.85]),
                highlight_color: constant([0.25, 0.55, 0.85]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "CrtScanlines",
            EffectType::CrtScanlines {
                line_spacing: constant(0.35),
                intensity: constant(0.6),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "FractalNoise",
            EffectType::FractalNoise {
                fractal_type: constant(0.35),
                contrast: constant(0.35),
                brightness: constant(0.35),
                complexity: constant(0.35),
                evolution: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "TurbulentDisplace",
            EffectType::TurbulentDisplace {
                amount: constant(40.0),
                size: constant(100.0),
                evolution: constant(0.35),
                complexity: constant(2.0),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "WaveWarp",
            EffectType::WaveWarp {
                wave_height: constant(10.0),
                wave_width: constant(80.0),
                speed: constant(0.35),
                direction_deg: constant(0.35),
                wave_type: 1,
                pinning: 1,
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "Twirl",
            EffectType::Twirl {
                angle: constant(0.35),
                radius: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "Bulge",
            EffectType::Bulge {
                amount: constant(0.6),
                radius: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "Spherize",
            EffectType::Spherize {
                radius: constant(0.35),
                refractive_index: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "HeatDistortion",
            EffectType::HeatDistortion {
                strength: constant(0.35),
                speed: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "RainRipples",
            EffectType::RainRipples {
                drop_count: constant(0.35),
                wave_strength: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "DirectionalBlur",
            EffectType::DirectionalBlur {
                angle: constant(0.35),
                length: constant(10.0),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "CornerPin",
            EffectType::CornerPin {
                top_left: constant([0.5, 0.5]),
                top_right: constant([0.5, 0.5]),
                bottom_right: constant([0.5, 0.5]),
                bottom_left: constant([0.5, 0.5]),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Mosaic",
            EffectType::Mosaic {
                block_w: constant(0.35),
                block_h: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Sharpen",
            EffectType::Sharpen {
                amount: constant(40.0),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Solarize",
            EffectType::Solarize {
                threshold: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "LinearWipe",
            EffectType::LinearWipe {
                completion: constant(50.0),
                angle: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "ChromaKey",
            EffectType::ChromaKey {
                screen_color: constant([0.25, 0.55, 0.85]),
                screen_gain: constant(0.35),
                clip_black: constant(0.35),
                clip_white: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Vibrance",
            EffectType::Vibrance {
                amount: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "WhiteBalance",
            EffectType::WhiteBalance {
                temperature: constant(0.35),
                tint: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "SobelEdges",
            EffectType::SobelEdges { invert: false },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "FindEdges",
            EffectType::FindEdges { invert: false },
            Mode::FailClosed,
            false,
        ),
        (
            "Letterbox",
            EffectType::Letterbox {
                frac: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Checkerboard",
            EffectType::Checkerboard {
                box_size: constant(0.35),
                color_1: constant([0.9, 0.4, 0.6, 1.0]),
                color_2: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "GradientRamp",
            EffectType::GradientRamp {
                start_color: constant([0.9, 0.4, 0.6, 1.0]),
                end_color: constant([0.9, 0.4, 0.6, 1.0]),
                is_radial: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "RadialBlur",
            EffectType::RadialBlur {
                amount: constant(30.0),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "RadialBlurZoom",
            EffectType::RadialBlurZoom {
                amount: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "VenetianBlinds",
            EffectType::VenetianBlinds {
                completion: constant(60.0),
                width: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "IrisWipe",
            EffectType::IrisWipe {
                completion: constant(50.0),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "RadialWipe",
            EffectType::RadialWipe {
                completion: constant(50.0),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "RGBSplit",
            EffectType::RGBSplit {
                red_offset: constant([0.5, 0.5]),
                green_offset: constant([0.5, 0.5]),
                blue_offset: constant([0.5, 0.5]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "CCKaleida",
            EffectType::CCKaleida {
                sides: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Halftone",
            EffectType::Halftone {
                cell_size: constant(6.0),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Flicker",
            EffectType::Flicker {
                amount: constant(0.35),
                speed: constant(0.35),
                seed: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "LumaKeyRange",
            EffectType::LumaKeyRange {
                low_threshold: constant(0.35),
                high_threshold: constant(0.35),
                invert: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "AlphaFromLuminance",
            EffectType::AlphaFromLuminance { invert: false },
            Mode::Allowlisted(3.0),
            false,
        ),
        (
            "NightVision",
            EffectType::NightVision {
                amplification: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "ColorBalance",
            EffectType::ColorBalance {
                shadows: [0.25, 0.55, 0.85],
                midtones: [0.25, 0.55, 0.85],
                highlights: [0.25, 0.55, 0.85],
                preserve_luminosity: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "SimpleChoker",
            EffectType::SimpleChoker {
                choke_amount: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "Offset",
            EffectType::Offset {
                shift_x: constant(0.35),
                shift_y: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Tiler",
            EffectType::Tiler {
                scale_percent: constant(0.35),
                mirror: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Fisheye",
            EffectType::Fisheye {
                strength: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "CcLens",
            EffectType::CcLens {
                convergence: constant(0.35),
                zoom: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "PolarCoordinates",
            EffectType::PolarCoordinates {
                to_polar: false,
                interpolation: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "Vortex",
            EffectType::Vortex {
                radius: constant(0.35),
                angle_deg: constant(45.0),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "FilmEmulation",
            EffectType::FilmEmulation {
                lift: constant(0.35),
                gamma: constant(0.35),
                gain: constant(0.35),
                hue_shift_deg: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "PinchPunch",
            EffectType::PinchPunch {
                radius: constant(0.35),
                amount: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "ScanlineGlitch",
            EffectType::ScanlineGlitch {
                jitter_amount: constant(0.35),
                seed: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "LightSweep",
            EffectType::LightSweep {
                direction_deg: constant(0.35),
                center: constant(0.35),
                width: constant(0.35),
                sweep_intensity: constant(0.35),
                edge_intensity: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "ShiftChannels",
            EffectType::ShiftChannels {
                take_red: constant(0.35),
                take_green: constant(0.35),
                take_blue: constant(0.35),
                take_alpha: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "OpticsCompensation",
            EffectType::OpticsCompensation {
                field_of_view_deg: constant(60.0),
                reverse: false,
                zoom: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "LensCorrection",
            EffectType::LensCorrection {
                k1: constant(0.35),
                k2: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
    ];
    let mut cases = cases;
    cases.extend(catalog_part2::catalog_cases_part2());
    cases
}

#[path = "catalog_part2.rs"]
mod catalog_part2;
