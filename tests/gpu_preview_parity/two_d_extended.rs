use super::*;

#[test]
fn gpu_paint_strokes_and_puppet_pins_render_on_gpu_without_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping Paint/Puppet GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_paint_puppet".to_owned(),
        "GPU Paint & Puppet".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut paint_layer = Layer::new(
        "paint".to_owned(),
        "Paint".to_owned(),
        LayerType::Solid {
            color: [0.1, 0.1, 0.1, 1.0],
        },
        10,
    );
    paint_layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    paint_layer
        .paint_strokes
        .push(kagari_vfx::core::timeline::PaintStroke {
            color: [0.0, 1.0, 0.4, 1.0],
            size: 10.0,
            mode: kagari_vfx::core::timeline::PaintStrokeMode::Brush,
            clone_offset: [0.0, 0.0],
            hardness: 0.9,
            opacity: 1.0,
            flow: 1.0,
            points: vec![[-10.0, 0.0], [10.0, 0.0]],
            start_frame: 0,
            end_frame: 0,
        });
    paint_layer
        .puppet_pins
        .push(kagari_vfx::core::timeline::PuppetPin {
            id: "pin1".to_owned(),
            name: "Pin 1".to_owned(),
            comp_source: [24.0, 24.0],
            position: constant([28.0, 26.0]),
        });
    comp.layers.push(paint_layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU Paint & Puppet should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    let center_idx = ((HEIGHT / 2) * WIDTH + (WIDTH / 2)) as usize * 4;
    assert!(gpu[center_idx + 1] > 180);
}

#[test]
fn gpu_model3d_renders_obj_mesh_with_depth_buffer_on_gpu() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping Model3D GPU test: no adapter available");
        return;
    };

    let obj_path = std::env::temp_dir().join("kagari_gpu_model3d_test.obj");
    std::fs::write(
        &obj_path,
        "v -1.0 -1.0 0.0\nv 1.0 -1.0 0.0\nv 0.0 1.0 0.0\nf 1 2 3\n",
    )
    .expect("write test obj");

    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 64;
    let mut comp = Composition::new(
        "gpu_model3d".to_owned(),
        "GPU Model3D".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "model3d".to_owned(),
        "Model 3D".to_owned(),
        LayerType::Model3D {
            path: obj_path.to_string_lossy().into_owned(),
        },
        10,
    );
    layer.transform_3d.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5, 0.0]);
    layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU Model3D should render");
    let _ = std::fs::remove_file(&obj_path);
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(gpu.iter().any(|&v| v > 40));
}

#[test]
fn gpu_puppet_mesh_warps_more_than_4_pins_on_gpu_without_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping 6-pin Puppet GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_puppet_6pins".to_owned(),
        "GPU Puppet 6 Pins".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "puppet_solid".to_owned(),
        "Puppet Solid".to_owned(),
        LayerType::Solid {
            color: [0.3, 0.85, 0.95, 1.0],
        },
        10,
    );
    for i in 0..6 {
        let x = 8.0 + i as f32 * 6.0;
        layer
            .puppet_pins
            .push(kagari_vfx::core::timeline::PuppetPin {
                id: format!("pin_{i}"),
                name: format!("Pin {i}"),
                comp_source: [x, 24.0],
                position: constant([x + 1.5, 22.0]),
            });
    }
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU 6-pin Puppet mesh should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    let center_idx = ((HEIGHT / 2) * WIDTH + (WIDTH / 2)) as usize * 4;
    assert!(gpu[center_idx + 2] > 180);
}

#[test]
fn gpu_color_grade_lut_samples_real_cube_3d_texture_on_gpu() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping 3D LUT GPU test: no adapter available");
        return;
    };

    // 2x2x2 .cube LUT that swaps Red -> Blue (maps (1,0,0) -> (0,0,1))
    let cube_path = std::env::temp_dir().join("kagari_gpu_swap_lut_test.cube");
    std::fs::write(
        &cube_path,
        "LUT_3D_SIZE 2\n\
         0.0 0.0 0.0\n\
         0.0 0.0 1.0\n\
         0.0 1.0 0.0\n\
         0.0 1.0 1.0\n\
         1.0 0.0 0.0\n\
         1.0 0.0 1.0\n\
         1.0 1.0 0.0\n\
         1.0 1.0 1.0\n",
    )
    .expect("write test .cube LUT");

    const WIDTH: u32 = 32;
    const HEIGHT: u32 = 32;
    let mut comp = Composition::new(
        "gpu_cube_lut".to_owned(),
        "GPU Cube LUT".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        5,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "red_solid".to_owned(),
        "Red Solid".to_owned(),
        LayerType::Solid {
            color: [1.0, 0.0, 0.0, 1.0],
        },
        5,
    );
    layer.effects = vec![Effect {
        id: "lut".to_owned(),
        name: "3D LUT".to_owned(),
        effect_type: EffectType::ColorGradeLUT {
            lut_path: cube_path.to_string_lossy().into_owned(),
            intensity: constant(100.0),
        },
        enabled: true,
    }];
    comp.layers.push(layer);

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU 3D .cube LUT should render");
    let _ = std::fs::remove_file(&cube_path);
    let center_idx = ((HEIGHT / 2) * WIDTH + (WIDTH / 2)) as usize * 4;
    // Red (1,0,0) mapped to Blue (0,0,1) by the 3D LUT texture!
    assert!(gpu[center_idx] < 20);
    assert!(gpu[center_idx + 2] > 230);
}

#[test]
fn extended_wgsl_effects_match_the_software_reference_across_the_full_frame() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping extended WGSL parity test: no adapter available");
        return;
    };
    let cases = [
        (
            "Hue/Saturation",
            EffectType::HueSaturation {
                hue_shift: constant(75.0),
                saturation: constant(0.25),
                lightness: constant(0.10),
            },
        ),
        (
            "Threshold",
            EffectType::Threshold {
                threshold: constant(110.0),
            },
        ),
        (
            "Gaussian Blur",
            EffectType::GaussianBlur {
                blur_radius: constant(3.0),
            },
        ),
        (
            "Vignette",
            EffectType::Vignette {
                intensity: constant(45.0),
                roundness: constant(1.0),
                feather: constant(50.0),
                color: constant([0.0, 0.0, 0.0, 1.0]),
            },
        ),
        (
            "Solarize",
            EffectType::Solarize {
                threshold: constant(128.0),
            },
        ),
        (
            "Vibrance",
            EffectType::Vibrance {
                amount: constant(55.0),
            },
        ),
        (
            "White Balance",
            EffectType::WhiteBalance {
                temperature: constant(25.0),
                tint: constant(-15.0),
            },
        ),
        ("Invert Alpha", EffectType::Invert { invert_alpha: true }),
        (
            "HSL Adjust",
            EffectType::HslAdjust {
                hue_deg: constant(45.0),
                saturation: constant(20.0),
                lightness: constant(10.0),
            },
        ),
        (
            "Shift Channels",
            EffectType::ShiftChannels {
                take_red: constant(1.0),
                take_green: constant(2.0),
                take_blue: constant(0.0),
                take_alpha: constant(3.0),
            },
        ),
        (
            "Gradient Map",
            EffectType::GradientMap {
                low_color: constant([0.1, 0.1, 0.2]),
                mid_color: constant([0.8, 0.4, 0.2]),
                high_color: constant([1.0, 0.95, 0.8]),
            },
        ),
        (
            "Chroma Key",
            EffectType::ChromaKey {
                screen_color: constant([0.2, 0.7, 0.25]),
                screen_gain: constant(1.2),
                clip_black: constant(0.15),
                clip_white: constant(0.85),
            },
        ),
        (
            "Color Balance",
            EffectType::ColorBalance {
                shadows: [0.15, -0.05, -0.1],
                midtones: [-0.1, 0.2, 0.05],
                highlights: [0.05, 0.0, 0.15],
                preserve_luminosity: true,
            },
        ),
        (
            "Tritone",
            EffectType::Tritone {
                shadow_color: constant([0.08, 0.04, 0.14]),
                mid_color: constant([0.45, 0.55, 0.85]),
                highlight_color: constant([1.0, 0.92, 0.78]),
            },
        ),
        (
            "Channel Mixer",
            EffectType::ChannelMixer {
                matrix: [[70.0, 20.0, 10.0], [10.0, 80.0, 10.0], [20.0, 10.0, 70.0]],
                monochrome: false,
            },
        ),
        (
            "Luma Key Range",
            EffectType::LumaKeyRange {
                low_threshold: constant(0.2),
                high_threshold: constant(0.8),
                invert: false,
            },
        ),
        (
            "Alpha From Luminance",
            EffectType::AlphaFromLuminance { invert: false },
        ),
        (
            "Linear Wipe",
            EffectType::LinearWipe {
                completion: constant(45.0),
                angle: constant(30.0),
            },
        ),
        (
            "Mosaic",
            EffectType::Mosaic {
                block_w: constant(8.0),
                block_h: constant(8.0),
            },
        ),
        (
            "Sharpen",
            EffectType::Sharpen {
                amount: constant(40.0),
            },
        ),
        (
            "Iris Wipe",
            EffectType::IrisWipe {
                completion: constant(45.0),
            },
        ),
        (
            "Radial Wipe",
            EffectType::RadialWipe {
                completion: constant(45.0),
            },
        ),
        (
            "Venetian Blinds",
            EffectType::VenetianBlinds {
                completion: constant(40.0),
                width: constant(16.0),
            },
        ),
        (
            "Simple Choker",
            EffectType::SimpleChoker {
                choke_amount: constant(2.0),
            },
        ),
        ("Sobel Edges", EffectType::SobelEdges { invert: false }),
        (
            "Color Space Convert",
            EffectType::ColorSpaceConvert {
                mode: kagari_vfx::core::timeline::ColorConversionMode::LogCToLinear,
            },
        ),
    ];
    let mut renderer = WgpuRenderer::new(device.clone(), queue.clone());

    for (name, effect_type) in cases {
        let comp = composition_with_effect(name, effect_type);
        let cpu = render_frame_to_pixels(&comp, 0, WIDTH, HEIGHT, 0.0, 0);
        let gpu = gpu_rgba16f_pixels(&device, &queue, &mut renderer, &comp);
        let mut max_error = 0.0f32;
        let mut worst_pixel = (0usize, 0usize, 0usize);
        let mut worst_expected = 0.0f32;
        let mut worst_actual = 0.0f32;
        for (index, actual_pixel) in gpu.iter().enumerate() {
            for channel in 0..4 {
                let expected = cpu[index * 4 + channel] as f32;
                let actual = actual_pixel[channel] * 255.0;
                let error = (expected - actual).abs();
                if error > max_error {
                    max_error = error;
                    worst_pixel = (index % WIDTH as usize, index / WIDTH as usize, channel);
                    worst_expected = expected;
                    worst_actual = actual;
                }
            }
        }
        assert!(
            max_error <= 5.0,
            "{name} GPU/software mismatch at pixel ({}, {}), channel {}: cpu={worst_expected:.2} gpu={worst_actual:.2} (max full-frame error {max_error:.3} 8-bit values)",
            worst_pixel.0,
            worst_pixel.1,
            worst_pixel.2
        );
    }
}

#[test]
fn gpu_1080p_multi_effect_preview_renders_without_cpu_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping 1080p GPU throughput test: no adapter available");
        return;
    };
    const W: u32 = 1920;
    const H: u32 = 1080;
    let mut comp = Composition::new(
        "gpu_1080p_bench".to_owned(),
        "GPU 1080p Bench".to_owned(),
        W,
        H,
        30,
        10,
    );
    comp.background_color = [0.05, 0.06, 0.08, 1.0];
    let mut layer = Layer::new(
        "fx_1080p".to_owned(),
        "FX 1080p".to_owned(),
        LayerType::Solid {
            color: [0.35, 0.55, 0.78, 1.0],
        },
        10,
    );
    layer.effects = vec![
        Effect {
            id: "hsl".to_owned(),
            name: "Hue/Saturation".to_owned(),
            effect_type: EffectType::HueSaturation {
                hue_shift: constant(30.0),
                saturation: constant(0.15),
                lightness: constant(0.05),
            },
            enabled: true,
        },
        Effect {
            id: "wb".to_owned(),
            name: "White Balance".to_owned(),
            effect_type: EffectType::WhiteBalance {
                temperature: constant(15.0),
                tint: constant(-10.0),
            },
            enabled: true,
        },
        Effect {
            id: "vig".to_owned(),
            name: "Vignette".to_owned(),
            effect_type: EffectType::Vignette {
                intensity: constant(35.0),
                roundness: constant(1.0),
                feather: constant(60.0),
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
    for frame in 0..3u32 {
        let pixels = renderer
            .render_frame_to_rgba8_gpu(&comp, frame, W, H, 0.0, 0)
            .expect("1080p multi-effect GPU render should succeed");
        assert_eq!(pixels.len(), (W * H * 4) as usize);
    }
}

#[test]
fn gpu_color_grade_lut_loads_aces_clf_and_matches_software_renderer() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping CLF LUT GPU test: no adapter available");
        return;
    };

    let clf_path = std::env::temp_dir().join("kagari_gpu_aces_clf_test.clf");
    std::fs::write(
        &clf_path,
        "<ProcessList id=\"clf_parity\" name=\"HalfRed\">\n\
           <Matrix inBitDepth=\"32f\" outBitDepth=\"32f\">\n\
             <Array dim=\"3 3\">0.5 0 0 0 1 0 0 0 1</Array>\n\
           </Matrix>\n\
         </ProcessList>\n",
    )
    .expect("write test .clf LUT");

    const W: u32 = 32;
    const H: u32 = 32;
    let mut comp = Composition::new("gpu_clf".to_owned(), "GPU CLF".to_owned(), W, H, 30, 5);
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "solid".to_owned(),
        "Solid".to_owned(),
        LayerType::Solid {
            color: [1.0, 0.5, 0.25, 1.0],
        },
        5,
    );
    layer.effects = vec![Effect {
        id: "clf".to_owned(),
        name: "CLF LUT".to_owned(),
        effect_type: EffectType::ColorGradeLUT {
            lut_path: clf_path.to_string_lossy().into_owned(),
            intensity: constant(100.0),
        },
        enabled: true,
    }];
    comp.layers.push(layer);

    let cpu = render_frame_to_pixels(&comp, 0, W, H, 0.0, 0);
    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, W, H, 0.0, 0)
        .expect("GPU CLF LUT render should succeed");
    let _ = std::fs::remove_file(&clf_path);

    // Expect red halved (~128), green ~128, blue ~64, matching CPU
    assert!((gpu[0] as f32 - 128.0).abs() <= 4.0, "got R={}", gpu[0]);
    for i in 0..(W * H * 4) as usize {
        assert!(
            (gpu[i] as i32 - cpu[i] as i32).abs() <= 2,
            "CLF GPU/CPU mismatch at byte {i}: gpu={} cpu={}",
            gpu[i],
            cpu[i]
        );
    }
}
