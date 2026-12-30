//! The project's material files, read as they change, and how they're put on the
//! graphics card: the pictures of how rough, how much like metal and how dark a
//! place is made one, and a picture of heights made one of which way each leans.

use super::Editor;
use super::doc_tabs::Front;
use super::library_panel::read_picture_with;
use super::view3d::Drawn3;
use crate::library::{AssetId, Entry, Kind, Library};
use crate::pictures::OpenSheets;
use eframe::{egui, egui_wgpu, wgpu};
use game::material_files::{self, Look, MaterialFile, Through};
use game::world::World;
use image::RgbaImage;
use render::Target;
use render::solid::{Picture, Skin, SkinId, Solids};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

/// How soon it's looked again whether one's made.
const AGAIN: Duration = Duration::from_millis(40);
/// How deep a picture of heights is taken to be, as a share of how wide it is.
const DEEP: f32 = 0.02;
/// A ball in the Library, a side, in dots.
const BALL: u32 = 128;

/// How a file stands: how big, and when it last changed.
type Stamp = (u64, Option<SystemTime>);

/// What's known of one material's file.
struct Known {
    stamp: Stamp,
    file: Result<MaterialFile, String>,
}

/// What a skin on the card was made from: how it looks, and its pictures as they
/// were.
#[derive(Clone, PartialEq)]
struct MadeOf {
    look: Look,
    pictures: Vec<(String, Option<Stamp>)>,
}

/// A material's pictures, ready for the card.
struct Made {
    from: MadeOf,
    colour: Option<RgbaImage>,
    /// How dark, how rough and how much like metal, in one.
    feel: Option<RgbaImage>,
    bumps: Option<RgbaImage>,
    glow: Option<RgbaImage>,
}

/// The project's materials.
pub(super) struct MaterialLooks {
    known: HashMap<AssetId, Known>,
    /// The Library's revision they were last compared with.
    revision: Option<u64>,
    /// How those being worked on look now, before they're saved.
    tried: HashMap<AssetId, Look>,
    /// Those on the graphics card.
    worn: BTreeMap<AssetId, (MadeOf, SkinId)>,
    /// Those being made.
    coming: BTreeMap<AssetId, MadeOf>,
    here: Sender<(AssetId, Made)>,
    ready: Receiver<(AssetId, Made)>,
    /// Each as a ball, for the Library, and those it asked for this frame.
    balls: HashMap<AssetId, Ball>,
    asked: BTreeSet<AssetId>,
    /// The materials as they're felt, and the Library's revision they're from.
    felt: Option<(u64, game::materials::Materials)>,
    /// Pictures of balls no longer needed.
    let_go: Vec<egui::TextureId>,
}

/// A material drawn as a ball.
struct Ball {
    /// The skin it was drawn in.
    skin: SkinId,
    target: Target,
    texture: egui::TextureId,
}

impl Default for MaterialLooks {
    fn default() -> Self {
        let (here, ready) = channel();
        Self {
            known: HashMap::new(),
            revision: None,
            tried: HashMap::new(),
            worn: BTreeMap::new(),
            coming: BTreeMap::new(),
            here,
            ready,
            balls: HashMap::new(),
            asked: BTreeSet::new(),
            felt: None,
            let_go: Vec::new(),
        }
    }
}

/// Whether `picture` says which way each place leans, not how high it is: it's
/// mostly blue.
fn is_leaning(picture: &RgbaImage) -> bool {
    let step = (picture.pixels().len() / 512).max(1);
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for dot in picture.pixels().step_by(step) {
        for (sum, v) in sum.iter_mut().zip(dot.0) {
            *sum += u64::from(v);
        }
        count += 1;
    }
    let [r, g, b] = sum.map(|v| v / count.max(1));
    b > 180 && b > r + 40 && b > g + 40
}

/// Which way each place of a picture of heights leans, its sides joined to each
/// other as it's laid over and over.
fn leaning(heights: &RgbaImage) -> RgbaImage {
    let (w, h) = heights.dimensions();
    let at = |x: u32, y: u32| {
        let [r, g, b, _] = heights.get_pixel(x % w, y % h).0;
        (f32::from(r) + f32::from(g) + f32::from(b)) / 765.0
    };
    let steep = 0.5 * DEEP * w as f32;
    RgbaImage::from_fn(w, h, |x, y| {
        let right = (at(x + w - 1, y) - at(x + 1, y)) * steep;
        let up = (at(x, y + 1) - at(x, y + h - 1)) * steep;
        let long = (right * right + up * up + 1.0).sqrt();
        let byte = |v: f32| ((v / long * 0.5 + 0.5) * 255.0).round() as u8;
        image::Rgba([byte(right), byte(up), byte(1.0), 255])
    })
}

/// The pictures of how dark, rough and like metal a place is, as one: none if
/// there's none of them.
fn as_one(three: [Option<RgbaImage>; 3]) -> Option<RgbaImage> {
    let sizes = three.iter().flatten().map(RgbaImage::dimensions);
    let (w, h) = sizes.reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))?;
    let grey = |picture: &Option<RgbaImage>, x: u32, y: u32| {
        let Some(picture) = picture else {
            return 255;
        };
        let (wide, high) = picture.dimensions();
        let [r, g, b, _] = picture.get_pixel(x * wide / w, y * high / h).0;
        ((u16::from(r) + u16::from(g) + u16::from(b)) / 3) as u8
    };
    Some(RgbaImage::from_fn(w, h, |x, y| {
        let [r, g, b] = [0, 1, 2].map(|n| grey(&three[n], x, y));
        image::Rgba([r, g, b, 255])
    }))
}

/// Reads and makes ready the pictures of what's asked for in `from`.
fn make(from: MadeOf, places: &HashMap<String, PathBuf>) -> Made {
    let mut sheets = OpenSheets::default();
    let mut read = |key: &str| {
        let place = places.get(key)?;
        read_picture_with(place, &mut sheets).ok()
    };
    let look = &from.look;
    let feel = [&look.dark_picture, &look.rough_picture, &look.metal_picture];
    let feel = as_one(feel.map(|key| read(key)));
    let bumps = read(&look.bump_picture).map(|picture| {
        if is_leaning(&picture) {
            picture
        } else {
            leaning(&picture)
        }
    });
    Made {
        colour: read(&look.picture),
        glow: read(&look.glow_picture),
        feel,
        bumps,
        from,
    }
}

/// `picture` as the card takes it. What's drawn dot by dot stays sharp.
fn picture(of: &Option<RgbaImage>) -> Option<Picture<'_>> {
    of.as_ref().map(|picture| Picture {
        size: picture.dimensions().into(),
        pixels: picture.as_raw(),
        is_sharp: picture.width().max(picture.height()) <= 64,
        repeats: [true; 2],
        smaller: &[],
    })
}

/// Puts a material on the card.
fn put(gpu: &egui_wgpu::RenderState, solids: &mut Solids, made: &Made) -> SkinId {
    let look = &made.from.look;
    let [r, g, b] = look.colour;
    let skin = Skin {
        colour: [
            r,
            g,
            b,
            if look.through == Through::Clear {
                look.solid
            } else {
                1.0
            },
        ],
        picture: picture(&made.colour),
        glow: look.glow_colour.map(|c| bright(c, look.glow)),
        glow_picture: picture(&made.glow),
        rough: look.rough,
        metal: look.metal,
        feel_picture: picture(&made.feel),
        has_dark: true,
        bump_picture: picture(&made.bumps),
        bumps: look.bumps,
        laid: (look.size > 0.0).then_some(look.size),
        cut: (look.through == Through::Holes).then_some(0.5),
        is_clear: look.through == Through::Clear,
        both_sides: look.both_sides,
        water: None,
    };
    solids.add_skin(&gpu.device, &gpu.queue, &skin)
}

/// A colour as it's written, `times` as bright a light.
fn bright(c: f32, times: f32) -> f32 {
    let light = if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    } * times;
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

impl MaterialLooks {
    /// Reads those that changed since, if the Library did.
    fn catch_up(&mut self, library: &Library) {
        if self.revision == Some(library.revision()) {
            return;
        }
        self.revision = Some(library.revision());
        let entries = library.entries().iter();
        let entries: Vec<_> = entries.filter(|e| e.kind == Kind::Material).collect();
        let there: BTreeSet<AssetId> = entries.iter().filter_map(|e| e.id).collect();
        self.known.retain(|id, _| there.contains(id));
        for entry in entries {
            let Some(id) = entry.id else {
                continue;
            };
            let stamp = (entry.size, entry.modified);
            if self.known.get(&id).is_some_and(|k| k.stamp == stamp) {
                continue;
            }
            let full = library.full_path(entry);
            let file = crate::files::read_text(&full, material_files::MAX_BYTES)
                .and_then(|text| material_files::read(&text));
            self.known.insert(id, Known { stamp, file });
        }
    }

    /// How the material `key` looks now.
    fn look(&self, key: &str) -> Option<&Look> {
        let id = AssetId::parse(key)?;
        let kept = || self.known.get(&id)?.file.as_ref().ok().map(|f| &f.look);
        self.tried.get(&id).or_else(kept)
    }

    /// Has the material `id` seen as `look` before it's saved: none for as its
    /// file has it.
    pub(super) fn try_on(&mut self, id: AssetId, look: Option<Look>) {
        match look {
            Some(look) => self.tried.insert(id, look),
            None => self.tried.remove(&id),
        };
    }

    /// The colour inside what's worn the material `key`, where it broke.
    pub(super) fn inside(&self, key: &str) -> Option<[f32; 3]> {
        // One that's like another has that one's colours, multiplied with this.
        let like = self.inside_like(key).map(|_| [1.0; 3]);
        like.or(self.look(key)?.inside)
    }

    /// The material that what's worn the material `key` is like inside.
    pub(super) fn inside_like(&self, key: &str) -> Option<&str> {
        let like = self.look(key)?.inside_like.as_str();
        self.look(like).is_some().then_some(like)
    }

    /// How many metres across the picture of the material `key` is on a face: 1 where its
    /// file says nothing.
    pub(super) fn metres(&self, key: &str) -> f32 {
        self.look(key)
            .map_or(1.0, |look| if look.size > 0.0 { look.size } else { 1.0 })
    }

    /// The skin of the material `key`, if it's on the card.
    pub(super) fn skin(&self, key: &str) -> Option<SkinId> {
        let id = AssetId::parse(key).filter(|_| !key.is_empty())?;
        self.worn.get(&id).map(|(_, skin)| *skin)
    }

    /// Has the materials `wanted` on the card as they look now, those that need
    /// pictures as soon as they're read, or `at_once`; lets go of the others.
    /// Whether any changed.
    pub(super) fn keep(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        library: &Library,
        wanted: &BTreeSet<AssetId>,
        at_once: bool,
    ) -> bool {
        self.catch_up(library);
        let mut any = false;
        let gone: Vec<AssetId> = self
            .worn
            .keys()
            .filter(|id| !wanted.contains(id) || self.look(id.as_str()).is_none())
            .copied()
            .collect();
        for id in gone {
            if let Some((_, skin)) = self.worn.remove(&id) {
                solids.forget_skin(skin);
                any = true;
            }
        }
        for id in wanted {
            let Some(look) = self.look(id.as_str()) else {
                continue;
            };
            let stamp = |key: &str| {
                let entry = library.get(&AssetId::parse(key)?)?;
                Some((entry.size, entry.modified))
            };
            let pictures = look.pictures();
            let from = MadeOf {
                pictures: pictures.map(|key| (key.to_string(), stamp(key))).collect(),
                look: look.clone(),
            };
            let has = self.worn.get(id).is_some_and(|(was, _)| *was == from);
            if has || self.coming.get(id) == Some(&from) {
                continue;
            }
            let places: HashMap<String, PathBuf> = look
                .pictures()
                .filter_map(|key| {
                    let entry = library.get(&AssetId::parse(key)?)?;
                    Some((key.to_string(), library.full_path(entry)))
                })
                .collect();
            if places.is_empty() || at_once {
                self.wear(gpu, solids, *id, make(from, &places));
                any = true;
                continue;
            }
            self.coming.insert(*id, from.clone());
            let (here, id) = (self.here.clone(), *id);
            std::thread::spawn(move || {
                let made = std::panic::catch_unwind(|| make(from.clone(), &places));
                let made = made.unwrap_or_else(|_| make(from, &HashMap::new()));
                let _ = here.send((id, made));
            });
        }
        while let Ok((id, made)) = self.ready.try_recv() {
            // One asked for again since is still being made.
            if self.coming.get(&id) == Some(&made.from) {
                self.coming.remove(&id);
                self.wear(gpu, solids, id, made);
                any = true;
            }
        }
        any
    }

    fn wear(&mut self, gpu: &egui_wgpu::RenderState, solids: &mut Solids, id: AssetId, made: Made) {
        let skin = put(gpu, solids, &made);
        if let Some((_, old)) = self.worn.insert(id, (made.from, skin)) {
            solids.forget_skin(old);
        }
    }

    /// Whether any's being made, to be looked at again soon.
    pub(super) fn wait(&self, ctx: &egui::Context) {
        if !self.coming.is_empty() {
            ctx.request_repaint_after(AGAIN);
        }
    }

    /// Nothing's on the card any more, as it's another.
    pub(super) fn forget_card(&mut self) {
        self.worn.clear();
        self.coming.clear();
        self.felt = None;
        self.let_go
            .extend(self.balls.drain().map(|(_, ball)| ball.texture));
    }

    /// Frees the pictures no longer needed.
    fn free(&mut self, renderer: &mut egui_wgpu::Renderer) {
        for texture in self.let_go.drain(..) {
            renderer.free_texture(&texture);
        }
    }

    /// Draws the material `id` as a ball, if it's changed since it last was.
    fn draw_ball(&mut self, gpu: &egui_wgpu::RenderState, drawn: &mut Drawn3, id: AssetId) {
        let Some(skin) = self.worn.get(&id).map(|(_, skin)| *skin) else {
            return;
        };
        if self.balls.get(&id).is_some_and(|ball| ball.skin == skin) {
            return;
        }
        let (target, texture) = match self.balls.remove(&id) {
            Some(ball) => (ball.target, ball.texture),
            None => {
                let target = Target::new(&gpu.device, [BALL; 2]);
                let mut renderer = gpu.renderer.write();
                let smooth = wgpu::FilterMode::Linear;
                let view = target.view();
                let texture = renderer.register_native_texture(&gpu.device, view, smooth);
                (target, texture)
            }
        };
        super::stage3d::draw_ball(gpu, drawn, &target, skin);
        let ball = Ball {
            skin,
            target,
            texture,
        };
        self.balls.insert(id, ball);
    }
}

/// The materials worn in `world`.
pub(super) fn worn_in(world: &World) -> BTreeSet<AssetId> {
    let shapes = world.having(game::kinds::Kind::Dressed3).into_iter();
    let shapes = shapes.filter_map(|id| Some(world.in3d(id)?.shape.as_ref()?.material.as_str()));
    let blocks = world.having(game::kinds::Kind::Block3).into_iter();
    let blocks = blocks.filter_map(|id| world.in3d(id)?.shape.as_ref()?.block.as_deref());
    let blocks = blocks.flat_map(|block| block.worn.iter().map(String::as_str));
    let models = world.having(game::kinds::Kind::Model3).into_iter();
    let models = models.filter_map(|id| {
        let own = world.in3d(id)?.model.as_ref()?.materials.values();
        let every = world.known3(id).into_iter();
        Some(own.chain(every.flat_map(|known| known.is.materials.values())))
    });
    let lines = world.having(game::kinds::Kind::Line3).into_iter();
    let lines = lines.filter_map(|id| world.in3d(id)?.line.as_deref());
    let lines = lines.flat_map(|line| line.along.iter().map(|own| own.material.as_str()));
    let mine = world.having(game::kinds::Kind::Line3).into_iter();
    let mine = mine.filter_map(|id| world.in3d(id)?.line.as_deref());
    let mine = mine.flat_map(|line| &line.along);
    let mine = mine.filter_map(|own| world.shells().get(&own.file));
    let mine = mine.flat_map(|known| known.is.materials.values().map(String::as_str));
    shapes
        .chain(blocks)
        .chain(lines)
        .chain(mine)
        .chain(models.flatten().map(String::as_str))
        .filter(|key| !key.is_empty())
        .filter_map(AssetId::parse)
        .collect()
}

impl Editor {
    /// Has every material that's seen on the graphics card as it is now: those
    /// the level's things wear, the one on its page, and those the Library
    /// shows as balls.
    pub(super) fn keep_materials(&mut self, ctx: &egui::Context, gpu: &egui_wgpu::RenderState) {
        if !self.in_3d() {
            return;
        }
        self.keep_made_of();
        let Some(library) = &self.library else {
            return;
        };
        let mut wanted = worn_in(&self.world);
        // What they're like inside too, or it'd be waited for as they break.
        let looks = &self.material_looks;
        let inside = wanted
            .iter()
            .filter_map(|id| looks.inside_like(id.as_str()));
        let inside: Vec<AssetId> = inside.filter_map(AssetId::parse).collect();
        wanted.extend(inside);
        if self.front() == Front::Material {
            wanted.extend(self.material_page.seen());
        }
        if self.front() == Front::Model {
            wanted.extend(self.model_page.worn());
        }
        self.material_looks.free(&mut gpu.renderer.write());
        let balls = std::mem::take(&mut self.material_looks.asked);
        wanted.extend(balls.iter().copied());
        let at_once = self.running();
        let drawn = self.drawn3.get_or_insert_with(|| Drawn3::new(gpu));
        drawn.changed = false;
        let looks = &mut self.material_looks;
        if looks.keep(gpu, drawn.solids(), library, &wanted, at_once) {
            drawn.material_changed();
        }
        for id in balls {
            looks.draw_ball(gpu, drawn, id);
        }
        looks.wait(ctx);
    }

    /// The material `entry` as a ball, in the Library: none until it's drawn.
    pub(super) fn material_ball(&mut self, entry: &Entry) -> Option<egui::TextureId> {
        self.material_ball_of(entry.id.filter(|_| self.in_3d())?)
    }

    /// The material `id` as a ball: none until it's drawn.
    pub(super) fn material_ball_of(&mut self, id: AssetId) -> Option<egui::TextureId> {
        self.material_looks.asked.insert(id);
        self.material_looks.balls.get(&id).map(|ball| ball.texture)
    }

    /// What the game's things are made of now, for the level to feel it as it's
    /// worked on.
    fn keep_made_of(&mut self) {
        let Some(revision) = self.library.as_ref().map(|l| l.revision()) else {
            return;
        };
        if self.material_looks.felt.as_ref().map(|(r, _)| *r) != Some(revision) {
            self.material_looks.felt = Some((revision, self.materials_now()));
        }
        if let Some((_, materials)) = self
            .material_looks
            .felt
            .as_ref()
            .filter(|_| !self.running())
        {
            self.world.set_materials(materials.clone());
        }
    }

    /// The project's material files, as their ID and the name people see.
    pub(super) fn material_file_choices(&self) -> Vec<(String, String)> {
        let entries = self.library.iter().flat_map(|library| library.entries());
        entries
            .filter(|e| e.kind == Kind::Material)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(size: [u32; 2], of: impl Fn(u32, u32) -> u8) -> RgbaImage {
        RgbaImage::from_fn(size[0], size[1], |x, y| {
            let v = of(x, y);
            image::Rgba([v, v, v, 255])
        })
    }

    #[test]
    fn a_material_is_like_another_inside_while_thats_there() {
        let ids = ["0011223344556677", "8899aabbccddeeff"];
        let [wall, brick] = ids.map(|id| AssetId::parse(id).unwrap());
        let mut looks = MaterialLooks::default();
        let red = Look {
            inside: Some([1.0, 0.0, 0.0]),
            inside_like: ids[1].into(),
            ..Look::default()
        };
        looks.try_on(wall, Some(red));
        assert_eq!(looks.inside_like(ids[0]), None);
        assert_eq!(looks.inside(ids[0]), Some([1.0, 0.0, 0.0]));
        looks.try_on(brick, Some(Look::default()));
        assert_eq!(looks.inside_like(ids[0]), Some(ids[1]));
        assert_eq!(looks.inside(ids[0]), Some([1.0; 3]));
    }

    #[test]
    fn heights_become_the_ways_they_lean() {
        // A ridge down the middle.
        let ridge = grey([8, 8], |x, _| {
            if x < 4 {
                x as u8 * 60
            } else {
                (7 - x as u8) * 60
            }
        });
        assert!(!is_leaning(&ridge));
        let made = leaning(&ridge);
        let at = |x: u32| made.get_pixel(x, 4).0;
        assert!(at(2)[0] < 128 && at(5)[0] > 128, "{:?} {:?}", at(2), at(5));
        assert!((127..=128).contains(&at(2)[1]), "level up and down");
        assert!(is_leaning(&made), "and are known as such");
        // Higher at its foot, it leans up.
        let foot = leaning(&grey([8, 8], |_, y| y as u8 * 30));
        assert!(foot.get_pixel(4, 4).0[1] > 128);
    }

    #[test]
    fn three_pictures_of_other_sizes_become_one() {
        let rough = grey([2, 2], |x, _| if x == 0 { 10 } else { 200 });
        let metal = grey([4, 4], |_, _| 90);
        let one = as_one([None, Some(rough), Some(metal)]).unwrap();
        assert_eq!(one.dimensions(), (4, 4));
        assert_eq!(one.get_pixel(0, 0).0, [255, 10, 90, 255]);
        assert_eq!(one.get_pixel(3, 0).0, [255, 200, 90, 255]);
        assert!(as_one([None, None, None]).is_none());
    }

    #[test]
    fn a_glow_twice_as_bright_is_twice_the_light() {
        assert!((bright(0.5, 1.0) - 0.5).abs() < 1.0e-4);
        assert!(bright(1.0, 4.0) > 1.5 && bright(0.3, 0.0) == 0.0);
    }
}
