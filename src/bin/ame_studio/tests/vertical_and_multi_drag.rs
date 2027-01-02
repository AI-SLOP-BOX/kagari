use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase};
use ame_ui::event::{KeyModifiers, PointerButton};
use kagari_vfx::core::timeline::LayerType;

fn mouse_event(phase: CanvasPointerPhase, x: f64, y: f64) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        click_count: 1,
        x,
        y,
        button: Some(PointerButton::Primary),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        modifiers: KeyModifiers::default(),
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

#[test]
fn toggle_text_vertical_action_flips_layer_and_binding() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    invoke(&mut app, "add_text_layer", None);
    let selected_id = app.selected_layer_id.clone().expect("text layer selected");

    let initial = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == selected_id)
        .and_then(|l| match &l.layer_type {
            LayerType::Text { vertical, .. } => Some(*vertical),
            _ => None,
        })
        .expect("text layer present");
    assert!(!initial);

    invoke(&mut app, "toggle_text_vertical", None);
    let after_on = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == selected_id)
        .and_then(|l| match &l.layer_type {
            LayerType::Text { vertical, .. } => Some(*vertical),
            _ => None,
        })
        .unwrap();
    assert!(after_on);

    invoke(&mut app, "toggle_text_vertical", None);
    let after_off = app
        .project_model
        .active_composition()
        .layers
        .iter()
        .find(|l| l.id == selected_id)
        .and_then(|l| match &l.layer_type {
            LayerType::Text { vertical, .. } => Some(*vertical),
            _ => None,
        })
        .unwrap();
    assert!(!after_off);
}

#[test]
fn timeline_multi_clip_drag_moves_all_selected_clips_together() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;

    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 300;
    comp.layers.clear();
    let mut l1 = kagari_vfx::core::timeline::Layer::new(
        "l1".to_owned(),
        "Clip A".to_owned(),
        LayerType::Solid {
            color: [1.0, 0.0, 0.0, 1.0],
        },
        300,
    );
    l1.in_frame = 20;
    l1.out_frame = 100;
    let mut l2 = kagari_vfx::core::timeline::Layer::new(
        "l2".to_owned(),
        "Clip B".to_owned(),
        LayerType::Solid {
            color: [0.0, 1.0, 0.0, 1.0],
        },
        300,
    );
    l2.in_frame = 50;
    l2.out_frame = 140;
    comp.layers.push(l1);
    comp.layers.push(l2);

    app.selected_layer_id = Some("l1".to_owned());
    app.align_selected_layer_ids = ["l1".to_owned(), "l2".to_owned()].into_iter().collect();

    // Midpoint of l1 ([20..100] over 300 frames on 600px width -> x = 120.0), row 0 -> y = 30.0.
    let start_x = 120.0;
    assert!(app.handle_timeline_canvas_pointer(mouse_event(
        CanvasPointerPhase::Down,
        start_x,
        30.0
    )));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(
        CanvasPointerPhase::Moved,
        start_x + 60.0,
        30.0,
    )));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(
        CanvasPointerPhase::Up,
        start_x + 60.0,
        30.0,
    )));

    let comp = app.project_model.active_composition();
    let shifted_1 = &comp.layers[0];
    let shifted_2 = &comp.layers[1];
    let delta1 = shifted_1.in_frame as i32 - 20;
    let delta2 = shifted_2.in_frame as i32 - 50;
    assert!(delta1 > 10, "expected positive shift, got {delta1}");
    assert_eq!(delta1, delta2, "both selected clips must shift equally");
    assert_eq!(shifted_1.out_frame - shifted_1.in_frame, 80);
    assert_eq!(shifted_2.out_frame - shifted_2.in_frame, 90);
}

#[test]
fn precompose_selected_layers_and_ctrl_shift_d_and_m_shortcuts() {
    use ame_ui::app::App;

    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 200;
    comp.layers.clear();
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "p1".to_owned(),
        "Layer One".to_owned(),
        LayerType::Solid {
            color: [1.0, 0.2, 0.2, 1.0],
        },
        200,
    ));
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "p2".to_owned(),
        "Layer Two".to_owned(),
        LayerType::Solid {
            color: [0.2, 1.0, 0.2, 1.0],
        },
        200,
    ));

    // Ctrl+Shift+D splits selected layer at playhead
    app.selected_layer_id = Some("p1".to_owned());
    app.current_frame = 50;
    app.on_shortcut(
        "d",
        KeyModifiers {
            control: true,
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(app.project_model.active_composition().layers.len(), 3);
    assert_eq!(
        app.project_model.active_composition().layers[0].out_frame,
        49
    );
    assert_eq!(
        app.project_model.active_composition().layers[1].in_frame,
        50
    );

    // M key adds a timeline marker at current_frame
    app.on_shortcut("m", KeyModifiers::default());
    assert!(app
        .project_model
        .active_composition()
        .markers
        .iter()
        .any(|m| m.frame == 50));

    // Pre-compose 2 selected layers into a sub-composition
    let split_id = app.project_model.active_composition().layers[1].id.clone();
    app.selected_layer_id = Some("p1".to_owned());
    app.align_selected_layer_ids = ["p1".to_owned(), split_id].into_iter().collect();
    invoke(&mut app, "precompose_selected_layers", None);

    let active = app.project_model.active_composition();
    assert_eq!(
        active.layers.len(),
        2,
        "p1 + split_id collapsed into 1 PreComp + p2"
    );
    assert_eq!(active.sub_compositions.len(), 1);
    assert_eq!(active.sub_compositions[0].layers.len(), 2);
    assert!(matches!(
        active.layers[0].layer_type,
        LayerType::PreComp { .. }
    ));

    // Enter the nested sub-composition, verify inner layers & breadcrumb, then exit back
    app.selected_layer_id = Some(active.layers[0].id.clone());
    invoke(&mut app, "open_selected_precomp", None);
    assert!(app.project_model.is_in_sub_composition());
    assert_eq!(app.project_model.active_composition().layers.len(), 2);
    assert!(app
        .project_model
        .active_composition_breadcrumb()
        .contains("プリコンポ"));

    invoke(&mut app, "exit_sub_composition", None);
    assert!(!app.project_model.is_in_sub_composition());
    assert_eq!(app.project_model.active_composition().layers.len(), 2);

    // Undo restores original layers
    invoke(&mut app, "undo_project", None);
    assert_eq!(app.project_model.active_composition().layers.len(), 3);
    assert!(app
        .project_model
        .active_composition()
        .sub_compositions
        .is_empty());
}

#[test]
fn layer_gizmo_dimensions_reflects_vertical_text_and_freeform_bezier_bounds() {
    let comp = kagari_vfx::core::timeline::Composition::new(
        "c".to_owned(),
        "C".to_owned(),
        1920,
        1080,
        30,
        120,
    );
    let vert_text = kagari_vfx::core::timeline::Layer::new(
        "vt".to_owned(),
        "Vert".to_owned(),
        LayerType::Text {
            text: "ABCD".to_owned(),
            font_size: 48,
            color: [1.0; 4],
            font_family: "Inter".to_owned(),
            tracking: 0.0,
            leading: 1.2,
            align: 0,
            stroke_color: [0.0; 4],
            stroke_width: 0.0,
            text_on_path: false,
            vertical: true,
        },
        120,
    );
    let ((vw, vh), v_centered) = layer_gizmo_dimensions(&comp, &vert_text, 0);
    assert!(!v_centered);
    assert!(
        vh > vw * 2.0,
        "vertical text gizmo should be tall: {vw}x{vh}"
    );

    let bez = kagari_vfx::core::timeline::Layer::new(
        "bz".to_owned(),
        "Bez".to_owned(),
        LayerType::Shape {
            shape_type: kagari_vfx::core::timeline::ShapeType::FreeformBezier {
                points: vec![[-150.0, -40.0], [250.0, -40.0], [250.0, 90.0]],
                tangents: vec![
                    ([0.0, 0.0], [0.0, 0.0]),
                    ([0.0, 0.0], [0.0, 0.0]),
                    ([0.0, 0.0], [0.0, 0.0]),
                ],
                closed: true,
            },
            color: [1.0; 4],
            stroke_color: [0.0; 4],
            stroke_width: 0.0,
            fill_type: Default::default(),
            extrusion_depth: 0.0,
            bevel_depth: 0.0,
        },
        120,
    );
    let ((bw, bh), b_centered) = layer_gizmo_dimensions(&comp, &bez, 0);
    assert!(b_centered);
    assert!((bw - 400.0).abs() < 1e-3);
    assert!((bh - 130.0).abs() < 1e-3);
}

#[test]
fn multi_selected_duplicate_split_and_precomp_double_click() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;

    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 200;
    comp.layers.clear();
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "m1".to_owned(),
        "One".to_owned(),
        LayerType::Solid { color: [1.0; 4] },
        200,
    ));
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "m2".to_owned(),
        "Two".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        200,
    ));

    app.selected_layer_id = Some("m1".to_owned());
    app.align_selected_layer_ids = ["m1".to_owned(), "m2".to_owned()].into_iter().collect();

    // Multi-duplicate: 2 -> 4 layers
    invoke(&mut app, "duplicate_selected_layer", None);
    assert_eq!(app.project_model.active_composition().layers.len(), 4);
    assert_eq!(app.align_selected_layer_ids.len(), 2);

    // Multi-split at frame 60: 4 -> 6 layers
    app.current_frame = 60;
    invoke(&mut app, "split_selected_layer_at_playhead", None);
    assert_eq!(app.project_model.active_composition().layers.len(), 6);

    // Pre-compose and double-click the PreComp row in timeline_canvas
    app.align_selected_layer_ids = ["m1".to_owned()].into_iter().collect();
    invoke(&mut app, "precompose_selected_layers", None);
    assert!(!app.project_model.is_in_sub_composition());

    let mut dbl = mouse_event(CanvasPointerPhase::Down, 100.0, 30.0);
    dbl.click_count = 2;
    assert!(app.handle_timeline_canvas_pointer(dbl));
    assert!(
        app.project_model.is_in_sub_composition(),
        "double-clicking PreComp clip should enter sub-composition"
    );
}

#[test]
fn multi_copy_paste_trim_and_multi_keyframe_retime() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;

    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 300;
    comp.layers.clear();
    let mut l1 = kagari_vfx::core::timeline::Layer::new(
        "k1".to_owned(),
        "A".to_owned(),
        LayerType::Solid { color: [1.0; 4] },
        300,
    );
    l1.transform.opacity = kagari_vfx::core::timeline::Animatable::new_animated(vec![
        kagari_vfx::core::keyframe::Keyframe::new(
            30,
            0.0,
            kagari_vfx::core::keyframe::InterpolationType::Linear,
        ),
        kagari_vfx::core::keyframe::Keyframe::new(
            60,
            100.0,
            kagari_vfx::core::keyframe::InterpolationType::Linear,
        ),
    ]);
    let l2 = kagari_vfx::core::timeline::Layer::new(
        "k2".to_owned(),
        "B".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        300,
    );
    comp.layers.push(l1);
    comp.layers.push(l2);

    // Multi copy & paste: 2 -> 4 layers
    app.selected_layer_id = Some("k1".to_owned());
    app.align_selected_layer_ids = ["k1".to_owned(), "k2".to_owned()].into_iter().collect();
    assert!(app.copy_selected_layer());
    assert!(app.paste_copied_layer());
    assert_eq!(app.project_model.active_composition().layers.len(), 4);
    assert_eq!(app.align_selected_layer_ids.len(), 2);

    // Multi [/] trim to playhead
    app.current_frame = 25;
    invoke(&mut app, "set_selected_layer_in_to_playhead", None);
    let pasted_ids: Vec<String> = app.align_selected_layer_ids.iter().cloned().collect();
    for id in &pasted_ids {
        let l = app
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|l| &l.id == id)
            .unwrap();
        assert_eq!(l.in_frame, 25);
    }

    // Shift+click select two keyframes on k1 (frames 30 and 60) and drag frame 30 -> 45
    // On 600px / 300 frames: frame 30 -> x = 60.0, frame 60 -> x = 120.0; row 0 -> y = 36.0 (row_center_y).
    let mut shift_click = mouse_event(CanvasPointerPhase::Down, 60.0, 36.0);
    shift_click.modifiers.shift = true;
    assert!(app.handle_timeline_canvas_pointer(shift_click));
    app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 60.0, 36.0));

    let mut shift_click2 = mouse_event(CanvasPointerPhase::Down, 120.0, 36.0);
    shift_click2.modifiers.shift = true;
    assert!(app.handle_timeline_canvas_pointer(shift_click2));
    app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 120.0, 36.0));
    assert_eq!(app.selected_keyframe_frames.len(), 2);

    // Drag from frame 30 (x=60.0) by +30px (+15 frames) -> frames become 45 and 75
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Down, 60.0, 36.0,)));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Moved, 90.0, 36.0,)));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 90.0, 36.0,)));

    let kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    let frames: Vec<u32> = kfs.iter().map(|k| k.frame).collect();
    assert_eq!(frames, vec![45, 75]);

    // F9 (ease_selected_layer) eases only the selected keyframes (45, 75)
    invoke(&mut app, "ease_selected_layer", None);
    let eased_kfs = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert!(eased_kfs.iter().all(|k| matches!(
        k.interpolation,
        kagari_vfx::core::keyframe::InterpolationType::Bezier { .. }
    )));

    // Delete key deletes only the selected keyframe (45) without deleting the layer
    app.selected_keyframe_frames.clear();
    app.selected_keyframe_frames.insert(("k1".to_owned(), 45));
    app.on_shortcut("Delete", KeyModifiers::default());
    assert_eq!(app.project_model.active_composition().layers.len(), 4);
    let rem: Vec<u32> = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap()
        .iter()
        .map(|k| k.frame)
        .collect();
    assert_eq!(rem, vec![75]);
}

#[test]
fn timeline_marquee_box_selects_keyframes_or_clips() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;

    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 300;
    comp.layers.clear();
    let mut l1 = kagari_vfx::core::timeline::Layer::new(
        "mq1".to_owned(),
        "M1".to_owned(),
        LayerType::Solid { color: [1.0; 4] },
        300,
    );
    l1.transform.opacity = kagari_vfx::core::timeline::Animatable::new_animated(vec![
        kagari_vfx::core::keyframe::Keyframe::new(
            40,
            0.0,
            kagari_vfx::core::keyframe::InterpolationType::Linear,
        ),
        kagari_vfx::core::keyframe::Keyframe::new(
            80,
            100.0,
            kagari_vfx::core::keyframe::InterpolationType::Linear,
        ),
    ]);
    let mut l2 = kagari_vfx::core::timeline::Layer::new(
        "mq2".to_owned(),
        "M2".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        300,
    );
    l2.in_frame = 100;
    l2.out_frame = 200;
    comp.layers.push(l1);
    comp.layers.push(l2);

    // Shift+drag marquee over frames 35..90 (x = 70..180) on row 0 (y = 25..48) -> selects 2 keyframes!
    let mut down = mouse_event(CanvasPointerPhase::Down, 70.0, 25.0);
    down.modifiers.shift = true;
    // Click outside clip? l1 spans [0..300], so start marquee at empty row 2 (y = 90) and drag up to y = 25!
    down.y = 90.0;
    assert!(app.handle_timeline_canvas_pointer(down));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(
        CanvasPointerPhase::Moved,
        180.0,
        25.0,
    )));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 180.0, 25.0,)));
    assert_eq!(app.selected_keyframe_frames.len(), 2);

    // Marquee over row 1 clip (y = 90 -> 55, x = 220..300) without keyframes -> selects mq2!
    app.selected_keyframe_frames.clear();
    let mut down2 = mouse_event(CanvasPointerPhase::Down, 220.0, 90.0);
    down2.modifiers.shift = true;
    assert!(app.handle_timeline_canvas_pointer(down2));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(
        CanvasPointerPhase::Moved,
        300.0,
        55.0,
    )));
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 300.0, 55.0,)));
    assert!(app.align_selected_layer_ids.contains("mq2"));
}

#[test]
fn ctrl_a_escape_and_bulk_visibility_lock_toggles() {
    use ame_ui::app::App;

    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    let comp = app.project_model.active_composition_mut();
    comp.layers.clear();
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "b1".to_owned(),
        "B1".to_owned(),
        LayerType::Solid { color: [1.0; 4] },
        100,
    ));
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "b2".to_owned(),
        "B2".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        100,
    ));

    // Ctrl+A selects all layers
    app.on_shortcut(
        "a",
        KeyModifiers {
            control: true,
            ..Default::default()
        },
    );
    assert_eq!(app.align_selected_layer_ids.len(), 2);

    // Bulk toggle visibility & lock on b1 affects both b1 and b2
    invoke(
        &mut app,
        "toggle_layer_visibility",
        Some(ActionValue::Text("b1".to_owned())),
    );
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| !l.visible));

    invoke(
        &mut app,
        "toggle_layer_lock",
        Some(ActionValue::Text("b1".to_owned())),
    );
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| l.locked));

    // Escape clears multi-selection
    app.on_shortcut("Escape", KeyModifiers::default());
    assert!(app.align_selected_layer_ids.is_empty());
}

#[test]
fn select_h265_ten_bit_export_codec_updates_index_and_mp4_extension() {
    let mut app = KagariStudio::new().unwrap();
    app.video_output_path = "/tmp/kagari_out.mov".to_owned();
    invoke(
        &mut app,
        "select_video_export_codec",
        Some(ActionValue::Text("H.265 10-bit · MP4".to_owned())),
    );
    assert_eq!(app.video_export_codec_idx, 4);
    assert!(app.video_output_path.ends_with(".mp4"));
}

#[test]
fn bulk_solo_mute_and_prev_next_marker_navigation() {
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 200;
    comp.layers.clear();
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "s1".to_owned(),
        "S1".to_owned(),
        LayerType::Solid { color: [1.0; 4] },
        200,
    ));
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "s2".to_owned(),
        "S2".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        200,
    ));
    comp.markers = vec![
        kagari_vfx::core::timeline::TimelineMarker {
            frame: 20,
            label: "Intro".to_owned(),
            color: [1.0, 0.5, 0.0],
        },
        kagari_vfx::core::timeline::TimelineMarker {
            frame: 90,
            label: "Drop".to_owned(),
            color: [1.0, 0.5, 0.0],
        },
    ];

    // Bulk solo & audio mute across selected layers
    app.align_selected_layer_ids = ["s1".to_owned(), "s2".to_owned()].into_iter().collect();
    invoke(
        &mut app,
        "toggle_layer_solo",
        Some(ActionValue::Text("s1".to_owned())),
    );
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| l.solo));

    invoke(
        &mut app,
        "toggle_audio_mute",
        Some(ActionValue::Text("s1".to_owned())),
    );
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .all(|l| l.audio_muted));

    // Next / prev marker jump
    app.current_frame = 0;
    invoke(&mut app, "next_timeline_marker", None);
    assert_eq!(app.current_frame, 20);
    invoke(&mut app, "next_timeline_marker", None);
    assert_eq!(app.current_frame, 90);
    invoke(&mut app, "prev_timeline_marker", None);
    assert_eq!(app.current_frame, 20);
}

#[test]
fn text_path_toggle_creates_one_editable_non_clipping_guide() {
    use kagari_vfx::core::mask::MaskMode;
    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    invoke(&mut app, "add_text_layer", None);
    let revision = app.preview_revision;
    invoke(&mut app, "toggle_text_on_path", None);
    let layer = &app.project_model.active_composition().layers[0];
    assert!(app.preview_revision > revision);
    assert!(matches!(
        layer.layer_type,
        LayerType::Text {
            text_on_path: true,
            ..
        }
    ));
    assert_eq!(layer.masks.len(), 1);
    let guide = &layer.masks[0];
    assert_eq!(guide.mode, MaskMode::None);
    assert!(!guide.path.is_closed);
    assert!(guide.path.to_polygon(0, 12).len() > 2);
    assert_eq!(app.selected_mask_id.as_ref(), Some(&guide.id));
    let saved = serde_json::to_vec(guide).unwrap();
    app.undo_project();
    assert!(app.project_model.active_composition().layers[0]
        .masks
        .is_empty());
    app.redo_project();
    assert_eq!(
        serde_json::to_vec(&app.project_model.active_composition().layers[0].masks[0]).unwrap(),
        saved
    );
    invoke(&mut app, "toggle_text_on_path", None);
    assert!(matches!(
        app.project_model.active_composition().layers[0].layer_type,
        LayerType::Text {
            text_on_path: false,
            ..
        }
    ));
    invoke(&mut app, "toggle_text_on_path", None);
    let layer = &mut app.project_model.active_composition_mut().layers[0];
    assert_eq!(layer.masks.len(), 1);
    assert_eq!(serde_json::to_vec(&layer.masks[0]).unwrap(), saved);
    layer.locked = true;
    let revision = app.preview_revision;
    invoke(&mut app, "toggle_text_on_path", None);
    assert_eq!(app.preview_revision, revision);
}

#[test]
fn switching_layers_by_pointer_drops_hidden_keyframe_selection() {
    use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
    use kagari_vfx::core::property::Animatable;

    let mut app = KagariStudio::new().unwrap();
    app.screen = Screen::Editor;
    app.timeline_width = 600.0;
    app.timeline_vertical_scroll = 0.0;
    app.timeline_zoom = 1.0;
    let comp = app.project_model.active_composition_mut();
    comp.duration_frames = 300;
    comp.layers.clear();
    let mut first = kagari_vfx::core::timeline::Layer::new(
        "s1".to_owned(),
        "A".to_owned(),
        LayerType::Solid { color: [1.0; 4] },
        300,
    );
    first.transform.opacity = Animatable::new_animated(vec![
        Keyframe::new(30, 0.0, InterpolationType::Linear),
        Keyframe::new(60, 100.0, InterpolationType::Linear),
    ]);
    comp.layers.push(first);
    comp.layers.push(kagari_vfx::core::timeline::Layer::new(
        "s2".to_owned(),
        "B".to_owned(),
        LayerType::Solid { color: [0.5; 4] },
        300,
    ));

    app.selected_layer_id = Some("s1".to_owned());
    // Frame 30 on the first layer row (row center y = 22 + 14).
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Down, 60.0, 36.0)));
    app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 60.0, 36.0));
    assert_eq!(
        app.selected_keyframe_frames,
        [("s1".to_owned(), 30)].into_iter().collect()
    );

    // Plain click on the second layer row, away from any key. It must not leave
    // the first layer's key selected for F9/Delete/graph-preview edits.
    assert!(app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Down, 300.0, 64.0)));
    app.handle_timeline_canvas_pointer(mouse_event(CanvasPointerPhase::Up, 300.0, 64.0));
    assert_eq!(app.selected_layer_id.as_deref(), Some("s2"));
    assert!(app.selected_keyframe_frames.is_empty());

    invoke(&mut app, "ease_selected_layer", None);
    let keys = app.project_model.active_composition().layers[0]
        .transform
        .opacity
        .keyframes()
        .unwrap();
    assert!(keys
        .iter()
        .all(|key| key.interpolation == InterpolationType::Linear));
}
