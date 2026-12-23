//! Lights drawn over the dark: every light's shape added up over how dark
//! the level is, then multiplied over its picture ([`crate::Renderer::shade`]).

use crate::{Camera, FORMAT, Target};
use bytemuck::{Pod, Zeroable};

/// A light to draw: what it shines on.
#[derive(Debug, Clone, PartialEq)]
pub struct LightShape {
    /// Where it shines from, in the world.
    pub at: [f32; 2],
    /// How far it reaches, in units: it fades to nothing there.
    pub reach: f32,
    /// Its colour, as bright as it is.
    pub colour: [f32; 3],
    /// The edge of what it shines on, going round, in the world.
    pub edge: Vec<[f32; 2]>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 2],
    out: [f32; 2],
    colour: [f32; 3],
}

impl Vertex {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x3],
    };
}

/// The triangles of `lights` seen through `camera` in a picture `size`
/// pixels.
fn triangles(lights: &[LightShape], camera: &Camera, size: [u32; 2]) -> Vec<Vertex> {
    let [sx, sy, ox, oy] = camera.to_clip(size);
    let mut out = Vec::new();
    for light in lights {
        let reach = light.reach.max(f32::EPSILON);
        let vertex = |[x, y]: [f32; 2]| Vertex {
            position: [x * sx + ox, y * sy + oy],
            out: [(x - light.at[0]) / reach, (y - light.at[1]) / reach],
            colour: light.colour,
        };
        for (n, a) in light.edge.iter().enumerate() {
            let b = light.edge[(n + 1) % light.edge.len()];
            out.extend([vertex(light.at), vertex(*a), vertex(b)]);
        }
    }
    out
}

/// The programs that draw lights, and the picture they're added up in.
#[derive(Debug)]
pub(crate) struct Lights {
    adding: wgpu::RenderPipeline,
    laying: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sum: Option<(Target, wgpu::BindGroup)>,
    corners: Option<wgpu::Buffer>,
}

impl Lights {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("lights.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lights layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let program = |label,
                       groups: &[Option<&wgpu::BindGroupLayout>],
                       entries: [&str; 2],
                       buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                       blend| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(entries[0]),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entries[1]),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let blend = |src_factor, dst_factor| {
            let part = wgpu::BlendComponent {
                src_factor,
                dst_factor,
                operation: wgpu::BlendOperation::Add,
            };
            wgpu::BlendState {
                color: part,
                alpha: part,
            }
        };
        use wgpu::BlendFactor::{Dst, One, Zero};
        Self {
            adding: program(
                "lights added up",
                &[],
                ["vs_light", "fs_light"],
                &[Some(Vertex::LAYOUT)],
                blend(One, One),
            ),
            laying: program(
                "lights laid over",
                &[Some(&layout)],
                ["vs_all", "fs_all"],
                &[],
                blend(Dst, Zero),
            ),
            layout,
            sum: None,
            corners: None,
        }
    }

    /// Lays `lights`, over a level as dark as `dark`, over what `target`
    /// shows, seen through `camera`.
    pub(crate) fn shade(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &Target,
        camera: &Camera,
        dark: [f32; 3],
        lights: &[LightShape],
    ) {
        let corners = triangles(lights, camera, target.size());
        let bytes: &[u8] = bytemuck::cast_slice(&corners);
        if self
            .corners
            .as_ref()
            .is_none_or(|b| b.size() < bytes.len() as u64)
        {
            self.corners = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lights"),
                size: (bytes.len() as u64).max(4096).next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if self
            .sum
            .as_ref()
            .is_none_or(|(sum, _)| sum.size() != target.size())
        {
            let sum = Target::new(device, target.size());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lights"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(sum.view()),
                }],
            });
            self.sum = Some((sum, group));
        }
        let (Some(buffer), Some((sum, group))) = (&self.corners, &self.sum) else {
            return;
        };
        if !bytes.is_empty() {
            queue.write_buffer(buffer, 0, bytes);
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("lights"),
        });
        let [r, g, b] = dark.map(f64::from);
        let cleared = wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 });
        for (view, load, laying) in [
            (sum.view(), cleared, false),
            (target.view(), wgpu::LoadOp::Load, true),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lights"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if laying {
                pass.set_pipeline(&self.laying);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            } else if !corners.is_empty() {
                pass.set_pipeline(&self.adding);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..corners.len() as u32, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}
