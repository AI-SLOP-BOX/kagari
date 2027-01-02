use std::sync::Arc;

use half::f16;
use kagari_vfx::core::renderer::WgpuRenderer;
use kagari_vfx::core::software_renderer::render_frame_to_pixels;
use kagari_vfx::core::timeline::{
    BlendMode, Composition, Effect, EffectType, Layer, LayerType, Light3D, LightType,
};
use kagari_vfx::core::{effect_plugin::gpu_preview_effect_supported, property::Animatable};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;

fn constant<T: Clone>(value: T) -> Animatable<T> {
    Animatable::new_constant(value)
}

fn request_gpu() -> Option<(Arc<wgpu::Device>, Arc<wgpu::Queue>)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))?;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("gpu-preview-parity-test"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits {
                max_bind_groups: 6,
                ..wgpu::Limits::default()
            },
            memory_hints: wgpu::MemoryHints::default(),
        },
        None,
    ))
    .ok()?;
    Some((Arc::new(device), Arc::new(queue)))
}

fn composition_with_effect(id: &str, effect_type: EffectType) -> Composition {
    let mut comp = Composition::new(id.into(), id.into(), WIDTH, HEIGHT, 30, 1);
    comp.background_color = [0.03, 0.04, 0.05, 1.0];
    let mut layer = Layer::new(
        "parity-layer".into(),
        "Parity Layer".into(),
        LayerType::Solid {
            color: [0.21, 0.41, 0.63, 1.0],
        },
        1,
    );
    layer.transform.position = Animatable::new_constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.transform.anchor_point =
        Animatable::new_constant([WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5]);
    layer.effects.push(Effect {
        id: format!("effect-{id}"),
        name: id.into(),
        effect_type,
        enabled: true,
    });
    comp.layers.push(layer);
    comp
}

fn gpu_rgba16f_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut WgpuRenderer,
    comp: &Composition,
) -> Vec<[f32; 4]> {
    renderer.render(comp, 0, 0.0, 0);
    let width = comp.width;
    let height = comp.height;
    let texture = renderer
        .target_texture
        .as_ref()
        .expect("render should allocate the offscreen target");
    let unpadded_bytes_per_row = width * 8;
    let bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gpu-preview-parity-readback"),
        size: (bytes_per_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("gpu-preview-parity-copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::ImageCopyTexture {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::ImageCopyBuffer {
            buffer: &buffer,
            layout: wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));

    let (sender, receiver) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
    device.poll(wgpu::Maintain::Wait);
    receiver
        .recv()
        .expect("readback mapping callback should run")
        .expect("GPU readback should map");
    let mapped = buffer.slice(..).get_mapped_range();
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let offset = y * bytes_per_row as usize + x * 8;
            let channel = |index: usize| {
                let start = offset + index * 2;
                f16::from_le_bytes([mapped[start], mapped[start + 1]]).to_f32()
            };
            pixels.push([channel(0), channel(1), channel(2), channel(3)]);
        }
    }
    drop(mapped);
    buffer.unmap();
    pixels
}

#[path = "gpu_preview_parity/catalog.rs"]
mod catalog;
#[path = "gpu_preview_parity/three_d.rs"]
mod three_d;
#[path = "gpu_preview_parity/two_d.rs"]
mod two_d;
#[path = "gpu_preview_parity/two_d_advanced.rs"]
mod two_d_advanced;
#[path = "gpu_preview_parity/two_d_effects.rs"]
mod two_d_effects;
#[path = "gpu_preview_parity/two_d_extended.rs"]
mod two_d_extended;

#[test]
fn packed_studio_preview_matches_float_readback_after_resize() {
    let Some((device, queue)) = request_gpu() else {
        eprintln!("skipping GPU preview pack: no adapter");
        return;
    };
    let mut renderer = WgpuRenderer::new(device, queue);
    for (w, h) in [(64, 64), (130, 74), (34, 18)] {
        let mut comp = Composition::new("packed".into(), "Packed".into(), w, h, 24, 1);
        comp.background_color = [0.0, 0.0, 0.0, 1.0];
        let mut layer = Layer::new(
            "test".into(),
            "Test".into(),
            LayerType::Solid {
                color: [0.17, 0.5, 0.91, 0.8],
            },
            1,
        );
        layer.transform.position = constant([w as f32 * 0.5, h as f32 * 0.5]);
        layer.transform.anchor_point = constant([w as f32 * 0.5, h as f32 * 0.5]);
        comp.layers.push(layer);
        let expected = renderer
            .render_frame_to_rgba8_gpu(&comp, 0, w, h, 0., 0)
            .unwrap();
        let actual = renderer
            .render_preview_to_rgba8_gpu(&comp, 0, w, h, 0., 0)
            .unwrap();
        assert!(expected.as_chunks::<4>().0.iter().any(|p| p[2] > 0));
        assert_eq!(actual.len(), expected.len());
        assert_eq!(
            actual.iter().zip(&expected).position(|(a, b)| a != b),
            None,
            "{w}x{h}"
        );
    }
}

#[test]
#[ignore = "paired GPU draw, transfer and conversion timing on the local adapter"]
fn packed_snapshot_timing() {
    let (device, queue) = request_gpu().expect("GPU timing requires an adapter");
    let mut renderer = WgpuRenderer::new(device, queue);
    for (w, h) in [(960, 540), (1920, 1080)] {
        let mut comp = Composition::new("timing".into(), "Timing".into(), w, h, 24, 1);
        comp.background_color = [0.2, 0.35, 0.88, 1.0];
        let mut samples = [vec![], vec![]];
        for i in 0..22 {
            let mut reference = None;
            for mode in [i % 2, 1 - i % 2] {
                let start = std::time::Instant::now();
                let pixels = if mode == 0 {
                    renderer.render_frame_to_rgba8_gpu(&comp, 0, w, h, 0., 0)
                } else {
                    renderer.render_preview_to_rgba8_gpu(&comp, 0, w, h, 0., 0)
                }
                .unwrap();
                if i >= 3 {
                    samples[mode].push(start.elapsed());
                }
                if let Some(other) = &reference {
                    assert!(&pixels == other);
                } else {
                    reference = Some(pixels);
                }
            }
        }
        for (mode, times) in samples.iter_mut().enumerate() {
            times.sort();
            println!(
                "{w}x{h} packed={} median={:?} n={}",
                mode == 1,
                times[times.len() / 2],
                times.len()
            );
        }
    }
}
