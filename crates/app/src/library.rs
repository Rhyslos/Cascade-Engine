//! The Library's knowledge of a folder of files: every file and folder in
//! it, and, for the kinds Cascade uses (pictures and levels so far), an ID
//! (and clips files) that stays the same however the file is renamed or moved, so a level
//! can point at a picture and still find it after.
//!
//! Each such file has a small sidecar beside it, `<file>.cmeta` (TOML: its
//! ID, a hash of its content, for a picture cut into pieces, how it was
//! cut and its pieces, and for a model how every one of it is). A file renamed or moved outside the
//! editor leaves its sidecar behind; the next look finds the file again by
//! its content and moves the sidecar after it. A copy that brought its
//! sidecar gets a new ID, the original keeping its own. Sidecars are never
//! deleted. The folder is looked at again every second (`rescan`), so
//! changes made outside the editor show up by themselves.

use game::model_is::ModelIs;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// The extension of a sidecar.
pub(crate) const SIDECAR: &str = "cmeta";
/// The most files and folders looked at: a folder bigger than this is
/// listed in part.
pub(crate) const MOST_ENTRIES: usize = 20_000;
/// How deep folders are looked into.
const DEEPEST: usize = 24;
/// A sidecar's most bytes: anything longer isn't one.
const SIDECAR_MAX: usize = 1 << 20;
/// The most pieces a picture may be cut into, and a piece's longest name.
pub(crate) const MOST_PIECES: usize = 4096;
pub(crate) const PIECE_NAME_MAX: usize = 100;
/// Files longer than this aren't hashed: they're found by name only.
const HASH_MAX: u64 = 256 << 20;

/// A file's ID: sixteen hexadecimal digits, kept in place (an ID is read
/// for every sprite drawn, so reading one makes nothing new).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AssetId([u8; 16]);

impl AssetId {
    /// The ID as text, as a level keeps it.
    pub(crate) fn as_str(&self) -> &str {
        // Only hexadecimal digits are ever kept.
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// `text` as an ID, if it is one.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let bytes: [u8; 16] = text.as_bytes().try_into().ok()?;
        bytes
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
            .then_some(Self(bytes))
    }

    /// A new ID no other file has: from the clock, a count and `salt`.
    fn new(salt: &Path, taken: &HashSet<AssetId>) -> Self {
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        loop {
            let mut hasher = Sha256::new();
            let nanos = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            hasher.update(nanos.to_le_bytes());
            hasher.update(
                COUNT
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    .to_le_bytes(),
            );
            hasher.update(std::process::id().to_le_bytes());
            hasher.update(salt.to_string_lossy().as_bytes());
            let digest = hasher.finalize();
            let text: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
            if let Some(id) = Self::parse(&text)
                && !taken.contains(&id)
            {
                return id;
            }
        }
    }
}

/// What kind of file an entry is, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Folder,
    /// A PNG picture.
    Picture,
    /// A level (`.clevel`).
    Level,
    /// A saved entity (`.centity`): placed in levels as linked copies.
    Entity,
    /// A sprite (`.csprite`): a saved entity made to show one picture, or
    /// one shape cut from it; placed and opened as any saved entity.
    Sprite,
    /// A sprite's clips (`.canim`).
    Clips,
    /// A tile map (`.cmap`).
    TileMap,
    /// A data table (`.ctable`): no ID, since nothing points at it by its
    /// file.
    Table,
    /// Game code (`.cas`): no ID, since game code names a module by its
    /// name, never its file.
    Code,
    /// A flow (`.cflow`): game code made by joining nodes. No ID, as code
    /// has none.
    Flow,
    /// A screen (`.cscreen`): no ID, since game code and levels name a
    /// screen by its name.
    Screen,
    /// A skeleton (`.cskeleton`): bones with pictures hung on them, put on
    /// entities by its ID.
    Skeleton,
    /// An effect (`.ceffect`): particles, put on entities by its ID.
    Effect,
    /// A moment (`.cmoment`): what makes a hit felt, played by name.
    Moment,
    /// A material (`.cmaterial`): how what's made of it looks, feels and
    /// sounds, worn by its ID and named by code.
    Material,
    /// A look (`.clook`): how a 3D level's picture is finished, chosen by its ID
    /// and named by code.
    Look,
    /// A page of states (`.cstates`): what a 3D model plays, and when it goes from
    /// one to another.
    States,
    /// A sound file (`.wav` or `.ogg`): one recording.
    Sound,
    /// A sound people make from recordings, or from a few numbers
    /// (`.csound`).
    MadeSound,
    /// The project's own file (`.cge`).
    Project,
    /// A font (`.ttf` or `.otf`) for screens' words: no ID, since a
    /// screen names a font by its name.
    Font,
    /// A language's lines (`.ctext`): no ID, since a language's lines are
    /// found by its code (`text/en.ctext`).
    Lines,
    /// A conversation (`.cconv`): no ID, since game code names a
    /// conversation by its name.
    Conversation,
    /// A sprite sheet (`.csheet`): a picture cut into named pieces, kept
    /// apart from it, shown wherever a picture with pieces can be.
    Sheet,
    /// A 3D model (`.glb`, `.gltf` or `.obj`): put on entities by its ID.
    Model,
    /// A file a 3D model needs beside it (`.bin`, `.mtl`, `.jpg`): no ID,
    /// since the model names it by its place.
    ModelPart,
    /// Anything else: listed, but without an ID.
    Other,
}

impl Kind {
    /// The kind of the file at `path`.
    pub(crate) fn of(path: &Path) -> Self {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "png" => Self::Picture,
            e if models::is_model(e) => Self::Model,
            "bin" | "mtl" | "jpg" | "jpeg" => Self::ModelPart,
            e if e == game::clips::EXTENSION => Self::Clips,
            e if e == game::tiles::EXTENSION => Self::TileMap,
            e if e == game::tables::EXTENSION => Self::Table,
            e if e == game::screens::EXTENSION => Self::Screen,
            e if e == game::skeletons::EXTENSION => Self::Skeleton,
            e if e == game::effects::EXTENSION => Self::Effect,
            e if e == game::moments::EXTENSION => Self::Moment,
            e if e == game::material_files::EXTENSION => Self::Material,
            e if e == game::look_files::EXTENSION => Self::Look,
            e if e == game::states3::EXTENSION => Self::States,
            "cas" => Self::Code,
            e if e == game::flow::EXTENSION => Self::Flow,
            "wav" | "ogg" => Self::Sound,
            e if e == sound::recipe::EXTENSION => Self::MadeSound,
            "ttf" | "otf" => Self::Font,
            e if e == game::lines::EXTENSION => Self::Lines,
            e if e == game::conversations::EXTENSION => Self::Conversation,
            e if e == crate::sheet::EXTENSION => Self::Sheet,
            e if e == crate::project::EXTENSION => Self::Project,
            e if e == crate::level_file::EXTENSION => Self::Level,
            e if e == crate::level_file::ENTITY_EXTENSION => Self::Entity,
            e if e == crate::level_file::SPRITE_EXTENSION => Self::Sprite,
            _ => Self::Other,
        }
    }

    /// Whether files of this kind have IDs.
    pub(crate) fn has_id(self) -> bool {
        matches!(
            self,
            Self::Picture
                | Self::Level
                | Self::Entity
                | Self::Sprite
                | Self::Clips
                | Self::TileMap
                | Self::Skeleton
                | Self::Effect
                | Self::Moment
                | Self::Material
                | Self::Look
                | Self::States
                | Self::Sound
                | Self::MadeSound
                | Self::Sheet
                | Self::Model
        )
    }

    /// Whether files of this kind are drawn as pictures: a picture, or a
    /// sprite sheet (drawn from its picture).
    pub(crate) fn is_picture(self) -> bool {
        matches!(self, Self::Picture | Self::Sheet)
    }

    /// Whether files of this kind are saved entities, placed in levels as
    /// linked copies: an entity or a sprite.
    pub(crate) fn is_entity(self) -> bool {
        matches!(self, Self::Entity | Self::Sprite)
    }

    /// Whether files of this kind are game code, put on entities as
    /// components: a `.cas` file or a flow.
    pub(crate) fn is_code(self) -> bool {
        matches!(self, Self::Code | Self::Flow)
    }

    /// The kind as a word, under a tile.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Picture => "Picture",
            Self::Sheet => "Sprite sheet",
            Self::Level => "Level",
            Self::Entity => "Entity",
            Self::Sprite => "Sprite",
            Self::Clips => "Animations",
            Self::TileMap => "Tile map",
            Self::Table => "Table",
            Self::Code => "Code",
            Self::Flow => "Flow",
            Self::Screen => "Screen",
            Self::Skeleton => "Skeleton",
            Self::Effect => "Effect",
            Self::Moment => "Moment",
            Self::Material => "Material",
            Self::Look => "Look",
            Self::States => "Page of states",
            Self::Sound => "Sound file",
            Self::MadeSound => "Sound",
            Self::Project => "Project",
            Self::Font => "Font",
            Self::Lines => "Lines",
            Self::Conversation => "Conversation",
            Self::Model => "3D model",
            Self::ModelPart => "Part of a model",
            Self::Other => "File",
        }
    }
}

/// How a picture was cut into a grid: each cell's size, where the first
/// starts, and the gap between cells, in the picture's pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grid {
    pub(crate) cell: [u32; 2],
    #[serde(default)]
    pub(crate) offset: [u32; 2],
    #[serde(default)]
    pub(crate) gap: [u32; 2],
}

/// One piece cut from a picture: its name, and its place and size in the
/// picture's pixels.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Piece {
    pub(crate) name: String,
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

impl Piece {
    /// Its place and size: left, top, width, height.
    pub(crate) fn rect(&self) -> [u32; 4] {
        [self.x, self.y, self.w, self.h]
    }
}

/// One file or folder.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    /// Its place in the Library's folder, with `/` between folders.
    pub(crate) path: String,
    pub(crate) kind: Kind,
    /// Its ID, for the kinds that have one.
    pub(crate) id: Option<AssetId>,
    /// Its size and when it last changed, to notice a change.
    pub(crate) size: u64,
    pub(crate) modified: Option<SystemTime>,
    /// For a picture cut into pieces: how it was cut, and its pieces.
    pub(crate) grid: Option<Grid>,
    pub(crate) pieces: Vec<Piece>,
    /// For a sprite sheet: the picture it cuts, by its ID.
    pub(crate) sheet_of: Option<AssetId>,
    /// For a sprite sheet: its looks, each its name and its picture.
    pub(crate) looks: Vec<game::clips::ClipLook>,
    /// For a model: how every one of it is, if that's not as its file has it.
    pub(crate) model: Option<Arc<ModelIs>>,
    /// For a picture with a `.rip` file beside it (`rip.rs`): that file's
    /// size and when it last changed.
    pub(crate) rip: Option<(u64, Option<SystemTime>)>,
}

impl Entry {
    /// The file at `path` with nothing known of it but its kind.
    #[cfg(test)]
    pub(crate) fn named(path: &str) -> Self {
        Ship {
            path: path.to_string(),
            id: None,
            pieces: Vec::new(),
            sheet_of: None,
            looks: Vec::new(),
            model: None,
        }
        .entry()
    }

    /// Its name, without the folders above it.
    pub(crate) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Its name without its extension.
    pub(crate) fn stem(&self) -> &str {
        let name = self.name();
        match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() && self.kind != Kind::Folder => stem,
            _ => name,
        }
    }

    /// The folder it's in: empty for the top.
    pub(crate) fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }
}

/// What a look at the folder found had changed since the last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) added: Vec<String>,
    pub(crate) removed: Vec<String>,
    /// Files whose content changed: their IDs.
    pub(crate) changed: Vec<AssetId>,
    /// Files renamed or moved, from and to, keeping their IDs.
    pub(crate) moved: Vec<(String, String)>,
    /// Files with no ID (code, tables) whose content changed: their paths.
    pub(crate) edited: Vec<String>,
}

impl Changes {
    /// Whether nothing changed.
    pub(crate) fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.changed.is_empty()
            && self.moved.is_empty()
            && self.edited.is_empty()
    }
}

/// A sidecar's content.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Sidecar {
    id: String,
    #[serde(default)]
    hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grid: Option<Grid>,
    #[serde(default, rename = "piece", skip_serializing_if = "Vec::is_empty")]
    pieces: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<ModelIs>,
}

impl Sidecar {
    /// A new file's sidecar: its ID and hash, not cut.
    fn new(id: &AssetId, hash: String) -> Self {
        Self {
            id: id.as_str().to_string(),
            hash,
            grid: None,
            pieces: Vec::new(),
            model: None,
        }
    }
}

/// A file as a finished game's Library keeps it.
#[derive(Serialize, Deserialize)]
struct Ship {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pieces: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sheet_of: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    looks: Vec<game::clips::ClipLook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<ModelIs>,
}

impl Ship {
    fn of(entry: &Entry) -> Self {
        let id = |id: &Option<AssetId>| id.map(|id| id.as_str().to_string());
        Self {
            path: entry.path.clone(),
            id: id(&entry.id),
            pieces: entry.pieces.clone(),
            sheet_of: id(&entry.sheet_of),
            looks: entry.looks.clone(),
            model: entry.model.as_deref().cloned(),
        }
    }

    fn entry(self) -> Entry {
        let id = |id: Option<String>| id.and_then(|id| AssetId::parse(&id));
        Entry {
            kind: Kind::of(Path::new(&self.path)),
            path: self.path,
            id: id(self.id),
            size: 0,
            modified: None,
            grid: None,
            pieces: self.pieces,
            sheet_of: id(self.sheet_of),
            looks: self.looks,
            model: self.model.map(Arc::new),
            rip: None,
        }
    }
}

/// Everything in one folder, by path and by ID.
#[derive(Debug)]
pub(crate) struct Library {
    root: PathBuf,
    entries: Vec<Entry>,
    by_id: rustc_hash::FxHashMap<AssetId, usize>,
    /// The pieces' boxes by name, of the pictures with more than a few.
    boxes: rustc_hash::FxHashMap<AssetId, Boxes>,
    /// Goes up by one each time something changes.
    revision: u64,
    /// Each sidecar as last read, by its path, with its size and time of
    /// change then: a sidecar is read again only once either changes, so
    /// looking at a big folder again costs little.
    sidecars: HashMap<String, SidecarRead>,
    /// A short sum of the files found last time (their paths, sizes and
    /// times of change): when a new look sums the same, nothing changed.
    last_walk: u64,
}

/// What a look over a folder found: every file and folder under it, as
/// entries without IDs. Made by [`Library::walk_folder`], which can run on
/// a thread of its own, and taken in by [`Library::take_in`].
pub(crate) struct Walk {
    root: PathBuf,
    found: Vec<Entry>,
    /// The Library's revision when the look began: a look begun before a
    /// change made here (a file made, a picture cut) is out of date.
    since: u64,
}

/// A picture's pieces' boxes, by their names.
type Boxes = rustc_hash::FxHashMap<String, [u32; 4]>;

/// The most pieces a picture has that one's looked for among one by one.
const A_FEW: usize = 8;

/// The boxes of the pieces of those of `entries` with more than a few.
fn boxes_of(entries: &[Entry]) -> rustc_hash::FxHashMap<AssetId, Boxes> {
    let many = entries.iter().filter(|e| e.pieces.len() > A_FEW);
    many.filter_map(|e| {
        // The first of two by one name counts.
        let boxes = e.pieces.iter().rev().map(|p| (p.name.clone(), p.rect()));
        Some((e.id?, boxes.collect()))
    })
    .collect()
}

/// A sidecar as read, and the size and time of change it had then.
type SidecarRead = (u64, Option<SystemTime>, Option<Sidecar>);

impl Library {
    /// The Library of the folder at `root`, looked at once.
    pub(crate) fn open(root: &Path) -> Self {
        let mut library = Self {
            root: root.to_path_buf(),
            entries: Vec::new(),
            by_id: rustc_hash::FxHashMap::default(),
            boxes: rustc_hash::FxHashMap::default(),
            revision: 0,
            sidecars: HashMap::new(),
            last_walk: 0,
        };
        library.rescan();
        library
    }

    /// The Library of a finished game whose files are as if in `root`, from
    /// what [`Library::to_ship`] wrote of it.
    pub(crate) fn shipped(root: &Path, written: &[u8]) -> Result<Self, String> {
        let entries: Vec<Ship> =
            serde_json::from_slice(written).map_err(|e| format!("its files are damaged ({e})"))?;
        let entries: Vec<Entry> = entries.into_iter().map(Ship::entry).collect();
        let by_id = entries
            .iter()
            .enumerate()
            .filter_map(|(n, e)| Some((e.id?, n)))
            .collect();
        Ok(Self {
            root: root.to_path_buf(),
            boxes: boxes_of(&entries),
            entries,
            by_id,
            revision: 1,
            sidecars: HashMap::new(),
            last_walk: 0,
        })
    }

    /// What a finished game with the files `shipped` keeps of this Library.
    pub(crate) fn to_ship(&self, shipped: &[&Entry]) -> Vec<u8> {
        let entries: Vec<Ship> = shipped.iter().map(|e| Ship::of(e)).collect();
        serde_json::to_vec(&entries).unwrap_or_default()
    }

    /// The folder it shows.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Every file and folder: folders first, then by name, each folder's
    /// contents after it.
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Goes up whenever something changes.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// The entry with `id`.
    pub(crate) fn get(&self, id: &AssetId) -> Option<&Entry> {
        self.by_id.get(id).and_then(|n| self.entries.get(*n))
    }

    /// The entry at `path`.
    pub(crate) fn at(&self, path: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.path == path)
    }

    /// Where on disk `entry` is.
    pub(crate) fn full_path(&self, entry: &Entry) -> PathBuf {
        let mut full = self.root.clone();
        for part in entry.path.split('/') {
            full.push(part);
        }
        full
    }

    /// Where on disk `entry`'s pixels are: its own file, or a sprite
    /// sheet's picture's.
    pub(crate) fn pixels_path(&self, entry: &Entry) -> PathBuf {
        match entry.sheet_of.and_then(|id| self.get(&id)) {
            Some(picture) if entry.kind == Kind::Sheet => self.full_path(picture),
            _ => self.full_path(entry),
        }
    }

    /// The `.rip` file beside the picture `entry`, if it has one.
    fn rip_path(&self, entry: &Entry) -> Option<PathBuf> {
        entry.rip?;
        Some(self.full_path(entry).with_extension(crate::rip::EXTENSION))
    }

    /// When `entry`'s pixels last changed: its own file's, or a sprite
    /// sheet's picture's.
    pub(crate) fn pixels_modified(&self, entry: &Entry) -> Option<SystemTime> {
        match entry.sheet_of.and_then(|id| self.get(&id)) {
            Some(picture) if entry.kind == Kind::Sheet => picture.modified,
            _ => entry.modified,
        }
    }

    /// What's directly in `folder` (empty for the top): folders first,
    /// then by name.
    pub(crate) fn inside<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.entries.iter().filter(move |e| e.folder() == folder)
    }

    /// The pictures, by name, each with its ID.
    pub(crate) fn pictures(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|e| e.kind.is_picture() && e.id.is_some())
    }

    /// The clips files, by name, each with its ID.
    pub(crate) fn clips_files(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|e| e.kind == Kind::Clips && e.id.is_some())
    }

    /// The data tables (`.ctable` files), in the Library's order.
    pub(crate) fn table_files(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.kind == Kind::Table)
    }

    /// Looks at the folder again: what's new, gone, changed or moved since
    /// the last look. Sidecars are made for new files of the kinds with
    /// IDs, and follow files renamed outside.
    pub(crate) fn rescan(&mut self) -> Changes {
        let found = walk(&self.root);
        self.take_in_found(found)
    }

    /// Looks over the folder at `root`: the slow part of looking again,
    /// reading only the folders, never sidecars, so it can run on a thread
    /// of its own while the editor keeps drawing.
    pub(crate) fn walk_folder(root: &Path, since: u64) -> Walk {
        Walk {
            root: root.to_path_buf(),
            found: walk(root),
            since,
        }
    }

    /// Takes in what a look over the folder found, if it's of this
    /// Library's folder, began after the last change made here (`since`,
    /// the revision then), and anything changed since the last look;
    /// nothing otherwise, so a look that began before a file was made here
    /// never takes it away again. What changed is given back.
    pub(crate) fn take_in(&mut self, walk: Walk) -> Changes {
        if walk.root != self.root
            || walk.since != self.revision
            || sum_of(&walk.found) == self.last_walk
        {
            return Changes::default();
        }
        self.take_in_found(walk.found)
    }

    fn take_in_found(&mut self, found: Vec<Entry>) -> Changes {
        self.last_walk = sum_of(&found);
        // Sidecars read before, kept while their size and time of change
        // are the same; those gone are forgotten.
        let mut cache = std::mem::take(&mut self.sidecars);
        let stamps: HashMap<String, (u64, Option<SystemTime>)> = found
            .iter()
            .filter(|f| is_sidecar(&f.path))
            .map(|f| (f.path.clone(), (f.size, f.modified)))
            .collect();
        cache.retain(|path, (size, when, _)| stamps.get(path) == Some(&(*size, *when)));
        let root = self.root.clone();
        let mut sidecar_at = |path: &str| -> Option<Sidecar> {
            let (size, when) = *stamps.get(path)?;
            cache
                .entry(path.to_string())
                .or_insert_with(|| (size, when, read_sidecar(&root.join(path))))
                .2
                .clone()
        };
        let old = std::mem::take(&mut self.entries);
        let before: HashMap<&AssetId, &Entry> = old
            .iter()
            .filter_map(|e| Some((e.id.as_ref()?, e)))
            .collect();
        let before_paths: HashSet<&str> = old.iter().map(|e| e.path.as_str()).collect();
        let sidecars: HashSet<String> = found
            .iter()
            .filter(|f| is_sidecar(&f.path))
            .map(|f| f.path.clone())
            .collect();
        let mut found = found;
        rips_to_pictures(&mut found);
        let mut entries: Vec<Entry> = Vec::new();
        let mut taken: HashSet<AssetId> = HashSet::new();
        let mut owners: HashMap<AssetId, String> = HashMap::new();
        let mut without: Vec<usize> = Vec::new();
        for file in found.into_iter().filter(|f| !is_sidecar(&f.path)) {
            let mut entry = file;
            if entry.kind.has_id() {
                let sidecar_path = format!("{}.{SIDECAR}", entry.path);
                let read = sidecar_at(&sidecar_path);
                if let Some(sidecar) = &read {
                    entry.grid = sidecar.grid;
                    entry.pieces.clone_from(&sidecar.pieces);
                    entry.model = sidecar.model.clone().map(Arc::new);
                }
                match read.and_then(|s| AssetId::parse(&s.id)) {
                    Some(id) if !taken.contains(&id) => {
                        taken.insert(id);
                        owners.insert(id, entry.path.clone());
                        entry.id = Some(id);
                    }
                    Some(id) => {
                        // A copy brought its sidecar: whoever had the ID
                        // before keeps it.
                        let known_here = before.get(&id).is_some_and(|b| b.path == entry.path);
                        if known_here
                            && let Some(other) = owners.get(&id).cloned()
                            && let Some(n) = entries.iter().position(|e| e.path == other)
                        {
                            entries[n].id = None;
                            without.push(n);
                            owners.insert(id, entry.path.clone());
                            entry.id = Some(id);
                        } else {
                            without.push(entries.len());
                        }
                    }
                    None => without.push(entries.len()),
                }
            }
            entries.push(entry);
        }
        // Sidecars left without their file: the files may have moved.
        let files: HashSet<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        let mut orphans: Vec<(String, Sidecar)> = sidecars
            .iter()
            .filter(|s| !files.contains(s.trim_end_matches(&format!(".{SIDECAR}"))))
            .filter_map(|s| Some((s.clone(), sidecar_at(s)?)))
            .filter(|(_, sidecar)| {
                AssetId::parse(&sidecar.id).is_some_and(|id| !taken.contains(&id))
            })
            .collect();
        drop(files);
        self.sidecars = cache;
        let mut moved = Vec::new();
        for n in without {
            let Some(entry) = entries.get(n).cloned() else {
                continue;
            };
            let full = self.full_path(&entry);
            let hash = hash_of(&full);
            let found = hash.as_ref().and_then(|hash| {
                orphans
                    .iter()
                    .position(|(_, s)| !s.hash.is_empty() && s.hash == *hash)
            });
            let mut cut = (None, Vec::new(), entry.model.clone());
            let id = match found {
                Some(o) => {
                    let (old_sidecar, sidecar) = orphans.remove(o);
                    let model = sidecar.model.clone().map(Arc::new);
                    cut = (sidecar.grid, sidecar.pieces.clone(), model);
                    let id =
                        AssetId::parse(&sidecar.id).unwrap_or_else(|| AssetId::new(&full, &taken));
                    let new_sidecar = format!("{}.{SIDECAR}", entry.path);
                    let _ =
                        std::fs::rename(self.root.join(&old_sidecar), self.root.join(&new_sidecar));
                    let from = old_sidecar
                        .trim_end_matches(&format!(".{SIDECAR}"))
                        .to_string();
                    moved.push((from, entry.path.clone()));
                    id
                }
                None => {
                    let id = AssetId::new(&full, &taken);
                    write_sidecar(
                        &self.root.join(format!("{}.{SIDECAR}", entry.path)),
                        &Sidecar {
                            model: entry.model.as_deref().cloned(),
                            ..Sidecar::new(&id, hash.unwrap_or_default())
                        },
                    );
                    id
                }
            };
            taken.insert(id);
            if let Some(entry) = entries.get_mut(n) {
                entry.id = Some(id);
                (entry.grid, entry.pieces, entry.model) = cut;
            }
        }
        sort(&mut entries);
        // A sheet's pieces are in its file, and it's drawn from its
        // picture.
        for entry in entries.iter_mut().filter(|e| e.kind == Kind::Sheet) {
            let mut full = self.root.clone();
            full.extend(entry.path.split('/'));
            let sheet = crate::files::read_text(&full, crate::sheet::MAX_BYTES)
                .ok()
                .and_then(|text| crate::sheet::read(&text).ok());
            if let Some(sheet) = sheet {
                entry.sheet_of = AssetId::parse(&sheet.picture);
                entry.grid = if sheet.by_hand { None } else { sheet.grid };
                entry.pieces = sheet.pieces;
                entry.looks = sheet.looks;
            }
        }
        let without_id: HashMap<&str, &Entry> = old
            .iter()
            .filter(|e| e.id.is_none())
            .map(|e| (e.path.as_str(), e))
            .collect();
        let mut changes = Changes {
            moved,
            ..Changes::default()
        };
        for entry in &entries {
            match entry.id.as_ref().and_then(|id| before.get(id)) {
                Some(was) => {
                    if was.path != entry.path
                        && !changes.moved.iter().any(|(_, to)| *to == entry.path)
                    {
                        changes.moved.push((was.path.clone(), entry.path.clone()));
                    }
                    let same = was.size == entry.size && was.modified == entry.modified;
                    if (!same || was.rip != entry.rip || was.model != entry.model)
                        && let Some(id) = &entry.id
                    {
                        changes.changed.push(*id);
                    }
                    if !same {
                        self.refresh_hash(entry);
                    }
                }
                None if !before_paths.contains(entry.path.as_str()) => {
                    changes.added.push(entry.path.clone())
                }
                // A file with no ID (code, a table) is found by its path.
                None => {
                    if let Some(was) = without_id.get(entry.path.as_str())
                        && (was.size != entry.size || was.modified != entry.modified)
                    {
                        changes.edited.push(entry.path.clone());
                    }
                }
            }
        }
        let now: HashSet<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        for path in &before_paths {
            let moved_away = changes.moved.iter().any(|(from, _)| from == path);
            if !now.contains(*path) && !moved_away {
                changes.removed.push((*path).to_string());
            }
        }
        changes.removed.sort();
        // A changed picture changes the sheets that cut it.
        let sheets_changed: Vec<AssetId> = entries
            .iter()
            .filter(|e| e.sheet_of.is_some_and(|p| changes.changed.contains(&p)))
            .filter_map(|e| e.id)
            .filter(|id| !changes.changed.contains(id))
            .collect();
        changes.changed.extend(sheets_changed);
        self.by_id = entries
            .iter()
            .enumerate()
            .filter_map(|(n, e)| Some((e.id?, n)))
            .collect();
        self.entries = entries;
        if !changes.is_empty() {
            self.boxes = boxes_of(&self.entries);
            self.revision += 1;
        }
        changes
    }

    /// Writes `entry`'s content hash into its sidecar again, after its
    /// content changed, so a later rename outside still finds it.
    fn refresh_hash(&self, entry: &Entry) {
        let Some(id) = &entry.id else {
            return;
        };
        if let Some(hash) = hash_of(&self.full_path(entry)) {
            write_sidecar(
                &self.root.join(format!("{}.{SIDECAR}", entry.path)),
                &Sidecar {
                    hash,
                    grid: entry.grid,
                    pieces: entry.pieces.clone(),
                    model: entry.model.as_deref().cloned(),
                    ..Sidecar::new(id, String::new())
                },
            );
        }
    }

    /// The pieces the picture with `id` is cut into: none if it isn't.
    pub(crate) fn pieces_of(&self, id: &AssetId) -> &[Piece] {
        self.get(id).map_or(&[], |e| e.pieces.as_slice())
    }

    /// The box of the piece called `name` of the picture with `id`: quick
    /// however many it has.
    pub(crate) fn piece_box(&self, id: &AssetId, name: &str) -> Option<[u32; 4]> {
        match self.boxes.get(id) {
            Some(boxes) => boxes.get(name).copied(),
            None => {
                let pieces = self.pieces_of(id);
                pieces.iter().find(|p| p.name == name).map(Piece::rect)
            }
        }
    }

    /// Keeps how the picture at `path` is cut, `grid` and its `pieces`, in
    /// its sidecar, as pictures were cut before sprite sheets. Refuses
    /// what [`pieces_trouble`] does.
    #[cfg(test)]
    pub(crate) fn set_cut(
        &mut self,
        path: &str,
        grid: Option<Grid>,
        pieces: Vec<Piece>,
    ) -> Result<(), String> {
        if let Some(why) = pieces_trouble(&pieces) {
            return Err(why);
        }
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        let id = entry.id.ok_or("it isn't a picture Cascade knows")?;
        let sidecar_path = self.root.join(format!("{path}.{SIDECAR}"));
        let hash = read_sidecar(&sidecar_path)
            .map(|s| s.hash)
            .or_else(|| hash_of(&self.full_path(&entry)))
            .unwrap_or_default();
        let sidecar = Sidecar {
            grid,
            pieces,
            ..Sidecar::new(&id, hash)
        };
        self.sidecars.remove(&format!("{path}.{SIDECAR}"));
        if !write_sidecar(&sidecar_path, &sidecar) {
            return Err("its sidecar couldn't be written".to_string());
        }
        if let Some(n) = self.by_id.get(&id).copied()
            && let Some(entry) = self.entries.get_mut(n)
        {
            entry.grid = sidecar.grid;
            entry.pieces = sidecar.pieces;
        }
        self.boxes = boxes_of(&self.entries);
        self.revision += 1;
        Ok(())
    }

    /// Keeps how every one of the model at `path` is, beside its file.
    pub(crate) fn set_model(&mut self, path: &str, is: &ModelIs) -> Result<(), String> {
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        let id = entry.id.ok_or("it isn't a model Cascade knows")?;
        let place = format!("{path}.{SIDECAR}");
        let full = self.root.join(&place);
        let before = read_sidecar(&full);
        let before = before.unwrap_or_else(|| Sidecar::new(&id, String::new()));
        let model = (*is != ModelIs::default()).then(|| is.clone());
        self.sidecars.remove(&place);
        let sidecar = Sidecar { model, ..before };
        if !write_sidecar(&full, &sidecar) {
            return Err("the file beside it couldn't be written".to_string());
        }
        if let Some(n) = self.by_id.get(&id).copied()
            && let Some(entry) = self.entries.get_mut(n)
        {
            entry.model = sidecar.model.map(Arc::new);
        }
        self.revision += 1;
        Ok(())
    }

    /// Renames the file or folder at `path` to `name` in the same folder,
    /// taking its sidecar along. Refuses a name that's empty, has a folder
    /// in it, or is taken.
    pub(crate) fn rename(&mut self, path: &str, name: &str) -> Result<String, String> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(format!("\"{name}\" can't be a file's name"));
        }
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        let to = if entry.folder().is_empty() {
            name.to_string()
        } else {
            format!("{}/{name}", entry.folder())
        };
        if self.at(&to).is_some() || self.root.join(&to).exists() {
            return Err(format!("{name} is there already"));
        }
        let from_full = self.full_path(&entry);
        let to_full = self.root.join(&to);
        std::fs::rename(&from_full, &to_full).map_err(|e| e.to_string())?;
        if entry.kind.has_id() {
            let _ = std::fs::rename(
                self.root.join(format!("{path}.{SIDECAR}")),
                self.root.join(format!("{to}.{SIDECAR}")),
            );
        }
        if let (Some(from), Some(to)) = (self.rip_path(&entry), rip_beside(&self.root, &to)) {
            let _ = std::fs::rename(from, to);
        }
        self.rescan();
        Ok(to)
    }

    /// Copies the file at `path` beside it, as `stem 2.ext` (or the next
    /// number free), without its sidecar so the copy is its own asset. The
    /// copy's place, or why it can't be made (a folder isn't copied).
    pub(crate) fn duplicate(&mut self, path: &str) -> Result<String, String> {
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        if entry.kind == Kind::Folder {
            return Err("a folder can't be copied here".to_string());
        }
        let name = entry.name();
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
            _ => (name, String::new()),
        };
        let place = |n: u32| {
            let name = format!("{stem} {n}{extension}");
            if entry.folder().is_empty() {
                name
            } else {
                format!("{}/{name}", entry.folder())
            }
        };
        let to = (2..10_000)
            .map(place)
            .find(|to| self.at(to).is_none() && !self.root.join(to).exists())
            .ok_or("no free name was found")?;
        std::fs::copy(self.full_path(&entry), self.root.join(&to)).map_err(|e| e.to_string())?;
        if let (Some(from), Some(to)) = (self.rip_path(&entry), rip_beside(&self.root, &to)) {
            let _ = std::fs::copy(from, to);
        }
        self.rescan();
        Ok(to)
    }

    /// Moves the file or folder at `path` into the folder `into` (empty
    /// for the top), its sidecar with it. Its new place, or why it can't
    /// move: already there, a folder into itself, or a name taken.
    pub(crate) fn move_into(&mut self, path: &str, into: &str) -> Result<String, String> {
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        if entry.folder() == into {
            return Ok(path.to_string());
        }
        if !into.is_empty() && self.at(into).is_none_or(|e| e.kind != Kind::Folder) {
            return Err("that isn't a folder".to_string());
        }
        if entry.kind == Kind::Folder && (into == path || into.starts_with(&format!("{path}/"))) {
            return Err("a folder can't go inside itself".to_string());
        }
        let to = if into.is_empty() {
            entry.name().to_string()
        } else {
            format!("{into}/{}", entry.name())
        };
        if self.at(&to).is_some() || self.root.join(&to).exists() {
            return Err(format!("{} is there already", entry.name()));
        }
        std::fs::rename(self.full_path(&entry), self.root.join(&to)).map_err(|e| e.to_string())?;
        if entry.kind.has_id() {
            let _ = std::fs::rename(
                self.root.join(format!("{path}.{SIDECAR}")),
                self.root.join(format!("{to}.{SIDECAR}")),
            );
        }
        if let (Some(from), Some(to)) = (self.rip_path(&entry), rip_beside(&self.root, &to)) {
            let _ = std::fs::rename(from, to);
        }
        self.rescan();
        Ok(to)
    }

    /// Makes a folder called `name` inside `into` (empty for the top),
    /// refused if something of that name is there already. Its place.
    /// Where the small file beside `entry`'s is, with its ID and its settings.
    pub(crate) fn beside(&self, entry: &Entry) -> PathBuf {
        self.root.join(format!("{}.{SIDECAR}", entry.path))
    }

    pub(crate) fn new_folder(&mut self, into: &str, name: &str) -> Result<String, String> {
        let path = if into.is_empty() {
            name.to_string()
        } else {
            format!("{into}/{name}")
        };
        if self.root.join(&path).exists() {
            return Err(format!("there's already {name} here"));
        }
        std::fs::create_dir(self.root.join(&path)).map_err(|e| e.to_string())?;
        self.rescan();
        Ok(path)
    }

    /// Moves the file or folder at `path` to the system's Recycle Bin,
    /// its sidecar with it, so it can be brought back from there.
    pub(crate) fn delete(&mut self, path: &str) -> Result<(), String> {
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        let mut items = vec![self.full_path(&entry)];
        let sidecar = self.root.join(format!("{path}.{SIDECAR}"));
        if entry.kind.has_id() && sidecar.exists() {
            items.push(sidecar);
        }
        items.extend(self.rip_path(&entry));
        trash::delete_all(&items).map_err(|e| format!("it couldn't go to the Recycle Bin: {e}"))?;
        self.rescan();
        Ok(())
    }
}

/// Whether `name` works as a file's name on every system.
pub(crate) fn valid_name(name: &str) -> bool {
    const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    !name.is_empty()
        && name.len() <= 200
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.ends_with(' ')
        && !name.chars().any(|c| {
            matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()
        })
        && !RESERVED.iter().any(|r| {
            name.split('.')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(r))
        })
        && !name.to_lowercase().ends_with(&format!(".{SIDECAR}"))
}

fn is_sidecar(path: &str) -> bool {
    path.ends_with(&format!(".{SIDECAR}"))
}

/// Where the picture at `path` under `root` keeps its `.rip` file, if it's
/// a picture and nothing is there yet.
fn rip_beside(root: &Path, path: &str) -> Option<PathBuf> {
    let full = root.join(path);
    let to = full.with_extension(crate::rip::EXTENSION);
    (Kind::of(&full) == Kind::Picture && !to.exists()).then_some(to)
}

/// Takes each `.rip` file with a picture beside it out of `found`, noting it
/// on its picture instead: it goes wherever the picture goes.
fn rips_to_pictures(found: &mut Vec<Entry>) {
    let ending = format!(".{}", crate::rip::EXTENSION);
    let rips: HashMap<String, (u64, Option<SystemTime>)> = found
        .iter()
        .filter(|e| e.kind == Kind::Other)
        .filter_map(|e| {
            Some((
                e.path.strip_suffix(&ending)?.to_string(),
                (e.size, e.modified),
            ))
        })
        .collect();
    if rips.is_empty() {
        return;
    }
    for entry in found.iter_mut().filter(|e| e.kind == Kind::Picture) {
        if let Some((stem, _)) = entry.path.rsplit_once('.') {
            entry.rip = rips.get(stem).copied();
        }
    }
    let with: HashSet<String> = found
        .iter()
        .filter(|e| e.rip.is_some())
        .filter_map(|e| Some(format!("{}{ending}", e.path.rsplit_once('.')?.0)))
        .collect();
    found.retain(|e| !with.contains(&e.path));
}

/// Folders first, then names, ignoring case.
fn sort(entries: &mut [Entry]) {
    entries.sort_by_cached_key(|e| {
        (
            e.folder().to_lowercase(),
            e.kind != Kind::Folder,
            e.name().to_lowercase(),
        )
    });
}

/// A short sum of what a look found: each entry's path, size and time of
/// change. Two looks that sum the same found the same.
fn sum_of(found: &[Entry]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for entry in found {
        (&entry.path, entry.size, entry.modified).hash(&mut hasher);
    }
    hasher.finish()
}

/// A file whose folder isn't in the Library: where finished games are.
pub(crate) const LEFT_OUT: &str = ".not-in-library";

/// Every file and folder under `root`, as entries without IDs, at most
/// [`MOST_ENTRIES`], leaving out names starting with a dot and anything
/// that isn't an ordinary file or folder (links among them).
fn walk(root: &Path) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut folders = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((folder, prefix, depth)) = folders.pop() {
        let Ok(list) = std::fs::read_dir(&folder) else {
            continue;
        };
        for item in list.flatten() {
            if found.len() >= MOST_ENTRIES {
                return found;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.contains('/') {
                continue;
            }
            let Ok(kind) = item.file_type() else {
                continue;
            };
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if kind.is_dir() {
                if item.path().join(LEFT_OUT).is_file() {
                    continue;
                }
                if depth < DEEPEST {
                    folders.push((item.path(), path.clone(), depth + 1));
                }
                found.push(Entry {
                    path,
                    kind: Kind::Folder,
                    id: None,
                    size: 0,
                    modified: None,
                    grid: None,
                    pieces: Vec::new(),
                    sheet_of: None,
                    looks: Vec::new(),
                    model: None,
                    rip: None,
                });
            } else if kind.is_file() {
                let meta = item.metadata().ok();
                found.push(Entry {
                    kind: Kind::of(Path::new(&name)),
                    path,
                    id: None,
                    size: meta.as_ref().map_or(0, |m| m.len()),
                    modified: meta.and_then(|m| m.modified().ok()),
                    grid: None,
                    pieces: Vec::new(),
                    sheet_of: None,
                    looks: Vec::new(),
                    model: None,
                    rip: None,
                });
            }
        }
    }
    found
}

/// What's wrong with `pieces`, if anything: more than [`MOST_PIECES`], two
/// with the same name, or a name that's empty or too long.
pub(crate) fn pieces_trouble(pieces: &[Piece]) -> Option<String> {
    if pieces.len() > MOST_PIECES {
        return Some(format!("a picture can have at most {MOST_PIECES} pieces"));
    }
    let mut names = HashSet::new();
    for piece in pieces {
        if piece.name.trim().is_empty() || piece.name.len() > PIECE_NAME_MAX {
            return Some("a piece's name must be 1 to 100 letters long".to_string());
        }
        if !names.insert(piece.name.as_str()) {
            return Some(format!("two pieces are called {}", piece.name));
        }
    }
    None
}

/// The sidecar at `path`, if it reads as one.
fn read_sidecar(path: &Path) -> Option<Sidecar> {
    let text = crate::files::read_text(path, SIDECAR_MAX).ok()?;
    read_sidecar_text(&text)
}

/// A sidecar's text read, if it is one.
fn read_sidecar_text(text: &str) -> Option<Sidecar> {
    if text.len() > SIDECAR_MAX {
        return None;
    }
    let mut sidecar: Sidecar = toml::from_str(text).ok()?;
    AssetId::parse(&sidecar.id)?;
    // Pieces past the most, or with no size, are left out.
    if let Some(is) = &mut sidecar.model {
        is.tidy();
    }
    sidecar.pieces.truncate(MOST_PIECES);
    sidecar
        .pieces
        .retain(|p| p.w > 0 && p.h > 0 && !p.name.is_empty() && p.name.len() <= PIECE_NAME_MAX);
    Some(sidecar)
}

/// Writes `sidecar` to `path`: beside it first, then swapped in. Whether
/// it was written.
fn write_sidecar(path: &Path, sidecar: &Sidecar) -> bool {
    let Ok(text) = toml::to_string(sidecar) else {
        return false;
    };
    crate::files::write_whole(path, text).is_ok()
}

/// The hash of the file at `path`'s content, as hexadecimal; none for a
/// file too big or that can't be read.
fn hash_of(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > HASH_MAX {
        return None;
    }
    let mut hasher = Sha256::new();
    let mut reader = std::io::BufReader::new(file.take(HASH_MAX));
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
