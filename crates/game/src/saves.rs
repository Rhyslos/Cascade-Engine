//! Saved games (roadmap step 48): the level the game is in and everything
//! in it, as a file (`<name>.csave`, TOML) in the game's saves folder. It
//! holds the level's entities as a level file holds them (their places
//! and parts, as they are now), and every module on each entity as Cas
//! keeps one ([`cas::host::Snapshot`]): its state's option and every
//! field. A field holding another module is saved as `nothing`, as Cas's
//! own `Save` does. Code for the whole game (single modules) saves itself
//! with Cas's `Save`, kept in the same folder.

pub use cas::host::Snapshot;
use cas::host::Value;
use serde::{Deserialize, Serialize};

/// A saved game's extension.
pub const EXTENSION: &str = "csave";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a saved game may have.
pub const MAX_BYTES: usize = 64 << 20;
/// The longest a save's name may be.
pub const LONGEST_NAME: usize = 60;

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
    /// The level it was in, by name.
    pub level: String,
    /// The level's entities, as a level file's text.
    pub world: String,
    /// Where the camera was as the level started, if it had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_start: Option<[f32; 2]>,
    /// The modules on its entities: each entity by its place in `world`'s
    /// file, with the modules on it in the order they were put on.
    #[serde(default)]
    pub modules: Vec<SavedEntity>,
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

/// A value as saved: Cas's own, a module held by reference saved as
/// nothing.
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
}

impl Saved {
    /// `value` as saved.
    pub fn of(value: &Value) -> Self {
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
                    .map(|(n, v)| (n.clone(), Saved::of(v)))
                    .collect(),
            },
            Value::Array(items) => Saved::Array(
                items
                    .iter()
                    .map(|(k, v)| (Saved::of(k), Saved::of(v)))
                    .collect(),
            ),
            Value::Grid {
                width,
                height,
                squares,
            } => Saved::Grid {
                width: *width,
                height: *height,
                squares: squares.iter().map(Saved::of).collect(),
            },
            Value::Blueprint(name) => Saved::Blueprint(name.clone()),
            Value::Nothing | Value::Module(_) | Value::StandIn { .. } | Value::Other { .. } => {
                Saved::Nothing
            }
        }
    }

    /// The value as Cas's own.
    pub fn value(&self) -> Value {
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
                values: values.iter().map(|(n, v)| (n.clone(), v.value())).collect(),
            },
            Saved::Array(items) => {
                Value::Array(items.iter().map(|(k, v)| (k.value(), v.value())).collect())
            }
            Saved::Grid {
                width,
                height,
                squares,
            } => Value::Grid {
                width: *width,
                height: *height,
                squares: squares.iter().map(Saved::value).collect(),
            },
            Saved::Blueprint(name) => Value::Blueprint(name.clone()),
        }
    }
}

impl SavedModule {
    /// A module as Cas keeps it, saved.
    pub fn of(snapshot: &Snapshot) -> Self {
        Self {
            module: snapshot.module.clone(),
            state: snapshot.state.as_ref().map(Saved::of),
            fields: snapshot
                .fields
                .iter()
                .map(|(n, v)| (n.clone(), Saved::of(v)))
                .collect(),
            parts: snapshot
                .parts
                .iter()
                .map(|(n, p)| (n.clone(), SavedModule::of(p)))
                .collect(),
        }
    }

    /// The module as Cas keeps it, to put back.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            module: self.module.clone(),
            state: self.state.as_ref().map(Saved::value),
            fields: self
                .fields
                .iter()
                .map(|(n, v)| (n.clone(), v.value()))
                .collect(),
            parts: self
                .parts
                .iter()
                .map(|(n, p)| (n.clone(), p.snapshot()))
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

/// A saved game's text.
pub fn write(save: &GameSave) -> String {
    toml::to_string(save).unwrap_or_default()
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
