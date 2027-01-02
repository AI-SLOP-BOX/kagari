use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

fn setup_two_key_layer(app: &mut KagariStudio) -> String {
    app.screen = Screen::Editor;
    invoke(app, "back_to_editor", None);
    app.add_shape_at([400.0, 300.0]);
    app.project_model.active_composition_mut().duration_frames = 400;
    let layer = &mut app.project_model.active_composition_mut().layers[0];
    layer.transform.position = Animatable::Animated(vec![
        Keyframe::new(20, [200.0, 300.0], InterpolationType::Linear),
        Keyframe::new(200, [500.0, 300.0], InterpolationType::Linear),
    ]);
    let id = layer.id.clone();
    app.selected_layer_id = Some(id.clone());
    app.sync_bindings().expect("sync bindings");
    id
}

#[test]
fn jk_key_jump_sets_feedback_reveals_offscreen_and_reports_boundary() {
    let mut app = KagariStudio::new().expect("studio");
    let _id = setup_two_key_layer(&mut app);
    app.timeline_zoom = 4.0; // visible span = 100 frames
    app.timeline_start_frame = 0.0;
    app.current_frame = 0;

    app.jump_to_selected_keyframe(true);
    assert_eq!(app.current_frame, 20, "J/K first jump goes to F20");
    let fb = app.key_nav_feedback.as_ref().expect("feedback set");
    assert!(!fb.boundary);
    assert!(fb.label.contains("F20"), "label names target frame: {}", fb.label);

    // Second K jump lands on F200 which is outside visible window [0, 100].
    app.jump_to_selected_keyframe(true);
    assert_eq!(app.current_frame, 200);
    let (start, span) = app.timeline_window(400);
    assert!(
        f64::from(app.current_frame) >= start && f64::from(app.current_frame) <= start + span,
        "off-screen key jump must scroll timeline to reveal playhead: start={start} span={span}"
    );

    // Third K is past the last key: stays on frame, but gives boundary feedback.
    app.jump_to_selected_keyframe(true);
    assert_eq!(app.current_frame, 200, "boundary K does not move frame");
    let fb = app.key_nav_feedback.as_ref().expect("boundary feedback");
    assert!(fb.boundary);
    assert!(!fb.label.is_empty());

    // J goes back to previous key F20.
    app.jump_to_selected_keyframe(false);
    assert_eq!(app.current_frame, 20);

    // Deselect layer -> selection guidance feedback instead of silent no-op.
    app.selected_layer_id = None;
    app.jump_to_selected_keyframe(true);
    assert!(app.key_nav_feedback.as_ref().is_some_and(|f| f.boundary));
}

#[test]
fn key_nav_feedback_progress_expires_after_duration() {
    use crate::ame_studio_timeline_key_hover::KeyNavFeedback;
    let fresh = KeyNavFeedback {
        frame: 10,
        label: "test".into(),
        boundary: false,
        started_at: std::time::Instant::now(),
    };
    assert!(fresh.progress().is_some());
    let old = KeyNavFeedback {
        started_at: std::time::Instant::now()
            - std::time::Duration::from_millis(KeyNavFeedback::DURATION_MS + 50),
        ..fresh
    };
    assert!(old.progress().is_none());
}

#[test]
fn collapsed_layer_key_ticks_hover_and_jk_pill_render() {
    use ame_ui::app::{CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            let _id = setup_two_key_layer(&mut app);
            app.timeline_zoom = 1.0;
            app.timeline_start_frame = 0.0;
            app.current_frame = 0;
            app.expanded_timeline_layers.clear();
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let _ = harness.capture_snapshot().expect("initial");
            let cb = resolve_canvas_bounds_any(&harness, "kagari.timeline")
                .expect("timeline bounds");
            let (bx, by, bw, bh) = (f64::from(cb[0]), f64::from(cb[1]), f64::from(cb[2]), f64::from(cb[3]));
            let duration = harness.app().project_model.active_composition().duration_frames;
            let (ts, vis) = harness.app().timeline_window(duration);
            let kx_local = |kf: u32| bw * (f64::from(kf) - ts) / vis;
            let tick_local = (kx_local(20), 22.0 + 28.0 - 5.5);
            let away_local = (tick_local.0 + 90.0, tick_local.1);

            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage, cx: f64, cy: f64| -> u64 {
                let (x0, y0) = ((cx - 140.0).max(0.0) as u32, (cy - 45.0).max(0.0) as u32);
                let (x1, y1) = ((cx + 140.0).min(a.width() as f64) as u32, (cy + 45.0).min(a.height() as f64) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 16) {
                            n += 1;
                        }
                    }
                }
                n
            };

            // 1. Hover near collapsed layer-bar tick draws readout pill; clean feed hides it.
            harness.canvas_pointer("kagari.timeline", CanvasPointerPhase::Moved, away_local.0, away_local.1, KeyModifiers::default()).unwrap();
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let base = harness.capture_snapshot().expect("base");
            harness.canvas_pointer("kagari.timeline", CanvasPointerPhase::Moved, tick_local.0, tick_local.1, KeyModifiers::default()).unwrap();
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let on = harness.capture_snapshot().expect("hover");
            assert!(
                local_diff(&base, &on, bx + tick_local.0, by + tick_local.1) > 150,
                "collapsed bar key tick hover must draw readout pill"
            );

            // 2. Press K: lands on F20 and draws gold journey pill + ripple.
            harness.canvas_pointer("kagari.timeline", CanvasPointerPhase::Moved, away_local.0, away_local.1, KeyModifiers::default()).unwrap();
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let pre_k = harness.capture_snapshot().expect("pre K");
            invoke(harness.app_mut(), "next_keyframe", None);
            assert_eq!(harness.app().current_frame, 20);
            let post_k = harness.capture_snapshot().expect("post K");
            assert!(
                local_diff(&pre_k, &post_k, bx + kx_local(20), by + 46.0) > 200,
                "K jump must draw arrival feedback badge"
            );

            // 3. Clean feed hides both hover pill and journey overlay.
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            harness.canvas_pointer("kagari.timeline", CanvasPointerPhase::Moved, away_local.0, away_local.1, KeyModifiers::default()).unwrap();
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let clean_away = harness.capture_snapshot().expect("clean away");
            harness.canvas_pointer("kagari.timeline", CanvasPointerPhase::Moved, tick_local.0, tick_local.1, KeyModifiers::default()).unwrap();
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let clean_hover = harness.capture_snapshot().expect("clean hover");
            assert!(
                local_diff(&clean_away, &clean_hover, bx + tick_local.0, by + tick_local.1) < 25,
                "clean feed must suppress collapsed key tick hover pill"
            );
            assert!(bh > 40.0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn solo_highlights_clip_and_dims_other_layers_in_timeline_and_nle() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    let (r, g, b) = crate::ame_studio_timeline_solo_visuals::solo_dim_rgb((100, 150, 200));
    assert!(r < 60 && g < 80 && b < 100, "solo dim must mute clip color");

    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            let _id = setup_two_key_layer(&mut app);
            app.add_shape_at([600.0, 300.0]);
            app.timeline_zoom = 1.0;
            app.timeline_start_frame = 0.0;
            app.current_frame = 0;
            app.expanded_timeline_layers.clear();
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.timeline").expect("bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let (x0, y0) = ((bx + 20.0) as u32, (by + 22.0) as u32);
                let (x1, y1) = ((bx + 420.0) as u32, (by + 90.0) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) {
                            n += 1;
                        }
                    }
                }
                n
            };

            // Standard timeline: solo first layer, second layer dims and first gets S badge.
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let normal = harness.capture_snapshot().expect("normal");
            let solo_id = harness.app().project_model.active_composition().layers[0].id.clone();
            invoke(harness.app_mut(), "toggle_layer_solo", Some(ActionValue::Text(solo_id.clone())));
            harness.invalidate_for_benchmark_frame();
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let soloed = harness.capture_snapshot().expect("soloed");
            assert!(
                local_diff(&normal, &soloed) > 200, "solo diff={}", local_diff(&normal, &soloed)
            );
            assert!(harness.app().project_model.active_composition().layers[0].solo);
            assert!(crate::ame_studio_timeline_solo_visuals::any_layer_soloed(&harness.app().project_model.active_composition().layers));

            // NLE mode: solo badge + dimming also visible.
            invoke(harness.app_mut(), "toggle_timeline_nle_mode", None);
            harness.invalidate_for_benchmark_frame();
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let nle_solo = harness.capture_snapshot().expect("nle solo");
            let solo_id = harness.app().project_model.active_composition().layers[0].id.clone();
            invoke(harness.app_mut(), "toggle_layer_solo", Some(ActionValue::Text(solo_id.clone())));
            harness.invalidate_for_benchmark_frame();
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let nle_normal = harness.capture_snapshot().expect("nle normal");
            assert!(
                local_diff(&nle_solo, &nle_normal) > 200,
                "solo must visibly change NLE clip bars"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn solo_banner_shows_in_viewport_and_clean_feed_hides_it() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            let _id = setup_two_key_layer(&mut app);
            app.current_frame = 0;
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.viewport").expect("bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let (x0, y0) = ((bx + 8.0) as u32, (by + 8.0) as u32);
                let (x1, y1) = ((bx + 260.0) as u32, (by + 36.0) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) {
                            n += 1;
                        }
                    }
                }
                n
            };
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let normal = harness.capture_snapshot().expect("normal");
            let solo_id = harness.app().project_model.active_composition().layers[0].id.clone();
            invoke(harness.app_mut(), "toggle_layer_solo", Some(ActionValue::Text(solo_id)));
            harness.invalidate_for_benchmark_frame();
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let soloed = harness.capture_snapshot().expect("soloed");
            let d1 = local_diff(&normal, &soloed);
            assert!(d1 > 300, "solo banner must appear in viewport (diff={d1})");

            let amber_count = |img: &image::RgbaImage| -> u64 {
                let (x0, y0) = ((bx + 8.0) as u32, (by + 8.0) as u32);
                let (x1, y1) = ((bx + 260.0) as u32, (by + 36.0) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let [r, g, b, _] = img.get_pixel(xx, yy).0;
                        if r > 110 && r as i32 > g as i32 + 30 && g as i32 > b as i32 + 20 && b < 140 {
                            n += 1;
                        }
                    }
                }
                n
            };
            assert!(amber_count(&soloed) > 60, "solo banner must show amber accent");
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness.invalidate_for_benchmark_frame();
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let clean_solo = harness.capture_snapshot().expect("clean solo");
            assert!(
                amber_count(&clean_solo) < 20,
                "clean feed must hide solo banner"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn viewport_channel_and_exposure_invalidate_cached_scene() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            let _id = setup_two_key_layer(&mut app);
            app.current_frame = 0;
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.viewport").expect("bounds");
            let (bx, by, bw, bh) = (
                f64::from(cb[0]),
                f64::from(cb[1]),
                f64::from(cb[2]),
                f64::from(cb[3]),
            );
            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let (x0, y0) = (bx as u32, by as u32);
                let (x1, y1) = ((bx + bw) as u32, (by + bh) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) {
                            n += 1;
                        }
                    }
                }
                n
            };
            let step = |h: &mut UiTestHarness<KagariStudio>, action: &str| {
                invoke(h.app_mut(), action, None);
                h.invalidate_for_benchmark_frame();
                for _ in 0..2 {
                    let _ = h.render_frame_no_readback();
                }
                h.capture_snapshot().expect("snap")
            };
            let base = harness.capture_snapshot().expect("base");
            let channel = step(&mut harness, "viewport_cycle_channel");
            let d = local_diff(&base, &channel);
            assert!(d > 100, "viewport_cycle_channel must repaint viewport (diff={d})");
            let exposure = step(&mut harness, "viewport_cycle_exposure");
            let d = local_diff(&channel, &exposure);
            assert!(d > 100, "viewport_cycle_exposure must repaint viewport (diff={d})");
            let _ = exposure;
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn ab_wipe_modes_draw_side_labels_and_respect_clean_feed() {
    use ame_ui::app::Viewport;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            let _id = setup_two_key_layer(&mut app);
            app.current_frame = 0;
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.viewport").expect("bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let top_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let (x0, y0) = ((bx + 8.0) as u32, (by + 6.0) as u32);
                let (x1, y1) = ((bx + 620.0) as u32, (by + 36.0) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) {
                            n += 1;
                        }
                    }
                }
                n
            };
            let step = |h: &mut UiTestHarness<KagariStudio>, action: &str| {
                invoke(h.app_mut(), action, None);
                h.invalidate_for_benchmark_frame();
                for _ in 0..2 {
                    let _ = h.render_frame_no_readback();
                }
                h.capture_snapshot().expect("snap")
            };

            let base = harness.capture_snapshot().expect("base");
            let wipe = step(&mut harness, "viewport_toggle_wipe");
            let d = top_diff(&base, &wipe);
            assert!(d > 100, "A/B wipe must draw side labels (diff={d})");

            invoke(harness.app_mut(), "viewport_toggle_wipe", None);
            harness.invalidate_for_benchmark_frame();
            for _ in 0..2 {
                let _ = harness.render_frame_no_readback();
            }
            let base2 = harness.capture_snapshot().expect("base2");
            let split = step(&mut harness, "toggle_viewport_split_wipe");
            let d = top_diff(&base2, &split);
            assert!(d > 100, "viewer 1/2 split wipe must draw side labels (diff={d})");

            let amber_count = |img: &image::RgbaImage| -> u64 {
                let (x0, y0) = ((bx + 8.0) as u32, (by + 6.0) as u32);
                let (x1, y1) = ((bx + 620.0) as u32, (by + 36.0) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let [r, g, b, _] = img.get_pixel(xx, yy).0;
                        if r > 110 && r as i32 > g as i32 + 30 && g as i32 > b as i32 + 20 && b < 140 {
                            n += 1;
                        }
                    }
                }
                n
            };
            assert!(amber_count(&split) > 60, "split wipe must show amber B label");
            let clean = step(&mut harness, "toggle_clean_feed");
            assert!(
                amber_count(&clean) < 20,
                "clean feed must hide wipe side labels"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn light_gizmo_hover_emphasizes_bulb_and_sets_move_cursor() {
    use ame_ui::app::Viewport;
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            let _id = setup_two_key_layer(&mut app);
            app.selected_tool = "Selection";
            app.project_model.active_composition_mut().lights.push(
                kagari_vfx::core::timeline::Light3D {
                    id: "hover_light".to_string(),
                    position: kagari_vfx::core::property::Animatable::new_constant([
                        200.0, 150.0, -500.0,
                    ]),
                    ..Default::default()
                },
            );
            app.current_frame = 0;
            app.sync_bindings().expect("sync");
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 })
                .expect("harness");
            for _ in 0..3 {
                let _ = harness.render_frame_no_readback();
            }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.viewport").expect("bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let lights = harness.app().light_gizmo_screen_positions(0);
            let (_, cx, cy) = lights.first().expect("one light gizmo");
            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let (x0, y0) = ((bx + cx - 30.0).max(0.0) as u32, (by + cy - 30.0).max(0.0) as u32);
                let (x1, y1) = ((bx + cx + 30.0) as u32, (by + cy + 30.0) as u32);
                let mut n = 0u64;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) {
                            n += 1;
                        }
                    }
                }
                n
            };
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let base = harness.capture_snapshot().expect("base");
            assert!(harness
                .canvas_pointer("kagari.viewport", ame_ui::app::CanvasPointerPhase::Moved, cx + 90.0, cy + 90.0, KeyModifiers::default())
                .unwrap());
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let away = harness.capture_snapshot().expect("away");
            assert!(harness
                .canvas_pointer("kagari.viewport", ame_ui::app::CanvasPointerPhase::Moved, *cx, *cy, KeyModifiers::default())
                .unwrap());
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let hover = harness.capture_snapshot().expect("hover");
            let d = local_diff(&away, &hover);
            assert!(d > 40, "light gizmo hover must emphasize bulb (diff={d})");
            assert_eq!(
                harness.app().hovered_viewport_cursor(*cx, *cy),
                ame_ui::CursorIcon::Move
            );
            let _ = base;
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn graph_clean_feed_hides_hover_crosshair_and_pill() {
    use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
    use ame_ui::event::KeyModifiers;
    use ame_ui::testing::{resolve_canvas_bounds_any, UiTestHarness};
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            invoke(&mut app, "add_solid_layer", None);
            invoke(&mut app, "keyframe_position_2d", None);
            invoke(&mut app, "workspace_graph", None);
            app.sync_bindings().expect("sync");
            let mut harness =
                UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).expect("harness");
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let cb = resolve_canvas_bounds_any(&harness, "kagari.graph").expect("graph bounds");
            let (bx, by) = (f64::from(cb[0]), f64::from(cb[1]));
            let local_diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> u64 {
                let mut n = 0u64;
                for yy in (by + 8.0) as u32..(by + 90.0) as u32 {
                    for xx in (bx + 320.0) as u32..(bx + 480.0) as u32 {
                        let pa = a.get_pixel(xx, yy).0;
                        let pb = b.get_pixel(xx, yy).0;
                        if (0..4).any(|c| pa[c].abs_diff(pb[c]) > 18) {
                            n += 1;
                        }
                    }
                }
                n
            };
            let event = |phase| CanvasPointerEvent {
                phase,
                kind: CanvasPointerKind::Mouse,
                pointer_id: None,
                x: 400.0,
                y: 30.0,
                button: None,
                modifiers: KeyModifiers::default(),
                pressure: None,
                tilt: None,
                coalesced_samples: Vec::new(),
                click_count: 1,
                space_pressed: false,
                delta_x: 0.0,
                delta_y: 0.0,
                locked: false,
            };
            let idle = harness.capture_snapshot().expect("idle");
            harness
                .app_mut()
                .on_canvas_pointer_event("kagari.graph", event(CanvasPointerPhase::Enter));
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let hover = harness.capture_snapshot().expect("hover");
            let hover_diff = local_diff(&idle, &hover);
            assert!(
                hover_diff > 40,
                "graph hover must draw crosshair and pill (diff={hover_diff})"
            );
            invoke(harness.app_mut(), "toggle_clean_feed", None);
            harness
                .app_mut()
                .on_canvas_pointer_event("kagari.graph", event(CanvasPointerPhase::Leave));
            harness.invalidate_for_benchmark_frame();
            for _ in 0..4 {
                let _ = harness.render_frame_no_readback();
            }
            let clean_base = harness.capture_snapshot().expect("clean base");
            harness
                .app_mut()
                .on_canvas_pointer_event("kagari.graph", event(CanvasPointerPhase::Enter));
            harness.invalidate_for_benchmark_frame();
            let _ = harness.render_frame_no_readback();
            let clean_hover = harness.capture_snapshot().expect("clean hover");
            let clean_diff = local_diff(&clean_base, &clean_hover);
            assert!(
                clean_diff < 40,
                "clean feed must hide graph hover crosshair and pill (diff={clean_diff})"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn audio_peaks_and_color_scope_mode_invalidate_cached_scenes() {
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "back_to_editor", None);
    assert!(app.show_audio_peaks, "waveform peaks default on");
    let fp_tl_on = app.canvas_state_fingerprint("kagari.timeline");
    let fp_scopes_parade = app.canvas_state_fingerprint("kagari.scopes");
    app.show_audio_peaks = !app.show_audio_peaks;
    assert_ne!(
        app.canvas_state_fingerprint("kagari.timeline"),
        fp_tl_on,
        "show_audio_peaks must invalidate timeline scene"
    );
    assert_ne!(
        app.canvas_state_fingerprint("kagari.asset_preview"),
        None,
        "asset preview fingerprint must exist"
    );
    app.color_scope_mode = app.color_scope_mode.next();
    assert_ne!(
        app.canvas_state_fingerprint("kagari.scopes"),
        fp_scopes_parade,
        "color_scope_mode must invalidate scopes scene"
    );
    assert!(!app.show_audio_peaks, "toggled waveform peaks off");
}

#[test]
fn toggle_state_bindings_reflect_layer_and_text_flags() {
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_text_layer", None);
    app.sync_bindings().expect("sync");
    assert_eq!(app.ui.binding("text_small_caps"), Some(&Value::Bool(false)));
    assert_eq!(app.ui.binding("layer_shy"), Some(&Value::Bool(false)));
    assert_eq!(app.ui.binding("layer_motion_blur"), Some(&Value::Bool(false)));
    invoke(&mut app, "toggle_text_small_caps", None);
    invoke(&mut app, "toggle_shy_layer", None);
    invoke(&mut app, "toggle_selected_layer_motion_blur", None);
    app.sync_bindings().expect("sync");
    assert_eq!(app.ui.binding("text_small_caps"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("layer_shy"), Some(&Value::Bool(true)));
    assert_eq!(app.ui.binding("layer_motion_blur"), Some(&Value::Bool(true)));
}
