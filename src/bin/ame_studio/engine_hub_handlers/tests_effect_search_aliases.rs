use super::*;

#[test]
fn effect_catalog_search_finds_common_synonyms_in_both_languages() {
    let mut app = KagariStudio::new().expect("studio app");
    for (query, expected_id) in [
        ("colorize", "tint"),
        ("linear blur", "directional_blur"),
        ("blur linear", "directional_blur"),
        ("denoise median", "median_filter"),
        ("warp mesh", "mesh_warp"),
        ("swirl", "twirl"),
        ("lens bulge", "bulge"),
        ("negative image", "invert"),
        ("seamless offset", "offset"),
        ("binary threshold", "threshold"),
        ("spherical warp", "spherize"),
        ("smart saturation", "vibrance"),
        ("lens distortion", "cc_lens"),
        ("four point perspective", "corner_pin"),
        ("rectangular to polar", "polar_coordinates"),
        ("wave distortion", "wave_warp"),
        ("whirlpool distortion", "vortex"),
        ("repeat image", "tiler"),
        ("hue saturation lightness", "hsl_adjust"),
        ("retro tv", "crt_scanlines"),
        ("morphology", "minimax"),
        ("track matte blur", "compound_blur"),
        ("texture displacement", "displacement_map"),
        ("light flicker", "flicker"),
        ("relief shading", "emboss"),
        ("alpha bevel", "bevel_alpha"),
        ("cinematic black bars", "letterbox"),
        ("three tone color", "tritone"),
        ("gradient colorize", "gradient_map"),
        ("mesh bend", "bend_it"),
        ("slat wipe", "venetian_blinds"),
        ("optical bloom", "glow_pro"),
        ("ソーベル輪郭検出", "sobel_edges"),
        ("outline detect", "find_edges"),
        ("median denoise", "median_filter"),
        ("シームレススクロール", "offset"),
        ("レイヤーを曲げる", "bend_it"),
        ("ブラインドワイプ", "venetian_blinds"),
        ("グラデーション着色", "gradient_map"),
    ] {
        app.effect_search = query.to_owned();
        app.sync_effect_bindings().expect("sync effect search");
        let Some(Value::List(items)) = app.ui.binding("effect_catalog_items") else {
            panic!("missing effect search results for {query}");
        };
        assert!(
            items.iter().any(|item| matches!(
                item,
                Value::Record(record)
                    if record.get("id") == Some(&Value::String(expected_id.to_owned()))
            )),
            "query {query:?} did not find {expected_id}"
        );
    }
}
