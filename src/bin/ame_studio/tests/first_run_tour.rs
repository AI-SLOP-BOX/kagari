use super::*;

fn demo_app() -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    app.tour_seen = false;
    app
}

#[test]
fn tour_walkthrough_with_real_actions_completes() {
    let mut app = demo_app();
    app.start_first_run_tour();
    assert!(app.tour_active);
    assert_eq!(app.tour_step, 0);
    assert_eq!(
        app.ui.state("tour_active"),
        Some(&Value::Bool(true))
    );

    // 順序どおりに手を動かすと 5 ステップで完走する
    app.cycle_variation();
    assert_eq!(app.tour_step, 1);
    app.cycle_look();
    assert_eq!(app.tour_step, 2);
    assert!(app.toggle_flip_compare());
    assert_eq!(app.tour_step, 3);
    app.auto_levels_current_frame();
    assert_eq!(app.tour_step, 4);
    assert!(app.tour_seen, "completion marks the tour as seen");
    assert!(app.tour_active, "banner stays for the congrats step");
    assert_eq!(app.ui.state("tour_step"), Some(&Value::Int(4)));
}

#[test]
fn tour_ignores_wrong_action_order() {
    let mut app = demo_app();
    app.start_first_run_tour();
    // 順序が違う間は進まない
    app.cycle_look();
    assert_eq!(app.tour_step, 0, "look before variation must not advance");
    app.cycle_variation();
    assert_eq!(app.tour_step, 1, "correct order still advances");
    // ルックを飛ばして露光・直前を押しても進まない
    app.auto_levels_current_frame();
    assert_eq!(app.tour_step, 1);
    assert!(app.toggle_flip_compare());
    assert_eq!(app.tour_step, 1);
    app.cycle_look();
    assert_eq!(app.tour_step, 2);
    app.auto_levels_current_frame();
    assert_eq!(app.tour_step, 2);
    assert!(app.toggle_flip_compare());
    assert_eq!(app.tour_step, 3);
    app.auto_levels_current_frame();
    assert_eq!(app.tour_step, 4);
}

#[test]
fn tour_skip_and_escape_close_it() {
    let mut app = demo_app();
    assert!(!app.skip_tour(), "skip without an active tour is a noop");
    app.start_first_run_tour();
    assert!(app.skip_tour());
    assert!(!app.tour_active);
    assert!(app.tour_seen);

    app.tour_seen = false;
    app.start_first_run_tour();
    let no_mods = ame_ui::event::KeyModifiers::default();
    assert!(app.handle_global_key("escape", no_mods));
    assert!(!app.tour_active, "escape closes the tour before selection");
    assert!(app.tour_seen);
}

#[test]
fn engine_hub_tour_actions_dispatch() {
    let mut app = demo_app();
    assert!(app.handle_engine_hub_action("tour_start"));
    assert!(app.tour_active);
    assert!(app.handle_engine_hub_action("tour_skip"));
    assert!(!app.tour_active);
}

#[test]
fn tour_prepares_demo_scene_when_composition_is_empty() {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    let had_layers = !app.project_model.active_composition().layers.is_empty();
    if had_layers {
        app.project_model.active_composition_mut().layers.clear();
    }
    app.start_first_run_tour();
    assert!(
        !app.project_model.active_composition().layers.is_empty(),
        "tour must set up a playable scene"
    );
    assert!(app.tour_active);
}

#[test]
fn showcase_load_auto_starts_tour_once() {
    let mut app = demo_app();
    app.tour_seen = false;
    assert!(app.handle_engine_hub_action("load_demo_vfx_scene"));
    assert!(app.tour_active, "showcase load starts the tour");
    assert!(app.tour_seen);
    // 2 回目の読み込みでは再開しない (完了/スキップ済み)
    app.skip_tour();
    app.tour_seen = true;
    assert!(app.handle_engine_hub_action("load_demo_vfx_scene"));
    assert!(!app.tour_active);
}
