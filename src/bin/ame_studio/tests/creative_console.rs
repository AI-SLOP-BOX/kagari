use super::*;

fn demo_app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    app
}

fn pill_center(app: &KagariStudio, id: &str) -> Option<[f64; 2]> {
    app.creative_console_rects()
        .into_iter()
        .find(|(pid, _)| *pid == id)
        .map(|(_, r)| [(r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5])
}

#[test]
fn console_pills_reflect_creative_state() {
    let mut app = demo_app();
    app.creative_console_area = Some([0.0, 0.0, 1200.0, 800.0]);
    let ids: Vec<&str> = app
        .creative_console_rects()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(
        ids,
        vec![
            "variation_cycle",
            "look_cycle",
            "auto_levels_current_frame",
            "flip_compare",
            "reference_compare"
        ]
    );
    // 初期状態では何も適用されていない
    for (id, r) in app.creative_console_rects() {
        assert!(r[2] > r[0] && r[3] > r[1], "pill {id} must have size");
    }

    app.cycle_variation();
    app.cycle_look();
    app.auto_levels_current_frame();
    assert_eq!(app.variation_state.index, 1);
    assert!(app.look_index > 0);

    let variation_label = app
        .creative_console_pills()
        .into_iter()
        .find(|p| p.id == "variation_cycle")
        .expect("variation pill")
        .label;
    assert!(variation_label.contains('1'), "label {variation_label}");

    assert!(app.pin_reference_frame());
    app.cycle_variation(); // flip 用の記憶を作り直す
    assert!(app.toggle_flip_compare());
    let actives: Vec<(&str, bool)> = app
        .creative_console_pills()
        .into_iter()
        .map(|p| (p.id, p.active))
        .collect();
    for (id, active) in &actives {
        assert!(active, "pill {id} should be active after edits");
    }
}

#[test]
fn console_click_dispatches_actions_from_stored_area() {
    let mut app = demo_app();
    app.current_frame = 60;
    app.creative_console_area = Some([0.0, 0.0, 1200.0, 800.0]);
    let center = pill_center(&app, "variation_cycle").expect("variation rect");
    assert!(app.handle_creative_console_click(center[0], center[1]));
    assert_eq!(app.variation_state.index, 1, "one click = one variation");

    let center = pill_center(&app, "look_cycle").expect("look rect");
    assert!(app.handle_creative_console_click(center[0], center[1]));
    assert!(app.look_index > 0, "one click = one look");

    let center = pill_center(&app, "flip_compare").expect("flip rect");
    assert!(app.handle_creative_console_click(center[0], center[1]));
    assert!(app.flip_show_before, "flip memory captured by variation");

    let center = pill_center(&app, "reference_compare").expect("ref rect");
    assert!(app.handle_creative_console_click(center[0], center[1]));
    assert!(app.reference_compare_enabled && app.reference_frame.is_some());
}

#[test]
fn console_click_outside_pills_is_noop() {
    let mut app = demo_app();
    app.creative_console_area = Some([0.0, 0.0, 1200.0, 800.0]);
    // ピル行は下端。上部のクリックはビューポート操作に委ねる。
    assert!(!app.handle_creative_console_click(600.0, 100.0));
    assert!(!app.handle_creative_console_click(600.0, 760.0 + 40.0));
}

#[test]
fn console_hidden_until_drawn() {
    let mut app = demo_app();
    assert!(app.creative_console_rects().is_empty());
    assert!(!app.handle_creative_console_click(100.0, 780.0));
    app.creative_console_area = None;
    assert!(!app.handle_creative_console_click(100.0, 780.0));
}

#[test]
fn console_pills_fit_narrow_viewports_or_hide() {
    let mut app = demo_app();
    app.creative_console_area = Some([0.0, 0.0, 400.0, 300.0]);
    let rects = app.creative_console_rects();
    // 幅 400 では 5 ピルが入るか、描画側が非表示にするかのどちらか
    if !rects.is_empty() {
        let last = rects.last().expect("rect").1;
        assert!(last[2] <= 400.0 - 6.0, "pills must fit: right={}", last[2]);
    }
    app.creative_console_area = Some([0.0, 0.0, 200.0, 120.0]);
    // 描画は走らないが rects は area から計算されるため、ヒット判定のみ確認
    assert!(!app.handle_creative_console_click(100.0, 118.0));
}
