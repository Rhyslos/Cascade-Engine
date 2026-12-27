//! Projects: a game's folder, holding its pictures, levels and clips, and
//! a project file at its top named after the game, `Farm Days.cge`: the
//! game's name, its first level, its pixels (resolution, pixels a
//! unit, scaling), its ticks a second and its input actions. It's the file to open a game with. Making one (`create`)
//! makes the folder, the file and an empty first level; opening one reads
//! the file (`open`), given the file or its folder. The launcher remembers
//! the projects opened last (`Recent`).

use game::input::{Action, Actions};
use render::{PixelSettings, Scaling};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The project file's extension: for Cascade Engine.
pub(crate) const EXTENSION: &str = "cge";
/// The format it's written in: a newer one is refused.
pub(crate) const FORMAT: u32 = 1;
/// A project file's most bytes.
pub(crate) const MAX_BYTES: usize = 1024 * 1024;
/// How many recent projects are remembered.
pub(crate) const MOST_RECENT: usize = 12;

/// A project file's content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectFile {
    #[serde(default = "format")]
    pub(crate) format: u32,
    /// The game's name.
    pub(crate) name: String,
    /// The game's own version, not the engine's: 0.1.0 unless set.
    #[serde(default = "first_version", skip_serializing_if = "is_first_version")]
    pub(crate) version: String,
    /// The level opened first, by its place in the folder.
    #[serde(default = "main")]
    pub(crate) main: String,
    /// Whether the game is in 3D: chosen as it's made, and never changed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) in_3d: bool,
    #[serde(default)]
    pub(crate) game: Game,
    /// The game's tags, in order: labels entities can have, which game
    /// code asks about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    /// The collision layers' names, layer 1 first: an empty one has none.
    /// Only for people: the game and its code know layers by number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) layers: Vec<String>,
    /// The draw layers, back to front: none written means Background,
    /// Default and Foreground ([`game::drawing::Drawing::default`]).
    #[serde(default, rename = "draw_layer", skip_serializing_if = "Vec::is_empty")]
    pub(crate) draw_layers: Vec<SavedDrawLayer>,
    /// The draw layer an entity that doesn't say is on, by name: the one
    /// called Default, or the first, when none is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_draw_layer: Option<String>,
    /// The game's palettes: colours looks are drawn in.
    #[serde(default, rename = "palette", skip_serializing_if = "Vec::is_empty")]
    pub(crate) palettes: Vec<game::palettes::Palette>,
    /// The game's materials: what things are made of.
    #[serde(default, rename = "material", skip_serializing_if = "Vec::is_empty")]
    pub(crate) materials: Vec<game::materials::Material>,
    /// The game's input actions; none written means the ready-made Move
    /// and Jump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) actions: Option<Vec<SavedAction>>,
    /// The game's languages, by their codes, the main one first: English
    /// alone when none are listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) languages: Vec<String>,
    /// Who can say a conversation's lines, each with a portrait.
    #[serde(default, rename = "speaker", skip_serializing_if = "Vec::is_empty")]
    pub(crate) speakers: Vec<game::conversations::Speaker>,
    /// How the whole game sounds.
    #[serde(default, skip_serializing_if = "GameSound::is_new")]
    pub(crate) sound: GameSound,
    /// How its finished games are made.
    #[serde(default, rename = "export", skip_serializing_if = "Vec::is_empty")]
    pub(crate) exports: Vec<crate::export::Settings>,
    /// Who made it.
    #[serde(default, skip_serializing_if = "crate::about::About::is_new")]
    pub(crate) about: crate::about::About,
    /// What its saved games keep.
    #[serde(default, skip_serializing_if = "Saving::is_new")]
    pub(crate) saving: Saving,
    /// What it writes down when something's wrong.
    #[serde(default, skip_serializing_if = "crate::log::Settings::is_new")]
    pub(crate) logs: crate::log::Settings,
    /// The game's own window, and how it starts.
    #[serde(
        default,
        skip_serializing_if = "crate::window_settings::Settings::is_new"
    )]
    pub(crate) window: crate::window_settings::Settings,
    /// The gamepad and the mouse, but for the actions.
    #[serde(
        default,
        skip_serializing_if = "crate::input_settings::Gamepad::is_new"
    )]
    pub(crate) gamepad: crate::input_settings::Gamepad,
    #[serde(default, skip_serializing_if = "crate::input_settings::Mouse::is_new")]
    pub(crate) mouse: crate::input_settings::Mouse,
    /// What the game draws with outside the editor.
    #[serde(default, skip_serializing_if = "crate::graphics::Settings::is_new")]
    pub(crate) graphics: crate::graphics::Settings,
    /// What the editor shows and does while the game plays, for finding
    /// what's wrong.
    #[serde(default, skip_serializing_if = "Debugging::is_off")]
    pub(crate) debug: Debugging,
    /// The view's grid and where moved things land, as the ribbon's Grid
    /// and the tool bar's Snap set them.
    #[serde(default, skip_serializing_if = "ViewGrid::is_default")]
    pub(crate) grid: ViewGrid,
}

/// What the game's saved games keep, besides the level.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Saving {
    /// The single modules they leave out: all others are kept.
    #[serde(default)]
    pub(crate) left_out: Vec<String>,
}

impl Saving {
    /// Whether it's as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        self.left_out.is_empty()
    }
}

/// A draw layer as written: its name, and whether what's on it is sorted
/// by where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedDrawLayer {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) by_feet: bool,
}

impl ProjectFile {
    /// The project's draw layers, back to front, with its default one.
    pub(crate) fn drawing(&self) -> game::drawing::Drawing {
        if self.draw_layers.is_empty() {
            return game::drawing::Drawing::default();
        }
        let layers: Vec<game::drawing::DrawLayer> = self
            .draw_layers
            .iter()
            .map(|l| game::drawing::DrawLayer::new(&l.name, l.by_feet))
            .collect();
        let default = self
            .default_draw_layer
            .as_deref()
            .and_then(|name| layers.iter().position(|l| l.name == name))
            .or_else(|| {
                layers
                    .iter()
                    .position(|l| l.name == game::drawing::DEFAULT_LAYER)
            })
            .unwrap_or(0);
        game::drawing::Drawing { layers, default }.kept_sound()
    }

    /// Keeps `drawing` as the project's draw layers (none written while
    /// they're the ready-made ones).
    pub(crate) fn set_drawing(&mut self, drawing: &game::drawing::Drawing) {
        if *drawing == game::drawing::Drawing::default() {
            self.draw_layers.clear();
            self.default_draw_layer = None;
            return;
        }
        self.draw_layers = drawing
            .layers
            .iter()
            .map(|l| SavedDrawLayer {
                name: l.name.clone(),
                by_feet: l.by_feet,
            })
            .collect();
        self.default_draw_layer = Some(drawing.default_name().to_string());
    }
}

/// What the music does while something else has the player's ear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum MusicDoes {
    GoesOn,
    Quieter,
    Stops,
}

/// The samples a second a project can choose: 0 for the sound card's own.
pub(crate) const SOUND_RATES: [u32; 3] = [0, 44_100, 48_000];

/// Project settings › Sound: how the whole game sounds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct GameSound {
    /// How loud everything, the music and the sounds are made, each 0 to 1:
    /// the player's own volumes are under these.
    pub(crate) everything: f32,
    pub(crate) music: f32,
    pub(crate) sounds: f32,
    /// How long a level's music takes over the last one's, in seconds.
    pub(crate) fade: f32,
    /// What the music does during a conversation.
    pub(crate) talking: MusicDoes,
    /// What the music does while the game is held still, as by a menu.
    pub(crate) held: MusicDoes,
    /// How far a sound in the world is heard, in widths of the view.
    pub(crate) heard: f32,
    /// Whether both sides play the same.
    pub(crate) mono: bool,
    /// The samples a second sound is made at: 0 for the sound card's own.
    #[serde(skip_serializing_if = "is_none")]
    pub(crate) rate: u32,
    /// How long a sound waits before it's heard.
    pub(crate) wait: sound::Wait,
    /// Whether it goes on in what's left when the headphones are pulled out.
    pub(crate) goes_on: bool,
}

impl Default for GameSound {
    fn default() -> Self {
        Self {
            everything: 1.0,
            music: 1.0,
            sounds: 1.0,
            fade: 1.5,
            talking: MusicDoes::Quieter,
            held: MusicDoes::GoesOn,
            heard: 1.0,
            mono: false,
            rate: 0,
            wait: sound::Wait::Normal,
            goes_on: true,
        }
    }
}

impl GameSound {
    /// Whether everything is as a new project has it.
    fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// Its numbers within reason, whatever its file says.
    pub(crate) fn tidy(mut self) -> Self {
        let new = Self::default();
        let within = |value: f32, from: f32, to: f32, new: f32| {
            if value.is_finite() {
                value.clamp(from, to)
            } else {
                new
            }
        };
        for volume in [&mut self.everything, &mut self.music, &mut self.sounds] {
            *volume = within(*volume, 0.0, 1.0, 1.0);
        }
        self.fade = within(self.fade, 0.0, 30.0, new.fade);
        self.heard = within(self.heard, 0.1, 10.0, new.heard);
        if !SOUND_RATES.contains(&self.rate) {
            self.rate = 0;
        }
        self
    }

    /// How the sound card is used.
    pub(crate) fn output(&self) -> sound::Output {
        sound::Output {
            rate: (self.rate > 0).then_some(self.rate),
            wait: self.wait,
            goes_on: self.goes_on,
        }
    }
}

/// Project settings › While playing: what the editor shows while the game
/// plays, and whether a mistake in game code pauses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Debugging {
    /// Every collider and zone outlined, each with its layers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) colliders: bool,
    /// The frames a second, in the view's corner.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) frame_rate: bool,
    /// Game code's line traces.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) traces: bool,
    /// Paths and camera areas, hidden while playing otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) paths_and_areas: bool,
    /// A mistake in game code pauses the whole game.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) pause_on_mistake: bool,
}

impl Debugging {
    /// Whether everything is as a new project has it: off.
    fn is_off(&self) -> bool {
        *self == Self::default()
    }
}

/// The view's grid as kept in the project file: its cell, how often a
/// stronger line comes, whether it's shown, and where moved things land.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ViewGrid {
    /// A cell's side, in game pixels.
    #[serde(default = "grid_cell")]
    pub(crate) cell: u32,
    /// A stronger line every this many cells; 0 or 1 for none.
    #[serde(default = "grid_strong")]
    pub(crate) strong_every: u32,
    /// Whether it's hidden (it's shown as a project starts).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) hidden: bool,
    /// Where moved things land.
    #[serde(default)]
    pub(crate) snap: SnapTo,
    /// The same in a 3D game.
    #[serde(default, skip_serializing_if = "Grid3::is_new")]
    pub(crate) in_3d: Grid3,
}

/// A 3D game's grid, and where moved things land there, in units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Grid3 {
    /// A cell's side.
    pub(crate) cell: f32,
    /// How far apart the places moved things land on are: 0 for anywhere.
    pub(crate) step: f32,
    /// How far apart the turns are, in degrees: 0 for any.
    pub(crate) turns: f32,
}

impl Default for Grid3 {
    fn default() -> Self {
        Self {
            cell: 1.0,
            step: 0.25,
            turns: 15.0,
        }
    }
}

impl Grid3 {
    /// Whether it's as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }
}

/// Where moved things land, as kept in the project file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SnapTo {
    /// Anywhere.
    Off,
    /// On whole game pixels.
    #[default]
    Pixels,
    /// On the grid.
    Grid,
}

fn grid_cell() -> u32 {
    16
}

fn grid_strong() -> u32 {
    4
}

impl Default for ViewGrid {
    fn default() -> Self {
        Self {
            cell: grid_cell(),
            strong_every: grid_strong(),
            in_3d: Grid3::default(),
            hidden: false,
            snap: SnapTo::default(),
        }
    }
}

impl ViewGrid {
    /// Whether it's as a new project has it.
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// An input action as kept in the project file: a button's inputs, or an
/// axis's for each way and the sticks it follows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedAction {
    pub(crate) name: String,
    /// `button` or `axis`.
    pub(crate) kind: SavedKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) inputs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) left: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) right: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) down: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) up: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sticks: Vec<String>,
}

/// What kind of action is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SavedKind {
    Button,
    Axis,
}

/// The game's actions as the project file keeps them.
pub(crate) fn saved_actions(actions: &Actions) -> Vec<SavedAction> {
    actions
        .0
        .iter()
        .map(|(name, action)| {
            let mut saved = SavedAction {
                name: name.clone(),
                kind: SavedKind::Button,
                inputs: Vec::new(),
                left: Vec::new(),
                right: Vec::new(),
                down: Vec::new(),
                up: Vec::new(),
                sticks: Vec::new(),
            };
            match action {
                Action::Button(inputs) => saved.inputs.clone_from(inputs),
                Action::Axis {
                    left,
                    right,
                    down,
                    up,
                    sticks,
                } => {
                    saved.kind = SavedKind::Axis;
                    saved.left.clone_from(left);
                    saved.right.clone_from(right);
                    saved.down.clone_from(down);
                    saved.up.clone_from(up);
                    saved.sticks.clone_from(sticks);
                }
            }
            saved
        })
        .collect()
}

/// The game's actions from the project file's, or the ready-made ones
/// when it keeps none. What game code can't use is left out: a name Cas
/// can't use or used twice, an input that can't be one or is there twice,
/// a stick that isn't one, and anything past the most allowed.
pub(crate) fn actions_from(saved: Option<&[SavedAction]>) -> Actions {
    let Some(saved) = saved else {
        return Actions::default();
    };
    let tidy = |list: &[String]| {
        let mut kept: Vec<String> = Vec::new();
        for input in list {
            if game::input::valid_input(input)
                && !kept.contains(input)
                && kept.len() < game::input::MOST_INPUTS
            {
                kept.push(input.clone());
            }
        }
        kept
    };
    let mut actions = std::collections::BTreeMap::new();
    for one in saved {
        if actions.len() >= game::input::MOST_ACTIONS
            || actions.contains_key(&one.name)
            || !game::bridge::usable_action(&one.name)
        {
            continue;
        }
        let action = match one.kind {
            SavedKind::Button => Action::Button(tidy(&one.inputs)),
            SavedKind::Axis => Action::Axis {
                left: tidy(&one.left),
                right: tidy(&one.right),
                down: tidy(&one.down),
                up: tidy(&one.up),
                sticks: tidy(&one.sticks)
                    .into_iter()
                    .filter(|s| game::input::STICKS.contains(&s.as_str()))
                    .collect(),
            },
        };
        actions.insert(one.name.clone(), action);
    }
    Actions(actions)
}

fn format() -> u32 {
    FORMAT
}

fn main() -> String {
    format!("main.{}", crate::level_file::EXTENSION)
}

/// The game's settings, as kept in the project file: its pixels, its
/// ticks a second, and how it plays (its random seed and steepest slope).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Game {
    pub(crate) resolution: [u32; 2],
    pub(crate) per_unit: f32,
    pub(crate) scaling: SavedScaling,
    /// Ticks a second: 60 unless the game wants another feel. Files from
    /// before it was a setting have none, and get 60.
    #[serde(default = "ticks_per_second")]
    pub(crate) ticks_per_second: u32,
    /// Whether pictures are blended between their pixels when drawn
    /// bigger (high-resolution art); pixel art, the default, stays sharp.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) smooth_pictures: bool,
    /// What the game does on a screen of another shape.
    #[serde(default, skip_serializing_if = "is_bars")]
    pub(crate) shapes: SavedShapes,
    /// Whether the editor's view fills its space while editing, the game's
    /// frame outlined, rather than showing bars round the game's picture.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub(crate) fill_editor_view: bool,
    /// The seed game code's random numbers start from: 1 unless set.
    #[serde(default = "first_seed", skip_serializing_if = "is_first_seed")]
    pub(crate) seed: u64,
    /// Whether each Play takes a new seed, instead of [`Game::seed`]: on
    /// in a new project; off in a file that doesn't say (made before).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) new_seed_each_play: bool,
    /// The steepest slope a walker can walk, in degrees from flat.
    #[serde(default = "steepest_slope", skip_serializing_if = "is_steepest_slope")]
    pub(crate) steepest_slope: f32,
    /// How gravity pulls bodies, in units a second each second, across and
    /// up.
    #[serde(default = "gravity", skip_serializing_if = "is_gravity")]
    pub(crate) gravity: [f32; 2],
    /// How things move against what blocks them. A file that says nothing
    /// was made before there was a choice, and plays as it did.
    #[serde(default, skip_serializing_if = "is_legacy")]
    pub(crate) movement: SavedMovement,
    /// Whether the game's window opens filling the screen.
    /// Files from before `[window]` said this and `pause_when_away` here:
    /// moved there as they're read, and never written.
    #[serde(default, skip_serializing)]
    full_screen: bool,
    /// The game's window at first, as times its resolution.
    #[serde(default = "window_times", skip_serializing_if = "is_window_times")]
    pub(crate) window_times: u32,
    /// Whether the player can make the window bigger or smaller.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub(crate) resizable: bool,
    /// Whether the game stops while its window isn't in front.
    #[serde(default, skip_serializing)]
    pause_when_away: bool,
    /// The most ticks run before a frame is shown, after a stutter: 0 for as
    /// many as a twelfth of a second has.
    #[serde(default, skip_serializing_if = "is_none")]
    pub(crate) most_caught_up: u32,
    /// Whether frames wait for the screen, so they never tear.
    /// Files from before the Graphics page said so here: moved there as
    /// they're read, and never written.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    vsync: bool,
    /// How far a gamepad's stick must lean before it counts, 0 to 0.9.
    #[serde(default = "dead_zone", skip_serializing_if = "is_dead_zone")]
    pub(crate) dead_zone: f32,
}

impl Game {
    /// A new 3D game's: its screens are laid out as finely as a window shows
    /// them, there being no pixels to keep big.
    fn new_in_3d() -> Self {
        Self {
            resolution: [1280, 720],
            scaling: SavedScaling::Smooth,
            smooth_pictures: true,
            window_times: 1,
            ..Self::default()
        }
    }
}

/// The least and most times its resolution a game's window opens at.
pub(crate) const WINDOW_TIMES: (u32, u32) = (1, 8);

fn first_version() -> String {
    "0.1.0".to_string()
}

fn is_first_version(version: &String) -> bool {
    *version == first_version()
}

fn window_times() -> u32 {
    4
}

fn is_window_times(times: &u32) -> bool {
    *times == window_times()
}

fn yes() -> bool {
    true
}

fn is_yes(on: &bool) -> bool {
    *on
}

fn dead_zone() -> f32 {
    game::input::DEAD_ZONE
}

fn is_none(number: &u32) -> bool {
    *number == 0
}

fn is_dead_zone(dead: &f32) -> bool {
    *dead == dead_zone()
}

fn ticks_per_second() -> u32 {
    game::TICKS_PER_SECOND
}

fn first_seed() -> u64 {
    PlayRules::default().seed
}

fn is_first_seed(seed: &u64) -> bool {
    *seed == first_seed()
}

fn steepest_slope() -> f32 {
    game::moving::STEEPEST
}

fn is_steepest_slope(degrees: &f32) -> bool {
    *degrees == game::moving::STEEPEST
}

fn gravity() -> [f32; 2] {
    game::world::GRAVITY
}

fn is_legacy(movement: &SavedMovement) -> bool {
    *movement == SavedMovement::Legacy
}

fn is_gravity(pull: &[f32; 2]) -> bool {
    *pull == gravity()
}

/// The strongest a project's gravity may pull, each way.
pub(crate) const MOST_GRAVITY: f32 = game::bodies::MOST_PULL;

/// How the game plays that isn't its picture or clock: where its random
/// numbers start, how steep a slope can be walked, and gravity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlayRules {
    /// The seed game code's random numbers start from.
    pub(crate) seed: u64,
    /// Whether each Play takes a new seed instead.
    pub(crate) new_seed_each_play: bool,
    /// The steepest walkable slope, in degrees from flat.
    pub(crate) steepest_slope: f32,
    /// How gravity pulls bodies, across and up.
    pub(crate) gravity: [f32; 2],
    /// Whether things move by full movement, not legacy movement.
    pub(crate) full_movement: bool,
}

impl Default for PlayRules {
    fn default() -> Self {
        Self {
            seed: 1,
            // A new project deals a new game each Play; a project from
            // before keeps what its file says (the same seed, if nothing).
            new_seed_each_play: true,
            steepest_slope: game::moving::STEEPEST,
            gravity: gravity(),
            full_movement: true,
        }
    }
}

/// How things move against what blocks them, as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SavedMovement {
    /// As before there were bodies.
    #[default]
    Legacy,
    /// Against real shapes, at home among bodies.
    Full,
}

/// What the game does on a screen of another shape, as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SavedShapes {
    #[default]
    Bars,
    ShowMore,
    Crop,
    Stretch,
}

fn is_bars(shapes: &SavedShapes) -> bool {
    *shapes == SavedShapes::Bars
}

impl From<render::Shapes> for SavedShapes {
    fn from(shapes: render::Shapes) -> Self {
        match shapes {
            render::Shapes::Bars => Self::Bars,
            render::Shapes::ShowMore => Self::ShowMore,
            render::Shapes::Crop => Self::Crop,
            render::Shapes::Stretch => Self::Stretch,
        }
    }
}

impl From<SavedShapes> for render::Shapes {
    fn from(shapes: SavedShapes) -> Self {
        match shapes {
            SavedShapes::Bars => Self::Bars,
            SavedShapes::ShowMore => Self::ShowMore,
            SavedShapes::Crop => Self::Crop,
            SavedShapes::Stretch => Self::Stretch,
        }
    }
}

/// How the game's picture fills the view, as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SavedScaling {
    PixelPerfect,
    Smooth,
}

impl Default for Game {
    fn default() -> Self {
        Self::from(&PixelSettings::default())
    }
}

impl From<&PixelSettings> for Game {
    fn from(pixels: &PixelSettings) -> Self {
        Self {
            resolution: pixels.resolution,
            per_unit: pixels.per_unit,
            scaling: match pixels.scaling {
                Scaling::PixelPerfect => SavedScaling::PixelPerfect,
                Scaling::Smooth => SavedScaling::Smooth,
            },
            ticks_per_second: game::TICKS_PER_SECOND,
            smooth_pictures: pixels.smooth_pictures,
            shapes: pixels.shapes.into(),
            fill_editor_view: true,
            seed: first_seed(),
            new_seed_each_play: true,
            steepest_slope: steepest_slope(),
            gravity: gravity(),
            // A new project is at home among bodies.
            movement: SavedMovement::Full,
            full_screen: false,
            window_times: window_times(),
            resizable: true,
            pause_when_away: false,
            most_caught_up: 0,
            vsync: true,
            dead_zone: dead_zone(),
        }
    }
}

impl Game {
    /// How the game plays, kept to what the editor allows.
    pub(crate) fn rules(&self) -> PlayRules {
        let (least, most) = game::moving::STEEPEST_RANGE;
        PlayRules {
            seed: self.seed,
            new_seed_each_play: self.new_seed_each_play,
            steepest_slope: if self.steepest_slope.is_finite() {
                self.steepest_slope.clamp(least, most)
            } else {
                game::moving::STEEPEST
            },
            gravity: if self.gravity.iter().all(|v| v.is_finite()) {
                self.gravity.map(|v| v.clamp(-MOST_GRAVITY, MOST_GRAVITY))
            } else {
                gravity()
            },
            full_movement: self.movement == SavedMovement::Full,
        }
    }

    /// These settings with the picture's from `pixels`, the rest kept.
    pub(crate) fn with_pixels(self, pixels: &PixelSettings) -> Self {
        let picture = Self::from(pixels);
        Self {
            resolution: picture.resolution,
            per_unit: picture.per_unit,
            scaling: picture.scaling,
            smooth_pictures: picture.smooth_pictures,
            shapes: picture.shapes,
            ..self
        }
    }

    /// The stick dead zone, kept to what the editor allows.
    pub(crate) fn stick_dead_zone(&self) -> f32 {
        let (least, most) = game::input::DEAD_ZONE_RANGE;
        if self.dead_zone.is_finite() {
            self.dead_zone.clamp(least, most)
        } else {
            dead_zone()
        }
    }

    /// These settings with `rules` for how the game plays.
    pub(crate) fn with_rules(mut self, rules: PlayRules) -> Self {
        self.seed = rules.seed;
        self.new_seed_each_play = rules.new_seed_each_play;
        self.steepest_slope = rules.steepest_slope;
        self.gravity = rules.gravity;
        self.movement = if rules.full_movement {
            SavedMovement::Full
        } else {
            SavedMovement::Legacy
        };
        self
    }

    /// The game's ticks a second, kept to what the editor allows.
    pub(crate) fn ticks(&self) -> u32 {
        game::ticks_a_second(self.ticks_per_second)
    }

    /// The pixels these settings make, each kept to what the editor
    /// allows.
    pub(crate) fn pixels(&self) -> PixelSettings {
        let clamp = |v: u32| v.clamp(16, 3840);
        let per_unit = if self.per_unit.is_finite() {
            self.per_unit.clamp(1.0, 1024.0)
        } else {
            16.0
        };
        PixelSettings {
            shapes: self.shapes.into(),
            resolution: self.resolution.map(clamp),
            per_unit,
            scaling: match self.scaling {
                SavedScaling::PixelPerfect => Scaling::PixelPerfect,
                SavedScaling::Smooth => Scaling::Smooth,
            },
            smooth_pictures: self.smooth_pictures,
        }
    }
}

/// An open project: its folder, its project file's name, and what the file
/// says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Project {
    pub(crate) root: PathBuf,
    /// The project file's name in its folder: the game's, ending `.cge`.
    pub(crate) file_name: String,
    pub(crate) file: ProjectFile,
}

impl Project {
    /// A finished game's: nothing of it is ever written.
    pub(crate) fn shipped(game: &crate::shipped::Shipped) -> Self {
        Self {
            root: game.root.clone(),
            file_name: format!("{}.{EXTENSION}", game.file.name.trim()),
            file: game.file.clone(),
        }
    }

    /// Its first level's place on disk.
    pub(crate) fn main_level(&self) -> PathBuf {
        let mut path = self.root.clone();
        for part in self.file.main.split('/') {
            path.push(part);
        }
        path
    }

    /// Keeps the game's name as its saves' folder at its first export, so
    /// players' saves are still found once it's renamed.
    pub(crate) fn keep_save_folder(&mut self) -> Result<(), String> {
        if !self.file.about.save_folder.is_empty() {
            return Ok(());
        }
        self.file.about.save_folder = self.file.name.clone();
        self.save()
    }

    /// Writes its file again (after its pixels changed, say): beside it
    /// first, then swapped in. The file is named after the game, so a
    /// renamed game's file is renamed too, unless the new name won't work
    /// as a file's or another file has it already.
    pub(crate) fn save(&mut self) -> Result<(), String> {
        let wanted = format!("{}.{EXTENSION}", self.file.name.trim());
        let free = crate::library::valid_name(&wanted) && !self.root.join(&wanted).exists();
        if wanted == self.file_name || !free {
            return write_file(&self.root.join(&self.file_name), &write(&self.file));
        }
        write_file(&self.root.join(&wanted), &write(&self.file))?;
        let old = std::mem::replace(&mut self.file_name, wanted);
        // The new file is written: the old one going is tidying only.
        let _ = std::fs::remove_file(self.root.join(old));
        Ok(())
    }
}

/// A project file's text. Layers with no name at the end are left out.
impl ProjectFile {
    /// The words its exports can give a build, each once.
    pub(crate) fn features(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for word in self.exports.iter().flat_map(|export| &export.features) {
            if !all.contains(word) {
                all.push(word.clone());
            }
        }
        all
    }

    /// The game's languages' codes, the main one first: English alone when
    /// none are listed.
    pub(crate) fn languages(&self) -> Vec<String> {
        if self.languages.is_empty() {
            vec![game::lines::FIRST_LANGUAGE.to_string()]
        } else {
            self.languages.clone()
        }
    }
}

pub(crate) fn write(file: &ProjectFile) -> String {
    let mut file = file.clone();
    for name in &mut file.layers {
        *name = name.trim().to_string();
    }
    while file.layers.last().is_some_and(String::is_empty) {
        file.layers.pop();
    }
    toml::to_string(&file).unwrap_or_default()
}

/// A project file's text read, or why it can't be: damaged, newer, a
/// name that's empty, or a first level outside the project.
pub(crate) fn read(text: &str) -> Result<ProjectFile, String> {
    let mut file: ProjectFile = toml::from_str(text)
        .map_err(|e| format!("its project file is damaged: {}", e.message()))?;
    if file.format > FORMAT {
        return Err("it was made by a newer Cascade Engine".to_string());
    }
    if file.name.trim().is_empty() || file.name.chars().count() > 100 {
        return Err("its name must be 1 to 100 letters long".to_string());
    }
    let outside = file
        .main
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
        || file.main.contains('\\')
        || file.main.contains(':');
    if outside {
        return Err("its first level isn't inside it".to_string());
    }
    if !std::mem::replace(&mut file.game.vsync, true) {
        file.graphics.vsync = crate::graphics::Vsync::Off;
    }
    if std::mem::take(&mut file.game.full_screen) {
        file.window.starts = crate::window_settings::Starts::FullScreen;
    }
    if std::mem::take(&mut file.game.pause_when_away) {
        file.window.away = crate::window_settings::Away::Pauses;
    }
    file.exports
        .iter_mut()
        .for_each(crate::export::Settings::tidy);
    file.about.tidy();
    file.logs.tidy();
    file.window.tidy();
    file.gamepad.tidy();
    file.mouse.tidy();
    Ok(file)
}

/// Whether `path` names a project file, by its extension: `.cge`, or
/// `.vge` from before Cascade's own endings (renamed as it opens,
/// `old_endings`).
pub(crate) fn is_project_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case(EXTENSION) || e.eq_ignore_ascii_case(crate::old_endings::OLD_PROJECT)
    })
}

/// The name of the project file in the folder `root`: there must be just
/// one.
fn file_in(root: &Path) -> Result<String, String> {
    let list = std::fs::read_dir(root).map_err(|_| format!("{} isn't a folder", root.display()))?;
    let mut found: Vec<String> = list
        .flatten()
        .filter(|item| item.file_type().is_ok_and(|t| t.is_file()))
        .map(|item| item.file_name().to_string_lossy().into_owned())
        .filter(|name| is_project_file(Path::new(name)))
        .collect();
    match found.len() {
        0 => Err(format!(
            "{} has no .{EXTENSION} file: it isn't a project",
            root.display()
        )),
        1 => Ok(found.remove(0)),
        _ => Err(format!(
            "{} has more than one .{EXTENSION} file",
            root.display()
        )),
    }
}

/// The folder a project's path stands for: the folder itself, or the
/// folder its project file is in.
pub(crate) fn folder_of(path: &Path) -> PathBuf {
    if is_project_file(path) {
        path.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    }
}

/// The project at `path`: its project file, or its folder.
pub(crate) fn open(path: &Path) -> Result<Project, String> {
    // Whole, as what's started from the editor is somewhere else.
    let root = folder_of(path);
    let root = std::path::absolute(&root).unwrap_or(root);
    let file_name = if is_project_file(path) {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or("it has no name")?
    } else {
        file_in(&root)?
    };
    let text = crate::files::read_text(&root.join(&file_name), MAX_BYTES)
        .map_err(|why| format!("its project file can't be read: {why}"))?;
    Ok(Project {
        root,
        file_name,
        file: read(&text)?,
    })
}

/// Makes a project called `name` in a new folder of that name inside
/// `inside`, for a game in 3D if `in_3d`: its project file, named after it,
/// and a first level, empty or, in 3D, with a sun, a floor and a camera.
/// Refuses a name that won't work as a folder's, or a folder that's there
/// already.
pub(crate) fn create_in(inside: &Path, name: &str, in_3d: bool) -> Result<Project, String> {
    let name = name.trim();
    if !crate::library::valid_name(name) {
        return Err(format!("\"{name}\" can't be a folder's name"));
    }
    if !inside.is_dir() {
        return Err(format!("{} isn't a folder", inside.display()));
    }
    let root = inside.join(name);
    if root.exists() {
        return Err(format!("{} is there already", root.display()));
    }
    std::fs::create_dir(&root).map_err(|e| format!("its folder couldn't be made: {e}"))?;
    let mut project = Project {
        root,
        file_name: format!("{name}.{EXTENSION}"),
        file: ProjectFile {
            format: FORMAT,
            name: name.to_string(),
            version: first_version(),
            main: main(),
            in_3d,
            game: if in_3d {
                Game::new_in_3d()
            } else {
                Game::default()
            },
            tags: Vec::new(),
            draw_layers: Vec::new(),
            default_draw_layer: None,
            layers: Vec::new(),
            palettes: Vec::new(),
            // In 3D each is a file.
            materials: if in_3d {
                Vec::new()
            } else {
                game::materials::Material::ready_made()
            },
            actions: None,
            languages: Vec::new(),
            speakers: Vec::new(),
            sound: GameSound::default(),
            exports: Vec::new(),
            about: Default::default(),
            saving: Saving::default(),
            logs: Default::default(),
            window: Default::default(),
            gamepad: Default::default(),
            mouse: Default::default(),
            graphics: crate::graphics::Settings::default(),
            debug: Debugging::default(),
            grid: ViewGrid::default(),
        },
    };
    project.save()?;
    if in_3d {
        let folder = project.root.join(MATERIALS);
        std::fs::create_dir(&folder).map_err(|e| format!("its folder couldn't be made: {e}"))?;
        for (name, material) in game::material_files::ready_made() {
            let name = format!("{name}.{}", game::material_files::EXTENSION);
            write_file(&folder.join(name), &game::material_files::write(&material))?;
        }
    }
    let level = if in_3d {
        game::in3d::first_level()
    } else {
        game::World::default()
    };
    crate::level_file::save(&project.main_level(), &level)?;
    Ok(project)
}

/// [`create_in`], for a game in 2D.
#[cfg(test)]
pub(crate) fn create(inside: &Path, name: &str) -> Result<Project, String> {
    create_in(inside, name, false)
}

/// Renames the project in the folder `root` to `name`: its name in its
/// file, the file itself, and its folder. Its new folder, or why it can't
/// be renamed (a name that won't work, or a folder of that name there
/// already).
pub(crate) fn rename(root: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if !crate::library::valid_name(name) {
        return Err(format!("\"{name}\" can't be a folder's name"));
    }
    let mut project = open(root)?;
    let to = root.with_file_name(name);
    if to != root && to.exists() {
        return Err(format!("{} is there already", to.display()));
    }
    project.file.name = name.to_string();
    project.save()?;
    if to != root {
        std::fs::rename(root, &to).map_err(|e| format!("its folder couldn't be renamed: {e}"))?;
    }
    Ok(to)
}

/// Sends the project in the folder `root` to the Recycle Bin, folder and
/// all, so it can be brought back from there. Refuses a folder that isn't
/// a project, so nothing else is ever sent by mistake.
pub(crate) fn delete(root: &Path) -> Result<(), String> {
    open(root)?;
    trash::delete(root).map_err(|e| format!("it couldn't go to the Recycle Bin: {e}"))
}

/// The folder a 3D game's materials are in, as made.
pub(crate) const MATERIALS: &str = "materials";

/// Writes `text` to `path`: beside it first, then swapped in.
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    crate::files::write_whole(path, text).map_err(|e| e.to_string())
}

/// The projects opened last, newest first, as the launcher remembers
/// them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Recent {
    pub(crate) projects: Vec<PathBuf>,
}

impl Recent {
    /// Puts `root` first, once, keeping at most [`MOST_RECENT`].
    pub(crate) fn opened(&mut self, root: &Path) {
        self.projects.retain(|p| p != root);
        self.projects.insert(0, root.to_path_buf());
        self.projects.truncate(MOST_RECENT);
    }

    /// Forgets `root`.
    pub(crate) fn forget(&mut self, root: &Path) {
        self.projects.retain(|p| p != root);
    }
}

/// Where the launcher keeps its recent projects among its settings.
pub(crate) const RECENT_KEY: &str = "recent_projects";

/// The projects the launcher opened lately, newest first, read from where
/// it keeps its settings (the editor's window keeps its own apart); none
/// if they can't be read.
pub(crate) fn recent_from_launcher() -> Vec<PathBuf> {
    let Some(folder) = eframe::storage_dir(crate::branding::APP_ID) else {
        return Vec::new();
    };
    std::fs::read_to_string(folder.join("app.ron"))
        .ok()
        .map_or_else(Vec::new, |text| recent_in(&text))
}

/// The recent projects in the launcher's kept settings `text`, each still
/// there; none if they can't be read.
pub(crate) fn recent_in(text: &str) -> Vec<PathBuf> {
    let kept: std::collections::HashMap<String, String> = ron::from_str(text).unwrap_or_default();
    kept.get(RECENT_KEY)
        .and_then(|value| ron::from_str::<Recent>(value).ok())
        .map(|recent| recent.projects)
        .unwrap_or_default()
}

/// The folder new projects are made in until another is chosen: a
/// "Cascade projects" folder in the person's home.
pub(crate) fn first_folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map_or_else(std::env::temp_dir, PathBuf::from);
    home.join(format!("{} projects", crate::branding::NAME))
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
