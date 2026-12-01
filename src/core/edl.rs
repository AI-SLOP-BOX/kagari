//! CMX 3600 EDL (Edit Decision List) parser, exporter, and Kagari timeline converter.
//!
//! Supports standard SMPTE timecodes (`HH:MM:SS:FF`), `TITLE:`, `FCM: NON-DROP FRAME` /
//! `DROP FRAME`, track codes (`V`, `A`, `AA`, `B`), edit transitions (`C`, `D`, `Wxxx`),
//! source/record In/Out ranges, and `* FROM CLIP NAME:` comments.

use crate::core::property::Animatable;
use crate::core::timeline::{Composition, Layer, LayerType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdlTransition {
    Cut,
    Dissolve { frames: u32 },
    Wipe { code: String, frames: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlEvent {
    pub event_number: u32,
    pub reel: String,
    pub track: String,
    pub transition: EdlTransition,
    pub src_in_frames: u32,
    pub src_out_frames: u32,
    pub rec_in_frames: u32,
    pub rec_out_frames: u32,
    pub clip_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlDocument {
    pub title: String,
    pub drop_frame: bool,
    pub fps: u32,
    pub events: Vec<EdlEvent>,
}

/// Format a frame index as SMPTE timecode `HH:MM:SS:FF` (or `;` for drop-frame).
pub fn format_timecode(frame: u32, fps: u32, drop_frame: bool) -> String {
    let fps = fps.max(1);
    let ff = frame % fps;
    let total_secs = frame / fps;
    let ss = total_secs % 60;
    let total_mins = total_secs / 60;
    let mm = total_mins % 60;
    let hh = total_mins / 60;
    let sep = if drop_frame { ';' } else { ':' };
    format!("{hh:02}:{mm:02}:{ss:02}{sep}{ff:02}")
}

/// Parse SMPTE timecode `HH:MM:SS:FF` or `HH:MM:SS;FF` into frames at `fps`.
pub fn parse_timecode(tc: &str, fps: u32) -> Result<u32, String> {
    let fps = fps.max(1);
    let normalized = tc.trim().replace(';', ":");
    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.len() != 4 {
        return Err(format!("invalid SMPTE timecode '{tc}'"));
    }
    let hh: u32 = parts[0]
        .parse()
        .map_err(|_| format!("invalid hours in timecode '{tc}'"))?;
    let mm: u32 = parts[1]
        .parse()
        .map_err(|_| format!("invalid minutes in timecode '{tc}'"))?;
    let ss: u32 = parts[2]
        .parse()
        .map_err(|_| format!("invalid seconds in timecode '{tc}'"))?;
    let ff: u32 = parts[3]
        .parse()
        .map_err(|_| format!("invalid frames in timecode '{tc}'"))?;
    if mm >= 60 || ss >= 60 || ff >= fps {
        return Err(format!("timecode '{tc}' out of range for {fps} fps"));
    }
    Ok((((hh * 60 + mm) * 60) + ss) * fps + ff)
}

fn is_timecode_token(tok: &str) -> bool {
    let norm = tok.replace(';', ":");
    let parts: Vec<&str> = norm.split(':').collect();
    parts.len() == 4 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_digit()))
}

/// Parse a CMX 3600 EDL string into an [`EdlDocument`].
pub fn parse_edl(text: &str, fps: u32) -> Result<EdlDocument, String> {
    let fps = fps.max(1);
    let mut title = "UNTITLED".to_owned();
    let mut drop_frame = false;
    let mut events: Vec<EdlEvent> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("TITLE:") {
            title = rest.trim().to_owned();
            continue;
        }
        if let Some(rest) = line.strip_prefix("FCM:") {
            drop_frame = rest.to_ascii_uppercase().contains("DROP FRAME")
                && !rest.to_ascii_uppercase().contains("NON-DROP");
            continue;
        }
        if let Some(comment) = line.strip_prefix('*') {
            let c = comment.trim();
            if let Some(clip) = c
                .strip_prefix("FROM CLIP NAME:")
                .or_else(|| c.strip_prefix("FROM CLIP:"))
            {
                if let Some(last) = events.last_mut() {
                    last.clip_name = Some(clip.trim().to_owned());
                }
            }
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 8 {
            continue;
        }
        let Ok(event_number) = tokens[0].parse::<u32>() else {
            continue;
        };
        let Some(tc_start) = tokens.iter().position(|t| is_timecode_token(t)) else {
            continue;
        };
        if tc_start < 4 || tc_start + 3 >= tokens.len() {
            return Err(format!("malformed CMX 3600 event line: '{line}'"));
        }
        let reel = tokens[1].to_owned();
        let track = tokens[2].to_owned();
        let trans_tok = tokens[3];
        let transition = if trans_tok == "C" {
            EdlTransition::Cut
        } else if trans_tok == "D" {
            let frames = tokens
                .get(4)
                .filter(|_| tc_start >= 5)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1);
            EdlTransition::Dissolve { frames }
        } else if trans_tok.starts_with('W') {
            let frames = tokens
                .get(4)
                .filter(|_| tc_start >= 5)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1);
            EdlTransition::Wipe {
                code: trans_tok.to_owned(),
                frames,
            }
        } else {
            EdlTransition::Cut
        };

        let src_in_frames = parse_timecode(tokens[tc_start], fps)?;
        let src_out_frames = parse_timecode(tokens[tc_start + 1], fps)?;
        let rec_in_frames = parse_timecode(tokens[tc_start + 2], fps)?;
        let rec_out_frames = parse_timecode(tokens[tc_start + 3], fps)?;

        events.push(EdlEvent {
            event_number,
            reel,
            track,
            transition,
            src_in_frames,
            src_out_frames,
            rec_in_frames,
            rec_out_frames,
            clip_name: None,
        });
    }

    Ok(EdlDocument {
        title,
        drop_frame,
        fps,
        events,
    })
}

/// Export a Kagari [`Composition`] to CMX 3600 EDL format.
pub fn export_composition_to_edl(comp: &Composition) -> String {
    let fps = comp.fps.max(1);
    let mut out = String::new();
    out.push_str(&format!("TITLE: {}\n", comp.name));
    out.push_str("FCM: NON-DROP FRAME\n\n");

    let mut idx = 1u32;
    for layer in &comp.layers {
        let track = match &layer.layer_type {
            LayerType::Audio { .. } => "A",
            _ => "V",
        };
        let rec_in = layer.in_frame;
        let rec_out = layer.out_frame.max(layer.in_frame + 1);
        let dur = rec_out.saturating_sub(rec_in);
        let src_in = 0u32;
        let src_out = dur;
        let reel = layer
            .name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(8)
            .collect::<String>();
        let reel = if reel.is_empty() {
            format!("REEL{idx:04}")
        } else {
            reel
        };
        out.push_str(&format!(
            "{idx:03}  {reel:<8} {track:<5} C        {} {} {} {}\n",
            format_timecode(src_in, fps, false),
            format_timecode(src_out, fps, false),
            format_timecode(rec_in, fps, false),
            format_timecode(rec_out, fps, false),
        ));
        out.push_str(&format!("* FROM CLIP NAME: {}\n", layer.name));
        idx += 1;
    }
    out
}

/// Import a CMX 3600 EDL document into a Kagari [`Composition`].
pub fn import_edl_to_composition(
    edl_text: &str,
    fps: u32,
    width: u32,
    height: u32,
) -> Result<Composition, String> {
    let doc = parse_edl(edl_text, fps)?;
    let max_frame = doc
        .events
        .iter()
        .map(|e| e.rec_out_frames)
        .max()
        .unwrap_or(fps * 10)
        .max(1);
    let mut comp = Composition::new(
        "edl_import".to_owned(),
        doc.title.clone(),
        width.max(1),
        height.max(1),
        doc.fps,
        max_frame,
    );

    for ev in &doc.events {
        let name = ev
            .clip_name
            .clone()
            .unwrap_or_else(|| format!("{}_{:03}", ev.reel, ev.event_number));
        let layer_id = format!("edl_layer_{:03}", ev.event_number);
        let is_audio = ev.track.starts_with('A');
        let layer_type = if is_audio {
            LayerType::Audio {
                path: ev.reel.clone(),
                volume: Animatable::new_constant(0.0),
            }
        } else {
            LayerType::Solid {
                color: [0.15, 0.2, 0.28, 1.0],
            }
        };
        let mut layer = Layer::new(layer_id, name, layer_type, max_frame);
        layer.in_frame = ev.rec_in_frames;
        layer.out_frame = ev.rec_out_frames.max(ev.rec_in_frames + 1);
        comp.layers.push(layer);
    }

    Ok(comp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edl_roundtrip_preserves_events_and_timecodes() {
        let mut comp = Composition::new(
            "c1".into(),
            "Trailer Cut".into(),
            1920,
            1080,
            24,
            240,
        );
        let mut l1 = Layer::new(
            "l1".into(),
            "Shot_010".into(),
            LayerType::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            },
            240,
        );
        l1.in_frame = 24;
        l1.out_frame = 96;
        let mut l2 = Layer::new(
            "l2".into(),
            "BGM_Main".into(),
            LayerType::Audio {
                path: "bgm.wav".into(),
                volume: Animatable::new_constant(0.0),
            },
            240,
        );
        l2.in_frame = 0;
        l2.out_frame = 192;
        comp.layers.push(l1);
        comp.layers.push(l2);

        let edl = export_composition_to_edl(&comp);
        assert!(edl.contains("TITLE: Trailer Cut"));
        assert!(edl.contains("* FROM CLIP NAME: Shot_010"));

        let imported = import_edl_to_composition(&edl, 24, 1920, 1080).unwrap();
        assert_eq!(imported.name, "Trailer Cut");
        assert_eq!(imported.layers.len(), 2);
        assert_eq!(imported.layers[0].name, "Shot_010");
        assert_eq!(imported.layers[0].in_frame, 24);
        assert_eq!(imported.layers[0].out_frame, 96);
        assert_eq!(imported.layers[1].in_frame, 0);
        assert_eq!(imported.layers[1].out_frame, 192);
    }

    #[test]
    fn edl_parses_dissolve_and_drop_frame() {
        let sample = "\
TITLE: Broadcast Spot
FCM: DROP FRAME
001  AX001    V     C        01:00:00;00 01:00:05;00 00:00:00;00 00:00:05;00
* FROM CLIP NAME: Intro.mov
002  AX002    V     D    012 01:00:10;00 01:00:15;00 00:00:05;00 00:00:10;00
* FROM CLIP NAME: Main.mov
";
        let doc = parse_edl(sample, 30).unwrap();
        assert!(doc.drop_frame);
        assert_eq!(doc.events.len(), 2);
        assert_eq!(doc.events[1].transition, EdlTransition::Dissolve { frames: 12 });
        assert_eq!(doc.events[1].rec_in_frames, 150);
        assert_eq!(doc.events[1].rec_out_frames, 300);
    }
}
