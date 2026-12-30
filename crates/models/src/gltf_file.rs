//! Reading glTF 2.0: `.glb`, or `.gltf` with the files it names. Its shapes are
//! put where its scene has them and joined by material.

use crate::animation::{Animation, Between, Moves, Track};
use crate::beside::{Files, is_beside, plain};
use crate::model::{
    Corner, Limits, Material, Model, Part, Picture, Trouble, V3, cross, less, unit, written,
};
use crate::pictures;
use crate::skeleton::{self, Bone, Hook, Hung, Rows, Skeleton, Stand};
use base64::Engine as _;
use gltf::accessor::{DataType, Dimensions};
use gltf::mesh::Mode;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The most pieces a file's scene may have.
const MOST_PIECES: usize = 200_000;

/// Four columns, as the file has them.
type Table = [[f32; 4]; 4];

const STRAIGHT: Table = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a` after `b`.
fn then(a: &Table, b: &Table) -> Table {
    b.map(|column| [0, 1, 2, 3].map(|r| (0..4).map(|n| a[n][r] * column[n]).sum()))
}

/// Where `table` puts `v`: as a place, or as a way.
fn put(table: &Table, v: V3, as_place: f32) -> V3 {
    [0, 1, 2].map(|r| {
        table[0][r] * v[0] + table[1][r] * v[1] + table[2][r] * v[2] + table[3][r] * as_place
    })
}

/// How `table` turns the ways skins face: what's stretched one way leans the
/// other.
fn facing(table: &Table) -> [V3; 3] {
    let [a, b, c] = [0, 1, 2].map(|n| [table[n][0], table[n][1], table[n][2]]);
    let ways = [cross(b, c), cross(c, a), cross(a, b)];
    // A mirrored one's faces out still.
    if crate::model::dot(a, ways[0]) < 0.0 {
        ways.map(|w| w.map(|n| -n))
    } else {
        ways
    }
}

fn damaged(what: &str) -> Trouble {
    Trouble::new(format!("It's damaged: {what}."))
}

fn parse(bytes: &[u8]) -> Result<gltf::Gltf, Trouble> {
    gltf::Gltf::from_slice(bytes).map_err(|error| match error {
        gltf::Error::Validation(errors) => {
            // A part of glTF that isn't read, such as squeezed shapes.
            let unread: Vec<&str> = errors
                .iter()
                .filter(|(_, e)| *e == gltf::json::validation::Error::Unsupported)
                .map(|(path, _)| path.0.split('"').nth(1).unwrap_or(path.0.as_str()))
                .collect();
            if unread.is_empty() {
                damaged("it speaks of parts it doesn't have")
            } else {
                Trouble::new(format!(
                    "It's saved with {}, which isn't read here: save it again without compression.",
                    unread.join(", ")
                ))
            }
        }
        gltf::Error::Deserialize(_) => Trouble::new("It isn't a glTF file, or it's damaged."),
        _ => damaged("its numbers can't be read"),
    })
}

/// The names of the files `bytes` needs beside it.
pub(crate) fn needs(bytes: &[u8]) -> Vec<String> {
    let Ok(file) = parse(bytes) else {
        return Vec::new();
    };
    let buffers = file.buffers().filter_map(|b| match b.source() {
        gltf::buffer::Source::Uri(uri) => Some(uri.to_string()),
        gltf::buffer::Source::Bin => None,
    });
    let pictures = file.images().filter_map(|i| match i.source() {
        gltf::image::Source::Uri { uri, .. } => Some(uri.to_string()),
        gltf::image::Source::View { .. } => None,
    });
    buffers
        .chain(pictures)
        .filter(|uri| !uri.starts_with("data:"))
        .map(|uri| plain(&uri))
        .collect()
}

/// What `uri` holds: written in it, or in a file beside the model.
fn fetch(uri: &str, files: &dyn Files, most: u64) -> Result<Vec<u8>, String> {
    if let Some(rest) = uri.strip_prefix("data:") {
        let (kind, data) = rest.split_once(',').ok_or("it's damaged")?;
        return if kind.ends_with(";base64") {
            base64::engine::general_purpose::STANDARD
                .decode(data.trim())
                .map_err(|_| "it's damaged".to_string())
        } else {
            Ok(percent_encoding::percent_decode_str(data).collect())
        };
    }
    let name = plain(uri);
    if !is_beside(&name) {
        return Err(format!("{name} isn't a file beside it"));
    }
    files
        .read(&name, most)
        .ok_or_else(|| format!("the file {name} isn't beside it"))
}

/// The file's lists of numbers, each whole.
fn read_buffers(
    file: &gltf::Gltf,
    files: &dyn Files,
    limits: &Limits,
) -> Result<Vec<Vec<u8>>, Trouble> {
    let mut all = 0u64;
    let mut buffers = Vec::new();
    for buffer in file.buffers() {
        let wanted = buffer.length();
        all = all.saturating_add(wanted as u64);
        if all > limits.file_bytes {
            return Err(Trouble::too_big(all, limits));
        }
        let mut bytes = match buffer.source() {
            // Only the first may be in the file itself.
            gltf::buffer::Source::Bin if buffer.index() == 0 => file
                .blob
                .as_ref()
                .map(|b| b[..wanted.min(b.len())].to_vec())
                .unwrap_or_default(),
            gltf::buffer::Source::Bin => Vec::new(),
            gltf::buffer::Source::Uri(uri) => fetch(uri, files, wanted as u64)
                .map_err(|why| Trouble::new(format!("It can't be read: {why}.")))?,
        };
        if bytes.len() < wanted {
            return Err(damaged("some of its numbers are missing"));
        }
        bytes.truncate(wanted);
        buffers.push(bytes);
    }
    Ok(buffers)
}

/// That every list of numbers lies inside what holds it, and isn't longer than
/// a model may be.
fn check_lists(file: &gltf::Gltf, buffers: &[Vec<u8>], limits: &Limits) -> Result<(), Trouble> {
    let fits = |view: gltf::buffer::View<'_>, from: usize, count: usize, size: usize| {
        let holds = buffers.get(view.buffer().index()).map_or(0, Vec::len);
        let end = view.offset().checked_add(view.length())?;
        if end > holds {
            return None;
        }
        let apart = view.stride().unwrap_or(size);
        if count == 0 {
            return Some(());
        }
        let last = apart.checked_mul(count - 1)?.checked_add(from)?;
        (apart >= size && last.checked_add(size)? <= view.length()).then_some(())
    };
    let most = limits.corners.max(limits.triangles.saturating_mul(3));
    for list in file.accessors() {
        if list.count() > most {
            return Err(Trouble::too_many(limits));
        }
        let whole = list.view().map_or(Some(()), |v| {
            fits(v, list.offset(), list.count(), list.size())
        });
        let some = list.sparse().map_or(Some(()), |s| {
            let (which, new) = (s.indices(), s.values());
            let size = which.index_type().size();
            fits(which.view(), which.offset(), s.count(), size)?;
            fits(new.view(), new.offset(), s.count(), list.size())
        });
        if whole.and(some).is_none() {
            return Err(damaged("a list of numbers runs past its end"));
        }
    }
    Ok(())
}

/// Reads its pictures as they're asked for, each once.
struct Pictures<'a> {
    buffers: &'a [Vec<u8>],
    files: &'a dyn Files,
    limits: &'a Limits,
    /// Room left for files, and for pixels.
    file_left: u64,
    left: u64,
    made: Vec<Picture>,
    known: HashMap<(usize, Option<usize>), Option<usize>>,
    missing: Vec<String>,
}

impl Pictures<'_> {
    fn get(&mut self, of: &gltf::Texture<'_>) -> Option<usize> {
        let picture = of.source();
        let how = of.sampler();
        let key = (picture.index(), how.index());
        if let Some(known) = self.known.get(&key) {
            return *known;
        }
        let bytes = match picture.source() {
            gltf::image::Source::View { view, .. } => {
                let end = view.offset().saturating_add(view.length());
                self.buffers
                    .get(view.buffer().index())
                    .and_then(|b| b.get(view.offset()..end))
                    .map(<[u8]>::to_vec)
                    .ok_or_else(|| "it's damaged".to_string())
            }
            gltf::image::Source::Uri { uri, .. } => fetch(uri, self.files, self.file_left),
        };
        let read = bytes.and_then(|bytes| {
            self.file_left = self.file_left.saturating_sub(bytes.len() as u64);
            pictures::read(&bytes, self.limits, &mut self.left)
        });
        let made = match read {
            Ok(mut made) => {
                use gltf::texture::{MagFilter, WrappingMode};
                made.is_sharp = how.mag_filter() == Some(MagFilter::Nearest);
                made.repeats = [how.wrap_s(), how.wrap_t()].map(|w| w != WrappingMode::ClampToEdge);
                self.made.push(made);
                Some(self.made.len() - 1)
            }
            Err(why) => {
                let name = picture
                    .name()
                    .map_or_else(|| format!("number {}", picture.index() + 1), str::to_string);
                self.missing.push(format!("The picture {name}: {why}."));
                None
            }
        };
        self.known.insert(key, made);
        made
    }
}

/// How the places on a picture are moved, for one material.
#[derive(Clone, Copy, PartialEq)]
struct Moved {
    set: u32,
    offset: [f32; 2],
    turn: f32,
    scale: [f32; 2],
}

impl Default for Moved {
    fn default() -> Self {
        Self {
            set: 0,
            offset: [0.0; 2],
            turn: 0.0,
            scale: [1.0; 2],
        }
    }
}

impl Moved {
    fn of(info: Option<&gltf::texture::Info<'_>>) -> Self {
        let Some(info) = info else {
            return Self::default();
        };
        let mut moved = Self {
            set: info.tex_coord(),
            ..Self::default()
        };
        if let Some(by) = info.texture_transform() {
            moved.offset = by.offset();
            moved.turn = by.rotation();
            moved.scale = by.scale();
            moved.set = by.tex_coord().unwrap_or(moved.set);
        }
        moved
    }

    fn put(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.turn.sin_cos();
        let [u, v] = [u * self.scale[0], v * self.scale[1]];
        let moved = [
            c * u + s * v + self.offset[0],
            c * v - s * u + self.offset[1],
        ];
        moved.map(|n| if n.is_finite() { n } else { 0.0 })
    }
}

/// `v` between `low` and `high`, or `or` if it isn't a number.
fn within(v: f32, low: f32, high: f32, or: f32) -> f32 {
    if v.is_finite() {
        v.clamp(low, high)
    } else {
        or
    }
}

fn read_material(of: &gltf::Material<'_>, pictures: &mut Pictures<'_>) -> (Material, Moved) {
    let pbr = of.pbr_metallic_roughness();
    let on = pbr.base_color_texture();
    let glows = of.emissive_texture();
    let feels = pbr.metallic_roughness_texture();
    let bumps = of.normal_texture();
    // Where little light gets is most often kept in the same picture.
    let has_dark = of.occlusion_texture().is_some_and(|dark| {
        let same = |f: &gltf::texture::Info<'_>| f.texture().index() == dark.texture().index();
        feels.as_ref().is_some_and(same)
    });
    let strong = within(of.emissive_strength().unwrap_or(1.0), 0.0, 100.0, 1.0);
    let [r, g, b, a] = pbr.base_color_factor();
    let made = Material {
        name: of.name().unwrap_or("Material").to_string(),
        colour: [written(r), written(g), written(b), within(a, 0.0, 1.0, 1.0)],
        picture: on.as_ref().and_then(|info| pictures.get(&info.texture())),
        glow: of
            .emissive_factor()
            .map(|v| written(within(v, 0.0, 1.0, 0.0) * strong)),
        glow_picture: glows
            .as_ref()
            .and_then(|info| pictures.get(&info.texture())),
        rough: within(pbr.roughness_factor(), 0.0, 1.0, 1.0),
        metal: within(pbr.metallic_factor(), 0.0, 1.0, 0.0),
        feel_picture: feels
            .as_ref()
            .and_then(|info| pictures.get(&info.texture())),
        has_dark,
        bump_picture: bumps
            .as_ref()
            .and_then(|info| pictures.get(&info.texture())),
        bumps: bumps.map_or(1.0, |info| within(info.scale(), 0.0, 10.0, 1.0)),
        cut: (of.alpha_mode() == gltf::material::AlphaMode::Mask)
            .then(|| within(of.alpha_cutoff().unwrap_or(0.5), 0.0, 1.0, 0.5)),
        is_clear: of.alpha_mode() == gltf::material::AlphaMode::Blend,
        both_sides: of.double_sided(),
    };
    // All of one material's pictures lie alike, as nearly every program has them.
    (
        made,
        Moved::of(on.as_ref().or(feels.as_ref()).or(glows.as_ref())),
    )
}

/// The bones a piece hangs on, as they stand.
struct OnBones {
    /// Its skeleton's first hook of them.
    first: usize,
    /// For each corner, up to four bones and how much of each.
    by: Vec<([u16; 4], [f32; 4])>,
    /// Where each bone puts what hangs on it.
    bones: Rc<Vec<Table>>,
}

/// Where the bones of each skin put what hangs on them, once they're asked for.
type SkinTables = HashMap<usize, Rc<Vec<Table>>>;

impl OnBones {
    /// Where corner `n` is put, all its bones together.
    fn table(&self, n: usize) -> Option<Table> {
        let (which, shares) = self.by.get(n)?;
        let sum: f32 = shares.iter().sum();
        if sum.is_nan() || sum <= 1.0e-6 {
            return None;
        }
        let mut all = [[0.0; 4]; 4];
        for (bone, share) in which.iter().zip(shares) {
            let table = self.bones.get(usize::from(*bone))?;
            for (all, of) in all.iter_mut().flatten().zip(table.iter().flatten()) {
                *all += of * share / sum;
            }
        }
        Some(all)
    }
}

/// One piece of its scene: where it's put.
struct Piece<'a> {
    node: gltf::Node<'a>,
    /// Which one it's in, of those found.
    on: Option<usize>,
    stands: Table,
}

/// Every piece of its scene, what's in another after it.
fn pieces(file: &gltf::Gltf) -> Result<Vec<Piece<'_>>, Trouble> {
    let looped = || damaged("its pieces are in each other without end");
    let scene = file.default_scene().or_else(|| file.scenes().next());
    let mut found: Vec<Piece<'_>> = Vec::new();
    let mut waiting: Vec<(gltf::Node<'_>, Option<usize>, Table)> = match scene {
        Some(scene) => scene
            .nodes()
            .take(MOST_PIECES + 1)
            .map(|n| (n, None, STRAIGHT))
            .collect(),
        None => file
            .nodes()
            .take(MOST_PIECES + 1)
            .map(|n| (n, None, STRAIGHT))
            .collect(),
    };
    waiting.reverse();
    while let Some((node, on, whole)) = waiting.pop() {
        // One piece may name millions in a small file.
        let inside = node.children().len();
        if found.len() + waiting.len() + inside >= MOST_PIECES {
            return Err(looped());
        }
        let stands = then(&whole, &node.transform().matrix());
        let own = Some(found.len());
        let children: Vec<_> = node.children().map(|c| (c, own, stands)).collect();
        waiting.extend(children.into_iter().rev());
        found.push(Piece { node, on, stands });
    }
    Ok(found)
}

/// Reads the model in `bytes`.
pub(crate) fn read(bytes: &[u8], files: &dyn Files, limits: &Limits) -> Result<Model, Trouble> {
    let file = parse(bytes)?;
    let buffers = read_buffers(&file, files, limits)?;
    check_lists(&file, &buffers, limits)?;
    if file.materials().len() > limits.materials {
        return Err(Trouble::new(format!(
            "It has {} materials, and {} fit.",
            file.materials().len(),
            limits.materials
        )));
    }
    let held: u64 = buffers.iter().map(|b| b.len() as u64).sum();
    let mut pictures = Pictures {
        buffers: &buffers,
        files,
        limits,
        file_left: limits.file_bytes.saturating_sub(held),
        left: limits.picture_bytes,
        made: Vec::new(),
        known: HashMap::new(),
        missing: Vec::new(),
    };
    let (mut materials, mut moved): (Vec<Material>, Vec<Moved>) = file
        .materials()
        .map(|m| read_material(&m, &mut pictures))
        .unzip();
    // For what has none.
    let plain = materials.len();
    materials.push(Material::default());
    moved.push(Moved::default());
    let mut model = Model {
        parts: (0..materials.len())
            .map(|material| Part {
                material,
                ..Part::default()
            })
            .collect(),
        missing: std::mem::take(&mut pictures.missing),
        pictures: std::mem::take(&mut pictures.made),
        ..Model::default()
    };
    let pieces = pieces(&file)?;
    let stands: HashMap<usize, Table> = pieces.iter().map(|p| (p.node.index(), p.stands)).collect();
    let mut hangs = Hangs::of(&file, &pieces, &buffers);
    let mut tables = SkinTables::new();
    let mut all = (0usize, 0usize);
    for (n, piece) in pieces.iter().enumerate() {
        let Some(mesh) = piece.node.mesh() else {
            continue;
        };
        for shape in mesh.primitives() {
            // Counted before it's read, each time it's shown.
            let corners = shape
                .get(&gltf::Semantic::Positions)
                .map_or(0, |a| a.count());
            let listed = shape.indices().map_or(corners, |a| a.count());
            let each = match shape.mode() {
                Mode::Triangles => listed / 3,
                _ => listed,
            };
            all = (all.0.saturating_add(corners), all.1.saturating_add(each));
            if all.0 > limits.corners || all.1 > limits.triangles {
                return Err(Trouble::too_many(limits));
            }
            let material = shape.material().index().unwrap_or(plain);
            let skin = piece.node.skin();
            let mut hung = skin
                .as_ref()
                .and_then(|skin| hung_on(skin, &shape, &buffers, (&stands, &mut tables)));
            let hook = hangs.as_mut().and_then(|h| h.hook_of(n, piece));
            if let (Some(hung), Some(skin), Some(hangs)) = (&mut hung, &skin, &hangs) {
                hung.first = hangs.skins.get(skin.index()).copied().unwrap_or(0);
            }
            let left_out = &mut model.left_out;
            let part = &mut model.parts[material];
            let first = part.triangles.len();
            read_shape(
                &shape,
                &buffers,
                piece,
                (hung, hook),
                &moved[material],
                part,
                left_out,
            )?;
            let name = piece.node.name().or(mesh.name()).unwrap_or_default();
            model.piece(name, material, first);
        }
    }
    if let Some(hangs) = hangs.filter(|h| h.hooks.len() <= usize::from(u16::MAX)) {
        model.animations = animations(&file, &buffers, &hangs, &mut model.left_out);
        model.skeleton = Some(Skeleton {
            bones: hangs.bones,
            hooks: hangs.hooks,
            root: skeleton::STRAIGHT,
        });
    }
    model.materials = materials;
    model.finished()
}

/// `table` as the engine has it, its right being the file's left.
fn ours_rows(table: &Table) -> Rows {
    let sign = |n: usize| if n == 0 { -1.0 } else { 1.0 };
    [0, 1, 2].map(|r| [0, 1, 2, 3].map(|c| table[c][r] * sign(r) * sign(c)))
}

/// How `node` stands in the one it's in, as the engine has it.
fn stand_of(node: &gltf::Node<'_>) -> Stand {
    let ([x, y, z], [a, b, c, w], size) = node.transform().decomposed();
    Stand {
        at: [-x, y, z],
        turn: skeleton::tidy([a, -b, -c, w]),
        size,
    }
}

/// What a file's corners hang on, as it's gathered.
struct Hangs {
    bones: Vec<Bone>,
    /// Which bone each piece of the scene is, if it's one; and by the file's own
    /// numbers.
    bone_of: Vec<Option<usize>>,
    by_node: HashMap<usize, usize>,
    hooks: Vec<Hook>,
    /// Each skin's first hook.
    skins: Vec<usize>,
    /// The hook of each piece that hangs on no skin.
    own: HashMap<usize, u16>,
}

impl Hangs {
    /// The skeleton `file` has: none if nothing in it can move.
    fn of(file: &gltf::Gltf, pieces: &[Piece<'_>], buffers: &[Vec<u8>]) -> Option<Self> {
        let mut moves: HashSet<usize> = file
            .skins()
            .flat_map(|skin| skin.joints().map(|n| n.index()).collect::<Vec<_>>())
            .collect();
        for animation in file.animations() {
            moves.extend(animation.channels().map(|c| c.target().node().index()));
        }
        let mut is_bone: Vec<bool> = (pieces.iter())
            .map(|p| moves.contains(&p.node.index()))
            .collect();
        // What holds a bone is one, and what's between a bone and a shape on it.
        for n in (0..pieces.len()).rev() {
            if is_bone[n]
                && let Some(on) = pieces[n].on
            {
                is_bone[on] = true;
            }
        }
        // Whether each is on a bone, however far up.
        let mut on_bone = vec![false; pieces.len()];
        for n in 0..pieces.len() {
            on_bone[n] = pieces[n].on.is_some_and(|on| is_bone[on] || on_bone[on]);
        }
        for n in 0..pieces.len() {
            let node = &pieces[n].node;
            let is_loose = node.mesh().is_some() && node.skin().is_none();
            let mut left = (is_loose && on_bone[n]).then_some(n);
            while let Some(at) = left.filter(|at| !is_bone[*at]) {
                is_bone[at] = true;
                left = pieces[at].on;
            }
        }
        if !is_bone.contains(&true) {
            return None;
        }
        let mut made = Self {
            bones: Vec::new(),
            bone_of: vec![None; pieces.len()],
            by_node: HashMap::new(),
            hooks: Vec::new(),
            skins: Vec::new(),
            own: HashMap::new(),
        };
        for (n, piece) in pieces.iter().enumerate().filter(|(n, _)| is_bone[*n]) {
            let own = made.bones.len();
            made.bone_of[n] = Some(own);
            made.by_node.insert(piece.node.index(), own);
            let name = piece.node.name().filter(|name| !name.is_empty());
            made.bones.push(Bone {
                name: name.map_or_else(|| format!("Bone {}", own + 1), str::to_string),
                on: piece.on.and_then(|on| made.bone_of[on]),
                stands: stand_of(&piece.node),
            });
        }
        let get = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
        for skin in file.skins() {
            made.skins.push(made.hooks.len());
            let undone_ok = skin.inverse_bind_matrices().is_none_or(|a| {
                a.dimensions() == Dimensions::Mat4 && a.data_type() == DataType::F32
            });
            let undone: Vec<Table> = (skin.reader(get).read_inverse_bind_matrices())
                .filter(|_| undone_ok)
                .map(|all| all.take(skin.joints().len()).collect())
                .unwrap_or_default();
            for (n, joint) in skin.joints().enumerate() {
                made.hooks.push(Hook {
                    bone: made.by_node.get(&joint.index()).copied(),
                    own: ours_rows(undone.get(n).unwrap_or(&STRAIGHT)),
                });
            }
        }
        Some(made)
    }

    /// The hook of the piece `n`, `piece`, as one that hangs on no skin.
    fn hook_of(&mut self, n: usize, piece: &Piece<'_>) -> Option<u16> {
        if let Some(known) = self.own.get(&n) {
            return Some(*known);
        }
        let hook = u16::try_from(self.hooks.len()).ok()?;
        let bone = self.bone_of[n];
        self.hooks.push(Hook {
            bone,
            own: match bone {
                Some(_) => skeleton::STRAIGHT,
                None => ours_rows(&piece.stands),
            },
        });
        self.own.insert(n, hook);
        Some(hook)
    }
}

/// The most keys all a file's animations have together.
const MOST_KEYS: usize = 8_000_000;

/// The file's animations, of the bones `hangs` has.
fn animations(
    file: &gltf::Gltf,
    buffers: &[Vec<u8>],
    hangs: &Hangs,
    left_out: &mut Vec<String>,
) -> Vec<Animation> {
    use gltf::animation::Interpolation;
    use gltf::animation::util::ReadOutputs;
    let get = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let mut left = MOST_KEYS;
    let mut made: Vec<Animation> = Vec::new();
    for (n, animation) in file.animations().enumerate() {
        let mut one = Animation::default();
        for channel in animation.channels() {
            let reader = channel.reader(get);
            let Some(bone) = hangs.by_node.get(&channel.target().node().index()) else {
                continue;
            };
            let input = channel.sampler().input();
            if input.data_type() != DataType::F32 || input.dimensions() != Dimensions::Scalar {
                continue;
            }
            let Some(room) = left.checked_sub(input.count()) else {
                left_out.push("Some of its animations: they're too long.".to_string());
                return made;
            };
            left = room;
            let Some((times, keys)) = reader.read_inputs().zip(reader.read_outputs()) else {
                continue;
            };
            let moves = match keys {
                ReadOutputs::Translations(all) => {
                    Moves::At(all.map(|[x, y, z]| [-x, y, z]).collect())
                }
                ReadOutputs::Rotations(all) => {
                    Moves::Turn(all.into_f32().map(|[x, y, z, w]| [x, -y, -z, w]).collect())
                }
                ReadOutputs::Scales(all) => Moves::Size(all.collect()),
                ReadOutputs::MorphTargetWeights(_) => {
                    left_out.push("The shapes its faces are pulled into.".to_string());
                    continue;
                }
            };
            let track = Track {
                bone: *bone,
                times: times.collect(),
                between: match channel.sampler().interpolation() {
                    Interpolation::Step => Between::Step,
                    Interpolation::Linear => Between::Line,
                    Interpolation::CubicSpline => Between::Curve,
                },
                moves,
            };
            if track.is_whole() {
                one.long = one.long.max(track.times.last().copied().unwrap_or(0.0));
                one.tracks.push(track);
            }
        }
        if !one.tracks.is_empty() {
            let name = named(&animation, n);
            made.push(Animation { name, ..one });
        }
    }
    made
}

/// The name of `animation`, the file's number `n`: without the skeleton's, which
/// some programs put before it.
fn named(animation: &gltf::Animation<'_>, n: usize) -> String {
    let name = animation.name().unwrap_or_default();
    let name = name.rsplit('|').next().unwrap_or_default().trim();
    if name.is_empty() {
        format!("Animation {}", n + 1)
    } else {
        name.to_string()
    }
}

/// The names of the bones and of the animations of the model in `bytes`, which
/// may be only a file's words, without its numbers.
pub(crate) fn names(bytes: &[u8]) -> (Vec<String>, Vec<String>) {
    let pieces_of = |file: &gltf::Gltf| {
        let hangs = Hangs::of(file, &pieces(file).ok()?, &[])?;
        let moves = |a: &gltf::Animation<'_>| {
            let mut of = a.channels().map(|c| c.target().node().index());
            of.any(|n| hangs.by_node.contains_key(&n))
        };
        let animations = file.animations().enumerate().filter(|(_, a)| moves(a));
        let animations = animations.map(|(n, a)| named(&a, n)).collect();
        let bones = hangs.bones.iter().map(|bone| bone.name.clone());
        Some((bones.collect(), animations))
    };
    let found = parse(bytes).ok().and_then(|file| pieces_of(&file));
    found.unwrap_or_default()
}

/// The bones `shape` hangs on.
fn hung_on(
    skin: &gltf::Skin<'_>,
    shape: &gltf::Primitive<'_>,
    buffers: &[Vec<u8>],
    (stands, tables): (&HashMap<usize, Table>, &mut SkinTables),
) -> Option<OnBones> {
    let get = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let is_kind = |semantic: gltf::Semantic, kinds: &[DataType]| {
        shape
            .get(&semantic)
            .is_some_and(|a| a.dimensions() == Dimensions::Vec4 && kinds.contains(&a.data_type()))
    };
    if !is_kind(gltf::Semantic::Joints(0), &[DataType::U8, DataType::U16])
        || !is_kind(
            gltf::Semantic::Weights(0),
            &[DataType::F32, DataType::U8, DataType::U16],
        )
    {
        return None;
    }
    let undone_ok = skin
        .inverse_bind_matrices()
        .is_none_or(|a| a.dimensions() == Dimensions::Mat4 && a.data_type() == DataType::F32);
    if !undone_ok {
        return None;
    }
    let reader = shape.reader(get);
    let which = reader.read_joints(0)?.into_u16();
    let shares = reader.read_weights(0)?.into_f32();
    let by = which.zip(shares).collect();
    let made = || {
        let undone: Vec<Table> = skin
            .reader(get)
            .read_inverse_bind_matrices()
            .map(|all| all.take(skin.joints().len()).collect())
            .unwrap_or_default();
        let bones = skin.joints().enumerate().map(|(n, bone)| {
            let stands = stands.get(&bone.index()).unwrap_or(&STRAIGHT);
            then(stands, undone.get(n).unwrap_or(&STRAIGHT))
        });
        Rc::new(bones.collect())
    };
    let bones = tables.entry(skin.index()).or_insert_with(made);
    Some(OnBones {
        first: 0,
        by,
        bones: Rc::clone(bones),
    })
}

/// Adds one shape's triangles to `part`, put where `piece` stands.
fn read_shape(
    shape: &gltf::Primitive<'_>,
    buffers: &[Vec<u8>],
    piece: &Piece<'_>,
    (hung, hook): (Option<OnBones>, Option<u16>),
    moved: &Moved,
    part: &mut Part,
    left_out: &mut Vec<String>,
) -> Result<(), Trouble> {
    let mode = shape.mode();
    if !matches!(
        mode,
        Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
    ) {
        left_out.push("Its points and lines.".to_string());
        return Ok(());
    }
    use gltf::Semantic::{Colors, Normals, Positions, TexCoords};
    let kinds = [
        (Positions, Dimensions::Vec3, vec![DataType::F32]),
        (Normals, Dimensions::Vec3, vec![DataType::F32]),
        (
            TexCoords(moved.set),
            Dimensions::Vec2,
            vec![DataType::F32, DataType::U8, DataType::U16],
        ),
    ];
    for (semantic, size, types) in kinds {
        let is_right = shape
            .get(&semantic)
            .is_none_or(|a| a.dimensions() == size && types.contains(&a.data_type()));
        if !is_right {
            return Err(damaged("its corners are written the wrong way"));
        }
    }
    let order_ok = shape.indices().is_none_or(|a| {
        a.dimensions() == Dimensions::Scalar
            && matches!(a.data_type(), DataType::U8 | DataType::U16 | DataType::U32)
    });
    if !order_ok {
        return Err(damaged("its triangles are written the wrong way"));
    }
    let coloured = shape.get(&Colors(0)).is_some_and(|a| {
        matches!(a.dimensions(), Dimensions::Vec3 | Dimensions::Vec4)
            && matches!(a.data_type(), DataType::F32 | DataType::U8 | DataType::U16)
    });
    let reader = shape.reader(|buffer| buffers.get(buffer.index()).map(Vec::as_slice));
    let Some(places) = reader.read_positions() else {
        return Ok(());
    };
    let places: Vec<V3> = places.collect();
    let count = places.len();
    let order: Vec<u32> = match reader.read_indices() {
        Some(order) => order.into_u32().collect(),
        None => (0..count as u32).collect(),
    };
    if order.iter().any(|n| *n as usize >= count) {
        return Err(damaged("a triangle speaks of a corner that isn't there"));
    }
    let triangles = triangles_of(mode, &order);
    let outs: Option<Vec<V3>> = reader
        .read_normals()
        .map(Iterator::collect)
        .filter(|n: &Vec<V3>| n.len() == count);
    let outs = outs.unwrap_or_else(|| smooth(&places, &triangles));
    let on: Vec<[f32; 2]> = reader
        .read_tex_coords(moved.set)
        .map(|t| t.into_f32().collect())
        .unwrap_or_default();
    let colours: Vec<[f32; 4]> = if coloured {
        reader
            .read_colors(0)
            .map(|c| c.into_rgba_f32().collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let first = part.corners.len() as u32;
    let own_facing = facing(&piece.stands);
    for n in 0..count {
        // What hangs on bones stands where they put it, wherever its own piece
        // is.
        let by_bones = hung.as_ref().and_then(|h| h.table(n));
        let (stands, facing) = match &by_bones {
            Some(table) => (table, facing(table)),
            None => (&piece.stands, own_facing),
        };
        let at = put(stands, places[n], 1.0);
        let own = outs[n];
        let out = [0, 1, 2]
            .map(|r| facing[0][r] * own[0] + facing[1][r] * own[1] + facing[2][r] * own[2]);
        let colour = colours.get(n).map_or([255; 4], |c| {
            let [r, g, b] = [c[0], c[1], c[2]].map(written);
            [r, g, b, c[3]].map(|v| (within(v, 0.0, 1.0, 1.0) * 255.0).round() as u8)
        });
        if let Some(hook) = hook {
            let at = places[n];
            let kept = ours(at, own, [0.0; 2], [255; 4]);
            let on_bones = hung.as_ref().and_then(|h| Some((h, h.by.get(n)?)));
            let (hooks, shares) = match on_bones {
                Some((h, (which, shares))) => {
                    let last = h.bones.len().saturating_sub(1);
                    let of = |n: u16| (h.first + usize::from(n).min(last)) as u16;
                    (which.map(of), skeleton::shares_of(*shares))
                }
                None => ([hook, 0, 0, 0], [255, 0, 0, 0]),
            };
            part.hung.push(Hung {
                at: kept.at,
                out: kept.out,
                hooks,
                shares,
            });
        }
        part.corners.push(ours(
            at,
            out,
            moved.put(*on.get(n).unwrap_or(&[0.0; 2])),
            colour,
        ));
    }
    // A mirrored piece's triangles go the other way round.
    let [a, b, c] = [0, 1, 2].map(|n| {
        let [x, y, z, _] = piece.stands[n];
        [x, y, z]
    });
    let is_mirrored = hung.is_none() && crate::model::dot(a, cross(b, c)) < 0.0;
    part.triangles
        .extend(triangles.into_iter().map(|[a, b, c]| {
            // Turned over once more, as right and left change places.
            if is_mirrored {
                [first + a, first + b, first + c]
            } else {
                [first + a, first + c, first + b]
            }
        }));
    Ok(())
}

/// A corner as the engine has it: a file's right is the engine's left.
pub(crate) fn ours(at: V3, out: V3, on: [f32; 2], colour: [u8; 4]) -> Corner {
    let [x, y, z] = at;
    let [a, b, c] = unit(out);
    Corner {
        at: [-x, y, z],
        out: [-a, b, c],
        on,
        colour,
    }
}

/// Rows and fans of triangles as one by one.
fn triangles_of(mode: Mode, order: &[u32]) -> Vec<[u32; 3]> {
    match mode {
        Mode::TriangleStrip => order
            .windows(3)
            .enumerate()
            .map(|(n, w)| {
                if n % 2 == 0 {
                    [w[0], w[1], w[2]]
                } else {
                    [w[1], w[0], w[2]]
                }
            })
            .collect(),
        Mode::TriangleFan => match order.split_first() {
            Some((middle, rest)) => rest.windows(2).map(|w| [*middle, w[0], w[1]]).collect(),
            None => Vec::new(),
        },
        _ => order.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
    }
}

/// The way each corner faces where the file doesn't say: as the triangles round
/// it do, the bigger ones more.
pub(crate) fn smooth(places: &[V3], triangles: &[[u32; 3]]) -> Vec<V3> {
    let mut sums = vec![[0.0f32; 3]; places.len()];
    for three in triangles {
        let [a, b, c] = three.map(|n| places[n as usize]);
        let out = cross(less(b, a), less(c, a));
        for n in three {
            for (sum, v) in sums[*n as usize].iter_mut().zip(out) {
                *sum += v;
            }
        }
    }
    sums
}
