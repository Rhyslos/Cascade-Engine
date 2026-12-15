//! Draws Veer's 2D world into an off-screen picture: sprites, seen through
//! a [`Camera`]. The window then shows that picture, so later it can be
//! scaled pixel-perfect or used anywhere.
//!
//! - [`Renderer`] holds what the GPU needs once: the drawing program and
//!   the pictures uploaded to it ([`Renderer::add_picture`]).
//! - [`Target`] is a picture to draw into, the size of a viewport.
//! - [`Sprite`] is one picture placed in the world, standing on its
//!   bottom middle (its feet), so it sits where it's placed.
//! - [`PixelSettings`] say how many game pixels make a world unit, the
//!   resolution the game is drawn at, and how that picture is scaled to
//!   fill the window ([`PixelSettings::fit`]).
//!
//! Sprites are drawn in [`Sprite::order`]: by layer, then by depth, then
//! by their feet, so within a layer whoever stands lower on screen is in
//! front, and a character walks behind a tree and in front of it again.

mod camera;
mod pixels;

pub use camera::{Camera, ZOOMS};
pub use pixels::{Fit, PixelSettings, Scaling};

use bytemuck::{Pod, Zeroable};

/// The pictures' and targets' format: 8 bits per channel, written as
/// stored, so a picture shows exactly the pixels it was given.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A picture uploaded to the GPU, by its number in the [`Renderer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PictureId(usize);

impl PictureId {
    /// The `n`th picture added, counting from 0. A sprite showing one that
    /// wasn't added is left out when drawing.
    pub fn nth(n: usize) -> Self {
        Self(n)
    }
}

/// One picture placed in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    /// The picture it shows.
    pub picture: PictureId,
    /// Where its feet (the picture's bottom middle) are, in world units.
    pub position: [f32; 2],
    /// Its size times its picture's: 1 as drawn.
    pub scale: f32,
    /// Its layer: a higher layer is always in front of a lower one.
    pub layer: i32,
    /// Within a layer, a higher depth is in front, whatever its feet say:
    /// for something that must be in front of what stands beside it, such
    /// as a hat on a head.
    pub depth: f32,
    /// Turned about its feet, in radians, anticlockwise.
    pub rotation: f32,
    /// Mirrored left to right (before it's turned).
    pub flip_x: bool,
    /// Multiplied with each pixel: red, green, blue, see-through (0 to 1).
    pub tint: [f32; 4],
    /// A colour laid over each pixel after the tint, by its own
    /// see-through (0 for none, 1 for all of it): white at 0.8 makes a
    /// picture flash nearly white. Its outline and see-through stay.
    pub flash: [f32; 4],
    /// The part of its picture it shows, in the picture's pixels: left,
    /// top, width, height. The whole picture if none.
    pub part: Option<[u32; 4]>,
    /// Where it's sorted by, in place of its feet's height: a skeleton's
    /// pictures all sort by their entity's feet, so they keep their own
    /// order among themselves.
    pub sorted_at: Option<f32>,
}

impl Sprite {
    /// `picture` with its feet at `position`, as drawn.
    pub fn new(picture: PictureId, position: [f32; 2]) -> Self {
        Self {
            picture,
            position,
            scale: 1.0,
            layer: 0,
            depth: 0.0,
            rotation: 0.0,
            flip_x: false,
            tint: [1.0; 4],
            flash: [0.0; 4],
            part: None,
            sorted_at: None,
        }
    }

    /// Whether this sprite is drawn before `other`: by layer, then depth,
    /// then by its feet (or where it's `sorted_at`), the higher up drawn
    /// first so the lower one is in front. Sprites equal in all three keep
    /// the order they were given.
    pub fn order(&self, other: &Self) -> std::cmp::Ordering {
        let feet = |s: &Self| s.sorted_at.unwrap_or(s.position[1]);
        self.layer
            .cmp(&other.layer)
            .then(self.depth.total_cmp(&other.depth))
            .then(feet(other).total_cmp(&feet(self)))
    }
}

/// One sprite as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Instance {
    feet: [f32; 2],
    size: [f32; 2],
    turn: [f32; 2],
    part: [f32; 4],
    tint: [f32; 4],
    flash: [f32; 4],
}

impl Instance {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Instance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Float32x4,
            5 => Float32x4
        ],
    };
}

/// A picture on the GPU.
#[derive(Debug)]
struct Picture {
    size: [u32; 2],
    /// Bound with the sharp sampler, and with the smooth one.
    sharp: wgpu::BindGroup,
    smooth: wgpu::BindGroup,
}

/// A picture to draw into, the size of a viewport.
#[derive(Debug)]
pub struct Target {
    size: [u32; 2],
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Target {
    /// A target `size` pixels (at least one each way).
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let size = [size[0].max(1), size[1].max(1)];
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport picture"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            size,
            texture,
            view,
        }
    }

    /// Its size, in pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// What the window shows: the finished picture.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// The picture itself, for reading it back in tests.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}

/// What the GPU needs to draw sprites, made once.
#[derive(Debug)]
pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    picture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Blends between a picture's pixels when it's drawn bigger: for
    /// high-resolution art rather than pixel art.
    smooth_sampler: wgpu::Sampler,
    /// Whether pictures are drawn smooth.
    smooth: bool,
    camera: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    pictures: Vec<Picture>,
    /// The last frame drawn: how long getting its sprites ready took (in
    /// order, worked out and handed over), and how many draw commands it
    /// gave the GPU. For the speed test.
    last: Last,
}

/// What the last frame drawn cost before the GPU (see [`Renderer::last`]).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Last {
    /// Getting the sprites ready, in milliseconds.
    pub ready_ms: f64,
    /// Draw commands given to the GPU: one for each run of neighbours with
    /// the same picture.
    pub commands: usize,
}

impl Renderer {
    /// Makes the drawing program on `device`.
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sprite.wgsl"));
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("picture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite layout"),
            bind_group_layouts: &[Some(&camera_layout), Some(&picture_layout)],
            immediate_size: 0,
        });
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(Instance::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // Pixel art stays sharp: nearest pixel, never blurred.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprite sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            // Shrunk below one screen pixel a texel (an editor zoomed far
            // out), neighbours are blended rather than rows dropped. Drawn
            // at its size or bigger, as a game is, every pixel stays sharp.
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let smooth_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth sprite sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let capacity = 64;
        Self {
            pipeline,
            picture_layout,
            sampler,
            smooth_sampler,
            smooth: false,
            camera,
            camera_group,
            instances: instance_buffer(device, capacity),
            capacity,
            pictures: Vec::new(),
            last: Last::default(),
        }
    }

    /// What the last frame drawn cost before the GPU.
    pub fn last(&self) -> Last {
        self.last
    }

    /// Uploads a picture `size` pixels, given as rows of red, green, blue
    /// and see-through bytes from the top. A `pixels` of the wrong length
    /// gives nothing.
    pub fn add_picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: [u32; 2],
        pixels: &[u8],
    ) -> Option<PictureId> {
        let expected = (size[0] as usize)
            .checked_mul(size[1] as usize)?
            .checked_mul(4)?;
        if size[0] == 0 || size[1] == 0 || pixels.len() != expected {
            return None;
        }
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: Some(size[1]),
            },
            extent,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = |sampler: &wgpu::Sampler| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("picture"),
                layout: &self.picture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };
        let sharp = bind(&self.sampler);
        let smooth = bind(&self.smooth_sampler);
        self.pictures.push(Picture {
            size,
            sharp,
            smooth,
        });
        Some(PictureId(self.pictures.len() - 1))
    }

    /// Draws pictures smooth (blended between their pixels when drawn
    /// bigger, for high-resolution art) or sharp (pixel art, the
    /// default).
    pub fn set_smooth_pictures(&mut self, smooth: bool) {
        self.smooth = smooth;
    }

    /// A picture's size in pixels, if it's one of this renderer's.
    pub fn picture_size(&self, id: PictureId) -> Option<[u32; 2]> {
        self.pictures.get(id.0).map(|p| p.size)
    }

    /// Draws `sprites` through `camera` into `target`, over `background`
    /// (red, green, blue, see-through, 0 to 1). Never waits for the GPU.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &Target,
        camera: &Camera,
        sprites: &[Sprite],
        background: [f32; 4],
    ) {
        let ready = std::time::Instant::now();
        let mut ordered: Vec<&Sprite> = sprites
            .iter()
            .filter(|s| s.picture.0 < self.pictures.len())
            .collect();
        ordered.sort_by(|a, b| a.order(b));
        let instances: Vec<Instance> = ordered
            .iter()
            .map(|s| self.instance(s, camera.pixels_per_unit))
            .collect();
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.instances = instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
        self.last.ready_ms = ready.elapsed().as_secs_f64() * 1000.0;
        self.last.commands = 0;
        queue.write_buffer(
            &self.camera,
            0,
            bytemuck::cast_slice(&camera.to_clip(target.size)),
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sprites"),
        });
        {
            let [r, g, b, a] = background.map(f64::from);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sprites"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            // Neighbours with the same picture are drawn in one go.
            let mut start = 0;
            while start < ordered.len() {
                let picture = ordered[start].picture;
                let end = ordered[start..]
                    .iter()
                    .position(|s| s.picture != picture)
                    .map_or(ordered.len(), |n| start + n);
                let shown = &self.pictures[picture.0];
                let group = if self.smooth {
                    &shown.smooth
                } else {
                    &shown.sharp
                };
                pass.set_bind_group(1, group, &[]);
                pass.draw(0..6, start as u32..end as u32);
                self.last.commands += 1;
                start = end;
            }
        }
        queue.submit([encoder.finish()]);
    }

    /// `sprite` as the shader reads it, its picture shown `pixels_per_unit`
    /// pixels to a world unit.
    fn instance(&self, sprite: &Sprite, pixels_per_unit: f32) -> Instance {
        let size = self.pictures[sprite.picture.0].size;
        let [left, top, wide, high] = shown_part(sprite.part, size);
        let units = sprite.scale / pixels_per_unit.max(f32::EPSILON);
        let width = wide as f32 * units;
        let height = high as f32 * units;
        let across = size[0].max(1) as f32;
        let down = size[1].max(1) as f32;
        let (u0, u1) = (left as f32 / across, (left + wide) as f32 / across);
        let (v0, v1) = (top as f32 / down, (top + high) as f32 / down);
        let part = if sprite.flip_x {
            [u1, v0, u0, v1]
        } else {
            [u0, v0, u1, v1]
        };
        Instance {
            feet: sprite.position,
            size: [width, height],
            turn: if sprite.rotation.is_finite() {
                [sprite.rotation.cos(), sprite.rotation.sin()]
            } else {
                [1.0, 0.0]
            },
            part,
            tint: sprite.tint,
            flash: sprite.flash,
        }
    }
}

/// The part of a picture `size` pixels that `part` asks for, kept inside
/// the picture: the whole picture if none, or if it asks for nothing
/// inside it.
pub fn shown_part(part: Option<[u32; 4]>, size: [u32; 2]) -> [u32; 4] {
    let whole = [0, 0, size[0], size[1]];
    let Some([left, top, wide, high]) = part else {
        return whole;
    };
    let left = left.min(size[0]);
    let top = top.min(size[1]);
    let wide = wide.min(size[0] - left);
    let high = high.min(size[1] - top);
    if wide == 0 || high == 0 {
        whole
    } else {
        [left, top, wide, high]
    }
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprites"),
        size: (capacity * std::mem::size_of::<Instance>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests;

/// What the speed test's drawing found: the middle frame's time, how
/// long getting its sprites ready took, and how many draw commands it gave
/// the GPU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawing {
    /// The middle frame's time, drawing finished, in milliseconds.
    pub frame_ms: f64,
    /// Of that, getting its sprites ready before the GPU.
    pub ready_ms: f64,
    /// The draw commands it gave the GPU.
    pub commands: usize,
}

/// The speed test's drawing (the editor's File › Speed test…): `count`
/// sprites of `pictures` small pictures (one to four), spread over a 1280
/// by 720 picture that's never shown, drawn `frames` times, each time
/// waited for until the GPU has finished, so the time is the drawing's own
/// and not just handing it over. The middle frame's; none if the GPU
/// can't be waited for.
pub fn time_drawing(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    count: usize,
    pictures: u8,
    frames: usize,
) -> Option<Drawing> {
    let mut renderer = Renderer::new(device);
    let side = 16u32;
    let pictures: Vec<PictureId> = (0..pictures.clamp(1, 4))
        .filter_map(|n| {
            let pixel = [60 + 50 * n, 200 - 40 * n, 120, 255];
            let pixels: Vec<u8> = (0..side * side).flat_map(|_| pixel).collect();
            renderer.add_picture(device, queue, [side, side], &pixels)
        })
        .collect();
    if pictures.is_empty() {
        return None;
    }
    let target = Target::new(device, [1280, 720]);
    let camera = Camera {
        pixels_per_unit: 16.0,
        ..Camera::default()
    };
    // Spread over the view (80 by 45 units), each a little apart, in a
    // pattern that looks random so neighbours' pictures differ.
    let sprites: Vec<Sprite> = (0..count)
        .map(|n| {
            let a = (n as u32).wrapping_mul(0x9e37_79b9);
            let x = (a % 8_000) as f32 / 100.0 - 40.0;
            let y = ((a >> 13) % 4_500) as f32 / 100.0 - 22.5;
            Sprite {
                rotation: (n % 7) as f32 * 0.3,
                ..Sprite::new(pictures[(a >> 7) as usize % pictures.len()], [x, y])
            }
        })
        .collect();
    let mut took = Vec::with_capacity(frames);
    for _ in 0..frames.max(1) + 2 {
        let start = std::time::Instant::now();
        renderer.draw(
            device,
            queue,
            &target,
            &camera,
            &sprites,
            [0.1, 0.1, 0.1, 1.0],
        );
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        took.push((start.elapsed().as_secs_f64() * 1000.0, renderer.last()));
    }
    // The first two make the GPU's buffers: not counted.
    let mut took = took.split_off(2);
    took.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (frame_ms, last) = took.get(took.len() / 2).copied()?;
    Some(Drawing {
        frame_ms,
        ready_ms: last.ready_ms,
        commands: last.commands,
    })
}
