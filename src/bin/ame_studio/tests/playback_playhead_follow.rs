use super::*;
use std::time::{Duration, Instant};

fn setup_zoomed(app: &mut KagariStudio) {
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.project_model.active_composition_mut().duration_frames = 300;
    app.project_model.active_composition_mut().fps = 30;
    app.timeline_zoom = 4.0;
    app.timeline_start_frame = 0.0;
    app.playback_loop = false;
    app.playback_range = None;
    app.audio_preview = false;
}

#[test]
fn zoomed_playback_follows_playhead_past_visible_window() {
    let mut app = KagariStudio::new().expect("studio");
    setup_zoomed(&mut app);
    let (_, visible) = app.timeline_window(300);
    assert!((visible - 75.0).abs() < 1e-6);
    app.current_frame = 70;
    app.playback_anchor = Some((Instant::now() - Duration::from_millis(2500), 70));
    app.is_playing = true;

    app.advance_playback();
    assert!(app.current_frame > 130, "expected playhead past 130, got {}", app.current_frame);
    let (start, span) = app.timeline_window(300);
    assert!(start > 0.0, "timeline must auto-scroll during zoomed playback");
    assert!(
        f64::from(app.current_frame) >= start && f64::from(app.current_frame) <= start + span,
        "playhead {} must stay inside [{start}, {}]",
        app.current_frame,
        start + span
    );
}

#[test]
fn zoomed_playback_follows_loop_wrap_back_to_start() {
    let mut app = KagariStudio::new().expect("studio");
    setup_zoomed(&mut app);
    app.playback_loop = true;
    app.current_frame = 280;
    app.timeline_start_frame = 225.0;
    app.playback_anchor = Some((Instant::now() - Duration::from_millis(1000), 280));
    app.is_playing = true;

    app.advance_playback();
    assert!(app.current_frame < 30, "expected loop wrap, got {}", app.current_frame);
    assert_eq!(app.timeline_start_frame, 0.0);
}

#[test]
fn unzoomed_playback_does_not_move_timeline_start() {
    let mut app = KagariStudio::new().expect("studio");
    setup_zoomed(&mut app);
    app.timeline_zoom = 1.0;
    app.current_frame = 10;
    app.playback_anchor = Some((Instant::now() - Duration::from_millis(1000), 10));
    app.is_playing = true;

    app.advance_playback();
    assert_eq!(app.timeline_start_frame, 0.0);
}
