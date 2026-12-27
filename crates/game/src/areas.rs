//! Areas: zones that move what's in them. Wind, gravity of their own, a pull
//! to a point, thick air, or water; bodies are pushed each tick before the
//! physics steps, and characters feel them as they move. And blasts: one push
//! out from a point, sheltered by walls.

use crate::asking::{Asked, Looking};
use crate::bodies::Bodies;
use crate::kinds::Kind;
use crate::rays::OneWay;
use crate::world::{EntityId, Transform, World, length};
use crate::zones::{Placed, Zone, ZoneShape};
use physics::areas::{Area, Does, Felt, Going, Outline};
use physics::maths::{Bounds, Place, V2, v2};
use physics::shapes::Shape;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The fastest wind and current, and the hardest pull, in units a second.
pub const HARDEST: f32 = 10_000.0;
/// The most slowing, strength and weight an area may have.
pub const MOST: f32 = 1_000.0;

/// The slowest that something splashes into water, in units a second.
const SPLASHES: f32 = 3.0;

/// What an area on a zone does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    /// Blows what it catches along.
    #[default]
    Wind,
    /// Has gravity of its own.
    Gravity,
    /// Pulls to a point, or pushes away from it.
    Pull,
    /// Slows what goes through it.
    Slow,
    /// Floats things.
    Water,
    /// Only notices what comes in and goes out: in 3D, where a zone's an area.
    Notices,
    /// Lets water run through: in 3D, a hole or a door between tanks, or to the
    /// sea.
    Opening,
}

impl What {
    /// Each, in order.
    pub const ALL: [What; 5] = [
        What::Wind,
        What::Gravity,
        What::Pull,
        What::Slow,
        What::Water,
    ];

    /// Its name, on the card.
    pub fn name(self) -> &'static str {
        match self {
            What::Wind => "Wind",
            What::Gravity => "Gravity",
            What::Pull => "Pull",
            What::Slow => "Thick air",
            What::Water => "Water",
            What::Notices => "Only notices",
            What::Opening => "Opening",
        }
    }
}

/// What a zone does to what's in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ZoneArea {
    /// What it does.
    pub does: What,
    /// The wind's or the current's speed, or how gravity pulls, across and
    /// up, turning with its entity.
    #[serde(with = "crate::short")]
    pub way: [f32; 2],
    /// How strong the wind is, how hard it pulls (under 0, pushes), or how
    /// quickly things slow down.
    #[serde(with = "crate::short")]
    pub strength: f32,
    /// How hard a pull takes things round its point.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub round: f32,
    /// How far from its point a pull has faded to nothing: 0 never fades.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub reach: f32,
    /// A pull's point, from its entity's place.
    #[serde(with = "crate::short")]
    pub at: [f32; 2],
    /// Its gravity is on top of what's there already, not in place of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adds: bool,
    /// Which gravity goes first where two take the place of what's there:
    /// the higher.
    #[serde(skip_serializing_if = "is_zero")]
    pub first: i32,
    /// What a square unit of the water weighs: what weighs less floats.
    #[serde(with = "crate::short")]
    pub heavy: f32,
    /// How much its strength comes and goes: 0 is steady, 1 sometimes stops.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub varies: f32,
    /// How long a gust takes, in seconds.
    #[serde(with = "crate::short")]
    pub gusts: f32,
    /// Only what has one of these tags: empty for everything.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Only what's made of this material: empty for everything.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub material: String,
    /// How water is drawn: none to draw it some other way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawn: Option<crate::ripples::Drawn>,
    /// The moment played where something splashes into the water: empty for
    /// none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub splash: String,
    /// Leaves characters alone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_characters: bool,
    /// Switched off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// How much of all that, as game code sets it: 1 as made.
    #[serde(with = "crate::short", skip_serializing_if = "is_one")]
    pub share: f32,
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn is_zero(v: &i32) -> bool {
    *v == 0
}

impl Default for ZoneArea {
    fn default() -> Self {
        Self::new(What::Wind)
    }
}

impl ZoneArea {
    /// One that does `does`, set as it's usually wanted.
    pub fn new(does: What) -> Self {
        Self {
            does,
            way: match does {
                What::Wind => [10.0, 0.0],
                What::Gravity => [0.0, 20.0],
                _ => [0.0, 0.0],
            },
            strength: match does {
                What::Wind => 1.0,
                What::Pull => 60.0,
                What::Slow | What::Water => 3.0,
                What::Gravity | What::Notices | What::Opening => 0.0,
            },
            round: 0.0,
            reach: if does == What::Pull { 4.0 } else { 0.0 },
            at: [0.0, 1.0],
            adds: false,
            first: 0,
            heavy: 1.5,
            varies: 0.0,
            gusts: 2.0,
            tags: Vec::new(),
            material: String::new(),
            drawn: (does == What::Water).then(crate::ripples::Drawn::default),
            splash: String::new(),
            not_characters: false,
            off: false,
            share: 1.0,
        }
    }
}

/// Why `area` can't be used as it is, if it can't.
pub fn area_problem(area: &ZoneArea) -> Option<String> {
    let within = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    let fast = [area.way[0], area.way[1], area.strength, area.round];
    if !fast.into_iter().all(|v| within(v, HARDEST)) {
        return Some(format!("its strength can be {HARDEST} at most"));
    }
    if !(within(area.heavy, MOST) && area.heavy >= 0.0) || !within(area.share, MOST) {
        return Some(format!("its water weighs from 0 to {MOST}"));
    }
    if !area
        .at
        .iter()
        .chain([&area.reach])
        .all(|v| within(*v, crate::colliders::BIGGEST))
        || area.reach < 0.0
    {
        return Some("its point is too far away".to_string());
    }
    if let Some(drawn) = &area.drawn {
        let colours = drawn.colour.iter().chain(&drawn.top);
        let small = [drawn.line, drawn.waves];
        if !colours.into_iter().all(|c| (0.0..=1.0).contains(c))
            || !small.iter().all(|v| (0.0..=10.0).contains(v))
        {
            return Some("its water's colours go from 0 to 1, and its waves to 10".to_string());
        }
    }
    if area.splash.chars().count() > 200 {
        return Some("its splash's name is too long".to_string());
    }
    if !(0.0..=1.0).contains(&area.varies) || !(0.05..=600.0).contains(&area.gusts) {
        return Some("its gusts take from 0.05 to 600 seconds".to_string());
    }
    None
}

/// An area as it was last looked at, with its shape in plain pieces.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    zone: Zone,
    placed: Transform,
    pieces: Vec<Vec<V2>>,
}

/// The areas as last looked at: worked out again as they change.
#[derive(Debug, Clone, Default)]
pub(crate) struct KnownAreas {
    known: BTreeMap<EntityId, Known>,
    /// What was in water, and which.
    wet: BTreeMap<EntityId, EntityId>,
    /// The bounds of those that changed, to wake what's in them.
    pub(crate) stirred: Vec<Bounds>,
    /// The slots of those with areas and of what they hang from: when one of
    /// them moves, the areas are looked at again.
    watched: BTreeSet<u32>,
    /// The slots changed since they were looked at.
    changed: Vec<u32>,
    /// They're as they were looked at, but for what's in `changed`.
    looked: bool,
    /// Those that are on as they push at a time.
    now: Option<(f64, Arc<Vec<Pushing>>)>,
}

/// More changed than this, the areas are looked at again whatever it was.
const MANY: usize = 64;

impl KnownAreas {
    /// The entity in `slot` may have changed in any way.
    pub(crate) fn mark(&mut self, slot: u32) {
        if !self.looked {
            return;
        }
        if self.changed.len() >= MANY {
            self.looked = false;
            self.changed.clear();
        } else {
            self.changed.push(slot);
        }
    }

    /// The entity in `slot` moved.
    pub(crate) fn mark_moved(&mut self, slot: u32) {
        if self.looked && !self.watched.is_empty() && self.watched.contains(&slot) {
            self.looked = false;
        }
    }
}

/// An area that's on, as it pushes now.
#[derive(Debug, Clone)]
struct Pushing {
    id: EntityId,
    area: Area,
    /// The box round it.
    bounds: Option<Bounds>,
}

/// So near, in units, that how numbers are rounded may count.
const NEARLY: f32 = 0.05;

/// `round`, with room for rounding.
fn nearly(round: Bounds) -> Bounds {
    let far = [round.low.x, round.low.y, round.high.x, round.high.y];
    let far = far.into_iter().map(f32::abs).fold(0.0, f32::max);
    round.grown(NEARLY + far * 1.0e-6)
}

/// Everything something feels of the areas it's in.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Feels {
    /// The gravity there.
    pub gravity: [f32; 2],
    /// How fast the rest speeds it up, each second.
    pub gains: [f32; 2],
    /// How much of it is under water, 0 to 1.
    pub under: f32,
    /// Whether any area's there.
    pub any: bool,
}

/// The plain pieces of `zone`, from its entity's place, standing at `placed`.
pub(crate) fn pieces_of(zone: &Zone, placed: &Transform) -> Vec<Vec<V2>> {
    let from = placed.position;
    let seen = |p: [f32; 2]| v2(p[0] - from[0], p[1] - from[1]);
    let ring: Vec<V2> = match zone.placed(placed) {
        Placed::Box([low, high]) => {
            let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
            corners.map(seen).to_vec()
        }
        Placed::Circle(middle, radius) => {
            let sides = 32;
            let step = std::f32::consts::TAU / sides as f32;
            let corner = |n: usize| {
                let turn = physics::maths::Turn::by(step * n as f32);
                seen(middle) + v2(turn.c, turn.s) * radius
            };
            (0..sides).map(corner).collect()
        }
        Placed::Outline(points) => {
            let points: Vec<V2> = points.into_iter().map(seen).collect();
            if points.len() < 3 {
                return Vec::new();
            }
            let bits = Shape::outline(&points).bits().unwrap_or_default();
            return bits.iter().map(|b| b.corners().to_vec()).collect();
        }
    };
    vec![ring]
}

/// How strong a gust is at `time`, from 0 to 1, smoothly from one to the
/// next, each its own by `seed`.
fn gust(seed: u64, time: f64) -> f32 {
    let whole = time.floor();
    let level = |n: f64| {
        let mut random = crate::random::Random::new(seed ^ (n as i64 as u64).rotate_left(17));
        random.float() as f32
    };
    let part = (time - whole) as f32;
    let smooth = part * part * (3.0 - 2.0 * part);
    let (from, to) = (level(whole), level(whole + 1.0));
    from + (to - from) * smooth
}

impl World {
    /// Looks at the areas again, those that changed since last time worked
    /// out anew: whether there are any on.
    pub(crate) fn know_areas(&mut self) -> bool {
        if self.areas.looked {
            let changed = std::mem::take(&mut self.areas.changed);
            let matters = |slot: &u32| {
                let entity = self.slots.get(*slot as usize);
                let zone = entity.and_then(|s| s.entity.as_ref()?.zone.as_ref());
                self.areas.watched.contains(slot) || zone.is_some_and(|z| z.area.is_some())
            };
            if !changed.iter().any(matters) {
                return !self.areas.known.is_empty();
            }
        }
        self.look_at_areas();
        !self.areas.known.is_empty()
    }

    /// Looks at every area again.
    fn look_at_areas(&mut self) {
        let ids = self.having(Kind::Area);
        self.areas.looked = true;
        self.areas.changed.clear();
        self.areas.watched.clear();
        self.areas.now = None;
        for id in &ids {
            let mut at = Some(*id);
            while let Some(here) = at
                && self.areas.watched.insert(here.slot() as u32)
            {
                at = self.get(here).and_then(crate::world::Entity::parent);
            }
        }
        let mut before = std::mem::take(&mut self.areas.known);
        let mut known = BTreeMap::new();
        for id in ids {
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            let Some(zone) = self.get(id).and_then(|e| e.zone.as_ref()) else {
                continue;
            };
            let on = zone
                .area
                .as_deref()
                .is_some_and(|a| !a.off && area_problem(a).is_none());
            if !on {
                continue;
            }
            let was = match before.remove(&id) {
                Some(was) if was.placed == placed && was.zone == *zone => {
                    known.insert(id, was);
                    continue;
                }
                was => was,
            };
            let zone = zone.clone();
            let pieces = pieces_of(&zone, &placed);
            let now = Known {
                zone,
                placed,
                pieces,
            };
            self.areas.stirred.extend(now.bounds());
            self.areas.stirred.extend(was.and_then(|w| w.bounds()));
            known.insert(id, now);
        }
        // Those gone or switched off let go of what they held up.
        for gone in before.values() {
            self.areas.stirred.extend(gone.bounds());
        }
        self.areas.known = known;
    }

    /// The areas that are on, as the physics works them out now: gravity
    /// first, and of those the one that goes first.
    fn areas_now(&mut self) -> Arc<Vec<Pushing>> {
        let time = self.area_time;
        match &self.areas.now {
            Some((at, now)) if *at == time => Arc::clone(now),
            _ => {
                let now = Arc::new(self.areas_at(time));
                self.areas.now = Some((time, Arc::clone(&now)));
                now
            }
        }
    }

    /// As [`World::areas_now`], worked out anew.
    fn areas_at(&self, time: f64) -> Vec<Pushing> {
        let mut found: Vec<Pushing> = Vec::new();
        let mut order: Vec<(&EntityId, &Known)> = self.areas.known.iter().collect();
        order.sort_by_key(|(id, known)| {
            let area = known.zone.area.as_deref();
            let gravity = area.is_some_and(|a| a.does == What::Gravity);
            (
                !gravity,
                std::cmp::Reverse(area.map_or(0, |a| a.first)),
                **id,
            )
        });
        for (id, known) in order {
            let Some(area) = known.zone.area.as_deref() else {
                continue;
            };
            let mut share = area.share;
            if area.varies > 0.0 {
                let seed = id.slot() as u64 + 1;
                share *= 1.0 - area.varies * gust(seed, time / f64::from(area.gusts));
            }
            let turn = physics::maths::Turn::by(known.placed.rotation);
            let way = turn.turn(V2::from(area.way)) * share;
            let does = match area.does {
                What::Notices | What::Opening => continue,
                What::Wind => Does::Wind {
                    speed: way,
                    strength: area.strength.max(0.0),
                },
                What::Gravity => Does::Gravity {
                    pull: way,
                    instead: !area.adds,
                },
                What::Pull => Does::Pull {
                    at: Place::from(known.placed.then(&Transform::at(area.at)).position),
                    strength: area.strength * share,
                    round: area.round * share,
                    reach: area.reach,
                },
                What::Slow => Does::Slow {
                    going: (area.strength * share).max(0.0),
                    spinning: (area.strength * share).max(0.0),
                },
                What::Water => Does::Water {
                    heavy: area.heavy,
                    current: way,
                    thick: area.strength.max(0.0),
                },
            };
            let area = Area {
                pieces: known.pieces.clone(),
                from: Place::from(known.placed.position),
                does,
            };
            found.push(Pushing {
                id: *id,
                bounds: area.bounds(),
                area,
            });
        }
        found
    }

    /// Whether the area on `on` does anything to `id`, which has `material`.
    fn area_takes(&self, on: EntityId, id: EntityId, material: &str) -> bool {
        let known = self.areas.known.get(&on);
        let (Some(known), Some(entity)) = (known, self.get(id)) else {
            return false;
        };
        let Some(area) = known.zone.area.as_deref() else {
            return false;
        };
        let layers = entity.collider.as_ref().map_or(u16::MAX, |c| c.layers);
        let tagged = area.tags.is_empty() || area.tags.iter().any(|t| entity.tags.contains(t));
        let made = area.material.is_empty() || area.material == material;
        let walks = entity.character.is_some() && area.not_characters;
        on != id
            && !walks
            && tagged
            && made
            && layers & known.zone.layers != 0
            && !self.is_family(on, id)
    }

    /// Notes that `id`, going at `moving`, is in the water of one of `areas` or
    /// in none, and plays its splash as it comes in fast enough.
    fn note_wet(&mut self, id: EntityId, areas: &[Pushing], moving: V2) {
        let at = self.world_transform(id).map(|t| t.position);
        let Some(area) = self
            .get(id)
            .zip(self.world_transform(id))
            .and_then(|(e, placed)| crate::colliders::area_of(e, &placed, 16.0))
        else {
            return;
        };
        let near = nearly(Bounds::new(area[0].into(), area[1].into()));
        let water = areas.iter().find(|p| {
            matches!(p.area.does, Does::Water { .. })
                && p.bounds.is_none_or(|b| b.meets(&near))
                && (self.areas.known.get(&p.id))
                    .is_some_and(|k| k.zone.placed(&k.placed).overlaps(&area))
        });
        let Some(Pushing { id: on, .. }) = water else {
            self.areas.wet.remove(&id);
            return;
        };
        let new = self.areas.wet.insert(id, *on).is_none();
        let known = self.areas.known.get(on);
        let splash = known
            .and_then(|k| k.zone.area.as_deref())
            .map(|a| a.splash.clone())
            .filter(|s| !s.is_empty());
        let top = known.and_then(|k| Some(k.zone.area(&k.placed)?[1][1]));
        if let (true, Some(splash), Some(top), Some(at)) =
            (new && moving.length() > SPLASHES, splash, top, at)
        {
            self.play_felt(&splash, id, [at[0], top], moving.length());
        }
    }

    /// Everything `id` feels, going as `going`: `outlines` are its edges, and
    /// `share` how much of the world's gravity it takes.
    fn feels(
        &self,
        areas: &[&Pushing],
        id: EntityId,
        material: &str,
        (outlines, going): (&[Outline], &Going),
        seconds: f32,
    ) -> (V2, Felt) {
        let mut gravity = V2::from(self.gravity());
        let mut all = Felt::default();
        let mut replaced = false;
        // Where it'll be half way through, as `Area::felt` looks.
        let middle = going.middle.moved(going.moving * (seconds * 0.5));
        let middle = middle.seen_from(Place::new(0.0, 0.0));
        let mut points = outlines.iter().flat_map(|o| &o.points).map(|p| *p + middle);
        let Some(first) = points.next() else {
            return (gravity, all);
        };
        let round = Bounds::new(first, first);
        let round = points.fold(round, |b, p| b.with(&Bounds::new(p, p)));
        let round = nearly(round);
        for pushing in areas {
            let (on, area) = (pushing.id, &pushing.area);
            if !pushing.bounds.is_some_and(|b| b.meets(&round))
                || !self.area_takes(on, id, material)
            {
                continue;
            }
            let instead = matches!(area.does, Does::Gravity { instead: true, .. });
            if instead && replaced {
                continue;
            }
            let Some(felt) = area.felt(outlines, going, gravity, seconds) else {
                continue;
            };
            match area.does {
                Does::Gravity { .. } => {
                    gravity += felt.push * (1.0 / going.weight);
                    replaced |= instead;
                }
                _ => {
                    all.push += felt.push;
                    all.twist += felt.twist;
                    if matches!(area.does, Does::Water { .. }) {
                        all.share = all.share.max(felt.share);
                    }
                }
            }
        }
        (gravity, all)
    }

    /// What `id`, a character going at `moving`, feels of the areas it's in:
    /// nothing in none.
    pub(crate) fn character_feels(
        &mut self,
        id: EntityId,
        moving: [f32; 2],
        seconds: f32,
        per_unit: f32,
    ) -> Option<Feels> {
        if !self.know_areas() {
            return None;
        }
        let areas = self.areas_now();
        let at = self.middle_of(id, per_unit)?;
        let placed = self.world_transform(id)?;
        let round = crate::colliders::area_of(self.get(id)?, &placed, per_unit)?;
        let round = Bounds::new(round[0].into(), round[1].into());
        let round = nearly(round.swept(V2::from(moving) * seconds));
        let near: Vec<&Pushing> = (areas.iter())
            .filter(|p| p.bounds.is_some_and(|b| b.meets(&round)))
            .collect();
        if near.is_empty() {
            self.note_wet(id, &areas, moving.into());
            return Some(Feels {
                gravity: self.gravity(),
                any: true,
                ..Feels::default()
            });
        }
        let bits = self.own_bits(id, per_unit);
        let outlines = physics::areas::outlines_from(&bits, V2::from(at));
        let size: f32 = bits.iter().map(physics::shapes::area_of).sum();
        let entity = self.get(id)?;
        let weight = entity.character.as_deref().and_then(|c| c.weight);
        let material = self.material_name(id);
        let going = Going {
            middle: Place::from(at),
            moving: moving.into(),
            spinning: 0.0,
            weight: weight.unwrap_or(size).max(0.01),
            turning: 1.0,
        };
        let (gravity, felt) = self.feels(&near, id, &material, (&outlines, &going), seconds);
        self.note_wet(id, &areas, going.moving);
        Some(Feels {
            gravity: gravity.into(),
            gains: (felt.push * (1.0 / going.weight)).into(),
            under: felt.share,
            any: true,
        })
    }

    /// What the collider of `id` is made of, by name: empty for no material.
    fn material_name(&self, id: EntityId) -> String {
        let collider = self.get(id).and_then(|e| e.collider.as_ref());
        collider.map_or(String::new(), |c| {
            crate::materials::material_of(c).to_string()
        })
    }

    /// The gravity where `id` is, pulls to a point counted, as it last was;
    /// and how much of it is under water.
    pub fn felt_there(&mut self, id: EntityId, per_unit: f32) -> ([f32; 2], f32) {
        let nothing = (self.gravity(), 0.0);
        if !self.know_areas() {
            return nothing;
        }
        let Some(at) = self.middle_of(id, per_unit) else {
            return nothing;
        };
        let bits = self.own_bits(id, per_unit);
        let outlines = physics::areas::outlines_from(&bits, V2::from(at));
        let going = Going {
            middle: Place::from(at),
            moving: V2::ZERO,
            spinning: 0.0,
            weight: 1.0,
            turning: 1.0,
        };
        let areas = self.areas_now();
        let (pulls, others): (Vec<_>, Vec<_>) = areas
            .iter()
            .partition(|p| matches!(p.area.does, Does::Pull { .. } | Does::Gravity { .. }));
        let (material, of) = (self.material_name(id), (&outlines[..], &going));
        let (gravity, felt) = self.feels(&pulls, id, &material, of, 1.0 / 60.0);
        let under = self.feels(&others, id, &material, of, 1.0 / 60.0);
        ((gravity + felt.push).into(), under.1.share)
    }

    /// The winds that blow now.
    pub(crate) fn winds(&self) -> Winds {
        let is_wind = |k: &Known| {
            let area = k.zone.area.as_deref();
            area.is_some_and(|a| a.does == What::Wind)
        };
        if !self.areas.known.values().any(is_wind) {
            return Winds::default();
        }
        let now = match &self.areas.now {
            Some((at, now)) if *at == self.area_time => Arc::clone(now),
            _ => Arc::new(self.areas_at(self.area_time)),
        };
        let blows = |p: &Pushing| {
            let known = self.areas.known.get(&p.id)?;
            match p.area.does {
                Does::Wind { speed, .. } => Some((known.zone.placed(&known.placed), speed)),
                _ => None,
            }
        };
        Winds(now.iter().filter_map(blows).collect())
    }

    /// Pushes out from `at` everything no farther than `radius`, `strength`
    /// at the middle and fading to nothing at the edge; walls that never move
    /// shelter what's behind them, if `sheltered`. What it pushed.
    pub fn blast(
        &mut self,
        at: [f32; 2],
        radius: f32,
        strength: f32,
        sheltered: bool,
        per_unit: f32,
    ) -> Vec<EntityId> {
        let looking = Looking {
            one_way: OneWay::Always,
            inside: true,
            ..Looking::default()
        };
        let near = self.within_shape(&Asked::Circle(at, radius), &looking, per_unit);
        let falls = |world: &World, id: EntityId| {
            world.get(id).is_some_and(|e| {
                e.character.is_some() || e.body.as_deref().is_some_and(crate::body::Body::is_loose)
            })
        };
        self.blast_breaks(at, radius, strength, per_unit);
        let mut pushed = Vec::new();
        for near in near {
            // What a child's collider is part of, or itself.
            let id = Bodies::owner(self, near);
            if !falls(self, id) || pushed.contains(&id) {
                continue;
            }
            let bits = self.own_bits(near, per_unit);
            let Some(middle) = self.middle_of(near, per_unit) else {
                continue;
            };
            // Its corners and its middle: how many the blast sees.
            let corners = bits.iter().flat_map(|b| {
                let middle = V2::from(middle);
                b.corners()
                    .iter()
                    .map(move |c| <[f32; 2]>::from(*c + (middle - *c) * 0.1))
            });
            let places: Vec<[f32; 2]> = corners.chain([middle]).collect();
            let mut seen = Vec::new();
            for place in &places {
                let by = [place[0] - at[0], place[1] - at[1]];
                let met = if sheltered {
                    self.sweep_all(&Asked::Point(at), by, &looking, per_unit)
                } else {
                    Vec::new()
                };
                let shelters = met.iter().any(|hit| {
                    let owner = Bodies::owner(self, hit.entity);
                    owner != id && !falls(self, owner) && hit.distance < length(by) - 0.01
                });
                if !shelters {
                    seen.push(*place);
                }
            }
            if seen.is_empty() {
                continue;
            }
            let count = seen.len() as f32;
            let share = count / places.len() as f32;
            let hit = seen.iter().fold([0.0, 0.0], |sum, p| {
                [sum[0] + p[0] / count, sum[1] + p[1] / count]
            });
            let nearest = self
                .nearest_of(near, at, per_unit)
                .map_or(0.0, |p| length([p[0] - at[0], p[1] - at[1]]));
            let fades = (1.0 - nearest / radius).clamp(0.0, 1.0);
            let by = [middle[0] - at[0], middle[1] - at[1]];
            let far = length(by);
            let way = if far > 0.01 {
                by.map(|v| v / far)
            } else {
                [0.0, 1.0]
            };
            let hard = strength * fades * share;
            let knock = way.map(|v| v * hard);
            if fades <= 0.0 || !knock.iter().all(|v| v.is_finite()) {
                continue;
            }
            let loose = self.get(id).and_then(|e| e.body.as_deref());
            if loose.is_some_and(crate::body::Body::is_loose) {
                self.knock(id, knock, Some(hit), per_unit);
            } else {
                let weight = self
                    .get(id)
                    .and_then(|e| e.character.as_deref()?.weight)
                    .unwrap_or(1.0);
                let most = crate::character::HARDEST_PUSH;
                let speed = knock.map(|v| (v / weight).clamp(-most, most));
                if let Some(c) = self.get_mut(id).and_then(|e| e.character.as_mut()) {
                    c.push(speed);
                }
            }
            pushed.push(id);
        }
        pushed
    }

    /// The place on the collider of `id` nearest `at`.
    pub(crate) fn nearest_of(
        &mut self,
        id: EntityId,
        at: [f32; 2],
        per_unit: f32,
    ) -> Option<[f32; 2]> {
        let point = physics::shapes::Bit::round(V2::from(at), 0.0);
        let bits = self.own_bits(id, per_unit);
        let all = bits.iter().map(|b| physics::reaching::apart(&point, b));
        let nearest = all.min_by(|a, b| a.far.total_cmp(&b.far))?;
        Some(if nearest.far <= 0.0 {
            at
        } else {
            nearest.on_b.into()
        })
    }
}

/// The winds that blow: where, and how fast.
#[derive(Debug, Clone, Default)]
pub(crate) struct Winds(Vec<(Placed, V2)>);

impl Winds {
    /// How the wind blows at `at`, in units a second: nothing where none does.
    pub(crate) fn at(&self, at: [f32; 2]) -> [f32; 2] {
        let mut all = [0.0, 0.0];
        for (_, speed) in self.0.iter().filter(|(placed, _)| placed.contains(at)) {
            all = [all[0] + speed.x, all[1] + speed.y];
        }
        all
    }
}

impl Known {
    fn bounds(&self) -> Option<Bounds> {
        Area {
            pieces: self.pieces.clone(),
            from: Place::from(self.placed.position),
            does: Does::Slow {
                going: 0.0,
                spinning: 0.0,
            },
        }
        .bounds()
    }
}

impl Bodies {
    /// Pushes every body in an area as it says, for a step of `seconds`.
    pub(crate) fn push_areas(&mut self, world: &mut World, seconds: f32) {
        let any = world.know_areas();
        for area in std::mem::take(&mut world.areas.stirred) {
            self.space.wake_near(&area);
        }
        if !any {
            return;
        }
        let areas = world.areas_now();
        let all: Vec<&Pushing> = areas.iter().collect();
        let mut found: BTreeMap<EntityId, physics::body::Key> = BTreeMap::new();
        for one in areas.iter() {
            let Some(bounds) = one.bounds else {
                continue;
            };
            let known = world.areas.known.get(&one.id);
            let gusts = known
                .and_then(|k| k.zone.area.as_deref())
                .is_some_and(|a| a.varies > 0.0);
            for key in self.space.loose_near(&bounds) {
                let Some(id) = self.names.get(&key).copied() else {
                    continue;
                };
                let asleep = self.space.state(key).is_some_and(|s| !s.awake);
                if asleep && gusts {
                    // A gust may take what slept through a lull.
                    self.space.wake(key);
                } else if asleep {
                    continue;
                }
                found.insert(id, key);
            }
        }
        let characters =
            |id: &EntityId, world: &World| world.get(*id).is_some_and(|e| e.character.is_some());
        let mut wet = std::mem::take(&mut world.areas.wet);
        wet.retain(|id, _| found.contains_key(id) || characters(id, world));
        world.areas.wet = wet;
        for (id, key) in found {
            let Some(state) = self.space.state(key) else {
                continue;
            };
            let outlines = self.space.outlines(key);
            let going = Going {
                middle: state.middle,
                moving: state.moving,
                spinning: state.spinning,
                weight: state.weight,
                turning: state.turning,
            };
            let material = self.made_of(world, key, 0, id);
            let felt = world.feels(&all, id, &material, (&outlines, &going), seconds);
            let (gravity, felt) = felt;
            let share = world
                .get(id)
                .and_then(|e| e.body.as_deref())
                .map_or(1.0, |b| b.gravity);
            let more = (gravity - V2::from(world.gravity())) * (state.weight * share);
            self.space.bear(key, felt.push + more, felt.twist);
            world.note_wet(id, &areas, state.moving);
        }
    }
}

/// Whether `zone`, as an area, has a shape its pieces can be cut from.
pub fn has_pieces(zone: &Zone) -> bool {
    !matches!(zone.shape, ZoneShape::Freeform { .. })
        || !pieces_of(zone, &Transform::default()).is_empty()
}

#[cfg(test)]
#[path = "areas_tests.rs"]
mod tests;
