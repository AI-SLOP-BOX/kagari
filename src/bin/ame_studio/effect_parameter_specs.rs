pub(crate) fn norm_param_id(id: &str) -> String {
    let normalized = id.trim().to_ascii_lowercase().replace(' ', "_");
    match normalized.as_str() {
        "block_width" => "block_w".to_owned(),
        "block_height" => "block_h".to_owned(),
        "hue_°" => "hue_deg".to_owned(),
        "direction_°" => "direction_deg".to_owned(),
        "angle" => "angle_deg".to_owned(),
        "light_angle" => "light_angle_deg".to_owned(),
        "fold_direction" => "fold_direction_deg".to_owned(),
        "light_direction" => "light_direction_deg".to_owned(),
        "red_shift" => "shift_r".to_owned(),
        "blue_shift" => "shift_b".to_owned(),
        "scale_%" => "scale_percent".to_owned(),
        "stripe_width" => "width".to_owned(),
        "grain_intensity" => "intensity".to_owned(),
        "star_count" => "num_stars".to_owned(),
        "fade_distance" => "fade_dist".to_owned(),
        "jitter" => "jitter_amount".to_owned(),
        "interval" => "interval_frames".to_owned(),
        "position_x" => "pos_x".to_owned(),
        "position_y" => "pos_y".to_owned(),
        "bars" => "frac".to_owned(),
        _ => normalized,
    }
}

pub(crate) fn effect_parameter_specs(
    effect: &kagari_vfx::core::timeline::EffectType,
    frame: u32,
) -> Vec<(&'static str, &'static str, f32, &'static str)> {
    use kagari_vfx::core::timeline::EffectType;
    let mut specs = match effect {
        EffectType::GaussianBlur { blur_radius } => {
            vec![("blur_radius", "半径", blur_radius.evaluate(frame), "px")]
        }
        EffectType::ColorTint { intensity, .. } => {
            vec![("intensity", "強度", intensity.evaluate(frame), "%")]
        }
        EffectType::DropShadow {
            opacity,
            direction,
            distance,
            softness,
            ..
        } => vec![
            ("opacity", "不透明度", opacity.evaluate(frame), "%"),
            ("direction", "角度", direction.evaluate(frame), "°"),
            ("distance", "距離", distance.evaluate(frame), "px"),
            ("softness", "ぼかし", softness.evaluate(frame), "px"),
        ],
        EffectType::Vignette {
            intensity,
            roundness,
            feather,
            ..
        } => vec![
            ("intensity", "強度", intensity.evaluate(frame), "%"),
            ("roundness", "丸み", roundness.evaluate(frame), ""),
            ("feather", "ぼかし", feather.evaluate(frame), "%"),
        ],
        EffectType::Levels {
            input_black,
            input_white,
            gamma,
            output_black,
            output_white,
        } => vec![
            ("input_black", "入力黒", input_black.evaluate(frame), ""),
            ("input_white", "入力白", input_white.evaluate(frame), ""),
            ("gamma", "ガンマ", gamma.evaluate(frame), ""),
            ("output_black", "出力黒", output_black.evaluate(frame), ""),
            ("output_white", "出力白", output_white.evaluate(frame), ""),
        ],
        EffectType::HueSaturation {
            hue_shift,
            saturation,
            lightness,
        } => vec![
            ("hue_shift", "色相", hue_shift.evaluate(frame), "°"),
            ("saturation", "彩度", saturation.evaluate(frame), "%"),
            ("lightness", "明度", lightness.evaluate(frame), "%"),
        ],
        EffectType::Glow {
            threshold,
            radius,
            intensity,
            ..
        } => vec![
            ("threshold", "しきい値", threshold.evaluate(frame), "%"),
            ("radius", "半径", radius.evaluate(frame), "px"),
            ("intensity", "強度", intensity.evaluate(frame), "%"),
        ],
        EffectType::MotionBlur { shutter_angle, .. } => vec![(
            "shutter_angle",
            "シャッター角",
            shutter_angle.evaluate(frame),
            "°",
        )],
        EffectType::FilmGrain { intensity, .. } => {
            vec![("intensity", "強度", intensity.evaluate(frame), "%")]
        }
        EffectType::FilmEmulation {
            lift,
            gamma,
            gain,
            hue_shift_deg,
        } => vec![
            ("lift", "リフト", lift.evaluate(frame), ""),
            ("gamma", "ガンマ", gamma.evaluate(frame), ""),
            ("gain", "ゲイン", gain.evaluate(frame), ""),
            (
                "hue_shift",
                "色相シフト",
                hue_shift_deg.evaluate(frame),
                "°",
            ),
        ],
        EffectType::Colorama {
            preset_index,
            cycle_phase,
        } => vec![
            ("preset", "プリセット", preset_index.evaluate(frame), ""),
            (
                "cycle_phase",
                "サイクル位相",
                cycle_phase.evaluate(frame),
                "°",
            ),
        ],
        EffectType::Posterize { levels } => {
            vec![("levels", "階調数", levels.evaluate(frame), "段")]
        }
        EffectType::Solarize { threshold } => {
            vec![("threshold", "しきい値", threshold.evaluate(frame), "")]
        }
        EffectType::DirectionalBlur { angle, length } => vec![
            ("angle", "角度", angle.evaluate(frame), "°"),
            ("length", "長さ", length.evaluate(frame), "px"),
        ],
        EffectType::RadialBlur { amount } => {
            vec![("amount", "強度", amount.evaluate(frame), "×")]
        }
        EffectType::BilateralFilter {
            radius,
            spatial_sigma,
            color_sigma,
        } => vec![
            ("radius", "半径", radius.evaluate(frame), "px"),
            (
                "spatial_sigma",
                "空間スケール",
                spatial_sigma.evaluate(frame),
                "px",
            ),
            ("color_sigma", "色差許容", color_sigma.evaluate(frame), ""),
        ],
        EffectType::NightVision { amplification } => {
            vec![("amplification", "増幅", amplification.evaluate(frame), "×")]
        }
        EffectType::Halftone { cell_size } => {
            vec![("cell_size", "網点サイズ", cell_size.evaluate(frame), "px")]
        }
        EffectType::PixelSort { threshold } => {
            vec![("threshold", "輝度しきい値", threshold.evaluate(frame), "")]
        }
        EffectType::CrossHatch {
            line_gap,
            threshold,
        } => vec![
            ("line_gap", "線間隔", line_gap.evaluate(frame), "px"),
            ("threshold", "輝度しきい値", threshold.evaluate(frame), ""),
        ],
        EffectType::CmykHalftone { dot_size } => {
            vec![("dot_size", "網点サイズ", dot_size.evaluate(frame), "px")]
        }
        EffectType::HeatDistortion { strength, speed } => vec![
            ("strength", "強さ", strength.evaluate(frame), "px"),
            ("speed", "速度", speed.evaluate(frame), "×"),
        ],
        EffectType::RainRipples {
            drop_count,
            wave_strength,
        } => vec![
            ("drop_count", "波紋の数", drop_count.evaluate(frame), ""),
            (
                "wave_strength",
                "波の強さ",
                wave_strength.evaluate(frame),
                "",
            ),
        ],
        EffectType::CCKaleida { sides } => {
            vec![("sides", "分割数", sides.evaluate(frame), "")]
        }
        EffectType::Sharpen { amount } => {
            vec![("amount", "量", amount.evaluate(frame), "×")]
        }
        EffectType::ChromaticAberration {
            shift_r,
            shift_b,
            edge_falloff,
            ..
        } => vec![
            ("shift_r", "赤シフト", shift_r.evaluate(frame), "px"),
            ("shift_b", "青シフト", shift_b.evaluate(frame), "px"),
            ("edge_falloff", "端の減衰", edge_falloff.evaluate(frame), ""),
        ],
        EffectType::ChromaKey {
            screen_gain,
            clip_black,
            clip_white,
            ..
        } => vec![
            ("screen_gain", "ゲイン", screen_gain.evaluate(frame), ""),
            ("clip_black", "黒クリップ", clip_black.evaluate(frame), ""),
            ("clip_white", "白クリップ", clip_white.evaluate(frame), ""),
        ],
        EffectType::AlphaFeather { radius } => {
            vec![("radius", "半径", radius.evaluate(frame), "px")]
        }
        EffectType::SimpleChoker { choke_amount } => {
            vec![("choke_amount", "縮小", choke_amount.evaluate(frame), "%")]
        }
        EffectType::MatteChoker {
            choke_amount,
            gray_level,
        } => vec![
            ("choke_amount", "縮小", choke_amount.evaluate(frame), "%"),
            (
                "gray_level",
                "グレーしきい値",
                gray_level.evaluate(frame) * 100.0,
                "%",
            ),
        ],
        EffectType::AlphaFromLuminance { invert } => {
            vec![("invert", "反転", f32::from(*invert), "")]
        }
        EffectType::MatteChokeSpread { radius, expand } => vec![
            ("radius", "半径", radius.evaluate(frame), "px"),
            ("expand", "モード", f32::from(*expand), ""),
        ],
        EffectType::SobelEdges { invert } | EffectType::FindEdges { invert } => {
            vec![("invert", "反転", f32::from(*invert), "")]
        }
        EffectType::TurbulentDisplace {
            amount,
            size,
            evolution,
            complexity,
        } => vec![
            ("amount", "量", amount.evaluate(frame), "px"),
            ("size", "サイズ", size.evaluate(frame), "px"),
            ("evolution", "進化", evolution.evaluate(frame), ""),
            ("complexity", "複雑さ", complexity.evaluate(frame), ""),
        ],
        EffectType::CcLens { convergence, zoom } => vec![
            ("convergence", "収束", convergence.evaluate(frame), ""),
            ("zoom", "ズーム", zoom.evaluate(frame), ""),
        ],
        EffectType::PolarCoordinates { interpolation, .. } => {
            vec![("interpolation", "補間", interpolation.evaluate(frame), "")]
        }
        EffectType::WaveWarp {
            wave_height,
            wave_width,
            speed,
            direction_deg,
            ..
        } => vec![
            ("wave_height", "波の高さ", wave_height.evaluate(frame), "px"),
            ("wave_width", "波の幅", wave_width.evaluate(frame), "px"),
            ("speed", "速度", speed.evaluate(frame), ""),
            ("direction_deg", "方向", direction_deg.evaluate(frame), "°"),
        ],
        EffectType::Vortex { radius, angle_deg } => vec![
            ("radius", "半径", radius.evaluate(frame), ""),
            ("angle_deg", "角度", angle_deg.evaluate(frame), "°"),
        ],
        EffectType::Fisheye { strength } => {
            vec![("strength", "強度", strength.evaluate(frame), "")]
        }
        EffectType::LensCorrection { k1, k2 } => vec![
            ("k1", "K1", k1.evaluate(frame), ""),
            ("k2", "K2", k2.evaluate(frame), ""),
        ],
        EffectType::GlitchDisplacement { seed, amount } => vec![
            ("seed", "シード", seed.evaluate(frame), ""),
            ("amount", "量", amount.evaluate(frame), ""),
        ],
        EffectType::Tiler { scale_percent, .. } => {
            vec![(
                "scale_percent",
                "スケール",
                scale_percent.evaluate(frame),
                "%",
            )]
        }
        EffectType::HslAdjust {
            hue_deg,
            saturation,
            lightness,
        } => vec![
            ("hue_deg", "色相", hue_deg.evaluate(frame), "°"),
            ("saturation", "彩度", saturation.evaluate(frame), "%"),
            ("lightness", "明度", lightness.evaluate(frame), "%"),
        ],
        EffectType::CrtScanlines {
            line_spacing,
            intensity,
        } => vec![
            ("line_spacing", "線間隔", line_spacing.evaluate(frame), "px"),
            ("intensity", "強度", intensity.evaluate(frame), "%"),
        ],
        EffectType::ShiftChannels {
            take_red,
            take_green,
            take_blue,
            take_alpha,
        } => vec![
            ("take_red", "赤", take_red.evaluate(frame), ""),
            ("take_green", "緑", take_green.evaluate(frame), ""),
            ("take_blue", "青", take_blue.evaluate(frame), ""),
            ("take_alpha", "アルファ", take_alpha.evaluate(frame), ""),
        ],
        EffectType::Minimax { operation, radius } => vec![
            ("operation", "演算", operation.evaluate(frame), ""),
            ("radius", "半径", radius.evaluate(frame), "px"),
        ],
        EffectType::FractalNoise {
            contrast,
            brightness,
            complexity,
            evolution,
            ..
        } => vec![
            ("contrast", "コントラスト", contrast.evaluate(frame), "%"),
            ("brightness", "明るさ", brightness.evaluate(frame), ""),
            ("complexity", "複雑さ", complexity.evaluate(frame), ""),
            ("evolution", "進化", evolution.evaluate(frame), ""),
        ],
        EffectType::Curves { channel } => {
            vec![("channel", "チャンネル", channel.evaluate(frame), "")]
        }
        EffectType::CompoundBlur {
            source_layer,
            max_blur,
        } => vec![
            (
                "source_layer_idx",
                "参照レイヤー番号",
                source_layer.evaluate(frame),
                "",
            ),
            ("max_blur", "最大ぼかし", max_blur.evaluate(frame), "px"),
        ],
        EffectType::DisplacementMap {
            source_layer,
            max_horizontal,
            max_vertical,
        } => vec![
            (
                "source_layer_idx",
                "参照レイヤー番号",
                source_layer.evaluate(frame),
                "",
            ),
            (
                "max_horizontal",
                "水平量",
                max_horizontal.evaluate(frame),
                "px",
            ),
            ("max_vertical", "垂直量", max_vertical.evaluate(frame), "px"),
        ],
        EffectType::Mosaic { block_w, block_h } => vec![
            ("block_w", "幅", block_w.evaluate(frame), "px"),
            ("block_h", "高さ", block_h.evaluate(frame), "px"),
        ],
        EffectType::Flicker {
            amount,
            speed,
            seed,
        } => vec![
            ("amount", "量", amount.evaluate(frame), "%"),
            ("speed", "速度", speed.evaluate(frame), ""),
            ("seed", "シード", seed.evaluate(frame), ""),
        ],
        EffectType::DirectionalSharpen {
            angle_deg,
            strength,
        } => vec![
            ("angle_deg", "角度", angle_deg.evaluate(frame), "°"),
            ("strength", "強度", strength.evaluate(frame), "%"),
        ],
        EffectType::Emboss { angle_deg, depth } => vec![
            ("angle_deg", "角度", angle_deg.evaluate(frame), "°"),
            ("depth", "深度", depth.evaluate(frame), "%"),
        ],
        EffectType::BevelAlpha {
            depth,
            light_angle_deg,
        } => vec![
            ("depth", "深度", depth.evaluate(frame), "%"),
            (
                "light_angle_deg",
                "ライト角度",
                light_angle_deg.evaluate(frame),
                "°",
            ),
        ],
        EffectType::Letterbox { frac } => vec![("frac", "比率", frac.evaluate(frame), "")],
        EffectType::LumaKeyRange {
            low_threshold,
            high_threshold,
            ..
        } => vec![
            (
                "low_threshold",
                "低しきい値",
                low_threshold.evaluate(frame),
                "",
            ),
            (
                "high_threshold",
                "高しきい値",
                high_threshold.evaluate(frame),
                "",
            ),
        ],
        EffectType::LightSweep {
            direction_deg,
            center,
            width,
            sweep_intensity,
            edge_intensity,
        } => vec![
            ("direction_deg", "方向", direction_deg.evaluate(frame), "°"),
            ("center", "中心", center.evaluate(frame), ""),
            ("width", "幅", width.evaluate(frame), ""),
            (
                "sweep_intensity",
                "スイープ強度",
                sweep_intensity.evaluate(frame),
                "%",
            ),
            (
                "edge_intensity",
                "エッジ強度",
                edge_intensity.evaluate(frame),
                "%",
            ),
        ],
        EffectType::RadialFastBlur { amount, .. } => {
            vec![("amount", "量", amount.evaluate(frame), "%")]
        }
        EffectType::BendIt {
            top_offset,
            bottom_offset,
        } => vec![
            (
                "top_offset",
                "上オフセット",
                top_offset.evaluate(frame),
                "px",
            ),
            (
                "bottom_offset",
                "下オフセット",
                bottom_offset.evaluate(frame),
                "px",
            ),
        ],
        EffectType::VenetianBlinds { completion, width } => vec![
            ("completion", "完了率", completion.evaluate(frame), "%"),
            ("width", "幅", width.evaluate(frame), "px"),
        ],
        EffectType::GlowPro {
            threshold,
            radius,
            intensity,
        } => vec![
            ("threshold", "しきい値", threshold.evaluate(frame), ""),
            ("radius", "半径", radius.evaluate(frame), "px"),
            ("intensity", "強度", intensity.evaluate(frame), "×"),
        ],
        EffectType::MedianFilter { radius } => {
            vec![("radius", "半径", radius.evaluate(frame), "px")]
        }
        EffectType::FireAutomaton { intensity } => {
            vec![("intensity", "強度", intensity.evaluate(frame), "×")]
        }
        EffectType::StarField {
            num_stars,
            depth_speed,
        } => vec![
            ("num_stars", "星の数", num_stars.evaluate(frame), "個"),
            (
                "depth_speed",
                "奥行き速度",
                depth_speed.evaluate(frame),
                "×",
            ),
        ],
        EffectType::PinchPunch { radius, amount } => vec![
            ("radius", "半径", radius.evaluate(frame), "px"),
            ("amount", "変形量", amount.evaluate(frame), ""),
        ],
        EffectType::GlassEdgeBevel {
            bevel_size,
            refraction,
        } => vec![
            ("bevel_size", "ベベル幅", bevel_size.evaluate(frame), "px"),
            ("refraction", "屈折", refraction.evaluate(frame), "×"),
        ],
        EffectType::RefractionLens { radius, ior } => vec![
            ("radius", "半径", radius.evaluate(frame), "px"),
            ("ior", "屈折率", ior.evaluate(frame), ""),
        ],
        EffectType::LightLeak {
            pos_x,
            pos_y,
            intensity,
        } => vec![
            ("pos_x", "光源X", pos_x.evaluate(frame), ""),
            ("pos_y", "光源Y", pos_y.evaluate(frame), ""),
            ("intensity", "強度", intensity.evaluate(frame), "×"),
        ],
        EffectType::PerlinFlow { scale } => {
            vec![("scale", "ノイズスケール", scale.evaluate(frame), "×")]
        }
        EffectType::FbmTurbulence { octaves, amplitude } => vec![
            ("octaves", "オクターブ数", octaves.evaluate(frame), ""),
            ("amplitude", "振幅", amplitude.evaluate(frame), "px"),
        ],
        EffectType::ReflectionMap {
            reflect_y,
            fade_dist,
            opacity,
        } => vec![
            ("reflect_y", "反射位置", reflect_y.evaluate(frame), ""),
            ("fade_dist", "減衰距離", fade_dist.evaluate(frame), "px"),
            ("opacity", "不透明度", opacity.evaluate(frame), ""),
        ],
        EffectType::ScanlineGlitch {
            jitter_amount,
            seed,
        } => vec![
            (
                "jitter_amount",
                "ジッター",
                jitter_amount.evaluate(frame),
                "px",
            ),
            ("seed", "シード", seed.evaluate(frame), ""),
        ],
        EffectType::Checkerboard { box_size, .. } => {
            vec![("box_size", "マス目サイズ", box_size.evaluate(frame), "px")]
        }
        EffectType::StrobeLight {
            interval_frames, ..
        } => vec![(
            "interval_frames",
            "点滅間隔",
            interval_frames.evaluate(frame),
            "f",
        )],
        _ => Vec::new(),
    };
    use kagari_vfx::core::effect_params::ParamRefRef;
    let known = specs
        .iter()
        .map(|(id, _, _, _)| norm_param_id(id))
        .collect::<std::collections::HashSet<_>>();
    for (id, parameter) in effect.animatable_params_ref() {
        if known.contains(&norm_param_id(id)) {
            continue;
        }
        if let ParamRefRef::Scalar(track) = parameter {
            // Expose reflected scalar tracks for newly wired effects without
            // requiring a hand-written property row for every effect type.
            specs.push((id, id, track.evaluate(frame), ""));
        }
    }
    specs
}

pub(crate) fn effect_parameter_keyframe_count(
    effect_type: &kagari_vfx::core::timeline::EffectType,
    parameter_id: &str,
) -> usize {
    use kagari_vfx::core::effect_params::ParamRefRef;
    effect_type
        .animatable_params_ref()
        .into_iter()
        .find_map(|(id, param_ref)| {
            if !crate::effect_param_id_matches(id, parameter_id) {
                return None;
            }
            Some(match param_ref {
                ParamRefRef::Scalar(track) => track.keyframes().map_or(0, |k| k.len()),
                ParamRefRef::Vec2(track) => track.keyframes().map_or(0, |k| k.len()),
                ParamRefRef::Vec3(track) => track.keyframes().map_or(0, |k| k.len()),
                ParamRefRef::Vec4Color(track) => track.keyframes().map_or(0, |k| k.len()),
            })
        })
        .unwrap_or(0)
}
