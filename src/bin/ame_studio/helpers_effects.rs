use super::*;

pub(crate) fn effect_catalog_category(id: &str) -> &'static str {
    match id {
        "tint" | "hue_saturation" | "levels" | "curves" | "white_balance" | "tritone"
        | "posterize" | "vibrance" | "hsl_adjust" | "invert" | "threshold" | "shift_channels"
        | "gradient_map" | "gradient_ramp" | "colorama" | "film_emulation" => "color",
        "blur"
        | "motion_blur"
        | "directional_blur"
        | "radial_blur"
        | "sharpen"
        | "compound_blur"
        | "chromatic_aberration"
        | "radial_fast_blur"
        | "directional_sharpen"
        | "median_filter"
        | "minimax"
        | "bilateral_filter" => "blur",
        "twirl"
        | "bulge"
        | "spherize"
        | "turbulent_displace"
        | "mesh_warp"
        | "cc_lens"
        | "polar_coordinates"
        | "wave_warp"
        | "vortex"
        | "fisheye"
        | "lens_correction"
        | "glitch_displacement"
        | "tiler"
        | "displacement_map"
        | "corner_pin"
        | "bend_it"
        | "venetian_blinds"
        | "heat_distortion"
        | "rain_ripples"
        | "cc_kaleida"
        | "pinch_punch"
        | "refraction_lens" => "distort",
        "chroma_key"
        | "luma_key_range"
        | "alpha_from_luminance"
        | "matte_choke_spread"
        | "alpha_feather"
        | "simple_choker"
        | "matte_choker" => "key",
        "film_grain" | "fractal_noise" | "flicker" | "star_field" | "fire_automaton"
        | "perlin_flow" | "fbm_turbulence" => "texture",
        "glow" | "vignette" | "crt_scanlines" | "mosaic" | "emboss" | "bevel_alpha"
        | "light_sweep" | "glow_pro" | "sobel_edges" | "find_edges" | "solarize"
        | "glass_edge_bevel" | "light_leak" | "scanline_glitch" | "night_vision" | "halftone"
        | "pixel_sort" | "cross_hatch" | "cmyk_halftone" | "checkerboard" | "strobe_light" => {
            "stylize"
        }
        "shadow" | "offset" | "linear_wipe" | "letterbox" | "reflection_map" => "composite",
        _ => "composite",
    }
}

pub(crate) fn rgba_to_hex(color: &[f32; 4]) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub(crate) fn effect_type_label(effect: &kagari_vfx::core::timeline::EffectType) -> &'static str {
    use kagari_vfx::core::timeline::EffectType;
    match effect {
        EffectType::GaussianBlur { .. } => "ぼかし",
        EffectType::ColorTint { .. } => "色調",
        EffectType::DropShadow { .. } => "影",
        EffectType::Vignette { .. } => "ビネット",
        EffectType::Levels { .. } => "Levels",
        EffectType::HueSaturation { .. } => "HSL",
        EffectType::Glow { .. } => "Glow",
        EffectType::MotionBlur { .. } => "モーションブラー",
        EffectType::FilmGrain { .. } => "フィルムグレイン",
        EffectType::FilmEmulation { .. } => "フィルムエミュレーション",
        EffectType::Colorama { .. } => "Colorama (カラーサイクル)",
        EffectType::Posterize { .. } => "ポスタライズ",
        EffectType::Solarize { .. } => "ソラライズ",
        EffectType::DirectionalBlur { .. } => "方向ぼかし",
        EffectType::RadialBlur { .. } => "放射状ぼかし",
        EffectType::BilateralFilter { .. } => "バイラテラルフィルター",
        EffectType::NightVision { .. } => "ナイトビジョン",
        EffectType::Halftone { .. } => "ハーフトーン",
        EffectType::PixelSort { .. } => "ピクセルソート",
        EffectType::CrossHatch { .. } => "クロスハッチ",
        EffectType::CmykHalftone { .. } => "CMYKハーフトーン",
        EffectType::HeatDistortion { .. } => "熱気ゆらぎ",
        EffectType::RainRipples { .. } => "雨の波紋",
        EffectType::CCKaleida { .. } => "万華鏡",
        EffectType::Sharpen { .. } => "シャープ",
        EffectType::Twirl { .. } => "渦巻き",
        EffectType::Bulge { .. } => "膨張・収縮",
        EffectType::Invert { .. } => "反転",
        EffectType::Offset { .. } => "オフセット",
        EffectType::Threshold { .. } => "しきい値",
        EffectType::LinearWipe { .. } => "リニアワイプ",
        EffectType::Spherize { .. } => "球面化",
        EffectType::Vibrance { .. } => "自然な彩度",
        EffectType::WhiteBalance { .. } => "ホワイトバランス",
        EffectType::ChromaticAberration { .. } => "色収差",
        EffectType::ChromaKey { .. } => "クロマキー",
        EffectType::AlphaFeather { .. } => "アルファフェザー",
        EffectType::SimpleChoker { .. } => "シンプルチョーカー",
        EffectType::MatteChoker { .. } => "マットチョーカー",
        EffectType::AlphaFromLuminance { .. } => "輝度からアルファ",
        EffectType::MatteChokeSpread { .. } => "マット収縮・拡張",
        EffectType::TurbulentDisplace { .. } => "タービュレント",
        EffectType::MeshWarp { .. } => "メッシュワープ (4隅ワープ)",
        EffectType::CcLens { .. } => "CC Lens",
        EffectType::PolarCoordinates { .. } => "極座標",
        EffectType::WaveWarp { .. } => "波形ワープ",
        EffectType::Vortex { .. } => "渦",
        EffectType::Fisheye { .. } => "魚眼レンズ",
        EffectType::LensCorrection { .. } => "レンズ補正",
        EffectType::GlitchDisplacement { .. } => "グリッチディスプレイス",
        EffectType::Tiler { .. } => "タイル",
        EffectType::HslAdjust { .. } => "HSL 調整",
        EffectType::CrtScanlines { .. } => "CRT スキャンライン",
        EffectType::ShiftChannels { .. } => "チャンネルシフト",
        EffectType::Minimax { .. } => "ミニマックス",
        EffectType::FractalNoise { .. } => "フラクタルノイズ",
        EffectType::Curves { .. } => "トーンカーブ",
        EffectType::CompoundBlur { .. } => "コンパウンドブラー",
        EffectType::DisplacementMap { .. } => "ディスプレイスメントマップ",
        EffectType::Mosaic { .. } => "モザイク",
        EffectType::Flicker { .. } => "フリッカー",
        EffectType::DirectionalSharpen { .. } => "方向シャープ",
        EffectType::Emboss { .. } => "エンボス",
        EffectType::BevelAlpha { .. } => "アルファベベル",
        EffectType::Letterbox { .. } => "レターボックス",
        EffectType::LumaKeyRange { .. } => "輝度キー",
        EffectType::Tritone { .. } => "トライトーン",
        EffectType::GradientMap { .. } => "グラデーションマップ",
        EffectType::LightSweep { .. } => "ライトスイープ",
        EffectType::RadialFastBlur { .. } => "ラジアル高速ぼかし",
        EffectType::BendIt { .. } => "曲げ",
        EffectType::VenetianBlinds { .. } => "ベネチアンブラインド",
        EffectType::GlowPro { .. } => "Glow Pro",
        EffectType::SobelEdges { .. } => "Sobel Edges",
        EffectType::FindEdges { .. } => "Find Edges",
        EffectType::MedianFilter { .. } => "メディアンフィルター",
        EffectType::FireAutomaton { .. } => "セルオートマトン火炎",
        EffectType::StarField { .. } => "星空",
        EffectType::PinchPunch { .. } => "ピンチ・パンチ",
        EffectType::GlassEdgeBevel { .. } => "ガラスエッジ",
        EffectType::RefractionLens { .. } => "屈折レンズ",
        EffectType::LightLeak { .. } => "ライトリーク",
        EffectType::PerlinFlow { .. } => "パーリンフロー",
        EffectType::FbmTurbulence { .. } => "FBMタービュランス",
        EffectType::ReflectionMap { .. } => "反射",
        EffectType::ScanlineGlitch { .. } => "走査線グリッチ",
        EffectType::GradientRamp { .. } => "グラデーションランプ",
        EffectType::Checkerboard { .. } => "チェッカーボード",
        EffectType::StrobeLight { .. } => "ストロボ",
        _ => "その他",
    }
}

pub(crate) fn effect_param_id_matches(a: &str, b: &str) -> bool {
    norm_param_id(a) == norm_param_id(b)
}

pub(crate) fn scalar_effect_parameters(
    effect: &kagari_vfx::core::timeline::EffectType,
) -> Vec<(String, String)> {
    use kagari_vfx::core::effect_params::ParamRefRef;
    let labels = effect_parameter_specs(effect, 0)
        .into_iter()
        .map(|(id, label, _, _)| (norm_param_id(id), label))
        .collect::<std::collections::HashMap<_, _>>();
    effect
        .animatable_params_ref()
        .into_iter()
        .filter_map(|(id, parameter)| {
            matches!(parameter, ParamRefRef::Scalar(_)).then(|| {
                let label = labels.get(&norm_param_id(id)).copied().unwrap_or(id);
                (id.to_owned(), crate::ame_studio_rust_i18n::tr(label))
            })
        })
        .collect()
}

pub(crate) fn effect_panel_color_specs(
    effect: &kagari_vfx::core::timeline::EffectType,
    frame: u32,
) -> Vec<(&'static str, &'static str, [f32; 4])> {
    use kagari_vfx::core::timeline::EffectType;
    let rgb = |color: [f32; 3]| [color[0], color[1], color[2], 1.0];
    let mut specs = match effect {
        EffectType::ColorTint { color, .. } => {
            vec![("Tint Color", "色", color.evaluate(frame))]
        }
        EffectType::DropShadow { color, .. } => {
            vec![("Shadow Color", "影の色", color.evaluate(frame))]
        }
        EffectType::Vignette { color, .. } => {
            vec![("Vignette Color", "ビネット色", color.evaluate(frame))]
        }
        EffectType::Glow { color, .. } => {
            vec![("Glow Color", "グロー色", color.evaluate(frame))]
        }
        EffectType::LensFlare { color, .. } => {
            vec![("Flare Color", "フレア色", color.evaluate(frame))]
        }
        EffectType::ChromaKey { screen_color, .. } => {
            vec![("Screen Color", "キー色", rgb(screen_color.evaluate(frame)))]
        }
        EffectType::Tritone {
            shadow_color,
            mid_color,
            highlight_color,
        } => vec![
            (
                "Shadow Color",
                "シャドウ色",
                rgb(shadow_color.evaluate(frame)),
            ),
            ("Mid Color", "中間色", rgb(mid_color.evaluate(frame))),
            (
                "Highlight Color",
                "ハイライト色",
                rgb(highlight_color.evaluate(frame)),
            ),
        ],
        EffectType::GradientMap {
            low_color,
            mid_color,
            high_color,
        } => vec![
            ("Low Color", "暗部色", rgb(low_color.evaluate(frame))),
            ("Mid Color", "中間色", rgb(mid_color.evaluate(frame))),
            ("High Color", "明部色", rgb(high_color.evaluate(frame))),
        ],
        _ => Vec::new(),
    };
    use kagari_vfx::core::effect_params::ParamRefRef;
    let known = specs
        .iter()
        .map(|(id, _, _)| norm_param_id(id))
        .collect::<std::collections::HashSet<_>>();
    for (id, parameter) in effect.animatable_params_ref() {
        if known.contains(&norm_param_id(id)) {
            continue;
        }
        let color = match parameter {
            ParamRefRef::Vec3(track) => Some(rgb(track.evaluate(frame))),
            ParamRefRef::Vec4Color(track) => Some(track.evaluate(frame)),
            _ => None,
        };
        if let Some(color) = color {
            specs.push((id, effect_color_parameter_label(id), color));
        }
    }
    specs
}

pub(crate) fn effect_color_parameter_label(id: &str) -> &'static str {
    match norm_param_id(id).as_str() {
        "start_color" => "開始色",
        "end_color" => "終了色",
        "color_1" => "色1",
        "color_2" => "色2",
        "strobe_color" => "ストロボ色",
        _ => "色",
    }
}

pub(crate) fn graph_effect_parameter_label(
    layer: &kagari_vfx::core::timeline::Layer,
    effect_id: Option<&str>,
    parameter_id: Option<&str>,
) -> Option<String> {
    let effect = layer
        .effects
        .iter()
        .find(|effect| Some(effect.id.as_str()) == effect_id)?;
    scalar_effect_parameters(&effect.effect_type)
        .into_iter()
        .find(|(id, _)| Some(id.as_str()) == parameter_id)
        .map(|(_, label)| {
            format!(
                "{} · {}",
                effect.name,
                crate::ame_studio_rust_i18n::tr(&label)
            )
        })
}

pub(crate) fn scalar_effect_track<'a>(
    layer: &'a kagari_vfx::core::timeline::Layer,
    effect_id: Option<&str>,
    parameter_id: Option<&str>,
) -> Option<&'a kagari_vfx::core::timeline::Animatable<f32>> {
    let effect = layer
        .effects
        .iter()
        .find(|effect| Some(effect.id.as_str()) == effect_id)?;
    effect
        .effect_type
        .animatable_params_ref()
        .into_iter()
        .find_map(|(id, parameter)| {
            if !parameter_id.is_some_and(|p| effect_param_id_matches(id, p)) {
                return None;
            }
            match parameter {
                kagari_vfx::core::effect_params::ParamRefRef::Scalar(track) => Some(track),
                _ => None,
            }
        })
}

pub(crate) fn scalar_effect_track_mut<'a>(
    layer: &'a mut kagari_vfx::core::timeline::Layer,
    effect_id: Option<&str>,
    parameter_id: Option<&str>,
) -> Option<&'a mut kagari_vfx::core::timeline::Animatable<f32>> {
    let effect = layer
        .effects
        .iter_mut()
        .find(|effect| Some(effect.id.as_str()) == effect_id)?;
    effect
        .effect_type
        .animatable_params()
        .into_iter()
        .find_map(|(id, parameter)| {
            if !parameter_id.is_some_and(|p| effect_param_id_matches(id, p)) {
                return None;
            }
            match parameter {
                kagari_vfx::core::effect_params::ParamRef::Scalar(track) => Some(track),
                _ => None,
            }
        })
}

pub(crate) fn effect_color_track<'a>(
    layer: &'a kagari_vfx::core::timeline::Layer,
    effect_id: Option<&str>,
    parameter_id: Option<&str>,
) -> Option<&'a kagari_vfx::core::timeline::Animatable<[f32; 4]>> {
    let effect = layer
        .effects
        .iter()
        .find(|effect| Some(effect.id.as_str()) == effect_id)?;
    effect
        .effect_type
        .animatable_params_ref()
        .into_iter()
        .find_map(|(id, parameter)| {
            if !parameter_id.is_some_and(|p| effect_param_id_matches(id, p)) {
                return None;
            }
            match parameter {
                kagari_vfx::core::effect_params::ParamRefRef::Vec4Color(track) => Some(track),
                _ => None,
            }
        })
}

pub(crate) fn effect_color_track_mut<'a>(
    layer: &'a mut kagari_vfx::core::timeline::Layer,
    effect_id: Option<&str>,
    parameter_id: Option<&str>,
) -> Option<&'a mut kagari_vfx::core::timeline::Animatable<[f32; 4]>> {
    let effect = layer
        .effects
        .iter_mut()
        .find(|effect| Some(effect.id.as_str()) == effect_id)?;
    effect
        .effect_type
        .animatable_params()
        .into_iter()
        .find_map(|(id, parameter)| {
            if !parameter_id.is_some_and(|p| effect_param_id_matches(id, p)) {
                return None;
            }
            match parameter {
                kagari_vfx::core::effect_params::ParamRef::Vec4Color(track) => Some(track),
                _ => None,
            }
        })
}

pub(crate) fn effect_color_component(channel: GraphChannel) -> Option<usize> {
    match channel {
        GraphChannel::EffectColorRed => Some(0),
        GraphChannel::EffectColorGreen => Some(1),
        GraphChannel::EffectColorBlue => Some(2),
        GraphChannel::EffectColorAlpha => Some(3),
        _ => None,
    }
}

pub(crate) fn graph_color_component_name(channel: GraphChannel) -> &'static str {
    match channel {
        GraphChannel::EffectColorRed => "R",
        GraphChannel::EffectColorGreen => "G",
        GraphChannel::EffectColorBlue => "B",
        GraphChannel::EffectColorAlpha => "A",
        _ => "",
    }
}

pub(crate) fn update_color_component_graph_track(
    track: &mut kagari_vfx::core::timeline::Animatable<[f32; 4]>,
    component: usize,
    source_frame: u32,
    target_frame: u32,
    value: f32,
) -> bool {
    if track.keyframes().is_none() {
        return false;
    }
    if source_frame != target_frame && !track.move_keyframe(source_frame, target_frame) {
        return false;
    }
    let mut color = track.evaluate(target_frame);
    color[component] = value;
    track.set_value_at_frame(target_frame, color);
    true
}

pub(crate) fn shape_parameter_track(
    layer: &kagari_vfx::core::timeline::Layer,
    channel: GraphChannel,
) -> Option<&kagari_vfx::core::timeline::Animatable<f32>> {
    use kagari_vfx::core::timeline::{LayerType, ShapeType};
    let LayerType::Shape { shape_type, .. } = &layer.layer_type else {
        return None;
    };
    match (shape_type, channel) {
        (
            ShapeType::Rectangle { width, .. } | ShapeType::Ellipse { width, .. },
            GraphChannel::ShapeWidth,
        ) => Some(width),
        (
            ShapeType::Rectangle { height, .. } | ShapeType::Ellipse { height, .. },
            GraphChannel::ShapeHeight,
        ) => Some(height),
        (ShapeType::Rectangle { corner_radius, .. }, GraphChannel::ShapeCornerRadius) => {
            Some(corner_radius)
        }
        (ShapeType::Star { points, .. }, GraphChannel::ShapePoints) => Some(points),
        (ShapeType::Star { inner_radius, .. }, GraphChannel::ShapeInnerRadius) => {
            Some(inner_radius)
        }
        (ShapeType::Star { outer_radius, .. }, GraphChannel::ShapeOuterRadius) => {
            Some(outer_radius)
        }
        (ShapeType::Polygon { sides, .. }, GraphChannel::ShapeSides) => Some(sides),
        (ShapeType::Polygon { radius, .. }, GraphChannel::ShapeRadius) => Some(radius),
        _ => None,
    }
}

pub(crate) fn shape_parameter_track_mut(
    layer: &mut kagari_vfx::core::timeline::Layer,
    channel: GraphChannel,
) -> Option<&mut kagari_vfx::core::timeline::Animatable<f32>> {
    use kagari_vfx::core::timeline::{LayerType, ShapeType};
    let LayerType::Shape { shape_type, .. } = &mut layer.layer_type else {
        return None;
    };
    match (shape_type, channel) {
        (
            ShapeType::Rectangle { width, .. } | ShapeType::Ellipse { width, .. },
            GraphChannel::ShapeWidth,
        ) => Some(width),
        (
            ShapeType::Rectangle { height, .. } | ShapeType::Ellipse { height, .. },
            GraphChannel::ShapeHeight,
        ) => Some(height),
        (ShapeType::Rectangle { corner_radius, .. }, GraphChannel::ShapeCornerRadius) => {
            Some(corner_radius)
        }
        (ShapeType::Star { points, .. }, GraphChannel::ShapePoints) => Some(points),
        (ShapeType::Star { inner_radius, .. }, GraphChannel::ShapeInnerRadius) => {
            Some(inner_radius)
        }
        (ShapeType::Star { outer_radius, .. }, GraphChannel::ShapeOuterRadius) => {
            Some(outer_radius)
        }
        (ShapeType::Polygon { sides, .. }, GraphChannel::ShapeSides) => Some(sides),
        (ShapeType::Polygon { radius, .. }, GraphChannel::ShapeRadius) => Some(radius),
        _ => None,
    }
}

pub(crate) fn set_f32_if_changed(target: &mut f32, next: f32) -> bool {
    if !next.is_finite() || (*target - next).abs() <= f32::EPSILON {
        false
    } else {
        *target = next;
        true
    }
}

pub(crate) fn parse_hex_rgb(input: &str, alpha: f32) -> Option<[f32; 4]> {
    let value = input.trim().strip_prefix('#').unwrap_or(input.trim());
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let red = u8::from_str_radix(&value[0..2], 16).ok()?;
    let green = u8::from_str_radix(&value[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&value[4..6], 16).ok()?;
    Some([
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
        alpha.clamp(0.0, 1.0),
    ])
}

pub(crate) fn add_current_keyframe<T: kagari_vfx::core::property::Interpolate>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
) {
    add_current_keyframe_with_interpolation(
        track,
        frame,
        kagari_vfx::core::keyframe::InterpolationType::Linear,
    );
}

pub(crate) fn add_current_keyframe_with_interpolation<
    T: kagari_vfx::core::property::Interpolate,
>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
    interpolation: kagari_vfx::core::keyframe::InterpolationType,
) {
    let value = track.evaluate(frame);
    track.set_keyframe(kagari_vfx::core::keyframe::Keyframe::new(
        frame,
        value,
        interpolation,
    ));
}

pub(crate) fn set_animatable_at_frame<T: Clone>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
    value: T,
) -> bool {
    set_animatable_at_frame_auto_key(track, frame, value, false)
}

pub(crate) fn set_animatable_at_frame_auto_key<T: Clone>(
    track: &mut kagari_vfx::core::timeline::Animatable<T>,
    frame: u32,
    value: T,
    auto_key: bool,
) -> bool {
    if auto_key || track.keyframes().is_some() {
        track.set_keyframe(kagari_vfx::core::keyframe::Keyframe::new(
            frame,
            value,
            kagari_vfx::core::keyframe::InterpolationType::Linear,
        ));
    } else {
        *track = kagari_vfx::core::timeline::Animatable::new_constant(value);
    }
    true
}

pub(crate) fn effect_parameter_range(
    effect: &kagari_vfx::core::timeline::EffectType,
    parameter_id: &str,
) -> (f32, f32) {
    use kagari_vfx::core::timeline::EffectType;
    match (effect, parameter_id) {
        (EffectType::GaussianBlur { .. }, "blur_radius") => (0.0, 200.0),
        (EffectType::ColorTint { .. }, "intensity") => (0.0, 100.0),
        (EffectType::DropShadow { .. }, "opacity") => (0.0, 100.0),
        (EffectType::DropShadow { .. }, "direction") => (-180.0, 180.0),
        (EffectType::DropShadow { .. }, "distance") => (0.0, 200.0),
        (EffectType::DropShadow { .. }, "softness") => (0.0, 100.0),
        (EffectType::Levels { .. }, "gamma") => (0.1, 4.0),
        (EffectType::Levels { .. }, _) => (0.0, 1.0),
        (EffectType::HueSaturation { .. }, "hue_shift") => (-180.0, 180.0),
        (EffectType::HslAdjust { .. }, "hue_deg") => (-180.0, 180.0),
        (
            EffectType::HueSaturation { .. } | EffectType::HslAdjust { .. },
            "saturation" | "lightness",
        ) => (-100.0, 100.0),
        (EffectType::FractalNoise { .. }, "fractal_type") => (0.0, 3.0),
        (EffectType::FractalNoise { .. }, "contrast") => (0.0, 300.0),
        (EffectType::FractalNoise { .. }, "brightness") => (-100.0, 100.0),
        (EffectType::FractalNoise { .. }, "complexity") => (1.0, 10.0),
        (EffectType::Curves { .. }, "channel") => (0.0, 3.0),
        (EffectType::Minimax { .. }, "operation") => (0.0, 1.0),
        (EffectType::Minimax { .. }, "radius") => (0.0, 16.0),
        (
            EffectType::ShiftChannels { .. },
            "take_red" | "take_green" | "take_blue" | "take_alpha",
        ) => (0.0, 5.0),
        (EffectType::Letterbox { .. }, "frac") => (0.0, 0.5),
        // Vignette's kernel accepts a normalized shape control and clamps it
        // to 0.1..10. Keeping the UI range compact makes the useful values
        // around the default (1.0) adjustable instead of spending nearly the
        // whole slider below the kernel's effective minimum.
        (EffectType::Vignette { .. }, "roundness") => (0.1, 2.0),
        (EffectType::PolarCoordinates { .. }, "interpolation") => (0.0, 1.0),
        (EffectType::FilmEmulation { .. }, "lift") => (-0.5, 0.5),
        (EffectType::FilmEmulation { .. }, "gamma" | "gain") => (0.2, 2.2),
        (EffectType::FilmEmulation { .. }, "hue_shift") => (-45.0, 45.0),
        (EffectType::FilmEmulation { .. }, _) => (0.0, 2.0),
        (EffectType::Colorama { .. }, "preset") => (0.0, 3.0),
        (EffectType::Colorama { .. }, "cycle_phase") => (-360.0, 360.0),
        (EffectType::FireAutomaton { .. }, "intensity") => (0.0, 10.0),
        (EffectType::StarField { .. }, "num_stars") => (1.0, 2000.0),
        (EffectType::StarField { .. }, "depth_speed") => (-10.0, 10.0),
        (EffectType::PinchPunch { .. }, "radius") => (1.0, 2000.0),
        (EffectType::PinchPunch { .. }, "amount") => (-1.0, 1.0),
        (EffectType::GlassEdgeBevel { .. }, "bevel_size") => (1.0, 128.0),
        (EffectType::GlassEdgeBevel { .. }, "refraction") => (0.0, 5.0),
        (EffectType::RefractionLens { .. }, "radius") => (1.0, 2000.0),
        (EffectType::RefractionLens { .. }, "ior") => (0.1, 3.0),
        (EffectType::LightLeak { .. }, "pos_x" | "pos_y") => (0.0, 1.0),
        (EffectType::LightLeak { .. }, "intensity") => (0.0, 1.0),
        (EffectType::PerlinFlow { .. }, "scale") => (0.1, 100.0),
        (EffectType::FbmTurbulence { .. }, "octaves") => (1.0, 8.0),
        (EffectType::FbmTurbulence { .. }, "amplitude") => (0.0, 100.0),
        (EffectType::ReflectionMap { .. }, "reflect_y") => (0.0, 1.0),
        (EffectType::ReflectionMap { .. }, "fade_dist") => (1.0, 4000.0),
        (EffectType::ReflectionMap { .. }, "opacity") => (0.0, 1.0),
        (EffectType::ScanlineGlitch { .. }, "jitter_amount") => (0.0, 100.0),
        (EffectType::Checkerboard { .. }, "box_size") => (1.0, 512.0),
        (EffectType::StrobeLight { .. }, "interval_frames") => (1.0, 120.0),
        // Glow parameters are authored in percent and normalized by the
        // renderer. The default intensity is 60, so a 0..5 range prevented
        // the slider from ever reaching the initial value.
        (EffectType::Glow { .. }, "intensity") => (0.0, 100.0),
        (EffectType::Glow { .. }, "radius") => (0.0, 200.0),
        (EffectType::Glow { .. }, "threshold") => (0.0, 100.0),
        (EffectType::GlowPro { .. }, "intensity") => (0.0, 4.0),
        (EffectType::GlowPro { .. }, "radius") => (0.0, 128.0),
        (EffectType::GlowPro { .. }, "threshold") => (0.0, 1.0),
        (EffectType::MotionBlur { .. }, "shutter_angle") => (0.0, 720.0),
        (EffectType::Solarize { .. }, "threshold") => (0.0, 255.0),
        (EffectType::Posterize { .. }, "levels") => (2.0, 256.0),
        (EffectType::Mosaic { .. }, "block_w" | "block_h") => (1.0, 256.0),
        (EffectType::CompoundBlur { .. }, "max_blur") => (0.0, 32.0),
        (EffectType::LumaKeyRange { .. }, "low_threshold" | "high_threshold") => (0.0, 255.0),
        (EffectType::GlitchDisplacement { .. } | EffectType::Flicker { .. }, "seed") => {
            (0.0, 99_999.0)
        }
        (EffectType::NightVision { .. }, "amplification") => (0.0, 5.0),
        (EffectType::Halftone { .. }, "cell_size") => (2.0, 64.0),
        (EffectType::PixelSort { .. }, "threshold") => (0.0, 255.0),
        (EffectType::CrossHatch { .. }, "line_gap") => (2.0, 64.0),
        (EffectType::CrossHatch { .. }, "threshold") => (0.0, 255.0),
        (EffectType::CmykHalftone { .. }, "dot_size") => (2.0, 64.0),
        (EffectType::HeatDistortion { .. }, "strength") => (0.0, 30.0),
        (EffectType::HeatDistortion { .. }, "speed") => (0.0, 5.0),
        (EffectType::RainRipples { .. }, "drop_count") => (0.0, 100.0),
        (EffectType::RainRipples { .. }, "wave_strength") => (0.0, 50.0),
        (EffectType::CCKaleida { .. }, "sides") => (2.0, 64.0),
        (EffectType::AlphaFeather { .. }, "radius") => (1.0, 64.0),
        (EffectType::SimpleChoker { .. }, "choke_amount")
        | (EffectType::MatteChoker { .. }, "choke_amount") => (-100.0, 100.0),
        (EffectType::MatteChoker { .. }, "gray_level") => (0.0, 100.0),
        (EffectType::MatteChokeSpread { .. }, "radius") => (1.0, 64.0),
        (EffectType::MatteChokeSpread { .. }, "expand")
        | (EffectType::AlphaFromLuminance { .. }, "invert")
        | (EffectType::SobelEdges { .. } | EffectType::FindEdges { .. }, "invert") => (0.0, 1.0),
        (EffectType::RadialBlur { .. }, "amount") => (0.0, 1.0),
        (EffectType::BilateralFilter { .. }, "radius") => (1.0, 32.0),
        (EffectType::BilateralFilter { .. }, "spatial_sigma") => (0.1, 32.0),
        (EffectType::BilateralFilter { .. }, "color_sigma") => (0.1, 100.0),
        (EffectType::MedianFilter { .. }, "radius") => (1.0, 16.0),
        (EffectType::Sharpen { .. }, "amount") => (0.0, 5.0),
        (_, "opacity" | "intensity" | "amount") => (0.0, 100.0),
        (
            _,
            "angle" | "direction" | "hue" | "hue_deg" | "hue_shift_deg" | "angle_deg"
            | "direction_deg" | "light_angle_deg",
        ) => (-180.0, 180.0),
        (_, "gamma" | "gain") => (0.1, 4.0),
        (_, "lift") => (-0.5, 0.5),
        (_, "radius" | "blur_radius" | "distance" | "softness") => (0.0, 200.0),
        _ => (0.0, 100.0),
    }
}

pub(crate) fn effect_parameter_choice_kind(
    effect: &kagari_vfx::core::timeline::EffectType,
    parameter_id: &str,
) -> Option<&'static str> {
    use kagari_vfx::core::timeline::EffectType;
    match (effect, parameter_id) {
        (EffectType::Posterize { .. }, "levels")
        | (EffectType::FbmTurbulence { .. }, "octaves")
        | (EffectType::StarField { .. }, "num_stars")
        | (EffectType::Checkerboard { .. }, "box_size")
        | (EffectType::StrobeLight { .. }, "interval_frames")
        | (EffectType::RainRipples { .. }, "drop_count")
        | (EffectType::CCKaleida { .. }, "sides")
        | (EffectType::Halftone { .. }, "cell_size")
        | (EffectType::PixelSort { .. }, "threshold")
        | (EffectType::CrossHatch { .. }, "line_gap" | "threshold")
        | (EffectType::CmykHalftone { .. }, "dot_size")
        | (EffectType::AlphaFeather { .. }, "radius")
        | (EffectType::MatteChokeSpread { .. }, "radius")
        | (EffectType::BilateralFilter { .. }, "radius")
        | (EffectType::Minimax { .. }, "radius")
        | (EffectType::MedianFilter { .. }, "radius")
        | (EffectType::Mosaic { .. }, "block_w" | "block_h")
        | (EffectType::CompoundBlur { .. }, "max_blur")
        | (
            EffectType::CompoundBlur { .. } | EffectType::DisplacementMap { .. },
            "source_layer_idx",
        )
        | (EffectType::LumaKeyRange { .. }, "low_threshold" | "high_threshold")
        | (EffectType::FractalNoise { .. }, "complexity") => Some("integer"),
        (
            EffectType::GlitchDisplacement { .. }
            | EffectType::Flicker { .. }
            | EffectType::ScanlineGlitch { .. },
            "seed",
        ) => Some("seed"),
        (EffectType::Colorama { .. }, "preset") => Some("colorama_preset"),
        (EffectType::FractalNoise { .. }, "fractal_type") => Some("fractal_type"),
        (EffectType::Curves { .. }, "channel") => Some("curves_channel"),
        (EffectType::Minimax { .. }, "operation") => Some("minimax_operation"),
        (
            EffectType::ShiftChannels { .. },
            "take_red" | "take_green" | "take_blue" | "take_alpha",
        ) => Some("channel_source"),
        (
            EffectType::AlphaFromLuminance { .. }
            | EffectType::SobelEdges { .. }
            | EffectType::FindEdges { .. },
            "invert",
        ) => Some("boolean"),
        (EffectType::MatteChokeSpread { .. }, "expand") => Some("matte_choke_mode"),
        _ => None,
    }
}

pub(crate) fn effect_parameter_choice_label_key(
    choice_kind: &str,
    value: f32,
) -> Option<&'static str> {
    let index = value.round() as i32;
    match (choice_kind, index) {
        ("colorama_preset", 0) => Some("fx_colorama_rainbow"),
        ("colorama_preset", 1) => Some("fx_colorama_heatmap"),
        ("colorama_preset", 2) => Some("fx_colorama_sepia"),
        ("colorama_preset", _) => Some("fx_colorama_solarize"),
        ("fractal_type", 0) => Some("fx_fractal_basic"),
        ("fractal_type", 1) => Some("fx_fractal_turbulence"),
        ("fractal_type", 2) => Some("fx_fractal_dynamic"),
        ("fractal_type", _) => Some("fx_fractal_ridged"),
        ("curves_channel", 0) => Some("fx_curves_rgb"),
        ("curves_channel", 1) => Some("lbl_red"),
        ("curves_channel", 2) => Some("lbl_green"),
        ("curves_channel", _) => Some("lbl_blue"),
        ("minimax_operation", value) if value > 0 => Some("fx_minimax_dilate"),
        ("minimax_operation", _) => Some("fx_minimax_erode"),
        ("channel_source", 0) => Some("lbl_red"),
        ("channel_source", 1) => Some("lbl_green"),
        ("channel_source", 2) => Some("lbl_blue"),
        ("channel_source", 3) => Some("fx_channel_alpha"),
        ("channel_source", 4) => Some("off"),
        ("channel_source", _) => Some("on"),
        ("boolean", value) if value > 0 => Some("on"),
        ("boolean", _) => Some("off"),
        ("matte_choke_mode", value) if value > 0 => Some("fx_minimax_dilate"),
        ("matte_choke_mode", _) => Some("fx_minimax_erode"),
        _ => None,
    }
}

pub(crate) fn normalize_effect_param(value: f32, min: f32, max: f32) -> f64 {
    let span = (max - min).max(1e-5);
    f64::from(((value - min) / span).clamp(0.0, 1.0))
}
