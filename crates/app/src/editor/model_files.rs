//! The project's 3D models, read as the level and the Library need them: on
//! threads of their own while a level's worked on, at once for a game. And how
//! they're put on the graphics card.

use super::Editor;
use crate::library::{AssetId, Entry, Library};
use eframe::{egui, egui_wgpu};
use game::borrowed::names_beside;
use game::bridge::ClipNames;
use game::broken3::Broken3;
use game::in3d::{Known3, Shell3, Shells, length};
use game::kinds::Kind;
use game::model_is::ModelIs;
use game::moves3::{Moves3, code_names};
use game::world::World;
use models::{Files, Limits, Model, Shell};
use render::solid::{Corner, Hold, Mesh, MeshId, Picture, Rows, Skin, SkinId, Solids};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

/// A model's picture in the Library, a side, in dots.
const PICTURE: usize = 96;
/// How many are read at a time while a level's worked on.
const AT_ONCE: usize = 2;
/// How soon it's looked again whether one's read.
const AGAIN: Duration = Duration::from_millis(40);

/// One of the pieces a model's file has it in.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct PieceOf {
    /// Its name: its material's if its file gives it none.
    pub(super) name: String,
    /// Which of the model's own materials it has, of those listed.
    pub(super) material: usize,
    /// Its triangles: from the first up to the second, all the model's counted
    /// one after another.
    pub(super) triangles: [u32; 2],
    /// Which part they're in, and how many come before that's.
    part: usize,
    before: u32,
}

/// A material a model's file gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct OwnMaterial {
    pub(super) name: String,
    /// About how it looks from afar.
    pub(super) colour: [u8; 3],
}

/// What's known of a model without looking at it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct About {
    pub(super) triangles: usize,
    /// The materials its file gives it, each name once.
    pub(super) materials: Vec<OwnMaterial>,
    pub(super) pieces: Vec<PieceOf>,
    pub(super) pictures: usize,
    /// How wide, high and deep it is.
    pub(super) measures: [f32; 3],
    /// Its least and its greatest corner.
    pub(super) bounds: [[f32; 3]; 2],
    /// How far up its lowest corner is.
    lowest: f32,
    /// Its bones and animations, if it has any.
    pub(super) moves: Option<Arc<Moves3>>,
    /// The files it needs that aren't there or can't be read, in words.
    pub(super) missing: Vec<String>,
    /// What it has that isn't shown, in words.
    pub(super) left_out: Vec<String>,
}

/// What's wrong with a model.
pub(super) enum ModelTrouble<'a> {
    /// It can't be read, and why.
    Wrong(&'a str),
    /// It's shown without files it needs.
    Missing(&'a [String]),
}

/// A model as it was read.
struct Read {
    shell: Arc<Shell3>,
    about: About,
    picture: Option<egui::ColorImage>,
    /// All of it, until it's on the graphics card.
    whole: Option<Whole>,
    /// The files beside it that it asked for.
    beside: Vec<String>,
}

/// All of a model, to be put on the graphics card.
struct Whole {
    model: Model,
    /// The smaller copies of each of its pictures.
    smaller: Vec<Vec<Vec<u8>>>,
}

impl Whole {
    fn new(model: Model) -> Self {
        let pictures = model.pictures.iter();
        let smaller = pictures.map(|p| render::solid::smaller_copies(&p.pixels, p.size));
        Self {
            smaller: smaller.collect(),
            model,
        }
    }
}

/// A file's size and when it last changed: none where there's no file.
type Stamp = Option<(u64, Option<SystemTime>)>;

/// What's known of one model file.
#[derive(Default)]
struct Known {
    /// The files it was read from as they were then, its own first.
    from: Vec<(String, Stamp)>,
    /// How every one of it was then.
    was: Arc<ModelIs>,
    read: Option<Read>,
    /// Its bones and animations with those of the other files it has some from,
    /// and which readings they're of.
    joined: Option<(Vec<Option<u64>>, Arc<Moves3>)>,
    /// Counts how often it was read.
    serial: u64,
    wrong: Option<String>,
    is_coming: bool,
    /// Its files changed, or more of it is needed than was kept.
    is_old: bool,
    texture: Option<egui::TextureHandle>,
}

/// One that was read: where, how its file and every one of it was then, and what
/// came of it.
type Came = (AssetId, String, (Stamp, Arc<ModelIs>), Result<Read, String>);

/// The project's model files.
pub(super) struct ModelFiles {
    known: HashMap<AssetId, Known>,
    here: Sender<Came>,
    coming: Receiver<Came>,
    busy: usize,
    /// The Library's revision they were last compared with.
    revision: Option<u64>,
    shells: Arc<Shells>,
    /// How those being worked on are now, before they're saved.
    tried: HashMap<AssetId, Arc<ModelIs>>,
    /// The names of each file's bones and animations, as code has them.
    names: HashMap<AssetId, (Stamp, Arc<Names3>)>,
}

/// The names code has for a model's bones, and for its animations.
type Names3 = (Vec<String>, Vec<String>);

impl Default for ModelFiles {
    fn default() -> Self {
        let (here, coming) = channel();
        Self {
            known: HashMap::new(),
            here,
            coming,
            busy: 0,
            revision: None,
            shells: Arc::default(),
            tried: HashMap::new(),
            names: HashMap::new(),
        }
    }
}

/// The files beside a model, noting which it asked for.
struct Beside {
    folder: PathBuf,
    asked: RefCell<Vec<String>>,
}

impl Files for Beside {
    fn read(&self, name: &str, most: u64) -> Option<Vec<u8>> {
        use std::io::Read;
        let mut asked = self.asked.borrow_mut();
        if !asked.iter().any(|n| n == name) {
            asked.push(name.to_string());
        }
        let path = name
            .split('/')
            .fold(self.folder.clone(), |at, p| at.join(p));
        if !pack::is_file(&path) {
            return None;
        }
        let mut bytes = Vec::new();
        let file = pack::open(&path).ok()?;
        file.take(most).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }
}

/// Reads the model at `path`, every one of which `is` so; with its `picture`,
/// and `whole` to be drawn.
fn read(path: &Path, is: &ModelIs, picture: bool, whole: bool) -> Result<Read, String> {
    let limits = Limits::default();
    let most = usize::try_from(limits.file_bytes).unwrap_or(usize::MAX);
    let bytes = crate::files::read_bytes(path, most)?;
    let ending = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let beside = Beside {
        folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        asked: RefCell::default(),
    };
    let mut model = models::read(&bytes, &ending, &beside, &limits).map_err(|why| why.0)?;
    is.put(&mut model);
    let shell = Shell::of(&model);
    let picture = picture.then(|| {
        let dots = models::portrait(&model, &shell, PICTURE);
        egui::ColorImage::from_rgba_unmultiplied([PICTURE; 2], &dots)
    });
    let [low, high] = model.bounds;
    let (materials, pieces) = names_of(&model);
    let most = model.parts.iter().max_by_key(|part| part.triangles.len());
    let most = most.and_then(|part| model.materials.get(part.material));
    let mostly = most.map_or("", |m| m.name.as_str());
    let shell = Arc::new(Shell3::new(shell).made_of(mostly));
    if let Some(most) = is.pieces {
        // Ready by when something falls as that.
        shell.cut_soon(most);
    }
    Ok(Read {
        about: About {
            triangles: model.triangles(),
            materials,
            pieces,
            bounds: model.bounds,
            pictures: model.pictures.len(),
            measures: [0, 1, 2].map(|n| high[n] - low[n]),
            lowest: low[1],
            moves: Moves3::of(&model).map(Arc::new),
            missing: model.missing.clone(),
            left_out: model.left_out.clone(),
        },
        shell,
        picture,
        whole: whole.then(|| Whole::new(model)),
        beside: beside.asked.into_inner(),
    })
}

/// The materials `model`'s file gives it, and the pieces it has it in.
fn names_of(model: &Model) -> (Vec<OwnMaterial>, Vec<PieceOf>) {
    let mut materials: Vec<OwnMaterial> = Vec::new();
    let mut before = Vec::with_capacity(model.parts.len());
    let mut all = 0;
    for part in &model.parts {
        before.push(all);
        all += part.triangles.len() as u32;
        let Some(material) = model.materials.get(part.material) else {
            continue;
        };
        if !materials.iter().any(|m| m.name == material.name) {
            let [r, g, b, _] = seen_as(model, material);
            materials.push(OwnMaterial {
                name: material.name.clone(),
                colour: [r, g, b],
            });
        }
    }
    let pieces = model.pieces.iter().filter_map(|piece| {
        let own = &model
            .materials
            .get(model.parts.get(piece.part)?.material)?
            .name;
        Some(PieceOf {
            name: if piece.name.is_empty() {
                own.clone()
            } else {
                piece.name.clone()
            },
            material: materials.iter().position(|m| m.name == *own)?,
            triangles: piece.triangles.map(|n| n + before[piece.part]),
            part: piece.part,
            before: before[piece.part],
        })
    });
    let pieces = pieces.collect();
    (materials, pieces)
}

/// How the file at `path` in the Library is now.
fn stamp_of(library: &Library, path: &str) -> Stamp {
    library.at(path).map(|e| (e.size, e.modified))
}

/// `name`, beside the file at `path` in the Library, in it.
fn beside(path: &str, name: &str) -> String {
    match path.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{name}"),
        None => name.to_string(),
    }
}

impl ModelFiles {
    /// Sets off reading the model `entry` if it isn't as it's needed: with its
    /// `picture`, and `whole` to be drawn.
    fn want(&mut self, library: &Library, entry: &Entry, picture: bool, whole: bool, most: usize) {
        let Some(id) = entry.id else {
            return;
        };
        let known = self.known.entry(id).or_default();
        let enough = known.read.as_ref().is_some_and(|read| {
            (!picture || read.picture.is_some() || known.texture.is_some())
                && (!whole || read.whole.is_some())
        });
        let is_done = !known.is_old && (enough || known.wrong.is_some());
        if is_done || known.is_coming || self.busy >= most {
            return;
        }
        // What was wanted of it before is wanted still.
        let picture = picture
            || known.texture.is_some()
            || known.read.as_ref().is_some_and(|r| r.picture.is_some());
        known.is_coming = true;
        self.busy += 1;
        let (here, full) = (self.here.clone(), library.full_path(entry));
        let (path, stamp) = (entry.path.clone(), Some((entry.size, entry.modified)));
        let is = is_now(&self.tried, entry);
        std::thread::spawn(move || {
            let came = std::panic::catch_unwind(|| read(&full, &is, picture, whole))
                .unwrap_or_else(|_| Err("it's damaged".to_string()));
            let _ = here.send((id, path, (stamp, is), came));
        });
    }

    /// Takes in one that was read.
    fn take(&mut self, library: &Library, (id, path, (stamp, is), came): Came) {
        self.busy = self.busy.saturating_sub(1);
        let known = self.known.entry(id).or_default();
        known.is_coming = false;
        // It may have been changed while it was read.
        let now = library.get(&id).map(|entry| is_now(&self.tried, entry));
        known.is_old = now.is_some_and(|now| !now.stands_as(&is));
        known.was = is.clone();
        known.from = vec![(path.clone(), stamp)];
        let shells = Arc::make_mut(&mut self.shells);
        match came {
            Ok(read) => {
                self.revision = None;
                known.from.extend(read.beside.iter().map(|name| {
                    let at = beside(&path, name);
                    let stamp = stamp_of(library, &at);
                    (at, stamp)
                }));
                known.serial += 1;
                known.wrong = None;
                known.texture = None;
                let shell = read.shell.clone();
                let moves = read.about.moves.clone();
                let stem = path.rsplit('/').next().unwrap_or(&path);
                let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
                let one = Known3 {
                    called: super::code_cards::game_name(stem).unwrap_or_default(),
                    worked: Default::default(),
                    shell,
                    is,
                    moves,
                };
                shells.insert(id.as_str().to_string(), one);
                known.read = Some(read);
            }
            Err(why) => {
                known.wrong = Some(why);
                known.read = None;
                known.texture = None;
                shells.remove(id.as_str());
            }
        }
    }

    /// What code calls the bones and the animations of the model `entry` itself.
    fn own_names(&mut self, library: &Library, entry: &Entry, id: AssetId) -> Arc<Names3> {
        let stamp = Some((entry.size, entry.modified));
        if let Some((_, names)) = self.names.get(&id).filter(|(was, _)| *was == stamp) {
            return names.clone();
        }
        let full = library.full_path(entry);
        let ending = full.extension().unwrap_or_default().to_string_lossy();
        let read = pack::open(&full).map(|mut file| models::names(&mut file, &ending));
        let (bones, animations) = read.unwrap_or_default();
        let names = |all: &[String], or| code_names(all.iter().map(String::as_str), or);
        let own = Arc::new((names(&bones, "Bone"), names(&animations, "Animation")));
        self.names.insert(id, (stamp, own.clone()));
        own
    }

    /// The project's models with animations of their own that aren't the model
    /// `id`: each one's key, its name, how many it has, and how many of its bones
    /// are called what that one's are.
    pub(super) fn with_animations(
        &mut self,
        library: &Library,
        id: AssetId,
    ) -> Vec<(String, String, usize, usize)> {
        let mut all = Vec::new();
        let Some(this) = library.get(&id) else {
            return all;
        };
        let bones = self.own_names(library, this, id).0.clone();
        for entry in library.entries() {
            let Some(other) = entry
                .id
                .filter(|_| entry.kind == crate::library::Kind::Model)
            else {
                continue;
            };
            let names = self.own_names(library, entry, other);
            if other != id && !names.1.is_empty() {
                let alike = names.0.iter().filter(|name| bones.contains(name)).count();
                let key = other.as_str().to_string();
                all.push((key, entry.stem().to_string(), names.1.len(), alike));
            }
        }
        all
    }

    /// What code calls the bones of the project's models, by the models' names,
    /// and all their animations and what's heard in them, each once: reading
    /// only the words of those files that changed.
    pub(super) fn names(&mut self, library: &Library) -> (Vec<(String, Vec<String>)>, ClipNames) {
        let mut bones: Vec<(String, Vec<String>)> = Vec::new();
        let (mut animations, mut events) = (BTreeSet::new(), BTreeSet::new());
        let mut hitboxes = BTreeSet::new();
        let entries = library.entries().iter();
        for entry in entries.filter(|e| e.kind == crate::library::Kind::Model) {
            let Some(id) = entry.id else {
                continue;
            };
            let own = self.own_names(library, entry, id);
            let is = is_now(&self.tried, entry);
            let mut all = own.1.clone();
            for other in is.others.iter().filter_map(|key| AssetId::parse(key)) {
                if let Some(entry) = library.get(&other) {
                    let other = self.own_names(library, entry, other);
                    all.extend(names_beside(&all, other.1.iter().map(String::as_str)));
                }
            }
            let unsaid = all.iter().filter(|name| !is.animations.contains_key(*name));
            animations.extend(unsaid.cloned());
            animations.extend(is.mixes.keys().cloned());
            for (key, is) in &is.animations {
                let in_file = if is.cut_from.is_empty() {
                    key
                } else {
                    &is.cut_from
                };
                if all.contains(in_file) {
                    animations.insert(is.called(key).to_string());
                    events.extend(is.heard().map(str::to_string));
                    hitboxes.extend(is.strikes.iter().map(|strike| strike.name.clone()));
                }
            }
            let name = super::code_cards::game_name(entry.stem());
            if let Some(name) = name.filter(|name| !bones.iter().any(|(n, _)| n == name)) {
                bones.push((name, own.0.clone()));
            }
        }
        bones.retain(|(_, own)| !own.is_empty());
        let all = ClipNames {
            clips: animations.into_iter().collect(),
            events: events.into_iter().collect(),
            hitboxes: hitboxes.into_iter().collect(),
            ..ClipNames::default()
        };
        (bones, all)
    }

    /// Takes in what's been read since, and notices files that changed.
    fn catch_up(&mut self, library: &Library) {
        while let Ok(came) = self.coming.try_recv() {
            self.take(library, came);
        }
        if self.revision == Some(library.revision()) {
            return;
        }
        self.revision = Some(library.revision());
        let gone: Vec<AssetId> = self
            .known
            .iter()
            .filter(|(id, known)| library.get(id).is_none() && !known.is_coming)
            .map(|(id, _)| *id)
            .collect();
        if !gone.is_empty() {
            let shells = Arc::make_mut(&mut self.shells);
            for id in gone {
                self.known.remove(&id);
                shells.remove(id.as_str());
            }
        }
        for (id, known) in &mut self.known {
            let is_there = |path: &str| library.get(id).is_some_and(|e| e.path == path);
            known.is_old |= !known.from.first().is_some_and(|(path, _)| is_there(path))
                || known
                    .from
                    .iter()
                    .any(|(path, stamp)| stamp_of(library, path) != *stamp);
            let Some(entry) = library.get(id) else {
                continue;
            };
            let is = is_now(&self.tried, entry);
            known.is_old |= !is.stands_as(&known.was);
            // What it wears and how it's solid needs no reading again.
            let there = self.shells.get(id.as_str());
            if there.is_some_and(|there| *there.is != *is)
                && let Some(there) = Arc::make_mut(&mut self.shells).get_mut(id.as_str())
            {
                (there.is, there.worked) = (is, Default::default());
            }
        }
        self.join_others();
    }

    /// Gives each model the animations of the other files it has some from.
    fn join_others(&mut self) {
        let mut now: Vec<(AssetId, Option<Arc<Moves3>>)> = Vec::new();
        let mut made = Vec::new();
        for (id, known) in &self.known {
            let Some(there) = self.shells.get(id.as_str()) else {
                continue;
            };
            let base = known
                .read
                .as_ref()
                .and_then(|read| read.about.moves.clone());
            let Some(own) = base.as_ref().filter(|_| !there.is.others.is_empty()) else {
                now.push((*id, base));
                continue;
            };
            let others = there.is.others.iter().map(|key| {
                let other = self.known.get(&AssetId::parse(key)?)?;
                let moves = other.read.as_ref()?.about.moves.as_deref()?;
                Some((other.serial, moves))
            });
            let others: Vec<Option<(u64, &Moves3)>> = others.collect();
            let mut of = vec![Some(known.serial)];
            of.extend(others.iter().map(|other| other.map(|(serial, _)| serial)));
            let joined = match &known.joined {
                Some((was, joined)) if *was == of => joined.clone(),
                _ => Arc::new(own.with_others(others.iter().flatten().map(|(_, moves)| *moves))),
            };
            made.push((*id, of, joined.clone()));
            now.push((*id, Some(joined)));
        }
        for (id, of, joined) in made {
            if let Some(known) = self.known.get_mut(&id) {
                known.joined = Some((of, joined));
            }
        }
        for (id, moves) in now {
            let same = |there: &Known3| match (&there.moves, &moves) {
                (Some(was), Some(now)) => Arc::ptr_eq(was, now),
                (was, now) => was.is_none() && now.is_none(),
            };
            if self.shells.get(id.as_str()).is_none_or(same) {
                continue;
            }
            if let Some(there) = Arc::make_mut(&mut self.shells).get_mut(id.as_str()) {
                (there.moves, there.worked) = (moves, Default::default());
            }
        }
    }

    /// `files` and the other files their models have animations from.
    fn with_others(library: &Library, files: &BTreeSet<&str>) -> BTreeSet<AssetId> {
        let mut all = BTreeSet::new();
        for id in files.iter().filter_map(|file| AssetId::parse(file)) {
            let is = library.get(&id).and_then(|entry| entry.model.as_ref());
            let others = is.into_iter().flat_map(|is| &is.others);
            all.extend(others.filter_map(|key| AssetId::parse(key)));
            all.insert(id);
        }
        all
    }

    /// Has every one of the model `id` be as it `is` before that's saved: none
    /// for as it's kept.
    pub(super) fn try_on(&mut self, id: AssetId, is: Option<Arc<ModelIs>>) {
        match is {
            Some(is) => self.tried.insert(id, is),
            None => self.tried.remove(&id),
        };
        self.revision = None;
    }

    /// All that are known, as a level has them.
    pub(super) fn shells(&self) -> &Arc<Shells> {
        &self.shells
    }

    /// The first of the project's models that has animations of its own.
    pub(super) fn first_with_animations(&mut self, library: &Library) -> Option<AssetId> {
        let entries = library.entries().iter();
        let mut models = entries.filter(|e| e.kind == crate::library::Kind::Model);
        models.find_map(|entry| {
            let id = entry.id?;
            let names = self.own_names(library, entry, id);
            (!names.1.is_empty()).then_some(id)
        })
    }

    /// The triangles of the model `id`, and how every one of it is.
    pub(super) fn known3(&self, id: AssetId) -> Option<&Known3> {
        self.shells.get(id.as_str())
    }

    /// Waits until each of `files` is read, or can't be.
    fn wait_for(&mut self, library: &Library, files: &BTreeSet<&str>, whole: bool) {
        self.catch_up(library);
        let files = Self::with_others(library, files);
        let entries: Vec<&Entry> = files.iter().filter_map(|id| library.get(id)).collect();
        loop {
            let mut left = false;
            for entry in &entries {
                let Some(id) = entry.id else { continue };
                let has = |known: &Known| known.read.is_some() || known.wrong.is_some();
                if !self.known.get(&id).is_some_and(has) {
                    left = true;
                    self.want(library, entry, false, whole, usize::MAX);
                }
            }
            if !left {
                self.catch_up(library);
                return;
            }
            let Ok(came) = self.coming.recv() else {
                return;
            };
            self.take(library, came);
        }
    }

    /// What's known of the model `file`.
    pub(super) fn about(&self, file: &str) -> Option<&About> {
        let read = self.known.get(&AssetId::parse(file)?)?.read.as_ref()?;
        Some(&read.about)
    }

    /// How far up the lowest corner of the model `file` is.
    pub(super) fn lowest(&self, file: &str) -> Option<f32> {
        self.about(file).map(|about| about.lowest)
    }

    /// Why the model `file` can't be read, if it can't.
    pub(super) fn wrong(&self, file: &str) -> Option<&str> {
        self.known.get(&AssetId::parse(file)?)?.wrong.as_deref()
    }

    /// What's wrong with those that were read: why one can't be, or what it
    /// needs that isn't there.
    pub(super) fn troubles(&self) -> impl Iterator<Item = (AssetId, ModelTrouble<'_>)> {
        self.known.iter().filter_map(|(id, known)| {
            if let Some(why) = &known.wrong {
                return Some((*id, ModelTrouble::Wrong(why)));
            }
            let missing = &known.read.as_ref()?.about.missing;
            (!missing.is_empty()).then_some((*id, ModelTrouble::Missing(missing)))
        })
    }
}

/// How every one of the model `entry` is now.
fn is_now(tried: &HashMap<AssetId, Arc<ModelIs>>, entry: &Entry) -> Arc<ModelIs> {
    let tried = entry.id.and_then(|id| tried.get(&id));
    tried.or(entry.model.as_ref()).cloned().unwrap_or_default()
}

/// The models `world` shows.
fn shown_in(world: &World) -> BTreeSet<&str> {
    let lines = world.having(Kind::Line3).into_iter();
    let lines = lines.filter_map(|id| world.in3d(id)?.line.as_deref());
    let along = lines.flat_map(|line| &line.along);
    world
        .having(Kind::Model3)
        .into_iter()
        .filter_map(|id| Some(world.in3d(id)?.model.as_ref()?.file.as_str()))
        .chain(along.map(|own| own.file.as_str()))
        .filter(|file| !file.is_empty())
        .collect()
}

/// The models on the graphics card.
#[derive(Debug, Default)]
pub(super) struct OnCard {
    models: BTreeMap<AssetId, Worn>,
}

/// One of them: its parts, and how they look.
#[derive(Debug)]
struct Worn {
    serial: u64,
    /// Each with the name of its material in the file.
    parts: Vec<(MeshId, String)>,
    skins: Vec<SkinId>,
    /// Which of those each part of its triangles wears.
    wears: Vec<Option<SkinId>>,
    /// Where its skeleton's hooks have what hangs on them with nothing done to
    /// it: none for a model without one.
    rest: Vec<Rows>,
    /// How far the farthest corner on each of those is from the bone it's on.
    held: Vec<f32>,
    /// Its triangles, for the bits it breaks into, and its colour inside.
    model: Model,
    inside: [u8; 4],
}

impl OnCard {
    /// The parts of the model `file`, to draw, each with the name of the
    /// material its file gives it.
    pub(super) fn parts(&self, file: &str) -> &[(MeshId, String)] {
        let known = AssetId::parse(file).and_then(|id| self.models.get(&id));
        known.map_or(&[], |worn| &worn.parts)
    }

    /// The model `file` as it's bent along a line: a mesh for each of its materials, with
    /// that one's name.
    pub(super) fn along(&self, file: &str, along: &game::mine3::Mine3) -> Vec<(Mesh, String)> {
        let Some(worn) = AssetId::parse(file).and_then(|id| self.models.get(&id)) else {
            return Vec::new();
        };
        let parts = worn.model.parts.iter().zip(&worn.wears);
        let parts = parts.map(|(part, skin)| {
            let own = part.corners.iter().map(|c| {
                let [r, g, b, a] = c.colour.map(f32::from);
                (c.at, c.out, [c.on[0], c.on[1], r, g, b, a])
            });
            let (corners, triangles) = along.lay(&own.collect::<Vec<_>>(), &part.triangles);
            let corners = corners
                .into_iter()
                .map(|(at, out, [u, v, r, g, b, a])| Corner {
                    at,
                    out,
                    // None at all would say its picture lies in units.
                    colour: [r as u8, g as u8, b as u8, (a as u8).max(1)],
                    on: [u, v],
                });
            let mesh = Mesh {
                corners: corners.collect(),
                triangles,
                holds: Vec::new(),
                skin: *skin,
            };
            let material = worn.model.materials.get(part.material);
            (mesh, material.map(|m| m.name.clone()).unwrap_or_default())
        });
        parts.collect()
    }

    /// Where the hooks of the model `file` have what hangs on them with nothing
    /// done to it: empty for one that doesn't bend.
    pub(super) fn rest(&self, file: &str) -> &[Rows] {
        let known = AssetId::parse(file).and_then(|id| self.models.get(&id));
        known.map_or(&[], |worn| &worn.rest)
    }

    /// How far the farthest corner on each hook of the model `file` is from the bone
    /// that's on.
    pub(super) fn held(&self, file: &str) -> &[f32] {
        let known = AssetId::parse(file).and_then(|id| self.models.get(&id));
        known.map_or(&[], |worn| &worn.held)
    }

    /// The triangles of the model `file` where its `hooks` have them.
    pub(super) fn bent(&self, file: &str, hooks: &[Rows]) -> Vec<[[f32; 3]; 3]> {
        let Some(worn) = AssetId::parse(file).and_then(|id| self.models.get(&id)) else {
            return Vec::new();
        };
        let parts = worn.model.parts.iter().map(|part| {
            let corner = |(n, own): (usize, &models::Corner)| {
                let Some(hung) = part.hung.get(n) else {
                    return own.at;
                };
                let mut at = [0.0; 3];
                for (hook, share) in hung.hooks.iter().zip(hung.shares) {
                    let there = hooks.get(usize::from(*hook));
                    let there = there.map_or(own.at, |rows| models::put(rows, hung.at));
                    for (at, v) in at.iter_mut().zip(there) {
                        *at += v * f32::from(share) / 255.0;
                    }
                }
                at
            };
            let corners: Vec<[f32; 3]> = part.corners.iter().enumerate().map(corner).collect();
            let three = |three: &[u32; 3]| three.map(|n| corners[n as usize]);
            part.triangles.iter().map(three).collect::<Vec<_>>()
        });
        parts.flatten().collect()
    }

    /// Which reading of the model `file` is there.
    pub(super) fn serial(&self, file: &str) -> Option<u64> {
        let worn = self.models.get(&AssetId::parse(file)?)?;
        Some(worn.serial)
    }

    /// The triangles of `piece` of the model `file` alone.
    pub(super) fn piece(&self, file: &str, piece: &PieceOf) -> Option<Mesh> {
        let worn = self.models.get(&AssetId::parse(file)?)?;
        let part = worn.model.parts.get(piece.part)?;
        let [from, to] = piece.triangles.map(|n| (n - piece.before) as usize);
        let mut places: HashMap<u32, u32> = HashMap::new();
        let (mut corners, mut hung) = (Vec::new(), Vec::new());
        let triangles = part.triangles.get(from..to)?.iter().map(|three| {
            three.map(|n| {
                *places.entry(n).or_insert_with(|| {
                    corners.push(part.corners[n as usize]);
                    hung.extend(part.hung.get(n as usize));
                    corners.len() as u32 - 1
                })
            })
        });
        let alone = models::Part {
            material: part.material,
            triangles: triangles.collect(),
            corners,
            hung,
        };
        Some(mesh_of(&alone, worn.skins.get(part.material).copied()))
    }

    /// What's left of the model `file` in `bit`, to put on the card, `inside`
    /// its colour where it broke if the bit has none. Each with the name of its
    /// material in the file, but for the sides where it broke.
    pub(super) fn cut_down(
        &self,
        file: &str,
        bit: &Broken3,
        inside: Option<[f32; 3]>,
    ) -> Vec<(Mesh, Option<String>)> {
        let Some(worn) = AssetId::parse(file).and_then(|id| self.models.get(&id)) else {
            return Vec::new();
        };
        let inside = bit
            .inside
            .or(inside)
            .map(|c| c.map(|v| (v * 255.0).round() as u8));
        let inside = inside.map_or(worn.inside, |[r, g, b]| [r, g, b, 255]);
        let (parts, within) = bit.of_model(&worn.model, inside);
        let outside = parts.iter().map(|part| {
            let skin = worn.skins.get(part.material).copied();
            let material = worn.model.materials.get(part.material);
            let name = material.map(|m| m.name.clone()).unwrap_or_default();
            (mesh_of(part, skin), Some(name))
        });
        outside
            .chain(within.iter().map(|part| (mesh_of(part, None), None)))
            .collect()
    }

    fn forget(&mut self, solids: &mut Solids, id: &AssetId) {
        if let Some(worn) = self.models.remove(id) {
            worn.parts.into_iter().for_each(|(m, _)| solids.forget(m));
            worn.skins.into_iter().for_each(|s| solids.forget_skin(s));
        }
    }

    /// Lets go of those neither `world` shows nor a page, `also`.
    pub(super) fn keep_only(&mut self, solids: &mut Solids, world: &World, also: Option<AssetId>) {
        let shown: BTreeSet<AssetId> = shown_in(world)
            .into_iter()
            .filter_map(AssetId::parse)
            .chain(also)
            .collect();
        let gone: Vec<AssetId> = self.models.keys().copied().collect();
        for id in gone.iter().filter(|id| !shown.contains(id)) {
            self.forget(solids, id);
        }
    }
}

/// Puts `model` on the graphics card.
fn put(gpu: &egui_wgpu::RenderState, solids: &mut Solids, whole: &Whole, serial: u64) -> Worn {
    let (device, queue) = (&gpu.device, &gpu.queue);
    let model = &whole.model;
    let picture = |n: Option<usize>| {
        let (picture, smaller) = model.pictures.iter().zip(&whole.smaller).nth(n?)?;
        Some(Picture {
            size: picture.size,
            pixels: &picture.pixels,
            is_sharp: picture.is_sharp,
            repeats: picture.repeats,
            smaller,
        })
    };
    let skins: Vec<SkinId> = model
        .materials
        .iter()
        .map(|material| {
            let skin = Skin {
                colour: material.colour,
                picture: picture(material.picture),
                glow: material.glow,
                glow_picture: picture(material.glow_picture),
                rough: material.rough,
                metal: material.metal,
                feel_picture: picture(material.feel_picture),
                has_dark: material.has_dark,
                bump_picture: picture(material.bump_picture),
                bumps: material.bumps,
                laid: None,
                cut: material.cut,
                is_clear: material.is_clear,
                both_sides: material.both_sides,
                water: None,
            };
            solids.add_skin(device, queue, &skin)
        })
        .collect();
    let parts = model.parts.iter().filter_map(|part| {
        let mesh = mesh_of(part, skins.get(part.material).copied());
        let material = model.materials.get(part.material);
        let name = material.map(|m| m.name.clone()).unwrap_or_default();
        Some((solids.add_mesh(device, queue, &mesh)?, name))
    });
    Worn {
        serial,
        parts: parts.collect(),
        wears: (model.parts.iter())
            .map(|part| skins.get(part.material).copied())
            .collect(),
        skins,
        rest: (model.skeleton.as_ref()).map_or(Vec::new(), |skeleton| {
            skeleton.hung(&skeleton.places(&skeleton.rest())).collect()
        }),
        held: held_by(model),
        inside: inside_of(model),
        model: Model {
            parts: model.parts.clone(),
            // Only their names are needed.
            materials: (model.materials.iter())
                .map(|m| models::Material {
                    name: m.name.clone(),
                    ..models::Material::default()
                })
                .collect(),
            ..Model::default()
        },
    }
}

/// How far the farthest corner on each hook of `model` is from the bone that's on.
fn held_by(model: &Model) -> Vec<f32> {
    let hooks = model.skeleton.as_ref().map_or(&[][..], |s| &s.hooks);
    let mut held = vec![0.0_f32; hooks.len()];
    for hung in model.parts.iter().flat_map(|part| &part.hung) {
        for (hook, _) in hung.hooks.iter().zip(hung.shares).filter(|(_, s)| *s > 0) {
            let hook = usize::from(*hook);
            if let (Some(held), Some(own)) = (held.get_mut(hook), hooks.get(hook)) {
                *held = held.max(length(models::put(&own.own, hung.at)));
            }
        }
    }
    held
}

fn mesh_of(part: &models::Part, skin: Option<SkinId>) -> Mesh {
    let corners = part.corners.iter().enumerate().map(|(n, c)| {
        // What bends is kept as it hangs on its bones.
        let hung = part.hung.get(n);
        Corner {
            at: hung.map_or(c.at, |h| h.at),
            out: hung.map_or(c.out, |h| h.out),
            // None at all would say its picture lies in units.
            colour: [c.colour[0], c.colour[1], c.colour[2], c.colour[3].max(1)],
            on: c.on,
        }
    });
    let holds = part.hung.iter().map(|h| Hold {
        hooks: h.hooks,
        shares: h.shares,
    });
    Mesh {
        corners: corners.collect(),
        holds: holds.collect(),
        triangles: part.triangles.clone(),
        skin,
    }
}

/// The colour `model` has inside as it breaks: about what its most used
/// material has outside.
fn inside_of(model: &Model) -> [u8; 4] {
    let most = model.parts.iter().max_by_key(|part| part.triangles.len());
    let material = most.and_then(|part| model.materials.get(part.material));
    material.map_or([128, 128, 128, 255], |material| seen_as(model, material))
}

/// About how `material` of `model` looks from afar: its picture where its
/// corners are on it, as much of one may be for others.
fn seen_as(model: &Model, material: &models::Material) -> [u8; 4] {
    let picture = material.picture.and_then(|n| model.pictures.get(n));
    let parts = model.parts.iter().filter(|part| {
        let own = model.materials.get(part.material);
        own.is_some_and(|own| std::ptr::eq(own, material))
    });
    let corners: Vec<&models::Corner> = parts.flat_map(|part| &part.corners).collect();
    let mean = picture.map_or([1.0; 3], |picture| {
        let [w, h] = picture.size;
        let across = |v: f32, all: u32| ((v.rem_euclid(1.0) * all as f32) as u32).min(all - 1);
        // Some hundreds of them are enough.
        let some = corners.iter().step_by((corners.len() / 512).max(1));
        let dots = some.filter_map(|corner| {
            let [x, y] = [across(corner.on[0], w), across(corner.on[1], h)];
            let at = 4 * (y as usize * w as usize + x as usize);
            picture.pixels.get(at..at + 3)
        });
        let (all, count) = dots.fold(([0.0; 3], 0.0f32), |(all, count), dot| {
            let more = |n: usize| all[n] + f32::from(dot[n]) / 255.0;
            ([0, 1, 2].map(more), count + 1.0)
        });
        all.map(|v| if count > 0.0 { v / count } else { 1.0 })
    });
    let one = |n: usize| (mean[n] * material.colour[n].clamp(0.0, 1.0) * 255.0) as u8;
    [one(0), one(1), one(2), 255]
}

impl Editor {
    /// Keeps the level's models as their files are: read on threads of their
    /// own, and shown as they come.
    pub(super) fn keep_models(&mut self, ctx: &egui::Context) {
        let Some(library) = &self.library else {
            return;
        };
        self.models.catch_up(library);
        let also = [self.model_page.seen(), self.states_page.model()];
        let also = also.iter().flatten().map(AssetId::as_str);
        let mut shown = shown_in(&self.world);
        shown.extend(also);
        for file in &shown {
            if let Some(entry) = AssetId::parse(file).and_then(|id| library.get(&id)) {
                let on_card = entry.id.is_some_and(|id| self.is_on_card(&id));
                self.models.want(library, entry, false, !on_card, AT_ONCE);
            }
        }
        // Those only their animations are wanted of.
        let mut others = ModelFiles::with_others(library, &shown);
        let tried = self.model_page.files.front().into_iter();
        let tried = tried.flat_map(|open| &open.file.others);
        others.extend(tried.filter_map(|key| AssetId::parse(key)));
        for id in others.iter().filter(|id| !shown.contains(id.as_str())) {
            if let Some(entry) = library.get(id) {
                self.models.want(library, entry, false, false, AT_ONCE);
            }
        }
        if self.models.busy > 0 {
            ctx.request_repaint_after(AGAIN);
        }
        self.world.set_shells(&self.models.shells);
        self.keep_pages();
        self.world.follow_bones3();
    }

    /// Whether the model `id` is on the graphics card as its file is.
    fn is_on_card(&self, id: &AssetId) -> bool {
        let there = self.drawn3.as_ref().and_then(|d| d.models.models.get(id));
        let now = self.models.known.get(id).map(|k| k.serial);
        let is_old = self.models.known.get(id).is_some_and(|k| k.is_old);
        !is_old && there.is_some_and(|worn| Some(worn.serial) == now)
    }

    /// Reads the models a game's level shows that aren't read yet, before it
    /// goes on: what's solid is solid from the start.
    pub(super) fn give_models_now(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let shown = shown_in(&self.world);
        let missing = |file: &&str| {
            !self.world.shells().contains_key(*file) && self.models.wrong(file).is_none()
        };
        if shown.iter().any(missing) {
            let whole = self.renderer.is_some();
            self.models.wait_for(library, &shown, whole);
        }
        self.world.set_shells(&self.models.shells);
        self.keep_pages();
        self.world.follow_bones3();
    }

    /// Lets go of the models on the graphics card that the level, a new one,
    /// doesn't show.
    pub(super) fn forget_models_elsewhere(&mut self) {
        if let Some(drawn) = &mut self.drawn3 {
            drawn.keep_models_of(&self.world, self.model_page.seen());
        }
    }

    /// Puts the level's models that were read since on the graphics card;
    /// whether any was.
    pub(super) fn put_models(
        models: &mut ModelFiles,
        (world, also): (&World, Option<AssetId>),
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        on_card: &mut OnCard,
    ) -> bool {
        let mut any = false;
        let shown = shown_in(world).into_iter().filter_map(AssetId::parse);
        for id in shown.chain(also) {
            let Some(known) = models.known.get_mut(&id) else {
                continue;
            };
            let has = on_card.models.get(&id).map(|worn| worn.serial);
            if known.read.is_none() && known.wrong.is_some() && has.is_some() {
                on_card.forget(solids, &id);
                any = true;
            }
            let Some(whole) = known.read.as_mut().and_then(|read| read.whole.take()) else {
                continue;
            };
            if has != Some(known.serial) {
                on_card.forget(solids, &id);
                on_card
                    .models
                    .insert(id, put(gpu, solids, &whole, known.serial));
                any = true;
            }
        }
        any
    }

    /// The picture of the model `entry` in the Library: none until it's read.
    pub(super) fn model_picture(
        &mut self,
        ctx: &egui::Context,
        entry: &Entry,
    ) -> Option<egui::TextureId> {
        let library = self.library.as_ref()?;
        self.models.catch_up(library);
        self.models.want(library, entry, true, false, AT_ONCE);
        if self.models.busy > 0 {
            ctx.request_repaint_after(AGAIN);
        }
        let known = self.models.known.get_mut(&entry.id?)?;
        if known.texture.is_none() {
            let picture = known.read.as_mut()?.picture.take()?;
            let name = format!("model {}", entry.path);
            let smooth = egui::TextureOptions::LINEAR;
            known.texture = Some(ctx.load_texture(name, picture, smooth));
        }
        known.texture.as_ref().map(egui::TextureHandle::id)
    }

    /// The project's models, as their ID and the name people see.
    pub(super) fn model_choices(&self) -> Vec<(String, String)> {
        let entries = self.library.iter().flat_map(|library| library.entries());
        entries
            .filter(|e| e.kind == crate::library::Kind::Model)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }
}

#[cfg(test)]
#[path = "model_files_tests.rs"]
mod tests;
