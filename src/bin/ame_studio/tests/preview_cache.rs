use super::*;
use crate::ame_studio_viewport::*;

#[test]
fn project_edits_during_a_drag_advance_preview_revision_without_committing_history() {
    let mut app = AfterEffectsStudio::new().expect("Studio should initialize");
    app.history_interaction_snapshot = Some(app.project_model.clone());
    let preview_revision = app.preview_revision;
    let history_generation = app.history.generation();

    app.mark_project_changed();

    assert_eq!(
        app.preview_revision,
        preview_revision.wrapping_add(1),
        "interactive edits must invalidate the Studio's stale viewport result"
    );
    assert_eq!(app.history.generation(), history_generation);
    assert!(app.history_interaction_snapshot.is_some());
}

#[test]
fn committed_project_edits_advance_preview_and_history_generations_once() {
    let mut app = AfterEffectsStudio::new().expect("Studio should initialize");
    app.project_model.active_composition_mut().name = "Changed composition".into();
    let preview_revision = app.preview_revision;
    let history_generation = app.history.generation();

    app.mark_project_changed();

    assert_eq!(
        app.preview_revision,
        preview_revision.wrapping_add(1),
        "committing an edit must invalidate the Studio's stale viewport result"
    );
    assert_eq!(
        app.history.generation(),
        history_generation.wrapping_add(1),
        "one committed edit must create one history generation"
    );
    assert!(app.history.can_undo());
}

#[test]
fn loading_a_project_advances_project_and_preview_generations_once() {
    let mut app = AfterEffectsStudio::new().expect("Studio should initialize");
    let project_generation = app.project_generation;
    let preview_revision = app.preview_revision;
    let project = kagari_vfx::core::timeline::Project::empty_for_new_project();

    app.install_loaded_project(project, "cache-load", None)
        .expect("project should install");

    assert_eq!(
        app.project_generation,
        project_generation.wrapping_add(1),
        "loading a project must advance its identity generation once"
    );
    assert_eq!(
        app.preview_revision,
        preview_revision.wrapping_add(1),
        "loading a project must invalidate the Studio's stale viewport result"
    );
}

fn preview_key(revision: u64, frame: u32, width: u32, height: u32) -> ViewportPreviewKey {
    ViewportPreviewKey {
        revision,
        media_revision: frame as u64,
        frame,
        width,
        height,
    }
}

#[test]
fn paused_scrubbing_cancels_an_obsolete_frame() {
    assert!(viewport_preview_job_should_cancel(
        preview_key(4, 12, 640, 360),
        preview_key(4, 13, 640, 360),
        false,
    ));
}

#[test]
fn playback_does_not_cancel_every_frame_render() {
    assert!(!viewport_preview_job_should_cancel(
        preview_key(4, 12, 640, 360),
        preview_key(4, 13, 640, 360),
        true,
    ));
}

#[test]
fn project_edits_and_preview_resize_cancel_even_during_playback() {
    assert!(viewport_preview_job_should_cancel(
        preview_key(4, 12, 640, 360),
        preview_key(5, 12, 640, 360),
        true,
    ));
    assert!(viewport_preview_job_should_cancel(
        preview_key(4, 12, 640, 360),
        preview_key(4, 12, 480, 270),
        true,
    ));
}

#[test]
fn preview_cache_obeys_both_entry_and_byte_budgets() {
    assert!(viewport_preview_cache_needs_eviction(
        MAX_VIEWPORT_PREVIEW_CACHE_ENTRIES,
        0,
        4,
    ));
    assert!(viewport_preview_cache_needs_eviction(
        10,
        MAX_VIEWPORT_PREVIEW_CACHE_BYTES - 1,
        2,
    ));
    let square_preview_bytes = viewport_preview_cache_entry_bytes(960, 960);
    assert!(viewport_preview_cache_needs_eviction(
        40,
        square_preview_bytes * 39,
        square_preview_bytes,
    ));
    assert!(!viewport_preview_cache_needs_eviction(
        16,
        square_preview_bytes * 15,
        square_preview_bytes,
    ));
}

#[test]
fn preview_cache_evicts_old_revisions_before_distant_frames() {
    let keys = [
        (4, 640, 360, 3, 7),
        (5, 640, 360, 20, 8),
        (5, 640, 360, 2, 9),
    ];
    assert_eq!(
        viewport_preview_cache_eviction_key(&keys, 5, 10),
        Some(keys[0])
    );

    let current_revision = &keys[1..];
    assert_eq!(
        viewport_preview_cache_eviction_key(current_revision, 5, 10),
        Some(keys[1])
    );
}

#[test]
fn playback_lookahead_selects_next_uncached_frame_when_current_is_cached() {
    let mut app = AfterEffectsStudio::new().expect("studio app");
    app.background_render = true;
    app.is_playing = true;
    app.viewport_preview_inflight = false;
    app.current_frame = 5;
    assert_eq!(app.next_background_ram_preview_frame(), Some(6));

    // Even when a lookahead render is inflight, a cached current frame must not cancel it.
    let active = ViewportPreviewKey {
        revision: 1,
        media_revision: 0,
        frame: 6,
        width: 640,
        height: 360,
    };
    let current_same_rev = ViewportPreviewKey {
        frame: 5,
        ..active
    };
    assert!(!viewport_preview_job_should_cancel(active, current_same_rev, true));
}
