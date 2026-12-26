//! Saved games: the level the game is in and everything
//! in it, as a file (`<name>.csave`, TOML) in the game's saves folder. It
//! holds the level's entities as a level file holds them (their places
//! and parts, as they are now), and every module on each entity as Cas
//! keeps one ([`cas::host::Snapshot`]): its state's option and every
//! field. A field holding an entity is saved as that entity; one holding
//! another module as `nothing`, as Cas's own `Save` does. The code for the
//! whole game (single modules) is in it too, but for those the project
//! leaves out.

pub use cas::host::Snapshot;
use cas::host::Value;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A saved game's extension.
pub const EXTENSION: &str = "csave";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 7;
/// The most bytes a saved game may have.
pub const MAX_BYTES: usize = 64 << 20;
/// The longest a save's name may be.
pub const LONGEST_NAME: usize = 64;

/// The longest what a save says about itself may be, in letters.
pub const LONGEST_ABOUT: usize = 500;
/// How much of a save's start is read for it, in bytes: more than the longest
/// takes, each letter written the longest way.
const ABOUT_WITHIN: u64 = 8 << 10;

/// A save's picture's extension, beside its file.
pub const PICTURE_EXTENSION: &str = "png";

/// Why a saved game can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveError(pub String);

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SaveError {}

/// A saved game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSave {
    /// The file's format.
    pub format: u32,
    /// What the game said is in it, for a list of saves (`World.savedAbout`):
    /// near the start, to be read without the rest.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// The level it was in, by name.
    pub level: String,
    /// The level's entities, as a level file's text.
    pub world: String,
    /// Where the camera was as the level started, if it had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_start: Option<[f32; 2]>,
    /// The colour the whole picture was tinted with (`World.setLight`).
    #[serde(default = "white", skip_serializing_if = "is_white")]
    pub light: [f32; 3],
    /// The look everything was shown in (`World.setLook`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// The modules on its entities: each entity by its place in `world`'s
    /// file, with the modules on it in the order they were put on.
    #[serde(default)]
    pub modules: Vec<SavedEntity>,
    /// The code for the whole game: its single modules, each as it was, but
    /// for its fields holding other modules.
    #[serde(default, rename = "single", skip_serializing_if = "Vec::is_empty")]
    pub singles: Vec<SavedModule>,
    /// The levels left by `World.visit`, each as it was.
    #[serde(default, rename = "left", skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<KeptLevel>,
}

/// A level left to be come back to, as it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptLevel {
    /// Which, by name.
    pub level: String,
    /// Its entities, as a level file's text: whoever left is still among
    /// them, holding their place until they come back.
    pub world: String,
    /// How long it had been left when it was kept or saved, in seconds.
    #[serde(default, skip_serializing_if = "is_none_at_all")]
    pub away: f64,
    /// Where its camera was as it started, if it had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_start: Option<[f32; 2]>,
    /// The modules on its entities, as [`GameSave::modules`], but for those
    /// of whoever left.
    #[serde(default)]
    pub modules: Vec<SavedEntity>,
}

fn is_none_at_all(seconds: &f64) -> bool {
    *seconds == 0.0
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

fn is_white(light: &[f32; 3]) -> bool {
    *light == white()
}

/// The modules on one saved entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedEntity {
    /// Its place in the level file's entities, counting from 0.
    pub entity: usize,
    /// Its modules.
    pub modules: Vec<SavedModule>,
}

/// One module as saved: Cas's [`Snapshot`], as plain data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedModule {
    /// Its module's name.
    pub module: String,
    /// Its state's option, if it has a state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<Saved>,
    /// Its fields, by name.
    #[serde(default)]
    pub fields: Vec<(String, Saved)>,
    /// Its parts, by their fields' names.
    #[serde(default)]
    pub parts: Vec<(String, SavedModule)>,
}

/// A value as saved: Cas's own, an entity by its number, any other module
/// held by reference as nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", content = "of", rename_all = "kebab-case")]
#[allow(missing_docs)] // Each is Cas's own value of that name.
pub enum Saved {
    Nothing,
    Int(i64),
    BigInt(String),
    Float(f64),
    Bool(bool),
    Text(String),
    Vector2([f64; 2]),
    Vector3([f64; 3]),
    Rotation([f64; 3]),
    Colour([f64; 4]),
    Option {
        state: String,
        option: String,
    },
    Data {
        name: String,
        values: Vec<(String, Saved)>,
    },
    Array(Vec<(Saved, Saved)>),
    Grid {
        width: usize,
        height: usize,
        squares: Vec<Saved>,
    },
    Blueprint(String),
    /// An entity, by its place in the level file's entities.
    Entity(usize),
}

impl Saved {
    /// `value` as saved, an entity's number in the level file given by
    /// `entity` (none for what isn't one saved with it).
    pub fn of(value: &Value, entity: &dyn Fn(&Value) -> Option<usize>) -> Self {
        match value {
            Value::Int(n) => Saved::Int(*n),
            Value::BigInt(digits) => Saved::BigInt(digits.clone()),
            Value::Float(x) => Saved::Float(*x),
            Value::Bool(b) => Saved::Bool(*b),
            Value::Text(t) => Saved::Text(t.clone()),
            Value::Vector2(v) => Saved::Vector2(*v),
            Value::Vector3(v) => Saved::Vector3(*v),
            Value::Rotation(v) => Saved::Rotation(*v),
            Value::Colour(c) => Saved::Colour(*c),
            Value::Option { state, option } => Saved::Option {
                state: state.clone(),
                option: option.clone(),
            },
            Value::Data { name, values } => Saved::Data {
                name: name.clone(),
                values: values
                    .iter()
                    .map(|(n, v)| (n.clone(), Saved::of(v, entity)))
                    .collect(),
            },
            Value::Array(items) => Saved::Array(
                items
                    .iter()
                    .map(|(k, v)| (Saved::of(k, entity), Saved::of(v, entity)))
                    .collect(),
            ),
            Value::Grid {
                width,
                height,
                squares,
            } => Saved::Grid {
                width: *width,
                height: *height,
                squares: squares.iter().map(|v| Saved::of(v, entity)).collect(),
            },
            Value::Blueprint(name) => Saved::Blueprint(name.clone()),
            Value::StandIn { .. } => entity(value).map_or(Saved::Nothing, Saved::Entity),
            Value::Nothing | Value::Module(_) | Value::Other { .. } => Saved::Nothing,
        }
    }

    /// The value as Cas's own, an entity by its number given by `entity`.
    pub fn value(&self, entity: &dyn Fn(usize) -> Value) -> Value {
        match self {
            Saved::Nothing => Value::Nothing,
            Saved::Int(n) => Value::Int(*n),
            Saved::BigInt(digits) => Value::BigInt(digits.clone()),
            Saved::Float(x) => Value::Float(*x),
            Saved::Bool(b) => Value::Bool(*b),
            Saved::Text(t) => Value::Text(t.clone()),
            Saved::Vector2(v) => Value::Vector2(*v),
            Saved::Vector3(v) => Value::Vector3(*v),
            Saved::Rotation(v) => Value::Rotation(*v),
            Saved::Colour(c) => Value::Colour(*c),
            Saved::Option { state, option } => Value::Option {
                state: state.clone(),
                option: option.clone(),
            },
            Saved::Data { name, values } => Value::Data {
                name: name.clone(),
                values: values
                    .iter()
                    .map(|(n, v)| (n.clone(), v.value(entity)))
                    .collect(),
            },
            Saved::Array(items) => Value::Array(
                items
                    .iter()
                    .map(|(k, v)| (k.value(entity), v.value(entity)))
                    .collect(),
            ),
            Saved::Grid {
                width,
                height,
                squares,
            } => Value::Grid {
                width: *width,
                height: *height,
                squares: squares.iter().map(|v| v.value(entity)).collect(),
            },
            Saved::Blueprint(name) => Value::Blueprint(name.clone()),
            Saved::Entity(n) => entity(*n),
        }
    }
}

/// Whether another module, or anything else that can't be saved, is held in
/// `value`, however deep.
fn holds_a_module(value: &Value) -> bool {
    match value {
        Value::Module(_) | Value::Other { .. } => true,
        Value::Array(items) => items
            .iter()
            .any(|(k, v)| holds_a_module(k) || holds_a_module(v)),
        Value::Grid { squares, .. } => squares.iter().any(holds_a_module),
        Value::Data { values, .. } => values.iter().any(|(_, v)| holds_a_module(v)),
        _ => false,
    }
}

/// `snapshot` without its fields that hold other modules: put back, those
/// stay as they are.
fn without_modules(mut snapshot: Snapshot) -> Snapshot {
    snapshot.fields.retain(|(_, value)| !holds_a_module(value));
    let parts = std::mem::take(&mut snapshot.parts).into_iter();
    snapshot.parts = parts.map(|(n, p)| (n, without_modules(p))).collect();
    snapshot
}

impl SavedModule {
    /// A single module as Cas keeps it, saved: it goes on being the one it
    /// is, so a field holding another module is left out, not emptied.
    pub fn of_single(snapshot: Snapshot, entity: &dyn Fn(&Value) -> Option<usize>) -> Self {
        Self::of(&without_modules(snapshot), entity)
    }

    /// A module as Cas keeps it, saved.
    pub fn of(snapshot: &Snapshot, entity: &dyn Fn(&Value) -> Option<usize>) -> Self {
        Self {
            module: snapshot.module.clone(),
            state: snapshot.state.as_ref().map(|v| Saved::of(v, entity)),
            fields: snapshot
                .fields
                .iter()
                .map(|(n, v)| (n.clone(), Saved::of(v, entity)))
                .collect(),
            parts: snapshot
                .parts
                .iter()
                .map(|(n, p)| (n.clone(), SavedModule::of(p, entity)))
                .collect(),
        }
    }

    /// The module as Cas keeps it, to put back.
    pub fn snapshot(&self, entity: &dyn Fn(usize) -> Value) -> Snapshot {
        Snapshot {
            module: self.module.clone(),
            state: self.state.as_ref().map(|v| v.value(entity)),
            fields: self
                .fields
                .iter()
                .map(|(n, v)| (n.clone(), v.value(entity)))
                .collect(),
            parts: self
                .parts
                .iter()
                .map(|(n, p)| (n.clone(), p.snapshot(entity)))
                .collect(),
        }
    }
}

/// Whether `name` will do as a save's name: a file's name on any system.
pub fn usable_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= LONGEST_NAME
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
}

/// The file the game saved as `name` is kept in, in `folder`.
pub fn file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.{EXTENSION}"))
}

/// The file its picture is kept in.
pub fn picture_file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.{PICTURE_EXTENSION}"))
}

/// The games saved in `folder`, by name, the latest first.
pub fn saved_in(folder: &Path) -> Vec<String> {
    let mut found: Vec<(SystemTime, String)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_string();
            let is_save = path.extension()?.to_str()? == EXTENSION && usable_name(&name);
            let when = entry.metadata().ok().filter(|m| is_save && m.is_file())?;
            Some((when.modified().ok()?, name))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, name)| name).collect()
}

/// When the game was saved as `name` in `folder`, in the computer's own
/// time zone, like `2026-05-31 14:05`: `None` when there's none.
pub fn saved_on(folder: &Path, name: &str) -> Option<String> {
    let when = std::fs::metadata(file(folder, name))
        .ok()?
        .modified()
        .ok()?;
    let when = jiff::Timestamp::try_from(when).ok()?;
    let local = when.to_zoned_datetime(jiff::tz::TimeZone::system());
    Some(local.strftime("%Y-%m-%d %H:%M").to_string())
}

/// What the game saved as `name` in `folder` says is in it, read without the
/// rest: `None` when there's none, or it can't be read.
pub fn saved_about(folder: &Path, name: &str) -> Option<String> {
    use std::io::Read;
    #[derive(Deserialize)]
    struct Start {
        #[serde(default)]
        about: String,
    }
    let mut start = Vec::new();
    let file = std::fs::File::open(file(folder, name)).ok()?;
    file.take(ABOUT_WITHIN).read_to_end(&mut start).ok()?;
    let start = String::from_utf8_lossy(&start);
    // Words on several lines may have one that looks like the next field.
    let ends = start.match_indices("\nlevel = ").map(|(at, _)| at);
    let mut read = ends.filter_map(|at| toml::from_str::<Start>(&start[..at]).ok());
    read.next().map(|start| start.about)
}

/// Deletes the game saved as `name` in `folder`, and its picture. None
/// there is fine.
pub fn delete(folder: &Path, name: &str) -> std::io::Result<()> {
    for path in [file(folder, name), picture_file(folder, name)] {
        match std::fs::remove_file(path) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => return Err(why),
            _ => {}
        }
    }
    Ok(())
}

/// A saved game's text, or why it can't be kept: it couldn't be written,
/// or would be too big to load.
pub fn write(save: &GameSave) -> Result<String, SaveError> {
    let text = toml::to_string(save).map_err(|why| SaveError(why.to_string()))?;
    if text.len() > MAX_BYTES {
        return Err(SaveError(format!(
            "it would be bigger than {} MB, the most a saved game may be",
            MAX_BYTES >> 20
        )));
    }
    Ok(text)
}

/// A saved game's text read, or why it can't be: too big, damaged, newer.
pub fn read(text: &str) -> Result<GameSave, SaveError> {
    if text.len() > MAX_BYTES {
        return Err(SaveError("it's too big".to_string()));
    }
    let save: GameSave =
        toml::from_str(text).map_err(|e| SaveError(format!("it's damaged: {}", e.message())))?;
    if save.format > FORMAT {
        return Err(SaveError(
            "it was made by a newer Cascade Engine".to_string(),
        ));
    }
    Ok(save)
}

#[cfg(test)]
#[path = "saves_tests.rs"]
mod tests;
