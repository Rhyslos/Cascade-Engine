//! The game's picture put in a window. The interface's own way of drawing a
//! picture works out several things for every pixel, which a computer without
//! a graphics card feels: this only copies them.

use eframe::egui::{self, Rect};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};

/// What puts pictures in a window: made once for each card.
struct Shower {
    layout: wgpu::BindGroupLayout,
    sharp: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Shower {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("the game's picture"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("game_picture.wgsl"));
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("the game's picture"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("the game's picture"),
                layout: Some(&pipelines),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sharp: pipeline("sharp"),
            smooth: pipeline("smoothed"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layout,
        }
    }
}

/// A picture ready to be put in a window.
#[derive(Clone)]
pub(crate) struct GamePicture {
    place: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl GamePicture {
    /// The picture `view` is of, for the windows of `gpu`: none where a
    /// window's colours aren't kept as the picture's are, and the interface's
    /// own way is needed.
    pub(crate) fn new(
        gpu: &egui_wgpu::RenderState,
        renderer: &mut egui_wgpu::Renderer,
        view: &wgpu::TextureView,
    ) -> Option<Self> {
        if gpu.target_format.is_srgb() {
            return None;
        }
        let device = &gpu.device;
        let shower = renderer
            .callback_resources
            .entry::<Shower>()
            .or_insert_with(|| Shower::new(device, gpu.target_format));
        let place = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("the game's picture's place"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("the game's picture"),
            layout: &shower.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: place.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shower.sampler),
                },
            ],
        });
        Some(Self { place, group })
    }

    /// Puts it at `at`, as `smooth` or with every pixel sharp.
    pub(crate) fn show(&self, painter: &egui::Painter, at: Rect, smooth: bool) {
        let showing = Showing {
            picture: self.clone(),
            at,
            smooth,
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(at, showing));
    }
}

/// A picture on its way to a window.
struct Showing {
    picture: GamePicture,
    at: Rect,
    smooth: bool,
}

/// Where `at` is in a window of `size` pixels: its left, top, right and
/// bottom, each from -1 to 1.
fn across(at: Rect, per_point: f32, [w, h]: [u32; 2]) -> [f32; 4] {
    let x = |points: f32| points * per_point / w.max(1) as f32 * 2.0 - 1.0;
    let y = |points: f32| 1.0 - points * per_point / h.max(1) as f32 * 2.0;
    [x(at.left()), y(at.top()), x(at.right()), y(at.bottom())]
}

impl CallbackTrait for Showing {
    fn prepare(
        &self,
        _: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        _: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let place = across(self.at, screen.pixels_per_point, screen.size_in_pixels);
        let bytes: Vec<u8> = place.iter().flat_map(|side| side.to_le_bytes()).collect();
        queue.write_buffer(&self.picture.place, 0, &bytes);
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(shower) = resources.get::<Shower>() else {
            return;
        };
        // Its place is in the whole window, so it's right with its edges
        // past the window's too.
        let [w, h] = info.screen_size_px.map(|side| side as f32);
        pass.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
        pass.set_pipeline(if self.smooth {
            &shower.smooth
        } else {
            &shower.sharp
        });
        pass.set_bind_group(0, &self.picture.group, &[]);
        pass.draw(0..4, 0..1);
    }
}

/// Fills what of `area` isn't under `picture` with `ink`: nothing twice, and
/// nothing at all where the picture is over all of it.
pub(crate) fn fill_round(painter: &egui::Painter, area: Rect, picture: Rect, ink: egui::Color32) {
    // A little under its edges, which may be part of a pixel in.
    let under = picture.shrink(1.0);
    if !under.is_positive() {
        painter.rect_filled(area, 0.0, ink);
        return;
    }
    if picture.contains_rect(area) {
        return;
    }
    for part in [
        area.with_max_y(under.top()),
        area.with_min_y(under.bottom()),
        area.with_max_x(under.left())
            .with_min_y(under.top())
            .with_max_y(under.bottom()),
        area.with_min_x(under.right())
            .with_min_y(under.top())
            .with_max_y(under.bottom()),
    ] {
        let part = part.intersect(area);
        if part.is_positive() {
            painter.rect_filled(part, 0.0, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, pos2, vec2};

    #[test]
    fn its_place_is_across_the_whole_window() {
        let whole = Rect::from_min_size(egui::Pos2::ZERO, vec2(640.0, 360.0));
        assert_eq!(across(whole, 2.0, [1280, 720]), [-1.0, 1.0, 1.0, -1.0]);
        let past = Rect::from_min_max(pos2(-320.0, 0.0), pos2(320.0, 180.0));
        assert_eq!(across(past, 2.0, [1280, 720]), [-2.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn only_what_s_round_the_picture_is_filled() {
        let area = Rect::from_min_size(egui::Pos2::ZERO, vec2(100.0, 60.0));
        let filled = |picture: Rect| {
            let ctx = egui::Context::default();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                fill_round(ui.painter(), area, picture, Color32::RED);
            });
            out.textures_delta.clear();
            let rects = out.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) => Some(rect.rect),
                _ => None,
            });
            rects.collect::<Vec<_>>()
        };
        assert_eq!(filled(area), [], "it's over all of it");
        assert_eq!(filled(area.expand(5.0)), []);
        let bars = filled(area.shrink2(vec2(10.0, 0.0)));
        // Every point is under the picture or in just one part.
        for (x, y) in [(5.0, 30.0), (95.0, 30.0), (5.0, 0.5), (95.0, 59.5)] {
            let at = pos2(x, y);
            assert_eq!(bars.iter().filter(|part| part.contains(at)).count(), 1);
        }
        assert!(!bars.iter().any(|part| part.contains(pos2(50.0, 30.0))));
        assert_eq!(filled(Rect::NOTHING), [area]);
    }
}
