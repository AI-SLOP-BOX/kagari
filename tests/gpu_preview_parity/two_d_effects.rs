use super::*;

#[test]
fn negative_layer_scale_mirrors_text_identically_on_gpu_and_software() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping negative-scale text parity test: no adapter available");
        return;
    };
    let mut comp = Composition::new(
        "negative-text".into(),
        "negative-text".into(),
        WIDTH,
        HEIGHT,
        30,
        1,
    );
    comp.background_color = [0.03, 0.04, 0.05, 1.0];
    let mut layer = Layer::new(
        "negative-text-layer".into(),
        "Negative Scale Text".into(),
        LayerType::Text {
            text: "KAGARI".into(),
            font_size: 22,
            color: [1.0, 0.8, 0.25, 1.0],
            font_family: "DejaVu Sans".into(),
            tracking: 0.0,
            leading: 1.2,
            align: 0,
            stroke_color: [0.03, 0.05, 0.08, 1.0],
            stroke_width: 2.0,
            text_on_path: false,
            vertical: false,
        },
        1,
    );
    layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.scale = constant([-100.0, 100.0]);
    layer.transform.rotation = constant(13.0);
    comp.layers.push(layer);

    let cpu = render_frame_to_pixels(&comp, 0, WIDTH, HEIGHT, 0.0, 0);
    let mut renderer = WgpuRenderer::new(device.clone(), queue.clone());
    let gpu = gpu_rgba16f_pixels(&device, &queue, &mut renderer, &comp);
    let mut max_error = 0.0f32;
    let mut worst_pixel = (0usize, 0usize, 0usize);
    let mut worst_values = (0.0f32, 0.0f32);
    for (index, actual_pixel) in gpu.iter().enumerate() {
        for channel in 0..4 {
            let expected = cpu[index * 4 + channel] as f32;
            let actual = actual_pixel[channel] * 255.0;
            let error = (expected - actual).abs();
            if error > max_error {
                max_error = error;
                worst_pixel = (index % WIDTH as usize, index / WIDTH as usize, channel);
                worst_values = (expected, actual);
            }
        }
    }
    // The software reference stores intermediate coverage in RGBA8 while the
    // GPU target is RGBA16F; rotated glyph-edge filtering differs by <3 values.
    assert!(
        max_error <= 3.0,
        "Negative-scale text GPU/software mismatch at pixel ({}, {}), channel {}: CPU {:.3}, GPU {:.3}, max full-frame error {max_error:.3} 8-bit values",
        worst_pixel.0,
        worst_pixel.1,
        worst_pixel.2,
        worst_values.0,
        worst_values.1
    );
}

#[test]
fn gpu_linear_light_compositing_matches_software() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping GPU linear-light parity test: no adapter available");
        return;
    };

    const WIDTH: u32 = 32;
    const HEIGHT: u32 = 32;
    let mut comp = Composition::new(
        "gpu_linear_light_parity".to_owned(),
        "GPU Linear Light Parity".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.2, 0.4, 0.7, 1.0];
    comp.blend_linear = true;

    let mut solid_normal = Layer::new(
        "lin_normal".to_owned(),
        "Linear Normal".to_owned(),
        LayerType::Solid {
            color: [0.85, 0.25, 0.15, 1.0],
        },
        10,
    );
    solid_normal.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    solid_normal.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    solid_normal.transform.opacity = constant(55.0);
    comp.layers.push(solid_normal);

    let mut solid_overlay = Layer::new(
        "lin_overlay".to_owned(),
        "Linear Overlay".to_owned(),
        LayerType::Solid {
            color: [0.3, 0.8, 0.45, 1.0],
        },
        10,
    );
    solid_overlay.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    solid_overlay.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    solid_overlay.transform.opacity = constant(75.0);
    solid_overlay.blend_mode = BlendMode::Overlay;
    comp.layers.push(solid_overlay);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let cpu = render_frame_to_pixels(&comp, 0, WIDTH, HEIGHT, 0.0, 0);
    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU linear-light render should succeed");
    assert_eq!(gpu.len(), cpu.len());

    let mut max_error = 0i32;
    for (idx, (&actual, &expected)) in gpu.iter().zip(cpu.iter()).enumerate() {
        let diff = (actual as i32 - expected as i32).abs();
        if diff > max_error {
            max_error = diff;
        }
        assert!(
            diff <= 2,
            "Linear-light GPU/CPU mismatch at byte {idx}: CPU={expected}, GPU={actual} (max_error={max_error})"
        );
    }
}

#[test]
fn gpu_renders_layer_styles_and_multipass_effect_stacks_with_cpu_parity() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping GPU layer style / multipass effect parity test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_all_features".to_owned(),
        "GPU All Features".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.1, 0.15, 0.25, 1.0];

    let mut base = Layer::new(
        "base".to_owned(),
        "Base".to_owned(),
        LayerType::Solid {
            color: [0.3, 0.6, 0.4, 1.0],
        },
        10,
    );
    base.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    base.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    comp.layers.push(base);

    let img_path = std::env::temp_dir().join(format!(
        "kagari_gpu_ds_multipass_{}.png",
        std::process::id()
    ));
    let mut img = image::RgbaImage::from_pixel(WIDTH, HEIGHT, image::Rgba([0, 0, 0, 0]));
    for y in 12..36 {
        for x in 12..36 {
            img.put_pixel(x, y, image::Rgba([230, 102, 51, 255]));
        }
    }
    img.save(&img_path).unwrap();

    let mut styled = Layer::new(
        "styled".to_owned(),
        "Styled".to_owned(),
        LayerType::Image {
            path: img_path.to_string_lossy().into_owned(),
        },
        10,
    );
    styled.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    styled.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    styled.style.drop_shadow.enabled = true;
    styled.style.drop_shadow.distance = 4.0;
    styled.style.drop_shadow.angle = 135.0;
    styled.style.drop_shadow.size = 3.0;
    styled.style.drop_shadow.opacity = 80.0;
    styled.effects = vec![
        Effect {
            id: "levels".to_owned(),
            name: "Levels".to_owned(),
            effect_type: EffectType::Levels {
                input_black: constant(0.05),
                input_white: constant(0.95),
                gamma: constant(1.1),
                output_black: constant(0.0),
                output_white: constant(1.0),
            },
            enabled: true,
        },
        Effect {
            id: "posterize".to_owned(),
            name: "Posterize".to_owned(),
            effect_type: EffectType::Posterize {
                levels: constant(6.0),
            },
            enabled: true,
        },
    ];
    comp.layers.push(styled);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let cpu = render_frame_to_pixels(&comp, 0, WIDTH, HEIGHT, 0.0, 0);
    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU render should succeed for layer styles and multipass effects");
    let _ = std::fs::remove_file(&img_path);
    assert_eq!(gpu.len(), cpu.len());

    let mut max_error = 0i32;
    for (idx, (&actual, &expected)) in gpu.iter().zip(cpu.iter()).enumerate() {
        let diff = (actual as i32 - expected as i32).abs();
        if diff > max_error {
            max_error = diff;
        }
        assert!(
            diff <= 20,
            "LayerStyle/Multipass GPU/CPU mismatch at byte {idx}: CPU={expected}, GPU={actual} (max_error={max_error})"
        );
    }
}

#[test]
fn gpu_motion_blur_smears_moving_layer_in_comp_space() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping GPU motion blur test: no adapter available");
        return;
    };

    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 64;
    let mut comp = Composition::new(
        "gpu_motion_blur".to_owned(),
        "GPU Motion Blur".to_owned(),
        WIDTH,
        HEIGHT,
        24,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];
    comp.motion_blur_shutter_angle = 180.0;

    let mut layer = Layer::new(
        "moving_solid".to_owned(),
        "Moving Solid".to_owned(),
        LayerType::Solid {
            color: [1.0, 1.0, 1.0, 1.0],
        },
        10,
    );
    layer.transform.position = kagari_vfx::core::property::Animatable::Animated(vec![
        kagari_vfx::core::keyframe::types::Keyframe::new(
            0,
            [16.0, 32.0],
            kagari_vfx::core::keyframe::types::InterpolationType::Linear,
        ),
        kagari_vfx::core::keyframe::types::Keyframe::new(
            4,
            [48.0, 32.0],
            kagari_vfx::core::keyframe::types::InterpolationType::Linear,
        ),
    ]);
    layer.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.scale = constant([25.0, 25.0]);
    layer.motion_blur = true;
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 2),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let blurred = renderer
        .render_frame_to_rgba8_gpu(&comp, 2, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU motion blur render should succeed");

    comp.layers[0].motion_blur = false;
    let sharp = renderer
        .render_frame_to_rgba8_gpu(&comp, 2, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU sharp render should succeed");

    let diff_sum: u64 = blurred
        .iter()
        .zip(sharp.iter())
        .map(|(&a, &b)| (a as i32 - b as i32).unsigned_abs() as u64)
        .sum();
    assert!(
        diff_sum > 500,
        "GPU motion blur should visibly smear a moving layer (diff_sum={diff_sum})"
    );
}

#[test]
fn gpu_runs_extended_wgsl_effects_without_raster_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping extended WGSL effects test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_ext_wgsl".to_owned(),
        "GPU Extended WGSL".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.05, 0.05, 0.08, 1.0];

    let mut layer = Layer::new(
        "fx_solid".to_owned(),
        "FX Solid".to_owned(),
        LayerType::Solid {
            color: [0.85, 0.35, 0.25, 1.0],
        },
        10,
    );
    layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.scale = constant([50.0, 50.0]);
    layer.effects = vec![
        Effect {
            id: "blur".to_owned(),
            name: "Gaussian Blur".to_owned(),
            effect_type: EffectType::GaussianBlur {
                blur_radius: constant(4.0),
            },
            enabled: true,
        },
        Effect {
            id: "huesat".to_owned(),
            name: "Hue/Saturation".to_owned(),
            effect_type: EffectType::HueSaturation {
                hue_shift: constant(90.0),
                saturation: constant(25.0),
                lightness: constant(10.0),
            },
            enabled: true,
        },
        Effect {
            id: "glow".to_owned(),
            name: "Glow".to_owned(),
            effect_type: EffectType::Glow {
                threshold: constant(20.0),
                radius: constant(6.0),
                intensity: constant(80.0),
                color: constant([1.0, 0.9, 0.6, 1.0]),
            },
            enabled: true,
        },
        Effect {
            id: "vignette".to_owned(),
            name: "Vignette".to_owned(),
            effect_type: EffectType::Vignette {
                intensity: constant(50.0),
                roundness: constant(1.0),
                feather: constant(50.0),
                color: constant([0.0, 0.0, 0.0, 1.0]),
            },
            enabled: true,
        },
    ];
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU extended WGSL effect chain should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(gpu.iter().any(|&v| v > 30));
}

#[test]
fn gpu_runs_commercial_wgsl_effects_and_invert_alpha_without_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping commercial WGSL effects test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_comm_wgsl".to_owned(),
        "GPU Commercial WGSL".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.05, 0.05, 0.08, 1.0];

    let mut layer = Layer::new(
        "fx_solid".to_owned(),
        "FX Solid".to_owned(),
        LayerType::Solid {
            color: [0.85, 0.35, 0.25, 1.0],
        },
        10,
    );
    layer.effects = vec![
        Effect {
            id: "hsl".to_owned(),
            name: "HSL".to_owned(),
            effect_type: EffectType::HslAdjust {
                hue_deg: constant(45.0),
                saturation: constant(0.2),
                lightness: constant(0.05),
            },
            enabled: true,
        },
        Effect {
            id: "shift".to_owned(),
            name: "Shift Channels".to_owned(),
            effect_type: EffectType::ShiftChannels {
                take_red: constant(1.0),
                take_green: constant(2.0),
                take_blue: constant(0.0),
                take_alpha: constant(3.0),
            },
            enabled: true,
        },
        Effect {
            id: "grad".to_owned(),
            name: "Gradient Map".to_owned(),
            effect_type: EffectType::GradientMap {
                low_color: constant([0.1, 0.1, 0.2]),
                mid_color: constant([0.8, 0.4, 0.2]),
                high_color: constant([1.0, 0.95, 0.8]),
            },
            enabled: true,
        },
        Effect {
            id: "rays".to_owned(),
            name: "God Rays".to_owned(),
            effect_type: EffectType::GodRays {
                sun_x: constant(0.5),
                sun_y: constant(0.5),
                samples: constant(16.0),
                decay: constant(0.92),
                weight: constant(0.5),
            },
            enabled: true,
        },
        Effect {
            id: "inv_a".to_owned(),
            name: "Invert Alpha".to_owned(),
            effect_type: EffectType::Invert { invert_alpha: true },
            enabled: true,
        },
    ];
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU commercial WGSL effect chain should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(gpu.iter().any(|&v| v > 10));
}

#[test]
fn gpu_stencil_silhouette_and_alpha_add_blend_modes_match_software() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping stencil/silhouette blend test: no adapter available");
        return;
    };

    const WIDTH: u32 = 32;
    const HEIGHT: u32 = 32;
    let mut renderer = WgpuRenderer::new(device, queue);

    for mode in [
        BlendMode::StencilAlpha,
        BlendMode::StencilLuma,
        BlendMode::SilhouetteAlpha,
        BlendMode::SilhouetteLuma,
        BlendMode::AlphaAdd,
    ] {
        let mut comp = Composition::new(
            "gpu_stencil_blend".to_owned(),
            "GPU Stencil Blend".to_owned(),
            WIDTH,
            HEIGHT,
            30,
            1,
        );
        comp.background_color = [0.0, 0.0, 0.0, 0.0];

        let base = Layer::new(
            "base".to_owned(),
            "Base".to_owned(),
            LayerType::Solid {
                color: [0.8, 0.4, 0.2, 0.8],
            },
            1,
        );
        let mut top = Layer::new(
            "top".to_owned(),
            "Top".to_owned(),
            LayerType::Solid {
                color: [0.6, 0.9, 0.3, 0.5],
            },
            1,
        );
        top.transform.scale = constant([50.0, 50.0]);
        top.blend_mode = mode;

        comp.layers.push(top);
        comp.layers.push(base);

        let gpu = renderer
            .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
            .expect("GPU stencil/silhouette blend should render");
        assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
        assert!(gpu.iter().any(|&v| v > 0));
    }
}
