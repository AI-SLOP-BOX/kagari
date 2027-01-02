use super::WgpuRenderer;

pub(super) struct PreviewPack {
    pipeline: wgpu::ComputePipeline,
    output: wgpu::Buffer,
}

impl PreviewPack {
    fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Packed preview pixels"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        })
    }

    fn new(device: &wgpu::Device, size: u64) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("preview_pack.wgsl"));
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Pack preview RGBA8"),
            layout: None,
            module: &shader,
            entry_point: "main",
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            pipeline,
            output: Self::buffer(device, size),
        }
    }
}

impl WgpuRenderer {
    pub(super) fn pack_snapshot(&mut self, width: u32, height: u32) -> Option<Vec<u8>> {
        let texture = self.snapshot_texture.as_ref()?;
        if texture.width() != width || texture.height() != height {
            return None;
        }
        let size = u64::from(width) * u64::from(height) * 4;
        let device = &self.device;
        let pack = self
            .preview_pack
            .get_or_insert_with(|| PreviewPack::new(device, size));
        if pack.output.size() < size {
            pack.output = PreviewPack::buffer(device, size);
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Preview snapshot and packed pixels"),
            layout: &pack.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(self.snapshot_view.as_ref()?),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: pack.output.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pack.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        }
        let staging = super::readback_buffer(device, &mut self.preview_readback_buffer, size);
        encoder.copy_buffer_to_buffer(&pack.output, 0, staging, 0, size);
        self.queue.submit(Some(encoder.finish()));
        let slice = staging.slice(..size);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = device.poll(wgpu::Maintain::Wait);
        rx.recv().ok()?.ok()?;
        let pixels = slice.get_mapped_range().to_vec();
        staging.unmap();
        Some(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_gpu_values_match_all_half_channel_patterns() {
        let instance = wgpu::Instance::default();
        let Some(adapter) = pollster::block_on(instance.request_adapter(&Default::default()))
        else {
            eprintln!("skipping GPU pack: no adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    max_bind_groups: 6,
                    ..Default::default()
                },
                ..Default::default()
            },
            None,
        ))
        .unwrap();
        let mut renderer = WgpuRenderer::new(device.into(), queue.into());
        let size = wgpu::Extent3d {
            width: 128,
            height: 128,
            depth_or_array_layers: 1,
        };
        let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("all half channel patterns"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let src: Vec<u8> = (0..=u16::MAX).flat_map(u16::to_le_bytes).collect();
        renderer.queue.write_texture(
            texture.as_image_copy(),
            &src,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(128 * 8),
                rows_per_image: Some(128),
            },
            size,
        );
        renderer.snapshot_view = Some(texture.create_view(&Default::default()));
        renderer.snapshot_texture = Some(texture);
        let actual = renderer.pack_snapshot(128, 128).unwrap();
        let mut expected = vec![0; 65536];
        super::super::decode_rgba16f_row_to_rgba8(
            &src,
            &mut expected,
            crate::core::color_science::WorkingColorSpace::Rec709,
            false,
        );
        assert_eq!(actual.len(), expected.len());
        assert_eq!(actual.iter().zip(expected).position(|(a, b)| *a != b), None);
    }
}
