//! Game code's library, `game.cas`, made from each area's part: its
//! states and modules, and the fields and methods of `Entity`, the entity
//! a module is put on. Its methods are stand-ins for running outside the
//! engine; the engine's own take their place (`host.rs`). Also the
//! game's data tables, and the names Cas can use.

use super::looks::ClipNames;
use super::{
    areas, asking, bodies, bones, build, camera, character, colliders, dialogue, drawing, entity,
    flows, holding, input, joints, language, lights, looks, moments, particles, paths, projectiles,
    routes, screens, settings, sounds, space3, tags, texts, things, tiles, trails, zones,
};
use crate::tables::{Cell, Kind, Things};
use std::collections::{BTreeMap, BTreeSet};

/// The name of game code's library from the engine, as Cas code imports it:
/// `import Input, Action from "game";`.
pub const LIBRARY: &str = "game";

/// What the engine gives game code as Cas's host: its library, `game`, and
/// `entity` in every module it puts on an entity.
pub fn host() -> cas::project::Host {
    cas::project::Host {
        library: LIBRARY.to_string(),
        fields: vec![("entity".to_string(), "Entity".to_string())],
    }
}

/// Whether `name` can be one of `Action`'s options in Cas: a name, and
/// not one of Cas's own words. Cas's translator decides, so the engine
/// never keeps a list of its own that could fall behind. The same goes
/// for the game's clips', looks' and frame events' names.
pub fn usable_action(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && cas::translate(&format!("state Action = [{name}];\nend\n")).is_ok()
}

/// The options of a state of the game's `names`: those Cas can use
/// ([`usable_action`]), or `none` standing in when there are none, so the
/// state is always there.
pub(super) fn options<'a>(names: &'a [String], none: &'a str) -> String {
    let mut usable: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|n| usable_action(n))
        .collect();
    if usable.is_empty() {
        usable.push(none);
    }
    usable.join(", ")
}

/// Game code's library, `game.cas`, for a game with these `actions`, these
/// names from its clips files and these `tiles` (the pieces of its tile
/// maps' pictures, by name): an entity's parts (its place, and the clip
/// its look plays, the look it's shown in and the way it faces, the frame
/// events it heard, its tile map's tiles and cells, and moving it against
/// colliders), the game's actions, clips, looks, frame events and tiles as
/// states, the ways to face, what blocks at a point (`Collider`,
/// `Colliders`), line traces (`Hit`), the camera, and `Input`. Names Cas
/// can't use ([`usable_action`]) are left out; every state and `Input` are
/// there even when none is left.
pub fn library(actions: &[String], clips: &ClipNames, tiles: &[String]) -> String {
    library_tagged(actions, clips, tiles, &Names::default())
}

/// The game's names game code's library holds beside its actions, clips
/// and tiles: its tags (`Tag`) and its saved entity files (`EntityFile`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    /// Whether it's a 3D game: its library is a 3D one's.
    pub in_3d: bool,
    /// The project's tags.
    pub tags: Vec<String>,
    /// The project's draw layers, back to front.
    pub draw_layers: Vec<String>,
    /// The collision layers' names, layer 1 first; an empty one has none.
    pub layers: Vec<String>,
    /// The project's saved entity files' names.
    pub things: Vec<String>,
    /// The project's levels' names.
    pub levels: Vec<String>,
    /// The project's screens: each one's name and its elements' names.
    pub screens: Vec<(String, Vec<String>)>,
    /// What the screens' buttons are heard as (`BuyPressed`): each a
    /// game-wide event in the library, carrying the list item's number and
    /// the button's words.
    pub screen_events: Vec<String>,
    /// What the screens' text boxes' words are heard as when they're kept.
    pub kept_events: Vec<String>,
    /// The main language's lines' keys (`Shop.Welcome`).
    pub text_keys: Vec<String>,
    /// The game's languages' codes, the main one first.
    pub languages: Vec<String>,
    /// The project's skeletons: each one's name and its bones' names.
    pub bones: Vec<(String, Vec<String>)>,
    /// What a 3D game's models' animations are called, and what's heard in them.
    pub models: super::looks::ClipNames,
    /// What a 3D game's pages of states can be asked for, each once.
    pub asks: Vec<String>,
    /// The project's skeletons: each one's name and its clips' names.
    pub bone_clips: Vec<(String, Vec<String>)>,
    /// The pieces the project's pictures are cut into, by name, each once.
    pub pieces: Vec<String>,
    /// The project's palettes' names.
    pub palettes: Vec<String>,
    /// The project's materials' names.
    pub materials: Vec<String>,
    /// The sprite sheets' looks' names, beside the clips files'.
    pub looks: Vec<String>,
    /// The project's clips files, each by its name and its file's ID.
    pub clips_files: Vec<(String, String)>,
    /// The project's sound files' names.
    pub sounds: Vec<String>,
    /// The project's effects' names.
    pub effects: Vec<String>,
    /// The project's moments' names.
    pub moments: Vec<String>,
    /// What a 3D game's look files are called.
    pub look_files: Vec<String>,
    /// Where the game keeps its saves: saved games, and Cas's own `Save`.
    /// In memory, gone when the game stops, when none.
    pub saves: Option<std::path::PathBuf>,
    /// How the game itself has its window, for what its player hasn't
    /// chosen.
    pub window: super::settings::Window,
    /// The words the project's exports can give a build (`Feature`).
    pub features: Vec<String>,
    /// Those of them this build has.
    pub features_on: Vec<String>,
    /// Whether game code can stop at a line: it runs slower.
    pub stops: bool,
    /// The project's conversations' names.
    pub conversations: Vec<String>,
    /// The project's speakers' names.
    pub speakers: Vec<String>,
    /// The values the game's tile maps' cells keep, by name and kind.
    pub cell_values: Vec<(String, crate::tiles::ValueKind)>,
}

/// As [`library`], with the game's tags and things (`names`), and
/// `World` making entities and asking for them.
pub fn library_tagged(
    actions: &[String],
    clips: &ClipNames,
    tiles: &[String],
    names: &Names,
) -> String {
    let fields = [
        entity::ENTITY_FIELDS,
        looks::ENTITY_FIELDS,
        colliders::ENTITY_FIELDS,
        bodies::ENTITY_FIELDS,
        joints::ENTITY_FIELDS,
        areas::ENTITY_FIELDS,
        asking::ENTITY_FIELDS,
        projectiles::ENTITY_FIELDS,
        texts::ENTITY_FIELDS,
        lights::ENTITY_FIELDS,
        trails::ENTITY_FIELDS,
        sounds::ENTITY_FIELDS,
        particles::ENTITY_FIELDS,
        bones::ENTITY_FIELDS,
        paths::ENTITY_FIELDS,
        character::ENTITY_FIELDS,
        holding::ENTITY_FIELDS,
        drawing::ENTITY_FIELDS,
    ]
    .concat()
    // Each part's fields are written for inside a `has { }`, as Cas had
    // them before 0.28: one step less in, they go straight in the module.
    .lines()
    .map(|line| format!("{}\n", line.strip_prefix("    ").unwrap_or(line)))
    .collect::<String>();
    let events = [
        looks::ENTITY_EVENTS,
        colliders::ENTITY_EVENTS,
        bodies::ENTITY_EVENTS,
        joints::ENTITY_EVENTS,
        zones::ENTITY_EVENTS,
        input::ENTITY_EVENTS,
        projectiles::ENTITY_EVENTS,
        paths::ENTITY_EVENTS,
        routes::ENTITY_EVENTS,
        camera::ENTITY_EVENTS,
        character::ENTITY_EVENTS,
    ]
    .concat();
    let methods = [
        entity::ENTITY_METHODS,
        tiles::ENTITY_METHODS,
        colliders::ENTITY_METHODS,
        bodies::ENTITY_METHODS,
        joints::ENTITY_METHODS,
        areas::ENTITY_METHODS,
        asking::ENTITY_METHODS,
        zones::ENTITY_METHODS,
        tags::ENTITY_METHODS,
        bones::ENTITY_METHODS,
        things::ENTITY_METHODS,
        paths::ENTITY_METHODS,
        routes::ENTITY_METHODS,
        character::ENTITY_METHODS,
    ]
    .concat();
    let flat = format!(
        "-- Game code's library, made by the engine (docs/game-code.md).

{}
{}
-- The entity a module is put on: every module's `entity`.
export module Entity {{
{events}{fields}{methods}}}

{}
{}
{}
{}
{}
{}
{}
{}
{}
{}
{}
{}
{}
{}
{}
{}{}end
",
        looks::library(clips, &names.looks),
        looks::pieces_library(&names.pieces, &names.clips_files, &names.palettes),
        tiles::library(tiles, &names.cell_values),
        colliders::library(&names.materials),
        format_args!(
            "{}\n{}",
            colliders::layers_library(&names.layers),
            joints::library()
        ),
        camera::LIBRARY,
        input::library(actions),
        tags::library(&names.tags),
        bones::library(&names.bones, &names.bone_clips),
        things::library(&names.things, &names.levels),
        screens::library(&names.screens, &names.screen_events, &names.kept_events),
        language::library(&names.text_keys, &names.languages),
        dialogue::library(&names.conversations, &names.speakers),
        format_args!("{}{}", settings::LIBRARY, build::library(&names.features)),
        flows::LIBRARY,
        sounds::library(&names.sounds),
        particles::library(&names.effects),
        moments::library(&names.moments),
        drawing::library(&names.draw_layers),
    );
    if names.in_3d {
        format!(
            "{}{}{}",
            space3::ask_state(&names.asks),
            space3::look_state(&names.look_files),
            space3::library(&flat)
        )
    } else {
        flat
    }
}

/// The names game code's library already has, which no table's rows may
/// be named (nor its data block).
const LIBRARY_NAMES: &[&str] = &[
    "Bone",
    "Ask",
    "BoneAnimation",
    "Hitbox",
    "Animation",
    "Look",
    "FrameEvent",
    "Facing",
    "Tile",
    "CellFlag",
    "CellNumber",
    "CellWord",
    "Piece",
    "Palette",
    "Material",
    "AnimationsFile",
    "SoundFile",
    "EffectFile",
    "Effects",
    "Moment",
    "Moments",
    "Sound",
    "Entity",
    "Collider",
    "Layer",
    "TraceOneWay",
    "Hit",
    "Camera",
    "Colliders",
    "Bump",
    "Contact",
    "JointKind",
    "Action",
    "Input",
    "Tag",
    "DrawLayer",
    "EntityFile",
    "LevelFile",
    "ScreenFile",
    "ScreenPart",
    "Screens",
    "World",
    "Conversation",
    "Speaker",
    "Dialogue",
    "Settings",
    "GraphicsMode",
    "Build",
    "Feature",
    "Flow",
];

/// `tables` without those holding rows of a table that isn't there, each
/// said in `notes`.
fn without_strays<'a>(
    tables: &'a [(String, crate::tables::Table)],
    notes: &mut Vec<String>,
) -> Vec<&'a (String, crate::tables::Table)> {
    let mut kept: Vec<_> = tables.iter().collect();
    // One left out may be the one another holds rows of.
    loop {
        let rows: BTreeSet<&str> = kept.iter().map(|(_, t)| t.row_name.as_str()).collect();
        let stray = |table: &crate::tables::Table| {
            let mut columns = table.columns.iter();
            columns
                .find(|c| c.kind == Kind::Row && !rows.contains(c.of.as_str()))
                .map(|c| (c.name.clone(), c.of.clone()))
        };
        let found = kept.iter().position(|(_, t)| stray(t).is_some());
        let Some(at) = found else {
            return kept;
        };
        let (file, table) = kept.remove(at);
        if let Some((name, of)) = stray(table) {
            notes.push(format!(
                "The table {file} is left out of game code: its column {name} holds rows of \
                 {of}, and no table's rows are each a {of}. Choose another table under Holds."
            ));
        }
    }
}

/// States holding just the things `table`'s cells name (but for clips), so
/// its code can be read on its own.
fn named_by(table: &crate::tables::Table) -> String {
    let mut states: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (at, column) in table.columns.iter().enumerate() {
        if !column.kind.names_things()
            || column.kind == Kind::Clip
            || column.cas_type() == table.row_name
        {
            continue;
        }
        let names = states.entry(column.cas_type()).or_default();
        names.extend(table.rows.iter().filter_map(|row| match row.cells.get(at) {
            Some(Cell::Named(_, name)) if !name.is_empty() => Some(name.as_str()),
            _ => None,
        }));
    }
    states
        .into_iter()
        .map(|(state, names)| {
            let names: Vec<&str> = names.into_iter().collect();
            let names = if names.is_empty() {
                "NoneYet".to_string()
            } else {
                names.join(", ")
            };
            format!("state {state} = [{names}];\n")
        })
        .collect()
}

/// Game code's library ([`library`]) with the game's data `tables` (each
/// with its file's name) in it too, each as a state of its rows' IDs with
/// its columns attached ([`crate::tables::code`]), and the notes saying
/// what was left out: a table named as another, or as one of the
/// library's own names, or whose code Cas can't read (each said, with
/// why), and clip cells naming clips the game doesn't have.
pub fn library_with_tables(
    actions: &[String],
    clips: &ClipNames,
    tiles: &[String],
    names: &Names,
    tables: &[(String, crate::tables::Table)],
) -> (String, Vec<String>) {
    let mut text = library_tagged(actions, clips, tiles, names);
    let mut notes = Vec::new();
    if tables.is_empty() {
        return (text, notes);
    }
    let known: Vec<String> = clips
        .clips
        .iter()
        .filter(|c| usable_action(c))
        .cloned()
        .collect();
    let usable = |names: &[String]| -> Vec<String> {
        let usable = names.iter().filter(|n| usable_action(n));
        usable.cloned().collect()
    };
    let things = Things::default()
        .with(Kind::Clip, &known)
        .with(Kind::Tile, &usable(tiles))
        .with(Kind::Piece, &usable(&names.pieces))
        .with(Kind::Sound, &usable(&names.sounds))
        .with(Kind::Entity, &usable(&names.things))
        .with(Kind::Tag, &usable(&names.tags))
        .with_rows(tables.iter().map(|(_, table)| table));
    let clip_state = looks::clip_state(clips);
    let mut taken: BTreeSet<String> = LIBRARY_NAMES.iter().map(|n| n.to_string()).collect();
    let mut code = String::from("\n-- The game's data tables.\n");
    // Every table's rows are there before any table's values name them.
    let mut values = String::new();
    for (file, table) in without_strays(tables, &mut notes) {
        let names = [table.row_name.clone(), table.block_name()];
        if let Some(clash) = names.iter().find(|n| taken.contains(*n)) {
            notes.push(format!(
                "The table {file} is left out of game code: {clash} is already a name there \
                 (another table's, or the engine's). Change what each row is in the table."
            ));
            continue;
        }
        let made = crate::tables::code(file, table, &things);
        let others = named_by(table);
        let alone = format!("{clip_state}{others}{}{}end\n", made.names, made.values);
        if let Err(mistakes) = cas::translate(&alone) {
            notes.push(format!(
                "The table {file} is left out of game code: {}",
                mistakes
                    .first()
                    .map_or("Cas can't read it.".to_string(), |m| m.message.clone())
            ));
            continue;
        }
        notes.extend(made.notes);
        taken.extend(names);
        code.push_str(&made.names);
        values.push_str(&made.values);
    }
    code.push_str(&values);
    let at = text.rfind("end\n").unwrap_or(text.len());
    text.insert_str(at, &format!("{code}\n"));
    (text, notes)
}
