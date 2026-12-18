use super::*;

#[test]
fn timecode_respects_project_fps() {
    let mut app = KagariStudio::new().unwrap();
    assert_eq!(app.project_fps, 30);

    // 00:00:02:12 at 30 fps is 2 * 30 + 12 = 72 frames
    invoke(
        &mut app,
        "time_changed",
        Some(ActionValue::Text("00:00:02:12".to_owned())),
    );
    assert_eq!(app.current_frame, 72);
    assert_eq!(app.current_time, "00:00:02:12");

    // Now set project_fps to 60 and test time_changed
    app.project_fps = 60;
    invoke(
        &mut app,
        "time_changed",
        Some(ActionValue::Text("00:00:02:12".to_owned())),
    );
    // at 60 fps, 2 * 60 + 12 = 132 frames
    assert_eq!(app.current_frame, 132);
    assert_eq!(app.current_time, "00:00:02:12");
}

#[test]
fn duration_format_rolls_over_minutes_and_hours() {
    // Test durations > 60 seconds
    let dur_75_secs = 75u64;
    let formatted = format!(
        "{:02}:{:02}:{:02}",
        dur_75_secs / 3600,
        (dur_75_secs / 60) % 60,
        dur_75_secs % 60
    );
    assert_eq!(formatted, "00:01:15");

    let dur_3665_secs = 3665u64;
    let formatted_h = format!(
        "{:02}:{:02}:{:02}",
        dur_3665_secs / 3600,
        (dur_3665_secs / 60) % 60,
        dur_3665_secs % 60
    );
    assert_eq!(formatted_h, "01:01:05");
}

#[test]
fn playback_actions_work() {
    let mut app = KagariStudio::new().unwrap();
    assert!(!app.is_playing);
    invoke(&mut app, "play_start", None);
    assert!(app.is_playing);

    invoke(&mut app, "play_stop", None);
    assert!(!app.is_playing);

    invoke(&mut app, "play_rewind", None);
    assert_eq!(app.current_frame, 0);
    assert_eq!(app.current_time, "00:00:00:00");

    invoke(&mut app, "play_forward", None);
    assert_eq!(app.current_frame, 299);
    assert_eq!(app.current_time, format_timecode(299, app.project_fps));
}

#[test]
fn core_ame_studio_actions_coverage() {
    // 1. Scan src/ui/ame for all actions declared in .ame files
    let ame_dir = std::path::Path::new("src/ui/ame");
    if !ame_dir.exists() {
        return;
    }

    let mut declared_actions = std::collections::BTreeSet::new();

    fn find_action_keyword(line: &str, keyword: &str) -> Option<usize> {
        let mut offset = 0;
        while let Some(rel) = line[offset..].find(keyword) {
            let idx = offset + rel;
            let boundary_ok = idx == 0
                || line[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_');
            if boundary_ok {
                return Some(idx);
            }
            offset = idx + keyword.len();
        }
        None
    }

    fn extract_action(line: &str, keyword: &str) -> Option<(String, usize)> {
        let idx = find_action_keyword(line, keyword)?;
        let rest = line[idx + keyword.len()..].trim_start();
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let action = &rest[..end];
        let next_offset = line.len() - rest.len() + end;
        if !action.is_empty() {
            Some((action.to_string(), next_offset))
        } else {
            None
        }
    }

    fn visit_dirs(dir: &std::path::Path, acc: &mut std::collections::BTreeSet<String>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit_dirs(&path, acc);
                } else if path.extension().and_then(|s| s.to_str()) == Some("ame") {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        // AmeKit forwards Action parameters to Button(action: ...).
                        // Check the concrete host actions supplied at component call sites.
                        let mut params = Vec::new();
                        for line in content.lines() {
                            if let Some(signature) = line.trim_start().strip_prefix("component ") {
                                params.clear();
                                if let Some((_, args)) = signature.split_once('(') {
                                    for arg in args.split(')').next().unwrap_or("").split(',') {
                                        if let Some((name, ty)) = arg.split_once(':') {
                                            if ty.trim() == "Action" {
                                                params.push(name.trim());
                                            }
                                        }
                                    }
                                }
                                continue;
                            }
                            if line.starts_with('}') {
                                params.clear();
                            }
                            for keyword in [
                                "action:",
                                "on_accept:",
                                "on_dismiss:",
                                "on_change:",
                                "on_browse:",
                            ] {
                                let mut curr = line;
                                while let Some((action, offset)) = extract_action(curr, keyword) {
                                    if !params.contains(&action.as_str()) {
                                        acc.insert(action);
                                    }
                                    curr = &curr[offset..];
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    visit_dirs(ame_dir, &mut declared_actions);
    assert!(
        !declared_actions.is_empty(),
        "Expected to find actions declared in .ame files"
    );

    // 2. Scan all split event-handler modules under src/bin/ame_studio (excluding tests).
    let mut handled_actions = std::collections::BTreeSet::new();
    fn visit_handler_dirs(dir: &std::path::Path, acc: &mut std::collections::BTreeSet<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if path.is_dir() {
                if name != "tests" {
                    visit_handler_dirs(&path, acc);
                }
                continue;
            }
            if name == "tests.rs" || path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(path) else {
                continue;
            };
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") {
                    continue;
                }
                let mut rest = trimmed;
                while let Some(open) = rest.find('"') {
                    let prev_char = rest[..open].trim_end().chars().next_back();
                    let after_open = &rest[open + 1..];
                    let Some(close) = after_open.find('"') else {
                        break;
                    };
                    let token = &after_open[..close];
                    let tail = after_open[close + 1..].trim_start();
                    let is_ident = !token.is_empty()
                        && token
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
                    let is_arm_context = matches!(prev_char, Some('(' | '|'))
                        || tail.starts_with("=>")
                        || tail.starts_with('|')
                        || (matches!(prev_char, Some('(')) && tail.starts_with(','));
                    if is_ident && is_arm_context {
                        acc.insert(token.to_owned());
                    }
                    rest = &after_open[close + 1..];
                }
            }
        }
    }
    visit_handler_dirs(
        std::path::Path::new("src/bin/ame_studio"),
        &mut handled_actions,
    );

    let mut unhandled = Vec::new();
    for action in &declared_actions {
        if !handled_actions.contains(action) {
            unhandled.push(action.clone());
        }
    }

    assert!(
        unhandled.is_empty(),
        "Found {} unhandled .ame actions in Rust handlers: {:?}",
        unhandled.len(),
        unhandled
    );
}

#[test]
fn particle_emitter_extended_controls_update_state() {
    let mut app = KagariStudio::new().unwrap();
    app.add_particle_layer();
    let selected_id = app
        .selected_layer_id
        .clone()
        .expect("particle layer should be selected");

    // Test updating extended properties via update_selected_emitter
    app.update_selected_emitter("spread", "120.0");
    app.update_selected_emitter("gravity_y", "980.0");
    app.update_selected_emitter("wind_x", "150.0");
    app.update_selected_emitter("turbulence", "45.0");
    app.update_selected_emitter("drag", "0.25");

    let comp = app.project_model.active_composition();
    let layer = comp
        .layers
        .iter()
        .find(|l| l.id == selected_id)
        .expect("layer exists");
    if let kagari_vfx::core::timeline::LayerType::Particle { emitter } = &layer.layer_type {
        assert_eq!(emitter.spread_degrees, 120.0);
        assert_eq!(emitter.gravity[1], 980.0);
        assert_eq!(emitter.wind[0], 150.0);
        assert_eq!(emitter.turbulence, 45.0);
        assert_eq!(emitter.drag, 0.25);
    } else {
        panic!("Expected particle layer");
    }
}

#[test]
fn commercial_controls_and_effect_clipboard_roundtrip() {
    use kagari_vfx::core::color_science::{BitDepth, WorkingColorSpace};
    use kagari_vfx::core::layer_constraints::{HorizontalPin, VerticalPin};
    use kagari_vfx::core::text_animator::SelectorShape;
    use kagari_vfx::core::timeline::{LabelColor, LayerType, ShapeFillType};

    let mut app = KagariStudio::new().unwrap();
    app.add_shape_layer();
    let shape_id = app
        .selected_layer_id
        .clone()
        .expect("shape layer should be selected");

    invoke(
        &mut app,
        "select_shape_fill_type",
        Some(ActionValue::Text("線形グラデーション".to_owned())),
    );
    invoke(
        &mut app,
        "select_constraint_horizontal",
        Some(ActionValue::Text("右固定".to_owned())),
    );
    invoke(
        &mut app,
        "select_constraint_vertical",
        Some(ActionValue::Text("高さに比例".to_owned())),
    );
    invoke(
        &mut app,
        "select_layer_label_color",
        Some(ActionValue::Text("水色".to_owned())),
    );
    invoke(&mut app, "add_gaussian_blur", None);
    invoke(&mut app, "copy_selected_effect", None);
    invoke(&mut app, "duplicate_selected_effect", None);

    app.add_text_layer();
    let text_id = app
        .selected_layer_id
        .clone()
        .expect("text layer should be selected");
    assert_ne!(text_id, shape_id);

    invoke(&mut app, "paste_effect_to_layer", None);
    invoke(&mut app, "toggle_text_animator", None);
    invoke(
        &mut app,
        "select_text_animator_shape",
        Some(ActionValue::Text("Triangle".to_owned())),
    );
    let (min_s, max_s) =
        crate::ame_studio_text_ops::text_animator_parameter_range("selector.start");
    let expected_start = min_s + 0.25 * (max_s - min_s);
    app.update_selected_text_animator_parameter("selector.start", &format!("{expected_start:.2}"));
    invoke(
        &mut app,
        "select_composition_bit_depth",
        Some(ActionValue::Text("16 bpc".to_owned())),
    );
    invoke(
        &mut app,
        "select_composition_working_space",
        Some(ActionValue::Text("Display P3".to_owned())),
    );
    invoke(
        &mut app,
        "select_video_export_codec",
        Some(ActionValue::Text("ProRes 422 · MOV".to_owned())),
    );

    let comp = app.project_model.active_composition();
    assert_eq!(comp.bit_depth, BitDepth::SixteenBit);
    assert_eq!(comp.working_color_space, WorkingColorSpace::DisplayP3);
    assert_eq!(app.video_export_codec_idx, 2);

    let shape_layer = comp.layers.iter().find(|l| l.id == shape_id).unwrap();
    assert!(matches!(
        shape_layer.layer_type,
        LayerType::Shape {
            fill_type: ShapeFillType::LinearGradient { .. },
            ..
        }
    ));
    assert_eq!(shape_layer.constraints.horizontal, HorizontalPin::Right);
    assert_eq!(shape_layer.constraints.vertical, VerticalPin::Scale);
    assert_eq!(shape_layer.label, LabelColor::Aqua);
    assert_eq!(shape_layer.effects.len(), 2);

    let text_layer = comp.layers.iter().find(|l| l.id == text_id).unwrap();
    assert_eq!(text_layer.effects.len(), 1);
    let animator = text_layer.text_animator.as_ref().unwrap();
    assert_eq!(animator.selector.shape, SelectorShape::Triangle);
    assert!((animator.selector.start - 25.0).abs() < 0.01);
}

#[test]
fn viewport_preview_limit_uses_high_res_when_paused_and_adaptive_during_playback() {
    let mut app = KagariStudio::new().unwrap();
    assert_eq!(app.playback_quality, "auto");
    assert_eq!(app.viewport_preview_limit(), 1280.0);

    app.adaptive_preview = true;
    app.is_playing = true;
    assert_eq!(app.viewport_preview_limit(), 480.0);

    app.is_playing = false;
    app.playback_quality = "full".to_owned();
    assert_eq!(app.viewport_preview_limit(), 1920.0);
}

#[test]
fn canvas_cursor_reflects_viewport_tools_wipe_and_timeline_edges() {
    use ame_ui::CursorIcon;
    let mut app = KagariStudio::new().unwrap();

    app.selected_tool = "Hand";
    assert_eq!(
        app.canvas_cursor("kagari.viewport", 100.0, 100.0),
        Some(CursorIcon::Grab)
    );
    app.selected_tool = "Zoom";
    assert_eq!(
        app.canvas_cursor("kagari.viewport", 100.0, 100.0),
        Some(CursorIcon::ZoomIn)
    );
    app.selected_tool = "Text";
    assert_eq!(
        app.canvas_cursor("kagari.viewport", 100.0, 100.0),
        Some(CursorIcon::Text)
    );
    app.selected_tool = "Pen";
    assert_eq!(
        app.canvas_cursor("kagari.viewport", 100.0, 100.0),
        Some(CursorIcon::Crosshair)
    );

    app.viewport_wipe_enabled = true;
    app.viewport_wipe_split = 0.5;
    app.viewport_mapping = Some((0.0, 0.0, 0.5, 0.5));
    let comp_w = f64::from(app.project_model.active_composition().width.max(1));
    assert_eq!(
        app.canvas_cursor("kagari.viewport", comp_w * 0.25, 100.0),
        Some(CursorIcon::EwResize)
    );

    app.timeline_width = 600.0;
    app.playback_range = Some((0, 100));
    assert_eq!(
        app.canvas_cursor("kagari.timeline", 2.0, 6.0),
        Some(CursorIcon::EwResize)
    );
    assert_eq!(
        app.canvas_cursor("kagari.timeline", 300.0, 18.0),
        Some(CursorIcon::ColResize)
    );
}

#[test]
fn ae_editor_shortcuts_switch_tools_and_step_frames() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.current_frame = 10;

    let send_key = |studio: &mut KagariStudio, key: &str| {
        studio.on_shortcut(key, ame_ui::event::KeyModifiers::default());
    };

    for (key, expected_tool) in [
        ("h", "Hand"),
        ("z", "Zoom"),
        ("t", "Text"),
        ("q", "Shape"),
        ("g", "Pen"),
        ("r", "RotoBrush"),
        ("v", "Selection"),
    ] {
        send_key(&mut app, key);
        assert_eq!(app.selected_tool, expected_tool, "shortcut {key}");
    }

    send_key(&mut app, ".");
    assert_eq!(app.current_frame, 11);
    send_key(&mut app, "Named(ArrowLeft)");
    assert_eq!(app.current_frame, 10);
}

#[test]
fn studio_playback_drives_realtime_audio_engine_and_scrub() {
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::{Layer, LayerType};
    use std::io::Write;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join(format!("kagari_studio_audio_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("studio_tone.wav");
    {
        let sample_rate = 48_000u32;
        let frames = sample_rate as usize;
        let data_bytes = (frames * 4) as u32;
        let mut f = std::fs::File::create(&wav_path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();
        for i in 0..frames {
            let s = (std::f32::consts::TAU * 440.0 * (i as f32 / sample_rate as f32)).sin() * 0.5;
            let bytes = ((s * 32_767.0) as i16).to_le_bytes();
            f.write_all(&bytes).unwrap();
            f.write_all(&bytes).unwrap();
        }
    }

    let rms = |pcm: &[f32]| -> f32 {
        if pcm.is_empty() {
            return 0.0;
        }
        (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt()
    };

    let mut app = KagariStudio::new().unwrap();
    let duration = app.project_model.active_composition().duration_frames;
    let mut audio_layer = Layer::new(
        "studio_aud_1".into(),
        "BGM".into(),
        LayerType::Audio {
            path: wav_path.to_string_lossy().to_string(),
            volume: Animatable::new_constant(0.0),
        },
        duration,
    );
    audio_layer.in_frame = 0;
    audio_layer.out_frame = duration;
    app.project_model
        .active_composition_mut()
        .layers
        .push(audio_layer);
    app.audio_preview = true;
    app.playback_volume = 100.0;
    app.current_frame = 0;

    invoke(&mut app, "play_start", None);
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut got_pcm = Vec::new();
    while Instant::now() < deadline {
        let pcm = app.audio_playback.pull_for_test(1024);
        if rms(&pcm) > 0.02 {
            got_pcm = pcm;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(rms(&got_pcm) > 0.02, "play_start must stream live PCM");

    invoke(
        &mut app,
        "setting_volume_changed",
        Some(ActionValue::Number(0.0)),
    );
    for _ in 0..20 {
        let _ = app.audio_playback.pull_for_test(256);
    }
    assert!(rms(&app.audio_playback.pull_for_test(512)) < 1e-3);

    invoke(&mut app, "play_stop", None);
    assert!(!app.audio_playback.is_playing());
    assert!(rms(&app.audio_playback.pull_for_test(512)) < 1e-4);

    app.playback_volume = 100.0;
    app.scrub_audio = true;
    invoke(&mut app, "step_frame_forward", None);
    let scrub_deadline = Instant::now() + Duration::from_secs(2);
    let mut scrub_pcm = Vec::new();
    while Instant::now() < scrub_deadline {
        let pcm = app.audio_playback.pull_for_test(2880);
        if rms(&pcm) > 0.02 {
            scrub_pcm = pcm;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        rms(&scrub_pcm) > 0.02,
        "scrub_audio step must emit burst PCM"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn viewport_inline_text_and_ime_editing_updates_layer_and_anchors_cursor() {
    use ame_ui::app::{App, CanvasImeEvent, CanvasKeyEvent};
    use ame_ui::event::KeyModifiers;
    use kagari_vfx::core::timeline::LayerType;

    let mut app = KagariStudio::new().unwrap();
    app.selected_tool = "Text";
    app.viewport_mapping = Some((40.0, 20.0, 0.5, 0.5));
    app.add_text_at([400.0, 300.0]);
    assert!(app.viewport_text_editing);
    assert!(app.canvas_ime_cursor_area("kagari.viewport").is_some());

    assert!(app.on_canvas_ime_event(
        "kagari.viewport",
        CanvasImeEvent::Preedit {
            text: "にほん".to_owned(),
            cursor_range: Some((0, 3)),
        },
    ));
    assert_eq!(app.viewport_ime_preedit, "にほん");

    assert!(app.on_canvas_ime_event("kagari.viewport", CanvasImeEvent::Commit("!".to_owned()),));
    assert!(app.viewport_ime_preedit.is_empty());

    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        CanvasKeyEvent {
            key: "Named(Backspace)".to_owned(),
            pressed: true,
            repeat: false,
            modifiers: KeyModifiers::default(),
        },
    ));
    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        CanvasKeyEvent {
            key: "!".to_owned(),
            pressed: true,
            repeat: false,
            modifiers: KeyModifiers::default(),
        },
    ));

    let text_value = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| Some(l.id.as_str()) == app.selected_layer_id.as_deref())
        .and_then(|l| match &l.layer_type {
            LayerType::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .unwrap();
    assert_eq!(text_value, "新しいテキスト!");

    assert!(app.on_canvas_key_event(
        "kagari.viewport",
        CanvasKeyEvent {
            key: "Named(Escape)".to_owned(),
            pressed: true,
            repeat: false,
            modifiers: KeyModifiers::default(),
        },
    ));
    assert!(!app.viewport_text_editing);
}

#[test]
fn timeline_drag_scrubbing_triggers_audio_scrub_burst() {
    use ame_ui::app::{App, CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
    use ame_ui::event::{KeyModifiers, PointerButton};
    use kagari_vfx::core::property::Animatable;
    use kagari_vfx::core::timeline::{Layer, LayerType};
    use std::io::Write;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join(format!("kagari_tl_scrub_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("tl_scrub.wav");
    {
        let sample_rate = 48_000u32;
        let frames = sample_rate as usize;
        let data_bytes = (frames * 4) as u32;
        let mut f = std::fs::File::create(&wav_path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();
        for i in 0..frames {
            let s = (std::f32::consts::TAU * 440.0 * (i as f32 / sample_rate as f32)).sin() * 0.5;
            let bytes = ((s * 32_767.0) as i16).to_le_bytes();
            f.write_all(&bytes).unwrap();
            f.write_all(&bytes).unwrap();
        }
    }

    let mut app = KagariStudio::new().unwrap();
    let duration = app.project_model.active_composition().duration_frames;
    let mut audio_layer = Layer::new(
        "tl_aud_1".into(),
        "BGM".into(),
        LayerType::Audio {
            path: wav_path.to_string_lossy().to_string(),
            volume: Animatable::new_constant(0.0),
        },
        duration,
    );
    audio_layer.in_frame = 0;
    audio_layer.out_frame = duration;
    app.project_model
        .active_composition_mut()
        .layers
        .push(audio_layer);
    app.audio_preview = true;
    app.scrub_audio = true;
    app.playback_volume = 100.0;
    app.timeline_width = 600.0;
    app.timeline_canvas_height = 200.0;
    app.current_frame = 0;

    let pointer = |phase, x| CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y: 16.0,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    };
    assert!(app.on_canvas_pointer_event("kagari.timeline", pointer(CanvasPointerPhase::Down, 20.0)));
    assert!(
        app.on_canvas_pointer_event("kagari.timeline", pointer(CanvasPointerPhase::Moved, 40.0))
    );

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut peak = 0.0_f32;
    while Instant::now() < deadline {
        let pcm = app.audio_playback.pull_for_test(2880);
        peak = peak.max(pcm.iter().fold(0.0_f32, |m, v| m.max(v.abs())));
        if peak > 0.05 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        peak > 0.05,
        "timeline drag scrubbing must trigger audible scrub burst"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn playback_reaches_final_frame_before_canvas_recording() {
    use std::time::{Duration, Instant};

    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 5;
    app.project_model.active_composition_mut().fps = 30;
    app.current_frame = 0;
    app.is_playing = true;
    app.playback_loop = false;
    app.playback_anchor = Some((Instant::now() - Duration::from_secs(1), 0));

    let tree = ame_ui::app::App::try_shared_view_tree_arc(&mut app).unwrap();
    assert!(tree.is_some());
    assert_eq!(app.current_frame, 4);
    assert_eq!(app.current_time, format_timecode(4, 30));
    assert!(!app.is_playing);
    assert!(app.playback_anchor.is_none());
}

#[test]
fn shifted_page_steps_ten_frames_with_repeat_and_clamps_at_ends() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.project_model.active_composition_mut().duration_frames = 17;
    app.current_frame = 2;
    let mods = ame_ui::event::KeyModifiers {
        shift: true,
        ..Default::default()
    };
    assert!(app.on_shortcut("Named(PageDown)", mods));
    assert_eq!(app.current_frame, 12);
    assert!(app.on_shortcut_repeat("pagedown", mods));
    assert_eq!(app.current_frame, 16);
    assert!(app.on_shortcut("Named(PageUp)", mods));
    assert_eq!(app.current_frame, 6);
    assert!(app.on_shortcut_repeat("pageup", mods));
    assert_eq!(app.current_frame, 0);
    app.viewport_text_editing = true;
    assert!(!app.on_shortcut_repeat("pagedown", mods));
    assert_eq!(app.current_frame, 0);
}
