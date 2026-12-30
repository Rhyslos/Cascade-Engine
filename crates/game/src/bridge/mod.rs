//! The bridge between game code and the engine. Game code runs on Luau,
//! the language Cas's compiler turns `.cas` files into, and reaches the
//! engine only through one fixed list of calls ([`CALLS`]), all in the
//! `engine` table: its entities, their transforms and looks, the clips
//! their looks play and the frame events heard, the tiles of their tile
//! maps, the input's actions, the game's clock, and seeded random numbers.
//!
//! Same inputs, same game: game code runs once a tick, never sees the
//! computer's clock, gets its random numbers from a seed, and has none of
//! Luau's libraries that would let it reach the computer (files, the
//! system's time, its own random numbers, memory counts).
//!
//! Game code written in Luau defines `start()`, run before the first tick,
//! and `tick()`, run every tick; either can be left out. Game code written
//! in Cas ([`Bridge::cas`]) is turned into Luau by Cas's translator and
//! run on Cas's runtime: its top of the file runs first, then one of
//! Cas's frames each tick, `delta` always one tick long. Its random
//! numbers are the engine's, and what it prints is kept
//! ([`Bridge::take_printed`]).

//! Each area of the engine is a file of its own here, holding its three
//! sides together: its part of game code's library (`game.cas`), its Luau
//! (what Cas code calls, turned into the engine's calls) and its Rust
//! calls in the `engine` table.

/// Adds the call `$name` to the `engine` table, made by `$f`.
macro_rules! call {
    ($lua:ident, $engine:ident, $name:literal, $f:expr) => {
        $engine.set($name, $lua.create_function($f)?)?;
    };
}

mod areas;
mod asking;
mod bodies;
mod bones;
mod build;
mod camera;
mod character;
mod clock;
mod colliders;
mod compiled;
mod context;
mod dialogue;
mod drawing;
mod entity;
mod flows;
mod guard;
mod holding;
mod host;
mod input;
mod joints;
mod language;
mod library;
mod lights;
mod looks;
mod menus;
mod moments;
mod particles;
mod paths;
mod projectiles;
mod routes;
mod screens;
mod settings;
mod sounds;
mod space3;
mod stops;
mod tags;
mod texts;
mod things;
mod tiles;
mod trails;
mod typing;
mod zones;

/// A field of a module written in game code, and a value in game code, as
/// Cas gives them, for showing them live ([`Bridge::live_modules`]).
pub use cas::host::{Field as CodeField, Value as CodeValue};
pub use colliders::TraceSeen;
pub use compiled::Source;
pub use dialogue::Showing;
pub use flows::FlowRun;
pub use library::{
    LIBRARY, Names, host, library, library_tagged, library_with_tables, usable_action,
};
pub use looks::ClipNames;
pub use menus::OnButton;
pub use particles::EffectAsk;
pub use screens::{ScreenState, ShownScreens, Typing};
pub use settings::{MODES, Window, window_kept};
pub use sounds::SoundAsk;
pub use stops::{
    Answer, Ask, Call, CallFrame, Finished, Go, Page, Pause, Place, Ran, Reason, Shown, Stop,
    Stopped, when_trouble,
};
pub use tags::{nearest, within};
pub use things::{MOST_MADE, Part, SaveWanted, Thing, Things, Values};
pub use typing::TypingIn;

use crate::TICKS_PER_SECOND;
use crate::clips::Clips;
use crate::input::Frame;
use crate::random::Random;
use crate::world::{EntityId, World};
use cas::mlua::{self, Function, Lua, LuaOptions, StdLib, Table, Value};
use clock::Chance;
use context::{Context, to_number};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::Duration;

/// Every call game code can make, by name, in the `engine` table: this
/// list, and nothing else. A call is added here with the feature that
/// needs it, and taken away only when the project lead agrees (`heard`
/// went in step 37, frame events having become events).
pub const CALLS: &[&str] = &[
    // Entities.
    "entities",
    "bone_hit3",
    "fasten3",
    "go_limp3",
    "stagger3",
    "get_up3",
    "is_limp3",
    "limb3",
    "find",
    "watch3",
    "reach_for3",
    "stop_reaching3",
    "exists",
    "name",
    "parent",
    "children",
    "set_parent",
    // Transforms, relative to the parent for a child.
    "position",
    "set_position",
    "rotation",
    "set_rotation",
    "scale",
    "set_scale",
    "flipped",
    "set_flipped",
    // Looks.
    "tint",
    "set_tint",
    "stretch",
    "set_stretch",
    "flash",
    "set_flash",
    "hidden",
    "set_hidden",
    "piece",
    "set_piece",
    "palette",
    "set_palette",
    // Clips a look plays.
    "clip",
    "set_clip",
    "clips_file",
    "set_clips_file",
    "clip_look",
    "set_clip_look",
    "facing",
    "set_facing",
    // Tile maps: a cell's tile, read and painted, and the cell a world
    // point is in.
    "tile",
    "set_tile",
    "fill_tiles",
    "tile_has_tag",
    "cell_value",
    "set_cell_value",
    "cell_at",
    "cell_middle",
    "cell_size",
    "painted_cells",
    // Colliders: what blocks at a point in the world, and moving an
    // entity against them.
    "collider_at",
    "move_by",
    "drop_down",
    // Cameras: shaking one.
    "shake",
    "pan",
    "pan_back",
    "zoom",
    "camera_moving",
    "camera_at",
    "flash_view",
    "fade_out",
    "fade_in",
    "slow",
    // Rays: the first collider along a line.
    "place3",
    "play3",
    "set_place3",
    "colour3",
    "set_colour3",
    "speed3",
    "set_speed3",
    "number3",
    "set_number3",
    "switch3",
    "set_switch3",
    "hit3",
    "rest3",
    "is3",
    "depth3",
    "speed_at3",
    "touching3",
    "stands_on3",
    "seen3",
    "set_animation_speed3",
    "within3",
    "water3",
    "stir_water3",
    "break_apart3",
    "slice3",
    "gravity3",
    "set_gravity3",
    "look3",
    "set_look3",
    "camera3",
    "put3",
    "sweep_of3",
    "sweep_entity3",
    "line_all3",
    "within_of3",
    "nearest_of3",
    "apart3",
    "free_place3",
    "blast3",
    "throw_path3",
    "pointed3",
    "pointer3",
    "traced3",
    "trace_to3",
    "material3",
    "material_at3",
    "dig3",
    "ground_at3",
    "set_material3",
    "ground_material3",
    "heard3",
    "play_moment_on3",
    "carry3",
    "toss3",
    "pull_to3",
    "join_to3",
    "set_joint3",
    "joint_leans3",
    "ray",
    // A collider's layers, one bit each (layer 1 the lowest), read and set.
    "layers",
    "set_layers",
    "collider_box",
    "set_collider_box",
    // Bodies: their numbers and switches, knocks, pushes and rest, what they
    // touch and stand on, what never meets, and gravity.
    "body_number",
    "set_body_number",
    "body_switch",
    "set_body_switch",
    "set_shape",
    "shape_of",
    "body_moving",
    "set_body_moving",
    "body_knock",
    "body_turn",
    "body_glide",
    "body_rest",
    "body_resting",
    "body_speed_at",
    "body_touching",
    "body_touches",
    "body_contacts",
    "stands_on",
    "material_of",
    "set_material",
    "ground_material",
    "wall_normal",
    "pushing",
    "hold_onto",
    "pass_through",
    "why_apart",
    "gravity",
    "set_gravity",
    // Joints.
    "joint_number",
    "set_joint",
    "joined_to",
    "join_again",
    "join_to",
    "unfasten3",
    "unjoin",
    "joint_now",
    "carry",
    "carried",
    "carriedBy",
    "drop",
    "pull_to",
    "area_number",
    "set_area",
    "felt_there",
    "blast",
    "go_limp",
    "get_up",
    "is_limp",
    "limb",
    "break_apart",
    "slice",
    "break_tiles",
    // Asking the world: along lines, with shapes, and the way a throw goes.
    "trace_all",
    "sweep_shape",
    "sweep_entity",
    "in_shape",
    "nearest_on",
    "distance_between",
    "free_place",
    "throw_path",
    "material_at",
    "traced",
    "trace_of",
    "set_trace",
    // Trigger zones: what's inside one.
    "inside",
    // Tags: on an entity, added and taken off; the entities with one, near
    // a place and nearest it.
    "has_tag",
    "add_tag",
    "remove_tag",
    "tagged",
    "within",
    "nearest",
    // Other entities: made from a saved entity file, and removed.
    "make",
    "remove",
    "family",
    // Going to another level once the tick's code has run.
    "change_level",
    "visit",
    // Saved games: asked for, and whether one is there.
    "save_game",
    "load_game",
    "has_save",
    "tile_map",
    "saved_games",
    "saved_on",
    "saved_about",
    "delete_save",
    // Screens: shown and hidden, and their texts and bars set.
    "show_screen",
    "screen_shown",
    "set_text",
    "set_bar",
    "show_part",
    "set_part_colour",
    "set_items",
    "set_item_words",
    "set_hint",
    "words_in",
    "set_items_shown",
    "set_item_colours",
    "set_save_pictures",
    "finish_typing",
    "button_lit",
    "light_button",
    // Translations.
    "line",
    "use_language",
    "language",
    // Conversations.
    "dialogue_start",
    "dialogue_next",
    "dialogue_choose",
    "dialogue_close",
    "dialogue_running",
    "dialogue_current",
    "dialogue_speaker",
    "dialogue_words",
    "dialogue_options",
    "dialogue_open",
    "dialogue_keep",
    "dialogue_use_box",
    // The player's settings.
    "volume",
    "set_volume",
    "music_volume",
    "set_the_music_volume",
    "sounds_volume",
    "set_sounds_volume",
    "shaking",
    "set_shaking",
    "rumbles",
    "set_rumbles",
    "flashes",
    "set_flashes",
    "full_screen",
    "set_full_screen",
    "vertical_sync",
    "set_vertical_sync",
    "most_frames",
    "set_most_frames",
    "graphics_mode",
    "set_graphics_mode",
    // What this build has.
    "build_has",
    "text_speed",
    "set_text_speed",
    "words_size",
    "set_words_size",
    "screen_size",
    "set_screen_size",
    "is_typing",
    // The light of the day.
    "set_light",
    "light",
    "set_world_look",
    "world_look",
    // Holding the game still.
    "hold",
    "release",
    "is_held",
    "keeps_running",
    "set_keeps_running",
    // Draw order.
    "draw_layer",
    "set_draw_layer",
    "draw_order",
    "set_draw_order",
    "sort_point",
    "set_sort_point",
    "part_look",
    "set_part_look",
    // Sound: sounds and music asked for, played by the editor.
    "play_sound",
    "stop_sound",
    "play_music",
    "play_over3",
    "set_music_volume",
    "stop_music",
    // Flows: which lines ran, for the editor.
    "flow_ran",
    // Effects: played once at a place, by the editor.
    "play_effect",
    // Moments: played at a place, or on an entity.
    "play_moment",
    "play_moment_on",
    "effect_on",
    "sound_on",
    "set_sound_on",
    "set_effect_on",
    "trail_on",
    "set_trail_on",
    // The ready-made character: on or off, and what it touched.
    "character_on",
    "set_character_on",
    "push_character",
    "character_touched",
    // Paths: a follower given a path, stopped, jumped along, sped up,
    // and its path's length.
    "follow_path",
    "path_paused",
    "set_path_paused",
    "path_at",
    "set_path_at",
    "path_speed",
    "set_path_speed",
    "path_length",
    // Walking to a place, round what blocks.
    "walk_to",
    "stop_walking",
    "is_walking",
    // Text in the world: its words, size and colour.
    "text_words",
    // Lights: lit or not, their reach and colour.
    "light_of",
    "set_light_of",
    "text_size",
    "text_colour",
    "set_text_words",
    "set_text_size",
    "set_text_colour",
    // Projectiles: the layers one hits.
    "projectile_layers",
    "set_projectile_layers",
    // Bones: an entity's skeleton's bones turned, aimed and placed.
    "bone_clip",
    "set_bone_clip",
    "turn_bone",
    "turn_bone3",
    "release_bone",
    "bone_turn",
    "aim_bone",
    "animation3",
    "animation_at3",
    "animation_speed3",
    "bone_place",
    "bone_place3",
    "set_bone_piece",
    "bone_piece",
    // Input actions, and where the mouse points in the world.
    "held",
    "pressed",
    "released",
    "on_screen",
    "ask3",
    "axis",
    "pointer",
    "rumble",
    // The game's clock.
    "time",
    "delta",
    "tick",
    // Random numbers.
    "random",
    "random_int",
];

/// The game's pixels a world unit unless its settings say otherwise.
const PIXELS_PER_UNIT: f32 = 16.0;

/// The longest one tick's game code may take before it's stopped, so a
/// loop that never ends can't freeze Cas.
const TIME_LIMIT: Duration = Duration::from_secs(1);

/// The most memory game code may hold, in bytes.
const MEMORY_LIMIT: usize = 256 * 1024 * 1024;

/// Something wrong with game code: it didn't read, or a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError(pub String);

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScriptError {}

/// What's said when game code quits, which isn't a mistake.
const QUIT: &str = "the game ended (quit)";

impl ScriptError {
    /// Whether it's only game code having said `quit;`.
    pub fn is_quit(&self) -> bool {
        self.0 == QUIT
    }
}

impl From<mlua::Error> for ScriptError {
    fn from(error: mlua::Error) -> Self {
        // The first line says what went wrong; the trail of calls after it
        // says where, when the first line doesn't.
        let text = error.to_string();
        let mut lines = text.lines().map(str::trim);
        let first = lines.next().unwrap_or("game code failed");
        let first = ["syntax error: ", "runtime error: "]
            .iter()
            .find_map(|p| first.strip_prefix(p))
            .unwrap_or(first);
        let place = lines
            .filter(|l| !l.starts_with('[') && !l.starts_with("stack traceback"))
            .find_map(|l| l.split(": in ").next())
            .filter(|at| !first.starts_with(at));
        Self(match place {
            Some(at) => format!("{at}: {first}"),
            None => first.to_string(),
        })
    }
}

/// A module on an entity while the game runs: its name and its fields, each
/// with its value now ([`Bridge::live_modules`]).
#[derive(Clone, Debug)]
pub struct LiveModule {
    /// The module's name, as written.
    pub name: String,
    /// Its fields, in the order written, with their values now.
    pub fields: Vec<cas::host::Field>,
    /// The option its own state is in now (`Phase.Chase`), if it has a
    /// state.
    pub state: Option<cas::host::Value>,
}

/// A module's name, state and fields now, for a live card; none for one
/// destroyed by its own code.
fn live(fields: &cas::host::Fields<'_>, module: cas::host::Module) -> Option<LiveModule> {
    let name = module.name()?;
    let state = fields.state(&module).ok().flatten();
    let fields = fields.list(&module).ok()?;
    Some(LiveModule {
        name,
        fields,
        state,
    })
}

/// Cas's side of the bridge, for game code written in Cas.
struct Cas {
    /// The program, run by Cas's host tools on the engine's Luau.
    game: cas::host::Hosted,
    /// Its files' names as shown, by number.
    names: Vec<String>,
    /// Game code's library it was translated with, for new code.
    library: String,
    /// What the library was made from that the project's files don't
    /// change while it plays: the actions, the clips' names and the tiles'.
    made_from: (Vec<String>, ClipNames, Vec<String>),
    /// The code running: the first file's text and the others, each named
    /// as Cas imports it, with its text.
    running: (String, Vec<(String, String)>),
    /// The entity Cas code sees for an entity's number (`host.rs`).
    entity: Function,
    /// Sends the engine's events on an entity (`host.rs`).
    tell: Function,
    /// Notes a module put on an entity, for `entity.get` (`host.rs`).
    own: Function,
    /// Destroys the modules on an entity about to go (`host.rs`).
    finish: Function,
    /// Lets go of an entity that's gone (`host.rs`).
    forget: Function,
    /// Takes an entity out of the world, its modules destroyed first
    /// (`host.rs`).
    take_away: Function,
    /// The modules on an entity, in order (`host.rs`).
    owned: Function,
    /// Sends a game-wide event from the engine (`host.rs`).
    tell_wide: Function,
    /// Sends a conversation's game-wide event (`host.rs`).
    tell_game: Function,
    /// Every entity with modules on it, and those modules.
    everyone: Function,
    /// Modules waiting to be put on entities, at the next tick, with the
    /// values chosen for their fields, as Cas's own.
    waiting: Vec<(EntityId, String, Vec<Chosen>)>,
    /// Whether any module was held still as the last tick began.
    holding: bool,
    /// Links made in the editor waiting to be made, at the next tick, once
    /// the modules waiting are on their entities.
    linking: Vec<(EntityId, crate::links::Link)>,
    /// Each component put on an entity, by the entity and its module's
    /// name, for links to find.
    on: HashMap<(EntityId, String), cas::host::Module>,
}

/// A value chosen in the editor for a module's field: the field's name and
/// the value, as Cas holds it.
type Chosen = (String, cas::host::Value);

/// What came of putting new code into a running game ([`Bridge::reload`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reloaded {
    /// The new code is in from the next tick: Cas's one line for it, then
    /// a line for each thing changed, started again or taken out.
    In {
        /// The reload in one line.
        summary: String,
        /// What happened to each thing, in Cas's words.
        lines: Vec<String>,
    },
    /// The new code has mistakes, so the game goes on with the code it had.
    Mistakes {
        /// Cas's message saying so.
        message: String,
        /// Each mistake, with its file and line.
        mistakes: Vec<String>,
    },
}

/// A visit game code asked for (`World.visit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    /// The level, as `LevelFile` names it.
    pub level: String,
    /// Who goes there.
    pub who: EntityId,
    /// The tag of the entity to stand on, if not where it stood.
    pub at: Option<String>,
    /// Whether it's started afresh, whatever was kept of it.
    pub fresh: bool,
}

/// Game code, read and ready to run.
pub struct Bridge {
    lua: Lua,
    started: bool,
    guard: Rc<guard::Guard>,
    /// Cas's side, for game code written in Cas.
    cas: Option<Cas>,
    /// What game code stops at, when it can stop half way.
    stops: Option<Rc<RefCell<stops::Set>>>,
    /// What game code printed, and the problems it carried on past, not
    /// yet taken.
    printed: Rc<RefCell<String>>,
}

/// The files a game's code imports: the engine's library with the game's
/// names and tables in it (its text too, and what was left out of it, in
/// words), and the game's `others`.
fn program_files(
    actions: &[String],
    clips: &ClipNames,
    tiles: &[String],
    names: &Names,
    tables: &[(String, crate::tables::Table)],
    others: &[(String, String)],
) -> (cas::project::InMemory, String, Vec<String>) {
    let mut files = cas::project::InMemory::default();
    let (library, notes) = library_with_tables(actions, clips, tiles, names, tables);
    files.files.insert(LIBRARY.to_string(), library.clone());
    files.files.extend(others.iter().cloned());
    (files, library, notes)
}

/// The `mistakes` Cas found, each with its file (`files` by number, `name`
/// the first's) and line.
fn mistakes_of(mistakes: &[cas::mistake::Mistake], files: &[String], name: &str) -> ScriptError {
    let said: Vec<String> = mistakes
        .iter()
        .map(|m| {
            let file = files.get(m.pos.file).map_or(name, |n| n.as_str());
            format!("{}: {}", file_and_line(file, m.pos.line), m.message)
        })
        .collect();
    ScriptError(said.join("\n"))
}

impl std::fmt::Debug for Bridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bridge")
            .field("started", &self.started)
            .finish_non_exhaustive()
    }
}

/// What a saved game calls an entity a field holds: its place in `order`,
/// the entities as the level file numbers them.
fn numbered(order: &[EntityId]) -> impl Fn(&cas::host::Value) -> Option<usize> + use<> {
    use cas::host::Value as V;
    let known: HashMap<u64, usize> = order
        .iter()
        .enumerate()
        .map(|(n, id)| (to_number(*id).to_bits(), n))
        .collect();
    move |value: &V| match value {
        V::StandIn { module, handle, .. } if module == "Entity" => {
            let handle = match handle {
                Some(cas::host::Handle::Int(n)) => *n as f64,
                Some(cas::host::Handle::Float(n)) => *n,
                _ => return None,
            };
            known.get(&handle.to_bits()).copied()
        }
        _ => None,
    }
}

impl Cas {
    /// The `n`th entity of a saved game, as game code holds one: `there` has
    /// where each is now.
    fn saved_entity(&self, there: &[Option<EntityId>], n: usize) -> cas::host::Value {
        let found = there.get(n).copied().flatten();
        match found.map(|id| self.entity.call(to_number(id))) {
            Some(Ok(thing)) => cas::host::Value::StandIn {
                module: "Entity".to_string(),
                handle: None,
                thing: cas::host::Module(thing),
            },
            _ => cas::host::Value::Nothing,
        }
    }
}

impl Bridge {
    /// Reads game code from `source` (Luau), named `name` in its errors,
    /// its random numbers starting from `seed`. Nothing runs yet beyond
    /// the code's top level.
    pub fn new(source: &str, name: &str, seed: u64) -> Result<Self, ScriptError> {
        let bridge = Self::ready(seed)?;
        bridge.timed(|lua| lua.load(source).set_name(format!("={name}")).exec())?;
        Ok(bridge)
    }

    /// Reads game code written in Cas, from `source`, named `name` in its
    /// errors (`player.cas`), its random numbers starting from `seed`, with
    /// the game's `actions` (by name) in its library. Its mistakes are found
    /// before anything runs, all of them; then its top of the file runs.
    ///
    /// The Cas language stays apart from the engine: the engine gives it a
    /// library, `game.cas` ([`library`]), and every module `entity`, filled
    /// in when a module is put on an entity ([`Bridge::put_on`]); see
    /// docs/game-code.md.
    pub fn cas(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
    ) -> Result<Self, ScriptError> {
        Self::cas_with_clips(source, name, seed, actions, BTreeMap::new())
    }

    /// As [`Bridge::cas`], for a game with these clips files (by ID): their
    /// clips', looks' and frame events' names are in game code's library,
    /// and looks playing their clips are heard to show frames.
    pub fn cas_with_clips(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
        clips: BTreeMap<String, Clips>,
    ) -> Result<Self, ScriptError> {
        Self::cas_with_tiles(source, name, seed, actions, clips, &[])
    }

    /// As [`Bridge::cas_with_clips`], for a game with these `tiles`: the
    /// names of its tile maps' pictures' pieces, each once, which are in
    /// game code's library as `Tile`.
    pub fn cas_with_tiles(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
        clips: BTreeMap<String, Clips>,
        tiles: &[String],
    ) -> Result<Self, ScriptError> {
        Self::cas_with_tables(
            source,
            name,
            seed,
            actions,
            clips,
            tiles,
            &Names::default(),
            &[],
            &[],
        )
    }

    /// As [`Bridge::cas_with_tiles`], for a game with these tags and
    /// saved entities (`game_names`: `Tag` and `EntityFile` in game code) and
    /// these data `tables`
    /// (each with its file's name), read in game code through the states
    /// and data blocks they give the library ([`library_with_tables`]);
    /// what's left out of them is said before the program runs. `others`
    /// are the game's other `.cas` files, each named as Cas imports it
    /// (`enemies/goblin`) with its text: a project's code is a hidden first
    /// file importing each ([`crate::code::root`]).
    #[allow(clippy::too_many_arguments)]
    pub fn cas_with_tables(
        source: &str,
        name: &str,
        seed: u64,
        actions: &[String],
        clips: BTreeMap<String, Clips>,
        tiles: &[String],
        game_names: &Names,
        tables: &[(String, crate::tables::Table)],
        others: &[(String, String)],
    ) -> Result<Self, ScriptError> {
        let names = ClipNames::of(clips.values()).with(&game_names.models);
        let (mut files, library_text, table_notes) =
            program_files(actions, &names, tiles, game_names, tables, others);
        let left_out: Vec<&String> = actions.iter().filter(|a| !usable_action(a)).collect();
        let host = host();
        let module_name = crate::code::cas_main_name(name);
        // Translated for an editor's session, so new code can be put in
        // while the game runs ([`Bridge::reload`]).
        let editing = cas::luau::Editing {
            debug: game_names.stops.then(Vec::new),
            reload: false,
        };
        let built = cas::project::translate_hosted_for_editor(
            name,
            module_name,
            source,
            &mut files,
            &host,
            &editing,
        );
        let translated = built
            .result
            .map_err(|mistakes| mistakes_of(&mistakes, &built.names, name))?;
        let mut bridge = Self::ready(seed)?;
        bridge.stops = game_names.stops.then(Rc::default);
        for action in left_out {
            bridge.printed.borrow_mut().push_str(&format!(
                "The action `{action}` is left out of game code: Cas can't use it as a name \
                 (it has a space or sign in it, or is one of Cas's own words). Rename it to \
                 use it.\n"
            ));
        }
        let unusable = [
            ("animation", names.clips.as_slice()),
            ("look", names.looks.as_slice()),
            ("frame event", names.events.as_slice()),
            ("tile", tiles),
        ];
        for (what, all) in unusable {
            for one in all.iter().filter(|n| !usable_action(n)) {
                bridge.printed.borrow_mut().push_str(&format!(
                    "The {what} `{one}` is left out of game code: Cas can't use it as a name \
                     (it has a space or sign in it, or is one of Cas's own words). Rename it \
                     to use it.\n"
                ));
            }
        }
        for note in table_notes {
            bridge.printed.borrow_mut().push_str(&format!("{note}\n"));
        }
        let made_from = (actions.to_vec(), names.clone(), tiles.to_vec());
        let running = (source.to_string(), others.to_vec());
        bridge.begin(name, &built.names, clips, game_names, |lua, options| {
            cas::host::Hosted::new(lua, &translated, &built.names, options)
        })?;
        if let Some(cas) = &mut bridge.cas {
            cas.library = library_text;
            cas.made_from = made_from;
            cas.running = running;
        }
        Ok(bridge)
    }

    /// Loads game code with `load` and runs the top of its first file, named
    /// `name`; `files` are its files' names as shown, by their numbers.
    fn begin(
        &mut self,
        name: &str,
        files: &[String],
        clips: BTreeMap<String, Clips>,
        game_names: &Names,
        load: impl FnOnce(Lua, cas::host::Options) -> Result<cas::host::Hosted, cas::run::Stop>,
    ) -> Result<(), ScriptError> {
        let bridge = self;
        if let Some(mut context) = bridge.lua.app_data_mut::<Context>() {
            context.clips = clips;
            context.clips_files = game_names.clips_files.iter().cloned().collect();
            context.saves.clone_from(&game_names.saves);
            context.window_own.clone_from(&game_names.window);
            context.features = game_names.features_on.iter().cloned().collect();
            // The player's settings from the last run.
            if let Some(folder) = &game_names.saves {
                context.settings = settings::Settings::load(folder);
                let language = context.settings.language.clone();
                context.language = language;
            }
        }
        // Cas's runtime, loaded by Cas's own host tools into the engine's
        // Luau: what's printed and the problems game code carries on past
        // are kept to be taken, and its random numbers are the engine's.
        let printed = Rc::clone(&bridge.printed);
        let shown = Rc::clone(&bridge.printed);
        let shown_files = files.to_vec();
        let main = name.to_string();
        let options = cas::host::Options {
            print: Box::new(move |text| printed.borrow_mut().push_str(text)),
            problem: Some(Box::new(move |stop| {
                let mut printed = shown.borrow_mut();
                if !printed.is_empty() && !printed.ends_with('\n') {
                    printed.push('\n');
                }
                // A warning (Cas 0.36: something went wrong, but no code
                // stopped) is told apart, its "Warning: " left off.
                let words = stopped(&stop, &shown_files, &main);
                if stop.is_warning() {
                    printed.push(WARNING);
                    printed.push_str(&words.replacen(cas::run::WARNING, "", 1));
                } else {
                    printed.push(PROBLEM);
                    printed.push_str(&words);
                }
                printed.push('\n');
            })),
            chance: Some(Box::new(Chance(bridge.lua.weak()))),
            // Cas's own `Save` keeps its saves in the game's saves folder,
            // when it has one, beside the engine's saved games.
            saves: match &game_names.saves {
                Some(folder) => cas::run::Saves::Folder(folder.clone()),
                None => cas::run::Saves::Memory,
            },
            steer: bridge.stops.as_ref().map(|set| {
                Box::new(stops::Stops {
                    guard: Rc::clone(&bridge.guard),
                    set: Rc::clone(set),
                    lua: bridge.lua.weak(),
                }) as Box<dyn cas::debug::Steer>
            }),
            native: true,
        };
        let shown_name = |stop: cas::run::Stop| ScriptError(stopped(&stop, files, name));
        let mut game = load(bridge.lua.clone(), options).map_err(shown_name)?;
        let host::Calls {
            entity,
            tell,
            own,
            finish,
            forget,
            take_away,
            owned,
            tell_wide,
            tell_game,
            everyone,
        } = bridge.timed(|lua| host::load(lua, game.helpers().clone(), game_names.in_3d))?;
        if let Some(set) = &bridge.stops {
            let mut set = set.borrow_mut();
            set.loaded = Some((game.helpers().clone(), everyone.clone()));
            set.entity = Some(entity.clone());
        }
        // The top of the file, within the time limit.
        bridge.guard.start();
        let started = game.start();
        bridge.guard.end();
        started.map_err(shown_name)?;
        bridge.cas = Some(Cas {
            game,
            names: files.to_vec(),
            library: String::new(),
            made_from: Default::default(),
            running: Default::default(),
            entity,
            tell,
            own,
            finish,
            forget,
            take_away,
            owned,
            tell_wide,
            tell_game,
            everyone,
            waiting: Vec::new(),
            holding: false,
            linking: Vec::new(),
            on: HashMap::new(),
        });
        Ok(())
    }

    /// The saved game game code asked to save, once its tick has
    /// run: the caller writes it ([`Bridge::saved_modules`] gives what to keep).
    pub fn take_save_wanted(&mut self) -> Option<SaveWanted> {
        self.lua
            .app_data_mut::<Context>()
            .and_then(|mut c| c.save_wanted.take())
    }

    /// The saved game game code asked to load, by name, once its tick has
    /// run: the caller reads it and calls [`Bridge::load_game`].
    pub fn take_load_wanted(&mut self) -> Option<String> {
        self.lua
            .app_data_mut::<Context>()
            .and_then(|mut c| c.load_wanted.take())
    }

    /// Lends `world` to game code while `read` runs, between ticks, as a
    /// tick does: Cas asks whether an entity is still there whenever a
    /// field holding one is read, and only the world can say.
    fn lending<T>(&self, world: &mut World, read: impl FnOnce(&Self) -> T) -> T {
        self.lend(world);
        self.guard.start();
        let answer = read(self);
        self.guard.end();
        self.lend(world);
        answer
    }

    /// Swaps `world` with the one game code works on.
    fn lend(&self, world: &mut World) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            std::mem::swap(&mut context.world, world);
        }
    }

    /// The modules on entity `id` while the game runs, in the order they
    /// were put on, each with its fields' values now, `world` lent so an
    /// entity in a field is known: for Properties to show them live. None
    /// when nothing runs.
    pub fn live_modules(&self, id: EntityId, world: &mut World) -> Vec<LiveModule> {
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return Vec::new();
            };
            let Ok(on) = cas.owned.call::<Vec<mlua::Table>>(to_number(id)) else {
                return Vec::new();
            };
            on.into_iter()
                .filter_map(|table| live(&cas.game.fields(), cas::host::Module(table)))
                .collect()
        })
    }

    /// The single modules called `names` (the game's code for the whole
    /// game, not the engine's own) while the game runs, each with its
    /// fields' values now: for Properties to show them live. None when
    /// nothing runs; a name that isn't a single module is left out.
    pub fn live_singles(&self, names: &[String], world: &mut World) -> Vec<LiveModule> {
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return Vec::new();
            };
            let fields = cas.game.fields();
            names
                .iter()
                .filter_map(|name| live(&fields, fields.single(name).ok()?))
                .collect()
        })
    }

    /// Gives the field `field` of the single module `single` `value`, while
    /// the game runs, as game code would; or why not, in plain words.
    pub fn set_single_field(
        &mut self,
        single: &str,
        field: &str,
        value: &cas::host::Value,
        world: &mut World,
    ) -> Result<(), String> {
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return Err("the game has no Cas code running".into());
            };
            let fields = cas.game.fields();
            let module = fields.single(single).map_err(|refused| refused.0)?;
            fields
                .set(&module, field, value)
                .map_err(|refused| refused.0)
        })
    }

    /// Gives the field `field` of the `at`th module on entity `id` (in the
    /// order [`Bridge::live_modules`] gives) `value`, while the game runs,
    /// as game code would; or why not, in plain words. A value that doesn't
    /// fit the field changes nothing.
    pub fn set_live_field(
        &mut self,
        id: EntityId,
        at: usize,
        field: &str,
        value: &cas::host::Value,
        world: &mut World,
    ) -> Result<(), String> {
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return Err("the game has no Cas code running".into());
            };
            let on: Vec<mlua::Table> = cas.owned.call(to_number(id)).map_err(|e| e.to_string())?;
            let Some(table) = on.into_iter().nth(at) else {
                return Err("that component is gone".into());
            };
            cas.game
                .fields()
                .set(&cas::host::Module(table), field, value)
                .map_err(|refused| refused.0)
        })
    }

    /// The entity a stand-in's handle names, as Cas hands it back with a
    /// field's value (`Value::StandIn`), if it's an entity still in `world`.
    pub fn entity_of(world: &World, handle: &cas::host::Handle) -> Option<EntityId> {
        match handle {
            cas::host::Handle::Int(n) => context::from_number(world, *n as f64),
            cas::host::Handle::Float(n) => context::from_number(world, *n),
            cas::host::Handle::Text(_) => None,
        }
    }

    /// What's inside zone `zone`, as the last tick began, in the order of
    /// their numbers: for Properties to show while playing.
    pub fn inside(&self, zone: EntityId) -> Vec<EntityId> {
        self.lua
            .app_data_ref::<Context>()
            .map(|c| {
                c.inside
                    .iter()
                    .filter(|(z, _)| *z == zone)
                    .map(|(_, what)| *what)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The number of the last tick run (0 before the first).
    pub fn last_tick(&self) -> u64 {
        self.lua.app_data_ref::<Context>().map_or(0, |c| c.tick)
    }

    /// Every module on `world`'s entities, for a saved game: `order` is the
    /// entities as the level file numbers them, which a field holding one is
    /// saved by.
    pub fn saved_modules(
        &self,
        world: &mut World,
        order: &[EntityId],
    ) -> Result<Vec<crate::saves::SavedEntity>, ScriptError> {
        let number = numbered(order);
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return Ok(Vec::new());
            };
            let fields = cas.game.fields();
            let mut kept = Vec::new();
            for (entity, id) in order.iter().enumerate() {
                let on: Vec<mlua::Table> = cas.owned.call(to_number(*id))?;
                let modules: Vec<_> = on
                    .into_iter()
                    // One destroyed by its own code is gone: nothing to keep.
                    .filter_map(|table| fields.snapshot(&cas::host::Module(table)).ok())
                    .map(|snapshot| crate::saves::SavedModule::of(&snapshot, &number))
                    .collect();
                if !modules.is_empty() {
                    kept.push(crate::saves::SavedEntity { entity, modules });
                }
            }
            Ok(kept)
        })
    }

    /// The single modules `wanted`, for a saved game, an entity by its place in
    /// `order` as [`Bridge::saved_modules`] has it, but for what their code
    /// writes out for good. One that can't be kept is said.
    pub fn saved_singles(
        &self,
        wanted: &[crate::code::Single],
        world: &mut World,
        order: &[EntityId],
    ) -> Vec<crate::saves::SavedModule> {
        let number = numbered(order);
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return Vec::new();
            };
            let fields = cas.game.fields();
            let keep = |single: &crate::code::Single| {
                let kept = fields.single(&single.name);
                match kept.and_then(|m| fields.snapshot(&m)) {
                    Ok(mut kept) => {
                        kept.fields.retain(|(n, _)| !single.fixed.contains(n));
                        Some(crate::saves::SavedModule::of_single(kept, &number))
                    }
                    Err(why) => {
                        let name = &single.name;
                        let said = format!("{name} isn't in the saved game: {}\n", why.0);
                        bridge.printed.borrow_mut().push_str(&said);
                        None
                    }
                }
            };
            wanted.iter().filter_map(keep).collect()
        })
    }

    /// Puts each of `singles`, as saved, back into the game's single modules,
    /// its entities those of `ids`: before the level's own code starts, which
    /// can read them. What doesn't fit the game's code now is said, and stays
    /// as it is.
    pub fn load_singles(
        &mut self,
        world: &mut World,
        ids: &[EntityId],
        singles: &[crate::saves::SavedModule],
    ) {
        let printed = &self.printed;
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return;
            };
            let there: Vec<Option<EntityId>> = ids.iter().copied().map(Some).collect();
            let entity = |n: usize| cas.saved_entity(&there, n);
            let fields = cas.game.fields();
            for saved in singles {
                let snapshot = saved.snapshot(&entity);
                let put = fields.single(&saved.module);
                if let Err(why) = put.and_then(|module| fields.restore(&module, &snapshot)) {
                    let said = format!("The saved {} wasn't put back: {}\n", saved.module, why.0);
                    printed.borrow_mut().push_str(&said);
                }
            }
        });
    }

    /// Loads a saved game: the level `left` is left (its modules destroyed,
    /// code for the whole game kept), with whatever was holding the game and
    /// the conversation running, and each of `modules` is put on its entity
    /// of `world` (`ids`, by their numbers in the level file) at once, its
    /// `init` run, then its saved fields and state put back as Cas keeps
    /// them. What doesn't fit the game's code now is said, and passed over.
    /// The links made in the editor are made at the next tick. No `exit`
    /// runs: everything is as it was saved, code for the whole game too.
    pub fn load_game(
        &mut self,
        left: &World,
        world: &mut World,
        ids: &[EntityId],
        modules: &[crate::saves::SavedEntity],
        light: [f32; 3],
        look: Option<String>,
    ) -> Result<(), ScriptError> {
        self.leave(left, &|_| true)?;
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.let_go();
            // Nothing laid over the game before is left over the one loaded.
            context.laid = Default::default();
            context.look = look;
            context.light = light.map(|v| {
                if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    1.0
                }
            });
        }
        let there: Vec<Option<EntityId>> = ids.iter().copied().map(Some).collect();
        self.put_back(world, &[(&there, modules)])?;
        self.link_all(world);
        Ok(())
    }

    /// Waits to make every link `world`'s entities send, at the next tick.
    fn link_all(&mut self, world: &World) {
        if let Some(cas) = &mut self.cas {
            for (id, entity) in world.iter() {
                let links = entity.links.iter().map(|link| (id, link.clone()));
                cas.linking.extend(links);
            }
        }
    }

    /// Goes from the level `left` to `world`: `modules` are put on `world`'s
    /// entities as [`Bridge::load_game`] puts them (each group with its
    /// entities by their numbers, none for one left behind). What `arrived`
    /// already stands in hasn't just come in, so coming out of a door never
    /// goes straight back through it; nor has anything in a level `kept`
    /// as it was, whose links are made again too. The modules' `exit` runs
    /// only in a level that's thrown away, and not for `ends_without`, those
    /// who go on: nothing leaves its state by waiting, or by going along.
    pub fn visit(
        &mut self,
        left: &World,
        world: &mut World,
        modules: &[(&[Option<EntityId>], &[crate::saves::SavedEntity])],
        arrived: &BTreeSet<EntityId>,
        kept: bool,
        ends_without: Option<&BTreeSet<EntityId>>,
    ) -> Result<(), ScriptError> {
        self.leave(left, &|id| ends_without.is_none_or(|on| on.contains(&id)))?;
        self.put_back(world, modules)?;
        if kept {
            self.link_all(world);
        }
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            let mut inside = world.inside(context.per_unit);
            inside.retain(|(zone, who)| kept || arrived.contains(who) || arrived.contains(zone));
            context.inside = inside;
        }
        Ok(())
    }

    /// Tells game code on the next tick, before anything else, that the kept
    /// level `level` was come back to after `seconds`.
    pub fn came_back(&mut self, level: &str, seconds: f64) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.came_back = Some((level.to_string(), seconds));
        }
    }

    /// Puts each group's modules on its entities of `world`, their `init`
    /// run, then their saved values put back.
    fn put_back(
        &mut self,
        world: &mut World,
        groups: &[(&[Option<EntityId>], &[crate::saves::SavedEntity])],
    ) -> Result<(), ScriptError> {
        // What an `init` does to entities is done to a copy: the saved ones
        // are as they were saved.
        let mut scratch = world.clone();
        self.lend(&mut scratch);
        let mut made = Vec::new();
        for (ids, modules) in groups {
            made.push(self.put_saved(ids, modules).map(|put| (*ids, put)));
        }
        self.lend(&mut scratch);
        let Some(cas) = &mut self.cas else {
            return Ok(());
        };
        self.guard.start();
        let forgot = scratch
            .iter()
            .filter(|(id, _)| world.get(*id).is_none())
            .try_for_each(|(id, _)| cas.forget.call::<()>(to_number(id)));
        self.guard.end();
        forgot?;
        let made = made.into_iter().collect::<Result<Vec<_>, _>>()?;
        let printed = &self.printed;
        self.lending(world, |bridge| {
            let Some(cas) = &bridge.cas else {
                return;
            };
            for (ids, put) in &made {
                let entity = |n: usize| cas.saved_entity(ids, n);
                for (module, saved) in put {
                    let snapshot = saved.snapshot(&entity);
                    if let Err(why) = cas.game.fields().restore(module, &snapshot) {
                        printed.borrow_mut().push_str(&format!(
                            "A saved {}'s values weren't all put back: {why:?}\n",
                            saved.module
                        ));
                    }
                }
            }
        });
        Ok(())
    }

    /// Puts each of `modules` on its entity, its `init` run: each made, with
    /// what was saved of it.
    fn put_saved<'a>(
        &mut self,
        ids: &[Option<EntityId>],
        modules: &'a [crate::saves::SavedEntity],
    ) -> Result<Vec<(cas::host::Module, &'a crate::saves::SavedModule)>, ScriptError> {
        let mut made = Vec::new();
        let Some(cas) = &mut self.cas else {
            return Ok(made);
        };
        for on in modules {
            let Some(Some(id)) = ids.get(on.entity) else {
                continue;
            };
            for saved in &on.modules {
                let fields = self.lua.create_table()?;
                fields.set("entity", cas.entity.call::<Value>(to_number(*id))?)?;
                self.guard.start();
                let put = cas.game.attach_with(&saved.module, fields, &[]);
                self.guard.end();
                let module = match put {
                    Ok(module) => module,
                    Err(stop) => {
                        self.printed.borrow_mut().push_str(&format!(
                            "A saved {} wasn't put back: {}\n",
                            saved.module,
                            stopped(&stop, &cas.names, "")
                        ));
                        continue;
                    }
                };
                cas.own.call::<()>((to_number(*id), module.0.clone()))?;
                cas.on.insert((*id, saved.module.clone()), module.clone());
                made.push((module, saved));
            }
        }
        Ok(made)
    }

    /// Shows the screens `names` (as a level starts with them), as
    /// `Screens.show` does.
    pub fn show_screens(&mut self, names: &[String]) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            // A level's screens start as they're made, each time it starts
            // (the same level again too); others keep what code set.
            for name in names {
                context.screens.start_afresh(name);
            }
            context.screens.shown.extend(names.iter().cloned());
        }
    }

    /// The screens as a new level starts, after a level change: every
    /// screen shown in the level left is hidden (the level's own and those
    /// code showed), but for the dialogue box while a conversation goes
    /// on and the screens set to stay when the level changes, then the new level's `names` are shown as at Play. Code shows
    /// again what it wants in the new level.
    pub fn screens_for_new_level(&mut self, names: &[String]) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            let talking = context.dialogue.talk.is_some();
            let gone: Vec<String> = context
                .screens
                .shown
                .iter()
                .filter(|n| !(talking && n.as_str() == crate::dialogue_box::SCREEN))
                .filter(|n| {
                    !context
                        .screen_files
                        .iter()
                        .any(|(name, screen)| name == *n && screen.stays)
                })
                .cloned()
                .collect();
            for name in gone {
                context.screens.shown.remove(&name);
            }
        }
        self.show_screens(names);
    }

    /// The game's lines in each of its languages, the main one first: the
    /// player's language starts as the main one, unless it's one of them.
    pub fn set_translations(&mut self, translations: crate::lines::Translations) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            let known = translations
                .languages
                .iter()
                .any(|(code, _)| *code == context.language);
            if !known {
                context.language = translations.main().unwrap_or_default().to_string();
            }
            context.translations = translations;
        }
    }

    /// The game's conversations, each with its name.
    pub fn set_conversations(
        &mut self,
        conversations: Vec<(String, crate::conversations::Conversation)>,
    ) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.dialogue.conversations = conversations.into_iter().collect();
        }
    }

    /// Each speaker's portrait, by name: a picture's ID.
    pub fn set_portraits(&mut self, portraits: BTreeMap<String, String>) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.dialogue.portraits = portraits;
        }
    }

    /// The conversation running, as the player sees it, if one is.
    pub fn dialogue(&self) -> Option<Showing> {
        let context = self.lua.app_data_ref::<Context>()?;
        dialogue::showing(&context)
    }

    /// Whether a conversation goes on.
    pub fn is_talking(&self) -> bool {
        self.lua
            .app_data_ref::<Context>()
            .is_some_and(|c| c.dialogue.talk.is_some())
    }

    /// The player's language, by its code.
    pub fn language(&self) -> String {
        self.lua
            .app_data_ref::<Context>()
            .map(|c| c.language.clone())
            .unwrap_or_default()
    }

    /// The game's screens, each by its name, as their files have them: what
    /// texts type out at, and with what sound.
    pub fn set_screens(&mut self, screens: &[(String, crate::screens::Screen)]) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.screen_files = screens.to_vec();
        }
    }

    /// Starts a level's `music`, as `Sound.playMusic` would, ahead of
    /// anything game code has asked of sound since: music its code starts
    /// as the level does plays instead. No music leaves what plays alone. It
    /// takes over from what plays over `fade` seconds.
    pub fn start_music(&mut self, music: Option<&crate::world::LevelMusic>, fade: f32) {
        let Some(music) = music else {
            return;
        };
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.sounds.insert(
                0,
                SoundAsk::Music {
                    sound: music.sound.clone(),
                    volume: music.volume,
                    fade,
                },
            );
        }
    }

    /// The screens shown, and what game code set on them, to draw.
    pub fn screen_state(&self) -> ScreenState {
        self.lua
            .app_data_ref::<Context>()
            .map(|c| c.screens.clone())
            .unwrap_or_default()
    }

    /// How loud the player has everything, the music and the sounds, each 0
    /// to 1.
    pub fn volumes(&self) -> [f32; 3] {
        self.lua.app_data_ref::<Context>().map_or([1.0; 3], |c| {
            [
                c.settings.volume,
                c.settings.music_volume,
                c.settings.sounds_volume,
            ]
        })
    }

    /// How big the player has words and whole screens.
    pub fn sizes(&self) -> crate::screens::Sizes {
        let context = self.lua.app_data_ref::<Context>();
        context.map_or_else(Default::default, |c| crate::screens::Sizes {
            text: c.settings.text_size,
            screen: c.settings.screen_size,
        })
    }

    /// What game code asked of sound since this was last taken, in order:
    /// the editor plays it. Nothing is played here, so a game runs the same
    /// with no sound card.
    pub fn take_sounds(&mut self) -> Vec<SoundAsk> {
        self.lua
            .app_data_mut::<Context>()
            .map(|mut c| std::mem::take(&mut c.sounds))
            .unwrap_or_default()
    }

    /// Starts (`on`) or stops noting the line traces game code makes, for
    /// the editor to draw them (Show › Line traces). Off, nothing is kept.
    pub fn note_traces(&mut self, on: bool) {
        if let Some(mut c) = self.lua.app_data_mut::<Context>() {
            match (on, c.traces.is_some()) {
                (true, false) => c.traces = Some(Vec::new()),
                (false, true) => c.traces = None,
                _ => {}
            }
        }
    }

    /// The line traces game code made since this was last taken, in
    /// order, while they're being noted; at most
    /// 4,096, the rest left out.
    pub fn take_traces(&mut self) -> Vec<TraceSeen> {
        self.lua
            .app_data_mut::<Context>()
            .and_then(|mut c| c.traces.as_mut().map(std::mem::take))
            .unwrap_or_default()
    }

    /// The project's moments, each by its name and its file's key.
    pub fn set_moments(&mut self, made: Vec<(String, String, crate::moments::Moment)>) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.moments_made.set(made);
        }
    }

    /// The moment whose file's key is `key` changed while the game runs:
    /// felt from its next play.
    pub fn change_moment(&mut self, key: &str, moment: crate::moments::Moment) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.moments_made.change(key, moment);
        }
    }

    /// The effects game code asked for since this was last taken, in
    /// order: the editor plays them. None is drawn here.
    pub fn take_effects(&mut self) -> Vec<EffectAsk> {
        self.lua
            .app_data_mut::<Context>()
            .map(|mut c| std::mem::take(&mut c.effects))
            .unwrap_or_default()
    }

    /// The visit to another level game code asked for, once its tick has
    /// run: the caller makes it with [`Bridge::visit`].
    pub fn take_visit_wanted(&mut self) -> Option<Visit> {
        self.lua
            .app_data_mut::<Context>()
            .and_then(|mut c| c.visit_wanted.take())
    }

    /// The level game code asked to go to, by name, once its tick has run:
    /// the caller reads it and calls [`Bridge::leave_level`].
    pub fn take_level_wanted(&mut self) -> Option<String> {
        self.lua
            .app_data_mut::<Context>()
            .and_then(|mut c| c.level_wanted.take())
    }

    /// Leaves the level `world` was: every module on its entities is
    /// destroyed (their `exit` runs, their entities still there), as Cas's
    /// `destroy` does. Single
    /// modules, code for the whole game, are kept. The caller then gives
    /// the next level's entities their components ([`Bridge::put_on_with`])
    /// and links, made at the next tick.
    pub fn leave_level(&mut self, world: &World) -> Result<(), ScriptError> {
        self.leave(world, &|_| false)
    }

    /// [`Self::leave_level`], with no `exit` for those `quiet` says.
    fn leave(
        &mut self,
        world: &World,
        quiet: &dyn Fn(EntityId) -> bool,
    ) -> Result<(), ScriptError> {
        // What an `exit` does to entities is done to a copy: the level is
        // over, or waits as it was.
        let mut leaving = world.clone();
        self.lend(&mut leaving);
        let mut ended = Ok(());
        if let Some(cas) = &self.cas {
            self.guard.start();
            for (id, _) in world.iter() {
                ended = ended.and(cas.finish.call::<()>((to_number(id), quiet(id))));
            }
            self.guard.end();
        }
        self.lend(&mut leaving);
        let Some(cas) = &mut self.cas else {
            return Ok(());
        };
        cas.waiting.clear();
        cas.linking.clear();
        cas.on.clear();
        self.guard.start();
        // Those an `exit` made too.
        let all = leaving.iter().chain(world.iter());
        for (id, _) in all {
            ended = ended.and(cas.forget.call::<()>(to_number(id)));
        }
        self.guard.end();
        ended?;
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.forget_level_change();
            context.moments_made.leave();
            context.rumbles = Default::default();
            context.inside.clear();
            context.told.clear();
            context.swings.clear();
            context.made_links.clear();
        }
        Ok(())
    }

    /// The project's saved entities game code can make with
    /// `World.make`, by name (as `EntityFile` names them).
    pub fn set_things(&mut self, things: Things) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.things = things;
        }
    }

    /// Puts a new module of the template `module` on `entity`, with
    /// `entity` filled in: game code written in Cas only. It's made at the
    /// start of the next tick, before game code runs.
    pub fn put_on(&mut self, entity: EntityId, module: &str) {
        self.put_on_with(entity, module, Vec::new());
    }

    /// As [`Bridge::put_on`], with `values` given to its fields before its
    /// `init` runs: each field's name, what it holds and the value chosen,
    /// which must fit it ([`crate::code::Type::fits`]); a field whose type
    /// the editor doesn't set is passed over.
    pub fn put_on_with(
        &mut self,
        entity: EntityId,
        module: &str,
        values: Vec<(String, crate::code::Type, crate::code::Saved)>,
    ) {
        if let Some(cas) = &mut self.cas {
            let given = values
                .into_iter()
                .filter_map(|(name, ty, saved)| Some((name, things::given(&ty, saved)?)))
                .collect();
            cas.waiting.push((entity, module.to_string(), given));
        }
    }

    /// Makes `link`, sent by `entity`, as Cas's `link` written in code
    /// makes one: at the start of the next tick, once the modules waiting
    /// are on their entities. One that can't be made (an entity, component,
    /// event or method that isn't there, or a method that doesn't take what
    /// the event carries) is said in the Console with why, and the game goes
    /// on without it.
    pub fn link_from(&mut self, entity: EntityId, link: crate::links::Link) {
        if let Some(cas) = &mut self.cas {
            cas.linking.push((entity, link));
        }
    }

    /// The project's names and tables now, for code taken in while it
    /// plays: a sound, a saved entity or a tag added since Play is known to
    /// the new code. Whether the library changed.
    pub fn take_new_names(
        &mut self,
        names: &Names,
        tables: &[(String, crate::tables::Table)],
    ) -> bool {
        let Some(cas) = &mut self.cas else {
            return false;
        };
        let (actions, clips, tiles) = &cas.made_from;
        let (library, _) = library_with_tables(actions, clips, tiles, names, tables);
        if library == cas.library {
            return false;
        }
        cas.library = library;
        true
    }

    /// Puts new code into the game while it runs, between two ticks, as
    /// Cas's host tools do: `source` (named `name`) and `others` as
    /// [`Bridge::cas_with_tables`] takes them, with the library the game
    /// started with, or the one [`Bridge::take_new_names`] made since. Every module keeps its fields' values; new fields get
    /// their starting values; the top of the file doesn't run again. With
    /// mistakes, nothing changes and the game goes on with the code it had.
    pub fn reload(
        &mut self,
        source: &str,
        name: &str,
        others: &[(String, String)],
    ) -> Result<Reloaded, ScriptError> {
        let Some(cas) = &mut self.cas else {
            return Err(ScriptError(
                "only game code written in Cas can take new code".to_string(),
            ));
        };
        let mut files = cas::project::InMemory::default();
        files.files.insert(LIBRARY.to_string(), cas.library.clone());
        for (file, text) in others {
            files.files.insert(file.clone(), text.clone());
        }
        let built = cas::project::translate_hosted_for_editor(
            name,
            crate::code::cas_main_name(name),
            source,
            &mut files,
            &host(),
            &cas.game.reload_editing(),
        );
        self.guard.start();
        let done = cas.game.reload(&built);
        self.guard.end();
        let names = built.names.clone();
        match done.map_err(|stop| ScriptError(stopped(&stop, &names, name)))? {
            cas::host::Reload::In { report, .. } => {
                cas.names = names;
                cas.running = (source.to_string(), others.to_vec());
                let lines = report
                    .changed
                    .iter()
                    .chain(&report.reset)
                    .chain(&report.dropped)
                    .map(|entry| entry.message.clone())
                    .collect();
                Ok(Reloaded::In {
                    summary: report.summary(),
                    lines,
                })
            }
            cas::host::Reload::Mistakes {
                mistakes, message, ..
            } => Ok(Reloaded::Mistakes {
                message,
                mistakes: mistakes
                    .iter()
                    .map(|m| {
                        let file = names.get(m.pos.file).map_or(name, String::as_str);
                        format!("{}: {}", file_and_line(file, m.pos.line), m.message)
                    })
                    .collect(),
            }),
        }
    }

    /// Whether the code running is `source` with `others`, as given when
    /// the game started or new code last went in.
    pub fn runs(&self, source: &str, others: &[(String, String)]) -> bool {
        self.cas
            .as_ref()
            .is_some_and(|v| v.running.0 == source && v.running.1 == others)
    }

    /// Luau with only what game code may use, its time limit, and the
    /// engine table, locked.
    fn ready(seed: u64) -> Result<Self, ScriptError> {
        // Cas's runtime needs coroutines (for waiting code) and `debug`
        // (for the line a problem is on); neither reaches the computer.
        let lua = Lua::new_with(
            StdLib::TABLE
                | StdLib::STRING
                | StdLib::MATH
                | StdLib::UTF8
                | StdLib::BIT
                | StdLib::COROUTINE
                | StdLib::DEBUG,
            LuaOptions::default(),
        )?;
        lua.set_memory_limit(MEMORY_LIMIT)?;
        let globals = lua.globals();
        // What would let the same game run differently: the computer's
        // own random numbers, memory counts.
        for name in ["collectgarbage", "gcinfo", "print", "require"] {
            globals.set(name, Value::Nil)?;
        }
        let math: mlua::Table = globals.get("math")?;
        math.set("random", Value::Nil)?;
        math.set("randomseed", Value::Nil)?;
        globals.set("engine", host::engine_table(&lua)?)?;
        lua.set_app_data(Context {
            world: World::default(),
            frame: Frame::default(),
            tick: 0,
            random: Random::new(seed),
            changed: context::Changed::default(),
            ticks_per_second: TICKS_PER_SECOND,
            clips: BTreeMap::new(),
            clips_files: BTreeMap::new(),
            told: Vec::new(),
            inside: BTreeSet::new(),
            per_unit: PIXELS_PER_UNIT,
            made_links: Vec::new(),
            things: BTreeMap::new(),
            spent: Vec::new(),
            level_wanted: None,
            menus: Default::default(),
            in_box: None,
            kept_words: Vec::new(),
            laid: Default::default(),
            moments_made: Default::default(),
            visit_wanted: None,
            screens: ScreenState::default(),
            pointing: crate::pointing::Pointing::default(),
            light: [1.0; 3],
            look: None,
            holds: std::collections::BTreeSet::new(),
            screen_files: Vec::new(),
            translations: crate::lines::Translations::default(),
            language: String::new(),
            dialogue: Default::default(),
            settings: Default::default(),
            window_own: Default::default(),
            features: Default::default(),
            rumbles: Default::default(),
            settings_changed: false,
            typed_out: Vec::new(),
            came_back: None,
            skeletons: BTreeMap::new(),
            saves: None,
            save_wanted: None,
            load_wanted: None,
            sounds: Vec::new(),
            effects: Vec::new(),
            traces: None,
            flow_runs: None,
            swings: std::collections::BTreeMap::new(),
        });
        // Game code that never ends is stopped after `TIME_LIMIT`.
        let guard = Rc::new(guard::Guard::on(&lua));
        // From here, the libraries and the engine table can't be changed.
        lua.sandbox(true)?;
        Ok(Self {
            lua,
            started: false,
            guard,
            cas: None,
            stops: None,
            printed: Rc::default(),
        })
    }

    /// Runs the game at `ticks_per_second` ticks a second (60 unless the
    /// game's settings say otherwise, kept within
    /// [`crate::TICKS_A_SECOND_RANGE`]): one tick's length, `delta`, and
    /// the game's time follow it.
    pub fn set_ticks_per_second(&mut self, ticks_per_second: u32) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.ticks_per_second = crate::ticks_a_second(ticks_per_second);
        }
    }

    /// The project's skeletons, by their files' IDs, each with its name:
    /// what entities wear, for game code's bones.
    pub fn set_skeletons(
        &mut self,
        skeletons: BTreeMap<String, (String, crate::skeletons::Skeleton)>,
    ) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.skeletons = skeletons;
        }
    }

    /// How the player wants the game's window, by the options screen.
    pub fn window_chosen(&self) -> Window {
        self.lua
            .app_data_ref::<Context>()
            .map(|c| c.settings.window.clone())
            .unwrap_or_default()
    }

    /// How strongly the gamepad rumbles now, 0 to 1: never when the player
    /// turned it off.
    pub fn rumble(&self) -> f32 {
        self.lua.app_data_ref::<Context>().map_or(0.0, |c| {
            if c.settings.rumble {
                c.rumbles.now(c.tick)
            } else {
                0.0
            }
        })
    }

    /// The player went to full screen or back by keys: kept as the options
    /// screen would.
    pub fn choose_full_screen(&mut self, on: bool) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.keep_window(|window| window.full_screen = Some(on));
        }
    }

    /// The game's picture is `resolution` pixels, which screens are laid
    /// out on.
    pub fn set_resolution(&mut self, resolution: [u32; 2]) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.menus.resolution = Some(resolution);
        }
    }

    /// Measures tile maps' cells at `per_unit` of the game's pixels a world
    /// unit (16 unless the game's settings say otherwise, kept from 1 to
    /// 256), as they're drawn, so a world point finds the cell it's in.
    pub fn set_pixels_per_unit(&mut self, per_unit: f32) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.per_unit = if per_unit.is_finite() {
                per_unit.clamp(1.0, 256.0)
            } else {
                PIXELS_PER_UNIT
            };
        }
    }

    /// The lines game code finished printing since this was last asked,
    /// its problems among them; a line not yet finished waits for its end.
    pub fn take_printed(&mut self) -> Vec<String> {
        self.take_said().into_iter().map(|(_, line)| line).collect()
    }

    /// The lines game code finished printing since this was last asked,
    /// each with whether it's a problem game code carried on past (a
    /// module's code stopped by a mistake while running) rather than
    /// printed.
    pub fn take_said(&mut self) -> Vec<(Said, String)> {
        let mut printed = self.printed.borrow_mut();
        let Some(end) = printed.rfind('\n') else {
            return Vec::new();
        };
        let finished: String = printed.drain(..=end).collect();
        finished
            .lines()
            .map(|line| {
                if let Some(problem) = line.strip_prefix(PROBLEM) {
                    (Said::Problem, problem.to_string())
                } else if let Some(warning) = line.strip_prefix(WARNING) {
                    (Said::Warning, warning.to_string())
                } else {
                    (Said::Printed, line.to_string())
                }
            })
            .collect()
    }

    /// Reads the game's own numbers that models' animations go by, each a field
    /// of a component, `Hero.aims`, on the model's entity or one it's on.
    fn read_numbers(&self, world: &mut World) {
        let wanted = world.wanted_numbers3();
        let Some(cas) = self.cas.as_ref().filter(|_| !wanted.is_empty()) else {
            return;
        };
        let fields = cas.game.fields();
        let read = |id: EntityId, component: &str, field: &str| {
            let on: Vec<mlua::Table> = cas.owned.call(to_number(id)).ok()?;
            let mut on = on.into_iter().map(cas::host::Module);
            let own = on.find(|own| own.name().as_deref() == Some(component))?;
            match fields.get(&own, field).ok()? {
                cas::host::Value::Int(n) => Some(n as f32),
                cas::host::Value::Float(n) => Some(n as f32),
                cas::host::Value::Bool(on) => Some(f32::from(u8::from(on))),
                _ => None,
            }
        };
        for (id, name) in wanted {
            let Some((component, field)) = name.split_once('.') else {
                continue;
            };
            let mut on = Some(id);
            let mut value = None;
            while let Some(at) = on.filter(|_| value.is_none()) {
                value = read(at, component, field);
                on = world.get(at).and_then(|entity| entity.parent());
            }
            world.set_number3(id, name, value.unwrap_or(0.0));
        }
    }

    /// Runs one tick of game code on `world`, with the input's `frame`,
    /// the tick being number `tick` (the first is 1). Runs `start()` first
    /// if it hasn't run. Gives the entities game code changed, in order.
    /// The world is handed back whatever happens, as the code left it.
    pub fn tick(
        &mut self,
        world: &mut World,
        frame: &Frame,
        tick: u64,
    ) -> Result<Vec<EntityId>, ScriptError> {
        self.read_numbers(world);
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.world = std::mem::take(world);
            context.frame = frame.clone();
            context.tick = tick;
            context.changed.clear();
            context.lay_over();
            context.feel_moments();
            context.hold_still();
            context.show_box();
            context.type_out();
            context.menus_or_typing();
            context.hear();
            context.strike();
            context.notice();
            context.point();
            context.fly();
            context.travel();
            context.walk_ways();
            context.simulate();
            context.walk();
            context.rooms();
        }
        // The player moving a conversation on, before game code's tick.
        self.guard.start();
        let played = dialogue::play(&self.lua);
        self.guard.end();
        // A problem there still hands the world back, below.
        let ran = played
            .map_err(|why| ScriptError(why.to_string()))
            .and_then(|()| self.run_tick());
        let changed = match self.lua.app_data_mut::<Context>() {
            Some(mut context) => {
                // Once everything's where it is this tick.
                let seconds = context.delta() as f32;
                context.world.reach3(seconds);
                let mut printed = self.printed.borrow_mut();
                for problem in std::mem::take(&mut context.dialogue.problems) {
                    if !printed.is_empty() && !printed.ends_with('\n') {
                        printed.push('\n');
                    }
                    printed.push(PROBLEM);
                    printed.push_str(&problem);
                    printed.push('\n');
                }
                drop(printed);
                // Settings changed this tick, written once.
                if std::mem::take(&mut context.settings_changed) {
                    context.write_settings();
                }
                *world = std::mem::take(&mut context.world);
                context.changed.take()
            }
            None => Vec::new(),
        };
        ran?;
        Ok(changed)
    }

    /// Holds still every module on what doesn't run now, and lets the rest
    /// go, before game code's frame.
    fn hold_modules(&mut self) -> Result<(), ScriptError> {
        let Some(cas) = &mut self.cas else {
            return Ok(());
        };
        let Some(context) = self.lua.app_data_ref::<Context>() else {
            return Ok(());
        };
        if !context.world.held && !cas.holding {
            return Ok(());
        }
        cas.holding = context.world.held;
        let everyone: Vec<(f64, Vec<Table>)> = cas
            .everyone
            .call::<Vec<Table>>(())?
            .into_iter()
            .map(|one| Ok((one.get(1)?, one.get(2)?)))
            .collect::<mlua::Result<_>>()?;
        for (number, modules) in everyone {
            let Some(id) = context::from_number(&context.world, number) else {
                continue;
            };
            let hold = !context.world.runs(id);
            for module in modules {
                // One its own code destroyed has nothing to hold.
                let _ = cas.game.hold(&module, hold);
            }
        }
        Ok(())
    }

    /// The colour the whole picture is tinted with (`World.setLight`):
    /// white unless game code set it.
    pub fn light(&self) -> [f32; 3] {
        self.lua
            .app_data_ref::<Context>()
            .map_or([1.0; 3], |c| c.light)
    }

    /// The look everything that has it is shown in (`World.setLook`): none
    /// unless game code set one.
    pub fn look(&self) -> Option<String> {
        self.lua.app_data_ref::<Context>()?.look.clone()
    }

    /// The colour over the level, under its screens, and how solid it is
    /// (`Camera.flash`).
    pub fn flashing(&self) -> Option<[f32; 4]> {
        self.lua.app_data_ref::<Context>()?.laid.flashing()
    }

    /// The colour over everything, screens and all, and how solid it is
    /// (`Camera.fadeOut`).
    pub fn faded(&self) -> Option<[f32; 4]> {
        self.lua.app_data_ref::<Context>()?.laid.faded()
    }

    /// How fast the game runs now (`World.slow`, `World.freeze`): 1 as
    /// usual, 0 not at all.
    pub fn speed(&self) -> f64 {
        self.lua
            .app_data_ref::<Context>()
            .map_or(1.0, |c| c.laid.speed())
    }

    /// Tells it `seconds` of the player's time have gone by while playing,
    /// which a slow moment is counted in.
    pub fn time_passed(&mut self, seconds: f64) {
        if let Some(mut context) = self.lua.app_data_mut::<Context>() {
            context.laid.time_passed(seconds);
        }
    }

    /// Whether game code holds the game still (`World.hold`).
    pub fn is_held(&self) -> bool {
        self.lua
            .app_data_ref::<Context>()
            .is_some_and(|c| !c.holds.is_empty())
    }

    fn run_tick(&mut self) -> Result<(), ScriptError> {
        if let Some(cas) = &mut self.cas {
            let waiting = std::mem::take(&mut cas.waiting);
            for (entity, module, given) in waiting {
                let fields = self.lua.create_table()?;
                fields.set("entity", cas.entity.call::<Value>(to_number(entity))?)?;
                let values: Vec<(&str, cas::host::Value)> = given
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.clone()))
                    .collect();
                self.guard.start();
                let put = cas.game.attach_with(&module, fields, &values);
                self.guard.end();
                let put = put.map_err(|stop| {
                    ScriptError(format!(
                        "putting {module} on an entity: {}",
                        stopped(&stop, &cas.names, "")
                    ))
                })?;
                cas.own.call::<()>((to_number(entity), put.0.clone()))?;
                cas.on.insert((entity, module), put);
            }
            // And those of what game code made since the last tick.
            if let Some(mut context) = self.lua.app_data_mut::<Context>() {
                cas.linking.append(&mut context.made_links);
            }
            for (sender, link) in std::mem::take(&mut cas.linking) {
                if let Err(why) = make_link(cas, sender, &link) {
                    self.printed.borrow_mut().push_str(&format!(
                        "The link {} → {}.{} wasn't made: {why}\n",
                        if link.from == crate::links::ENTITY {
                            link.event.clone()
                        } else {
                            format!("{}.{}", link.from, link.event)
                        },
                        link.module,
                        link.method
                    ));
                }
            }
            // A level come back to catches up before anything happens in it.
            let back = self
                .lua
                .app_data_mut::<Context>()
                .and_then(|mut c| c.came_back.take());
            if let Some((level, seconds)) = back {
                self.guard.start();
                let told = cas
                    .tell_game
                    .call::<()>(("CameBack", "LevelFile", level, seconds));
                self.guard.end();
                told?;
            }
            // The engine's events at the start of the tick, heard before its
            // `update`: each entity's frame events, in the order their frames
            // came, then its clip finishing; then what came into and went
            // out of zones.
            let told: Vec<(EntityId, context::Told)> = self
                .lua
                .app_data_ref::<Context>()
                .map(|c| c.told.clone())
                .unwrap_or_default();
            self.guard.start();
            let told = told.iter().try_for_each(|(id, t)| {
                let mut bump = None;
                let mut made_of = None;
                let (state, name, other) = match &t.carries {
                    context::Carried::Option { state, name } => {
                        (Some(*state), Some(name.as_str()), None)
                    }
                    context::Carried::Entity(other) => (None, None, Some(to_number(*other))),
                    context::Carried::Nothing => (None, None, None),
                    context::Carried::EntityAnd {
                        entity,
                        state,
                        name,
                    } => (Some(*state), Some(name.as_str()), Some(to_number(*entity))),
                    context::Carried::Bump {
                        other,
                        how,
                        made_of: of,
                    } => {
                        made_of = (!of.is_empty()).then_some(of.as_str());
                        bump = Some(how.iter().copied().map(f64::from).collect::<Vec<f64>>());
                        (None, None, Some(to_number(*other)))
                    }
                };
                cas.tell
                    .call::<()>((to_number(*id), t.event, state, name, other, bump, made_of))
            });
            self.guard.end();
            told?;
            // Then the screens' buttons pressed, as game-wide events.
            let pressed = self
                .lua
                .app_data_ref::<Context>()
                .map(|c| c.frame.pressed.clone())
                .unwrap_or_default();
            self.guard.start();
            let pressed = pressed.iter().try_for_each(|p| {
                cas.tell_wide
                    .call::<()>((p.heard.as_str(), p.item as f64, p.words.as_str()))
            });
            self.guard.end();
            pressed?;
            // Then the words kept in text boxes.
            let kept = self
                .lua
                .app_data_mut::<Context>()
                .map(|mut c| std::mem::take(&mut c.kept_words))
                .unwrap_or_default();
            self.guard.start();
            let kept = kept.iter().try_for_each(|(heard, words)| {
                let none = mlua::Value::Nil;
                cas.tell_game
                    .call::<()>((heard.as_str(), none.clone(), none, words.as_str()))
            });
            self.guard.end();
            kept?;
            // Then the screens' texts that finished typing out.
            let typed: Vec<String> = self
                .lua
                .app_data_mut::<Context>()
                .map(|mut c| std::mem::take(&mut c.typed_out))
                .unwrap_or_default();
            self.guard.start();
            let typed = typed.iter().try_for_each(|path| {
                cas.tell_wide
                    .call::<()>(("TypingFinished", 0.0, "", path.as_str()))
            });
            self.guard.end();
            typed?;
            // Then what the conversation did since the last tick.
            let heard: Vec<dialogue::Heard> = self
                .lua
                .app_data_mut::<Context>()
                .map(|mut c| std::mem::take(&mut c.dialogue.told))
                .unwrap_or_default();
            self.guard.start();
            let heard = heard.iter().try_for_each(|h| {
                cas.tell_game
                    .call::<()>((h.event, h.state, h.name.as_deref(), h.words.as_deref()))
            });
            self.guard.end();
            heard?;
            // Projectiles done are taken away once what they hit is heard.
            let spent: Vec<EntityId> = self
                .lua
                .app_data_mut::<Context>()
                .map(|mut c| std::mem::take(&mut c.spent))
                .unwrap_or_default();
            for projectile in spent {
                self.guard.start();
                let gone = cas.take_away.call::<()>(to_number(projectile));
                self.guard.end();
                gone?;
            }
        }
        let delta = self
            .lua
            .app_data_ref::<Context>()
            .map_or(1.0 / f64::from(TICKS_PER_SECOND), |c| c.delta());
        self.hold_modules()?;
        if let Some(cas) = &mut self.cas {
            self.guard.start();
            let ran = cas.game.frame(delta);
            self.guard.end();
            let shown = |stop| ScriptError(stopped(&stop, &cas.names, ""));
            ran.map_err(shown)?;
            return match cas.game.status().map_err(shown)? {
                cas::host::Status::Quit => Err(ScriptError(QUIT.to_string())),
                _ => Ok(()),
            };
        }
        if !self.started {
            self.started = true;
            self.call("start")?;
        }
        self.call("tick")
    }

    /// Calls game code's function `name`, if it has one.
    fn call(&self, name: &str) -> Result<(), ScriptError> {
        let Some(function) = self.lua.globals().get::<Option<Function>>(name)? else {
            return Ok(());
        };
        self.timed(|_| function.call::<()>(()))
    }

    /// Runs `run` with the time limit set.
    fn timed<T>(&self, run: impl FnOnce(&Lua) -> mlua::Result<T>) -> Result<T, ScriptError> {
        self.guard.start();
        let result = run(&self.lua);
        self.guard.end();
        Ok(result?)
    }
}

/// Marks a problem's line among what's printed, so it's told apart.
const PROBLEM: char = '\u{1}';
/// Marks a warning's line among what's printed: something went wrong in
/// game code, but none of it stopped.
const WARNING: char = '\u{2}';

/// A line of what game code said ([`Bridge::take_said`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// What it printed.
    Printed,
    /// A problem it carried on past: a module's code stopped by a mistake.
    Problem,
    /// A warning: something went wrong, but no code stopped (`Json.read`
    /// given text that doesn't fit).
    Warning,
}

/// A problem in game code as the engine shows it: `player.cas:12: what
/// happened`, its file named as shown (`main` when it has no name of its
/// own), or a program's mistakes a line each.
fn stopped(stop: &cas::run::Stop, names: &[String], main: &str) -> String {
    match stop {
        cas::run::Stop::Problem {
            file,
            line,
            message,
        } => {
            let file = names.get(*file).map_or(main, String::as_str);
            match line {
                Some(line) if !file.is_empty() => format!("{file}:{line}: {message}"),
                _ => message.clone(),
            }
        }
        cas::run::Stop::Mistakes(mistakes) => mistakes
            .iter()
            .map(|m| {
                let file = names.get(m.pos.file).map_or(main, String::as_str);
                format!("{}: {}", file_and_line(file, m.pos.line), m.message)
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[cfg(test)]
#[path = "../bridge_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../dialogue_tests.rs"]
mod dialogue_tests;

#[cfg(test)]
#[path = "../settings_tests.rs"]
mod settings_tests;

/// Makes one link made in the editor ([`Bridge::link_from`]) with Cas's
/// `Hosted::link`, or says why it can't be.
/// The component `module` on the entity `id`: one the engine put there, or
/// one on an entity game code made.
fn component(cas: &Cas, id: EntityId, module: &str) -> Option<cas::host::Module> {
    if let Some(found) = cas.on.get(&(id, module.to_string())) {
        return Some(found.clone());
    }
    let on: Vec<Table> = cas.owned.call(to_number(id)).ok()?;
    on.into_iter()
        .map(cas::host::Module)
        .find(|m| m.name().as_deref() == Some(module))
}

fn make_link(cas: &Cas, sender: EntityId, link: &crate::links::Link) -> Result<(), String> {
    let from: Table = if link.from == crate::links::ENTITY {
        cas.entity
            .call::<Table>(to_number(sender))
            .map_err(|e| e.to_string())?
    } else {
        component(cas, sender, &link.from)
            .ok_or_else(|| format!("the entity sending it has no {} component", link.from))?
            .table()
            .clone()
    };
    let to = component(cas, link.to, &link.module).ok_or_else(|| {
        format!(
            "the entity it goes to has no {} component, or isn't in the level",
            link.module
        )
    })?;
    cas.game
        .link(&from, &link.event, to.table(), &link.method)
        .map(|_| ())
        .map_err(|stop| stopped(&stop, &cas.names, ""))
}

/// Where a mistake Cas found is: its file and line (`player.cas, line 4`),
/// or its file alone when Cas gives it no line (line 0).
pub(crate) fn file_and_line(file: &str, line: usize) -> String {
    if line == 0 {
        file.to_string()
    } else {
        format!("{file}, line {line}")
    }
}

#[cfg(test)]
#[path = "../menus_tests.rs"]
mod menus_tests;
