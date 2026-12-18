use kagari_vfx::core::keyframe::*;
use kagari_vfx::core::property::*;
use kagari_vfx::core::timeline::*;

fn add_effect(comp: &mut Composition, layer_id: &str, effect: Effect) {
    if let Some(layer) = comp.layers.iter_mut().find(|layer| layer.id == layer_id) {
        layer.effects.push(effect);
    }
}

fn effect(id: &str, name: &str, effect_type: EffectType) -> Effect {
    Effect {
        id: id.to_owned(),
        name: name.to_owned(),
        effect_type,
        enabled: true,
    }
}

fn glow(id: &str, threshold: f32, radius: f32, intensity: f32) -> Effect {
    effect(
        id,
        "Glow Pro",
        EffectType::GlowPro {
            threshold: Animatable::new_constant(threshold),
            radius: Animatable::new_constant(radius),
            intensity: Animatable::new_constant(intensity),
        },
    )
}

fn sweep(id: &str, center: Animatable<f32>, width: f32, intensity: f32) -> Effect {
    effect(
        id,
        "Anamorphic Light Sweep",
        EffectType::LightSweep {
            direction_deg: Animatable::new_constant(-12.0),
            center,
            width: Animatable::new_constant(width),
            sweep_intensity: Animatable::new_constant(intensity),
            edge_intensity: Animatable::new_constant(intensity * 0.42),
        },
    )
}

fn add_energy_ring(
    comp: &mut Composition,
    id: &str,
    size: f32,
    stroke: f32,
    color: [f32; 4],
    appear: u32,
) {
    let mut ring = Layer::new(
        id.into(),
        id.replace('_', " "),
        LayerType::Shape {
            shape_type: ShapeType::Ellipse {
                width: Animatable::new_constant(size),
                height: Animatable::new_constant(size),
            },
            color: [0.0, 0.0, 0.0, 0.0],
            stroke_color: color,
            stroke_width: stroke,
            fill_type: ShapeFillType::Solid,
            extrusion_depth: 0.0,
            bevel_depth: 0.0,
        },
        150,
    );
    ring.transform.position = Animatable::new_constant([960.0, 346.0]);
    ring.transform.scale = Animatable::new_animated(vec![
        Keyframe::new(0, [0.0, 0.0], InterpolationType::Linear),
        Keyframe::new(appear, [0.0, 0.0], InterpolationType::Linear),
        Keyframe::new(appear + 15, [100.0, 100.0], bez_out(0.5)),
        Keyframe::new(appear + 32, [116.0, 116.0], InterpolationType::Linear),
    ]);
    ring.transform.opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(appear, 0.0, InterpolationType::Linear),
        Keyframe::new(appear + 3, 82.0, InterpolationType::Linear),
        Keyframe::new(appear + 18, 58.0, InterpolationType::Linear),
        Keyframe::new(appear + 35, 42.0, InterpolationType::Linear),
        Keyframe::new(112, 34.0, InterpolationType::Linear),
        Keyframe::new(135, 26.0, InterpolationType::Linear),
        Keyframe::new(148, 0.0, InterpolationType::Linear),
    ]);
    ring.blend_mode = BlendMode::Screen;
    ring.effects
        .push(glow(&format!("{id}_glow"), 0.08, 12.0, 1.3));
    // Place energy behind the logo and the existing particle burst.
    comp.layers.insert(8, ring);
}

fn add_glint(
    comp: &mut Composition,
    id: &str,
    position: [f32; 2],
    size: [f32; 2],
    rotation: f32,
    color: [f32; 4],
    appear: u32,
) {
    let mut layer = Layer::new(
        id.into(),
        id.replace('_', " "),
        LayerType::Shape {
            shape_type: ShapeType::Ellipse {
                width: Animatable::new_constant(size[0]),
                height: Animatable::new_constant(size[1]),
            },
            color,
            stroke_color: [0.0; 4],
            stroke_width: 0.0,
            fill_type: ShapeFillType::Solid,
            extrusion_depth: 0.0,
            bevel_depth: 0.0,
        },
        150,
    );
    layer.transform.position = Animatable::new_constant(position);
    layer.transform.rotation = Animatable::new_constant(rotation);
    layer.transform.opacity = Animatable::new_animated(vec![
        Keyframe::new(0, 0.0, InterpolationType::Linear),
        Keyframe::new(appear, 0.0, InterpolationType::Linear),
        Keyframe::new(appear + 8, 64.0, bez_out(0.4)),
        Keyframe::new(124, 44.0, InterpolationType::Linear),
        Keyframe::new(143, 0.0, InterpolationType::Linear),
    ]);
    layer.blend_mode = BlendMode::Screen;
    layer
        .effects
        .push(glow(&format!("{id}_bloom"), 0.06, 28.0, 2.0));
    comp.layers.insert(7, layer);
}

fn add_energy_streaks(comp: &mut Composition) {
    // Layered radial filaments give the settled logo a readable impact burst
    // while their staggered fades keep the frame from becoming a static sun.
    for i in 0..14_u32 {
        // Keep the burst on the upper arc so it frames the emblem without
        // crossing the title lockup below it.
        let angle = (-174.0 + i as f32 * 13.08).to_radians();
        let distance = 300.0 + ((i * 47) % 260) as f32;
        let length = 72.0 + ((i * 29) % 122) as f32;
        let thickness = if i % 7 == 0 {
            4.0
        } else {
            2.0 + (i % 3) as f32 * 0.45
        };
        let warm = i % 4 == 0 || i % 4 == 1;
        let color = if warm {
            [1.0, 0.48 + (i % 3) as f32 * 0.08, 0.18, 0.82]
        } else {
            [0.18, 0.68 + (i % 3) as f32 * 0.08, 1.0, 0.9]
        };
        let start = [
            960.0 + angle.cos() * (distance - 90.0),
            346.0 + angle.sin() * (distance - 90.0),
        ];
        let end = [
            960.0 + angle.cos() * distance,
            346.0 + angle.sin() * distance,
        ];
        let appear = 36 + (i * 7 % 30);
        let fade = 126 + (i * 11 % 20);
        let mut streak = Layer::new(
            format!("energy_streak_{i}"),
            format!("Energy Streak {i}"),
            LayerType::Shape {
                shape_type: ShapeType::Ellipse {
                    width: Animatable::new_constant(length),
                    height: Animatable::new_constant(thickness),
                },
                color,
                stroke_color: [0.0; 4],
                stroke_width: 0.0,
                fill_type: ShapeFillType::Solid,
                extrusion_depth: 0.0,
                bevel_depth: 0.0,
            },
            150,
        );
        streak.transform.rotation = Animatable::new_constant(angle.to_degrees());
        streak.transform.position = Animatable::new_animated(vec![
            Keyframe::new(0, start, InterpolationType::Linear),
            Keyframe::new(appear, start, InterpolationType::Linear),
            Keyframe::new(84, end, bez_out(0.3)),
            Keyframe::new(
                146,
                [end[0] + angle.cos() * 100.0, end[1] + angle.sin() * 100.0],
                InterpolationType::Linear,
            ),
        ]);
        streak.transform.opacity = Animatable::new_animated(vec![
            Keyframe::new(0, 0.0, InterpolationType::Linear),
            Keyframe::new(appear, 0.0, InterpolationType::Linear),
            Keyframe::new(appear + 5, 88.0, bez_out(0.25)),
            Keyframe::new(100, 36.0, InterpolationType::Linear),
            Keyframe::new(fade, 0.0, InterpolationType::Linear),
        ]);
        streak.blend_mode = BlendMode::Screen;
        if i % 2 == 0 {
            streak
                .effects
                .push(glow(&format!("energy_streak_{i}_glow"), 0.08, 12.0, 1.35));
        }
        comp.layers.insert(7, streak);
    }
}

pub fn add_splash_vfx(comp: &mut Composition) {
    let logo_glow = glow("logo_glow", 0.42, 28.0, 0.82);
    let logo_fringe = effect(
        "logo_fringe",
        "Spectral Lens Fringe",
        EffectType::ChromaticAberration {
            shift_r: Animatable::new_constant(2.6),
            shift_b: Animatable::new_constant(-2.6),
            edge_falloff: Animatable::new_constant(0.42),
            iris_linked: false,
        },
    );
    let logo_sweep = sweep(
        "logo_sweep",
        Animatable::new_animated(vec![
            Keyframe::new(56, -0.15, InterpolationType::Linear),
            Keyframe::new(66, 0.18, bez_out(0.25)),
            Keyframe::new(82, 1.1, InterpolationType::Linear),
        ]),
        0.14,
        42.0,
    );
    add_effect(comp, "logo", logo_glow);
    add_effect(comp, "logo", logo_fringe);
    add_effect(comp, "logo", logo_sweep);

    add_energy_ring(
        comp,
        "energy_ring_cyan",
        500.0,
        6.0,
        [0.16, 0.78, 1.0, 0.92],
        34,
    );
    add_energy_ring(
        comp,
        "energy_ring_violet",
        650.0,
        3.0,
        [0.58, 0.3, 1.0, 0.62],
        40,
    );

    // Split the warm fire mark from the cool atmosphere with a few long,
    // restrained anamorphic glints. These remain visible in the settled title.
    add_glint(
        comp,
        "glint_cyan_left",
        [660.0, 347.0],
        [310.0, 3.0],
        -8.0,
        [0.22, 0.78, 1.0, 0.78],
        70,
    );
    add_glint(
        comp,
        "glint_amber_right",
        [1260.0, 348.0],
        [270.0, 2.5],
        7.0,
        [1.0, 0.53, 0.18, 0.76],
        76,
    );
    add_glint(
        comp,
        "glint_top",
        [960.0, 155.0],
        [210.0, 2.0],
        0.0,
        [0.42, 0.72, 1.0, 0.62],
        83,
    );
    add_energy_streaks(comp);

    add_effect(comp, "flash", glow("flash_halo", 0.06, 64.0, 2.1));
    add_effect(comp, "title", glow("title_glow", 0.48, 14.0, 0.9));
    add_effect(comp, "vfx", glow("vfx_glow", 0.22, 22.0, 1.9));
    add_effect(
        comp,
        "vfx",
        effect(
            "vfx_fringe",
            "Spectral VFX Fringe",
            EffectType::ChromaticAberration {
                shift_r: Animatable::new_constant(1.8),
                shift_b: Animatable::new_constant(-1.8),
                edge_falloff: Animatable::new_constant(0.5),
                iris_linked: false,
            },
        ),
    );
    add_effect(comp, "line", glow("line_glow", 0.18, 12.0, 2.2));
    add_effect(
        comp,
        "line",
        sweep(
            "line_sweep",
            Animatable::new_animated(vec![
                Keyframe::new(106, -0.2, InterpolationType::Linear),
                Keyframe::new(116, 0.5, bez_out(0.2)),
                Keyframe::new(128, 1.2, InterpolationType::Linear),
            ]),
            0.09,
            95.0,
        ),
    );
}

fn bez_out(influence: f32) -> InterpolationType {
    InterpolationType::Bezier {
        outgoing: BezierControlPoint {
            influence,
            speed: 0.0,
        },
        incoming: BezierControlPoint {
            influence: 0.0,
            speed: 0.0,
        },
        custom_bezier: None,
    }
}
