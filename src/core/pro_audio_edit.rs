//! Pro editing automation: Silence detection & auto ripple-cut,
//! SRT/Whisper transcript parsing, and text-based timeline editing.

use crate::core::timeline::{Composition, Layer, LayerType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSpan {
    pub start_frame: u32,
    pub end_frame: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptSegment {
    pub index: usize,
    pub start_frame: u32,
    pub end_frame: u32,
    pub text: String,
    pub keep: bool,
}

/// Detects silent frame intervals in an interleaved audio buffer.
pub fn detect_silence_intervals(
    samples: &[f32],
    sample_rate: u32,
    channels: usize,
    threshold_db: f32,
    min_silence_secs: f32,
    fps: u32,
) -> Vec<FrameSpan> {
    if samples.is_empty() || sample_rate == 0 || channels == 0 || fps == 0 {
        return Vec::new();
    }
    let threshold_lin = 10.0f32.powf(threshold_db / 20.0);
    let samples_per_frame = (sample_rate as usize / fps as usize).max(1);
    let total_frames = (samples.len() / channels) / samples_per_frame;
    let min_silence_frames = ((min_silence_secs.max(0.05)) * fps as f32).round().max(1.0) as u32;

    let mut spans = Vec::new();
    let mut run_start: Option<u32> = None;

    for frame in 0..total_frames {
        let mut peak = 0.0f32;
        let base = frame * samples_per_frame * channels;
        let end = ((frame + 1) * samples_per_frame * channels).min(samples.len());
        for &s in &samples[base..end] {
            peak = peak.max(s.abs());
        }
        let is_silent = peak < threshold_lin;
        match (run_start, is_silent) {
            (None, true) => run_start = Some(frame as u32),
            (Some(start), false) => {
                let end_f = (frame as u32).saturating_sub(1);
                if end_f.saturating_sub(start).saturating_add(1) >= min_silence_frames {
                    spans.push(FrameSpan {
                        start_frame: start,
                        end_frame: end_f,
                    });
                }
                run_start = None;
            }
            _ => {}
        }
    }
    if let Some(start) = run_start {
        let end_f = (total_frames as u32).saturating_sub(1);
        if end_f.saturating_sub(start).saturating_add(1) >= min_silence_frames {
            spans.push(FrameSpan {
                start_frame: start,
                end_frame: end_f,
            });
        }
    }
    spans
}

/// Removes silent intervals from a target layer (splitting into kept clips) and ripples
/// subsequent clips backward so gaps are closed automatically.
/// Returns the number of kept segments created.
pub fn apply_silence_cut_to_layer(
    comp: &mut Composition,
    layer_id: &str,
    silent_spans: &[FrameSpan],
) -> usize {
    if silent_spans.is_empty() {
        return 0;
    }
    let Some(pos) = comp.layers.iter().position(|l| l.id == layer_id) else {
        return 0;
    };
    let original = comp.layers[pos].clone();
    let mut kept_spans: Vec<FrameSpan> = Vec::new();
    let mut cursor = original.in_frame;

    for silent in silent_spans {
        if silent.end_frame < original.in_frame || silent.start_frame > original.out_frame {
            continue;
        }
        if silent.start_frame > cursor {
            kept_spans.push(FrameSpan {
                start_frame: cursor,
                end_frame: silent.start_frame.saturating_sub(1).min(original.out_frame),
            });
        }
        cursor = silent.end_frame.saturating_add(1).max(cursor);
    }
    if cursor <= original.out_frame {
        kept_spans.push(FrameSpan {
            start_frame: cursor,
            end_frame: original.out_frame,
        });
    }
    if kept_spans.is_empty() {
        return 0;
    }

    let mut ripple_cursor = original.in_frame;
    let mut new_layers = Vec::with_capacity(kept_spans.len());
    for (idx, span) in kept_spans.iter().enumerate() {
        let len = span.end_frame.saturating_sub(span.start_frame);
        let mut seg = original.clone();
        seg.id = if idx == 0 {
            original.id.clone()
        } else {
            format!("{}_cut_{}", original.id, idx)
        };
        seg.name = if idx == 0 {
            original.name.clone()
        } else {
            format!("{} ({})", original.name, idx + 1)
        };
        seg.in_frame = ripple_cursor;
        seg.out_frame = ripple_cursor.saturating_add(len);
        ripple_cursor = seg.out_frame.saturating_add(1);
        new_layers.push(seg);
    }
    let count = new_layers.len();
    comp.layers.splice(pos..=pos, new_layers);
    count
}

fn parse_srt_timestamp_to_frame(ts: &str, fps: u32) -> Option<u32> {
    let clean = ts.trim().replace(',', ".");
    let mut parts = clean.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    let secs = h * 3600.0 + m * 60.0 + s;
    Some((secs * f64::from(fps.max(1))).round().max(0.0) as u32)
}

/// Parses `.srt` subtitle content into frame-aligned `TranscriptSegment` entries.
pub fn parse_srt_segments(srt_text: &str, fps: u32) -> Vec<TranscriptSegment> {
    let mut segments = Vec::new();
    let normalized = srt_text.replace("\r\n", "\n");
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 2 {
            continue;
        }
        let (ts_line, text_start) = if lines[0].contains("-->") {
            (lines[0], 1)
        } else if lines.len() >= 3 && lines[1].contains("-->") {
            (lines[1], 2)
        } else {
            continue;
        };
        let Some((start_str, end_str)) = ts_line.split_once("-->") else {
            continue;
        };
        let (Some(start_f), Some(end_f)) = (
            parse_srt_timestamp_to_frame(start_str, fps),
            parse_srt_timestamp_to_frame(end_str, fps),
        ) else {
            continue;
        };
        let text = lines[text_start..].join("\n");
        if text.is_empty() {
            continue;
        }
        segments.push(TranscriptSegment {
            index: segments.len(),
            start_frame: start_f,
            end_frame: end_f.max(start_f),
            text,
            keep: true,
        });
    }
    segments
}

/// Generates styled subtitle `LayerType::Text` layers in `comp` from kept transcript segments.
pub fn generate_subtitle_layers(
    comp: &mut Composition,
    segments: &[TranscriptSegment],
    font_size: u32,
) -> usize {
    let mut created = 0usize;
    let y_pos = (comp.height as f32) * 0.84;
    let x_pos = (comp.width as f32) * 0.5;
    for seg in segments.iter().filter(|s| s.keep) {
        let mut layer = Layer::new(
            format!("subtitle_{}", seg.index),
            format!("Sub: {}", seg.text.chars().take(18).collect::<String>()),
            LayerType::Text {
                text: seg.text.clone(),
                font_size: font_size.max(12),
                color: [1.0, 1.0, 1.0, 1.0],
                font_family: "sans-serif".to_owned(),
                tracking: 0.0,
                leading: 1.2,
                align: 1,
                stroke_color: [0.0, 0.0, 0.0, 0.85],
                stroke_width: 3.0,
                text_on_path: false,
                vertical: false,
            },
            comp.duration_frames.max(seg.end_frame.saturating_add(1)),
        );
        layer.in_frame = seg.start_frame;
        layer.out_frame = seg.end_frame;
        layer.transform.position = crate::core::property::Animatable::new_constant([x_pos, y_pos]);
        comp.layers.push(layer);
        created += 1;
    }
    created
}

/// Attempts to invoke local `whisper` CLI to produce an `.srt` file if installed.
pub fn run_whisper_cli_srt(
    audio_or_video_path: &std::path::Path,
    output_dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let status = std::process::Command::new("whisper")
        .arg(audio_or_video_path)
        .arg("--output_format")
        .arg("srt")
        .arg("--output_dir")
        .arg(output_dir)
        .status()
        .map_err(|e| format!("whisper CLI not available: {}", e))?;
    if !status.success() {
        return Err(format!("whisper exited with status {}", status));
    }
    let stem = audio_or_video_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "invalid input filename".to_owned())?;
    Ok(output_dir.join(format!("{}.srt", stem)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_detection_and_ripple_cut_split_layer() {
        let sr = 300;
        let fps = 30;
        // 30 frames: 0..10 speech, 10..20 silent, 20..30 speech
        let mut samples = vec![0.0f32; sr];
        for s in &mut samples[0..100] {
            *s = 0.4;
        }
        for s in &mut samples[200..300] {
            *s = 0.4;
        }
        let spans = detect_silence_intervals(&samples, sr as u32, 1, -30.0, 0.25, fps);
        assert_eq!(spans.len(), 1);
        assert_eq!(
            spans[0],
            FrameSpan {
                start_frame: 10,
                end_frame: 19
            }
        );

        let mut comp = Composition::new("c".into(), "C".into(), 1920, 1080, fps, 30);
        let mut l = Layer::new(
            "v1".into(),
            "Talk".into(),
            LayerType::Solid { color: [1.0; 4] },
            30,
        );
        l.in_frame = 0;
        l.out_frame = 29;
        comp.layers.push(l);

        let kept = apply_silence_cut_to_layer(&mut comp, "v1", &spans);
        assert_eq!(kept, 2);
        assert_eq!(comp.layers[0].in_frame, 0);
        assert_eq!(comp.layers[0].out_frame, 9);
        assert_eq!(comp.layers[1].in_frame, 10);
        assert_eq!(comp.layers[1].out_frame, 19);
    }

    #[test]
    fn srt_parsing_and_subtitle_generation_work() {
        let srt = "1\n00:00:01,000 --> 00:00:02,500\nこんにちは Kagari\n\n2\n00:00:03,000 --> 00:00:04,000\n商用編集テスト\n";
        let segs = parse_srt_segments(srt, 30);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].start_frame, 30);
        assert_eq!(segs[0].end_frame, 75);

        let mut comp = Composition::new("c".into(), "C".into(), 1920, 1080, 30, 180);
        let added = generate_subtitle_layers(&mut comp, &segs, 48);
        assert_eq!(added, 2);
        assert_eq!(comp.layers.len(), 2);
    }
}
