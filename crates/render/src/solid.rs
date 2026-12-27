//! Drawing in 3D: solid shapes in the light of a sun, with their shadows, a
//! sky, fog, a grid lying in the level and a line round what's picked.

use crate::eye::{Eye, V3, Width, along, cross, dot, unit};
use crate::{FORMAT, Target};
use bytemuck::{Pod, Zeroable};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// How far round what's looked at things throw shadows, in units.
const SHADOWS: f32 = 45.0;
/// How far towards the sun something may be and still throw one.
const SUN_FAR: f32 = 400.0;

/// A corner of a shape.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Corner {
    /// Its place in the shape.
    pub at: V3,
    /// The way its side is turned.
    pub out: V3,
    /// Red, green, blue, and one that isn't used yet.
    pub colour: [u8; 4],
}

impl Corner {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Corner>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4],
    };
}

/// A shape, as triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// Its corners.
    pub corners: Vec<Corner>,
    /// The three corners each goes between, clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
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
    /// Where it is.
    pub stands: Stands,
    /// Multiplied with its corners' colours.
    pub tint: [f32; 3],
    /// It throws a shadow.
    pub shades: bool,
    /// A line goes round it.
    pub picked: bool,
}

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
}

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
}

/// A colour as it's written, as light.
fn light([r, g, b]: [f32; 3], bright: f32) -> [f32; 4] {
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
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Instance {
    x: V3,
    y: V3,
    z: V3,
    at: V3,
    tint: [f32; 4],
}

impl Instance {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Instance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            3 => Float32x3, 4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x4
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
            tint: [r, g, b, 1.0],
        }
    }
}

/// A shape's own room on the card.
#[derive(Debug)]
struct Loaded {
    corners: wgpu::Buffer,
    order: wgpu::Buffer,
    count: u32,
    /// The middle of a ball round it, and how big that is.
    ball: (V3, f32),
}

/// The pictures drawn into on the way, for one size of target.
#[derive(Debug)]
struct Pictures {
    size: [u32; 2],
    many: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    mask: wgpu::TextureView,
    outlined: wgpu::BindGroup,
}

/// Neighbours in the list drawn together: a shape, and which of the list.
type Run = (MeshId, std::ops::Range<u32>);

/// What the card needs to draw in 3D, made once.
#[derive(Debug)]
pub struct Solids {
    samples: u32,
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    grid: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    outline: wgpu::RenderPipeline,
    world: wgpu::Buffer,
    world_group: wgpu::BindGroup,
    outline_layout: wgpu::BindGroupLayout,
    outline_colour: wgpu::Buffer,
    shadow_view: wgpu::TextureView,
    shadow_group: wgpu::BindGroup,
    /// How many dots the sun's picture is, each way.
    shadow_dots: u32,
    meshes: Vec<Option<Loaded>>,
    instances: wgpu::Buffer,
    pictures: Option<Pictures>,
    /// How long getting the last picture ready took, in milliseconds.
    ready_ms: f64,
}

fn texture(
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

fn instance_room(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("solids"),
        size: (count * std::mem::size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Solids {
    /// Makes the drawing programs on `device`: lighter ones, with rougher
    /// edges and shadows, for one that draws `without_a_card`.
    pub fn new(device: &wgpu::Device, without_a_card: bool) -> Self {
        let samples = if without_a_card { 1 } else { 4 };
        let most = device.limits().max_texture_dimension_2d;
        let shadow_dots = (if without_a_card { 1024 } else { 4096 }).min(most);
        let shader = device.create_shader_module(wgpu::include_wgsl!("solid.wgsl"));
        let layout_of = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let world_layout = layout_of("3D world", &[entry(0, UNIFORM)]);
        let shadow_layout = layout_of(
            "shadows",
            &[
                entry(0, read_as(wgpu::TextureSampleType::Depth)),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
            ],
        );
        let mask = read_as(wgpu::TextureSampleType::Float { filterable: false });
        let outline_layout = layout_of("outline", &[entry(0, mask), entry(1, UNIFORM)]);

        let program = |label: &str,
                       groups: &[Option<&wgpu::BindGroupLayout>],
                       vertex: &str,
                       fragment: Option<(&str, wgpu::TextureFormat, Option<wgpu::BlendState>)>,
                       buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                       depth: Option<(bool, wgpu::CompareFunction)>,
                       samples: u32| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            let targets = fragment.map(|(_, format, blend)| {
                [Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })]
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: (vertex == "vs_solid" || vertex == "vs_mask")
                        .then_some(wgpu::Face::Back),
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
                fragment: fragment
                    .zip(targets.as_ref())
                    .map(|((entry, ..), targets)| wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets,
                    }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shapes = [Some(Corner::LAYOUT), Some(Instance::LAYOUT)];
        let seen = [Some(&world_layout), Some(&shadow_layout)];
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        use wgpu::CompareFunction::{Always, Greater, GreaterEqual};
        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let world = buffer("3D world", std::mem::size_of::<Uniforms>() as u64);
        let shadow_view = texture(device, "shadows", [shadow_dots; 2], 1, DEPTH);
        let compares = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadows"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(GreaterEqual),
            ..Default::default()
        });
        Self {
            samples,
            sky: program(
                "sky",
                &[Some(&world_layout)],
                "vs_all",
                Some(("fs_sky", FORMAT, None)),
                &[],
                Some((false, Always)),
                samples,
            ),
            solid: program(
                "solids",
                &seen,
                "vs_solid",
                Some(("fs_solid", FORMAT, None)),
                &shapes,
                Some((true, Greater)),
                samples,
            ),
            shadow: program(
                "shadows",
                &[Some(&world_layout)],
                "vs_shadow",
                None,
                &shapes,
                Some((true, Greater)),
                1,
            ),
            grid: program(
                "grid",
                &[Some(&world_layout)],
                "vs_grid",
                Some(("fs_grid", FORMAT, over)),
                &[],
                Some((false, Greater)),
                samples,
            ),
            mask: program(
                "picked",
                &[Some(&world_layout)],
                "vs_mask",
                Some(("fs_mask", MASK, None)),
                &shapes,
                None,
                1,
            ),
            outline: program(
                "outline",
                &[Some(&outline_layout)],
                "vs_all",
                Some(("fs_outline", FORMAT, over)),
                &[],
                None,
                1,
            ),
            world_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D world"),
                layout: &world_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: world.as_entire_binding(),
                }],
            }),
            world,
            outline_colour: buffer("outline", 16),
            outline_layout,
            shadow_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadows"),
                layout: &shadow_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&shadow_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&compares),
                    },
                ],
            }),
            shadow_view,
            shadow_dots,
            meshes: Vec::new(),
            instances: instance_room(device, 64),
            pictures: None,
            ready_ms: 0.0,
        }
    }

    /// Puts a shape on the card: none for one with nothing in it, or whose
    /// triangles go between corners it hasn't got.
    pub fn add_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &Mesh,
    ) -> Option<MeshId> {
        let count = mesh.corners.len() as u32;
        let is_whole = mesh.triangles.iter().flatten().all(|n| *n < count);
        if mesh.triangles.is_empty() || !is_whole {
            return None;
        }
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
        let loaded = Loaded {
            corners: buffer(
                "a shape's corners",
                bytemuck::cast_slice(&mesh.corners),
                wgpu::BufferUsages::VERTEX,
            ),
            order: buffer(
                "a shape's triangles",
                bytemuck::cast_slice(&mesh.triangles),
                wgpu::BufferUsages::INDEX,
            ),
            count: mesh.triangles.len() as u32 * 3,
            ball: (middle, round),
        };
        let free = self.meshes.iter().position(Option::is_none);
        let n = free.unwrap_or(self.meshes.len());
        if free.is_none() {
            self.meshes.push(None);
        }
        self.meshes[n] = Some(loaded);
        Some(MeshId(n))
    }

    /// Takes a shape off the card: its name goes to the next one added.
    pub fn forget(&mut self, mesh: MeshId) {
        if let Some(place) = self.meshes.get_mut(mesh.0) {
            *place = None;
        }
    }

    /// How long getting the last picture ready took, before the graphics
    /// card, in milliseconds.
    pub fn ready_ms(&self) -> f64 {
        self.ready_ms
    }

    /// The ball round `solid` where it stands.
    fn ball(&self, solid: &Solid) -> Option<(V3, f32)> {
        let (middle, round) = self.meshes.get(solid.mesh.0)?.as_ref()?.ball;
        let Stands { ways, at } = solid.stands;
        let place = (0..3).fold(at, |p, n| along(p, ways[n], middle[n]));
        let most = ways.map(|w| dot(w, w)).into_iter().fold(0.0, f32::max);
        Some((place, round * most.sqrt()))
    }

    /// Draws `solids` as `scene` has them seen, into `target`.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &Target,
        scene: &Scene,
        solids: &[Solid],
    ) {
        let start = std::time::Instant::now();
        let size = target.size();
        let sun = Sun::over(scene, self.shadow_dots);
        let sides = sides(&scene.eye, size);
        // Each with the ball round it, those of a shape beside each other.
        let mut all: Vec<(&Solid, V3, f32)> = solids
            .iter()
            .filter_map(|s| self.ball(s).map(|(at, round)| (s, at, round)))
            .collect();
        if !all.is_sorted_by_key(|(s, ..)| s.mesh) {
            all.sort_by_key(|(s, ..)| s.mesh);
        }
        let mut list: Vec<Instance> = Vec::with_capacity(2 * all.len());
        let mut runs = |keep: &dyn Fn(&Solid, V3, f32) -> bool| -> Vec<Run> {
            let mut runs: Vec<Run> = Vec::new();
            for (solid, ..) in all.iter().filter(|(s, at, round)| keep(s, *at, *round)) {
                let n = list.len() as u32;
                list.push(Instance::of(solid));
                match runs.last_mut() {
                    Some((mesh, range)) if *mesh == solid.mesh => range.end = n + 1,
                    _ => runs.push((solid.mesh, n..n + 1)),
                }
            }
            runs
        };
        let is_seen =
            |at: V3, round: f32| sides.iter().all(|(way, off)| dot(*way, at) + off >= -round);
        let seen = runs(&|_, at, round| is_seen(at, round));
        let shading = runs(&|s, at, round| s.shades && sun.meets(at, round));
        let picked = runs(&|s, at, round| s.picked && is_seen(at, round));

        let bytes: &[u8] = bytemuck::cast_slice(&list);
        if self.instances.size() < bytes.len() as u64 {
            self.instances = instance_room(device, list.len().next_power_of_two());
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.instances, 0, bytes);
        }
        queue.write_buffer(
            &self.world,
            0,
            bytemuck::bytes_of(&uniforms(scene, &sun, size)),
        );
        self.ready_ms = start.elapsed().as_secs_f64() * 1.0e3;
        let ([r, g, b], wide) = scene.outline;
        let outline = [r, g, b, wide.clamp(0.0, 3.0)];
        queue.write_buffer(&self.outline_colour, 0, bytemuck::bytes_of(&outline));
        if self.pictures.as_ref().is_none_or(|p| p.size != size) {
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
        let mut pass_over =
            |label, colours: &[_], depth, draw: &dyn Fn(&mut wgpu::RenderPass<'_>)| {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: colours,
                    depth_stencil_attachment: depth,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_bind_group(0, &self.world_group, &[]);
                draw(&mut pass);
            };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        pass_over(
            "shadows",
            &[],
            Some(depth(&self.shadow_view, wgpu::StoreOp::Store)),
            &|pass| {
                pass.set_pipeline(&self.shadow);
                self.draw_runs(pass, &shading);
            },
        );
        let (into, then) = match &pictures.many {
            Some(many) => (many, Some(target.view())),
            None => (target.view(), None),
        };
        pass_over(
            "3D",
            &[colour(into, then, clear)],
            Some(depth(&pictures.depth, wgpu::StoreOp::Discard)),
            &|pass| {
                pass.set_pipeline(&self.sky);
                pass.draw(0..3, 0..1);
                pass.set_pipeline(&self.solid);
                pass.set_bind_group(1, &self.shadow_group, &[]);
                self.draw_runs(pass, &seen);
                if scene.grid.is_some_and(|g| g.cell > 0.0) {
                    pass.set_pipeline(&self.grid);
                    pass.draw(0..4, 0..1);
                }
            },
        );
        if !picked.is_empty() && wide > 0.0 {
            pass_over(
                "picked",
                &[colour(&pictures.mask, None, clear)],
                None,
                &|pass| {
                    pass.set_pipeline(&self.mask);
                    self.draw_runs(pass, &picked);
                },
            );
            let load = wgpu::LoadOp::Load;
            pass_over(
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

    fn draw_runs(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Run]) {
        if runs.is_empty() {
            return;
        }
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for (mesh, range) in runs {
            if let Some(Some(loaded)) = self.meshes.get(mesh.0) {
                pass.set_vertex_buffer(0, loaded.corners.slice(..));
                pass.set_index_buffer(loaded.order.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..loaded.count, 0, range.clone());
            }
        }
    }

    fn pictures_for(&self, device: &wgpu::Device, size: [u32; 2]) -> Pictures {
        let mask = texture(device, "picked", size, 1, MASK);
        Pictures {
            size,
            many: (self.samples > 1)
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

/// The sun's own picture of the level, which shadows are read from.
struct Sun {
    /// Its right, up, and the way its light goes.
    ways: [V3; 3],
    middle: V3,
    /// How far it sees to each side.
    reach: f32,
    /// How big a dot of it is, in units.
    dot: f32,
}

impl Sun {
    /// One seeing what `scene` looks at, in a picture `dots` wide.
    fn over(scene: &Scene, dots: u32) -> Self {
        let to_sun = unit(scene.day.to_sun, [0.0, 1.0, 0.0]);
        let forward = to_sun.map(|n| -n);
        let level = if to_sun[1].abs() > 0.99 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let side = unit(cross(level, forward), [1.0, 0.0, 0.0]);
        let ways = [side, cross(forward, side), forward];
        let eye = scene.eye;
        let reach = match eye.width {
            Width::Angle(_) => SHADOWS,
            Width::Flat(units) => SHADOWS.max(units * 1.5),
        };
        let ahead = match eye.width {
            Width::Angle(_) => reach * 0.7,
            Width::Flat(_) => 0.0,
        };
        let looked = along(eye.at, eye.ways[2], ahead);
        // Moved by whole dots, so edges don't swim as the eye goes.
        let dot_size = 2.0 * reach / dots as f32;
        let whole = |way: V3| (dot(way, looked) / dot_size).round() * dot_size;
        let across = along([0.0; 3], ways[0], whole(ways[0]));
        let middle = along(
            along(across, ways[1], whole(ways[1])),
            ways[2],
            dot(ways[2], looked),
        );
        Self {
            ways,
            middle,
            reach,
            dot: dot_size,
        }
    }

    /// Whether the shadow of a ball `round` at `at` may be seen in it.
    fn meets(&self, at: V3, round: f32) -> bool {
        let by = along(at, self.middle, -1.0);
        dot(self.ways[0], by).abs() < self.reach + round
            && dot(self.ways[1], by).abs() < self.reach + round
            && dot(self.ways[2], by).abs() < SUN_FAR + round
    }

    /// Four columns, near the sun 1 and far 0.
    fn to_clip(&self) -> [[f32; 4]; 4] {
        let [r, u, f] = self.ways;
        let row = |way: V3, by: f32, add: f32| {
            let [x, y, z] = way.map(|n| n * by);
            [x, y, z, add - dot(way, self.middle) * by]
        };
        let rows = [
            row(r, 1.0 / self.reach, 0.0),
            row(u, 1.0 / self.reach, 0.0),
            row(f, -0.5 / SUN_FAR, 0.5),
            [0.0, 0.0, 0.0, 1.0],
        ];
        [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| rows[r][c]))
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

fn uniforms(scene: &Scene, sun: &Sun, size: [u32; 2]) -> Uniforms {
    let Scene { eye, day, .. } = scene;
    let four = |[x, y, z]: V3, w: f32| [x, y, z, w];
    // Where the picture's right and top edges are, one unit ahead.
    let [w, h] = size.map(|n| n.max(1) as f32);
    let up = match eye.width {
        Width::Angle(degrees) => (degrees.clamp(1.0, 170.0).to_radians() / 2.0).tan(),
        Width::Flat(_) => 0.0,
    };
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
        sun_clip: sun.to_clip(),
        eye: four(eye.at, if is_flat { 1.0 } else { 0.0 }),
        right: four(eye.ways[0].map(|n| n * up * w / h), 0.0),
        up: four(eye.ways[1].map(|n| n * up), 0.0),
        ahead: four(eye.ways[2], 0.0),
        sun_way: four(sun.ways[2].map(|n| -n), sun.dot),
        sun: light(day.sun, day.sun_bright),
        top: four(day.top, 1.0),
        foot: four(day.foot, 1.0),
        ground: light(day.ground, 0.7),
        fog: [
            begins,
            thick.max(begins + 0.1),
            if fog.is_some() { 1.0 } else { 0.0 },
            sun.dot / (2.0 * sun.reach),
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
    }
}

#[cfg(test)]
#[path = "solid_tests.rs"]
mod tests;
