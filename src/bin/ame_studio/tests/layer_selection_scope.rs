use super::*;
use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;

fn keyed_opacity(layer: &mut kagari_vfx::core::timeline::Layer) {
    layer.transform.opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(10, 100.0, InterpolationType::Linear),
    ]);
}

fn assert_still_linear(layer: &kagari_vfx::core::timeline::Layer) {
    assert!(layer
        .transform
        .opacity
        .keyframes()
        .expect("opacity keys")
        .iter()
        .all(|key| key.interpolation == InterpolationType::Linear));
}

#[test]
fn creating_a_layer_clears_keyframes_selected_on_the_previous_layer() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let old_id = app.selected_layer_id.clone().expect("selected shape");
    keyed_opacity(&mut app.project_model.active_composition_mut().layers[0]);
    app.selected_keyframe_frames.insert((old_id.clone(), 0));

    invoke(&mut app, "add_null_layer", None);
    assert_ne!(app.selected_layer_id.as_deref(), Some(old_id.as_str()));
    assert!(app.selected_keyframe_frames.is_empty());

    invoke(&mut app, "ease_selected_layer", None);
    assert_still_linear(&app.project_model.active_composition().layers[0]);
}

#[test]
fn adding_and_switching_compositions_clears_selected_keys() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    let first_layer_id = app.selected_layer_id.clone().expect("selected shape");
    keyed_opacity(&mut app.project_model.active_composition_mut().layers[0]);
    app.selected_keyframe_frames
        .insert((first_layer_id.clone(), 0));

    invoke(&mut app, "composition_add", None);
    assert_eq!(app.project_model.compositions.len(), 2);
    assert!(app.selected_keyframe_frames.is_empty());
    assert!(app.selected_layer_id.is_none());

    invoke(&mut app, "add_null_layer", None);
    let second_layer_id = app.selected_layer_id.clone().expect("selected null");
    keyed_opacity(&mut app.project_model.active_composition_mut().layers[0]);
    app.selected_keyframe_frames
        .insert((second_layer_id.clone(), 0));

    invoke(&mut app, "composition_previous", None);
    assert_eq!(app.project_model.active_composition_idx, 0);
    assert!(app.selected_keyframe_frames.is_empty());
    assert_eq!(
        app.selected_layer_id.as_deref(),
        Some(first_layer_id.as_str())
    );

    // F9 now eases the visible layer in composition 0. The keys on the
    // previously selected layer in composition 1 must remain untouched.
    let before = serde_json::to_vec(&app.project_model.compositions[1].layers[0]).unwrap();
    invoke(&mut app, "ease_selected_layer", None);
    let after = serde_json::to_vec(&app.project_model.compositions[1].layers[0]).unwrap();
    assert_eq!(before, after);
    assert_still_linear(&app.project_model.compositions[1].layers[0]);
}
