//! Zero-dependency timecode formatting, parsing, and adaptive timeline ruler step utilities.

/// Formats a frame index as `HH:MM:SS:FF` for the given frame rate.
pub fn format_timecode(frame: u32, fps: u32) -> String {
    let fps = fps.max(1);
    let total_seconds = frame / fps;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        total_seconds / 3600,
        (total_seconds / 60) % 60,
        total_seconds % 60,
        frame % fps
    )
}

/// Parses an `HH:MM:SS:FF` (or `MM:SS:FF`) timecode string into a frame index.
pub fn parse_timecode(tc: &str, fps: u32) -> Option<u32> {
    let fps = fps.max(1);
    let parts: Vec<u32> = tc
        .trim()
        .split(':')
        .map(|s| s.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?;
    match parts.as_slice() {
        [mm, ss, ff] if *ss < 60 && *ff < fps => Some((mm * 60 + ss) * fps + ff),
        [hh, mm, ss, ff] if *mm < 60 && *ss < 60 && *ff < fps => {
            Some(((hh * 3600) + (mm * 60) + ss) * fps + ff)
        }
        _ => None,
    }
}

/// Formats a frame duration in compact seconds (e.g., `"2"` or `"1.25"`).
pub fn format_duration_seconds(frames: u32, fps: u32) -> String {
    let seconds = f64::from(frames) / f64::from(fps.max(1));
    if seconds.fract().abs() < 0.000_1 {
        format!("{seconds:.0}")
    } else {
        format!("{seconds:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

/// Computes adaptive `(minor_step, major_step)` frame intervals for a timeline ruler.
pub fn adaptive_timeline_steps(width: f64, visible_frames: f64, fps: u32) -> (u32, u32) {
    let fps_u = fps.max(1);
    let px_per_frame = width / visible_frames.max(1.0);
    let tick_candidates = [
        (1u32, 5u32),
        (1, fps_u.max(2)),
        (5, fps_u.max(5)),
        ((fps_u / 2).max(1), fps_u.max(2)),
        (fps_u, (fps_u * 5).max(5)),
        (fps_u * 2, (fps_u * 10).max(10)),
        (fps_u * 5, (fps_u * 30).max(30)),
        (fps_u * 15, (fps_u * 60).max(60)),
    ];
    tick_candidates
        .iter()
        .copied()
        .find(|&(m, _)| f64::from(m) * px_per_frame >= 12.0)
        .unwrap_or((fps_u * 15, (fps_u * 60).max(60)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_format_and_parse_roundtrip() {
        for frame in [0, 1, 29, 30, 1800, 108_045] {
            let tc = format_timecode(frame, 30);
            assert_eq!(parse_timecode(&tc, 30), Some(frame));
        }
    }

    #[test]
    fn adaptive_steps_scale_with_zoom() {
        assert_eq!(adaptive_timeline_steps(1000.0, 40.0, 30), (1, 5));
        let (minor, major) = adaptive_timeline_steps(400.0, 3600.0, 30);
        assert!(minor >= 30 && major >= minor);
    }
}
