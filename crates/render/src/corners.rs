//! Darker corners: how much of the light from all round gets to each place seen, from
//! a picture half the size of how far off everything is.

use crate::eye::{Deep, Eye};
use crate::solid::{DEPTH, buffer, texture};
use bytemuck::{Pod, Zeroable};

/// What says how open each dot is: 1 for all of it.
const OPEN: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// How far round a place what's near it counts, in units.
const ROUND: f32 = 1.2;
/// The farthest that is, for how high the picture is: something small seen near by
/// has corners of its own size.
const MOST: f32 = 0.14;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct How {
    seen: [f32; 4],
    round: [f32; 4],
}

/// What the card needs to work them out, made once.
#[derive(Debug)]
pub(crate) struct Corners {
    how: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    /// Works them out, roughly, and makes that smooth.
    programs: [wgpu::RenderPipeline; 2],
}

/// The pictures of one size they're worked out in.
#[derive(Debug)]
pub(crate) struct Half {
    pub(crate) depth: wgpu::TextureView,
    rough: wgpu::TextureView,
    pub(crate) open: wgpu::TextureView,
    groups: [wgpu::BindGroup; 2],
}

impl Corners {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("corners.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let read = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("corners"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, read(wgpu::TextureSampleType::Depth)),
                entry(
                    2,
                    read(wgpu::TextureSampleType::Float { filterable: false }),
                ),
            ],
        });
        let over = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("corners"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let programs = ["fs_corners", "fs_smooth"].map(|entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("corners"),
                layout: Some(&over),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_all"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: OPEN,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        Self {
            how: buffer(device, "corners", std::mem::size_of::<How>() as u64),
            layout,
            programs,
        }
    }

    /// Pictures for one of `size`.
    pub(crate) fn half(&self, device: &wgpu::Device, size: [u32; 2]) -> Half {
        let size = size.map(|n| n.div_ceil(2).max(1));
        let depth = texture(device, "how far off, half as big", size, 1, DEPTH);
        let [rough, open] =
            ["corners, rough", "corners"].map(|label| texture(device, label, size, 1, OPEN));
        // The first writes what the second reads, and reads the other.
        let groups = [&open, &rough].map(|read| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("corners"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.how.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(read),
                    },
                ],
            })
        });
        Half {
            depth,
            rough,
            open,
            groups,
        }
    }

    /// Has them be worked out for what `eye` sees in a picture of `size`.
    pub(crate) fn ready(&self, queue: &wgpu::Queue, eye: &Eye, size: [u32; 2]) {
        let [across, up] = eye.edges(size);
        let (by, is_flat) = match eye.deep() {
            Deep::Near(near) => (near, 0.0),
            Deep::Flat(all) => (all, 1.0),
        };
        let how = How {
            seen: [across, up, by, is_flat],
            round: [ROUND, MOST, 0.0, 0.0],
        };
        queue.write_buffer(&self.how, 0, bytemuck::bytes_of(&how));
    }

    /// Works them out into `half`, whose picture of how far off things are is drawn.
    pub(crate) fn draw(&self, encoder: &mut wgpu::CommandEncoder, half: &Half) {
        let into = [&half.rough, &half.open];
        for ((program, group), view) in self.programs.iter().zip(&half.groups).zip(into) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("corners"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(program);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
