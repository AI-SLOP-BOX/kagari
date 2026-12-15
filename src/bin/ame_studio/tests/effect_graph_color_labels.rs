use super::*;

#[test]
fn graph_color_parameters_use_effect_display_labels() {
    let mut app = KagariStudio::new().expect("studio app");
    app.add_shape_layer();
    app.add_effect("glow");
    let effect = &app.project_model.active_composition().layers[0].effects[0];

    let colors = effect_color_parameters(&effect.effect_type);
    assert!(
        colors.iter().any(|(id, label)| {
            id.to_ascii_lowercase().contains("color")
                && (label == "グロー色" || label == "Glow Color")
        }),
        "unexpected graph color labels: {colors:?}"
    );
}
