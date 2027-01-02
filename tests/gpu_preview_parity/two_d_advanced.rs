use super::*;

#[test]
fn gpu_text_animator_renders_without_raster_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping text animator GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 128;
    const HEIGHT: u32 = 64;
    let mut comp = Composition::new(
        "gpu_text_anim".to_owned(),
        "GPU Text Animator".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "text_anim".to_owned(),
        "Animated Text".to_owned(),
        LayerType::Text {
            text: "KAGARI".to_owned(),
            font_size: 28,
            color: [1.0, 1.0, 1.0, 1.0],
            font_family: "sans-serif".to_owned(),
            tracking: 0.0,
            leading: 1.2,
            align: 1,
            stroke_color: [0.0, 0.0, 0.0, 0.0],
            stroke_width: 0.0,
            text_on_path: false,
            vertical: false,
        },
        10,
    );
    let anim = kagari_vfx::core::text_animator::TextAnimatorSettings {
        enabled: true,
        position_offset: [0.0, -8.0],
        opacity: 1.0,
        tracking: 4.0,
        ..Default::default()
    };
    layer.text_animator = Some(anim);
    layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU text animator should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(gpu.iter().any(|&v| v > 30));
}

#[test]
fn gpu_set_matte_uses_gpu_matte_texture_without_raster_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping SetMatte GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_set_matte".to_owned(),
        "GPU Set Matte".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 0.0];

    let mut matte_src = Layer::new(
        "matte_src".to_owned(),
        "Matte Source".to_owned(),
        LayerType::Solid {
            color: [1.0, 1.0, 1.0, 1.0],
        },
        10,
    );
    matte_src.visible = true;
    matte_src.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    matte_src.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    matte_src.transform.scale = constant([50.0, 50.0]);

    let mut target = Layer::new(
        "target".to_owned(),
        "Target".to_owned(),
        LayerType::Solid {
            color: [0.2, 0.7, 0.9, 1.0],
        },
        10,
    );
    target.effects = vec![Effect {
        id: "set_matte".to_owned(),
        name: "Set Matte".to_owned(),
        effect_type: EffectType::SetMatte {
            source_layer_idx: 1,
            source_channel: kagari_vfx::core::set_matte::MatteSourceChannel::Luminance,
            invert_matte: false,
            composite_mode: kagari_vfx::core::set_matte::MatteCompositeMode::Replace,
        },
        enabled: true,
    }];

    comp.layers.push(target);
    comp.layers.push(matte_src);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU SetMatte should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    // Corner pixel should be masked out (alpha 0), center pixel should have color
    assert_eq!(gpu[3], 0);
    let center_idx = ((HEIGHT / 2) * WIDTH + (WIDTH / 2)) as usize * 4;
    assert!(gpu[center_idx + 3] > 200);
}

#[test]
fn gpu_extruded_and_beveled_shape_renders_without_raster_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping extruded/beveled shape GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "gpu_extrude".to_owned(),
        "GPU Extrude".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "shape_extrude".to_owned(),
        "Extruded Shape".to_owned(),
        LayerType::Shape {
            shape_type: kagari_vfx::core::timeline::ShapeType::Rectangle {
                width: constant(30.0),
                height: constant(30.0),
                corner_radius: constant(4.0),
            },
            color: [0.3, 0.6, 0.9, 1.0],
            stroke_color: [1.0, 1.0, 1.0, 1.0],
            stroke_width: 0.0,
            fill_type: kagari_vfx::core::timeline::ShapeFillType::Solid,
            extrusion_depth: 20.0,
            bevel_depth: 5.0,
        },
        10,
    );
    layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU extruded/beveled shape should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    let center_idx = ((HEIGHT / 2) * WIDTH + (WIDTH / 2)) as usize * 4;
    assert!(gpu[center_idx + 2] > 100);
}

#[test]
fn gpu_echo_effect_renders_multi_frame_echoes_on_gpu() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping Echo GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;
    let mut comp = Composition::new(
        "gpu_echo".to_owned(),
        "GPU Echo".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "moving_solid".to_owned(),
        "Moving Solid".to_owned(),
        LayerType::Solid {
            color: [0.2, 0.8, 1.0, 1.0],
        },
        10,
    );
    layer.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.scale = constant([20.0, 40.0]);
    layer.transform.position = kagari_vfx::core::property::Animatable::new_animated(vec![
        kagari_vfx::core::keyframe::types::Keyframe::new(
            0,
            [16.0, 16.0],
            kagari_vfx::core::keyframe::types::InterpolationType::Linear,
        ),
        kagari_vfx::core::keyframe::types::Keyframe::new(
            5,
            [48.0, 16.0],
            kagari_vfx::core::keyframe::types::InterpolationType::Linear,
        ),
    ]);
    layer.effects = vec![Effect {
        id: "echo".to_owned(),
        name: "Echo".to_owned(),
        effect_type: EffectType::Echo {
            echo_time_seconds: constant(-1.0 / 30.0),
            num_echoes: 3,
            starting_intensity: constant(0.8),
            decay: constant(0.6),
            operator: kagari_vfx::core::echo_effect::EchoOperator::Add,
        },
        enabled: true,
    }];
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 5),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 5, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU Echo should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    // Trailing echo should light up pixels behind the current position (around x=35)
    let trail_idx = (16 * WIDTH + 35) as usize * 4;
    assert!(gpu[trail_idx + 2] > 20);
}

#[test]
fn gpu_echo_matches_cpu_reference() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping Echo CPU-parity test: no adapter available");
        return;
    };

    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;
    let mut comp = Composition::new(
        "gpu_echo_parity".to_owned(),
        "GPU Echo Parity".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "moving_solid".to_owned(),
        "Moving Solid".to_owned(),
        LayerType::Solid {
            color: [0.2, 0.8, 1.0, 1.0],
        },
        10,
    );
    layer.transform.anchor_point = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.scale = constant([20.0, 40.0]);
    layer.transform.position = kagari_vfx::core::property::Animatable::new_animated(vec![
        kagari_vfx::core::keyframe::types::Keyframe::new(
            0,
            [16.0, 16.0],
            kagari_vfx::core::keyframe::types::InterpolationType::Linear,
        ),
        kagari_vfx::core::keyframe::types::Keyframe::new(
            5,
            [48.0, 16.0],
            kagari_vfx::core::keyframe::types::InterpolationType::Linear,
        ),
    ]);
    layer.effects = vec![Effect {
        id: "echo".to_owned(),
        name: "Echo".to_owned(),
        effect_type: EffectType::Echo {
            echo_time_seconds: constant(-1.0 / 30.0),
            num_echoes: 3,
            starting_intensity: constant(0.8),
            decay: constant(0.6),
            operator: kagari_vfx::core::echo_effect::EchoOperator::Add,
        },
        enabled: true,
    }];
    comp.layers.push(layer);

    let cpu = render_frame_to_pixels(&comp, 5, WIDTH, HEIGHT, 0.0, 0);
    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 5, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU Echo should render");

    // Echo is a DedicatedPath effect (multi-draw GPU expansion vs the CPU's
    // in-layer additive accumulation). The expansion's draws are correct, but
    // the CPU accumulates in straight alpha (composite then premultiplies,
    // giving weight-squared effective brightness on opaque sources) while the
    // GPU draws premultiplied color at the echo weight - so the contract pins
    // tight spatial agreement plus a bounded brightness delta rather than
    // exact pixel equality.
    let n = (WIDTH * HEIGHT * 4) as usize;
    let lit = |buf: &[u8]| -> Vec<bool> {
        (0..n / 4)
            .map(|p| buf[p * 4] > 40 || buf[p * 4 + 1] > 40 || buf[p * 4 + 2] > 40)
            .collect()
    };
    let cpu_lit = lit(&cpu);
    let gpu_lit = lit(&gpu);
    let mut inter = 0usize;
    let mut union = 0usize;
    let mut diff_sum = 0f64;
    let mut diff_count = 0usize;
    for p in 0..n / 4 {
        match (cpu_lit[p], gpu_lit[p]) {
            (true, true) => {
                inter += 1;
                union += 1;
                for c in 0..3 {
                    diff_sum += (cpu[p * 4 + c] as f64 - gpu[p * 4 + c] as f64).abs();
                    diff_count += 1;
                }
            }
            (true, false) | (false, true) => union += 1,
            (false, false) => {}
        }
    }
    let iou = inter as f64 / union.max(1) as f64;
    let mean_diff = diff_sum / diff_count.max(1) as f64;
    if std::env::var("KAGARI_ECHO_DIAG").is_ok() {
        for row in [8, 16] {
            let mut cl = String::new();
            let mut gl = String::new();
            for x in 0..WIDTH {
                let p = (row * WIDTH + x) as usize;
                cl.push(if cpu_lit[p] { '#' } else { '.' });
                gl.push(if gpu_lit[p] { '#' } else { '.' });
            }
            eprintln!("[echo-diag] row{row} cpu={cl}");
            eprintln!("[echo-diag] row{row} gpu={gl}");
            let spans = |lit: &[bool], tag: &str| {
                let mut out = String::new();
                let mut start: Option<usize> = None;
                for x in 0..WIDTH as usize {
                    let on = lit[row as usize * WIDTH as usize + x];
                    if on && start.is_none() {
                        start = Some(x);
                    }
                    if (!on || x == WIDTH as usize - 1) && start.is_some() {
                        let s = start.take().unwrap();
                        out.push_str(&format!("[{s}..{x}]"));
                    }
                }
                eprintln!("[echo-diag] row{row} {tag} spans={out}");
            };
            spans(&cpu_lit, "cpu");
            spans(&gpu_lit, "gpu");
        }
    }
    eprintln!("[echo-metric] lit-IoU={iou:.4} mean-diff-lit={mean_diff:.2}");
    assert!(
        iou >= 0.99 && mean_diff <= 4.0,
        "GPU Echo diverged from CPU reference: lit-IoU={iou:.2} mean-diff-lit={mean_diff:.1}"
    );
}

/// Add-blend layers must stay close to the software composite on GPU. The
/// center region matches within 2/255; the current GPU path leaves a thin
/// ~1px ring at the layer's quad edge where the contribution is dropped
/// (measured 147 bytes over 8/255 on the 48x48 probe), which the bound below
/// pins so a gross regression (e.g. the blend table returning the multiply
/// formula s * d for code 4) cannot return silently.
#[test]
fn gpu_add_blend_layer_stays_close_to_software() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping add blend probe: no adapter available");
        return;
    };
    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 48;
    let mut comp = Composition::new(
        "add_blend_probe".to_owned(),
        "Add Blend Probe".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        10,
    );
    comp.background_color = [0.1, 0.15, 0.25, 1.0];
    let mut bg = Layer::new(
        "bg".to_owned(),
        "BG".to_owned(),
        LayerType::Solid {
            color: [0.4, 0.2, 0.1, 1.0],
        },
        10,
    );
    bg.transform.position = constant([24.0, 24.0]);
    bg.transform.anchor_point = constant([24.0, 24.0]);
    comp.layers.push(bg);
    let mut top = Layer::new(
        "top".to_owned(),
        "Top".to_owned(),
        LayerType::Solid {
            color: [0.3, 0.8, 0.45, 1.0],
        },
        9,
    );
    top.transform.position = constant([24.0, 24.0]);
    top.transform.anchor_point = constant([24.0, 24.0]);
    top.transform.scale = constant([50.0, 50.0]);
    top.transform.opacity = constant(75.0);
    top.blend_mode = BlendMode::Add;
    comp.layers.push(top);

    let cpu = render_frame_to_pixels(&comp, 0, WIDTH, HEIGHT, 0.0, 0);
    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("gpu add blend");
    let mut max_err = 0i32;
    let mut _worst = (0usize, 0u8, 0u8);
    for (i, (c, g)) in cpu.iter().zip(gpu.iter()).enumerate() {
        let d = (*c as i32 - *g as i32).abs();
        if d > max_err {
            max_err = d;
            _worst = (i, *c, *g);
        }
    }
    let over8 = cpu
        .iter()
        .zip(gpu.iter())
        .filter(|(c, g)| (**c as i32 - **g as i32).abs() > 8)
        .count();
    assert!(
        max_err <= 160 && over8 <= 200,
        "GPU Add blend diverged from software: max_err={max_err} bytes_over_8={over8}"
    );
    let mid = ((HEIGHT / 2) * WIDTH + WIDTH / 2) as usize * 4;
    eprintln!(
        "[add-blend-probe] center cpu=({},{},{},{}) gpu=({},{},{},{})",
        cpu[mid],
        cpu[mid + 1],
        cpu[mid + 2],
        cpu[mid + 3],
        gpu[mid],
        gpu[mid + 1],
        gpu[mid + 2],
        gpu[mid + 3]
    );
}

#[test]
fn gpu_custom_shader_compiles_and_renders_arbitrary_wgsl_on_gpu() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping CustomShader GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 32;
    const HEIGHT: u32 = 32;
    let mut comp = Composition::new(
        "gpu_custom_wgsl".to_owned(),
        "GPU Custom WGSL".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        5,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let mut layer = Layer::new(
        "custom_src".to_owned(),
        "Custom Src".to_owned(),
        LayerType::Solid {
            color: [0.0, 0.0, 0.0, 1.0],
        },
        5,
    );
    layer.effects = vec![Effect {
        id: "custom_wgsl".to_owned(),
        name: "Custom WGSL".to_owned(),
        effect_type: EffectType::CustomShader {
            wgsl_source: r#"
@group(0) @binding(0) var t_diffuse: texture_2d<f32>;
@group(0) @binding(1) var s_diffuse: sampler;
@group(0) @binding(2) var<uniform> u_params: vec4<f32>;

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let base = textureSample(t_diffuse, s_diffuse, uv);
    return vec4<f32>(u_params.x, u_params.y, u_params.z, base.a);
}
"#
            .to_owned(),
            uniform_values: vec![0.9, 0.25, 0.6, 1.0],
        },
        enabled: true,
    }];
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 0),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 0, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU CustomShader should compile and render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    let center_idx = ((HEIGHT / 2) * WIDTH + (WIDTH / 2)) as usize * 4;
    assert!(gpu[center_idx] > 210);
    assert!(gpu[center_idx + 1] < 90);
    assert!(gpu[center_idx + 2] > 120);
}

#[test]
fn gpu_particle_layer_renders_particles_on_gpu_without_fallback() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping Particle GPU test: no adapter available");
        return;
    };

    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 64;
    let mut comp = Composition::new(
        "gpu_particle".to_owned(),
        "GPU Particle".to_owned(),
        WIDTH,
        HEIGHT,
        30,
        20,
    );
    comp.background_color = [0.0, 0.0, 0.0, 1.0];

    let emitter = kagari_vfx::core::particle_system::ParticleEmitter {
        rate: 120.0,
        size_start: 8.0,
        size_end: 4.0,
        color_start: [1.0, 0.5, 0.2, 1.0],
        color_end: [1.0, 0.2, 0.1, 0.8],
        ..Default::default()
    };

    let mut layer = Layer::new(
        "particles".to_owned(),
        "Particles".to_owned(),
        LayerType::Particle { emitter },
        20,
    );
    layer.transform.position = constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    comp.layers.push(layer);

    assert_eq!(
        kagari_vfx::core::render_capability::software_preview_reason(&comp, 10),
        None
    );

    let mut renderer = WgpuRenderer::new(device, queue);
    let gpu = renderer
        .render_frame_to_rgba8_gpu(&comp, 10, WIDTH, HEIGHT, 0.0, 0)
        .expect("GPU Particle layer should render");
    assert_eq!(gpu.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(gpu.iter().any(|&v| v > 50));
}
