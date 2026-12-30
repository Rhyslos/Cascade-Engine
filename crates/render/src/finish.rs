//! The finished picture in 3D: a brightness that settles as eyes do, a glow round
//! what's bright, and its colours, from a picture kept in more light than a screen
//! shows.

use crate::FORMAT;
use crate::solid::{buffer, texture};
use bytemuck::{Pod, Zeroable};
use std::sync::atomic::{AtomicU32, Ordering};

/// What a picture's kept in till it's finished: each colour's light, as its square root.
pub(crate) const BRIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The most glows laid over each other, each twice as wide as the last.
const MOST: usize = 6;
/// How fast the eye gets used to a brighter picture and to a darker one: how much of
/// the way it has left it goes in a second.
const SETTLES: [f32; 2] = [2.5, 0.9];

/// How a picture's finished.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finish {
    /// Its brightness settles, as eyes get used to light and dark. Otherwise it stays.
    pub settles: bool,
    /// How much what's bright glows: 0 not at all.
    pub glow: f32,
    /// How warm: -1 cold, 1 warm.
    pub warmth: f32,
    /// How colourful: 0 grey, 1 as it is.
    pub colourful: f32,
    /// How far apart dark and bright are: 1 as they are.
    pub contrast: f32,
    /// The colour its dark parts lean to: grey for none.
    pub dark: [f32; 3],
    /// The colour its bright parts lean to.
    pub bright: [f32; 3],
    /// How much darker its edges are, from 0 to 1.
    pub edges: f32,
}

impl Default for Finish {
    fn default() -> Self {
        Self {
            settles: false,
            glow: 0.0,
            warmth: 0.0,
            colourful: 1.0,
            contrast: 1.0,
            dark: [0.5; 3],
            bright: [0.5; 3],
            edges: 0.0,
        }
    }
}

/// How the next picture's finished.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finishing {
    /// How it looks.
    pub how: Finish,
    /// How long since the last, in seconds, for a brightness that settles. None for
    /// it to settle at once.
    pub passed: Option<f32>,
    /// It's plain this far across, as a share of the picture.
    pub plain_to: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct How {
    grade: [f32; 4],
    dark: [f32; 4],
    bright: [f32; 4],
    line: [f32; 4],
}

/// What a colour's multiplied by to lean to `to`, as bright as it was.
fn leaning([r, g, b]: [f32; 3]) -> [f32; 3] {
    let all = (r + g + b) / 3.0;
    if all < 0.004 {
        return [1.0; 3];
    }
    [r, g, b].map(|c| (c / all).clamp(0.0, 3.0))
}

/// The programs that finish pictures.
#[derive(Debug)]
pub(crate) struct Finisher {
    how: wgpu::Buffer,
    reader: wgpu::Sampler,
    layout: wgpu::BindGroupLayout,
    half: wgpu::RenderPipeline,
    eye: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    smaller: wgpu::RenderPipeline,
    bigger: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
}

/// The pictures of one size it's worked out in.
#[derive(Debug)]
pub(crate) struct Unfinished {
    /// What's drawn into: a picture smooth at its edges, if there is one, and what
    /// that's made plain in.
    pub(crate) many: Option<wgpu::TextureView>,
    pub(crate) one: wgpu::TextureView,
    /// Half as big each time.
    halves: Vec<wgpu::TextureView>,
    /// How much light the eye lets in, now and the time before.
    eyes: [wgpu::TextureView; 2],
    /// What each step reads, for either eye being the one before.
    groups: [Groups; 2],
    /// How many times it's been drawn.
    times: AtomicU32,
}

#[derive(Debug)]
struct Groups {
    half: wgpu::BindGroup,
    eye: wgpu::BindGroup,
    /// Reading each half.
    halves: Vec<wgpu::BindGroup>,
    finish: wgpu::BindGroup,
}

impl Finisher {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("finish"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("tone.wgsl"), include_str!("finish.wgsl")).into(),
            ),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let read = |filterable| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(2, read(true)),
                entry(3, read(true)),
                entry(4, read(false)),
            ],
        });
        let over = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("finish"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let program = |entry, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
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
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let adds = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let adds = wgpu::BlendState {
            color: adds,
            alpha: adds,
        };
        Self {
            how: buffer(device, "finish", std::mem::size_of::<How>() as u64),
            reader: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("finish"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            half: program("fs_half", BRIGHT, None),
            eye: program("fs_eye", BRIGHT, None),
            bright: program("fs_bright", BRIGHT, None),
            smaller: program("fs_smaller", BRIGHT, None),
            bigger: program("fs_bigger", BRIGHT, Some(adds)),
            finish: program("fs_finish", FORMAT, None),
            layout,
        }
    }

    /// Pictures for one of `size`, with as many `samples` at its edges.
    pub(crate) fn unfinished(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        samples: u32,
    ) -> Unfinished {
        let one = texture(device, "3D, unfinished", size, 1, BRIGHT);
        let many =
            (samples > 1).then(|| texture(device, "3D, unfinished, smooth", size, samples, BRIGHT));
        let mut halves = Vec::new();
        let mut half = size;
        while halves.len() <= MOST && (halves.is_empty() || half.iter().all(|n| *n > 4)) {
            half = half.map(|n| n.div_ceil(2).max(1));
            halves.push(texture(device, "glow", half, 1, BRIGHT));
        }
        let eyes = [0, 1].map(|_| texture(device, "how used to it eyes are", [1; 2], 1, BRIGHT));
        let group = |[from_it, glows, eye]: [&wgpu::TextureView; 3]| {
            let seen = wgpu::BindingResource::TextureView;
            let all = [
                self.how.as_entire_binding(),
                wgpu::BindingResource::Sampler(&self.reader),
                seen(from_it),
                seen(glows),
                seen(eye),
            ];
            let entries: Vec<wgpu::BindGroupEntry<'_>> = (0..)
                .zip(all)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("finish"),
                layout: &self.layout,
                entries: &entries,
            })
        };
        let groups = [0, 1].map(|n: usize| {
            let (was, now) = (&eyes[n], &eyes[1 - n]);
            Groups {
                half: group([&one, &one, was]),
                eye: group([&halves[0], &halves[0], was]),
                halves: halves.iter().map(|half| group([half, half, now])).collect(),
                finish: group([&one, &halves[usize::from(halves.len() > 1)], now]),
            }
        });
        Unfinished {
            many,
            one,
            halves,
            eyes,
            groups,
            times: AtomicU32::new(0),
        }
    }

    /// Told how the next picture's finished: `own` is what it's drawn in.
    pub(crate) fn ready(&self, queue: &wgpu::Queue, own: &Unfinished, finishing: &Finishing) {
        let how = &finishing.how;
        let is_first = own.times.load(Ordering::Relaxed) == 0;
        let [brighter, darker] = SETTLES.map(|fast| match finishing.passed {
            Some(passed) if !is_first => 1.0 - (-fast * passed.max(0.0)).exp(),
            _ => 1.0,
        });
        let four = |[r, g, b]: [f32; 3], more: f32| [r, g, b, more];
        // As many glows as there are, together as bright as one and a half.
        let glow = how.glow.max(0.0) * 1.5 / (own.halves.len() - 1).max(1) as f32;
        let how = How {
            grade: [how.warmth, how.colourful, how.contrast, how.edges],
            dark: four(leaning(how.dark), glow),
            bright: four(leaning(how.bright), f32::from(u8::from(how.settles))),
            line: [finishing.plain_to, brighter, darker, 0.0],
        };
        queue.write_buffer(&self.how, 0, bytemuck::bytes_of(&how));
    }

    /// Finishes what's drawn in `own` into `target`.
    pub(crate) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        own: &Unfinished,
        glows: bool,
        target: &wgpu::TextureView,
    ) {
        let was = (own.times.fetch_add(1, Ordering::Relaxed) % 2) as usize;
        let groups = &own.groups[was];
        let mut step = |program, group: &wgpu::BindGroup, into, keeps: bool| {
            let load = if keeps {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: into,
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
            pass.set_pipeline(program);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        step(&self.half, &groups.half, &own.halves[0], false);
        step(&self.eye, &groups.eye, &own.eyes[1 - was], false);
        if glows {
            for n in 1..own.halves.len() {
                let program = if n == 1 { &self.bright } else { &self.smaller };
                step(program, &groups.halves[n - 1], &own.halves[n], false);
            }
            for n in (2..own.halves.len()).rev() {
                step(&self.bigger, &groups.halves[n], &own.halves[n - 1], true);
            }
        }
        step(&self.finish, &groups.finish, target, false);
    }
}
