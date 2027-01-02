fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn search_terms(value: &str) -> Vec<String> {
    value
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .map(|term| term.chars().flat_map(char::to_lowercase).collect())
        .collect()
}

pub(crate) fn search_terms_match(candidate: &str, query_terms: &[String]) -> bool {
    let candidate_terms = search_terms(candidate);
    !query_terms.is_empty()
        && query_terms.iter().all(|query| {
            candidate_terms
                .iter()
                .any(|candidate| candidate.contains(query))
        })
}

pub(crate) fn alias_match_rank(
    effect_aliases: &[&str],
    query: &str,
    query_terms: &[String],
) -> Option<u8> {
    effect_aliases
        .iter()
        .map(|alias| normalize(alias))
        .filter(|alias| alias.contains(query) || search_terms_match(alias, query_terms))
        .map(|alias| {
            if alias == query {
                0
            } else if alias.starts_with(query) || {
                let mut alias_terms = search_terms(&alias);
                let mut query_terms = query_terms.to_vec();
                alias_terms.sort();
                query_terms.sort();
                alias_terms == query_terms
            } {
                1
            } else {
                2
            }
        })
        .min()
}

pub(crate) fn aliases(normalized_id: &str) -> &'static [&'static str] {
    match normalized_id {
        "tint" => &["colorize", "colored tint", "着色", "色付け"],
        "directionalblur" => &["linear blur", "direction blur", "方向性ぼかし"],
        "twirl" => &["swirl", "twist distortion", "渦巻き変形"],
        "bulge" => &["lens bulge", "sphere bulge", "膨張変形"],
        "invert" => &["negative image", "color negative", "ネガ"],
        "offset" => &["seamless offset", "texture offset", "シームレススクロール"],
        "threshold" => &["binary threshold", "black white cutoff", "2値化"],
        "spherize" => &["spherical warp", "sphere distortion", "球体変形"],
        "vibrance" => &["color intensity", "smart saturation", "鮮やかさ"],
        "cclens" => &["lens distortion", "optical lens warp", "レンズ歪み"],
        "cornerpin" => &[
            "perspective corner pin",
            "four point perspective",
            "planar pin",
        ],
        "polarcoordinates" => &[
            "polar transform",
            "rectangular to polar",
            "radial coordinates",
        ],
        "wavewarp" => &["wave distortion", "wave ripple", "波形変形"],
        "vortex" => &["whirlpool distortion", "spiral warp", "渦巻き変形"],
        "tiler" => &["repeat image", "tile texture", "反復タイル"],
        "hsladjust" => &[
            "hue saturation lightness",
            "hsl color correction",
            "色相彩度輝度",
        ],
        "crtscanlines" => &["crt television", "retro tv", "ブラウン管"],
        "minimax" => &["morphology", "erode dilate", "侵食膨張"],
        "compoundblur" => &[
            "track matte blur",
            "layer driven blur",
            "入力レイヤーブラー",
        ],
        "displacementmap" => &["texture displacement", "map distortion", "変位マップ"],
        "flicker" => &["light flicker", "brightness flicker", "明滅"],
        "emboss" => &["relief shading", "raised surface", "浮き彫り"],
        "bevelalpha" => &["alpha bevel", "edge bevel alpha", "エッジベベル"],
        "letterbox" => &[
            "cinematic black bars",
            "widescreen bars",
            "シネマスコープ黒帯",
        ],
        "tritone" => &["three tone color", "three color grade", "3階調色"],
        "gradientmap" => &[
            "gradient colorize",
            "color lookup gradient",
            "グラデーション着色",
        ],
        "bendit" => &["mesh bend", "bend layer", "レイヤーを曲げる"],
        "venetianblinds" => &["slat wipe", "shutter transition", "ブラインドワイプ"],
        "glowpro" => &["optical bloom", "cinema glow", "光学グロー"],
        "sobeledges" => &["sobel", "edge detection", "ソーベル輪郭検出"],
        "findedges" => &["contour detect", "outline detect", "輪郭検出"],
        "medianfilter" => &[
            "median denoise",
            "remove speckles",
            "median blur",
            "中央値ノイズ除去",
        ],
        _ => &[],
    }
}
