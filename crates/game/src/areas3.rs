//! Areas in a 3D level: rooms that do something to the bodies in them. Water,
//! wind, a gravity of their own, a pull to their middle, and thick air.
//! Cascade's own 3D physics does it (`bodies3.rs`).

use crate::areas::{HARDEST, MOST, What};
use crate::in3d::{Place3, SIZES, V3, along};
use crate::kinds::Kind;
use crate::world::{EntityId, World};
use physics3d::areas::{Gravity, Pull, Room, Surface, Thick, Water, Wind};
use physics3d::asking::Among;
use physics3d::body::Key;
use physics3d::forces::{Felt, Force, Sees, Who};
use physics3d::maths::{Bounds, Place, V3 as Way};
use physics3d::ripples::Ripples;
use physics3d::shapes::Shape;
use physics3d::waves::Waves;
use serde::{Deserialize, Serialize};

/// An area: a room standing on its entity's place, and what it does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Area3 {
    /// What it does.
    pub does: What,
    /// How wide, high and deep it is, at the entity's size 1.
    #[serde(with = "crate::short")]
    pub size: V3,
    /// How fast the wind or the water goes, or how gravity pulls: turning with
    /// its entity.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub way: V3,
    /// How strong the wind is, how hard it pulls (under 0, pushes), how quickly
    /// things slow down, or how thick the water is.
    #[serde(with = "crate::short")]
    pub strength: f32,
    /// How hard a pull takes things round its middle, to the right seen from
    /// above.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub round: f32,
    /// How far from its middle a pull has faded to nothing: 0 never fades.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub reach: f32,
    /// Its gravity is on top of the world's, not in place of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adds: bool,
    /// What a cubic metre of the water weighs, in tonnes: what weighs less
    /// floats.
    #[serde(with = "crate::short")]
    pub heavy: f32,
    /// How high its waves get over how high it is, in metres: no higher than
    /// they can be for how long they are.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub waves: f32,
    /// How long the main ones are, from top to top, in metres.
    #[serde(with = "crate::short", skip_serializing_if = "is_as_long")]
    pub long: f32,
    /// Which way they go, in degrees to the right of ahead, turning with its
    /// entity.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub heading: f32,
    /// It holds only so much water, and is this full of it, 0 to 1: none never
    /// runs out or over, as a sea.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full: Option<f32>,
    /// What holds only so much has a lid: nothing runs out or in over its rim.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lid: bool,
    /// The water's colour.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// How far is seen into the water, in metres.
    #[serde(with = "crate::short", skip_serializing_if = "is_as_clear")]
    pub clear: f32,
    /// How much of it foams, where it meets things and on steep waves, from 0 to 1.
    #[serde(with = "crate::short", skip_serializing_if = "is_as_foamy")]
    pub foam: f32,
    /// How much its surface ripples, from 0 a mirror to 1: only to look at.
    #[serde(with = "crate::short", skip_serializing_if = "is_as_rippled")]
    pub ripples: f32,
    /// The moment played where something splashes into its water: empty for
    /// none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub splash: String,
    /// The layers it's felt on and notices, one bit each: what shares one.
    #[serde(skip_serializing_if = "crate::solid3::is_first")]
    pub layers: u16,
    /// Its room is a ball as wide as it is, not a box. Water never is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ball: bool,
    /// Switched off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

fn is_none(v: &V3) -> bool {
    *v == [0.0; 3]
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

/// The slowest that something splashes into water, in metres a second.
const SPLASHES: f32 = 1.5;
/// How long waves are as made.
const LONG: f32 = 8.0;
/// The least and the most they are, in metres.
pub const LONGS: [f32; 2] = [0.5, 500.0];
/// The highest they get, in metres.
pub const HIGHEST_WAVES: f32 = 20.0;

fn is_as_long(v: &f32) -> bool {
    *v == LONG
}

/// The least and the most water's seen into, in metres.
pub const CLEARS: [f32; 2] = [0.05, 200.0];
/// How far into water is seen, and how much foams and ripples, as made.
const USUAL: [f32; 3] = [5.0, 0.4, 0.4];

fn is_as_clear(v: &f32) -> bool {
    *v == USUAL[0]
}

fn is_as_foamy(v: &f32) -> bool {
    *v == USUAL[1]
}

fn is_as_rippled(v: &f32) -> bool {
    *v == USUAL[2]
}

impl Default for Area3 {
    fn default() -> Self {
        Self::new(What::Water)
    }
}

impl Area3 {
    /// One that does `does`, set as it's usually wanted.
    pub fn new(does: What) -> Self {
        Self {
            does,
            size: match does {
                What::Water => [10.0, 3.0, 10.0],
                What::Notices => [2.0; 3],
                What::Opening => [0.5, 0.5, 0.5],
                _ => [6.0, 6.0, 6.0],
            },
            way: match does {
                What::Wind => [0.0, 0.0, 10.0],
                What::Gravity => [0.0, 5.0, 0.0],
                _ => [0.0; 3],
            },
            strength: match does {
                What::Wind | What::Water => 1.0,
                What::Pull => 30.0,
                What::Slow => 3.0,
                What::Gravity | What::Notices | What::Opening => 0.0,
            },
            round: 0.0,
            reach: 0.0,
            adds: false,
            heavy: 1.0,
            waves: 0.0,
            long: LONG,
            heading: 0.0,
            full: None,
            lid: false,
            colour: [0.16, 0.42, 0.55],
            clear: USUAL[0],
            foam: USUAL[1],
            ripples: USUAL[2],
            splash: String::new(),
            layers: 1,
            ball: false,
            off: false,
        }
    }

    /// What it does to bodies, standing at `place` on a body that goes so fast
    /// there, if it's on one: nothing when it's off.
    pub(crate) fn force(&self, place: &Place3, on: Option<(Key, Way)>) -> Option<Box<dyn Force>> {
        if self.off {
            return None;
        }
        let (middle, half) = self.room(place);
        let high = 2.0 * half.y;
        let turn = crate::bodies3::turn_of(&place.turn);
        let room = if self.is_ball() {
            Room::Ball {
                at: middle,
                round: half.x,
            }
        } else {
            Room::Box {
                at: middle,
                turn,
                half,
            }
        };
        let way = Way::of(place.turn.turn(self.way));
        let does: Box<dyn Force> = match self.does {
            What::Notices | What::Opening => return None,
            What::Wind => Box::new(Wind {
                room,
                goes: way,
                strength: self.strength,
            }),
            What::Gravity => Box::new(Gravity {
                room,
                pull: way,
                instead: !self.adds,
            }),
            What::Pull => Box::new(Pull {
                room,
                to: middle,
                strength: self.strength,
                round: Way::of(place.turn.turn([0.0, -self.round, 0.0])),
                fades: self.reach * place.size,
            }),
            What::Slow => Box::new(Thick {
                room,
                slows: self.strength,
                spin_slows: self.strength,
            }),
            What::Water => {
                if let Some(tank) = self.tank(place) {
                    // It goes along with what it's in.
                    let along = on.map_or(Way::ZERO, |(_, goes)| goes);
                    let water = Water {
                        heavy: self.heavy,
                        current: way + along,
                        thick: self.strength,
                        ..Water::in_tank(tank, on.map(|(key, _)| key))
                    };
                    return Some(self.on_layers(Box::new(water)));
                }
                let water = Water {
                    heavy: self.heavy,
                    current: way,
                    thick: self.strength,
                    ..Water::new(room, f64::from(place.at[1] + high))
                };
                Box::new(match self.waves_at(place) {
                    Some(waves) => Water {
                        surface: std::sync::Arc::new(waves),
                        ..water
                    },
                    None => water,
                })
            }
        };
        Some(self.on_layers(does))
    }

    /// `does`, felt only by what's on its layers.
    fn on_layers(&self, does: Box<dyn Force>) -> Box<dyn Force> {
        if self.layers == 1 {
            return does;
        }
        Box::new(OnLayers {
            layers: u32::from(self.layers),
            does,
        })
    }

    /// Its waves, standing at `place`: none for calm water.
    fn waves_at(&self, place: &Place3) -> Option<Waves> {
        let turned = crate::in3d::Turn3::from_degrees([0.0, self.heading, 0.0]);
        let way = place.turn.turn(turned.0[2]);
        let size = place.size;
        let level = f64::from(place.at[1] + self.size[1] * size);
        (self.does == What::Water && self.waves > 0.0 && self.full.is_none())
            .then(|| Waves::new(level, self.waves * size, self.long * size, Way::of(way)))
    }

    /// How high waves as long as its may get, in metres.
    pub fn highest_waves(&self) -> f32 {
        physics3d::waves::highest_for(self.long)
    }

    /// Whether its room is a ball.
    pub fn is_ball(&self) -> bool {
        self.ball && !matches!(self.does, What::Water | What::Opening)
    }

    /// The middle of its room, standing at `place`, and how far its sides are
    /// from there.
    pub(crate) fn room(&self, place: &Place3) -> (Place, Way) {
        let [w, h, d] = self.size;
        let size = if self.is_ball() { [w; 3] } else { [w, h, d] };
        let middle = place.point([0.0, 0.5 * size[1], 0.0]);
        (
            Place::at(Way::of(middle)),
            Way::of(size) * (0.5 * place.size),
        )
    }
}

/// The surface of an area of water, as it is now.
#[derive(Debug, Clone)]
pub struct Sea3<'a> {
    level: f32,
    waves: Option<Waves>,
    ripples: Option<&'a Ripples>,
    now: f64,
}

impl Sea3<'_> {
    /// How high it is in the world over the place `x` across and `z` forward,
    /// and the way out of it there.
    pub fn high(&self, x: f32, z: f32) -> (f32, V3) {
        let at = Place::new(f64::from(x), 0.0, f64::from(z));
        let (mut high, mut up) = match &self.waves {
            Some(waves) => {
                let (high, up) = waves.high(at, self.now, 0.0);
                (high as f32, up)
            }
            None => (self.level, Way::UP),
        };
        self.ripple(at, &mut high, &mut up);
        (high, up.three())
    }

    /// The same wherever a line `across` meets one `ahead`, so far along each of the
    /// two `ways` from the place `from`: every one across for the first ahead, then
    /// for the next.
    pub fn laid(&self, from: V3, ways: [V3; 2], [across, ahead]: [&[f32]; 2]) -> Vec<(f32, V3)> {
        let start = Place::at(Way::of(from));
        let calm = |waves: &Waves| {
            let all = waves.laid(self.now, (start, ways.map(Way::of)), [across, ahead]);
            all.into_iter().map(|(high, up)| (high as f32, up))
        };
        let mut all: Vec<(f32, Way)> = match &self.waves {
            Some(waves) => calm(waves).collect(),
            None => vec![(self.level, Way::UP); across.len() * ahead.len()],
        };
        if self.ripples.is_some() {
            let places = ahead
                .iter()
                .flat_map(|z| across.iter().map(move |x| (*x, *z)));
            for ((x, z), (high, up)) in places.zip(&mut all) {
                let at = along(along(from, ways[0], x), ways[1], z);
                self.ripple(Place::at(Way::of(at)), high, up);
            }
        }
        all.into_iter()
            .map(|(high, up)| (high, up.three()))
            .collect()
    }

    /// Adds the ripples at the place `at` to how `high` it is there and the way
    /// `up` out of it.
    fn ripple(&self, at: Place, high: &mut f32, up: &mut Way) {
        if let Some(ripples) = self.ripples {
            let (more, slope, _) = ripples.at(at, 0.0);
            *high += more;
            *up = (*up * (1.0 / up.y.max(0.1)) - slope).unit_or(Way::UP);
        }
    }

    /// How far over where it's calm it gets at most, as made.
    pub fn highest(&self) -> f32 {
        let waves = self.waves.as_ref().map_or(0.0, Waves::highest);
        waves + self.ripples.map_or(0.0, |_| physics3d::ripples::HIGHEST)
    }

    /// When this is of, in seconds since the level began.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// Whether it's anything but flat: it has waves, or something stirred it.
    pub fn is_stirred(&self) -> bool {
        self.waves.is_some() || self.ripples.is_some()
    }
}

impl World {
    /// The surface of the water `id` is, `late` seconds ago: none for what
    /// isn't water, or is off.
    pub fn sea3(&self, id: EntityId, late: f32) -> Option<Sea3<'_>> {
        let area = self.in3d(id)?.area.as_deref()?;
        if area.does != What::Water || area.off || self.hidden(id) {
            return None;
        }
        let place = self.place3(id)?;
        let tank = area.tank(&place);
        if tank.is_some_and(|tank| tank.full <= 0.0) {
            return None;
        }
        let bodies = self.bodies3.get();
        let ripples = bodies.and_then(|b| b.space().ripples(id.slot() as u64));
        Some(Sea3 {
            ripples: ripples.filter(|ripples| !ripples.is_calm()),
            level: match tank {
                Some(tank) => tank.level() as f32,
                None => place.at[1] + area.size[1] * place.size,
            },
            waves: area.waves_at(&place),
            now: self.area_time - f64::from(late),
        })
    }

    /// Lifts the water at the place `at`, so far `round` it, by so much, or
    /// presses it down under 0: ripples go out from there. Whether there's any
    /// there.
    pub fn stir_water3(&mut self, at: V3, round: f32, by: f32) -> bool {
        let mut bodies = self.lend_bodies3();
        let at = Place::at(Way::of(at));
        let stirred = bodies
            .space_mut()
            .stir(at, round.clamp(0.0, 20.0), by.clamp(-1.5, 1.5));
        self.take_bodies3(bodies);
        stirred
    }

    /// Plays the splash of the water `on` for `who`, that came into it at the
    /// place `at` going so fast.
    pub(crate) fn splash3(&mut self, on: EntityId, who: EntityId, at: V3, speed: f32) {
        let area = self.in3d(on).and_then(|is| is.area.as_deref());
        let splash = area.map(|a| a.splash.clone()).filter(|s| !s.is_empty());
        if let Some(splash) = splash.filter(|_| speed > SPLASHES) {
            let at = self.heard_at3(at);
            self.play_felt(&splash, who, at, speed);
        }
    }

    /// How high the water is over or under the place `at`: the highest there,
    /// and none where there isn't any. In a tank or a ship's hold, only what's
    /// in there counts.
    pub fn water3(&self, at: V3) -> Option<f32> {
        let middle = Place::at(Way::of(at));
        for id in self.having(Kind::Area3) {
            if self.tank3(id).is_some_and(|tank| tank.has(middle, 0.05)) {
                return Some(self.sea3(id, 0.0)?.high(at[0], at[2]).0);
            }
        }
        let mut highest: Option<f32> = None;
        for id in self.having(Kind::Area3) {
            let Some((sea, place)) = self.sea3(id, 0.0).zip(self.place3(id)) else {
                continue;
            };
            let [x, _, z] = place.into_own(at);
            let [w, _, d] = self.in3d(id).and_then(|is| Some(is.area.as_ref()?.size))?;
            if x.abs() <= 0.5 * w && z.abs() <= 0.5 * d {
                let (high, _) = sea.high(at[0], at[2]);
                highest = Some(highest.map_or(high, |was| was.max(high)));
            }
        }
        highest
    }

    /// The water the place `at` is under, if it is.
    pub fn under_water3(&self, at: V3) -> Option<&Area3> {
        let high = self.water3(at)?;
        let is_in = |id: &EntityId| {
            let is = self.in3d(*id).and_then(|is| is.area.as_deref());
            is.zip(self.place3(*id)).is_some_and(|(area, place)| {
                let [x, y, z] = place.into_own(at);
                let [w, _, d] = area.size.map(|v| 0.5 * v);
                area.does == What::Water && !area.off && x.abs() <= w && y >= 0.0 && z.abs() <= d
            })
        };
        let id = self.having(Kind::Area3).into_iter().find(is_in);
        let id = id.filter(|_| at[1] < high)?;
        self.in3d(id)?.area.as_deref()
    }

    /// How long wind and waves have gone on, in seconds.
    pub fn waved_for(&self) -> f64 {
        self.area_time
    }

    /// What's in each area of a 3D level, as (area, what's inside) pairs: what
    /// falls, is moved by hand or walks, never the area's own family.
    pub(crate) fn inside3(&mut self) -> Vec<(EntityId, EntityId)> {
        let moves = [Kind::Body3, Kind::Character3];
        if !self.has_any(Kind::Area3) || !moves.iter().any(|kind| self.has_any(*kind)) {
            return Vec::new();
        }
        let mut found = Vec::new();
        let all = self.having(Kind::Area3);
        let bodies = self.lend_bodies3();
        {
            let world = &*self;
            for id in all {
                let area = world.in3d(id).and_then(|is| is.area.as_deref());
                let area = area.filter(|area| !area.off && !world.hidden(id));
                let Some((area, place)) = area.zip(world.place3(id)) else {
                    continue;
                };
                let (middle, half) = area.room(&place);
                let shape = if area.is_ball() {
                    Shape::ball(half.x)
                } else {
                    Shape::a_box(2.0 * half.x, 2.0 * half.y, 2.0 * half.z)
                };
                let turn = crate::bodies3::turn_of(&place.turn).table();
                let among = Among {
                    layers: u32::from(area.layers),
                    ..Among::default()
                };
                let keys = bodies.space().moving_in(&shape, &turn, middle, &among);
                let names = keys.into_iter().filter_map(|key| bodies.name_of(key));
                let others = names.filter(|who| !world.is_family(id, *who));
                found.extend(others.map(|who| (id, who)));
            }
        }
        self.take_bodies3(bodies);
        found
    }
}

/// A force felt only by what's on some layers.
#[derive(Debug, Clone)]
struct OnLayers {
    layers: u32,
    does: Box<dyn Force>,
}

impl Force for OnLayers {
    fn reaches(&self) -> Option<Bounds> {
        self.does.reaches()
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        if who.parts().any(|(part, ..)| part.layers & self.layers != 0) {
            self.does.felt(who)
        } else {
            Felt::default()
        }
    }

    fn deep(&self, at: Place, now: f64) -> Option<f32> {
        self.does.deep(at, now)
    }

    fn pulls(&self, at: Place, pull: Way) -> Way {
        self.does.pulls(at, pull)
    }

    fn surface(&self, at: Place, now: f64, sees: Sees) -> Option<(f64, Way)> {
        self.does.surface(at, now, sees)
    }

    fn ripples(&self) -> Option<&Ripples> {
        self.does.ripples()
    }

    fn ripples_mut(&mut self) -> Option<&mut Ripples> {
        self.does.ripples_mut()
    }

    fn current(&self) -> Way {
        self.does.current()
    }

    fn is_kept_out(&self) -> bool {
        self.does.is_kept_out()
    }

    fn keeps_out(&self, who: &Who<'_>) -> f32 {
        self.does.keeps_out(who)
    }

    fn is_dry_from(&self, at: Place) -> bool {
        self.does.is_dry_from(at)
    }

    fn stands_on(&self) -> Option<Key> {
        self.does.stands_on()
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

/// Why `area` can't be used as it is, if it can't.
pub fn area3_problem(area: &Area3) -> Option<String> {
    let within = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    if !area.size.iter().all(|s| (SIZES[0]..=SIZES[1]).contains(s)) {
        return Some(format!(
            "it measures from {} to {} metres each way",
            SIZES[0], SIZES[1]
        ));
    }
    let hard = area.way.iter().chain([&area.strength, &area.round]);
    if !hard.into_iter().all(|v| within(*v, HARDEST)) {
        return Some(format!("its strength can be {HARDEST} at most"));
    }
    if !(within(area.heavy, MOST) && area.heavy >= 0.0) {
        return Some(format!("its water weighs from 0 to {MOST}"));
    }
    if !(within(area.reach, SIZES[1]) && area.reach >= 0.0) {
        return Some("it fades too far off".to_string());
    }
    if !(0.0..=HIGHEST_WAVES).contains(&area.waves) {
        return Some(format!(
            "its waves are from 0 to {HIGHEST_WAVES} metres high"
        ));
    }
    if !(LONGS[0]..=LONGS[1]).contains(&area.long) || !within(area.heading, 1.0e4) {
        return Some(format!(
            "its waves are from {} to {} metres long, and go some way in degrees",
            LONGS[0], LONGS[1]
        ));
    }
    if !area.full.is_none_or(|full| (0.0..=1.0).contains(&full)) {
        return Some("it's from 0, empty, to 1, full".to_string());
    }
    if area.splash.chars().count() > 200 {
        return Some("its splash's name is too long".to_string());
    }
    let looks = (CLEARS[0]..=CLEARS[1]).contains(&area.clear)
        && [area.foam, area.ripples]
            .iter()
            .all(|v| (0.0..=1.0).contains(v));
    if !looks {
        return Some("its water can't look like that".into());
    }
    let colours = area.colour.iter().all(|c| (0.0..=1.0).contains(c));
    (!colours).then(|| "its colour is three shares from 0 to 1".to_string())
}

#[cfg(test)]
#[path = "areas3_tests.rs"]
mod tests;
