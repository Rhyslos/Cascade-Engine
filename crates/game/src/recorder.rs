//! The last seconds of play, kept: how everything stood a second at a time,
//! and all the physics was told since. Any tick of them is made again from
//! the last whole second before it, by telling it the same: it comes out the
//! same to the last bit ([`Recorder::at`]). In 3D, where everything went is
//! written down instead. The game around it isn't run
//! again: what its code did is what the physics is told.

use crate::body_calls::{Ask, Never};
use crate::carrying::Holds;
use crate::in3d::V3;
use crate::materials::Materials;
use crate::mover::AllFeet;
use crate::solid3::Going3;
use crate::world::{EntityId, Slot, Transform, World};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The most entities a world may have to be kept: copying more each second
/// would be felt.
pub const MOST_KEPT: usize = 5_000;

/// Something the physics was told, or did.
#[derive(Debug, Clone)]
pub(crate) enum Told {
    /// Entities changed, by their slots, as they were then; and those that
    /// only moved.
    Set(Vec<(usize, Slot, Transform)>, Vec<(usize, Transform)>),
    /// Which pairs never meet, from then on.
    Never(Never),
    /// What's carried and pulled, from then on.
    Holds(Holds),
    /// Game code asked something of a body.
    Asked(EntityId, Ask),
    /// It stepped, with what else there is to know.
    Stepped(Box<Stepped>),
    /// Where the 3D physics took things, by their slots.
    Went(Vec<Went>),
}

/// Where the 3D physics took an entity: its place and turn from its parent, and
/// how it goes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Went {
    slot: u32,
    position: V3,
    turn: V3,
    going: Option<Going3>,
}

/// What a step went by, besides the entities.
#[derive(Debug, Clone)]
pub(crate) struct Stepped {
    seconds: f32,
    per_unit: f32,
    feet: AllFeet,
    walked: BTreeMap<EntityId, u64>,
    never: Never,
    holds: Holds,
    kin: BTreeMap<EntityId, EntityId>,
    gravity: [f32; 2],
    materials: Materials,
    held: bool,
    full_movement: bool,
}

/// What's told while it's being written down: nothing while it isn't, and
/// never copied with the world.
#[derive(Debug, Default)]
pub(crate) struct Recording(Option<Box<Log>>);

#[derive(Debug, Default)]
struct Log {
    changed: BTreeSet<u32>,
    moved: BTreeSet<u32>,
    told: Vec<Told>,
}

impl Clone for Recording {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl Recording {
    /// The entity in `slot` changed in some way.
    pub(crate) fn mark(&mut self, slot: u32) {
        if let Some(log) = &mut self.0 {
            log.changed.insert(slot);
        }
    }

    /// The entity in `slot` moved.
    pub(crate) fn mark_moved(&mut self, slot: u32) {
        if let Some(log) = &mut self.0 {
            log.moved.insert(slot);
        }
    }

    fn is_on(&self) -> bool {
        self.0.is_some()
    }
}

impl World {
    /// Writes down what's changed since it last did.
    fn note_changes(&mut self) {
        let Some(log) = &mut self.recording.0 else {
            return;
        };
        let changed = std::mem::take(&mut log.changed);
        let moved = std::mem::take(&mut log.moved);
        if changed.is_empty() && moved.is_empty() {
            return;
        }
        let set = changed
            .iter()
            .filter_map(|n| {
                let n = *n as usize;
                Some((n, self.slots.get(n)?.clone(), *self.places.get(n)?))
            })
            .collect();
        let gone = moved
            .iter()
            .filter(|n| !changed.contains(n))
            .filter_map(|n| Some((*n as usize, *self.places.get(*n as usize)?)))
            .collect();
        log.told.push(Told::Set(set, gone));
    }

    /// Writes down which pairs never meet now.
    pub(crate) fn note_never(&mut self) {
        if let Some(log) = &mut self.recording.0 {
            log.told.push(Told::Never(self.never.clone()));
        }
    }

    /// Writes down what's carried and pulled now.
    pub(crate) fn note_holds(&mut self) {
        if let Some(log) = &mut self.recording.0 {
            log.told.push(Told::Holds(self.holds.clone()));
        }
    }

    /// Writes down that game code asks `ask` of the body of `id`.
    pub(crate) fn note_ask(&mut self, id: EntityId, ask: &Ask) {
        if self.recording.is_on() {
            self.note_changes();
            if let Some(log) = &mut self.recording.0 {
                log.told.push(Told::Asked(id, ask.clone()));
            }
        }
    }

    /// Writes down that a step's coming, and stops writing for as long as it
    /// takes: what it changes, it'll change again. Given back to
    /// [`World::noted_step`].
    pub(crate) fn note_step(&mut self, seconds: f32, per_unit: f32) -> Recording {
        if self.recording.is_on() {
            self.note_changes();
            let stepped = Stepped {
                seconds,
                per_unit,
                feet: self.feet.clone(),
                walked: self.bodies.walked_map(),
                never: self.never.clone(),
                holds: self.holds.clone(),
                kin: self.kin.clone(),
                gravity: self.gravity(),
                materials: self.materials.clone(),
                held: self.held,
                full_movement: self.full_movement,
            };
            if let Some(log) = &mut self.recording.0 {
                log.told.push(Told::Stepped(Box::new(stepped)));
            }
        }
        std::mem::take(&mut self.recording)
    }

    /// Writes down where the 3D physics took `moved`, each of which it wrote to
    /// the level with nothing written down.
    pub(crate) fn note_went(&mut self, moved: &[EntityId]) {
        if !self.recording.is_on() {
            return;
        }
        let went = moved.iter().filter_map(|id| {
            let is = self.in3d(*id)?;
            Some(Went {
                slot: id.slot() as u32,
                position: is.position,
                turn: is.turn,
                going: is.body.as_ref().and_then(|body| body.going),
            })
        });
        let went: Vec<Went> = went.collect();
        if let Some(log) = self.recording.0.as_mut().filter(|_| !went.is_empty()) {
            log.told.push(Told::Went(went));
        }
    }

    /// The step's done: writing goes on.
    pub(crate) fn noted_step(&mut self, recording: Recording) {
        self.recording = recording;
    }

    /// It and its physics, to go on from by themselves.
    fn copy_whole(&self) -> World {
        let mut copy = self.clone();
        copy.bodies = self.bodies.copy();
        copy
    }

    /// Does what `told` says.
    fn do_again(&mut self, told: &Told) {
        match told {
            Told::Set(set, moved) => {
                for (n, slot, place) in set {
                    self.put_slot(*n, slot.clone(), *place);
                }
                for (n, place) in moved {
                    if let Some(id) = self.at_slot(*n)
                        && let Some(now) = self.place_mut(id)
                    {
                        *now = *place;
                    }
                }
            }
            Told::Never(never) => self.never.clone_from(never),
            Told::Holds(holds) => self.holds.clone_from(holds),
            Told::Asked(id, ask) => {
                let per_unit = self.bodies.per_unit();
                self.ask_body(*id, per_unit, ask);
            }
            Told::Stepped(by) => {
                self.feet = by.feet.clone();
                self.never = by.never.clone();
                self.holds = by.holds.clone();
                self.kin.clone_from(&by.kin);
                self.held = by.held;
                self.full_movement = by.full_movement;
                self.tick = by.seconds;
                self.bodies.set_walked(&by.walked);
                self.set_gravity(by.gravity);
                self.set_materials(by.materials.clone());
                self.step_flat(by.seconds, by.per_unit);
            }
            Told::Went(went) => {
                for one in went {
                    let id = self.at_slot(one.slot as usize);
                    let is = id.and_then(|id| self.get_mut(id)?.in3d.as_deref_mut());
                    let Some(is) = is else {
                        continue;
                    };
                    (is.position, is.turn) = (one.position, one.turn);
                    if let Some(body) = &mut is.body {
                        body.going = one.going;
                    }
                }
            }
        }
    }

    /// One number that's the same only if the physics stands and goes just
    /// the same: 0 without any.
    pub fn physics_print(&self) -> u64 {
        self.bodies.get().map_or(0, |b| b.space.fingerprint())
    }
}

/// The last seconds of a game being played.
#[derive(Debug, Default)]
pub struct Recorder {
    /// How it stood after a tick, about every second, the oldest first.
    marks: VecDeque<(u64, World)>,
    /// What was told in each tick since the oldest of those.
    ticks: VecDeque<(u64, Vec<Told>)>,
    /// How many ticks it keeps, and how many apart its marks are.
    keeps: u64,
    apart: u64,
}

impl Recorder {
    /// One that keeps the last `seconds` of a game of `ticks` a second.
    pub fn new(seconds: u32, ticks: u32) -> Self {
        Self {
            keeps: u64::from(seconds) * u64::from(ticks.max(1)),
            apart: u64::from(ticks.max(1)),
            ..Self::default()
        }
    }

    /// Notes `world` as it is after the tick `tick`. Begins afresh with
    /// another world, or after a gap.
    pub fn note(&mut self, world: &mut World, tick: u64) {
        if world.slots.len() > MOST_KEPT {
            self.forget();
            world.recording = Recording(None);
            return;
        }
        let goes_on = self.last() == Some(tick.wrapping_sub(1)) && world.recording.is_on();
        if goes_on {
            world.note_changes();
            let told = world.recording.0.as_mut();
            let told = told.map(|log| std::mem::take(&mut log.told));
            self.ticks.push_back((tick, told.unwrap_or_default()));
        } else {
            self.forget();
            world.recording = Recording(Some(Box::default()));
        }
        let marked = self.marks.back().map(|(at, _)| *at);
        if marked.is_none_or(|at| tick >= at + self.apart) {
            self.marks.push_back((tick, world.copy_whole()));
        }
        // The oldest go once the next mark is as old as is kept.
        while let Some((next, _)) = self.marks.get(1)
            && next + self.keeps <= tick
        {
            let from = *next;
            self.marks.pop_front();
            self.ticks.retain(|(at, _)| *at > from);
        }
    }

    /// Lets go of everything.
    pub fn forget(&mut self) {
        self.marks.clear();
        self.ticks.clear();
    }

    /// The last tick it knows.
    pub fn last(&self) -> Option<u64> {
        let ticks = self.ticks.back().map(|(at, _)| *at);
        ticks.or(self.marks.back().map(|(at, _)| *at))
    }

    /// The first and last ticks it can give back.
    pub fn kept(&self) -> Option<(u64, u64)> {
        let first = self.marks.front()?.0;
        let last = self.last()?;
        Some((first.max((last + 1).saturating_sub(self.keeps)), last))
    }

    /// The world as it stood after the tick `tick`, with its physics: made
    /// again from the last mark before it, or from `from`, one given before
    /// and the tick it's of, if that's nearer.
    pub fn at(&self, tick: u64, from: Option<(u64, World)>) -> Option<World> {
        self.kept().filter(|(first, _)| *first <= tick)?;
        let marks = self.marks.iter().rev();
        let mark = marks.clone().find(|(at, _)| *at <= tick)?;
        let (mut at, mut world) = match from {
            Some((at, world)) if at <= tick && at >= mark.0 => (at, world),
            _ => (mark.0, mark.1.copy_whole()),
        };
        for (n, told) in &self.ticks {
            if *n > at && *n <= tick {
                told.iter().for_each(|told| world.do_again(told));
                at = *n;
            }
        }
        (at == tick).then_some(world)
    }
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;
