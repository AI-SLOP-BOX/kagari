use super::*;

pub(super) fn catalog_cases_part2() -> Vec<(&'static str, EffectType, Mode, bool)> {
    vec![
        (
            "RadialFastBlur",
            EffectType::RadialFastBlur {
                amount: constant(30.0),
                samples: 1,
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "TiltShift",
            EffectType::TiltShift {
                focus_y: constant(0.35),
                focus_height: constant(0.35),
                max_blur: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "Emboss",
            EffectType::Emboss {
                angle_deg: constant(0.35),
                depth: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "LinearColorKey",
            EffectType::LinearColorKey {
                key_color: constant([0.25, 0.55, 0.85]),
                match_mode: Default::default(),
                tolerance: constant(0.35),
                softness: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "BlockGlitch",
            EffectType::BlockGlitch {
                block_size: constant(0.35),
                amount: constant(0.35),
                seed: constant(0.35),
                corruption: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "SliceTear",
            EffectType::SliceTear {
                slices: constant(0.35),
                max_offset: constant(0.35),
                seed: constant(0.35),
                vertical: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "LightLeak",
            EffectType::LightLeak {
                pos_x: constant(0.35),
                pos_y: constant(0.35),
                intensity: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "CmykHalftone",
            EffectType::CmykHalftone {
                dot_size: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "StrobeLight",
            EffectType::StrobeLight {
                interval_frames: constant(0.35),
                strobe_color: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "ChannelMixer",
            EffectType::ChannelMixer {
                matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                monochrome: false,
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "HslAdjust",
            EffectType::HslAdjust {
                hue_deg: constant(0.35),
                saturation: constant(0.35),
                lightness: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "DirectionalSharpen",
            EffectType::DirectionalSharpen {
                angle_deg: constant(0.35),
                strength: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "BevelAlpha",
            EffectType::BevelAlpha {
                depth: constant(0.35),
                light_angle_deg: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "GlassEdgeBevel",
            EffectType::GlassEdgeBevel {
                bevel_size: constant(0.35),
                refraction: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "MatteChoker",
            EffectType::MatteChoker {
                choke_amount: constant(0.35),
                gray_level: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "MatteChokeSpread",
            EffectType::MatteChokeSpread {
                radius: constant(0.35),
                expand: false,
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "AlphaFeather",
            EffectType::AlphaFeather {
                radius: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "Minimax",
            EffectType::Minimax {
                operation: constant(0.35),
                radius: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "MedianFilter",
            EffectType::MedianFilter {
                radius: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "BilateralFilter",
            EffectType::BilateralFilter {
                radius: constant(0.35),
                spatial_sigma: constant(0.35),
                color_sigma: constant(0.35),
            },
            Mode::Allowlisted(4.0),
            false,
        ),
        (
            "MotionTile",
            EffectType::MotionTile {
                tile_center: constant([0.5, 0.5]),
                tile_width: constant(0.35),
                tile_height: constant(0.35),
                output_width: constant(0.35),
                output_height: constant(0.35),
                mirror_edges: false,
                phase: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "Transform",
            EffectType::Transform {
                anchor_point: constant([0.5, 0.5]),
                position: constant([0.5, 0.5]),
                scale_width: constant(0.35),
                scale_height: constant(0.35),
                uniform_scale: false,
                skew_deg: constant(0.35),
                skew_axis_deg: constant(0.35),
                rotation_deg: constant(0.35),
                opacity: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "PageTurn",
            EffectType::PageTurn {
                fold_position: constant([0.5, 0.5]),
                fold_radius: constant(0.35),
                fold_direction_deg: constant(0.35),
                light_direction_deg: constant(0.35),
                back_opacity: constant(0.35),
                back_color: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "BendIt",
            EffectType::BendIt {
                top_offset: constant(0.35),
                bottom_offset: constant(0.35),
            },
            Mode::Allowlisted(5.0),
            false,
        ),
        (
            "GlitchDisplacement",
            EffectType::GlitchDisplacement {
                seed: constant(0.35),
                amount: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "PixelSort",
            EffectType::PixelSort {
                threshold: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "CrossHatch",
            EffectType::CrossHatch {
                line_gap: constant(0.35),
                threshold: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "GodRays",
            EffectType::GodRays {
                sun_x: constant(0.35),
                sun_y: constant(0.35),
                samples: constant(0.35),
                decay: constant(0.35),
                weight: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "OpticalFlares",
            EffectType::OpticalFlares {
                position: constant([0.5, 0.5]),
                brightness: constant(0.35),
                scale: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "StarField",
            EffectType::StarField {
                num_stars: constant(0.35),
                depth_speed: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "LightningArc",
            EffectType::LightningArc {
                start_x: constant(0.35),
                start_y: constant(0.35),
                end_x: constant(0.35),
                end_y: constant(0.35),
                seed: constant(0.35),
                glow: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "LaserBeam",
            EffectType::LaserBeam {
                start_x: constant(0.35),
                start_y: constant(0.35),
                end_x: constant(0.35),
                end_y: constant(0.35),
                progress: constant(0.35),
                length: constant(0.35),
                starting_thickness: constant(0.35),
                ending_thickness: constant(0.35),
                core_color: constant([0.9, 0.4, 0.6, 1.0]),
                glow_color: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "PerlinFlow",
            EffectType::PerlinFlow {
                scale: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "FbmTurbulence",
            EffectType::FbmTurbulence {
                octaves: constant(0.35),
                amplitude: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "VRHorizon",
            EffectType::VRHorizon {
                pitch_deg: constant(0.35),
                yaw_deg: constant(0.35),
                roll_deg: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "CCPixelPolly",
            EffectType::CCPixelPolly {
                shatter_progress: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Colorama",
            EffectType::Colorama {
                preset_index: constant(0.35),
                cycle_phase: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "GradientMap",
            EffectType::GradientMap {
                low_color: constant([0.25, 0.55, 0.85]),
                mid_color: constant([0.25, 0.55, 0.85]),
                high_color: constant([0.25, 0.55, 0.85]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "RefractionLens",
            EffectType::RefractionLens {
                radius: constant(0.35),
                ior: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "ChannelCombiner",
            EffectType::ChannelCombiner {
                from_channel: Default::default(),
                to_target: Default::default(),
                invert: false,
            },
            Mode::Allowlisted(3.0),
            false,
        ),
        (
            "CameraLensBlur",
            EffectType::CameraLensBlur {
                blur_radius: constant(0.35),
                iris_blades: 1,
                iris_rotation_deg: constant(0.35),
                iris_roundness: constant(0.35),
                highlight_gain: constant(0.35),
                highlight_threshold: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "VRSphericalBlur",
            EffectType::VRSphericalBlur {
                radius: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "AudioSpectrum",
            EffectType::AudioSpectrum {
                enabled: constant(0.35),
                bands: constant(0.35),
                start_frequency: 0.5,
                end_frequency: 0.5,
                opacity: constant(0.35),
                color_start: [0.9, 0.4, 0.6, 1.0],
                color_end: [0.9, 0.4, 0.6, 1.0],
                position_x: constant(0.35),
                position_y: constant(0.35),
                width: constant(0.35),
                height: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "FireAutomaton",
            EffectType::FireAutomaton {
                intensity: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Curves",
            EffectType::Curves {
                channel: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "ColorGradeLUT",
            EffectType::ColorGradeLUT {
                lut_path: String::new(),
                intensity: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "ZDepthFog",
            EffectType::ZDepthFog {
                fog_color: constant([0.9, 0.4, 0.6, 1.0]),
                fog_near: constant(0.35),
                fog_far: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "SSAO",
            EffectType::SSAO {
                radius: constant(0.35),
                strength: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "ReflectionMap",
            EffectType::ReflectionMap {
                reflect_y: constant(0.35),
                fade_dist: constant(0.35),
                opacity: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "CompoundBlur",
            EffectType::CompoundBlur {
                source_layer: constant(0.0),
                max_blur: constant(10.0),
            },
            Mode::Allowlisted(6.0),
            true,
        ),
        (
            "DisplacementMap",
            EffectType::DisplacementMap {
                source_layer: constant(0.0),
                max_horizontal: constant(20.0),
                max_vertical: constant(20.0),
            },
            Mode::Allowlisted(6.0),
            true,
        ),
        (
            "TemporalDenoise",
            EffectType::TemporalDenoise {
                strength: constant(0.35),
                temporal_mix: constant(0.35),
                feature_threshold: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "SetMatte",
            EffectType::SetMatte {
                source_layer_idx: 0,
                source_channel: Default::default(),
                invert_matte: false,
                composite_mode: Default::default(),
            },
            Mode::FailClosed,
            true,
        ),
        (
            "Echo",
            EffectType::Echo {
                echo_time_seconds: constant(0.35),
                num_echoes: 1,
                starting_intensity: constant(0.35),
                decay: constant(0.35),
                operator: Default::default(),
            },
            Mode::DedicatedPath,
            false,
        ),
        (
            "BassTreble",
            EffectType::BassTreble {
                bass_gain: constant(0.35),
                treble_gain: constant(0.35),
                crossover_freq: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Flanger",
            EffectType::Flanger {
                max_delay_ms: constant(0.35),
                lfo_rate: constant(0.35),
                feedback: constant(0.35),
                wet_dry: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "Chorus",
            EffectType::Chorus {
                delay_ms: constant(0.35),
                depth_ms: constant(0.35),
                rate_hz: constant(0.35),
                voices: constant(0.35),
                feedback: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "ParametricEQ",
            EffectType::ParametricEQ {
                freq_hz: constant(0.35),
                gain_db: constant(0.35),
                q_factor: constant(0.35),
            },
            Mode::FailClosed,
            false,
        ),
        (
            "MergePaths",
            EffectType::MergePaths {
                operation: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "OffsetPath",
            EffectType::OffsetPath {
                amount: constant(0.35),
                line_join: constant(0.35),
                miter_limit: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "SliderControl",
            EffectType::SliderControl {
                value: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "AngleControl",
            EffectType::AngleControl {
                angle_degrees: constant(0.35),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "PointControl",
            EffectType::PointControl {
                point: constant([0.5, 0.5]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "ColorControl",
            EffectType::ColorControl {
                color: constant([0.9, 0.4, 0.6, 1.0]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "CheckboxControl",
            EffectType::CheckboxControl { checked: false },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "DropdownControl",
            EffectType::DropdownControl {
                value: 0,
                options: Vec::new(),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
        (
            "Point3DControl",
            EffectType::Point3DControl {
                point: constant([0.25, 0.55, 0.85]),
            },
            Mode::Allowlisted(2.0),
            false,
        ),
    ]
}
