//! Lottie JSON importer (Bodymovin / Lottie 5.x -> Kagari [`Composition`]).
//!
//! Imports composition metadata (`w`, `h`, `fr`, `ip`, `op`, `nm`) and layers
//! (`ty: 1` Solid, `ty: 3` Null, `ty: 4` Shape, `ty: 5` Text) along with static
//! and keyframed `ks` transforms (`p`, `a`, `s`, `r`, `o`).

use crate::core::property::Animatable;
use crate::core::timeline::{Composition, Layer, LayerType};

fn json_f32_pair(v: &serde_json::Value, fallback: [f32; 2]) -> [f32; 2] {
    if let Some(arr) = v.as_array() {
        let x = arr
            .first()
            .and_then(|n| n.as_f64())
            .unwrap_or(f64::from(fallback[0])) as f32;
        let y = arr
            .get(1)
            .and_then(|n| n.as_f64())
            .unwrap_or(f64::from(fallback[1])) as f32;
        [x, y]
    } else {
        fallback
    }
}

fn parse_lottie_vec2(prop: Option<&serde_json::Value>, fallback: [f32; 2]) -> Animatable<[f32; 2]> {
    let Some(prop) = prop else {
        return Animatable::new_constant(fallback);
    };
    let animated = prop.get("a").and_then(|v| v.as_u64()).unwrap_or(0) == 1;
    let Some(k) = prop.get("k") else {
        return Animatable::new_constant(fallback);
    };
    if !animated {
        return Animatable::new_constant(json_f32_pair(k, fallback));
    }
    let mut track = Animatable::new_constant(fallback);
    if let Some(keyframes) = k.as_array() {
        for kf in keyframes {
            if let (Some(t), Some(s)) = (kf.get("t").and_then(|v| v.as_f64()), kf.get("s")) {
                let frame = t.round().max(0.0) as u32;
                track.set_keyframe(crate::core::keyframe::types::Keyframe::new(
                    frame,
                    json_f32_pair(s, fallback),
                    crate::core::keyframe::types::InterpolationType::Linear,
                ));
            }
        }
    }
    track
}

fn parse_lottie_scalar(prop: Option<&serde_json::Value>, fallback: f32) -> Animatable<f32> {
    let Some(prop) = prop else {
        return Animatable::new_constant(fallback);
    };
    let animated = prop.get("a").and_then(|v| v.as_u64()).unwrap_or(0) == 1;
    let Some(k) = prop.get("k") else {
        return Animatable::new_constant(fallback);
    };
    if !animated {
        let val = k
            .as_f64()
            .or_else(|| {
                k.as_array()
                    .and_then(|a| a.first())
                    .and_then(|n| n.as_f64())
            })
            .unwrap_or(f64::from(fallback)) as f32;
        return Animatable::new_constant(val);
    }
    let mut track = Animatable::new_constant(fallback);
    if let Some(keyframes) = k.as_array() {
        for kf in keyframes {
            if let (Some(t), Some(s)) = (kf.get("t").and_then(|v| v.as_f64()), kf.get("s")) {
                let frame = t.round().max(0.0) as u32;
                let val = s
                    .as_f64()
                    .or_else(|| {
                        s.as_array()
                            .and_then(|a| a.first())
                            .and_then(|n| n.as_f64())
                    })
                    .unwrap_or(f64::from(fallback)) as f32;
                track.set_keyframe(crate::core::keyframe::types::Keyframe::new(
                    frame,
                    val,
                    crate::core::keyframe::types::InterpolationType::Linear,
                ));
            }
        }
    }
    track
}

fn parse_hex_rgb(hex: &str) -> [f32; 4] {
    let s = hex.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(255) as f32 / 255.0;
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(255) as f32 / 255.0;
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(255) as f32 / 255.0;
        [r, g, b, 1.0]
    } else {
        [0.2, 0.25, 0.35, 1.0]
    }
}

/// Import a Lottie JSON document into a Kagari [`Composition`].
pub fn import_lottie_json(json_text: &str) -> Result<Composition, String> {
    let root: serde_json::Value =
        serde_json::from_str(json_text).map_err(|e| format!("invalid Lottie JSON: {e}"))?;
    let width = root
        .get("w")
        .and_then(|v| v.as_u64())
        .unwrap_or(1920)
        .max(1) as u32;
    let height = root
        .get("h")
        .and_then(|v| v.as_u64())
        .unwrap_or(1080)
        .max(1) as u32;
    let fps = root
        .get("fr")
        .and_then(|v| v.as_f64())
        .unwrap_or(30.0)
        .round()
        .max(1.0) as u32;
    let ip = root.get("ip").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let op = root.get("op").and_then(|v| v.as_f64()).unwrap_or(120.0);
    let duration_frames = (op - ip).round().max(1.0) as u32;
    let comp_name = root
        .get("nm")
        .and_then(|v| v.as_str())
        .unwrap_or("Lottie Import")
        .to_owned();

    let mut comp = Composition::new(
        "lottie_import".to_owned(),
        comp_name,
        width,
        height,
        fps,
        duration_frames,
    );

    if let Some(layers) = root.get("layers").and_then(|v| v.as_array()) {
        for (idx, l) in layers.iter().enumerate() {
            let name = l
                .get("nm")
                .and_then(|v| v.as_str())
                .unwrap_or("Lottie Layer")
                .to_owned();
            let ty = l.get("ty").and_then(|v| v.as_u64()).unwrap_or(3);
            let in_f = l
                .get("ip")
                .and_then(|v| v.as_f64())
                .unwrap_or(ip)
                .round()
                .max(0.0) as u32;
            let out_f = l
                .get("op")
                .and_then(|v| v.as_f64())
                .unwrap_or(op)
                .round()
                .max(f64::from(in_f + 1)) as u32;

            let layer_type = match ty {
                1 => {
                    let color = l
                        .get("sc")
                        .and_then(|v| v.as_str())
                        .map(parse_hex_rgb)
                        .unwrap_or([0.2, 0.2, 0.25, 1.0]);
                    LayerType::Solid { color }
                }
                4 => LayerType::Solid {
                    color: [0.3, 0.5, 0.9, 1.0],
                },
                5 => {
                    let doc = l
                        .get("t")
                        .and_then(|t| t.get("d"))
                        .and_then(|d| d.get("k"))
                        .and_then(|k| k.as_array())
                        .and_then(|a| a.first())
                        .and_then(|f| f.get("s"));
                    let text = doc
                        .and_then(|s| s.get("t"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(&name)
                        .to_owned();
                    let font_size = doc
                        .and_then(|s| s.get("s"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(48.0) as f32;
                    LayerType::Text {
                        text,
                        font_size: font_size.round().max(1.0) as u32,
                        color: [1.0, 1.0, 1.0, 1.0],
                        font_family: "Sans".to_owned(),
                        tracking: 0.0,
                        leading: 1.2,
                        align: 1,
                        stroke_color: [0.0, 0.0, 0.0, 1.0],
                        stroke_width: 0.0,
                        text_on_path: false,
                        vertical: false,
                    }
                }
                _ => LayerType::Null,
            };

            let mut layer = Layer::new(
                format!("lottie_{:03}", idx + 1),
                name,
                layer_type,
                duration_frames,
            );
            layer.in_frame = in_f;
            layer.out_frame = out_f;
            if let Some(ks) = l.get("ks") {
                layer.transform.position =
                    parse_lottie_vec2(ks.get("p"), [width as f32 * 0.5, height as f32 * 0.5]);
                layer.transform.anchor_point = parse_lottie_vec2(ks.get("a"), [0.0, 0.0]);
                layer.transform.scale = parse_lottie_vec2(ks.get("s"), [100.0, 100.0]);
                layer.transform.rotation = parse_lottie_scalar(ks.get("r"), 0.0);
                layer.transform.opacity = parse_lottie_scalar(ks.get("o"), 100.0);
            }
            comp.layers.push(layer);
        }
    }

    Ok(comp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lottie_import_parses_layers_and_keyframes() {
        let json = r##"{
            "v": "5.7.4",
            "fr": 60,
            "ip": 0,
            "op": 120,
            "w": 1280,
            "h": 720,
            "nm": "Logo Intro",
            "layers": [
                {
                    "ty": 1,
                    "nm": "BG",
                    "sc": "#102030",
                    "ip": 0,
                    "op": 120,
                    "ks": {
                        "p": {"a": 1, "k": [{"t": 0, "s": [100, 200]}, {"t": 60, "s": [640, 360]}]},
                        "o": {"a": 0, "k": 85}
                    }
                },
                {
                    "ty": 5,
                    "nm": "Title",
                    "ip": 10,
                    "op": 100,
                    "t": {"d": {"k": [{"s": {"t": "KAGARI", "s": 64}}]}},
                    "ks": {"p": {"a": 0, "k": [640, 360]}}
                }
            ]
        }"##;
        let comp = import_lottie_json(json).unwrap();
        assert_eq!(comp.name, "Logo Intro");
        assert_eq!(comp.fps, 60);
        assert_eq!(comp.layers.len(), 2);
        assert_eq!(
            comp.layers[0].transform.position.evaluate(60),
            [640.0, 360.0]
        );
        assert_eq!(comp.layers[0].transform.opacity.evaluate(0), 85.0);
        assert_eq!(comp.layers[1].in_frame, 10);
        assert_eq!(comp.layers[1].out_frame, 100);
    }
}
