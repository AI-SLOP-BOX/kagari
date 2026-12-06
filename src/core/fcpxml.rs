//! Final Cut Pro XML (FCPXML v1.9 - v1.11) timeline exchange module.
//!
//! Supports bidirectional conversion between Kagari [`Composition`] timelines
//! and FCPXML (`<fcpxml>` -> `<resources>` + `<library><event><project><sequence><spine>`),
//! including rational time expressions (`1001/24000s`, `120/30s`, `4s`),
//! `<asset-clip>`, `<title>`, `<audio>`, `<gap>`, and connected `lane` tracks.

use std::collections::HashMap;

use crate::core::property::Animatable;
use crate::core::timeline::{Composition, Layer, LayerType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FcpXmlAsset {
    pub id: String,
    pub name: String,
    pub src: String,
    pub has_video: bool,
    pub has_audio: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FcpXmlClipKind {
    VideoAsset { asset_id: String },
    AudioAsset { asset_id: String },
    Title { text: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FcpXmlClip {
    pub name: String,
    pub offset_frames: u32,
    pub duration_frames: u32,
    pub start_frames: u32,
    pub lane: i32,
    pub kind: FcpXmlClipKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FcpXmlDocument {
    pub version: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_frames: u32,
    pub assets: Vec<FcpXmlAsset>,
    pub clips: Vec<FcpXmlClip>,
}

/// Parse an FCPXML rational time attribute (e.g. `"100/24s"`, `"2400/24000s"`, `"5s"`) into frames.
pub fn parse_fcpxml_time_to_frames(raw: &str, fps: u32) -> Result<u32, String> {
    let fps = fps.max(1);
    let s = raw.trim().trim_end_matches('s').trim();
    if s.is_empty() {
        return Ok(0);
    }
    if let Some((num_s, den_s)) = s.split_once('/') {
        let num: f64 = num_s
            .trim()
            .parse()
            .map_err(|_| format!("invalid FCPXML rational numerator in '{raw}'"))?;
        let den: f64 = den_s
            .trim()
            .parse()
            .map_err(|_| format!("invalid FCPXML rational denominator in '{raw}'"))?;
        if den <= 0.0 {
            return Err(format!("non-positive denominator in '{raw}'"));
        }
        Ok(((num / den) * f64::from(fps)).round().max(0.0) as u32)
    } else {
        let secs: f64 = s
            .parse()
            .map_err(|_| format!("invalid FCPXML time '{raw}'"))?;
        Ok((secs * f64::from(fps)).round().max(0.0) as u32)
    }
}

pub fn format_fcpxml_frames(frames: u32, fps: u32) -> String {
    let fps = fps.max(1);
    format!("{frames}/{fps}s")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

fn parse_attr(tag: &str, key: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pat = format!("{key}={quote}");
        if let Some(start) = tag.find(&pat) {
            let rest = &tag[start + pat.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(xml_unescape(&rest[..end]));
            }
        }
    }
    None
}

fn extract_tags(xml: &str) -> Vec<&str> {
    let mut tags = Vec::new();
    let mut i = 0usize;
    let bytes = xml.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(rel_end) = xml[i..].find('>') {
                tags.push(&xml[i..=i + rel_end]);
                i += rel_end + 1;
                continue;
            }
        }
        i += 1;
    }
    tags
}

/// Parse an FCPXML string into an [`FcpXmlDocument`].
pub fn parse_fcpxml(xml: &str) -> Result<FcpXmlDocument, String> {
    let tags = extract_tags(xml);
    if !tags.iter().any(|t| t.starts_with("<fcpxml")) {
        return Err("missing <fcpxml> root element".to_owned());
    }

    let mut version = "1.11".to_owned();
    let mut width = 1920u32;
    let mut height = 1080u32;
    let mut fps = 30u32;
    let mut seq_name = "FCPXML Sequence".to_owned();
    let mut seq_duration = 0u32;
    let mut assets = Vec::new();
    let mut clips = Vec::new();

    for tag in &tags {
        if tag.starts_with("<fcpxml") {
            if let Some(v) = parse_attr(tag, "version") {
                version = v;
            }
        } else if tag.starts_with("<format") {
            if let Some(w) = parse_attr(tag, "width").and_then(|v| v.parse::<u32>().ok()) {
                width = w.max(1);
            }
            if let Some(h) = parse_attr(tag, "height").and_then(|v| v.parse::<u32>().ok()) {
                height = h.max(1);
            }
            if let Some(fd) = parse_attr(tag, "frameDuration") {
                if let Some((n, d)) = fd.trim_end_matches('s').split_once('/') {
                    if let (Ok(nv), Ok(dv)) = (n.parse::<f64>(), d.parse::<f64>()) {
                        if nv > 0.0 && dv > 0.0 {
                            fps = (dv / nv).round().max(1.0) as u32;
                        }
                    }
                }
            }
        } else if tag.starts_with("<asset ") {
            let id = parse_attr(tag, "id").unwrap_or_else(|| format!("r{}", assets.len() + 1));
            let name = parse_attr(tag, "name").unwrap_or_else(|| id.clone());
            let src = parse_attr(tag, "src").unwrap_or_default();
            let has_video = parse_attr(tag, "hasVideo").as_deref() != Some("0");
            let has_audio = parse_attr(tag, "hasAudio").as_deref() == Some("1");
            assets.push(FcpXmlAsset {
                id,
                name,
                src,
                has_video,
                has_audio,
            });
        } else if tag.starts_with("<project") {
            if let Some(n) = parse_attr(tag, "name") {
                seq_name = n;
            }
        } else if tag.starts_with("<sequence") {
            if let Some(d) = parse_attr(tag, "duration") {
                seq_duration = parse_fcpxml_time_to_frames(&d, fps)?;
            }
        } else if tag.starts_with("<asset-clip")
            || tag.starts_with("<video")
            || tag.starts_with("<audio")
            || tag.starts_with("<title")
        {
            let name = parse_attr(tag, "name").unwrap_or_else(|| "Clip".to_owned());
            let offset_frames = parse_attr(tag, "offset")
                .map(|v| parse_fcpxml_time_to_frames(&v, fps))
                .transpose()?
                .unwrap_or(0);
            let duration_frames = parse_attr(tag, "duration")
                .map(|v| parse_fcpxml_time_to_frames(&v, fps))
                .transpose()?
                .unwrap_or(fps)
                .max(1);
            let start_frames = parse_attr(tag, "start")
                .map(|v| parse_fcpxml_time_to_frames(&v, fps))
                .transpose()?
                .unwrap_or(0);
            let lane = parse_attr(tag, "lane")
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            let asset_id = parse_attr(tag, "ref").unwrap_or_default();
            let kind = if tag.starts_with("<title") {
                FcpXmlClipKind::Title { text: name.clone() }
            } else if tag.starts_with("<audio") {
                FcpXmlClipKind::AudioAsset { asset_id }
            } else {
                FcpXmlClipKind::VideoAsset { asset_id }
            };
            clips.push(FcpXmlClip {
                name,
                offset_frames,
                duration_frames,
                start_frames,
                lane,
                kind,
            });
        }
    }

    let computed_dur = clips
        .iter()
        .map(|c| c.offset_frames + c.duration_frames)
        .max()
        .unwrap_or(fps * 10);
    let duration_frames = seq_duration.max(computed_dur).max(1);

    Ok(FcpXmlDocument {
        version,
        name: seq_name,
        width,
        height,
        fps,
        duration_frames,
        assets,
        clips,
    })
}

/// Export a Kagari [`Composition`] to FCPXML v1.11 XML.
pub fn export_composition_to_fcpxml(comp: &Composition) -> String {
    let fps = comp.fps.max(1);
    let mut resources = String::new();
    let mut spine = String::new();
    let mut asset_idx = 2usize;

    for (layer_idx, layer) in comp.layers.iter().enumerate() {
        let in_f = layer.in_frame;
        let out_f = layer.out_frame.max(in_f + 1);
        let dur_f = out_f - in_f;
        let offset_s = format_fcpxml_frames(in_f, fps);
        let dur_s = format_fcpxml_frames(dur_f, fps);
        let lane_attr = if layer_idx == 0 {
            String::new()
        } else {
            format!(" lane=\"{}\"", layer_idx)
        };
        let esc_name = xml_escape(&layer.name);

        match &layer.layer_type {
            LayerType::Text { text, .. } => {
                spine.push_str(&format!(
                    "            <title name=\"{}\" offset=\"{offset_s}\" duration=\"{dur_s}\" start=\"0/{fps}s\"{lane_attr}/>\n",
                    xml_escape(text),
                ));
            }
            LayerType::Audio { path, .. } => {
                let rid = format!("r{asset_idx}");
                asset_idx += 1;
                resources.push_str(&format!(
                    "    <asset id=\"{rid}\" name=\"{esc_name}\" src=\"{}\" start=\"0/{fps}s\" duration=\"{dur_s}\" hasVideo=\"0\" hasAudio=\"1\"/>\n",
                    xml_escape(path),
                ));
                spine.push_str(&format!(
                    "            <audio ref=\"{rid}\" name=\"{esc_name}\" offset=\"{offset_s}\" duration=\"{dur_s}\" start=\"0/{fps}s\"{lane_attr}/>\n",
                ));
            }
            LayerType::Video { source: path, .. } | LayerType::Image { path, .. } => {
                let rid = format!("r{asset_idx}");
                asset_idx += 1;
                resources.push_str(&format!(
                    "    <asset id=\"{rid}\" name=\"{esc_name}\" src=\"{}\" start=\"0/{fps}s\" duration=\"{dur_s}\" hasVideo=\"1\" hasAudio=\"0\"/>\n",
                    xml_escape(path),
                ));
                spine.push_str(&format!(
                    "            <asset-clip ref=\"{rid}\" name=\"{esc_name}\" offset=\"{offset_s}\" duration=\"{dur_s}\" start=\"0/{fps}s\"{lane_attr}/>\n",
                ));
            }
            _ => {
                let rid = format!("r{asset_idx}");
                asset_idx += 1;
                resources.push_str(&format!(
                    "    <asset id=\"{rid}\" name=\"{esc_name}\" src=\"\" start=\"0/{fps}s\" duration=\"{dur_s}\" hasVideo=\"1\" hasAudio=\"0\"/>\n",
                ));
                spine.push_str(&format!(
                    "            <asset-clip ref=\"{rid}\" name=\"{esc_name}\" offset=\"{offset_s}\" duration=\"{dur_s}\" start=\"0/{fps}s\"{lane_attr}/>\n",
                ));
            }
        }
    }

    let comp_dur = format_fcpxml_frames(comp.duration_frames.max(1), fps);
    let comp_name = xml_escape(&comp.name);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE fcpxml>\n\
<fcpxml version=\"1.11\">\n\
  <resources>\n\
    <format id=\"r1\" name=\"FFVideoFormat{h}p{fps}\" frameDuration=\"1/{fps}s\" width=\"{w}\" height=\"{h}\"/>\n\
{resources}\
  </resources>\n\
  <library>\n\
    <event name=\"Kagari Export\">\n\
      <project name=\"{comp_name}\">\n\
        <sequence format=\"r1\" duration=\"{comp_dur}\">\n\
          <spine>\n\
{spine}\
          </spine>\n\
        </sequence>\n\
      </project>\n\
    </event>\n\
  </library>\n\
</fcpxml>\n",
        w = comp.width,
        h = comp.height,
    )
}

/// Convert a parsed FCPXML string into a Kagari [`Composition`].
pub fn import_fcpxml_to_composition(xml: &str) -> Result<Composition, String> {
    let doc = parse_fcpxml(xml)?;
    let asset_map: HashMap<&str, &FcpXmlAsset> =
        doc.assets.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut comp = Composition::new(
        "fcpxml_import".to_owned(),
        doc.name.clone(),
        doc.width,
        doc.height,
        doc.fps,
        doc.duration_frames,
    );

    for (idx, clip) in doc.clips.iter().enumerate() {
        let id = format!("fcpxml_layer_{:03}", idx + 1);
        let layer_type = match &clip.kind {
            FcpXmlClipKind::Title { text } => LayerType::Text {
                text: text.clone(),
                font_size: 48,
                color: [1.0, 1.0, 1.0, 1.0],
                font_family: "Sans".to_owned(),
                tracking: 0.0,
                leading: 1.2,
                align: 1,
                stroke_color: [0.0, 0.0, 0.0, 1.0],
                stroke_width: 0.0,
                text_on_path: false,
                vertical: false,
            },
            FcpXmlClipKind::AudioAsset { asset_id } => {
                let path = asset_map
                    .get(asset_id.as_str())
                    .map(|a| a.src.clone())
                    .unwrap_or_default();
                LayerType::Audio {
                    path,
                    volume: Animatable::new_constant(0.0),
                }
            }
            FcpXmlClipKind::VideoAsset { asset_id } => {
                let path = asset_map
                    .get(asset_id.as_str())
                    .map(|a| a.src.clone())
                    .unwrap_or_default();
                if path.is_empty() {
                    LayerType::Solid {
                        color: [0.16, 0.22, 0.30, 1.0],
                    }
                } else {
                    LayerType::Video {
                        source: path,
                        frames_dir: String::new(),
                        frame_count: 0,
                        audio_wav: None,
                        audio_volume: Animatable::new_constant(0.0),
                        speed: 1.0,
                    }
                }
            }
        };
        let mut layer = Layer::new(id, clip.name.clone(), layer_type, doc.duration_frames);
        layer.in_frame = clip.offset_frames;
        layer.out_frame = (clip.offset_frames + clip.duration_frames).max(clip.offset_frames + 1);
        comp.layers.push(layer);
    }

    Ok(comp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fcpxml_roundtrip_preserves_multitrack_clips() {
        let mut comp = Composition::new(
            "c_fcp".into(),
            "Commercial Cut".into(),
            1920,
            1080,
            24,
            240,
        );
        let mut l1 = Layer::new(
            "l1".into(),
            "Hero_Shot".into(),
            LayerType::Video {
                source: "/media/hero.mov".into(),
                frames_dir: String::new(),
                frame_count: 240,
                audio_wav: None,
                audio_volume: Animatable::new_constant(0.0),
                speed: 1.0,
            },
            240,
        );
        l1.in_frame = 24;
        l1.out_frame = 120;
        let mut l2 = Layer::new(
            "l2".into(),
            "VO_Track".into(),
            LayerType::Audio {
                path: "/media/vo.wav".into(),
                volume: Animatable::new_constant(0.0),
            },
            240,
        );
        l2.in_frame = 48;
        l2.out_frame = 168;
        comp.layers.push(l1);
        comp.layers.push(l2);

        let xml = export_composition_to_fcpxml(&comp);
        assert!(xml.contains("<fcpxml version=\"1.11\">"));
        assert!(xml.contains("lane=\"1\""));

        let imported = import_fcpxml_to_composition(&xml).unwrap();
        assert_eq!(imported.name, "Commercial Cut");
        assert_eq!(imported.fps, 24);
        assert_eq!(imported.layers.len(), 2);
        assert_eq!(imported.layers[0].in_frame, 24);
        assert_eq!(imported.layers[0].out_frame, 120);
        assert_eq!(imported.layers[1].in_frame, 48);
        assert_eq!(imported.layers[1].out_frame, 168);
    }
}
