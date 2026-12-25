//! What a game's window is painted with. It draws what the interface's own
//! renderer would, as quickly as a computer without a graphics card can: that
//! one works out more for each pixel than a game needs, and there it's most of
//! a frame.

use eframe::egui::epaint::{ClippedPrimitive, Primitive, Vertex};
use eframe::egui::{Rect, TextureFilter, TextureId, TextureOptions};
use eframe::egui_wgpu::{Renderer, ScreenDescriptor, wgpu};

/// Paints windows of one card.
pub(crate) struct WindowPainter {
    pipelines: Pipelines,
    size: wgpu::Buffer,
    group: wgpu::BindGroup,
    corners: wgpu::Buffer,
    order: wgpu::Buffer,
}

/// How pictures are read.
enum Pipelines {
    /// As a card does.
    Sampled(wgpu::RenderPipeline),
    /// By hand, without a card: smooth, and with every pixel sharp.
    ByHand {
        smooth: wgpu::RenderPipeline,
        sharp: wgpu::RenderPipeline,
    },
}

impl Pipelines {
    /// The one for a picture shown as `options` say.
    fn of(&self, options: Option<TextureOptions>) -> &wgpu::RenderPipeline {
        match self {
            Self::Sampled(pipeline) => pipeline,
            Self::ByHand { smooth, sharp } => {
                let is_sharp =
                    options.is_none_or(|how| how.magnification == TextureFilter::Nearest);
                if is_sharp { sharp } else { smooth }
            }
        }
    }
}

/// Something to draw, in the order it was laid out.
enum Piece<'a> {
    /// Triangles, from one place in the buffers to another.
    Shape {
        clip: Rect,
        picture: TextureId,
        order: std::ops::Range<u32>,
    },
    /// Something with a drawing of its own.
    Own(&'a ClippedPrimitive),
}

/// Room for `bytes` in a buffer used as `usage`.
fn buffer(device: &wgpu::Device, bytes: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("a game's window"),
        size: bytes.next_power_of_two().max(1 << 14) as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Puts `bytes` in `buffer`, or a bigger one in its place.
fn put(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    into: &mut wgpu::Buffer,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) {
    if into.size() < bytes.len() as u64 {
        *into = buffer(device, bytes.len(), usage);
    }
    if !bytes.is_empty() {
        queue.write_buffer(into, 0, bytes);
    }
}

/// The part of a window of `size` pixels that `clip`, in points, is: its
/// corner and its size, none when there's nothing of it.
fn pixels_in(clip: Rect, per_point: f32, size: [u32; 2]) -> Option<[u32; 4]> {
    let within =
        |points: f32, most: u32| (points * per_point).round().clamp(0.0, most as f32) as u32;
    let (left, right) = (within(clip.left(), size[0]), within(clip.right(), size[0]));
    let (top, bottom) = (within(clip.top(), size[1]), within(clip.bottom(), size[1]));
    (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
}

impl WindowPainter {
    /// For windows whose colours are kept as `format`: none where that isn't
    /// as the interface has them, and its own renderer is needed. `by_hand`
    /// is quickest without a card.
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        by_hand: bool,
    ) -> Option<Self> {
        if format.is_srgb() {
            return None;
        }
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let of_window = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("a game's window"),
            entries: &[entry(
                0,
                wgpu::ShaderStages::VERTEX,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        });
        // As the interface's own, whose pictures are bound here.
        let of_picture = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("a picture in a game's window"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("a game's window"),
            bind_group_layouts: &[Some(&of_window), Some(&of_picture)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("window_painter.wgsl"));
        let over = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("a game's window"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState {
                            color: over(
                                wgpu::BlendFactor::One,
                                wgpu::BlendFactor::OneMinusSrcAlpha,
                            ),
                            alpha: over(
                                wgpu::BlendFactor::OneMinusDstAlpha,
                                wgpu::BlendFactor::One,
                            ),
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = if by_hand {
            Pipelines::ByHand {
                smooth: pipeline("smooth_by_hand"),
                sharp: pipeline("sharp_by_hand"),
            }
        } else {
            Pipelines::Sampled(pipeline("shape"))
        };
        let size = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a game's window's size"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a game's window"),
            layout: &of_window,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: size.as_entire_binding(),
            }],
        });
        Some(Self {
            pipelines,
            size,
            group,
            corners: buffer(device, 0, wgpu::BufferUsages::VERTEX),
            order: buffer(device, 0, wgpu::BufferUsages::INDEX),
        })
    }

    /// Paints what was laid out as `jobs` over all of `view`, its pictures
    /// being those `renderer` has: what's to be done, and before it what the
    /// drawings of their own in it need.
    pub(crate) fn paint(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        renderer: &mut Renderer,
        view: &wgpu::TextureView,
        jobs: &[ClippedPrimitive],
        screen: &ScreenDescriptor,
    ) -> Vec<wgpu::CommandBuffer> {
        let mut corners: Vec<Vertex> = Vec::new();
        let mut order: Vec<u32> = Vec::new();
        let mut own = Vec::new();
        let mut pieces: Vec<Piece<'_>> = Vec::new();
        for job in jobs {
            let mesh = match &job.primitive {
                Primitive::Mesh(mesh) => mesh,
                Primitive::Callback(_) => {
                    own.push(job.clone());
                    pieces.push(Piece::Own(job));
                    continue;
                }
            };
            let (first, start) = (corners.len() as u32, order.len() as u32);
            corners.extend_from_slice(&mesh.vertices);
            order.extend(mesh.indices.iter().map(|n| first + n));
            pieces.push(Piece::Shape {
                clip: job.clip_rect,
                picture: mesh.texture_id,
                order: start..order.len() as u32,
            });
        }
        let points = screen
            .size_in_pixels
            .map(|side| side as f32 / screen.pixels_per_point);
        queue.write_buffer(
            &self.size,
            0,
            bytemuck::cast_slice(&[points[0], points[1], 0.0, 0.0]),
        );
        let as_corners = wgpu::BufferUsages::VERTEX;
        put(
            device,
            queue,
            &mut self.corners,
            bytemuck::cast_slice(&corners),
            as_corners,
        );
        let as_order = wgpu::BufferUsages::INDEX;
        put(
            device,
            queue,
            &mut self.order,
            bytemuck::cast_slice(&order),
            as_order,
        );

        let mut encoder = device.create_command_encoder(&Default::default());
        let before = renderer.update_buffers(device, queue, &mut encoder, &own, screen);
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a game's window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            })
            .forget_lifetime();
        let [w, h] = screen.size_in_pixels;
        // One with a drawing of its own leaves the pass as it likes.
        let mut is_set = false;
        for piece in pieces {
            let (clip, picture, order) = match piece {
                Piece::Own(job) => {
                    renderer.render(&mut pass, std::slice::from_ref(job), screen);
                    is_set = false;
                    continue;
                }
                Piece::Shape {
                    clip,
                    picture,
                    order,
                } => (clip, picture, order),
            };
            let clip = pixels_in(clip, screen.pixels_per_point, screen.size_in_pixels);
            let (Some([x, y, wide, high]), Some(picture)) = (clip, renderer.texture(&picture))
            else {
                continue;
            };
            if !is_set {
                is_set = true;
                pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_vertex_buffer(0, self.corners.slice(..));
                pass.set_index_buffer(self.order.slice(..), wgpu::IndexFormat::Uint32);
            }
            pass.set_pipeline(self.pipelines.of(picture.options));
            pass.set_scissor_rect(x, y, wide, high);
            pass.set_bind_group(1, &picture.bind_group, &[]);
            pass.draw_indexed(order, 0, 0..1);
        }
        drop(pass);
        before.into_iter().chain([encoder.finish()]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn a_clip_is_kept_within_the_window() {
        let clip = Rect::from_min_max(pos2(-5.0, 10.0), pos2(50.0, 900.0));
        assert_eq!(pixels_in(clip, 2.0, [80, 60]), Some([0, 20, 80, 40]));
        let past = Rect::from_min_max(pos2(90.0, 0.0), pos2(95.0, 10.0));
        assert_eq!(pixels_in(past, 1.0, [80, 60]), None);
        assert_eq!(pixels_in(Rect::NOTHING, 1.0, [80, 60]), None);
        assert_eq!(
            pixels_in(Rect::EVERYTHING, 1.0, [80, 60]),
            Some([0, 0, 80, 60])
        );
    }
}
