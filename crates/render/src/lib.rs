//! Draws Cascade's worlds into an off-screen picture: 2D's sprites, seen
//! through a [`Camera`], and 3D's solid shapes ([`solid`]), seen by an
//! [`eye::Eye`]. The window then shows that picture, so later it can be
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
//! Sprites are drawn in [`Sprite::order`]: by layer, then by their order
//! in it, then by depth, then (on a layer that sorts by feet) by their
//! feet, so whoever stands lower on screen is in front, and a character
//! walks behind a tree and in front of it again.

mod camera;
mod corners;
pub mod eye;
pub mod finish;
mod lamps;
mod lights;
mod pixels;
pub mod solid;
mod suns;

pub use camera::{Camera, ZOOMS};
pub use lamps::{Lamp, MOST_LAMPS};
pub use lights::LightShape;
pub use pixels::{Fit, PixelSettings, Scaling, ShapeFit, Shapes};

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
    /// Stretched across and up on top of its size, before it's turned:
    /// `[1, 1]` as drawn, `[0.5, 1]` half as wide (a bar half full).
    pub stretch: [f32; 2],
    /// Its layer: a higher layer is always in front of a lower one.
    pub layer: i32,
    /// Its order in its layer: a higher one is in front, before depth and
    /// feet count.
    pub order: i32,
    /// Whether it's sorted by its feet after its order and depth: lower on
    /// screen in front. Otherwise sprites equal in layer, order and depth
    /// keep the order they were given.
    pub by_feet: bool,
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
    /// Whether it adds its light to what's behind, as fire glows, rather
    /// than covering it.
    pub adds: bool,
    /// The part of its picture it shows, in the picture's pixels: left,
    /// top, width, height. The whole picture if none.
    pub part: Option<[u32; 4]>,
    /// Where it's sorted by, in place of its feet's height: a skeleton's
    /// pictures all sort by their entity's feet, so they keep their own
    /// order among themselves.
    pub sorted_at: Option<f32>,
    /// What of its picture it draws.
    pub kind: Kind,
}

/// What of its picture a sprite draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Its rectangle.
    Whole,
    /// A piece of ribbon ([`Sprite::ribbon`]) in place of it: `flash`,
    /// `stretch`, `scale` and `rotation` are its corners and ends, so other
    /// sprites are no bigger for it.
    Ribbon(Slice),
    /// Only a piece of its rectangle ([`Sprite::shard`]): `flash` is that
    /// piece's corners, and its own flash is here, each from 0
    /// to 255.
    Shard([u8; 4]),
}

/// A place in a picture's part as one number, with room for a 4,096th of it
/// each way: exact, as an `f32` holds that many.
fn packed([x, y]: [f32; 2]) -> f32 {
    let whole = |v: f32| (v.clamp(0.0, 1.0) * 4095.0).round();
    whole(x) * 4096.0 + whole(y)
}

/// How much of its picture a piece of ribbon shows, as 65,535ths: a strand's
/// picture is spread over many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slice {
    /// From so far up the picture to so far up.
    Up(Share, Share),
    /// From so far across it to so far across.
    Across(Share, Share),
}

/// From 0 to 1, in 65,535ths: two bytes, as a whole sprite stays small so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share([u8; 2]);

impl Slice {
    /// All of it.
    const ALL: Self = Self::Up(Share([0; 2]), Share([255; 2]));

    /// The two ends, from 0 to 1.
    pub fn ends(self) -> [f32; 2] {
        let (Self::Up(from, to) | Self::Across(from, to)) = self;
        [from, to].map(|v| f32::from(u16::from_le_bytes(v.0)) / f32::from(u16::MAX))
    }
}

/// `share`, from 0 to 1, as a [`Slice`] keeps it.
fn as_share(share: f32) -> Share {
    let whole = (share.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16;
    Share(whole.to_le_bytes())
}

/// `value`, from 0 to 1, as a whole number up to 255.
fn as_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A piece of ribbon: four corners anywhere, fading from one end to the
/// other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ribbon {
    /// Its corners in the world after its sprite's position: the other side
    /// of that end, then the first side and the other of the far end.
    pub to: [[f32; 2]; 3],
    /// How solid each end is, times the sprite's tint.
    pub solid: [f32; 2],
}

impl Sprite {
    /// `picture` with its feet at `position`, as drawn.
    pub fn new(picture: PictureId, position: [f32; 2]) -> Self {
        Self {
            picture,
            position,
            scale: 1.0,
            stretch: [1.0, 1.0],
            layer: 0,
            order: 0,
            by_feet: true,
            depth: 0.0,
            rotation: 0.0,
            flip_x: false,
            tint: [1.0; 4],
            flash: [0.0; 4],
            adds: false,
            part: None,
            sorted_at: None,
            kind: Kind::Whole,
        }
    }

    /// Only the piece of it between four corners, going round, each from 0 to
    /// 1 across and up its picture's part as it's drawn: what a broken thing's
    /// bit shows. The flash it has goes with it.
    pub fn shard(self, [a, b, c, d]: [[f32; 2]; 4]) -> Self {
        Self {
            flash: [a, b, d, c].map(packed),
            kind: Kind::Shard(self.flash.map(as_byte)),
            ..self
        }
    }

    /// The colour laid over it: none for a piece of ribbon.
    pub fn flashed(&self) -> [f32; 4] {
        match self.kind {
            Kind::Whole => self.flash,
            Kind::Ribbon(_) => [0.0; 4],
            Kind::Shard(laid) => laid.map(|v| f32::from(v) / 255.0),
        }
    }

    /// Lays `flash` over it, whatever kind it is but a piece of ribbon.
    pub fn set_flash(&mut self, flash: [f32; 4]) {
        match self.kind {
            Kind::Whole => self.flash = flash,
            Kind::Ribbon(_) => {}
            Kind::Shard(_) => self.kind = Kind::Shard(flash.map(as_byte)),
        }
    }

    /// `picture` as a piece of `ribbon`, its first corner at `position`.
    pub fn ribbon(picture: PictureId, position: [f32; 2], ribbon: Ribbon) -> Self {
        let [near, far, [x, y]] = ribbon.to;
        Self {
            flash: [near[0], near[1], far[0], far[1]],
            stretch: [x, y],
            scale: ribbon.solid[0],
            rotation: ribbon.solid[1],
            kind: Kind::Ribbon(Slice::ALL),
            ..Self::new(picture, position)
        }
    }

    /// The piece of ribbon showing only what's `from` one share of its
    /// picture's part `to` another: up it, or `across` it.
    pub fn sliced(self, across: bool, from: f32, to: f32) -> Self {
        let (from, to) = (as_share(from), as_share(to));
        let slice = if across {
            Slice::Across(from, to)
        } else {
            Slice::Up(from, to)
        };
        match self.kind {
            Kind::Ribbon(_) => Self {
                kind: Kind::Ribbon(slice),
                ..self
            },
            _ => self,
        }
    }

    /// The piece of ribbon it is, if it's one.
    pub fn as_ribbon(&self) -> Option<Ribbon> {
        let [a, b, c, d] = self.flash;
        matches!(self.kind, Kind::Ribbon(_)).then_some(Ribbon {
            to: [[a, b], [c, d], self.stretch],
            solid: [self.scale, self.rotation],
        })
    }

    /// Whether this sprite is drawn before `other`: by layer, then order,
    /// then depth, then, when both sort by feet, by their feet (or where
    /// they're `sorted_at`), the higher up drawn first so the lower one is
    /// in front. Sprites equal in all of them keep the order they were
    /// given.
    pub fn order(&self, other: &Self) -> std::cmp::Ordering {
        let feet = |s: &Self| s.sorted_at.unwrap_or(s.position[1]);
        let by_layer = self
            .layer
            .cmp(&other.layer)
            .then(self.order.cmp(&other.order))
            .then(self.depth.total_cmp(&other.depth));
        if self.by_feet && other.by_feet {
            by_layer.then(feet(other).total_cmp(&feet(self)))
        } else {
            by_layer
        }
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
    /// 1 for one that adds its light, 0 for one that covers; 2 more for a
    /// ribbon, whose corners are in `feet`, `size`, `turn` and the first
    /// half of `flash`, and how solid its ends are in the other half; 4 more
    /// for a shard, its corners packed in `flash`, and 8 more for each 255th
    /// of its own flash: `turn` is its angle, then that flash's colour as one
    /// number.
    adds: f32,
}

impl Instance {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Instance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Float32x4,
            5 => Float32x4, 6 => Float32
        ],
    };
}

/// A picture on the GPU: where it sits in which sheet.
/// A place in a sheet given back: its corner and size, borders and all.
#[derive(Debug, Clone, Copy)]
struct Free {
    sheet: usize,
    at: [u32; 2],
    size: [u32; 2],
}

#[derive(Debug, Clone, Copy)]
struct Picture {
    size: [u32; 2],
    sheet: usize,
    /// The part of it that's in the sheet: left, top, width and height, in
    /// its own pixels. The rest is see-through.
    kept: [u32; 4],
    /// That part's top-left pixel in the sheet.
    at: [u32; 2],
}

/// A sheet of pictures made before the game ran, with each where it is.
#[derive(Debug, Clone, Copy)]
pub struct ReadySheet<'a> {
    /// How wide and how tall it is: each a multiple of 4 for
    /// [`SheetPixels::Smaller`].
    pub size: [u32; 2],
    /// Its pixels.
    pub pixels: SheetPixels<'a>,
    /// The pictures in it, each with its own edge copied [`BORDER`] pixels
    /// around it, so a smooth one never takes colour from its neighbour.
    pub pictures: &'a [InSheet],
}

/// A ready sheet's pixels.
#[derive(Debug, Clone, Copy)]
pub enum SheetPixels<'a> {
    /// Four bytes each, in rows from the top.
    Exact(&'a [u8]),
    /// In blocks of 4 by 4 (BC3), sixteen bytes each: a quarter of the
    /// memory. Only for a card that can ([`takes_smaller`]).
    Smaller(&'a [u8]),
}

/// A picture in a ready sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InSheet {
    /// The picture's size.
    pub size: [u32; 2],
    /// The part of it that's there, as left, top, width and height: the rest
    /// is see-through.
    pub kept: [u32; 4],
    /// Where that part's top-left pixel is in the sheet.
    pub at: [u32; 2],
}

/// What a card must have for [`SheetPixels::Smaller`].
pub const SMALLER: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC;

/// Whether `device` takes [`SheetPixels::Smaller`].
pub fn takes_smaller(device: &wgpu::Device) -> bool {
    device.features().contains(SMALLER)
}

/// Pixels of a picture's own edge copied around it in its sheet, so a
/// sampler blending between pixels never reaches the picture next to it.
pub const BORDER: u32 = 2;

/// A sheet's size when it's made: it doubles as pictures fill it, up to
/// the GPU's largest.
const FIRST_SHEET: u32 = 512;

/// The largest sheet: 4,096 pixels a side, or less if the GPU can't.
const MOST_SHEET: u32 = 4096;

/// A shared sheet of pictures on the GPU: every picture is packed into
/// one, so sprites of different pictures in the same sheet are drawn with
/// one draw command. Packed in rows (shelves), left to right, each row as
/// tall as its tallest picture.
#[derive(Debug)]
struct Sheet {
    /// How wide and how tall it is.
    size: [u32; 2],
    texture: wgpu::Texture,
    /// Bound with the sharp sampler, and with the smooth one.
    sharp: wgpu::BindGroup,
    smooth: wgpu::BindGroup,
    /// The row being filled: its top, how far along it's filled, and its
    /// height so far.
    row_top: u32,
    row_along: u32,
    row_height: u32,
    /// How many pictures of a sheet made ready are in use: none for one
    /// pictures are put in as they come.
    ready: Option<usize>,
    /// How many bytes each pixel takes, in quarters.
    quarters: u64,
}

impl Sheet {
    /// Where a box `need` pixels fits in this sheet as it is, if it does,
    /// and the row it starts if it starts one.
    fn place(&self, need: [u32; 2]) -> Option<[u32; 2]> {
        if self.row_along + need[0] <= self.size[0] && self.row_top + need[1] <= self.size[1] {
            return Some([self.row_along, self.row_top]);
        }
        let top = self.row_top + self.row_height;
        (need[0] <= self.size[0] && top + need[1] <= self.size[1]).then_some([0, top])
    }

    /// Notes a box `need` pixels put at `at` (from [`Sheet::place`]).
    fn take(&mut self, at: [u32; 2], need: [u32; 2]) {
        if at[1] != self.row_top {
            self.row_top = at[1];
            self.row_height = 0;
        }
        self.row_along = at[0] + need[0];
        self.row_height = self.row_height.max(need[1]);
    }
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

    /// The picture itself.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Its pixels as drawn, four bytes each (red, green, blue, see-through),
    /// row by row. Waits for the graphics card, so it's for a small picture
    /// now and then. `None` when the card can't give them.
    pub fn pixels(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Vec<u8>> {
        let [w, h] = self.size;
        // A row read back is a whole number of 256 bytes.
        let row = (w * 4).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture read back"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        // Another thread waiting for the card may be the one told it's there.
        let (here, ready) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |done| {
                let _ = here.send(done.is_ok());
            });
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        ready.recv().ok().filter(|done| *done)?;
        let data = buffer.slice(..).get_mapped_range().ok()?;
        Some(
            data.chunks_exact(row as usize)
                .flat_map(|line| &line[..(w * 4) as usize])
                .copied()
                .collect(),
        )
    }
}

/// What the GPU needs to draw sprites, made once.
#[derive(Debug)]
pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    /// What draws smooth pictures, where that isn't the same.
    smooth_pipeline: Option<wgpu::RenderPipeline>,
    picture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Blends between a picture's pixels when it's drawn bigger: for
    /// high-resolution art rather than pixel art.
    smooth_sampler: wgpu::Sampler,
    /// Whether pictures are drawn smooth.
    smooth: bool,
    /// How many of the target's pixels each of a picture's pixels takes
    /// at zoom 1: more than 1 when the picture is drawn finer than the
    /// game's pixels (zoomed out in the editor). Sizes stay the same in
    /// the world; only the detail changes.
    detail: f32,
    camera: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    pictures: Vec<Picture>,
    sheets: Vec<Sheet>,
    /// Places in the sheets given back, to use again.
    free: Vec<Free>,
    /// The largest sheet this card can take.
    card_takes: u32,
    /// The largest one asked for: [`MOST_SHEET`] unless told.
    most_sheet: u32,
    /// The last frame drawn: how long getting its sprites ready took (in
    /// order, worked out and handed over), and how many draw commands it
    /// gave the GPU. For the speed test.
    last: Last,
    /// What draws lights over the dark, once there are any.
    lights: Option<lights::Lights>,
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
        Self::reading(device, false)
    }

    /// Makes it for a `device` that draws with the computer's processor, as
    /// there's no graphics card: it draws the same, in the way that's quickest
    /// there.
    pub fn without_a_card(device: &wgpu::Device) -> Self {
        Self::reading(device, true)
    }

    /// Makes it to read pictures `by_hand`, or as a card does.
    fn reading(device: &wgpu::Device, by_hand: bool) -> Self {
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
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
        // The shader gives colours already as strong as they're solid, so
        // one way of blending does both: a sprite that adds its light says
        // it covers nothing.
        let blend = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (pipeline, smooth_pipeline) = if by_hand {
            (
                pipeline("fs_sharp_by_hand"),
                Some(pipeline("fs_smooth_by_hand")),
            )
        } else {
            (pipeline("fs_main"), None)
        };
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
            smooth_pipeline,
            picture_layout,
            sampler,
            smooth_sampler,
            smooth: false,
            detail: 1.0,
            camera,
            camera_group,
            instances: instance_buffer(device, capacity),
            capacity,
            pictures: Vec::new(),
            sheets: Vec::new(),
            free: Vec::new(),
            card_takes: device.limits().max_texture_dimension_2d.max(FIRST_SHEET),
            most_sheet: MOST_SHEET.min(device.limits().max_texture_dimension_2d),
            last: Last::default(),
            lights: None,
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
        self.add_trimmed(device, queue, size, [0, 0, size[0], size[1]], pixels)
    }

    /// As [`Renderer::add_picture`], of a picture `size` pixels that's
    /// see-through but for the part `kept` (left, top, width, height), whose
    /// `pixels` these are: it's drawn where it would be with the rest.
    pub fn add_trimmed(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: [u32; 2],
        kept: [u32; 4],
        pixels: &[u8],
    ) -> Option<PictureId> {
        let part = [kept[2], kept[3]];
        let expected = (part[0] as usize)
            .checked_mul(part[1] as usize)?
            .checked_mul(4)?;
        if !is_inside(kept, size) || pixels.len() != expected {
            return None;
        }
        let need = [part[0] + 2 * BORDER, part[1] + 2 * BORDER];
        let (sheet, corner) = match self.given_back(need) {
            Some(place) => place,
            None => self.room_for(device, queue, need)?,
        };
        let padded = with_border(part, pixels);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.sheets[sheet].texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: corner[0],
                    y: corner[1],
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &padded,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(need[0] * 4),
                rows_per_image: Some(need[1]),
            },
            wgpu::Extent3d {
                width: need[0],
                height: need[1],
                depth_or_array_layers: 1,
            },
        );
        self.pictures.push(Picture {
            size,
            sheet,
            kept,
            at: [corner[0] + BORDER, corner[1] + BORDER],
        });
        Some(PictureId(self.pictures.len() - 1))
    }

    /// Uploads a sheet made ready, in one go: its pictures, in their order.
    /// None if it isn't as it says, or is bigger than this card can take.
    pub fn add_sheet(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ready: &ReadySheet<'_>,
    ) -> Option<Vec<PictureId>> {
        let [w, h] = ready.size;
        let (format, pixels, row, rows, quarters) = match ready.pixels {
            SheetPixels::Exact(pixels) => (FORMAT, pixels, w.checked_mul(4)?, h, 16),
            SheetPixels::Smaller(blocks) => {
                if w % 4 > 0 || h % 4 > 0 || !takes_smaller(device) {
                    return None;
                }
                let format = wgpu::TextureFormat::Bc3RgbaUnorm;
                (format, blocks, w.checked_mul(4)?, h / 4, 4)
            }
        };
        let fits = |p: &InSheet| {
            let [across, down] = [
                p.at[0].checked_add(p.kept[2]),
                p.at[1].checked_add(p.kept[3]),
            ];
            is_inside(p.kept, p.size)
                && across.is_some_and(|x| x <= w)
                && down.is_some_and(|y| y <= h)
        };
        let is_whole = pixels.len() == row as usize * rows as usize;
        let is_right = w > 0 && h > 0 && w.max(h) <= self.card_takes && is_whole;
        if !is_right || !ready.pictures.iter().all(fits) {
            return None;
        }
        let mut sheet = self.new_sheet(device, ready.size, format);
        sheet.ready = Some(ready.pictures.len());
        sheet.quarters = quarters;
        queue.write_texture(
            sheet.texture.as_image_copy(),
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(rows),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        // In the place of one that's gone, if there is one.
        let gone = self.sheets.iter().position(|s| s.ready == Some(0));
        let n = gone.unwrap_or(self.sheets.len());
        match self.sheets.get_mut(n) {
            Some(place) => *place = sheet,
            None => self.sheets.push(sheet),
        }
        let first = self.pictures.len();
        self.pictures.extend(ready.pictures.iter().map(|p| Picture {
            size: p.size,
            sheet: n,
            kept: p.kept,
            at: p.at,
        }));
        Some((first..self.pictures.len()).map(PictureId).collect())
    }

    /// Gives back the room of the picture `id`, which must not be drawn
    /// again: a picture of its size or smaller takes it. A sheet made ready
    /// goes once all its pictures have.
    pub fn forget(&mut self, id: PictureId) {
        let Some(picture) = self.pictures.get(id.0) else {
            return;
        };
        let sheet = &mut self.sheets[picture.sheet];
        if let Some(used) = &mut sheet.ready {
            *used = used.saturating_sub(1);
            if *used == 0 {
                sheet.texture.destroy();
                sheet.quarters = 0;
            }
            return;
        }
        self.free.push(Free {
            sheet: picture.sheet,
            at: picture.at.map(|v| v - BORDER),
            size: [picture.kept[2], picture.kept[3]].map(|v| v + 2 * BORDER),
        });
    }

    /// The smallest place given back that `need` fits in, taken; what's
    /// left beside and under it can be taken too.
    fn given_back(&mut self, need: [u32; 2]) -> Option<(usize, [u32; 2])> {
        let best = (0..self.free.len())
            .filter(|n| self.free[*n].size[0] >= need[0] && self.free[*n].size[1] >= need[1])
            .min_by_key(|n| u64::from(self.free[*n].size[0]) * u64::from(self.free[*n].size[1]))?;
        let Free { sheet, at, size } = self.free.swap_remove(best);
        let left = [
            ([at[0] + need[0], at[1]], [size[0] - need[0], need[1]]),
            ([at[0], at[1] + need[1]], [size[0], size[1] - need[1]]),
        ];
        for (at, size) in left {
            if size.iter().all(|v| *v > 2 * BORDER) {
                self.free.push(Free { sheet, at, size });
            }
        }
        Some((sheet, at))
    }

    /// A place for a box `need` pixels: in the last sheet, doubling it if
    /// it's full and can grow, or in a new sheet (one of its own for a
    /// picture too big for a shared one). Its sheet and top-left corner;
    /// none if it's bigger than the GPU allows.
    fn room_for(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        need: [u32; 2],
    ) -> Option<(usize, [u32; 2])> {
        if need[0] > self.most_sheet || need[1] > self.most_sheet {
            return None;
        }
        loop {
            if let Some(last) = self.sheets.iter().rposition(|s| s.ready.is_none()) {
                if let Some(at) = self.sheets[last].place(need) {
                    self.sheets[last].take(at, need);
                    return Some((last, at));
                }
                if self.sheets[last].size.iter().any(|v| *v < self.most_sheet) {
                    self.grow(device, queue, last);
                    // The room beside its rows, if it grew wider.
                    if let Some(there) = self.given_back(need) {
                        return Some(there);
                    }
                    continue;
                }
            }
            let mut side = FIRST_SHEET.min(self.most_sheet);
            while side < need[0].max(need[1]) {
                side = (side * 2).min(self.most_sheet);
            }
            let sheet = self.new_sheet(device, [side, side], FORMAT);
            self.sheets.push(sheet);
        }
    }

    /// An empty sheet `size` pixels, bound with both samplers.
    fn new_sheet(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> Sheet {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sheet of pictures"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = |sampler: &wgpu::Sampler| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sheet of pictures"),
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
        Sheet {
            size,
            sharp: bind(&self.sampler),
            smooth: bind(&self.smooth_sampler),
            texture,
            row_top: 0,
            row_along: 0,
            row_height: 0,
            ready: None,
            quarters: 16,
        }
    }

    /// Doubles sheet `n`, one way and then the other, its pictures copied
    /// over where they were, so they keep their places (in pixels; where
    /// they are from 0 to 1 is worked out from the sheet's size as each
    /// frame is drawn). The room beside the rows of one grown wider is given
    /// back.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, n: usize) {
        let old = &self.sheets[n];
        let [w, h] = old.size;
        let wider = h > w || h >= self.most_sheet;
        let size = match wider {
            true => [(w * 2).min(self.most_sheet), h],
            false => [w, (h * 2).min(self.most_sheet)],
        };
        let mut grown = self.new_sheet(device, size, FORMAT);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sheet grown"),
        });
        encoder.copy_texture_to_texture(
            old.texture.as_image_copy(),
            grown.texture.as_image_copy(),
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        grown.row_top = old.row_top;
        grown.row_along = old.row_along;
        grown.row_height = old.row_height;
        if wider && grown.row_top > 0 {
            self.free.push(Free {
                sheet: n,
                at: [w, 0],
                size: [size[0] - w, grown.row_top],
            });
        }
        self.sheets[n] = grown;
    }

    /// The widest and tallest a picture can be, in pixels.
    pub fn most_picture(&self) -> u32 {
        self.most_sheet - 2 * BORDER
    }

    /// Has sheets grow to `side` pixels a side from now on, or as big as this
    /// card can.
    pub fn set_most_sheet(&mut self, side: u32) {
        self.most_sheet = side.clamp(FIRST_SHEET, self.card_takes);
    }

    /// How much of the card's memory the sheets take, in bytes.
    pub fn memory(&self) -> u64 {
        let bytes = |s: &Sheet| u64::from(s.size[0]) * u64::from(s.size[1]) * s.quarters / 4;
        self.sheets.iter().map(bytes).sum()
    }

    /// How many shared sheets the pictures are in (for tests and the
    /// speed test).
    pub fn sheets(&self) -> usize {
        self.sheets.len()
    }

    /// Draws pictures smooth (blended between their pixels when drawn
    /// bigger, for high-resolution art) or sharp (pixel art, the
    /// default).
    pub fn set_smooth_pictures(&mut self, smooth: bool) {
        self.smooth = smooth;
    }

    /// Draws `detail` target pixels for each of a picture's pixels at zoom
    /// 1, the camera's pixels a unit counting that many times as many:
    /// pictures keep their size in the world (1 is the game's own).
    pub fn set_detail(&mut self, detail: f32) {
        self.detail = if detail.is_finite() && detail >= 1.0 {
            detail
        } else {
            1.0
        };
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
            .map(|s| self.instance(s, camera.pixels_per_unit / self.detail))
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
            let smooth = self.smooth_pipeline.as_ref().filter(|_| self.smooth);
            pass.set_pipeline(smooth.unwrap_or(&self.pipeline));
            pass.set_bind_group(0, &self.camera_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            // Neighbours with pictures in the same sheet are drawn in one go.
            let sheet_of = |s: &Sprite| self.pictures[s.picture.0].sheet;
            let mut start = 0;
            while start < ordered.len() {
                let sheet = sheet_of(ordered[start]);
                let end = ordered[start..]
                    .iter()
                    .position(|s| sheet_of(s) != sheet)
                    .map_or(ordered.len(), |n| start + n);
                let shown = &self.sheets[sheet];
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

    /// Lays the dark over what [`Renderer::draw`] drew in `target` through
    /// `camera`: `dark` is what's left of each colour where no light
    /// shines, and `lights` shine through it.
    pub fn shade(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &Target,
        camera: &Camera,
        dark: [f32; 3],
        lights: &[LightShape],
    ) {
        self.lights
            .get_or_insert_with(|| lights::Lights::new(device))
            .shade(device, queue, target, camera, dark, lights);
    }

    /// `sprite` as the shader reads it, its picture shown `pixels_per_unit`
    /// pixels to a world unit.
    fn instance(&self, sprite: &Sprite, pixels_per_unit: f32) -> Instance {
        let picture = self.pictures[sprite.picture.0];
        let size = picture.size;
        let part = shown_part(sprite.part, size);
        let [left, top, wide, high] = part;
        // Of it, what's in the sheet: a trimmed picture's edges aren't.
        let [seen_left, seen_top, seen_wide, seen_high] = overlap(part, picture.kept);
        let units = sprite.scale / pixels_per_unit.max(f32::EPSILON);
        let width = seen_wide as f32 * units * sprite.stretch[0];
        let height = seen_high as f32 * units * sprite.stretch[1];
        // Where the part is in its sheet, from 0 to 1.
        let [across, down] = self.sheets[picture.sheet].size.map(|v| v as f32);
        let from = picture.at[0] + seen_left - picture.kept[0];
        let above = picture.at[1] + seen_top - picture.kept[1];
        let (u0, u1) = (from as f32 / across, (from + seen_wide) as f32 / across);
        let (v0, v1) = (above as f32 / down, (above + seen_high) as f32 / down);
        let is_all_there = [seen_left, seen_top, seen_wide, seen_high] == part;
        let part = if sprite.flip_x {
            [u1, v0, u0, v1]
        } else {
            [u0, v0, u1, v1]
        };
        if let Some(ribbon) = sprite.as_ribbon() {
            let [near, far, last] = ribbon.to;
            let mut corners = [sprite.position, near, far, last];
            let mut solid = ribbon.solid;
            let slice = match sprite.kind {
                Kind::Ribbon(slice) => slice,
                _ => Slice::ALL,
            };
            let mut part = part;
            if !is_all_there || slice != Slice::ALL {
                // What's there of its picture, between its corners.
                let share = |at: u32, from: u32, long: u32| (at - from) as f32 / long.max(1) as f32;
                let mut x = [seen_left, seen_left + seen_wide].map(|v| share(v, left, wide));
                if sprite.flip_x {
                    x = [1.0 - x[1], 1.0 - x[0]];
                }
                let mut y = [seen_top + seen_high, seen_top].map(|v| 1.0 - share(v, top, high));
                // Of that, only its slice, spread over all of the ribbon.
                let [from, to] = slice.ends();
                let cut = |there: [f32; 2], ends: [f32; 2]| {
                    let kept = [there[0].max(from), there[1].min(to)];
                    let kept = [kept[0].min(kept[1]), kept[1]];
                    let along = |v: f32| (v - from) / (to - from).max(1.0e-6);
                    let seen = |v: f32| (v - there[0]) / (there[1] - there[0]).max(1.0e-6);
                    let uv = |v: f32| ends[0] + (ends[1] - ends[0]) * seen(v);
                    (kept.map(along), kept.map(uv))
                };
                match slice {
                    Slice::Up(..) => {
                        let (now, [low, high]) = cut(y, [part[3], part[1]]);
                        (y, part[3], part[1]) = (now, low, high);
                    }
                    Slice::Across(..) => {
                        let (now, [low, high]) = cut(x, [part[0], part[2]]);
                        (x, part[0], part[2]) = (now, low, high);
                    }
                }
                corners = [(x[0], y[0]), (x[1], y[0]), (x[0], y[1]), (x[1], y[1])]
                    .map(|(x, y)| between(&corners, x, y));
                let ends = ribbon.solid;
                solid = y.map(|y| ends[0] + (ends[1] - ends[0]) * y);
            }
            let [first, near, far, last] = corners;
            return Instance {
                feet: first,
                size: near,
                turn: far,
                part,
                tint: sprite.tint,
                flash: [last[0], last[1], solid[0], solid[1]],
                adds: 2.0 + f32::from(u8::from(sprite.adds)),
            };
        }
        let turn = if sprite.rotation.is_finite() {
            [sprite.rotation.cos(), sprite.rotation.sin()]
        } else {
            [1.0, 0.0]
        };
        let mut feet = sprite.position;
        if !is_all_there {
            // As far from its feet as it is in the whole picture.
            let middle =
                (seen_left as f32 + seen_wide as f32 / 2.0) - (left as f32 + wide as f32 / 2.0);
            let side = if sprite.flip_x { -middle } else { middle };
            let x = side * units * sprite.stretch[0];
            let up = (top + high) as f32 - (seen_top + seen_high) as f32;
            let y = up * units * sprite.stretch[1];
            feet[0] += x * turn[0] - y * turn[1];
            feet[1] += x * turn[1] + y * turn[0];
        }
        let mut sprite = *sprite;
        if matches!(sprite.kind, Kind::Shard(_)) && !is_all_there {
            // Its corners as they are in what's there of its picture.
            let share = |v: f32, from: u32, long: u32, seen: u32, seen_long: u32| {
                (from as f32 + v * long as f32 - seen as f32) / seen_long.max(1) as f32
            };
            sprite.flash = sprite.flash.map(|both| {
                let (x, y) = ((both / 4096.0).floor() / 4095.0, both % 4096.0 / 4095.0);
                let x = if sprite.flip_x { 1.0 - x } else { x };
                let x = share(x, left, wide, seen_left, seen_wide);
                let x = if sprite.flip_x { 1.0 - x } else { x };
                let y = 1.0 - share(1.0 - y, top, high, seen_top, seen_high);
                packed([x, y])
            });
        }
        let mut kind = f32::from(u8::from(sprite.adds));
        let mut turn = turn;
        if let Kind::Shard(laid) = sprite.kind {
            let [r, g, b, a] = laid.map(u32::from);
            // Exact: an `f32` holds every whole number of 24 bits.
            let angle = turn[1].atan2(turn[0]);
            turn = [angle, (r << 16 | g << 8 | b) as f32];
            kind += 4.0 + (a * 8) as f32;
        }
        Instance {
            feet,
            size: [width, height],
            turn,
            part,
            tint: sprite.tint,
            flash: sprite.flash,
            adds: kind,
        }
    }
}

/// Whether the part `[left, top, wide, high]` is something, and inside a
/// picture `size` pixels.
fn is_inside([left, top, wide, high]: [u32; 4], size: [u32; 2]) -> bool {
    let ends = |from: u32, long: u32, size: u32| {
        long > 0 && from.checked_add(long).is_some_and(|end| end <= size)
    };
    ends(left, wide, size[0]) && ends(top, high, size[1])
}

/// The part that's in both `a` and `b`, each a left, top, width and height:
/// none of it wide where they don't meet.
fn overlap(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    let across = |n: usize| {
        let from = a[n].max(b[n]);
        let to = (a[n] + a[n + 2]).min(b[n] + b[n + 2]);
        match to.checked_sub(from) {
            Some(long) if long > 0 => (from, long),
            _ => (b[n], 0),
        }
    };
    let ((left, wide), (top, high)) = (across(0), across(1));
    if wide == 0 || high == 0 {
        return [b[0], b[1], 0, 0];
    }
    [left, top, wide, high]
}

/// The place `x` and `y` of the way between four corners: the first, along,
/// up, and both.
fn between(corners: &[[f32; 2]; 4], x: f32, y: f32) -> [f32; 2] {
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    [0, 1].map(|n| {
        let [first, along, up, both] = corners.map(|corner| corner[n]);
        mix(mix(first, along, x), mix(up, both, x), y)
    })
}

/// `pixels` (a picture `size` pixels, four bytes each) with [`BORDER`]
/// pixels of its own edge copied all around it.
pub fn with_border(size: [u32; 2], pixels: &[u8]) -> Vec<u8> {
    let [w, h] = [size[0] as usize, size[1] as usize];
    let b = BORDER as usize;
    let wide = w + 2 * b;
    let mut out = vec![0u8; wide * (h + 2 * b) * 4];
    for y in 0..h + 2 * b {
        let from_y = y.saturating_sub(b).min(h - 1);
        for x in 0..wide {
            let from_x = x.saturating_sub(b).min(w - 1);
            let from = (from_y * w + from_x) * 4;
            let to = (y * wide + x) * 4;
            out[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
        }
    }
    out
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

/// Whether `device` draws as it should: a small picture, half red and half
/// see-through over blue, drawn where nobody sees it and read back.
pub fn draws(device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
    let mut renderer = Renderer::new(device);
    let pixels = [[255, 0, 0, 255], [0, 0, 0, 0]].concat();
    let Some(picture) = renderer.add_picture(device, queue, [2, 1], &pixels) else {
        return false;
    };
    let target = Target::new(device, [4, 2]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let sprite = Sprite {
        scale: 2.0,
        ..Sprite::new(picture, [0.0, -1.0])
    };
    let blue = [0.0, 0.0, 1.0, 1.0];
    renderer.draw(device, queue, &target, &camera, &[sprite], blue);
    let right = [
        [255, 0, 0, 255],
        [255, 0, 0, 255],
        [0, 0, 255, 255],
        [0, 0, 255, 255],
    ];
    target
        .pixels(device, queue)
        .is_some_and(|shown| shown == right.concat().repeat(2))
}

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
