use super::*;

use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::timeline::{Composition, ProjectItem, ProjectItemType, SceneObjectRef};
use kagari_vfx::core::timeline::{LayerType, PrecompAttributesMode};

/// Gap-matrix slice 3 acceptance: a UI-authored 3D project (imported OBJ model,
/// scene camera, scene light, animated camera) survives save/reopen and renders
/// identically at top level and through a nested PreComp.
#[test]
fn ui_authored_3d_project_save_reopen_and_nested_render() {
    let mut app = KagariStudio::new().unwrap();

    // ── 1. Author the scene through studio paths ──────────────────────────
    let obj_path = std::env::temp_dir().join("kagari_3d_e2e_model.obj");
    std::fs::write(
        &obj_path,
        "v -60.0 -60.0 0.0\nv 60.0 -60.0 0.0\nv 0.0 60.0 0.0\nf 1 2 3\n",
    )
    .expect("write e2e obj");

    let asset_id = "e2e_model_asset".to_owned();
    app.project_model.assets.push(ProjectItem::new(
        asset_id.clone(),
        "E2E Model".to_owned(),
        ProjectItemType::Model3D {
            path: obj_path.to_string_lossy().into_owned(),
        },
    ));
    app.place_project_asset(&asset_id, false);
    assert!(
        app.project_model
            .active_composition()
            .layers
            .iter()
            .any(|l| matches!(l.layer_type, LayerType::Model3D { .. })),
        "placing the 3D asset must create a Model3D layer"
    );

    app.add_scene_camera();
    app.add_scene_light();
    {
        // Bring the added light next to the model and boost the material so the
        // authored scene is clearly lit (defaults are production-soft).
        let comp = app.project_model.active_composition_mut();
        if let Some(light) = comp.lights.last_mut() {
            light.position = Animatable::new_constant([960.0, 540.0, -150.0]);
            light.falloff = 0.0;
            light.intensity = 200.0;
        }
        if let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| matches!(l.scene_object, Some(SceneObjectRef::Light { .. })))
        {
            layer.transform_3d.position = Animatable::new_constant([960.0, 540.0, -150.0]);
        }
        if let Some(layer) = comp
            .layers
            .iter_mut()
            .find(|l| matches!(l.layer_type, LayerType::Model3D { .. }))
        {
            layer.material.emission = 0.35;
        }
    }

    let comp = app.project_model.active_composition();
    assert_eq!(comp.cameras.len(), 1, "scene camera must be registered");
    assert!(
        comp.lights.len() >= 2,
        "scene light must be registered (a default key light already exists)"
    );
    assert!(
        comp.layers
            .iter()
            .any(|l| matches!(l.scene_object, Some(SceneObjectRef::Camera { .. }))),
        "camera timeline row must be linked"
    );
    assert!(
        comp.layers
            .iter()
            .any(|l| matches!(l.scene_object, Some(SceneObjectRef::Light { .. }))),
        "light timeline row must be linked"
    );

    // ── 2. Animate the camera through its linked timeline row ─────────────
    let camera_layer_id = comp
        .layers
        .iter()
        .find(|l| matches!(l.scene_object, Some(SceneObjectRef::Camera { .. })))
        .map(|l| l.id.clone())
        .expect("camera layer id");
    let comp = app.project_model.active_composition_mut();
    if let Some(camera_layer) = comp.layers.iter_mut().find(|l| l.id == camera_layer_id) {
        camera_layer.transform_3d.position = Animatable::new_animated(vec![
            Keyframe::new(0, [0.0, 0.0, -400.0], InterpolationType::Linear),
            Keyframe::new(30, [0.0, 0.0, -300.0], InterpolationType::Linear),
        ]);
    }
    let comp = app.project_model.active_composition();

    // ── 3. Render the top-level composition (software reference) ──────────
    let render = |comp: &Composition, frame: u32| {
        kagari_vfx::core::software_renderer::render_frame_to_pixels(comp, frame, 160, 120, 0.0, 0)
    };
    let top_before = render(comp, 0);
    let top_moved = render(comp, 30);
    assert_eq!(top_before.len(), 160 * 120 * 4);
    let model_visible = |pixels: &[u8]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 40 && p[1] > 40)
    };
    assert!(
        model_visible(&top_before),
        "the authored OBJ model must be visible in the top-level render"
    );
    assert_ne!(
        top_before, top_moved,
        "the animated camera must change the rendered frame"
    );

    // ── 4. Precompose the model into a nested composition and render it ───
    let mut precomp_ids: Vec<String> = Vec::new();
    precomp_ids.extend(
        comp.layers
            .iter()
            .find(|l| matches!(l.layer_type, LayerType::Model3D { .. }))
            .map(|l| l.id.clone()),
    );
    precomp_ids.extend(
        comp.layers
            .iter()
            .find(|l| matches!(l.scene_object, Some(SceneObjectRef::Light { .. })))
            .map(|l| l.id.clone()),
    );
    precomp_ids.extend(
        comp.layers
            .iter()
            .find(|l| matches!(l.scene_object, Some(SceneObjectRef::Camera { .. })))
            .map(|l| l.id.clone()),
    );
    let comp = app.project_model.active_composition_mut();
    let _nested = comp
        .precompose_layers(
            &precomp_ids,
            "nested_3d".to_owned(),
            "Nested 3D".to_owned(),
            PrecompAttributesMode::MoveToNewComp,
        )
        .expect("precompose must produce the nested composition");
    let comp = app.project_model.active_composition();
    let nested_render = render(comp, 0);
    assert!(
        model_visible(&nested_render),
        "the model must stay visible through the nested PreComp render"
    );

    // ── 5. Save and reopen the project, then re-render ────────────────────
    let project_path = std::env::temp_dir().join("kagari_3d_e2e_project.json");
    let _ = std::fs::remove_file(&project_path);
    app.project_file_path = Some(project_path.clone());
    app.save_current_project();
    assert!(
        project_path.is_file(),
        "save_current_project must write the project file"
    );

    let mut reopened = KagariStudio::new().unwrap();
    reopened
        .load_project_file(&project_path, "e2e_3d")
        .expect("reopening the saved project must succeed");
    let reopened_comp = reopened.project_model.active_composition();
    let count_model_layers = |comp: &Composition| {
        comp.layers
            .iter()
            .filter(|l| matches!(l.layer_type, LayerType::Model3D { .. }))
            .count()
            + comp
                .sub_compositions
                .iter()
                .map(|sub| {
                    sub.layers
                        .iter()
                        .filter(|l| matches!(l.layer_type, LayerType::Model3D { .. }))
                        .count()
                })
                .sum::<usize>()
    };
    assert_eq!(
        count_model_layers(reopened_comp),
        1,
        "the Model3D layer must survive the save/reopen round trip (parent or nested)"
    );
    // The camera / light rows were precomposed into the nested comp, so count
    // scene objects across the parent and all nested sub-compositions.
    let mut reopened_cameras = reopened_comp.cameras.len();
    let mut reopened_lights = reopened_comp.lights.len();
    let mut camera_keyframes = 0usize;
    for layer in reopened_comp.layers.iter().chain(
        reopened_comp
            .sub_compositions
            .iter()
            .flat_map(|sub| sub.layers.iter()),
    ) {
        match layer.scene_object {
            Some(SceneObjectRef::Camera { .. }) => {
                camera_keyframes = camera_keyframes.max(
                    layer
                        .transform_3d
                        .position
                        .keyframes()
                        .map(|k| k.len())
                        .unwrap_or(0),
                );
            }
            Some(SceneObjectRef::Light { .. }) => {}
            _ => continue,
        }
    }
    for sub in &reopened_comp.sub_compositions {
        reopened_cameras += sub.cameras.len();
        reopened_lights += sub.lights.len();
    }
    assert_eq!(
        reopened_cameras, 1,
        "scene camera must survive the round trip"
    );
    // The parent keeps its default key light; the nested comp must hold
    // exactly the authored light (the moved-in placeholder is deduplicated).
    assert_eq!(reopened_comp.lights.len(), 1);
    assert_eq!(
        reopened_lights, 2,
        "the authored light must survive without placeholder duplication"
    );
    assert!(
        camera_keyframes >= 2,
        "the animated camera keyframes must survive the round trip"
    );

    let top_after = render(reopened_comp, 0);
    assert_eq!(
        nested_render, top_after,
        "the reloaded project must render the identical nested PreComp frame"
    );

    let _ = std::fs::remove_file(&obj_path);
    let _ = std::fs::remove_file(&project_path);
}

#[test]
fn material_specular_exponent_binding_synchronizes_with_selected_3d_layer() {
    let mut app = KagariStudio::new().expect("studio");
    invoke(&mut app, "back_to_editor", None);
    invoke(&mut app, "add_solid_layer", None);
    app.project_model.active_composition_mut().layers[0].is_3d = true;
    app.project_model.active_composition_mut().layers[0]
        .material
        .specular_exponent = 128.0;
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("material_specular_exponent"),
        Some(&Value::Float(128.0)),
        "the 3D material specular exponent must reach the UI binding"
    );

    invoke(
        &mut app,
        "material_specular_exponent_changed",
        Some(ActionValue::Number(16.0)),
    );
    assert_eq!(
        app.project_model.active_composition().layers[0]
            .material
            .specular_exponent,
        16.0
    );
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("material_specular_exponent"),
        Some(&Value::Float(16.0)),
        "editing the specular exponent slider must be reflected back in the UI"
    );

    app.project_model.active_composition_mut().layers[0].is_3d = false;
    app.sync_bindings().expect("sync bindings");
    assert_eq!(
        app.ui.binding("material_specular_exponent"),
        Some(&Value::Float(32.0)),
        "the default exponent stays in the valid 1..256 range when no 3D layer is selected"
    );
}
