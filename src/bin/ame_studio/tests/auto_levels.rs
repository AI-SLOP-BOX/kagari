use super::*;
use kagari_vfx::core::timeline::{Animatable, Layer, LayerType};

const LEVELS_LAYER_ID: &str = "kagari_auto_levels";

fn solid_app(color: [f32; 4]) -> KagariStudio {
    let mut app = KagariStudio::new().expect("studio");
    app.background_render = false;
    app.load_demo_vfx_scene();
    let mut comp = app.project_model.active_composition().clone();
    for layer in &mut comp.layers {
        layer.visible = false;
    }
    let mut solid = Layer::new(
        "test_solid".into(),
        "test".into(),
        LayerType::Solid { color },
        comp.duration_frames,
    );
    solid.transform.position =
        Animatable::new_constant([comp.width as f32 * 0.5, comp.height as f32 * 0.5]);
    solid.transform.scale = Animatable::new_constant([100.0, 100.0]);
    comp.layers.push(solid);
    app.project_model.active_composition_mut().layers = comp.layers;
    app.mark_project_changed();
    app
}

fn render_stats(app: &KagariStudio) -> (f64, f64, f64) {
    let comp = app.project_model.active_composition().clone();
    let rgba = kagari_vfx::core::software_renderer::render_frame_to_pixels(
        &comp,
        app.current_frame,
        160,
        90,
        0.0,
        0,
    );
    let npx = (rgba.len() / 4).max(1) as f64;
    let luma = rgba
        .chunks_exact(4)
        .map(|p| 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
        .sum::<f64>()
        / npx;
    let clipped = rgba
        .chunks_exact(4)
        .filter(|p| p[0] >= 250 && p[1] >= 250 && p[2] >= 250)
        .count() as f64
        / npx;
    let black = rgba
        .chunks_exact(4)
        .filter(|p| p[0] <= 4 && p[1] <= 4 && p[2] <= 4)
        .count() as f64
        / npx;
    (luma, clipped, black)
}

#[test]
fn auto_levels_brightens_underexposed_frame_in_one_undo() {
    let mut app = solid_app([0.08, 0.10, 0.14, 1.0]);
    let before = render_stats(&app);
    let count = app.project_model.active_composition().layers.len();
    let history = app.history.len();
    app.auto_levels_current_frame();
    assert_eq!(app.project_model.active_composition().layers.len(), count + 1);
    assert_eq!(app.history.len(), history + 1);
    assert_eq!(app.history.undo_action_name(), Some("自動露光"));
    let after = render_stats(&app);
    assert!(after.0 > before.0 + 12.0, "dark frame should lift: {before:?} -> {after:?}");
    assert!(after.1 < 0.02 && after.2 < 0.02, "no clipping: {after:?}");
    app.undo_project();
    assert_eq!(render_stats(&app), before);
}

#[test]
fn auto_levels_reuses_layer_and_is_gentle_on_repeat() {
    let mut app = solid_app([0.10, 0.12, 0.16, 1.0]);
    let count = app.project_model.active_composition().layers.len();
    app.auto_levels_current_frame();
    let first = render_stats(&app);
    app.auto_levels_current_frame();
    let second = render_stats(&app);
    assert_eq!(app.project_model.active_composition().layers.len(), count + 1);
    assert!(second.0 - first.0 < 10.0, "second pass should be mild: {first:?} -> {second:?}");
    assert!(second.1 < 0.02 && second.2 < 0.02);
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .any(|l| l.id == LEVELS_LAYER_ID && l.is_adjustment_layer));
}

#[test]
fn shift_e_shortcut_triggers_auto_levels() {
    let mut app = solid_app([0.08, 0.10, 0.14, 1.0]);
    let shift_only = ame_ui::event::KeyModifiers {
        shift: true,
        ..Default::default()
    };
    assert!(app.handle_global_key("E", shift_only));
    assert!(app
        .project_model
        .active_composition()
        .layers
        .iter()
        .any(|l| l.id == LEVELS_LAYER_ID));
}
