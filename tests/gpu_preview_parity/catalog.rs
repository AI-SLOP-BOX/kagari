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
    /// (Echo multi-frame sampler, SetMatte matte-texture pass); the per-layer
    /// raster fallback does not apply. Covered by their dedicated GPU tests.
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


fn composition_with_effect_and_matte(id: &str, effect_type: EffectType, needs_matte: bool) -> Composition {
    let mut comp = composition_with_effect(id, effect_type);
    if needs_matte {
        let mut matte = Layer::new(
            "matte-source".into(),
            "Matte Source".into(),
            LayerType::Solid { color: [0.85, 0.15, 0.15, 1.0] },
            1,
        );
        matte.transform.position = Animatable::new_constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
        comp.layers.insert(0, matte);
    }
    comp
}

fn catalog_cases() -> Vec<(&'static str, EffectType, Mode, bool)> {
    vec![
    ("GaussianBlur", EffectType::GaussianBlur { blur_radius: constant(6.0) }, Mode::Allowlisted(4.0), false),
    ("ColorTint", EffectType::ColorTint { color: constant([0.9, 0.4, 0.6, 1.0]), intensity: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("DropShadow", EffectType::DropShadow { color: constant([0.9, 0.4, 0.6, 1.0]), opacity: constant(0.35), direction: constant(0.35), distance: constant(0.35), softness: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("ChromaticAberration", EffectType::ChromaticAberration { shift_r: constant(0.35), shift_b: constant(0.35), edge_falloff: constant(0.35), iris_linked: false }, Mode::Allowlisted(2.0), false),
    ("Vignette", EffectType::Vignette { intensity: constant(0.35), roundness: constant(0.35), feather: constant(0.35), color: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::Allowlisted(2.0), false),
    ("ColorSpaceConvert", EffectType::ColorSpaceConvert { mode: Default::default() }, Mode::Allowlisted(2.0), false),
    ("FilmGrain", EffectType::FilmGrain { intensity: constant(0.4), grain_size: 0.5, color_film: false }, Mode::Allowlisted(6.0), false),
    ("Levels", EffectType::Levels { input_black: constant(0.35), input_white: constant(0.35), gamma: constant(1.3), output_black: constant(0.35), output_white: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("HueSaturation", EffectType::HueSaturation { hue_shift: constant(0.35), saturation: constant(0.35), lightness: constant(0.35) }, Mode::Allowlisted(3.0), false),
    ("Glow", EffectType::Glow { threshold: constant(0.35), radius: constant(0.35), intensity: constant(1.0), color: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::Allowlisted(4.0), false),
    ("GlowPro", EffectType::GlowPro { threshold: constant(0.45), radius: constant(8.0), intensity: constant(1.2) }, Mode::Allowlisted(4.0), false),
    ("MeshWarp", EffectType::MeshWarp { top_left: constant([0.5, 0.5]), top_right: constant([0.5, 0.5]), bottom_left: constant([0.5, 0.5]), bottom_right: constant([0.5, 0.5]) }, Mode::Allowlisted(5.0), false),
    ("MotionBlur", EffectType::MotionBlur { shutter_angle: constant(0.35), samples: 1 }, Mode::Allowlisted(4.0), false),
    ("LensFlare", EffectType::LensFlare { enabled: constant(0.35), position_x: constant(0.35), position_y: constant(0.35), intensity: constant(0.35), threshold: constant(0.35), color: constant([0.9, 0.4, 0.6, 1.0]), link_to_light: None }, Mode::Allowlisted(2.0), false),
    ("Invert", EffectType::Invert { invert_alpha: false }, Mode::Allowlisted(2.0), false),
    ("Posterize", EffectType::Posterize { levels: constant(4.0) }, Mode::Allowlisted(2.0), false),
    ("Threshold", EffectType::Threshold { threshold: constant(0.5) }, Mode::Allowlisted(2.0), false),
    ("Tritone", EffectType::Tritone { shadow_color: constant([0.25, 0.55, 0.85]), mid_color: constant([0.25, 0.55, 0.85]), highlight_color: constant([0.25, 0.55, 0.85]) }, Mode::Allowlisted(2.0), false),
    ("CrtScanlines", EffectType::CrtScanlines { line_spacing: constant(0.35), intensity: constant(0.6) }, Mode::FailClosed, false),
    ("FractalNoise", EffectType::FractalNoise { fractal_type: constant(0.35), contrast: constant(0.35), brightness: constant(0.35), complexity: constant(0.35), evolution: constant(0.35) }, Mode::FailClosed, false),
    ("TurbulentDisplace", EffectType::TurbulentDisplace { amount: constant(40.0), size: constant(100.0), evolution: constant(0.35), complexity: constant(2.0) }, Mode::Allowlisted(5.0), false),
    ("WaveWarp", EffectType::WaveWarp { wave_height: constant(10.0), wave_width: constant(80.0), speed: constant(0.35), direction_deg: constant(0.35), wave_type: 1, pinning: 1 }, Mode::Allowlisted(5.0), false),
    ("Twirl", EffectType::Twirl { angle: constant(0.35), radius: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("Bulge", EffectType::Bulge { amount: constant(0.6), radius: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("Spherize", EffectType::Spherize { radius: constant(0.35), refractive_index: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("HeatDistortion", EffectType::HeatDistortion { strength: constant(0.35), speed: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("RainRipples", EffectType::RainRipples { drop_count: constant(0.35), wave_strength: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("DirectionalBlur", EffectType::DirectionalBlur { angle: constant(0.35), length: constant(10.0) }, Mode::Allowlisted(4.0), false),
    ("CornerPin", EffectType::CornerPin { top_left: constant([0.5, 0.5]), top_right: constant([0.5, 0.5]), bottom_right: constant([0.5, 0.5]), bottom_left: constant([0.5, 0.5]) }, Mode::FailClosed, false),
    ("Mosaic", EffectType::Mosaic { block_w: constant(0.35), block_h: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("Sharpen", EffectType::Sharpen { amount: constant(40.0) }, Mode::Allowlisted(2.0), false),
    ("Solarize", EffectType::Solarize { threshold: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("LinearWipe", EffectType::LinearWipe { completion: constant(50.0), angle: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("ChromaKey", EffectType::ChromaKey { screen_color: constant([0.25, 0.55, 0.85]), screen_gain: constant(0.35), clip_black: constant(0.35), clip_white: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("Vibrance", EffectType::Vibrance { amount: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("WhiteBalance", EffectType::WhiteBalance { temperature: constant(0.35), tint: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("SobelEdges", EffectType::SobelEdges { invert: false }, Mode::Allowlisted(2.0), false),
    ("FindEdges", EffectType::FindEdges { invert: false }, Mode::FailClosed, false),
    ("Letterbox", EffectType::Letterbox { frac: constant(0.35) }, Mode::FailClosed, false),
    ("Checkerboard", EffectType::Checkerboard { box_size: constant(0.35), color_1: constant([0.9, 0.4, 0.6, 1.0]), color_2: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::Allowlisted(2.0), false),
    ("GradientRamp", EffectType::GradientRamp { start_color: constant([0.9, 0.4, 0.6, 1.0]), end_color: constant([0.9, 0.4, 0.6, 1.0]), is_radial: false }, Mode::Allowlisted(2.0), false),
    ("RadialBlur", EffectType::RadialBlur { amount: constant(30.0) }, Mode::Allowlisted(4.0), false),
    ("RadialBlurZoom", EffectType::RadialBlurZoom { amount: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("VenetianBlinds", EffectType::VenetianBlinds { completion: constant(60.0), width: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("IrisWipe", EffectType::IrisWipe { completion: constant(50.0) }, Mode::Allowlisted(2.0), false),
    ("RadialWipe", EffectType::RadialWipe { completion: constant(50.0) }, Mode::Allowlisted(2.0), false),
    ("RGBSplit", EffectType::RGBSplit { red_offset: constant([0.5, 0.5]), green_offset: constant([0.5, 0.5]), blue_offset: constant([0.5, 0.5]) }, Mode::Allowlisted(2.0), false),
    ("CCKaleida", EffectType::CCKaleida { sides: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("Halftone", EffectType::Halftone { cell_size: constant(6.0) }, Mode::FailClosed, false),
    ("Flicker", EffectType::Flicker { amount: constant(0.35), speed: constant(0.35), seed: constant(0.35) }, Mode::FailClosed, false),
    ("LumaKeyRange", EffectType::LumaKeyRange { low_threshold: constant(0.35), high_threshold: constant(0.35), invert: false }, Mode::Allowlisted(2.0), false),
    ("AlphaFromLuminance", EffectType::AlphaFromLuminance { invert: false }, Mode::Allowlisted(3.0), false),
    ("NightVision", EffectType::NightVision { amplification: constant(0.35) }, Mode::FailClosed, false),
    ("ColorBalance", EffectType::ColorBalance { shadows: [0.25, 0.55, 0.85], midtones: [0.25, 0.55, 0.85], highlights: [0.25, 0.55, 0.85], preserve_luminosity: false }, Mode::Allowlisted(2.0), false),
    ("SimpleChoker", EffectType::SimpleChoker { choke_amount: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("Offset", EffectType::Offset { shift_x: constant(0.35), shift_y: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("Tiler", EffectType::Tiler { scale_percent: constant(0.35), mirror: false }, Mode::Allowlisted(2.0), false),
    ("Fisheye", EffectType::Fisheye { strength: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("CcLens", EffectType::CcLens { convergence: constant(0.35), zoom: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("PolarCoordinates", EffectType::PolarCoordinates { to_polar: false, interpolation: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("Vortex", EffectType::Vortex { radius: constant(0.35), angle_deg: constant(45.0) }, Mode::Allowlisted(5.0), false),
    ("FilmEmulation", EffectType::FilmEmulation { lift: constant(0.35), gamma: constant(0.35), gain: constant(0.35), hue_shift_deg: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("PinchPunch", EffectType::PinchPunch { radius: constant(0.35), amount: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("ScanlineGlitch", EffectType::ScanlineGlitch { jitter_amount: constant(0.35), seed: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("LightSweep", EffectType::LightSweep { direction_deg: constant(0.35), center: constant(0.35), width: constant(0.35), sweep_intensity: constant(0.35), edge_intensity: constant(0.35) }, Mode::FailClosed, false),
    ("ShiftChannels", EffectType::ShiftChannels { take_red: constant(0.35), take_green: constant(0.35), take_blue: constant(0.35), take_alpha: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("OpticsCompensation", EffectType::OpticsCompensation { field_of_view_deg: constant(60.0), reverse: false, zoom: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("LensCorrection", EffectType::LensCorrection { k1: constant(0.35), k2: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("RadialFastBlur", EffectType::RadialFastBlur { amount: constant(30.0), samples: 1 }, Mode::Allowlisted(4.0), false),
    ("TiltShift", EffectType::TiltShift { focus_y: constant(0.35), focus_height: constant(0.35), max_blur: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("Emboss", EffectType::Emboss { angle_deg: constant(0.35), depth: constant(0.35) }, Mode::FailClosed, false),
    ("LinearColorKey", EffectType::LinearColorKey { key_color: constant([0.25, 0.55, 0.85]), match_mode: Default::default(), tolerance: constant(0.35), softness: constant(0.35) }, Mode::FailClosed, false),
    ("BlockGlitch", EffectType::BlockGlitch { block_size: constant(0.35), amount: constant(0.35), seed: constant(0.35), corruption: constant(0.35) }, Mode::FailClosed, false),
    ("SliceTear", EffectType::SliceTear { slices: constant(0.35), max_offset: constant(0.35), seed: constant(0.35), vertical: false }, Mode::Allowlisted(2.0), false),
    ("LightLeak", EffectType::LightLeak { pos_x: constant(0.35), pos_y: constant(0.35), intensity: constant(0.35) }, Mode::FailClosed, false),
    ("CmykHalftone", EffectType::CmykHalftone { dot_size: constant(0.35) }, Mode::FailClosed, false),
    ("StrobeLight", EffectType::StrobeLight { interval_frames: constant(0.35), strobe_color: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::FailClosed, false),
    ("ChannelMixer", EffectType::ChannelMixer { matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], monochrome: false }, Mode::Allowlisted(2.0), false),
    ("HslAdjust", EffectType::HslAdjust { hue_deg: constant(0.35), saturation: constant(0.35), lightness: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("DirectionalSharpen", EffectType::DirectionalSharpen { angle_deg: constant(0.35), strength: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("BevelAlpha", EffectType::BevelAlpha { depth: constant(0.35), light_angle_deg: constant(0.35) }, Mode::FailClosed, false),
    ("GlassEdgeBevel", EffectType::GlassEdgeBevel { bevel_size: constant(0.35), refraction: constant(0.35) }, Mode::FailClosed, false),
    ("MatteChoker", EffectType::MatteChoker { choke_amount: constant(0.35), gray_level: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("MatteChokeSpread", EffectType::MatteChokeSpread { radius: constant(0.35), expand: false }, Mode::Allowlisted(4.0), false),
    ("AlphaFeather", EffectType::AlphaFeather { radius: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("Minimax", EffectType::Minimax { operation: constant(0.35), radius: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("MedianFilter", EffectType::MedianFilter { radius: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("BilateralFilter", EffectType::BilateralFilter { radius: constant(0.35), spatial_sigma: constant(0.35), color_sigma: constant(0.35) }, Mode::Allowlisted(4.0), false),
    ("MotionTile", EffectType::MotionTile { tile_center: constant([0.5, 0.5]), tile_width: constant(0.35), tile_height: constant(0.35), output_width: constant(0.35), output_height: constant(0.35), mirror_edges: false, phase: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("Transform", EffectType::Transform { anchor_point: constant([0.5, 0.5]), position: constant([0.5, 0.5]), scale_width: constant(0.35), scale_height: constant(0.35), uniform_scale: false, skew_deg: constant(0.35), skew_axis_deg: constant(0.35), rotation_deg: constant(0.35), opacity: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("PageTurn", EffectType::PageTurn { fold_position: constant([0.5, 0.5]), fold_radius: constant(0.35), fold_direction_deg: constant(0.35), light_direction_deg: constant(0.35), back_opacity: constant(0.35), back_color: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::FailClosed, false),
    ("BendIt", EffectType::BendIt { top_offset: constant(0.35), bottom_offset: constant(0.35) }, Mode::Allowlisted(5.0), false),
    ("GlitchDisplacement", EffectType::GlitchDisplacement { seed: constant(0.35), amount: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("PixelSort", EffectType::PixelSort { threshold: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("CrossHatch", EffectType::CrossHatch { line_gap: constant(0.35), threshold: constant(0.35) }, Mode::FailClosed, false),
    ("GodRays", EffectType::GodRays { sun_x: constant(0.35), sun_y: constant(0.35), samples: constant(0.35), decay: constant(0.35), weight: constant(0.35) }, Mode::FailClosed, false),
    ("OpticalFlares", EffectType::OpticalFlares { position: constant([0.5, 0.5]), brightness: constant(0.35), scale: constant(0.35) }, Mode::FailClosed, false),
    ("StarField", EffectType::StarField { num_stars: constant(0.35), depth_speed: constant(0.35) }, Mode::FailClosed, false),
    ("LightningArc", EffectType::LightningArc { start_x: constant(0.35), start_y: constant(0.35), end_x: constant(0.35), end_y: constant(0.35), seed: constant(0.35), glow: constant(0.35) }, Mode::FailClosed, false),
    ("LaserBeam", EffectType::LaserBeam { start_x: constant(0.35), start_y: constant(0.35), end_x: constant(0.35), end_y: constant(0.35), progress: constant(0.35), length: constant(0.35), starting_thickness: constant(0.35), ending_thickness: constant(0.35), core_color: constant([0.9, 0.4, 0.6, 1.0]), glow_color: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::FailClosed, false),
    ("PerlinFlow", EffectType::PerlinFlow { scale: constant(0.35) }, Mode::FailClosed, false),
    ("FbmTurbulence", EffectType::FbmTurbulence { octaves: constant(0.35), amplitude: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("VRHorizon", EffectType::VRHorizon { pitch_deg: constant(0.35), yaw_deg: constant(0.35), roll_deg: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("CCPixelPolly", EffectType::CCPixelPolly { shatter_progress: constant(0.35) }, Mode::FailClosed, false),
    ("Colorama", EffectType::Colorama { preset_index: constant(0.35), cycle_phase: constant(0.35) }, Mode::FailClosed, false),
    ("GradientMap", EffectType::GradientMap { low_color: constant([0.25, 0.55, 0.85]), mid_color: constant([0.25, 0.55, 0.85]), high_color: constant([0.25, 0.55, 0.85]) }, Mode::Allowlisted(2.0), false),
    ("RefractionLens", EffectType::RefractionLens { radius: constant(0.35), ior: constant(0.35) }, Mode::FailClosed, false),
    ("ChannelCombiner", EffectType::ChannelCombiner { from_channel: Default::default(), to_target: Default::default(), invert: false }, Mode::Allowlisted(3.0), false),
    ("CameraLensBlur", EffectType::CameraLensBlur { blur_radius: constant(0.35), iris_blades: 1, iris_rotation_deg: constant(0.35), iris_roundness: constant(0.35), highlight_gain: constant(0.35), highlight_threshold: constant(0.35) }, Mode::FailClosed, false),
    ("VRSphericalBlur", EffectType::VRSphericalBlur { radius: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("AudioSpectrum", EffectType::AudioSpectrum { enabled: constant(0.35), bands: constant(0.35), start_frequency: 0.5, end_frequency: 0.5, opacity: constant(0.35), color_start: [0.9, 0.4, 0.6, 1.0], color_end: [0.9, 0.4, 0.6, 1.0], position_x: constant(0.35), position_y: constant(0.35), width: constant(0.35), height: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("FireAutomaton", EffectType::FireAutomaton { intensity: constant(0.35) }, Mode::FailClosed, false),
    ("Curves", EffectType::Curves { channel: constant(0.35) }, Mode::FailClosed, false),
    ("ColorGradeLUT", EffectType::ColorGradeLUT { lut_path: String::new(), intensity: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("ZDepthFog", EffectType::ZDepthFog { fog_color: constant([0.9, 0.4, 0.6, 1.0]), fog_near: constant(0.35), fog_far: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("SSAO", EffectType::SSAO { radius: constant(0.35), strength: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("ReflectionMap", EffectType::ReflectionMap { reflect_y: constant(0.35), fade_dist: constant(0.35), opacity: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("CompoundBlur", EffectType::CompoundBlur { source_layer: constant(0.0), max_blur: constant(10.0) }, Mode::Allowlisted(6.0), true),
    ("DisplacementMap", EffectType::DisplacementMap { source_layer: constant(0.0), max_horizontal: constant(20.0), max_vertical: constant(20.0) }, Mode::Allowlisted(6.0), true),
    ("TemporalDenoise", EffectType::TemporalDenoise { strength: constant(0.35), temporal_mix: constant(0.35), feature_threshold: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("SetMatte", EffectType::SetMatte { source_layer_idx: 0, source_channel: Default::default(), invert_matte: false, composite_mode: Default::default() }, Mode::DedicatedPath, true),
    ("Echo", EffectType::Echo { echo_time_seconds: constant(0.35), num_echoes: 1, starting_intensity: constant(0.35), decay: constant(0.35), operator: Default::default() }, Mode::DedicatedPath, false),
    ("BassTreble", EffectType::BassTreble { bass_gain: constant(0.35), treble_gain: constant(0.35), crossover_freq: constant(0.35) }, Mode::FailClosed, false),
    ("Flanger", EffectType::Flanger { max_delay_ms: constant(0.35), lfo_rate: constant(0.35), feedback: constant(0.35), wet_dry: constant(0.35) }, Mode::FailClosed, false),
    ("Chorus", EffectType::Chorus { delay_ms: constant(0.35), depth_ms: constant(0.35), rate_hz: constant(0.35), voices: constant(0.35), feedback: constant(0.35) }, Mode::FailClosed, false),
    ("ParametricEQ", EffectType::ParametricEQ { freq_hz: constant(0.35), gain_db: constant(0.35), q_factor: constant(0.35) }, Mode::FailClosed, false),
    ("MergePaths", EffectType::MergePaths { operation: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("OffsetPath", EffectType::OffsetPath { amount: constant(0.35), line_join: constant(0.35), miter_limit: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("SliderControl", EffectType::SliderControl { value: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("AngleControl", EffectType::AngleControl { angle_degrees: constant(0.35) }, Mode::Allowlisted(2.0), false),
    ("PointControl", EffectType::PointControl { point: constant([0.5, 0.5]) }, Mode::Allowlisted(2.0), false),
    ("ColorControl", EffectType::ColorControl { color: constant([0.9, 0.4, 0.6, 1.0]) }, Mode::Allowlisted(2.0), false),
    ("CheckboxControl", EffectType::CheckboxControl { checked: false }, Mode::Allowlisted(2.0), false),
    ("DropdownControl", EffectType::DropdownControl { value: 0, options: Vec::new() }, Mode::Allowlisted(2.0), false),
    ("Point3DControl", EffectType::Point3DControl { point: constant([0.25, 0.55, 0.85]) }, Mode::Allowlisted(2.0), false),
    ]
}
