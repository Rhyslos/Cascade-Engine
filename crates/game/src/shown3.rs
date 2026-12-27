//! What the 3D physics is up to, for showing: the lines of everything solid and
//! how it goes, where things touch, and in words why a character does what it
//! does.

use crate::bodies3::Bodies3;
use crate::character3::Character3;
use crate::in3d::{V3, along, dot, length};
use crate::world::{EntityId, World};
use physics3d::asking::{Among, Met};
use physics3d::body::{Key, Kind};
use physics3d::maths::{M3, Place, V3 as Way};
use physics3d::outlines::outline;
use physics3d::shapes::Shape;
use physics3d::walker::upright;

/// How something solid goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    /// It stands still for good.
    Still,
    /// Code moves it.
    Moved,
    /// It falls, and is awake.
    Awake,
    /// It falls, and has come to rest.
    Asleep,
    /// It walks by itself.
    Walks,
}

/// Something solid: whose it is, how it goes, and the lines of its shape in the
/// world.
#[derive(Debug, Clone)]
pub struct Solid3 {
    /// Whose.
    pub id: EntityId,
    /// How it goes.
    pub goes: Goes,
    /// Its lines.
    pub lines: Vec<[V3; 2]>,
}

/// How far ahead and under it a character's looked round for what's in its way.
const AHEAD: f32 = 0.35;

impl World {
    /// The solids no farther than `far` from `eye`, the nearest `most`.
    pub fn solids3(&mut self, eye: V3, far: f32, most: usize) -> Vec<Solid3> {
        self.ask_bodies3(|bodies| {
            let space = bodies.space();
            let mut near: Vec<(f32, Key)> = (space.keys())
                .filter_map(|key| {
                    let bounds = space.bounds(key)?;
                    let eye = Way::of(eye);
                    let off = eye.least(bounds.high).most(bounds.low) - eye;
                    Some((off.length(), key))
                })
                .filter(|(off, _)| *off < far)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            near.truncate(most);
            near.into_iter()
                .filter_map(|(_, key)| solid(bodies, key))
                .collect()
        })
    }

    /// Everywhere things touch no farther than `far` from `eye`: where, and the
    /// way out of what's touched.
    pub fn touches3(&mut self, eye: V3, far: f32) -> Vec<[V3; 2]> {
        self.ask_bodies3(|bodies| {
            let space = bodies.space();
            let mut found = Vec::new();
            for key in space.keys() {
                let is_near = space
                    .state(key)
                    .is_some_and(|s| length(along(s.middle.near().three(), eye, -1.0)) < far);
                if !is_near || space.made(key).is_none_or(|made| made.kind != Kind::Falls) {
                    continue;
                }
                let meets = space.meetings(key).into_iter().filter(|m| m.gap < 0.01);
                found.extend(meets.map(|m| [m.at.near().three(), m.way.three()]));
            }
            found
        })
    }

    /// Why the character `id` does what it does, in a few sentences: what it
    /// stands on, what's in its way, and what holds it.
    pub fn why3(&mut self, id: EntityId) -> Vec<String> {
        let is = self.in3d(id).and_then(|is| is.character.as_deref());
        let Some((c, place)) = is.cloned().zip(self.place3(id)) else {
            return Vec::new();
        };
        if !c.on {
            return vec!["It's off: it stays where it is.".to_string()];
        }
        let load = self.carried_by(id);
        let found = self.ask_bodies3(|bodies| Looks::new(bodies, id, &c, &place).map(|l| l.all()));
        let mut said = Vec::new();
        for (what, tail) in found.unwrap_or_default() {
            let name = what.and_then(|id| self.get(id)).map(|e| e.name.as_str());
            said.push(match name {
                Some(name) => tail.replace("{}", name),
                None => tail,
            });
        }
        if let Some(name) = load.and_then(|id| self.get(id)).map(|e| &e.name) {
            said.push(format!("Carries {name}."));
        }
        said
    }
}

fn solid(bodies: &Bodies3, key: Key) -> Option<Solid3> {
    let space = bodies.space();
    let id = bodies.name_of(key)?;
    let (made, state) = (space.made(key)?, space.state(key)?);
    let goes = match made.kind {
        _ if bodies.walks(id) => Goes::Walks,
        Kind::Still => Goes::Still,
        Kind::Moved => Goes::Moved,
        Kind::Falls if state.awake => Goes::Awake,
        Kind::Falls => Goes::Asleep,
    };
    let lines = space.parts(key).flat_map(|(shape, at, turn)| {
        let world = |p: Way| at.moved(turn.turn(p)).near().three();
        let lines = outline(shape).into_iter();
        lines.map(|ends| ends.map(world)).collect::<Vec<_>>()
    });
    Some(Solid3 {
        id,
        goes,
        lines: lines.collect(),
    })
}

/// A character looking round itself.
struct Looks<'a> {
    bodies: &'a Bodies3,
    c: &'a Character3,
    own: Vec<Key>,
    feet: Place,
    up: Way,
    /// How big everything of it is: its entity's size.
    size: f32,
    /// The way it goes, or faces.
    ahead: Way,
}

/// A sentence, and what's named in it as `{}`.
type Said = (Option<EntityId>, String);

/// `v` metres or tonnes, in as few digits as tell it.
fn short(v: f32) -> String {
    let words = if v >= 10.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    };
    if words.contains('.') {
        words
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        words
    }
}

impl<'a> Looks<'a> {
    fn new(
        bodies: &'a Bodies3,
        id: EntityId,
        c: &'a Character3,
        place: &crate::in3d::Place3,
    ) -> Option<Self> {
        let key = bodies.key_as_owner(id)?;
        let goes = c.going.unwrap_or_default();
        let up = Way::of(goes.up).unit_or(Way::UP);
        let flat = |v: Way| v - up * v.dot(up);
        let moving = flat(Way::of(goes.moving));
        let faces = flat(Way::of(place.turn.0[2])).unit_or(up.beside());
        let mut own = vec![key];
        own.extend(bodies.space().made(key).iter().flat_map(|m| &m.never));
        Some(Self {
            bodies,
            c,
            own,
            feet: Place::at(Way::of(place.at)),
            up,
            size: place.size,
            ahead: if moving.length() > 0.2 {
                moving.unit_or(faces)
            } else {
                faces
            },
        })
    }

    /// What a pill a hair thinner than it meets first from `from` over its feet,
    /// going `by`.
    fn meets(&self, from: f32, by: Way) -> Option<Met> {
        let round = 0.5 * self.c.wide * self.size * 0.96;
        let high = self.c.high * self.size;
        let shape = Shape::Pill {
            half: (0.5 * high - round).max(0.0),
            round,
        };
        let turn: M3 = upright(Way::UP, self.up).table();
        let at = self.feet.moved(self.up * (from + 0.5 * high));
        let among = Among {
            layers: u32::from(self.c.layers),
            but: &self.own,
            ..Among::default()
        };
        self.bodies.space().sweep(&shape, &turn, at, by, &among)
    }

    fn name(&self, met: &Met) -> Option<EntityId> {
        self.bodies.name_of(met.key)
    }

    /// How steep something facing `out` is, in degrees.
    fn steep(&self, out: Way) -> f32 {
        let up = dot(out.three(), self.up.three()).clamp(-1.0, 1.0);
        physics::maths::angle_of((1.0 - up * up).max(0.0).sqrt(), up).to_degrees()
    }

    fn all(&self) -> Vec<Said> {
        let goes = self.c.going.unwrap_or_default();
        let mut said = Vec::new();
        said.extend(self.under(goes.ground, goes.swims || self.c.flies));
        said.extend(self.in_water(goes.swims));
        said.extend(self.in_the_way());
        if goes.low
            && let Some(met) = self.meets(
                0.0,
                self.up * ((self.c.high - self.c.low) * self.size + 0.02),
            )
        {
            said.push((
                self.name(&met),
                "There's no room to stand up under {}.".into(),
            ));
        }
        said
    }

    /// What it stands on, or falls to.
    fn under(&self, stands: bool, floats: bool) -> Option<Said> {
        let steepest = self.c.steepest;
        let far = if stands { 0.3 } else { 100.0 };
        let met = self.meets(0.05, self.up * -(far + 0.05));
        let Some(met) = met else {
            return (!floats).then(|| (None, "There's nothing under it.".into()));
        };
        let steep = self.steep(met.out);
        let words = if !stands {
            if floats {
                return None;
            }
            let over = (met.share * (far + 0.05) - 0.05).max(0.0);
            if over < 0.1 && steep > steepest {
                format!(
                    "Slides down {{}}: it's {steep:.0}° steep there, and it stands on up to {steepest:.0}°."
                )
            } else {
                format!("Is {} m over {{}}.", short(over))
            }
        } else if steep < 1.0 {
            "Stands on {}, which is level there.".to_string()
        } else {
            format!("Stands on {{}}, {steep:.0}° steep there, up to {steepest:.0}° being fine.")
        };
        Some((self.name(&met), words))
    }

    fn in_water(&self, swims: bool) -> Option<Said> {
        let deep = self.bodies.space().deep(self.feet)?;
        let from = crate::character3::swims_from() * self.c.high * self.size;
        let words = if swims {
            format!("Swims: the water's {} m deep over its feet.", short(deep))
        } else {
            format!(
                "Wades: the water's {} m deep, and it swims from {} m.",
                short(deep),
                short(from)
            )
        };
        Some((None, words))
    }

    /// What's right ahead, and why it stops there or doesn't.
    fn in_the_way(&self) -> Option<Said> {
        // Over what it would just walk across.
        let met = self.meets(0.04, self.ahead * AHEAD)?;
        // A round foot meets a step's edge aslant: how steep its side is, a line
        // low down tells.
        let among = Among {
            layers: u32::from(self.c.layers),
            but: &self.own,
            ..Among::default()
        };
        let reach = AHEAD + self.c.wide * self.size;
        let low = self.feet.moved(self.up * 0.06);
        let side = self
            .bodies
            .space()
            .line(low, self.ahead * reach, &among)
            .filter(|side| side.key == met.key);
        let steep = self.steep(side.map_or(met.out, |side| side.out));
        let (steepest, climbs) = (self.c.steepest, self.c.climbs * self.size);
        if steep <= steepest {
            return None;
        }
        let name = self.name(&met);
        // How high it is: what's met coming down just past its face.
        let high = self.c.high * self.size;
        let past = met.at.seen_from(self.feet);
        let past = past - self.up * past.dot(self.up);
        let from = self
            .feet
            .moved(past + self.ahead * 0.05 + self.up * high * 1.5);
        let top = self
            .bodies
            .space()
            .line(from, self.up * (-1.5 * high), &among);
        // From inside something taller, it's the ground that's met.
        let top = top.map(|top| 1.5 * high * (1.0 - top.share));
        let top = top.filter(|top| *top > 0.02);
        let state = self.bodies.space().state(met.key)?;
        let falls = (self.bodies.space().made(met.key)).is_some_and(|m| m.kind == Kind::Falls);
        let words = match top {
            _ if falls => {
                let pushes = self.c.pushes;
                let what = if state.weight > pushes {
                    "too much for it"
                } else {
                    "which it can push"
                };
                format!(
                    "{{}} is in its way: it weighs {} t, {what}: it pushes up to {} t.",
                    short(state.weight),
                    short(pushes)
                )
            }
            _ if steep < 80.0 => format!(
                "{{}} is in its way: it's {steep:.0}° steep, and it walks up {steepest:.0}°."
            ),
            Some(top) if top <= climbs + 0.005 => format!(
                "{{}} is ahead: a step of {} m, which it walks up.",
                short(top)
            ),
            Some(top) if top < 1.4 * high => format!(
                "{{}} is in its way: it's {} m high, and it walks up steps of {} m.",
                short(top),
                short(climbs)
            ),
            _ => "{} is in its way: a wall.".to_string(),
        };
        Some((name, words))
    }
}

#[cfg(test)]
#[path = "shown3_tests.rs"]
mod tests;
