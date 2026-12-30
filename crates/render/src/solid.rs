//! Drawing in 3D: solid shapes in the light of a sun, with their shadows, a
//! sky, fog, a grid lying in the level and a line round what's picked.

use crate::corners::{Corners, Half};
use crate::eye::{Deep, Eye, V3, Width, along, dot, unit};
use crate::finish::{self, Finisher, Finishing, Unfinished};
use crate::lamps::{self, Lamp};
use crate::suns::{MOST_SUNS, Sheet, Sun, Told};
use crate::{FORMAT, Target};
use bytemuck::{Pod, Zeroable};

pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// How many ways the world's seen besides the eye's own: by each picture of a
/// lamp's, each of the sun's, and the eye once more for how far off things are.
const OTHER_WORLDS: usize = FROM_THE_EYE + 1;
/// Which of those are the sun's, from this one on, and which is the eye's.
const FROM_THE_SUN: usize = lamps::MOST_TILES;
const FROM_THE_EYE: usize = FROM_THE_SUN + MOST_SUNS;

/// A corner of a shape.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Corner {
    /// Its place in the shape.
    pub at: V3,
    /// The way its side is turned.
    pub out: V3,
    /// Red, green, blue, and how solid.
    pub colour: [u8; 4],
    /// Where on its skin's picture it's from: across and down, 1 all of it.
    pub on: [f32; 2],
}

impl Corner {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Corner>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 8 => Float32x2
        ],
    };
}

/// What a corner hangs on, for a shape with a skeleton: up to four of its hooks,
/// and how much of each, of 255 in all.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Hold {
    /// Which hooks.
    pub hooks: [u16; 4],
    /// How much of each.
    pub shares: [u8; 4],
}

impl Hold {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Hold>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![9 => Uint16x4, 10 => Unorm8x4],
    };
}

/// Where a hook puts what hangs on it: three rows, each the shares of its x, y
/// and z, and what's added.
pub type Rows = [[f32; 4]; 3];

/// A shape, as triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// Its corners.
    pub corners: Vec<Corner>,
    /// The three corners each goes between, clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
    /// What each corner hangs on: empty for a shape that doesn't bend.
    pub holds: Vec<Hold>,
    /// How it looks: none for only its corners' colours.
    pub skin: Option<SkinId>,
}

/// A picture for a skin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture<'a> {
    /// Across and down, in pixels.
    pub size: [u32; 2],
    /// Red, green, blue and how solid, a byte each, from the top left.
    pub pixels: &'a [u8],
    /// Shown in sharp pixels, not smoothed.
    pub is_sharp: bool,
    /// Shown over and over past its edges, across and down.
    pub repeats: [bool; 2],
    /// Its [`smaller_copies`], if they're made already: a big picture's take a
    /// moment.
    pub smaller: &'a [Vec<u8>],
}

/// How a shape's skin looks, all of it multiplied with its corners' colours
/// and its tint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin<'a> {
    /// Its colour as it's written, and how solid.
    pub colour: [f32; 4],
    /// Its picture.
    pub picture: Option<Picture<'a>>,
    /// The light it gives off by itself, and where.
    pub glow: [f32; 3],
    /// The picture of that.
    pub glow_picture: Option<Picture<'a>>,
    /// How rough: 0 a mirror, 1 chalk.
    pub rough: f32,
    /// How much like metal: 0 or 1, mostly.
    pub metal: f32,
    /// Both of those from place to place, multiplied with them: green says how
    /// rough, blue how much like metal, and red how much light gets there.
    pub feel_picture: Option<Picture<'a>>,
    /// Red in that picture counts.
    pub has_dark: bool,
    /// Its bumps: which way each place leans, right, up and out.
    pub bump_picture: Option<Picture<'a>>,
    /// How far they lean: 1 as the picture has them.
    pub bumps: f32,
    /// How many units wide one picture lies on it, straight onto each side,
    /// however big the shape is: none to lie as its corners say.
    pub laid: Option<f32>,
    /// Cut away where it's less solid than this.
    pub cut: Option<f32>,
    /// What's behind it shines through.
    pub is_clear: bool,
    /// Seen from behind too.
    pub both_sides: bool,
    /// It's water, seen into as far as this says: its colour's the water's.
    pub water: Option<Water>,
}

/// How water looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Water {
    /// How far into it is seen, in units.
    pub clear: f32,
    /// How much foams where it meets things and on steep waves, from 0 to 1.
    pub foam: f32,
    /// How rough its surface is with small ripples, from 0 to 1.
    pub ripples: f32,
}

impl Default for Skin<'_> {
    fn default() -> Self {
        Self {
            colour: [1.0; 4],
            picture: None,
            glow: [0.0; 3],
            glow_picture: None,
            rough: 0.9,
            metal: 0.0,
            feel_picture: None,
            has_dark: false,
            bump_picture: None,
            bumps: 1.0,
            laid: None,
            cut: None,
            is_clear: false,
            both_sides: false,
            water: None,
        }
    }
}

/// A skin on the graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkinId(usize);

/// A skin as it's kept there.
#[derive(Debug)]
struct Worn {
    /// A number no other shape or skin has had.
    named: u64,
    group: wgpu::BindGroup,
    is_cut: bool,
    is_clear: bool,
    both_sides: bool,
    is_water: bool,
}

/// A shape on the graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeshId(usize);

/// Where something stands, how it's turned and how big it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stands {
    /// Where one unit along its own x, y and z goes.
    pub ways: [V3; 3],
    /// Its place.
    pub at: V3,
}

/// Something to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    /// Its shape.
    pub mesh: MeshId,
    /// The skin it wears over its shape's own, if any.
    pub wears: Option<SkinId>,
    /// Where it is.
    pub stands: Stands,
    /// For a shape that bends: where its first hook is among those drawn with.
    pub hooks: Option<u32>,
    /// Multiplied with its corners' colours.
    pub tint: [f32; 3],
    /// It throws a shadow.
    pub shades: bool,
    /// A line goes round it.
    pub picked: bool,
    /// See-through, it isn't drawn in the dry rooms: the sea round a ship.
    pub stays_out: bool,
}

/// How many dry rooms are drawn as such at most.
pub const MOST_DRY: usize = 8;

/// The light everything's in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Day {
    /// The way to the sun.
    pub to_sun: V3,
    /// The sun's colour.
    pub sun: [f32; 3],
    /// How bright it is.
    pub sun_bright: f32,
    /// The sky straight up.
    pub top: [f32; 3],
    /// The sky at its foot.
    pub foot: [f32; 3],
    /// The light the ground gives back.
    pub ground: [f32; 3],
    /// Where fog begins and where it's thickest, in units.
    pub fog: Option<[f32; 2]>,
    /// How dark it gets where things meet, from 0 to 1.
    pub corners: f32,
}

/// How dark corners are, unless a level says.
pub const CORNERS: f32 = 0.6;

impl Default for Day {
    fn default() -> Self {
        Self {
            to_sun: [-0.49, 0.75, -0.45],
            sun: [1.0, 0.863, 0.659],
            sun_bright: 1.75,
            top: [0.45, 0.66, 0.85],
            foot: [0.82, 0.88, 0.89],
            ground: [0.62, 0.58, 0.45],
            fog: Some([30.0, 150.0]),
            corners: CORNERS,
        }
    }
}

/// The grid lying in the level, as far as can be seen: every tenth line
/// stronger, and the two through the middle of the level in their own colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// How high up it lies.
    pub height: f32,
    /// How wide a cell is, in units.
    pub cell: f32,
    /// The colours of the lines going across and forward through the middle.
    pub axes: [[f32; 3]; 2],
}

/// What's behind a level that isn't seen in its own sky: plain colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Behind {
    /// Straight up.
    pub top: [f32; 3],
    /// Just over the horizon.
    pub foot: [f32; 3],
    /// Under it.
    pub under: [f32; 3],
}

/// What's seen in a picture, besides the solids.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scene {
    /// Where it's seen from.
    pub eye: Eye,
    /// Its light.
    pub day: Day,
    /// What's behind it all, in place of its sky.
    pub behind: Option<Behind>,
    /// The grid, if it's shown.
    pub grid: Option<Grid>,
    /// The colour and width, in pixels, of the line round what's picked.
    pub outline: ([f32; 3], f32),
    /// Every shape's drawn without its skin.
    pub plain: bool,
    /// Rooms the sea doesn't come into, as boxes: each stands with its middle
    /// there, its ways as long as from there to its sides.
    pub dry: [Option<Stands>; MOST_DRY],
    /// How long water has gone on moving, in seconds.
    pub time: f32,
    /// What the eye's under, if it is: the water's colour, and how far is seen in it.
    pub under: Option<([f32; 3], f32)>,
}

/// A colour as it's written, as light.
pub(crate) fn light([r, g, b]: [f32; 3], bright: f32) -> [f32; 4] {
    let one = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        bright
            * if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
    };
    [one(r), one(g), one(b), 1.0]
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    clip: [[f32; 4]; 4],
    sun_clip: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    ahead: [f32; 4],
    sun_way: [f32; 4],
    sun: [f32; 4],
    top: [f32; 4],
    foot: [f32; 4],
    ground: [f32; 4],
    fog: [f32; 4],
    grid: [f32; 4],
    grid_across: [f32; 4],
    grid_forward: [f32; 4],
    behind_top: [f32; 4],
    behind_foot: [f32; 4],
    behind_under: [f32; 4],
    dry_count: [f32; 4],
    dry: [[f32; 4]; 3 * MOST_DRY],
    suns: Told,
    corners: [f32; 4],
    under: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Instance {
    x: V3,
    y: V3,
    z: V3,
    at: V3,
    tint: [f32; 4],
    hooks: u32,
}

impl Instance {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Instance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            3 => Float32x3, 4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x4,
            11 => Uint32
        ],
    };

    fn of(solid: &Solid) -> Self {
        let [r, g, b] = solid.tint;
        let [x, y, z] = solid.stands.ways;
        Self {
            x,
            y,
            z,
            at: solid.stands.at,
            tint: [r, g, b, if solid.stays_out { 1.0 } else { 0.0 }],
            hooks: solid.hooks.unwrap_or(0),
        }
    }
}

/// A shape's own room on the card.
#[derive(Debug)]
struct Loaded {
    /// A number no other shape or skin has had: its place here goes to another
    /// once it's let go of.
    named: u64,
    corners: wgpu::Buffer,
    /// What its corners hang on, if it bends.
    holds: Option<wgpu::Buffer>,
    /// For each of its hooks that holds any, a ball round what hangs on it.
    hung: Vec<(u32, V3, f32)>,
    order: wgpu::Buffer,
    count: u32,
    skin: usize,
    /// The middle of a ball round it, and how big that is.
    ball: (V3, f32),
}

/// The pictures drawn into on the way, for one size of target.
#[derive(Debug)]
struct Pictures {
    size: [u32; 2],
    /// What it's drawn into to be finished after, if it's to be.
    unfinished: Option<Unfinished>,
    many: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    mask: wgpu::TextureView,
    outlined: wgpu::BindGroup,
    /// How far off things are and how dark their corners, half as big.
    half: Half,
    /// The shadows, the lamps and those.
    lit_by: wgpu::BindGroup,
}

/// Neighbours in the list drawn together: a shape in a skin, and which of the
/// list.
type Run = (Look, std::ops::Range<u32>);
/// A shape, the skin worn over its own, and whether it bends.
type Look = (MeshId, Option<SkinId>, bool);
/// Something to be drawn: which of the list, and the ball round it.
#[derive(Debug, Clone, Copy)]
struct Ball {
    of: u32,
    at: V3,
    round: f32,
}

/// Those that look the same, beside each other: which of all the balls.
struct Alike {
    look: Look,
    is_clear: bool,
    all: std::ops::Range<usize>,
}

/// A drawing program for what's stiff, and one for what bends.
type Programs = [wgpu::RenderPipeline; 2];

/// How many hooks are beside each other on the picture they're kept on: the
/// drawing program counts on it too.
const HOOKS_WIDE: usize = 256;

/// Where every hook puts what hangs on it, on the card.
#[derive(Debug)]
struct Hooks {
    picture: wgpu::Texture,
    /// The world, and them.
    group: wgpu::BindGroup,
    /// The same for each other way it's seen.
    others: Vec<wgpu::BindGroup>,
}

/// What the card needs to draw in 3D, made once.
#[derive(Debug)]
pub struct Solids {
    samples: u32,
    /// What draws colours, as a screen shows them; and brighter ones, to be finished
    /// after, made as they're first needed.
    plain_colours: Coloured,
    bright_colours: Option<Coloured>,
    finisher: Option<Finisher>,
    /// How pictures are finished, if they are.
    finishing: Option<Finishing>,
    /// What's drawn for the sun, whole and cut away in places.
    shadow: [Programs; 2],
    mask: Programs,
    shader: wgpu::ShaderModule,
    outline: wgpu::RenderPipeline,
    world: wgpu::Buffer,
    world_layout: wgpu::BindGroupLayout,
    hooks: Hooks,
    outline_layout: wgpu::BindGroupLayout,
    outline_colour: wgpu::Buffer,
    shadow_layout: wgpu::BindGroupLayout,
    shadow_reader: wgpu::Sampler,
    /// The sun's pictures, all on one, how they lie there, and what each is of.
    shadow_view: wgpu::TextureView,
    sheet: Sheet,
    sun_kept: [Option<([[f32; 4]; 4], u64)>; MOST_SUNS],
    corners: Corners,
    /// Corners are never darker: there's no graphics card to spare for them.
    no_corners: bool,
    /// The lamps, and which light which part of the picture.
    lamps: [wgpu::Buffer; 2],
    /// Those what's drawn is lit by.
    lit: Vec<Lamp>,
    /// Their pictures of what's round them, all on one; how wide each is, and what
    /// they're of.
    lamp_view: wgpu::TextureView,
    lamp_dots: u32,
    kept: lamps::Kept,
    /// The world as it's seen each other way.
    other_worlds: Vec<wgpu::Buffer>,
    /// Has a picture be of nothing again.
    wipe: wgpu::RenderPipeline,
    meshes: Vec<Option<Loaded>>,
    /// How many shapes and skins were put on the card ever.
    named: u64,
    skin_layout: wgpu::BindGroupLayout,
    /// The first is plain, for what has none.
    skins: Vec<Option<Worn>>,
    /// Skins are left off, as what's being drawn says.
    plain: bool,
    instances: wgpu::Buffer,
    pictures: Option<Pictures>,
    /// How long getting the last picture ready took, in milliseconds.
    ready_ms: f64,
    /// How many of the lamps' pictures were drawn again for it.
    lamps_again: usize,
    suns_again: usize,
}

pub(crate) fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    samples: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let read = samples == 1;
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: if read {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            },
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Room for `size` bytes that a drawing program reads.
pub(crate) fn buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    }
}

const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

const fn read_as(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

/// `picture` and its smaller copies on the card, and how it's read: one white
/// dot for none. `is_colour` for one of colours, not of numbers.
fn pictured(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    picture: Option<Picture<'_>>,
    is_colour: bool,
) -> (wgpu::TextureView, wgpu::Sampler) {
    let white = Picture {
        size: [1, 1],
        pixels: &[255; 4],
        is_sharp: false,
        repeats: [true; 2],
        smaller: &[],
    };
    let most = device.limits().max_texture_dimension_2d;
    let is_whole = |p: &Picture<'_>| {
        let [w, h] = p.size;
        (1..=most).contains(&w)
            && (1..=most).contains(&h)
            && p.pixels.len() == w as usize * h as usize * 4
    };
    let picture = picture.filter(is_whole).unwrap_or(white);
    let copies = 1 + count_smaller(picture.size);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a skin's picture"),
        size: wgpu::Extent3d {
            width: picture.size[0],
            height: picture.size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: copies,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if is_colour {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut size = picture.size;
    let mut pixels = std::borrow::Cow::Borrowed(picture.pixels);
    for level in 0..copies {
        if level > 0 {
            let last = size;
            size = size.map(|n| (n / 2).max(1));
            let made = picture.smaller.get(level as usize - 1);
            let made = made.filter(|made| made.len() == 4 * (size[0] * size[1]) as usize);
            pixels = match made {
                Some(made) => made.into(),
                None => smaller(&pixels, last).into(),
            };
        }
        let [width, height] = size;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    let past = |repeats: bool| {
        if repeats {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        }
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("a skin's picture"),
        address_mode_u: past(picture.repeats[0]),
        address_mode_v: past(picture.repeats[1]),
        mag_filter: if picture.is_sharp {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        },
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        // Ground seen along itself stays clear.
        anisotropy_clamp: if picture.is_sharp { 1 } else { 8 },
        ..Default::default()
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (view, sampler)
}

/// How many smaller copies a picture of this `size` has: each half the last, down
/// to one dot.
fn count_smaller([w, h]: [u32; 2]) -> u32 {
    31u32.saturating_sub(w.max(h).leading_zeros())
}

/// The smaller copies a picture is shown by from afar, the biggest first: none for
/// one that hasn't as many `pixels` as its `size` says.
pub fn smaller_copies(pixels: &[u8], size: [u32; 2]) -> Vec<Vec<u8>> {
    let is_whole = size.iter().all(|n| (1..1 << 15).contains(n))
        && pixels.len() == 4 * size[0] as usize * size[1] as usize;
    let mut made: Vec<Vec<u8>> = Vec::new();
    let mut size = size;
    for _ in 0..if is_whole { count_smaller(size) } else { 0 } {
        made.push(smaller(made.last().map_or(pixels, Vec::as_slice), size));
        size = size.map(|n| (n / 2).max(1));
    }
    made
}

/// A picture half as big each way, four dots made one; what's see-through
/// counts for less, so edges don't darken.
fn smaller(pixels: &[u8], [w, h]: [u32; 2]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let (wide, high) = ((w / 2).max(1), (h / 2).max(1));
    let mut made = vec![0; 4 * wide * high];
    for (y, row) in made.chunks_exact_mut(4 * wide).enumerate() {
        let [one, two] = [2 * y, 2 * y + 1].map(|y| {
            let from = 4 * w * y.min(h - 1);
            &pixels[from..from + 4 * w]
        });
        if w < 2 {
            row.copy_from_slice(&mixed(
                [one, one, two, two].map(|r| [r[0], r[1], r[2], r[3]]),
            ));
            continue;
        }
        let pairs = one.chunks_exact(8).zip(two.chunks_exact(8));
        for (dot, (one, two)) in row.chunks_exact_mut(4).zip(pairs) {
            let left = |r: &[u8]| [r[0], r[1], r[2], r[3]];
            dot.copy_from_slice(&mixed([
                left(one),
                left(&one[4..]),
                left(two),
                left(&two[4..]),
            ]));
        }
    }
    made
}

/// Four dots made one.
#[inline(always)]
fn mixed(four: [[u8; 4]; 4]) -> [u8; 4] {
    let all = |n: usize| four.iter().map(|dot| u32::from(dot[n])).sum::<u32>();
    let solid = all(3);
    if solid == 4 * 255 {
        // Each counts alike, as in most pictures.
        return [0, 1, 2, 3].map(|n| (all(n) / 4) as u8);
    }
    let of = |n: usize| {
        let each = four.iter();
        let sum: u32 = each
            .map(|dot| u32::from(dot[n]) * (u32::from(dot[3]) + 1))
            .sum();
        (sum / (solid + 4)) as u8
    };
    [of(0), of(1), of(2), (solid / 4) as u8]
}

fn instance_room(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("solids"),
        size: (count * std::mem::size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Room for `rows` rows of hooks on the card, in the group with the `world`, and
/// with each of those `of_lamps`.
fn hooks_room(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    (world, others): (&wgpu::Buffer, &[wgpu::Buffer]),
    rows: u32,
) -> Hooks {
    let picture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hooks"),
        size: wgpu::Extent3d {
            width: 3 * HOOKS_WIDE as u32,
            height: rows,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = picture.create_view(&wgpu::TextureViewDescriptor::default());
    let group = |world: &wgpu::Buffer| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D world"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: world.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        })
    };
    let others = others.iter().map(&group).collect();
    Hooks {
        group: group(world),
        others,
        picture,
    }
}

/// The ball round a box, and that of balls, each in the ways of `rows` as they
/// put it: its middle and how big it is.
fn round_all(balls: impl Iterator<Item = (V3, f32)>) -> Option<(V3, f32)> {
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for (at, round) in balls {
        for n in 0..3 {
            low[n] = low[n].min(at[n] - round);
            high[n] = high[n].max(at[n] + round);
        }
    }
    let half = [0, 1, 2].map(|n| (high[n] - low[n]) / 2.0);
    let long = dot(half, half).sqrt();
    let middle = [0, 1, 2].map(|n| (low[n] + high[n]) / 2.0);
    long.is_finite().then_some((middle, long))
}

/// For each hook that holds any of `mesh`'s corners, the ball round those.
fn hung_on(mesh: &Mesh) -> Vec<(u32, V3, f32)> {
    let mut boxes: std::collections::BTreeMap<u32, [V3; 2]> = std::collections::BTreeMap::new();
    for (corner, hold) in mesh.corners.iter().zip(&mesh.holds) {
        for (hook, _) in hold.hooks.iter().zip(hold.shares).filter(|(_, s)| *s > 0) {
            let [low, high] = boxes.entry(u32::from(*hook)).or_insert([corner.at; 2]);
            for n in 0..3 {
                low[n] = low[n].min(corner.at[n]);
                high[n] = high[n].max(corner.at[n]);
            }
        }
    }
    let ball = |(hook, [low, high]): (u32, [V3; 2])| {
        let half = [0, 1, 2].map(|n| (high[n] - low[n]) / 2.0);
        let middle = [0, 1, 2].map(|n| (low[n] + high[n]) / 2.0);
        (hook, middle, dot(half, half).sqrt())
    };
    boxes.into_iter().map(ball).collect()
}

/// The ball round `mesh`: none for one with nothing in it, or whose triangles go
/// between corners it hasn't got.
fn ball_round(mesh: &Mesh) -> Option<(V3, f32)> {
    let count = mesh.corners.len() as u32;
    let is_whole = mesh.triangles.iter().flatten().all(|n| *n < count)
        && (mesh.holds.is_empty() || mesh.holds.len() == mesh.corners.len());
    if mesh.triangles.is_empty() || !is_whole {
        return None;
    }
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for corner in &mesh.corners {
        for n in 0..3 {
            low[n] = low[n].min(corner.at[n]);
            high[n] = high[n].max(corner.at[n]);
        }
    }
    let middle = [0, 1, 2].map(|n| (low[n] + high[n]) / 2.0);
    let far = |c: &Corner| {
        let by = along(c.at, middle, -1.0);
        dot(by, by)
    };
    let round = mesh.corners.iter().map(far).fold(0.0, f32::max).sqrt();
    Some((middle, round))
}

/// A drawing program's end: its name, what it draws into and how that's laid over
/// what's there. What only cuts away draws into nothing.
type Fragment<'a> = (
    &'a str,
    Option<wgpu::TextureFormat>,
    Option<wgpu::BlendState>,
);

/// Has the drawing programs keep light brighter than a screen shows.
const KEPT_BRIGHT: [(&str, f64); 1] = [("is_kept_bright", 1.0)];

#[allow(clippy::too_many_arguments)]
fn program(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    label: &str,
    groups: &[Option<&wgpu::BindGroupLayout>],
    (vertex, fragment): (&str, Option<Fragment<'_>>),
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    depth: Option<(bool, wgpu::CompareFunction)>,
    samples: u32,
) -> wgpu::RenderPipeline {
    let keeps_bright = fragment.is_some_and(|(_, format, _)| format == Some(finish::BRIGHT));

    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: groups,
        immediate_size: 0,
    });
    // What only cuts away draws into nothing.
    let targets: Vec<Option<wgpu::ColorTargetState>> = fragment
        .and_then(|(_, format, blend)| {
            Some(Some(wgpu::ColorTargetState {
                format: format?,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            }))
        })
        .into_iter()
        .collect();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Cw,
            cull_mode: label.ends_with("from outside").then_some(wgpu::Face::Back),
            topology: if vertex == "vs_grid" {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            ..Default::default()
        },
        depth_stencil: depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: fragment.map(|(entry, ..)| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: if keeps_bright { &KEPT_BRIGHT } else { &[] },
                ..Default::default()
            },
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The programs that draw a picture's colours.
#[derive(Debug)]
struct Coloured {
    sky: wgpu::RenderPipeline,
    /// The solids: whole, cut away by their pictures, see-through or water; from outside, or
    /// from inside too.
    solid: [[Programs; 2]; 4],
    grid: wgpu::RenderPipeline,
}

impl Coloured {
    /// Those that draw into `format`, of `seen`: the world, its shadows and a skin.
    fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        seen: [&wgpu::BindGroupLayout; 3],
        format: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        use wgpu::CompareFunction::{Always, Greater};
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let shapes = [
            Some(Corner::LAYOUT),
            Some(Instance::LAYOUT),
            Some(Hold::LAYOUT),
        ];
        let seen = seen.map(Some);
        let made = |label: &str,
                    groups: &[Option<&wgpu::BindGroupLayout>],
                    ends: (&str, Option<Fragment<'_>>),
                    buffers: &[_],
                    depth| {
            program(
                device,
                shader,
                label,
                groups,
                ends,
                buffers,
                Some(depth),
                samples,
            )
        };
        Self {
            sky: made(
                "sky",
                &seen[..1],
                ("vs_all", Some(("fs_sky", Some(format), None))),
                &[],
                (false, Always),
            ),
            solid: [
                ("fs_solid", None),
                ("fs_cut", None),
                ("fs_clear", over),
                ("fs_water", over),
            ]
            .map(|(fragment, blend)| {
                ["solids, from outside", "solids"].map(|label| {
                    ways("vs_solid").map(|(vertex, count)| {
                        made(
                            label,
                            &seen,
                            (&vertex, Some((fragment, Some(format), blend))),
                            &shapes[..count],
                            (blend.is_none(), Greater),
                        )
                    })
                })
            }),
            grid: made(
                "grid",
                &seen[..1],
                ("vs_grid", Some(("fs_grid", Some(format), over))),
                &[],
                (false, Greater),
            ),
        }
    }
}

/// One program for what's stiff, which has nothing to hang on, and one for what bends:
/// each one's beginning, and how many lists of numbers it reads.
fn ways(name: &str) -> [(String, usize); 2] {
    [(name.to_string(), 2), (format!("{name}_bent"), 3)]
}

impl Solids {
    /// Makes the drawing programs on `device`: lighter ones, with rougher
    /// edges and shadows, for one that draws `without_a_card`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, without_a_card: bool) -> Self {
        let samples = if without_a_card { 1 } else { 4 };
        let most = device.limits().max_texture_dimension_2d;
        let sheet = Sheet::new(without_a_card, most);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("solid"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("tone.wgsl"), include_str!("solid.wgsl")).into(),
            ),
        });
        let layout_of = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let numbers = read_as(wgpu::TextureSampleType::Float { filterable: false });
        let world_layout = layout_of("3D world", &[entry(0, UNIFORM), entry(1, numbers)]);
        let shadow_layout = layout_of(
            "shadows",
            &[
                entry(0, read_as(wgpu::TextureSampleType::Depth)),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                entry(2, UNIFORM),
                entry(3, UNIFORM),
                entry(4, read_as(wgpu::TextureSampleType::Depth)),
                entry(5, read_as(wgpu::TextureSampleType::Depth)),
                entry(6, numbers),
            ],
        );
        let mask = read_as(wgpu::TextureSampleType::Float { filterable: false });
        let outline_layout = layout_of("outline", &[entry(0, mask), entry(1, UNIFORM)]);
        let smooth = read_as(wgpu::TextureSampleType::Float { filterable: true });
        let how = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let skin_layout = layout_of(
            "a skin",
            &[
                entry(0, UNIFORM),
                entry(1, smooth),
                entry(2, how),
                entry(3, smooth),
                entry(4, how),
                entry(5, smooth),
                entry(6, how),
                entry(7, smooth),
                entry(8, how),
            ],
        );

        let program = |label: &str,
                       groups: &[Option<&wgpu::BindGroupLayout>],
                       vertex: &str,
                       fragment: Option<Fragment<'_>>,
                       buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                       depth: Option<(bool, wgpu::CompareFunction)>,
                       samples: u32| {
            program(
                device,
                &shader,
                label,
                groups,
                (vertex, fragment),
                buffers,
                depth,
                samples,
            )
        };
        let shapes = [
            Some(Corner::LAYOUT),
            Some(Instance::LAYOUT),
            Some(Hold::LAYOUT),
        ];
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        use wgpu::CompareFunction::{Always, Greater, GreaterEqual};
        let buffer = |label, size| buffer(device, label, size);
        let world = buffer("3D world", std::mem::size_of::<Uniforms>() as u64);
        let shadow_view = texture(device, "shadows", sheet.size(), 1, DEPTH);
        let lamp_dots = if without_a_card { 128 } else { 512 };
        let lamp_wide = lamps::Kept::wide(lamp_dots);
        let lamp_view = texture(device, "lamps' shadows", [lamp_wide; 2], 1, DEPTH);
        let [lamps_size, cells_size] = lamps::Lighting::SIZES;
        let lamp_buffers = [
            buffer("lamps", lamps_size),
            buffer("lamps' cells", cells_size),
        ];
        let other_worlds: Vec<wgpu::Buffer> = (0..OTHER_WORLDS)
            .map(|_| {
                buffer(
                    "3D world, seen otherwise",
                    std::mem::size_of::<Uniforms>() as u64,
                )
            })
            .collect();
        let compares = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadows"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(GreaterEqual),
            ..Default::default()
        });
        let cut_shadow = {
            let groups = [Some(&world_layout), Some(&skin_layout)];
            ways("vs_cut_shadow").map(|(vertex, count)| {
                program(
                    "cut shadows",
                    &groups,
                    &vertex,
                    Some(("fs_cut_shadow", None, None)),
                    &shapes[..count],
                    Some((true, Greater)),
                    1,
                )
            })
        };
        let mut made = Self {
            samples,
            plain_colours: Coloured::new(
                device,
                &shader,
                [&world_layout, &shadow_layout, &skin_layout],
                FORMAT,
                samples,
            ),
            bright_colours: None,
            finisher: None,
            finishing: None,
            shadow: [
                ways("vs_shadow").map(|(vertex, count)| {
                    program(
                        "shadows",
                        &[Some(&world_layout)],
                        &vertex,
                        None,
                        &shapes[..count],
                        Some((true, Greater)),
                        1,
                    )
                }),
                cut_shadow,
            ],
            mask: ways("vs_mask").map(|(vertex, count)| {
                program(
                    "picked",
                    &[Some(&world_layout)],
                    &vertex,
                    Some(("fs_mask", Some(MASK), None)),
                    &shapes[..count],
                    None,
                    1,
                )
            }),
            outline: program(
                "outline",
                &[Some(&outline_layout)],
                "vs_all",
                Some(("fs_outline", Some(FORMAT), over)),
                &[],
                None,
                1,
            ),
            wipe: program("wipe", &[], "vs_all", None, &[], Some((true, Always)), 1),
            hooks: hooks_room(device, &world_layout, (&world, &other_worlds), 1),
            world_layout,
            world,
            outline_colour: buffer("outline", 16),
            outline_layout,
            lamps: lamp_buffers,
            lit: Vec::new(),
            lamp_view,
            lamp_dots,
            kept: lamps::Kept::default(),
            other_worlds,
            shadow_layout,
            shadow_reader: compares,
            shadow_view,
            sheet,
            sun_kept: [None; MOST_SUNS],
            corners: Corners::new(device),
            no_corners: without_a_card,
            meshes: Vec::new(),
            named: 0,
            instances: instance_room(device, 64),
            pictures: None,
            ready_ms: 0.0,
            lamps_again: 0,
            suns_again: 0,
            skin_layout,
            shader,
            skins: Vec::new(),
            plain: false,
        };
        made.add_skin(device, queue, &Skin::default());
        made
    }

    /// Puts a skin on the card, its pictures with their smaller copies.
    pub fn add_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        skin: &Skin<'_>,
    ) -> SkinId {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a skin"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let [r, g, b] = skin.glow;
        let is_there = |on: bool, much: f32| if on { much } else { 0.0 };
        let numbers = [
            skin.colour,
            [r, g, b, skin.cut.unwrap_or(0.0)],
            [
                skin.rough,
                skin.metal,
                is_there(skin.bump_picture.is_some(), skin.bumps),
                is_there(skin.feel_picture.is_some() && skin.has_dark, 1.0),
            ],
            [skin.laid.unwrap_or(0.0).max(0.0), 0.0, 0.0, 0.0],
            skin.water.map_or([0.0; 4], |water| {
                [water.clear.max(0.01), water.foam, water.ripples, 0.0]
            }),
        ];
        queue.write_buffer(&uniform, 0, bytemuck::cast_slice(&numbers));
        let pictures = [
            (skin.picture, true),
            (skin.glow_picture, true),
            (skin.feel_picture, false),
            (skin.bump_picture, false),
        ]
        .map(|(picture, is_colour)| pictured(device, queue, picture, is_colour));
        let resources = pictures.iter().flat_map(|(view, how)| {
            [
                wgpu::BindingResource::TextureView(view),
                wgpu::BindingResource::Sampler(how),
            ]
        });
        let entries: Vec<wgpu::BindGroupEntry<'_>> = (0..)
            .zip(std::iter::once(uniform.as_entire_binding()).chain(resources))
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.named += 1;
        let worn = Worn {
            named: self.named,
            group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("a skin"),
                layout: &self.skin_layout,
                entries: &entries,
            }),
            is_cut: skin.cut.is_some(),
            is_clear: skin.is_clear || skin.water.is_some(),
            both_sides: skin.both_sides,
            is_water: skin.water.is_some(),
        };
        let free = self.skins.iter().position(Option::is_none);
        let n = free.unwrap_or(self.skins.len());
        if free.is_none() {
            self.skins.push(None);
        }
        self.skins[n] = Some(worn);
        SkinId(n)
    }

    /// Takes a skin off the card: what wears it looks plain.
    pub fn forget_skin(&mut self, skin: SkinId) {
        if skin.0 > 0
            && let Some(kept) = self.skins.get_mut(skin.0)
        {
            *kept = None;
        }
    }

    /// The skin a shape's seen in, and which it is.
    fn worn(&self, (mesh, over, _): Look) -> Option<(&Worn, usize)> {
        let loaded = self.meshes.get(mesh.0)?.as_ref()?;
        let over = over.filter(|skin| self.skins.get(skin.0).is_some_and(Option::is_some));
        let skin = over.map_or(loaded.skin, |skin| skin.0);
        let own = self.skins.get(skin).filter(|_| !self.plain);
        let own = own.and_then(Option::as_ref);
        let own = own.map(|worn| (worn, skin));
        own.or_else(|| Some((self.skins.first()?.as_ref()?, 0)))
    }

    /// Puts a shape on the card: none for one with nothing in it, or whose
    /// triangles go between corners it hasn't got.
    pub fn add_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &Mesh,
    ) -> Option<MeshId> {
        let ball = ball_round(mesh)?;
        let buffer = |label, bytes: &[u8], usage| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        self.named += 1;
        let loaded = Loaded {
            named: self.named,
            corners: buffer(
                "a shape's corners",
                bytemuck::cast_slice(&mesh.corners),
                wgpu::BufferUsages::VERTEX,
            ),
            holds: (!mesh.holds.is_empty()).then(|| {
                buffer(
                    "what a shape hangs on",
                    bytemuck::cast_slice(&mesh.holds),
                    wgpu::BufferUsages::VERTEX,
                )
            }),
            hung: hung_on(mesh),
            order: buffer(
                "a shape's triangles",
                bytemuck::cast_slice(&mesh.triangles),
                wgpu::BufferUsages::INDEX,
            ),
            count: mesh.triangles.len() as u32 * 3,
            skin: mesh.skin.map_or(0, |skin| skin.0),
            ball,
        };
        let free = self.meshes.iter().position(Option::is_none);
        let n = free.unwrap_or(self.meshes.len());
        if free.is_none() {
            self.meshes.push(None);
        }
        self.meshes[n] = Some(loaded);
        Some(MeshId(n))
    }

    /// Puts `mesh` on the card in the place of the shape `was`, where that is if it
    /// fits: none as [`Solids::add_mesh`] has it.
    pub fn change_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        was: MeshId,
        mesh: &Mesh,
    ) -> Option<MeshId> {
        let (corners, order): (&[u8], &[u8]) = (
            bytemuck::cast_slice(&mesh.corners),
            bytemuck::cast_slice(&mesh.triangles),
        );
        let old = self.meshes.get_mut(was.0).and_then(Option::as_mut);
        let fits = old.filter(|old| {
            let has_room = |buffer: &wgpu::Buffer, bytes: &[u8]| {
                (bytes.len() as u64..=2 * bytes.len() as u64).contains(&buffer.size())
            };
            let is_plain = old.holds.is_none() && mesh.holds.is_empty();
            is_plain && has_room(&old.corners, corners) && has_room(&old.order, order)
        });
        let Some((old, ball)) = fits.zip(ball_round(mesh)) else {
            self.forget(was);
            return self.add_mesh(device, queue, mesh);
        };
        self.named += 1;
        queue.write_buffer(&old.corners, 0, corners);
        queue.write_buffer(&old.order, 0, order);
        (old.named, old.ball) = (self.named, ball);
        old.count = mesh.triangles.len() as u32 * 3;
        old.skin = mesh.skin.map_or(0, |skin| skin.0);
        Some(was)
    }

    /// Takes a shape off the card: its name goes to the next one added.
    pub fn forget(&mut self, mesh: MeshId) {
        if let Some(place) = self.meshes.get_mut(mesh.0) {
            *place = None;
        }
    }

    /// Has what's drawn from now on be lit by `lamps`, besides the sun.
    pub fn light(&mut self, lamps: Vec<Lamp>) {
        self.lit = lamps;
    }

    /// Whether what's drawn is lit by `lamps` already.
    pub fn is_lit_by(&self, lamps: &[Lamp]) -> bool {
        self.lit == lamps
    }

    /// How long getting the last picture ready took, before the graphics
    /// card, in milliseconds.
    pub fn ready_ms(&self) -> f64 {
        self.ready_ms
    }

    /// How many of the lamps' pictures of what's round them were drawn again for the
    /// last picture.
    pub fn lamps_again(&self) -> usize {
        self.lamps_again
    }

    /// Pictures from now on are finished as `how` says: none to leave them as they're
    /// drawn.
    pub fn finish(&mut self, how: Option<Finishing>) {
        self.finishing = how;
    }

    /// Makes what finishes pictures on `device` now, so the first isn't waited for.
    pub fn ready_to_finish(&mut self, device: &wgpu::Device) {
        self.finisher.get_or_insert_with(|| Finisher::new(device));
        self.bright_colours.get_or_insert_with(|| {
            let seen = [&self.world_layout, &self.shadow_layout, &self.skin_layout];
            Coloured::new(device, &self.shader, seen, finish::BRIGHT, self.samples)
        });
    }

    /// The same of the sun's.
    pub fn suns_again(&self) -> usize {
        self.suns_again
    }

    /// The ball round `solid` where it stands, bent as `hooks` have it.
    fn ball(&self, solid: &Solid, hooks: &[Rows]) -> Option<(V3, f32)> {
        let loaded = self.meshes.get(solid.mesh.0)?.as_ref()?;
        let bent = |first: u32| {
            round_all(loaded.hung.iter().filter_map(|(hook, middle, round)| {
                let rows = hooks.get((first + hook) as usize)?;
                let at = rows.map(|[x, y, z, more]| dot([x, y, z], *middle) + more);
                let sizes = rows.map(|[x, y, z, _]| dot([x, y, z], [x, y, z]));
                // No way's stretched more than all of them together.
                Some((at, round * sizes.iter().sum::<f32>().sqrt().min(1.0e6)))
            }))
        };
        let bent = solid
            .hooks
            .filter(|_| loaded.holds.is_some())
            .and_then(bent);
        let (middle, round) = bent.unwrap_or(loaded.ball);
        let Stands { ways, at } = solid.stands;
        let place = (0..3).fold(at, |p, n| along(p, ways[n], middle[n]));
        let most = ways.map(|w| dot(w, w)).into_iter().fold(0.0, f32::max);
        Some((place, round * most.sqrt()))
    }

    /// Puts `hooks` on the card.
    fn put_hooks(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, hooks: &[Rows]) {
        if hooks.is_empty() {
            return;
        }
        let rows = hooks.len().div_ceil(HOOKS_WIDE) as u32;
        let most = device.limits().max_texture_dimension_2d;
        if self.hooks.picture.height() < rows {
            let room = rows.next_power_of_two().min(most);
            self.hooks = hooks_room(
                device,
                &self.world_layout,
                (&self.world, &self.other_worlds),
                room,
            );
        }
        // Whole rows, the last one's end with nothing in it.
        let mut wide = std::borrow::Cow::Borrowed(hooks);
        let full = rows.min(most) as usize * HOOKS_WIDE;
        if hooks.len() != full {
            wide.to_mut().resize(full, [[0.0; 4]; 3]);
        }
        queue.write_texture(
            self.hooks.picture.as_image_copy(),
            bytemuck::cast_slice(&wide),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((HOOKS_WIDE * std::mem::size_of::<Rows>()) as u32),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 3 * HOOKS_WIDE as u32,
                height: rows.min(most),
                depth_or_array_layers: 1,
            },
        );
    }

    /// Draws `solids` as `scene` has them seen, in the light of the lamps last
    /// [lit](Self::light), into `target`, those that bend as `hooks` have them.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &Target,
        scene: &Scene,
        solids: &[Solid],
        hooks: &[Rows],
    ) {
        let start = std::time::Instant::now();
        self.plain = scene.plain;
        let finishing = self.finishing;
        if finishing.is_some() {
            self.ready_to_finish(device);
        }
        let mut kept = std::mem::take(&mut self.kept);
        let size = target.size();
        let edges = scene.eye.edges(size);
        let suns = Sun::all(&scene.eye, edges, scene.day.to_sun, self.sheet);
        let has_corners = scene.day.corners > 0.0 && !self.no_corners;
        let sides = sides(&scene.eye, size);
        let (balls, alike) = self.sorted(solids, hooks);
        let mut list: Vec<Instance> = Vec::with_capacity(balls.len());
        let is_seen = |ball: &Ball| is_within(&sides, ball);
        let mut runs = |keep: &dyn Fn(&Ball) -> bool, clear: bool| -> Vec<Run> {
            let mut runs: Vec<Run> = Vec::new();
            for own in alike.iter().filter(|own| clear || !own.is_clear) {
                let from = list.len() as u32;
                let kept = balls[own.all.clone()].iter().filter(|ball| keep(ball));
                list.extend(kept.map(|ball| Instance::of(&solids[ball.of as usize])));
                let to = list.len() as u32;
                if to > from {
                    runs.push((own.look, from..to));
                }
            }
            runs
        };
        let of = |ball: &Ball| &solids[ball.of as usize];
        let seen = runs(&is_seen, false);
        let picked = if solids.iter().any(|s| s.picked) {
            runs(&|ball| of(ball).picked && is_seen(ball), true)
        } else {
            Vec::new()
        };
        // What's clear one by one, the farthest first.
        let clear = alike.iter().filter(|own| own.is_clear);
        let clear = clear.flat_map(|own| &balls[own.all.clone()]);
        let mut far_first: Vec<(&Solid, f32)> = clear
            .filter(|ball| is_seen(ball))
            .map(|ball| (of(ball), dot(scene.eye.ways[2], ball.at)))
            .collect();
        far_first.sort_by(|a, b| b.1.total_cmp(&a.1));
        let through: Vec<Run> = far_first
            .into_iter()
            .map(|(solid, _)| {
                let n = list.len() as u32;
                list.push(Instance::of(solid));
                (look_of(solid), n..n + 1)
            })
            .collect();

        // What each picture of the sun's shows, drawn again only if that's changed.
        let has_sun = scene.day.sun_bright > 0.0;
        let suns = if has_sun { &suns[..] } else { &[] };
        let mut by_sun: Vec<(usize, Vec<Run>)> = Vec::new();
        for (n, sun) in suns.iter().enumerate() {
            let clip = sun.to_clip();
            let from = list.len();
            // One that sees elsewhere than it did is drawn whatever's there: what it's
            // of is found out once it stays.
            let was = self.sun_kept[n].filter(|(was, _)| *was == clip);
            let mut print = was.map(|_| lamps::Print::default());
            let mut runs: Vec<Run> = Vec::new();
            for own in alike.iter().filter(|own| !own.is_clear) {
                let start = list.len() as u32;
                for ball in &balls[own.all.clone()] {
                    let solid = of(ball);
                    if !solid.shades || !sun.meets(ball.at, ball.round) {
                        continue;
                    }
                    let instance = Instance::of(solid);
                    if let Some(print) = &mut print {
                        self.add_to(print, &instance, solid, hooks);
                    }
                    list.push(instance);
                }
                let run = (own.look, start..list.len() as u32);
                if !run.1.is_empty() {
                    if let Some(print) = &mut print {
                        print.add(bytemuck::cast_slice(&self.names_of(&run)));
                    }
                    runs.push(run);
                }
            }
            let now = print.map_or(0, lamps::Print::done);
            if now != 0 && was.is_some_and(|(_, was)| was == now) {
                list.truncate(from);
                continue;
            }
            self.sun_kept[n] = Some((clip, now));
            self.see_otherwise(queue, FROM_THE_SUN + n, clip);
            by_sun.push((n, runs));
        }
        self.suns_again = by_sun.len();
        // Water's seen into as far as what's behind it.
        let is_water = |run: &Run| self.worn(run.0).is_some_and(|(worn, _)| worn.is_water);
        let knows_far = has_corners || (!self.no_corners && through.iter().any(is_water));
        if knows_far {
            self.see_otherwise(queue, FROM_THE_EYE, scene.eye.to_clip(size));
            self.corners.ready(queue, &scene.eye, size);
        }

        // What each lamp sees, drawn again only where that's changed.
        let dots = self.lamp_dots;
        let lighting = lamps::Lighting::over(&self.lit, &scene.eye, &sides, size, dots, &mut kept);
        let mut round_lamps: Vec<(usize, Vec<Run>)> = Vec::new();
        for (lamp, tiles) in &lighting.tiles {
            // Those near it, each way of looking by itself.
            let mut near: Vec<Ball> = Vec::new();
            let mut near_alike: Vec<(&Alike, std::ops::Range<usize>)> = Vec::new();
            for own in alike.iter().filter(|own| !own.is_clear) {
                let from = near.len();
                let all = balls[own.all.clone()].iter();
                near.extend(all.filter(|ball| lamp.reaches(ball.at, ball.round)));
                if near.len() > from {
                    near_alike.push((own, from..near.len()));
                }
            }
            for tile in tiles {
                let from = list.len();
                let mut runs: Vec<Run> = Vec::new();
                // What it's a picture of.
                let mut print = lamps::Print::default();
                print.add(bytemuck::bytes_of(&tile.clip));
                for (own, all) in &near_alike {
                    let start = list.len();
                    for ball in &near[all.clone()] {
                        let solid = of(ball);
                        if !solid.shades || !is_within(&tile.sides, ball) {
                            continue;
                        }
                        let instance = Instance::of(solid);
                        self.add_to(&mut print, &instance, solid, hooks);
                        list.push(instance);
                    }
                    let run = (own.look, start as u32..list.len() as u32);
                    if !run.1.is_empty() {
                        print.add(bytemuck::cast_slice(&self.names_of(&run)));
                        runs.push(run);
                    }
                }
                if kept.is_old(tile.n, print) {
                    self.see_otherwise(queue, tile.n, tile.clip);
                    round_lamps.push((tile.n, runs));
                } else {
                    list.truncate(from);
                }
            }
        }
        self.kept = kept;
        self.lamps_again = round_lamps.len();
        queue.write_buffer(&self.lamps[0], 0, lighting.lamps());
        queue.write_buffer(&self.lamps[1], 0, lighting.cells());

        let bytes: &[u8] = bytemuck::cast_slice(&list);
        if self.instances.size() < bytes.len() as u64 {
            self.instances = instance_room(device, list.len().next_power_of_two());
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.instances, 0, bytes);
        }
        self.put_hooks(device, queue, hooks);
        let told = Told::of(suns, self.sheet);
        queue.write_buffer(
            &self.world,
            0,
            bytemuck::bytes_of(&uniforms(scene, told, [has_corners, knows_far], size)),
        );
        self.ready_ms = start.elapsed().as_secs_f64() * 1.0e3;
        let ([r, g, b], wide) = scene.outline;
        let outline = [r, g, b, wide.clamp(0.0, 3.0)];
        queue.write_buffer(&self.outline_colour, 0, bytemuck::bytes_of(&outline));
        let is_made =
            |p: &Pictures| p.size == size && p.unfinished.is_some() == finishing.is_some();
        if !self.pictures.as_ref().is_some_and(is_made) {
            self.pictures = Some(self.pictures_for(device, size));
        }
        let Some(pictures) = &self.pictures else {
            return;
        };

        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("3D") });
        let depth = |view, store| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store,
            }),
            stencil_ops: None,
        };
        let colour = |view, resolve_target, load| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let pass_over = |encoder: &mut wgpu::CommandEncoder,
                         label,
                         colours: &[_],
                         depth,
                         draw: &dyn Fn(&mut wgpu::RenderPass<'_>)| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: colours,
                depth_stencil_attachment: depth,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.hooks.group, &[]);
            draw(&mut pass);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        // What's in a part of a picture that's shared, wiped and drawn again.
        let part = |view| {
            let mut attachment = depth(view, wgpu::StoreOp::Store);
            attachment.depth_ops = Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            });
            Some(attachment)
        };
        let again = |pass: &mut wgpu::RenderPass<'_>,
                     [x, y]: [u32; 2],
                     wide: u32,
                     of: usize,
                     runs: &[Run]| {
            pass.set_viewport(x as f32, y as f32, wide as f32, wide as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, wide, wide);
            pass.set_pipeline(&self.wipe);
            pass.draw(0..3, 0..1);
            pass.set_bind_group(0, &self.hooks.others[of], &[]);
            self.draw_worn(pass, runs, 1, |worn| &self.shadow[usize::from(worn.is_cut)]);
        };
        if !by_sun.is_empty() {
            pass_over(
                &mut encoder,
                "shadows",
                &[],
                part(&self.shadow_view),
                &|pass| {
                    for (n, runs) in &by_sun {
                        again(
                            pass,
                            self.sheet.corner(*n),
                            self.sheet.dots,
                            FROM_THE_SUN + n,
                            runs,
                        );
                    }
                },
            );
        }
        if !round_lamps.is_empty() {
            pass_over(
                &mut encoder,
                "lamps' shadows",
                &[],
                part(&self.lamp_view),
                &|pass| {
                    for (n, runs) in &round_lamps {
                        again(pass, lamps::Kept::corner(*n, dots), dots, *n, runs);
                    }
                },
            );
        }
        if knows_far {
            let far = depth(&pictures.half.depth, wgpu::StoreOp::Store);
            pass_over(&mut encoder, "how far off", &[], Some(far), &|pass| {
                pass.set_bind_group(0, &self.hooks.others[FROM_THE_EYE], &[]);
                self.draw_worn(pass, &seen, 1, |worn| {
                    &self.shadow[usize::from(worn.is_cut)]
                });
            });
            if has_corners {
                self.corners.draw(&mut encoder, &pictures.half);
            }
        }
        let (one, many, colours) = match (&pictures.unfinished, &self.bright_colours) {
            (Some(own), Some(bright)) => (&own.one, &own.many, bright),
            _ => (target.view(), &pictures.many, &self.plain_colours),
        };
        let (into, then) = match many {
            Some(many) => (many, Some(one)),
            None => (one, None),
        };
        pass_over(
            &mut encoder,
            "3D",
            &[colour(into, then, clear)],
            Some(depth(&pictures.depth, wgpu::StoreOp::Discard)),
            &|pass| {
                pass.set_pipeline(&colours.sky);
                pass.draw(0..3, 0..1);
                pass.set_bind_group(1, &pictures.lit_by, &[]);
                let solid = |worn: &Worn| {
                    let how = if worn.is_water {
                        3
                    } else if worn.is_clear {
                        2
                    } else {
                        usize::from(worn.is_cut)
                    };
                    &colours.solid[how][usize::from(worn.both_sides)]
                };
                self.draw_worn(pass, &seen, 2, solid);
                if scene.grid.is_some_and(|g| g.cell > 0.0) {
                    pass.set_pipeline(&colours.grid);
                    pass.draw(0..4, 0..1);
                }
                pass.set_bind_group(1, &pictures.lit_by, &[]);
                self.draw_worn(pass, &through, 2, solid);
            },
        );
        if let (Some(own), Some(finisher), Some(finishing)) =
            (&pictures.unfinished, &self.finisher, &finishing)
        {
            finisher.ready(queue, own, finishing);
            finisher.draw(&mut encoder, own, finishing.how.glow > 0.0, target.view());
        }
        if !picked.is_empty() && wide > 0.0 {
            pass_over(
                &mut encoder,
                "picked",
                &[colour(&pictures.mask, None, clear)],
                None,
                &|pass| {
                    for run in &picked {
                        pass.set_pipeline(&self.mask[usize::from(self.bends(run))]);
                        self.draw_runs(pass, std::slice::from_ref(run));
                    }
                },
            );
            let load = wgpu::LoadOp::Load;
            pass_over(
                &mut encoder,
                "outline",
                &[colour(target.view(), None, load)],
                None,
                &|pass| {
                    pass.set_pipeline(&self.outline);
                    pass.set_bind_group(0, &pictures.outlined, &[]);
                    pass.draw(0..3, 0..1);
                },
            );
        }
        queue.submit([encoder.finish()]);
    }

    /// Draws `runs` each in its own skin, given as the program's group `place`,
    /// by the program `with` gives for it.
    fn draw_worn<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        runs: &[Run],
        place: u32,
        with: impl Fn(&Worn) -> &'a Programs,
    ) {
        let mut last: Option<(usize, *const wgpu::RenderPipeline)> = None;
        for run in runs {
            let Some((worn, n)) = self.worn(run.0) else {
                continue;
            };
            let program = &with(worn)[usize::from(self.bends(run))];
            let is_same = |(skin, had): (usize, *const _)| (skin == n, std::ptr::eq(had, program));
            let (same_skin, same_program) = last.map_or((false, false), is_same);
            if !same_program {
                pass.set_pipeline(program);
            }
            if !same_skin || !same_program {
                pass.set_bind_group(place, &worn.group, &[]);
            }
            last = Some((n, std::ptr::from_ref(program)));
            self.draw_runs(pass, std::slice::from_ref(run));
        }
    }

    /// `solids` with the balls round them, those that look alike beside each other,
    /// bent as `hooks` have them.
    fn sorted(&self, solids: &[Solid], hooks: &[Rows]) -> (Vec<Ball>, Vec<Alike>) {
        const NONE: u32 = u32::MAX;
        // Each way of looking found so far, how many do, and another of its shape.
        let mut looks: Vec<(Look, u32, u32)> = Vec::new();
        let mut first_of = vec![NONE; self.meshes.len()];
        let mut found: Vec<(u32, Ball)> = Vec::with_capacity(solids.len());
        for (of, solid) in solids.iter().enumerate() {
            let Some((at, round)) = self.ball(solid, hooks) else {
                continue;
            };
            let look = look_of(solid);
            let first = &mut first_of[solid.mesh.0];
            let mut n = *first;
            while n != NONE && looks[n as usize].0 != look {
                n = looks[n as usize].2;
            }
            if n == NONE {
                n = looks.len() as u32;
                looks.push((look, 0, *first));
                *first = n;
            }
            looks[n as usize].1 += 1;
            let of = of as u32;
            found.push((n, Ball { of, at, round }));
        }
        let mut order: Vec<usize> = (0..looks.len()).collect();
        order.sort_unstable_by_key(|n| looks[*n].0);
        let mut alike: Vec<Alike> = Vec::with_capacity(looks.len());
        // Where the next of each goes.
        let mut next = vec![0; looks.len()];
        let mut from = 0;
        for n in order {
            let (look, count, _) = looks[n];
            next[n] = from;
            alike.push(Alike {
                look,
                is_clear: self.worn(look).is_some_and(|(worn, _)| worn.is_clear),
                all: from..from + count as usize,
            });
            from += count as usize;
        }
        let nowhere = Ball {
            of: 0,
            at: [0.0; 3],
            round: 0.0,
        };
        let mut balls = vec![nowhere; found.len()];
        for (n, ball) in found {
            let at = &mut next[n as usize];
            balls[*at] = ball;
            *at += 1;
        }
        (balls, alike)
    }

    /// The world as something else than the eye sees it is what `clip` makes of it:
    /// `which` of those there are.
    fn see_otherwise(&self, queue: &wgpu::Queue, which: usize, clip: [[f32; 4]; 4]) {
        let world = Uniforms {
            sun_clip: clip,
            ..Uniforms::zeroed()
        };
        queue.write_buffer(&self.other_worlds[which], 0, bytemuck::bytes_of(&world));
    }

    /// `solid`, drawn as `instance`, is in the picture `print` is of.
    fn add_to(&self, print: &mut lamps::Print, instance: &Instance, solid: &Solid, hooks: &[Rows]) {
        // Which hooks it starts at makes no difference, what those say does.
        print.add(bytemuck::bytes_of(&Instance {
            hooks: 0,
            ..*instance
        }));
        if let Some(rows) = self.hooks_of(solid, hooks) {
            print.add(bytemuck::cast_slice(rows));
        }
    }

    /// The names of the shape and the skin of `run`, and how many it has.
    fn names_of(&self, run: &Run) -> [u64; 3] {
        let ((mesh, ..), range) = run;
        let mesh = self.meshes.get(mesh.0).and_then(Option::as_ref);
        let worn = self.worn(run.0);
        [
            mesh.map_or(0, |mesh| mesh.named),
            worn.map_or(0, |(worn, _)| worn.named),
            range.len() as u64,
        ]
    }

    /// How the hooks `solid` hangs on stand, of all `hooks`.
    fn hooks_of<'a>(&self, solid: &Solid, hooks: &'a [Rows]) -> Option<&'a [Rows]> {
        let loaded = self.meshes.get(solid.mesh.0)?.as_ref()?;
        let first = solid.hooks? as usize;
        let count = loaded.hung.iter().map(|(hook, ..)| *hook + 1).max()?;
        hooks.get(first..first + count as usize)
    }

    /// Whether what's in `run` bends.
    fn bends(&self, ((mesh, _, hangs), _): &Run) -> bool {
        let loaded = self.meshes.get(mesh.0).and_then(Option::as_ref);
        *hangs && loaded.is_some_and(|loaded| loaded.holds.is_some())
    }

    fn draw_runs(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Run]) {
        if runs.is_empty() {
            return;
        }
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for ((mesh, ..), range) in runs {
            if let Some(Some(loaded)) = self.meshes.get(mesh.0) {
                if let Some(holds) = &loaded.holds {
                    pass.set_vertex_buffer(2, holds.slice(..));
                }
                pass.set_vertex_buffer(0, loaded.corners.slice(..));
                pass.set_index_buffer(loaded.order.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..loaded.count, 0, range.clone());
            }
        }
    }

    fn pictures_for(&self, device: &wgpu::Device, size: [u32; 2]) -> Pictures {
        let mask = texture(device, "picked", size, 1, MASK);
        let half = self.corners.half(device, size);
        let seen = wgpu::BindingResource::TextureView;
        let lit_by = [
            seen(&self.shadow_view),
            wgpu::BindingResource::Sampler(&self.shadow_reader),
            self.lamps[0].as_entire_binding(),
            self.lamps[1].as_entire_binding(),
            seen(&self.lamp_view),
            seen(&half.depth),
            seen(&half.open),
        ];
        let entries: Vec<wgpu::BindGroupEntry<'_>> = (0..)
            .zip(lit_by)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let lit_by = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadows"),
            layout: &self.shadow_layout,
            entries: &entries,
        });
        Pictures {
            half,
            lit_by,
            size,
            unfinished: self
                .finishing
                .and(self.finisher.as_ref())
                .map(|finisher| finisher.unfinished(device, size, self.samples)),
            many: (self.samples > 1 && self.finishing.is_none())
                .then(|| texture(device, "3D, smooth", size, self.samples, FORMAT)),
            depth: texture(device, "3D depth", size, self.samples, DEPTH),
            outlined: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("outline"),
                layout: &self.outline_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&mask),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.outline_colour.as_entire_binding(),
                    },
                ],
            }),
            mask,
        }
    }
}

/// What tells how `solid` is drawn from others.
fn look_of(solid: &Solid) -> Look {
    (solid.mesh, solid.wears, solid.hooks.is_some())
}

/// Whether any of `ball` may be within `sides`, each a way in and how far along it.
fn is_within(sides: &[(V3, f32)], ball: &Ball) -> bool {
    let inside = |(way, off): &(V3, f32)| dot(*way, ball.at) + off >= -ball.round;
    sides.iter().all(inside)
}

/// What tells whether something changes a picture at all, before it's worked out.
pub struct Shows<'a> {
    sides: Vec<(V3, f32)>,
    suns: Vec<Sun>,
    lamps: &'a [Lamp],
}

impl<'a> Shows<'a> {
    /// For a picture `size` big of `scene`, lit by `lamps` too.
    pub fn over(scene: &Scene, size: [u32; 2], lamps: &'a [Lamp]) -> Self {
        Self {
            sides: sides(&scene.eye, size),
            suns: Sun::all(
                &scene.eye,
                scene.eye.edges(size),
                scene.day.to_sun,
                Sheet::new(false, u32::MAX),
            ),
            lamps,
        }
    }

    /// Whether anything within `round` of `at` may be seen in it, or throw a shadow
    /// that is.
    pub fn may_show(&self, at: V3, round: f32) -> bool {
        let ball = Ball { of: 0, at, round };
        let near = |lamp: &Lamp| lamp.shades && lamp.reaches(at, round);
        is_within(&self.sides, &ball)
            || self.suns.iter().any(|sun| sun.meets(at, round))
            || self.lamps.iter().any(near)
    }
}

/// The sides of what `eye` sees: each a way in, and how far along it.
fn sides(eye: &Eye, size: [u32; 2]) -> Vec<(V3, f32)> {
    let columns = eye.to_clip(size);
    let row = |n: usize| [0, 1, 2, 3].map(|c| columns[c][n]);
    let (x, y, w) = (row(0), row(1), row(3));
    let mut found = Vec::with_capacity(5);
    for (row, sign) in [(x, 1.0), (x, -1.0), (y, 1.0), (y, -1.0)] {
        let [a, b, c, d] = [0, 1, 2, 3].map(|n| w[n] + sign * row[n]);
        let long = dot([a, b, c], [a, b, c]).sqrt().max(1.0e-12);
        found.push(([a / long, b / long, c / long], d / long));
    }
    if matches!(eye.width, Width::Angle(_)) {
        found.push((eye.ways[2], -dot(eye.ways[2], eye.at)));
    }
    found
}

/// What the drawing programs know of `scene`, its sun's pictures being as `suns`
/// says.
fn uniforms(
    scene: &Scene,
    suns: Told,
    [has_corners, knows_far]: [bool; 2],
    size: [u32; 2],
) -> Uniforms {
    let Scene { eye, day, .. } = scene;
    let four = |[x, y, z]: V3, w: f32| [x, y, z, w];
    // Where the picture's right and top edges are, one unit ahead.
    let [w, h] = size.map(|n| n.max(1) as f32);
    let up = match eye.width {
        Width::Angle(degrees) => (degrees.clamp(1.0, 170.0).to_radians() / 2.0).tan(),
        Width::Flat(_) => 0.0,
    };
    let half = size.map(|n| n.div_ceil(2));
    let is_flat = matches!(eye.width, Width::Flat(_));
    let fog = day.fog.filter(|_| !is_flat);
    let [begins, thick] = fog.unwrap_or([0.0, 1.0]);
    let behind = scene.behind.unwrap_or(Behind {
        top: day.top,
        foot: day.foot,
        under: day.foot,
    });
    let own = if scene.behind.is_some() { 1.0 } else { 0.0 };
    let [across, forward] = scene.grid.map_or([[0.0; 3]; 2], |g| g.axes);
    Uniforms {
        clip: eye.to_clip(size),
        sun_clip: [[0.0; 4]; 4],
        eye: four(eye.at, if is_flat { 1.0 } else { 0.0 }),
        right: four(eye.ways[0].map(|n| n * up * w / h), 0.0),
        up: four(eye.ways[1].map(|n| n * up), 0.0),
        ahead: four(eye.ways[2], 0.0),
        sun_way: four(
            unit(day.to_sun, [0.0, 1.0, 0.0]),
            if knows_far { 1.0 } else { 0.0 },
        ),
        sun: light(day.sun, day.sun_bright),
        top: four(day.top, 1.0),
        foot: four(day.foot, 1.0),
        ground: light(day.ground, 0.7),
        fog: [
            begins,
            thick.max(begins + 0.1),
            if fog.is_some() { 1.0 } else { 0.0 },
            scene.time,
        ],
        // Lying round what's under the eye, and reaching farther the higher
        // it's seen from.
        grid: scene.grid.map_or([0.0; 4], |g| {
            let high = (eye.at[1] - g.height).abs();
            let far = (g.cell * 150.0).max(high * 40.0);
            [g.cell.max(0.0), g.height, far, 0.0]
        }),
        grid_across: four(across, 0.0),
        grid_forward: four(forward, 0.0),
        behind_top: four(behind.top, own),
        behind_foot: four(behind.foot, 0.0),
        behind_under: four(behind.under, 0.0),
        dry_count: [scene.dry.iter().flatten().count() as f32, 0.0, 0.0, 0.0],
        dry: rows_of(&scene.dry),
        suns,
        corners: [
            if has_corners {
                day.corners.clamp(0.0, 1.0)
            } else {
                0.0
            },
            half[0].max(1) as f32 / w,
            half[1].max(1) as f32 / h,
            match eye.deep() {
                Deep::Near(all) | Deep::Flat(all) => all,
            },
        ],
        under: scene.under.map_or([0.0; 4], |(colour, clear)| {
            let [r, g, b, _] = light(colour, 1.0);
            [r, g, b, 1.0 / clear.max(0.01)]
        }),
    }
}

/// The rows that say how far in each of `rooms` a place in the world is.
fn rows_of(rooms: &[Option<Stands>; MOST_DRY]) -> [[f32; 4]; 3 * MOST_DRY] {
    let mut rows = [[0.0; 4]; 3 * MOST_DRY];
    for (room, rows) in rooms.iter().flatten().zip(rows.chunks_exact_mut(3)) {
        for (way, row) in room.ways.iter().zip(rows) {
            let long = way.iter().map(|v| v * v).sum::<f32>().max(1.0e-12);
            let [x, y, z] = way.map(|v| v / long);
            let [a, b, c] = room.at;
            *row = [x, y, z, -(x * a + y * b + z * c)];
        }
    }
    rows
}

#[cfg(test)]
#[path = "solid_tests.rs"]
pub(crate) mod tests;
