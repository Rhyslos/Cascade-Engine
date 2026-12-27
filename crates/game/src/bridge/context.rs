//! What game code works on during a tick (`Context`), kept in the Luau as
//! its app data, and the helpers every area's calls share: entities by
//! the numbers game code sees, and numbers that must be real.

use crate::clips::Clips;
use crate::input::Frame;
use crate::random::Random;
use crate::world::{EntityId, World};
use cas::mlua::{self, Lua};
use std::collections::{BTreeMap, BTreeSet};

/// Entity numbers as game code sees them: slot + generation × 2²⁴, exact
/// in Luau's numbers. Slots past 2²⁴ (16 million entities) aren't seen.
const SLOT_BITS: u32 = 24;
/// Generations are kept modulo 2²⁹, so the number stays below 2⁵³.
const GENERATION_MODULO: u64 = 1 << 29;

/// What game code works on during a tick: the engine's side of the calls.
pub(super) struct Context {
    pub(super) world: World,
    pub(super) frame: Frame,
    /// The gamepad's rumbling.
    pub(super) rumbles: super::input::Rumbles,
    pub(super) tick: u64,
    pub(super) random: Random,
    pub(super) changed: Changed,
    /// Ticks a second, from the game's settings.
    pub(super) ticks_per_second: u32,
    /// The project's clips files, by ID.
    pub(super) clips: BTreeMap<String, Clips>,
    /// The project's clips files' IDs, by the names game code's
    /// `AnimationsFile` has.
    pub(super) clips_files: BTreeMap<String, String>,
    /// The engine's events sent to game code at the start of this tick,
    /// each with the entity sending it, in the order they're sent: each
    /// entity's frame events and its clip finishing, by the entities'
    /// numbers, then what came into and went out of zones.
    pub(super) told: Vec<(EntityId, Told)>,
    /// What's inside each zone, as (zone, what's inside), as this tick
    /// began: what the zones' events were worked out from.
    pub(super) inside: BTreeSet<(EntityId, EntityId)>,
    /// The game's pixels a world unit, which a tile map's cells are
    /// measured against.
    pub(super) per_unit: f32,
    /// The project's saved entities game code can make, by name.
    pub(super) things: super::things::Things,
    /// The links of entities game code made, to make at the next tick.
    pub(super) made_links: Vec<(EntityId, crate::links::Link)>,
    /// Projectiles done this tick, taken away once their events are heard.
    pub(super) spent: Vec<EntityId>,
    /// The level game code asked to go to this tick, by name, if any.
    pub(super) level_wanted: Option<String>,
    /// The visit to another level asked for this tick, if one was.
    pub(super) visit_wanted: Option<super::Visit>,
    /// The screens shown, and what game code set on them.
    pub(super) screens: super::screens::ScreenState,
    /// The project's skeletons, by their files' IDs, each with its name.
    pub(super) skeletons: BTreeMap<String, (String, crate::skeletons::Skeleton)>,
    /// The text box the player is typing in.
    pub(super) in_box: Option<super::typing::InBox>,
    /// Words kept in text boxes, each with what they're heard as, for this
    /// tick's code.
    pub(super) kept_words: Vec<(String, String)>,
    /// The game's saves folder, if it has one.
    pub(super) saves: Option<std::path::PathBuf>,
    /// The saved game game code asked to save, and to load, this tick.
    pub(super) save_wanted: Option<super::SaveWanted>,
    pub(super) load_wanted: Option<String>,
    /// What game code asked of sound since the editor last took it.
    pub(super) sounds: Vec<super::sounds::SoundAsk>,
    /// The effects game code asked for since the editor last took them.
    pub(super) effects: Vec<super::particles::EffectAsk>,
    /// The line traces game code made since the editor last took them,
    /// while it's noting them (Show › Line traces): none while it isn't.
    pub(super) traces: Option<Vec<super::colliders::TraceSeen>>,
    /// The flows' white lines that ran since the editor last took them,
    /// while it's watching them: none while it isn't.
    pub(super) flow_runs: Option<BTreeSet<super::flows::FlowRun>>,
    /// What each entity's hitbox has struck in its swing so far, by the
    /// swing: struck once a swing.
    pub(super) swings: std::collections::BTreeMap<super::looks::Swing, BTreeSet<EntityId>>,
    /// What the mouse is doing to game things, from tick to tick.
    pub(super) pointing: crate::pointing::Pointing,
    /// The colour the whole picture is tinted with (`World.setLight`), from
    /// level to level.
    pub(super) light: [f32; 3],
    /// The look everything that has it is shown in (`World.setLook`).
    pub(super) look: Option<String>,
    /// What the keys are doing in the game's menus.
    pub(super) menus: super::menus::Menus,
    /// The game's moments, and those playing.
    pub(super) moments_made: super::moments::Moments,
    /// What's laid over the picture, and how fast the game runs.
    pub(super) laid: super::camera::Laid,
    /// Why the game is held still, if it is (`World.hold`).
    pub(super) holds: BTreeSet<String>,
    /// The game's screens, by name, as their files have them.
    pub(super) screen_files: Vec<(String, crate::screens::Screen)>,
    /// The texts that finished typing out this tick, by path, to tell.
    pub(super) typed_out: Vec<String>,
    /// The level just come back to, and how long it was left, for game code.
    pub(super) came_back: Option<(String, f64)>,
    /// The game's lines in each language.
    pub(super) translations: crate::lines::Translations,
    /// The player's language, by its code.
    pub(super) language: String,
    /// The player's settings, kept between runs.
    pub(super) settings: super::settings::Settings,
    /// How the game itself has its window, for what the player hasn't
    /// chosen.
    pub(super) window_own: super::settings::Window,
    /// What this build has, of the words its exports can.
    pub(super) features: BTreeSet<String>,
    /// Whether they changed this tick, to be written as it ends.
    pub(super) settings_changed: bool,
    /// The game's conversations, and the one running.
    pub(super) dialogue: super::dialogue::Dialogue,
}

/// The entities game code changed this tick, noted as they change: a
/// plain list, put in order and each kept once only when the tick ends, so
/// noting one costs next to nothing however many there are.
#[derive(Debug, Default)]
pub(super) struct Changed(Vec<EntityId>);

impl Changed {
    pub(super) fn insert(&mut self, id: EntityId) {
        self.0.push(id);
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Each one changed, once, in order.
    pub(super) fn take(&mut self) -> Vec<EntityId> {
        let mut all = std::mem::take(&mut self.0);
        all.sort_unstable();
        all.dedup();
        all
    }
}

impl Extend<EntityId> for Changed {
    fn extend<I: IntoIterator<Item = EntityId>>(&mut self, ids: I) {
        self.0.extend(ids);
    }
}

impl Context {
    /// One tick's length, in seconds.
    pub(super) fn delta(&self) -> f64 {
        1.0 / f64::from(self.ticks_per_second)
    }

    /// The game's time at this tick, in seconds.
    pub(super) fn time(&self) -> f64 {
        self.tick as f64 * self.delta()
    }
}

/// One of the engine's events, sent to game code on an entity: the event's
/// name in game code's `Entity` (`Frame`), and what it carries.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Told {
    pub(super) event: &'static str,
    pub(super) carries: Carried,
}

/// What one of the engine's events carries.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Carried {
    /// One of a library state's options (`FrameEvent`, `Step`).
    Option { state: &'static str, name: String },
    /// An entity (what came into a zone, or the zone).
    Entity(EntityId),
    /// Nothing (a path's end).
    Nothing,
    /// An entity, then one of a library state's options (what a hitbox
    /// struck, and the hitbox).
    EntityAnd {
        /// The entity.
        entity: EntityId,
        /// The state.
        state: &'static str,
        /// The option's name.
        name: String,
    },
    /// An entity bumped into, and how: where, which way it faces there, how
    /// fast and how hard.
    Bump {
        /// The entity.
        other: EntityId,
        /// The point, the normal, the speed and the strength: the first two of
        /// two numbers each, or three in a 3D game.
        how: Vec<f32>,
        /// What the entity is made of there, by name.
        made_of: String,
    },
}

/// An entity's number as game code sees it.
pub(super) fn to_number(id: EntityId) -> f64 {
    let bits = id.to_bits();
    let slot = bits & 0xffff_ffff;
    let generation = (bits >> 32) % GENERATION_MODULO;
    (generation * (1 << SLOT_BITS) + slot) as f64
}

/// The entity game code means by `number`, if it's in the world.
pub(super) fn from_number(world: &World, number: f64) -> Option<EntityId> {
    if !number.is_finite() || number < 0.0 || number.fract() != 0.0 || number >= 9.0e15 {
        return None;
    }
    let number = number as u64;
    let slot = number % (1 << SLOT_BITS);
    let generation = number >> SLOT_BITS;
    // Read from the world's packed links, not the entity's record.
    let link = world.link(slot as usize)?;
    if u64::from(link.generation) % GENERATION_MODULO != generation {
        return None;
    }
    Some(EntityId::from_bits(
        (u64::from(link.generation) << 32) | slot,
    ))
}

/// A number the engine keeps as an `f32`, as game code reads it: its
/// shortest decimal, so 0.6 reads as 0.6 and not 0.600000023841858. One of
/// more than six decimals, as what's moving has, is read as it's kept; it's
/// the same number to the engine either way.
pub(super) fn wide(n: f32) -> f64 {
    let exact = f64::from(n);
    // Past this, an `f32` is always whole.
    if exact.trunc() == exact || exact.abs() >= 16_777_216.0 {
        return exact;
    }
    // Written out, small ones have more decimals than are tried below.
    if exact.abs() < 0.001 {
        return n.to_string().parse().unwrap_or(exact);
    }
    shortest(exact, |short| short as f32 == n)
}

/// A turn the engine keeps in radians, as game code reads it: in degrees, as
/// [`wide`] reads a number.
pub(super) fn degrees(turn: f32) -> f64 {
    let exact = f64::from(turn) * (180.0 / std::f64::consts::PI);
    let whole = exact.round();
    if radians(whole) == turn {
        return whole;
    }
    shortest(exact, |short| radians(short) == turn)
}

/// Degrees as the engine keeps a turn.
pub(super) fn radians(degrees: f64) -> f32 {
    (degrees * (std::f64::consts::PI / 180.0)) as f32
}

/// `exact` with as few decimals as `same` says is still the same number to
/// the engine, up to six; as it is with none that few.
fn shortest(exact: f64, same: impl Fn(f64) -> bool) -> f64 {
    let mut tens = 1.0;
    for _ in 0..6 {
        tens *= 10.0;
        let short = (exact * tens).round() / tens;
        if same(short) {
            return short;
        }
    }
    exact
}

/// Runs `with` on the tick's context.
pub(super) fn context<T>(lua: &Lua, with: impl FnOnce(&mut Context) -> T) -> mlua::Result<T> {
    let mut context = lua
        .app_data_mut::<Context>()
        .ok_or_else(|| mlua::Error::runtime("the engine isn't ready"))?;
    Ok(with(&mut context))
}

/// Runs `with` on entity `number`'s parts, if it's there; nil otherwise.
/// Only reads: the entity isn't marked as changed, so the grids of what's
/// where aren't made again for it.
pub(super) fn on_entity<T>(
    lua: &Lua,
    number: f64,
    with: impl FnOnce(&crate::world::Entity) -> T,
) -> mlua::Result<Option<T>> {
    context(lua, |c| {
        let id = from_number(&c.world, number)?;
        c.world.get(id).map(with)
    })
}

/// What `with` gives for the place of the entity game code knows as
/// `number`, relative to its parent if it has one; nothing if it isn't
/// there.
pub(super) fn on_place<T>(
    lua: &Lua,
    number: f64,
    with: impl FnOnce(crate::world::Transform) -> T,
) -> mlua::Result<Option<T>> {
    context(lua, |c| {
        let id = from_number(&c.world, number)?;
        c.world.local(id).map(with)
    })
}

/// Changes the place of the entity game code knows as `number` with
/// `with`: marked as moved only ([`crate::world::World::place_mut`]), and
/// as changed for game code.
pub(super) fn move_entity(
    lua: &Lua,
    number: f64,
    with: impl FnOnce(&mut crate::world::Transform),
) -> mlua::Result<()> {
    context(lua, |c| {
        if let Some(id) = from_number(&c.world, number)
            && let Some(place) = c.world.place_mut(id)
        {
            with(place);
            c.changed.insert(id);
        }
    })
}

/// Changes entity `number` with `with`, noting it changed; nothing if it
/// isn't there.
pub(super) fn change_entity(
    lua: &Lua,
    number: f64,
    with: impl FnOnce(&mut crate::world::Entity),
) -> mlua::Result<()> {
    context(lua, |c| {
        if let Some(id) = from_number(&c.world, number)
            && let Some(entity) = c.world.get_mut(id)
        {
            with(entity);
            c.changed.insert(id);
        }
    })
}

/// `numbers`, if each is a real number: game code that hands the engine
/// 0/0 or an endless number is told so, by the call's name, rather than
/// leaving a level that can't be drawn or opened again.
pub(super) fn real<const N: usize>(call: &str, numbers: [f64; N]) -> mlua::Result<[f64; N]> {
    // As the engine keeps them: past the biggest `f32`, one is endless.
    if numbers.iter().all(|n| (*n as f32).is_finite()) {
        Ok(numbers)
    } else {
        Err(mlua::Error::runtime(format!(
            "{call} was given something that isn't a number (0/0 or endless)"
        )))
    }
}
