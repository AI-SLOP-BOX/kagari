use super::*;

const EFFECT_SEARCH_RESULTS_LIMIT: usize = 8;

fn normalize_effect_search(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn effect_catalog_category_label(category: &str) -> &'static str {
    match category {
        "color" => "色補正",
        "blur" => "ブラー・光学",
        "distort" => "歪み",
        "key" => "キーイング",
        "texture" => "質感・ノイズ",
        "stylize" => "スタイライズ",
        _ => "合成・ユーティリティ",
    }
}

fn effect_catalog_aliases(id: &str) -> &'static [&'static str] {
    let normalized_id = normalize_effect_search(id);
    match normalized_id.as_str() {
        "blur" => &[
            "gaussian",
            "gaussian blur",
            "defocus",
            "soften",
            "ガウスぼかし",
        ],
        "radialblur" => &["zoom blur", "radial zoom", "ズームぼかし"],
        "bilateralfilter" => &[
            "edge preserving smooth",
            "noise reduction",
            "輪郭保持平滑化",
            "ノイズ低減",
        ],
        "meshwarp" => &[
            "mesh",
            "four corner warp",
            "4 corner warp",
            "メッシュ",
            "4隅ワープ",
        ],
        "radialfastblur" => &["fast radial", "高速放射状ぼかし"],
        "glow" => &["bloom", "halo", "発光", "ブルーム"],
        "shadow" => &["drop shadow", "cast shadow", "ドロップシャドウ"],
        "huesaturation" => &["hue", "saturation", "色相", "彩度"],
        "levels" => &[
            "tonal range",
            "white point",
            "black point",
            "レベル補正",
            "階調補正",
        ],
        "curves" => &["tone curve", "color curves", "トーンカーブ"],
        "whitebalance" => &["temperature", "color temperature", "色温度"],
        "filmgrain" => &["grain", "film noise", "フィルム粒子"],
        "filmemulation" => &[
            "film look",
            "film color",
            "filmic grade",
            "フィルムルック",
            "フィルム調",
        ],
        "vignette" => &["edge darkening", "周辺減光"],
        "chromakey" => &[
            "green screen",
            "greenscreen",
            "keying",
            "グリーンバック",
            "キーイング",
        ],
        "chromaticaberration" => &["color fringing", "rgb split", "色ずれ"],
        "fractalnoise" => &["noise", "clouds", "turbulence", "ノイズ"],
        "mosaic" => &["pixelate", "pixelation", "pixel", "ピクセル化"],
        "nightvision" => &["green phosphor", "infrared look", "暗視", "ナイトビジョン"],
        "halftone" => &["comic dots", "dot screen", "網点"],
        "pixelsort" => &["pixel sorting", "glitch sort", "ピクセルソート"],
        "crosshatch" => &["cross hatch", "ink sketch", "クロスハッチ"],
        "cmykhalftone" => &["color halftone", "print dots", "CMYK網点"],
        "heatdistortion" => &["heat haze", "thermal shimmer", "陽炎"],
        "rainripples" => &["water ripple", "rain drops", "雨紋"],
        "cckaleida" => &["kaleidoscope", "鏡像万華鏡"],
        "posterize" => &["posterization", "color bands", "減色"],
        "solarize" => &[
            "solarization",
            "solarisation",
            "ソラリゼーション",
            "ソラライズ",
        ],
        "motionblur" => &["speed blur", "動きぼかし", "速度ブラー"],
        "colorama" => &["color cycle", "cycling colors", "色相サイクル"],
        "sharpen" => &["unsharp mask", "detail", "シャープ化", "輪郭強調"],
        "directionalsharpen" => &["directional detail", "方向性シャープ", "輪郭強調"],
        "linearwipe" => &["transition wipe", "リニアワイプ", "ワイプ"],
        "lumakeyrange" => &["luma key", "brightness key", "輝度キー", "輝度抜き"],
        "alphafeather" => &["matte feather", "edge feather", "アルファ境界ぼかし"],
        "simplechoker" => &["alpha choke", "マット縮小", "アルファチョーク"],
        "mattechoker" => &["matte cleanup", "マット調整", "マットチョーカー"],
        "alphafromluminance" => &["luma to alpha", "luminance matte", "輝度をアルファに"],
        "mattechokespread" => &["alpha expand", "matte expand", "マット膨張"],
        "shiftchannels" => &["rgb shift", "channel shift", "チャンネルずらし"],
        "glitchdisplacement" => &["glitch", "digital distortion", "グリッチ"],
        "turbulentdisplace" => &["turbulence", "organic distortion", "乱流変位"],
        "fisheye" => &["wide angle", "barrel distortion", "魚眼", "魚眼歪み"],
        "lenscorrection" => &["distortion correction", "レンズ歪み補正"],
        "lightsweep" => &["shine", "glint", "光沢スイープ"],
        "starfield" => &["stars", "space", "starscape", "星", "宇宙"],
        "fireautomaton" => &["fire", "flame", "セルオートマトン火炎"],
        "pinchpunch" => &["pinch", "punch", "bulge", "凹凸"],
        "glassedgebevel" => &["glass", "bevel", "ガラス"],
        "refractionlens" => &["refraction", "lens", "屈折"],
        "lightleak" => &["light leak", "film burn", "光漏れ"],
        "perlinflow" => &["perlin noise", "flow noise", "パーリンノイズ"],
        "fbmturbulence" => &["fractal turbulence", "fbm noise", "乱流ノイズ"],
        "reflectionmap" => &["reflection", "mirror reflection", "映り込み"],
        "scanlineglitch" => &["scanline jitter", "horizontal glitch", "走査線"],
        "gradientramp" => &["gradient", "color ramp", "グラデーション"],
        "checkerboard" => &["checker board", "棋盤", "市松模様"],
        "strobelight" => &["strobe", "flash", "点滅"],
        _ => super::ame_studio_effect_search_aliases::aliases(normalized_id.as_str()),
    }
}

impl KagariStudio {
    pub(crate) fn sync_effect_bindings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let source_layer_max = self
            .project_model
            .active_composition()
            .layers
            .len()
            .saturating_sub(1) as f32;
        let selected_layer = self.selected_layer_id.as_deref().and_then(|id| {
            self.project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == id)
        });
        let selected_effect = selected_layer.and_then(|layer| {
            self.selected_effect_id
                .as_deref()
                .and_then(|effect_id| layer.effects.iter().find(|effect| effect.id == effect_id))
        });
        let selected_effect_index = selected_layer.and_then(|layer| {
            self.selected_effect_id.as_deref().and_then(|effect_id| {
                layer
                    .effects
                    .iter()
                    .position(|effect| effect.id == effect_id)
            })
        });
        let selected_effect_colors = selected_effect
            .map(|effect| {
                effect_panel_color_specs(&effect.effect_type, self.current_frame)
                    .into_iter()
                    .map(|(id, label, color)| {
                        Value::Record(std::collections::BTreeMap::from([
                            ("id".to_owned(), Value::String(id.to_owned())),
                            (
                                "label".to_owned(),
                                Value::String(crate::ame_studio_rust_i18n::tr(label)),
                            ),
                            ("value".to_owned(), Value::String(rgba_to_hex(&color))),
                        ]))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let selected_effect_color = selected_effect_colors
            .first()
            .and_then(|color| match color {
                Value::Record(record) => match record.get("value") {
                    Some(Value::String(value)) => Some(value.clone()),
                    _ => None,
                },
                _ => None,
            });
        self.ui.set_binding(
            "has_selected_effect_color",
            Value::Bool(!selected_effect_colors.is_empty()),
        )?;
        self.ui.set_binding(
            "selected_effect_colors",
            Value::List(selected_effect_colors),
        )?;
        self.ui.set_binding(
            "selected_effect_color",
            Value::String(selected_effect_color.unwrap_or_else(|| "#FFFFFF".to_owned())),
        )?;
        let effect_query = normalize_effect_search(&self.effect_search);
        let effect_query_terms =
            super::ame_studio_effect_search_aliases::search_terms(&self.effect_search);
        self.ui.set_binding(
            "effect_search_has_query",
            Value::Bool(!effect_query.is_empty()),
        )?;
        self.ui.set_binding(
            "effect_browser_expanded",
            Value::Bool(self.effect_browser_expanded),
        )?;
        let effect_catalog = [
            ("blur", "ぼかし"),
            ("tint", "色調"),
            ("shadow", "影"),
            ("glow", "Glow"),
            ("film_emulation", "フィルムエミュレーション"),
            ("vignette", "ビネット"),
            ("hue_saturation", "HSL"),
            ("levels", "Levels"),
            ("motion_blur", "モーションブラー"),
            ("film_grain", "フィルムグレイン"),
            ("posterize", "ポスタライズ"),
            ("solarize", "ソラライズ"),
            ("directional_blur", "方向ぼかし"),
            ("radial_blur", "放射状ぼかし"),
            ("bilateral_filter", "バイラテラルフィルター"),
            ("night_vision", "ナイトビジョン"),
            ("halftone", "ハーフトーン"),
            ("pixel_sort", "ピクセルソート"),
            ("cross_hatch", "クロスハッチ"),
            ("cmyk_halftone", "CMYKハーフトーン"),
            ("heat_distortion", "熱気ゆらぎ"),
            ("rain_ripples", "雨の波紋"),
            ("cc_kaleida", "万華鏡"),
            ("sharpen", "シャープ"),
            ("twirl", "渦巻き"),
            ("bulge", "膨張・収縮"),
            ("invert", "反転"),
            ("offset", "オフセット"),
            ("threshold", "しきい値"),
            ("linear_wipe", "リニアワイプ"),
            ("spherize", "球面化"),
            ("vibrance", "自然な彩度"),
            ("white_balance", "ホワイトバランス"),
            ("chromatic_aberration", "色収差"),
            ("chroma_key", "クロマキー"),
            ("alpha_feather", "アルファフェザー"),
            ("simple_choker", "シンプルチョーカー"),
            ("matte_choker", "マットチョーカー"),
            ("alpha_from_luminance", "輝度からアルファ"),
            ("matte_choke_spread", "マット収縮・拡張"),
            ("turbulent_displace", "タービュレントディスプレイス"),
            ("mesh_warp", "メッシュワープ (4隅ワープ)"),
            ("cc_lens", "CC Lens"),
            ("corner_pin", "コーナーピン (8-DOF)"),
            ("polar_coordinates", "極座標"),
            ("wave_warp", "波形ワープ"),
            ("vortex", "渦"),
            ("fisheye", "魚眼レンズ"),
            ("lens_correction", "レンズ補正"),
            ("glitch_displacement", "グリッチディスプレイス"),
            ("tiler", "タイル"),
            ("hsl_adjust", "HSL 調整"),
            ("crt_scanlines", "CRT スキャンライン"),
            ("shift_channels", "チャンネルシフト"),
            ("minimax", "ミニマックス"),
            ("fractal_noise", "フラクタルノイズ"),
            ("curves", "トーンカーブ"),
            ("compound_blur", "コンパウンドブラー"),
            ("displacement_map", "ディスプレイスメントマップ"),
            ("mosaic", "モザイク"),
            ("flicker", "フリッカー"),
            ("directional_sharpen", "方向シャープ"),
            ("emboss", "エンボス"),
            ("bevel_alpha", "アルファベベル"),
            ("letterbox", "レターボックス"),
            ("luma_key_range", "輝度キー"),
            ("tritone", "トライトーン"),
            ("gradient_map", "グラデーションマップ"),
            ("light_sweep", "ライトスイープ"),
            ("radial_fast_blur", "ラジアル高速ぼかし"),
            ("bend_it", "曲げ"),
            ("venetian_blinds", "ベネチアンブラインド"),
            ("glow_pro", "Glow Pro"),
            ("colorama", "Colorama (カラーサイクル)"),
            ("sobel_edges", "Sobel Edges"),
            ("find_edges", "Find Edges"),
            ("median_filter", "メディアンフィルター"),
            ("fire_automaton", "セルオートマトン火炎"),
            ("star_field", "星空"),
            ("pinch_punch", "ピンチ・パンチ"),
            ("glass_edge_bevel", "ガラスエッジ"),
            ("refraction_lens", "屈折レンズ"),
            ("light_leak", "ライトリーク"),
            ("perlin_flow", "パーリンフロー"),
            ("fbm_turbulence", "FBMタービュランス"),
            ("reflection_map", "反射"),
            ("scanline_glitch", "走査線グリッチ"),
            ("gradient_ramp", "グラデーションランプ"),
            ("checkerboard", "チェッカーボード"),
            ("strobe_light", "ストロボ"),
        ];
        let mut browser_effects = effect_catalog
            .iter()
            .filter(|(id, _)| {
                self.effect_category == "all"
                    || (self.effect_category == "favorites"
                        && self
                            .favorite_effect_ids
                            .iter()
                            .any(|favorite| favorite == *id))
                    || (self.effect_category != "favorites"
                        && effect_catalog_category(id) == self.effect_category)
            })
            .collect::<Vec<_>>();
        browser_effects.sort_by_key(|(id, label)| {
            let category_order = match effect_catalog_category(id) {
                "color" => 0,
                "blur" => 1,
                "distort" => 2,
                "key" => 3,
                "stylize" => 4,
                "texture" => 5,
                _ => 6,
            };
            (
                category_order,
                normalize_effect_search(id),
                normalize_effect_search(label),
            )
        });
        let effect_browser_items = browser_effects
            .into_iter()
            .map(|(id, label)| {
                Value::Record(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::String((*id).to_owned())),
                    (
                        "label".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(label)),
                    ),
                    (
                        "category".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(
                            effect_catalog_category_label(effect_catalog_category(id)),
                        )),
                    ),
                    (
                        "favorite".to_owned(),
                        Value::Bool(
                            self.favorite_effect_ids
                                .iter()
                                .any(|favorite| favorite == *id),
                        ),
                    ),
                ]))
            })
            .collect::<Vec<_>>();
        self.ui.set_binding(
            "has_effect_browser_items",
            Value::Bool(!effect_browser_items.is_empty()),
        )?;
        self.ui
            .set_binding("effect_browser_items", Value::List(effect_browser_items))?;
        let recent_effect_items = self
            .recent_effect_ids
            .iter()
            .filter_map(|recent_id| {
                effect_catalog
                    .iter()
                    .find(|(id, _)| *id == recent_id.as_str())
            })
            .map(|(id, label)| {
                Value::Record(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::String((*id).to_owned())),
                    (
                        "label".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(label)),
                    ),
                    (
                        "category".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(
                            effect_catalog_category_label(effect_catalog_category(id)),
                        )),
                    ),
                    (
                        "favorite".to_owned(),
                        Value::Bool(
                            self.favorite_effect_ids
                                .iter()
                                .any(|favorite| favorite == *id),
                        ),
                    ),
                ]))
            })
            .collect::<Vec<_>>();
        self.ui.set_binding(
            "has_recent_effect_items",
            Value::Bool(!recent_effect_items.is_empty()),
        )?;
        self.ui
            .set_binding("recent_effect_items", Value::List(recent_effect_items))?;
        let mut matching_effects = effect_catalog
            .iter()
            .filter(|(id, label)| {
                let id = normalize_effect_search(id);
                let source_label = normalize_effect_search(label);
                let localized_label =
                    normalize_effect_search(&crate::ame_studio_rust_i18n::tr(label));
                !effect_query.is_empty()
                    && (id.contains(&effect_query)
                        || source_label.contains(&effect_query)
                        || localized_label.contains(&effect_query)
                        || super::ame_studio_effect_search_aliases::search_terms_match(
                            id.as_str(),
                            &effect_query_terms,
                        )
                        || super::ame_studio_effect_search_aliases::search_terms_match(
                            label,
                            &effect_query_terms,
                        )
                        || super::ame_studio_effect_search_aliases::search_terms_match(
                            &crate::ame_studio_rust_i18n::tr(label),
                            &effect_query_terms,
                        )
                        || super::ame_studio_effect_search_aliases::alias_match_rank(
                            effect_catalog_aliases(id.as_str()),
                            &effect_query,
                            &effect_query_terms,
                        )
                        .is_some())
            })
            .collect::<Vec<_>>();
        matching_effects.sort_by_key(|(id, label)| {
            let id = normalize_effect_search(id);
            let source_label = normalize_effect_search(label);
            let localized_label = normalize_effect_search(&crate::ame_studio_rust_i18n::tr(label));
            let alias_rank = super::ame_studio_effect_search_aliases::alias_match_rank(
                effect_catalog_aliases(&id),
                &effect_query,
                &effect_query_terms,
            )
            .unwrap_or(3);
            if effect_query == id
                || effect_query == source_label
                || effect_query == localized_label
                || alias_rank == 0
            {
                0
            } else if alias_rank == 1
                || id.starts_with(&effect_query)
                || source_label.starts_with(&effect_query)
                || localized_label.starts_with(&effect_query)
                || super::ame_studio_effect_search_aliases::search_terms_match(
                    id.as_str(),
                    &effect_query_terms,
                )
                || super::ame_studio_effect_search_aliases::search_terms_match(
                    label,
                    &effect_query_terms,
                )
                || super::ame_studio_effect_search_aliases::search_terms_match(
                    &crate::ame_studio_rust_i18n::tr(label),
                    &effect_query_terms,
                )
            {
                1
            } else {
                2
            }
        });
        let effect_catalog_match_count = matching_effects.len();
        let visible_effect_search_results_limit = if self.compact {
            EFFECT_SEARCH_RESULTS_LIMIT / 2
        } else {
            EFFECT_SEARCH_RESULTS_LIMIT
        };
        let has_more_effect_catalog_matches =
            effect_catalog_match_count > visible_effect_search_results_limit;
        let visible_effect_catalog_limit = if self.effect_catalog_expanded {
            effect_catalog_match_count
        } else {
            visible_effect_search_results_limit
        };
        let effect_catalog_items = matching_effects
            .into_iter()
            .take(visible_effect_catalog_limit)
            .map(|(id, label)| {
                Value::Record(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::String((*id).to_owned())),
                    (
                        "label".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(label)),
                    ),
                    (
                        "category".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(
                            effect_catalog_category_label(effect_catalog_category(id)),
                        )),
                    ),
                    (
                        "favorite".to_owned(),
                        Value::Bool(
                            self.favorite_effect_ids
                                .iter()
                                .any(|favorite| favorite == *id),
                        ),
                    ),
                ]))
            })
            .collect::<Vec<_>>();
        self.ui.set_binding(
            "has_effect_catalog_items",
            Value::Bool(!effect_catalog_items.is_empty()),
        )?;
        self.ui.set_binding(
            "effect_catalog_more_matches",
            Value::Bool(has_more_effect_catalog_matches),
        )?;
        self.ui.set_binding(
            "effect_catalog_expanded",
            Value::Bool(self.effect_catalog_expanded),
        )?;
        self.ui.set_binding(
            "effect_catalog_match_count",
            Value::Int(effect_catalog_match_count as i64),
        )?;
        self.ui
            .set_binding("effect_catalog_items", Value::List(effect_catalog_items))?;
        let effect_count = selected_layer.map_or(0, |layer| layer.effects.len());
        let effect_items = selected_layer
            .into_iter()
            .flat_map(|layer| layer.effects.iter().enumerate())
            .map(|(index, effect)| {
                let kind = crate::ame_studio_rust_i18n::tr(effect_type_label(&effect.effect_type));
                Value::Record(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::String(effect.id.clone())),
                    (
                        "name".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(&effect.name)),
                    ),
                    ("kind".to_owned(), Value::String(kind.to_owned())),
                    ("enabled".to_owned(), Value::Bool(effect.enabled)),
                    ("can_move_up".to_owned(), Value::Bool(index > 0)),
                    (
                        "can_move_down".to_owned(),
                        Value::Bool(index + 1 < effect_count),
                    ),
                    (
                        "selected".to_owned(),
                        Value::Bool(self.selected_effect_id.as_deref() == Some(effect.id.as_str())),
                    ),
                ]))
            })
            .collect::<Vec<_>>();
        self.ui
            .set_binding("has_effect_items", Value::Bool(!effect_items.is_empty()))?;
        self.ui
            .set_binding("effect_item_count", Value::Int(effect_count as i64))?;
        self.ui
            .set_binding("single_effect_item", Value::Bool(effect_count == 1))?;
        self.ui.set_binding(
            "has_selected_effect",
            Value::Bool(selected_effect.is_some()),
        )?;
        self.ui.set_binding(
            "selected_effect_name",
            Value::String(
                selected_effect
                    .map(|effect| crate::ame_studio_rust_i18n::tr(&effect.name))
                    .unwrap_or_default(),
            ),
        )?;
        self.ui.set_binding(
            "selected_effect_enabled",
            Value::Bool(selected_effect.is_some_and(|effect| effect.enabled)),
        )?;
        self.ui.set_binding(
            "selected_effect_position",
            Value::String(selected_effect_index.map_or_else(String::new, |index| {
                format!("{} / {}", index + 1, effect_count)
            })),
        )?;
        self.ui.set_binding(
            "selected_effect_can_move_up",
            Value::Bool(selected_effect_index.is_some_and(|index| index > 0)),
        )?;
        self.ui.set_binding(
            "selected_effect_can_move_down",
            Value::Bool(selected_effect_index.is_some_and(|index| index + 1 < effect_count)),
        )?;
        self.ui.set_binding(
            "has_effect_clipboard",
            Value::Bool(self.effect_clipboard.is_some()),
        )?;
        self.ui.set_binding(
            "has_layer_effect_clipboard",
            Value::Bool(!self.copied_layer_effects.is_empty()),
        )?;
        self.ui
            .set_binding("effect_items", Value::List(effect_items))?;
        let effect_parameters = selected_effect
            .map(|effect| {
                effect_parameter_specs(&effect.effect_type, self.current_frame)
                    .into_iter()
                    .map(|(id, label, value, unit)| {
                        let (min_v, max_v) = if id == "source_layer_idx" {
                            (0.0, source_layer_max)
                        } else {
                            effect_parameter_range(&effect.effect_type, id)
                        };
                        let choice_kind = effect_parameter_choice_kind(&effect.effect_type, id);
                        let normalized_value = if choice_kind == Some("integer") {
                            value.round()
                        } else {
                            value
                        };
                        let normalized = normalize_effect_param(normalized_value, min_v, max_v);
                        let formatted = if choice_kind.is_some() {
                            value.round().clamp(min_v, max_v).to_string()
                        } else if value.abs() >= 10.0 {
                            format!("{value:.1}")
                        } else {
                            format!("{value:.2}")
                        };
                        let value_label = choice_kind
                            .and_then(|kind| effect_parameter_choice_label_key(kind, value))
                            .map(crate::ame_studio_rust_i18n::tr)
                            .unwrap_or_else(|| formatted.clone());
                        Value::Record(std::collections::BTreeMap::from([
                            ("id".to_owned(), Value::String(id.to_owned())),
                            (
                                "choice_kind".to_owned(),
                                Value::String(choice_kind.unwrap_or_default().to_owned()),
                            ),
                            (
                                "label".to_owned(),
                                Value::String(crate::ame_studio_rust_i18n::tr(label)),
                            ),
                            ("value".to_owned(), Value::String(formatted)),
                            ("value_label".to_owned(), Value::String(value_label)),
                            ("unit".to_owned(), Value::String(unit.to_owned())),
                            ("normalized".to_owned(), Value::Float(normalized)),
                            ("is_numeric".to_owned(), Value::Bool(true)),
                        ]))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.ui.set_binding(
            "has_effect_parameters",
            Value::Bool(!effect_parameters.is_empty()),
        )?;
        self.ui
            .set_binding("effect_parameters", Value::List(effect_parameters))?;
        self.sync_color_grading_bindings()?;
        self.sync_tracker_bindings()?;
        self.sync_animation_preset_bindings()?;
        Ok(())
    }

    pub(crate) fn sync_animation_preset_bindings(
        &mut self,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let query = self.animation_preset_search.trim().to_lowercase();
        let animation_preset_items = KagariStudio::animation_preset_catalog()
            .iter()
            .filter(|(id, label, category, keywords)| {
                query.is_empty()
                    || id.to_lowercase().contains(&query)
                    || label.to_lowercase().contains(&query)
                    || category.to_lowercase().contains(&query)
                    || keywords.contains(&query)
            })
            .map(|(id, label, category, _)| {
                Value::Record(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::String((*id).to_owned())),
                    (
                        "label".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(label)),
                    ),
                    (
                        "category".to_owned(),
                        Value::String(crate::ame_studio_rust_i18n::tr(category)),
                    ),
                ]))
            })
            .collect::<Vec<_>>();
        self.ui.set_binding(
            "has_animation_preset_items",
            Value::Bool(!animation_preset_items.is_empty()),
        )?;
        self.ui.set_binding(
            "animation_preset_items",
            Value::List(animation_preset_items),
        )?;
        self.ui.set_binding(
            "animation_preset_search",
            Value::String(self.animation_preset_search.clone()),
        )?;
        self.ui.set_binding(
            "animation_preset_status",
            Value::String(self.animation_preset_status.clone()),
        )?;
        Ok(())
    }

    pub(crate) fn sync_tracker_bindings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let selected_layer = self.selected_layer_id.as_deref().and_then(|id| {
            self.project_model
                .active_composition()
                .layers
                .iter()
                .find(|layer| layer.id == id)
        });

        let tracker_items = selected_layer
            .map(|layer| {
                layer
                    .trackers
                    .iter()
                    .enumerate()
                    .map(|(index, tracker)| {
                        let points_count = match &tracker.position {
                            kagari_vfx::core::timeline::Animatable::Constant(_) => 1,
                            kagari_vfx::core::timeline::Animatable::Animated(kfs) => kfs.len(),
                        };
                        Value::Record(std::collections::BTreeMap::from([
                            ("id".to_owned(), Value::String(tracker.id.clone())),
                            ("name".to_owned(), Value::String(tracker.name.clone())),
                            (
                                "points_count".to_owned(),
                                Value::String(points_count.to_string()),
                            ),
                            (
                                "selected".to_owned(),
                                Value::Bool(self.selected_tracker_idx == index),
                            ),
                        ]))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let has_tracker_items = !tracker_items.is_empty();
        self.ui
            .set_binding("has_tracker_items", Value::Bool(has_tracker_items))?;
        self.ui
            .set_binding("tracker_items", Value::List(tracker_items))?;

        let current_layer_id = self.selected_layer_id.clone();
        let tracker_target_layers = if has_tracker_items {
            self.project_model
                .active_composition()
                .layers
                .iter()
                .filter(|layer| Some(&layer.id) != current_layer_id.as_ref())
                .map(|layer| {
                    Value::Record(std::collections::BTreeMap::from([
                        ("id".to_owned(), Value::String(layer.id.clone())),
                        ("name".to_owned(), Value::String(layer.name.clone())),
                        (
                            "selected".to_owned(),
                            Value::Bool(
                                self.selected_tracker_target_id.as_deref() == Some(&layer.id),
                            ),
                        ),
                    ]))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        self.ui
            .set_binding("tracker_target_layers", Value::List(tracker_target_layers))?;
        self.ui
            .set_binding("tracker_status", Value::String(self.tracker_status.clone()))?;
        Ok(())
    }
}
