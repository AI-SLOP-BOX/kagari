use super::*;
use crate::ame_studio_viewport::*;

#[test]
fn project_edits_during_a_drag_advance_preview_revision_without_committing_history() {
    let mut app = KagariStudio::new().expect("Studio should initialize");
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
    let mut app = KagariStudio::new().expect("Studio should initialize");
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
    let mut app = KagariStudio::new().expect("Studio should initialize");
    let project_generation = app.project_generation;
    let preview_revision = app.preview_revision;
    let project = kagari_vfx::core::timeline::Project::empty_for_new_project();

    app.video_export_codec_idx = 2;
    app.video_overwrite_pending = true;
    app.still_overwrite_pending = true;
    app.install_loaded_project(project, "cache-load", None)
        .expect("project should install");
    assert_eq!(app.video_output_path, "~/Movies/cache-load.mov");
    assert_eq!(app.output_path, "~/Movies/cache-load.png");
    assert!(!app.video_overwrite_pending && !app.still_overwrite_pending);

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
    let mut cache = crate::ame_studio_preview_store::PreviewStore::default();
    let image = vello::peniko::ImageData {
        data: vello::peniko::Blob::new(std::sync::Arc::new(vec![0u8; 4])),
        format: vello::peniko::ImageFormat::Rgba8,
        alpha_type: vello::peniko::ImageAlphaType::Alpha,
        width: 1,
        height: 1,
    };
    for key in [
        (4, 1, 1, 3, 7),
        (5, 1, 1, 20, 8),
        (5, 1, 1, 2, 9),
        (5, 1, 1, 2, 10),
    ] {
        cache.insert(key, image.clone());
    }
    assert_eq!(cache.bytes(), 8);
    assert_eq!(cache.frames(5).collect::<Vec<_>>(), vec![2, 20]);
    assert!(!cache.contains_key(&(5, 1, 1, 2, 9)));
    assert!(cache.evict_farthest(10));
    assert!(cache.contains_key(&(5, 1, 1, 2, 10)));
    assert_eq!(cache.bytes(), 4);
    cache.clear();
    assert_eq!(cache.bytes(), 0);
}

#[test]
fn playback_lookahead_selects_next_uncached_frame_when_current_is_cached() {
    let mut app = KagariStudio::new().expect("studio app");
    app.background_render = true;
    app.is_playing = true;
    app.viewport_preview_inflight = false;
    app.current_frame = 5;
    assert_eq!(app.next_background_ram_preview_frame(1, 1), Some(6));

    // Even when a lookahead render is inflight, a cached current frame must not cancel it.
    let active = ViewportPreviewKey {
        revision: 1,
        media_revision: 0,
        frame: 6,
        width: 640,
        height: 360,
    };
    let current_same_rev = ViewportPreviewKey { frame: 5, ..active };
    assert!(!viewport_preview_job_should_cancel(
        active,
        current_same_rev,
        true
    ));
}

#[test]
fn progressive_preview_survives_redraw_and_cancelled_results_do_not_poison_next_frame() {
    use std::sync::{atomic::Ordering, mpsc};

    let mut app = KagariStudio::new().unwrap();
    app.background_render = false;
    app.preview_resolution = "full".into();
    app.playback_quality = "full".into();
    let comp = app.project_model.active_composition_mut();
    comp.width = 1920;
    comp.comp_proxy.active_in_preview = false;
    comp.height = 1080;
    comp.duration_frames = 60;
    let (requests, jobs) = mpsc::sync_channel(4);
    let (results, receiver) = mpsc::channel();
    app.viewport_preview_request_tx = requests;
    app.viewport_preview_result_rx = receiver;
    let draw = |app: &mut KagariStudio| {
        app.draw_viewport(&mut vello::Scene::new(), 0., 0., 800., 450.);
    };
    app.current_frame = 1;
    draw(&mut app);
    let first = jobs.try_recv().unwrap();
    assert_eq!(first.key.width, 480);
    draw(&mut app);
    assert!(!first.cancel.load(Ordering::Relaxed));
    app.current_frame = 2;
    draw(&mut app);
    assert!(first.cancel.load(Ordering::Relaxed));
    // No completion from frame 1 is required to dispatch frame 2.
    let next = jobs.try_recv().unwrap();
    assert_eq!(next.key.frame, 2);
    assert_eq!(next.key.width, 480);
    app.current_frame = 1;
    draw(&mut app);
    let latest = jobs.try_recv().unwrap();
    assert_eq!(latest.key, first.key);
    assert!(next.cancel.load(Ordering::Relaxed));
    for old in [first, next] {
        // One render finished before cancellation but its message arrived late.
        let pixels = (old.key == latest.key)
            .then(|| std::sync::Arc::new(vec![255; (old.key.width * old.key.height * 4) as usize]));
        results
            .send(ViewportPreviewResult {
                final_quality: false,
                cancel: old.cancel,
                key: old.key,
                pixels,
            })
            .unwrap();
    }
    draw(&mut app);
    assert!(app.viewport_preview_inflight);
    assert!(std::sync::Arc::ptr_eq(
        app.viewport_preview_cancel.as_ref().unwrap(),
        &latest.cancel
    ));
    assert!(jobs.try_recv().is_err());
    assert!(app.preview_cache.is_empty());
    assert!(app.viewport_preview_failed.is_none());
}

#[test]
fn saturated_scrub_queue_dispatches_latest_frame_when_a_slot_opens() {
    use std::sync::{atomic::Ordering, mpsc};
    let mut app = KagariStudio::new().unwrap();
    app.background_render = false;
    app.project_model.active_composition_mut().duration_frames = 60;
    let (requests, jobs) = mpsc::sync_channel(1);
    let (results, receiver) = mpsc::channel();
    app.viewport_preview_request_tx = requests;
    app.viewport_preview_result_rx = receiver;
    let draw = |app: &mut KagariStudio, frame| {
        app.current_frame = frame;
        app.draw_viewport(&mut vello::Scene::new(), 0., 0., 800., 450.);
    };
    draw(&mut app, 1);
    draw(&mut app, 2);
    draw(&mut app, 3);
    assert!(app.viewport_preview_inflight);
    assert!(app.viewport_preview_active_key.is_none());
    let obsolete = jobs.try_recv().unwrap();
    assert!(obsolete.cancel.load(Ordering::Relaxed));
    results
        .send(ViewportPreviewResult {
            final_quality: false,
            key: obsolete.key,
            cancel: obsolete.cancel,
            pixels: None,
        })
        .unwrap();
    draw(&mut app, 4);
    let latest = jobs.try_recv().unwrap();
    assert_eq!(latest.key.frame, 4);
    assert_eq!(app.viewport_preview_active_key, Some(latest.key));
    assert!(app.viewport_preview_failed.is_none());
}

#[test]
fn playing_video_accepts_a_completed_frame_after_the_playhead_advances() {
    use kagari_vfx::core::timeline::{Layer, LayerType};
    use std::sync::{atomic::Ordering, mpsc, Arc};

    let mut app = KagariStudio::new().unwrap();
    app.is_playing = true;
    app.background_render = false;
    let comp = app.project_model.active_composition_mut();
    comp.width = 64;
    comp.height = 36;
    comp.duration_frames = 12;
    comp.comp_proxy.active_in_preview = false;
    comp.layers.push(Layer::new(
        "sequence".into(),
        "Video".into(),
        LayerType::Video {
            source: "movie.mp4".into(),
            frames_dir: "mock-sequence".into(),
            frame_count: 12,
            audio_wav: None,
            audio_volume: kagari_vfx::core::property::Animatable::new_constant(0.0),
            speed: 1.0,
        },
        12,
    ));
    let (requests, jobs) = mpsc::sync_channel(4);
    let (results, receiver) = mpsc::channel();
    app.viewport_preview_request_tx = requests;
    app.viewport_preview_result_rx = receiver;
    let draw = |app: &mut KagariStudio| {
        app.draw_viewport(&mut vello::Scene::new(), 0., 0., 800., 450.);
    };
    app.current_frame = 1;
    draw(&mut app);
    let job = jobs.try_recv().unwrap();
    app.current_frame = 2;
    draw(&mut app);
    assert!(!job.cancel.load(Ordering::Relaxed));
    results
        .send(ViewportPreviewResult {
            final_quality: false,
            cancel: job.cancel.clone(),
            key: job.key,
            pixels: Some(Arc::new(vec![255; 64 * 36 * 4])),
        })
        .unwrap();
    draw(&mut app);
    let next = jobs.try_recv().unwrap();
    assert_ne!(job.key.media_revision, next.key.media_revision);
    assert_eq!(next.key.frame, 2);
    assert!(app
        .preview_cache
        .contains_key(&(job.key.revision, 64, 36, 1, job.key.media_revision)));
}

#[test]
fn background_preview_continues_beyond_180_frames_and_wraps_safely() {
    let mut app = KagariStudio::new().unwrap();
    app.background_render = true;
    app.project_model.active_composition_mut().duration_frames = u32::MAX;
    app.current_frame = 0;
    app.playback_range = Some((0, 183));
    let pixel = vello::peniko::ImageData {
        data: vello::peniko::Blob::from(vec![255u8; 4]),
        format: vello::peniko::ImageFormat::Rgba8,
        alpha_type: vello::peniko::ImageAlphaType::Alpha,
        width: 1,
        height: 1,
    };
    for frame in 0..=180 {
        app.preview_cache
            .insert((app.preview_revision, 1, 1, frame, 0), pixel.clone());
    }
    assert_eq!(app.next_background_ram_preview_frame(2, 2), Some(1));
    assert_eq!(app.next_background_ram_preview_frame(1, 1), Some(181));
    app.viewport_preview_failed = Some(preview_key(app.preview_revision, 181, 1, 1));
    assert_eq!(app.next_background_ram_preview_frame(1, 1), Some(182));
    app.current_frame = u32::MAX - 1;
    app.playback_range = Some((u32::MAX - 3, u32::MAX - 1));
    assert_eq!(
        app.next_background_ram_preview_frame(1, 1),
        Some(u32::MAX - 3)
    );
}

/// Exercise 100 visible solids in a grid, separately timing Studio binding
/// updates and the CPU renderer. No GPU readback or file IO in the samples.
#[test]
#[ignore = "large composition timing probe, run explicitly on the Linux builder"]
fn large_composition_probe() {
    use kagari_vfx::core::software_renderer::render_frame_to_pixels_preview;
    use kagari_vfx::core::timeline::{Animatable, Layer, LayerType};
    use std::time::Instant;
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    for (width, height) in [(3840, 2160), (7680, 4320)] {
        let comp = app.project_model.active_composition_mut();
        comp.width = width;
        comp.height = height;
        comp.duration_frames = 300;
        comp.layers.clear();
        for i in 0..100 {
            let mut layer = Layer::new(
                format!("grid-{i}"),
                format!("Tile {i}"),
                LayerType::Solid {
                    color: [1.0, i as f32 / 100.0, 0.1, 1.0],
                },
                300,
            );
            layer.transform.position = Animatable::new_constant([
                (i % 10) as f32 * width as f32 / 10.0 + width as f32 / 20.0,
                (i / 10) as f32 * height as f32 / 10.0 + height as f32 / 20.0,
            ]);
            layer.transform.anchor_point =
                Animatable::new_constant([width as f32 / 2.0, height as f32 / 2.0]);
            layer.transform.scale = Animatable::new_constant([9.0, 9.0]);
            comp.layers.push(layer);
        }
        app.sync_bindings().unwrap();
        let mut times = Vec::new();
        for frame in 0..60 {
            app.current_frame = frame;
            let start = Instant::now();
            app.sync_bindings().unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "grid {width} bindings p50={:.2}ms p95={:.2}ms",
            times[29], times[56]
        );
        let comp = app.project_model.active_composition();
        for (w, h, count) in [(960, 540, 7), (width, height, 1)] {
            let mut times = Vec::new();
            for frame in 0..count {
                let start = Instant::now();
                let pixels = render_frame_to_pixels_preview(comp, frame, w, h, 0.0, 0);
                times.push(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(pixels.len(), (w * h * 4) as usize);
                for i in 0..100 {
                    let x = (i % 10 * 2 + 1) * w / 20;
                    let y = (i / 10 * 2 + 1) * h / 20;
                    assert!(pixels[((y * w + x) * 4) as usize] > 180, "tile {i}");
                }
            }
            times.sort_by(f64::total_cmp);
            println!(
                "grid {width} to {w} median={:.2}ms n={count}",
                times[times.len() / 2]
            );
        }
    }
}

#[test]
fn imported_still_and_reused_asset_cover_the_composition() {
    use kagari_vfx::core::{software_renderer::render_frame_to_pixels, timeline::ProjectItemType};
    let mut app = KagariStudio::new().unwrap();
    app.create_project_with_settings("Coverage".into(), 64, 36, 24, 2);
    let path = std::env::temp_dir().join(format!("kagari-coverage-{}.png", std::process::id()));
    image::RgbaImage::from_pixel(64, 36, image::Rgba([255, 0, 0, 255]))
        .save(&path)
        .unwrap();
    app.import_image_file(path.clone());
    let id = app
        .project_model
        .assets
        .iter()
        .find(|item| matches!(item.item_type, ProjectItemType::Image { .. }))
        .unwrap()
        .id
        .clone();
    for stage in ["import", "fit", "fill"] {
        if stage != "import" {
            app.project_model.active_composition_mut().layers.clear();
            app.place_project_asset(&id, stage == "fill");
        }
        let pixels =
            render_frame_to_pixels(app.project_model.active_composition(), 0, 64, 36, 0.0, 0);
        let red = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 220 && p[1] < 30)
            .count();
        assert_eq!(red, 64 * 36, "{stage} must cover all four corners");
        let comp = app.project_model.active_composition();
        let gizmo = compute_layer_screen_gizmo(comp, &comp.layers[0], 0, (0.0, 0.0, 1.0, 1.0));
        assert_eq!(gizmo.corners[0], (0.0, 0.0));
        assert_eq!(gizmo.corners[2], (64.0, 36.0));
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
#[ignore = "run scripts/studio_large_media_probe.py with numbered 4K/8K frames"]
fn large_video_import_seek_probe() {
    use kagari_vfx::core::software_renderer::render_frame_to_pixels_preview;
    let mut app = KagariStudio::new().unwrap();
    app.create_project_with_settings("Video".into(), 3840, 2160, 24, 2);
    let start = std::time::Instant::now();
    app.start_video_import(
        std::env::var_os("KAGARI_PROBE_VIDEO").unwrap().into(),
        None,
        None,
        true,
    );
    while app.video_import.is_some() {
        assert!(start.elapsed().as_secs() < 60);
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.on_tick();
    }
    let comp = app.project_model.active_composition();
    assert_eq!(comp.layers.len(), 1, "{}", app.asset_status);
    let gizmo = compute_layer_screen_gizmo(comp, &comp.layers[0], 0, (0.0, 0.0, 0.25, 0.25));
    assert_eq!(gizmo.corners[0], (0.0, 0.0));
    assert_eq!(gizmo.corners[2], (960.0, 540.0));
    println!("import took {:?}", start.elapsed());
    let marker_size: usize = std::env::var("KAGARI_MARKER_SIZE")
        .unwrap()
        .parse()
        .unwrap();
    let worker =
        std::env::var_os("KAGARI_PROBE_WORKER").map(|_| crate::spawn_viewport_preview_renderer());
    for frame in [0, 1, 18, 5, 20, 0, 18, 11, 12, 23] {
        let start = std::time::Instant::now();
        let pixels = if let Some((tx, rx)) = &worker {
            let key = ViewportPreviewKey {
                revision: 1,
                media_revision: 0,
                frame,
                width: 960,
                height: 540,
            };
            let job = ViewportPreviewJob {
                key,
                composition: Box::new(comp.clone()),
                cancel: Default::default(),
                color_management: "project".into(),
                gamma: "2.2".into(),
                hdr_enabled: false,
            };
            assert!(tx.send(job).is_ok());
            let result = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
            assert!(result.key == key);
            result.pixels.expect("viewport worker dropped frame")
        } else {
            std::sync::Arc::new(render_frame_to_pixels_preview(
                comp, frame, 960, 540, 0.0, 0,
            ))
        };
        let elapsed = start.elapsed();
        let channel = if frame < 12 { 0 } else { 2 };
        let matching = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[channel] > 200)
            .count();
        println!("seek {frame}: {elapsed:?}, coverage {matching}");
        assert_eq!(matching, 960 * 540, "frame {frame}");
        let mut decoded = 0;
        for bit in 0..5 {
            let x = bit * marker_size + marker_size / 2;
            let green = pixels[4 * (960 * (marker_size / 2) + x) + 1];
            if green > 128 {
                decoded |= 1 << bit;
            }
        }
        assert_eq!(decoded, frame, "wrong video frame after seek");
    }
}

#[test]
fn viewport_drag_invalidation_is_scoped_to_viewport_canvases() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    let timeline_fp = app.canvas_state_fingerprint("kagari.timeline");
    let graph_fp = app.canvas_state_fingerprint("kagari.graph");
    let audio_fp = app.canvas_state_fingerprint("kagari.audio_console");
    assert!(timeline_fp.is_some() && graph_fp.is_some() && audio_fp.is_some());
    app.viewport_drag = Some(("l1".to_owned(), [0.0, 0.0], [0.0, 0.0]));
    assert_eq!(app.canvas_state_fingerprint("kagari.viewport"), None);
    assert_eq!(app.canvas_state_fingerprint("kagari.scopes"), None);
    assert_eq!(app.canvas_state_fingerprint("kagari.timeline"), timeline_fp);
    assert_eq!(app.canvas_state_fingerprint("kagari.graph"), graph_fp);
    assert_eq!(app.canvas_state_fingerprint("kagari.audio_console"), audio_fp);
    app.viewport_drag = None;
    app.viewport_rotation_drag = Some(ViewportRotationDrag {
        layer_id: "l1".to_owned(),
        anchor_comp: [0.0, 0.0],
        start_rotation: 0.0,
        start_angle_rad: 0.0,
    });
    assert_eq!(app.canvas_state_fingerprint("kagari.viewport"), None);
    assert_eq!(app.canvas_state_fingerprint("kagari.timeline"), timeline_fp);
    app.viewport_rotation_drag = None;
    app.timeline_scrubbing = true;
    assert_eq!(app.canvas_state_fingerprint("kagari.timeline"), None);
    assert_eq!(app.canvas_state_fingerprint("kagari.graph"), None);
}

#[test]
fn preview_cache_growth_schedules_tick_and_refreshes_ram_cache_status() {
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("ram_cache_status"),
        Some(&Value::String("RAM 0%".to_owned()))
    );
    assert!(app.tick_interval().is_none());
    let image = vello::peniko::ImageData {
        data: vello::peniko::Blob::new(std::sync::Arc::new(vec![0u8; 4])),
        format: vello::peniko::ImageFormat::Rgba8,
        alpha_type: vello::peniko::ImageAlphaType::Alpha,
        width: 1,
        height: 1,
    };
    app.preview_cache.insert((app.preview_revision, 1, 1, 0, 0), image);
    assert!(
        app.tick_interval().is_some(),
        "a newly cached preview frame must schedule a tick"
    );
    app.on_tick();
    assert_eq!(
        app.ui.binding("ram_cache_status"),
        Some(&Value::String("RAM 1f (0%)".to_owned()))
    );
    assert!(
        app.tick_interval().is_none(),
        "tick stops once the RAM cache status has been synced"
    );
}
