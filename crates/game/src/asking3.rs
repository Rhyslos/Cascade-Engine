//! Asking a 3D level what's where: what a line or something going along meets,
//! what's in a shape, the nearest place, room for something, and a throw's
//! path; and blasts, sheltered by what stands in their way.

use crate::bodies3::{Bodies3, turn_of};
use crate::in3d::{Turn3, V3, along, length};
use crate::world::{EntityId, World};
use physics3d::asking::{Among, Met};
use physics3d::body::{Key, Kind};
use physics3d::maths::{M3, Place, V3 as Way};
use physics3d::shapes::Shape;

/// The most things a line is told to go through.
const MOST_THROUGH: usize = 256;
/// The longest a throw is followed, in seconds.
const LONGEST_THROW: f32 = 60.0;
/// How far from the middle of a blast something at least is pushed straight up
/// rather than away.
const UNDER_IT: f32 = 0.01;

/// Something met in a 3D level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit3 {
    /// Whose it is.
    pub id: EntityId,
    /// Where.
    pub point: V3,
    /// Which way it faces there.
    pub normal: V3,
    /// How far along it's met, in metres.
    pub distance: f32,
}

/// What something asked about is, its middle at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Asked3 {
    /// A line, as thin as can be.
    Point,
    /// A ball this big from its middle.
    Ball(f32),
    /// A box measuring this, turned so.
    Box(V3, Turn3),
}

impl Asked3 {
    fn shape(&self) -> (Shape, M3) {
        let least = |v: f32| v.max(1.0e-4);
        match self {
            Self::Point => (Shape::ball(1.0e-4), M3::NONE),
            Self::Ball(round) => (Shape::ball(least(*round)), M3::NONE),
            Self::Box(size, turn) => {
                let [w, h, d] = size.map(least);
                (Shape::a_box(w, h, d), turn_of(turn).table())
            }
        }
    }
}

/// What's asked about: what's on some layers, but for some.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Of3<'a> {
    /// The layers, one bit each.
    pub layers: u32,
    /// None of these.
    pub but: &'a [EntityId],
}

impl<'a> From<&'a [EntityId]> for Of3<'a> {
    fn from(but: &'a [EntityId]) -> Self {
        Self {
            layers: u32::MAX,
            but,
        }
    }
}

impl<'a, const N: usize> From<&'a [EntityId; N]> for Of3<'a> {
    fn from(but: &'a [EntityId; N]) -> Self {
        Self::from(but.as_slice())
    }
}

fn place(at: V3) -> Place {
    Place::at(Way::of(at))
}

impl Bodies3 {
    /// What `but` and all that's part of them are called in the space.
    fn keys_of(&self, but: &[EntityId]) -> Vec<Key> {
        but.iter().filter_map(|id| self.key_of(*id)).collect()
    }

    fn told(&self, met: &Met, far: f32) -> Option<Hit3> {
        Some(Hit3 {
            id: self.name_of(met.key)?,
            point: met.at.near().three(),
            normal: met.out.three(),
            distance: met.share * far,
        })
    }
}

impl World {
    /// The first thing `asked` meets going from `from` to `to`, none of `but`.
    pub fn sweep3<'a>(
        &mut self,
        asked: &Asked3,
        from: V3,
        to: V3,
        of: impl Into<Of3<'a>>,
    ) -> Option<Hit3> {
        let of = of.into();
        self.ask_bodies3(|bodies| {
            let but = bodies.keys_of(of.but);
            let among = Among {
                layers: of.layers,
                but: &but,
                ..Among::default()
            };
            let (shape, turn) = asked.shape();
            let by = Way::of(along(to, from, -1.0));
            let met = bodies
                .space()
                .sweep(&shape, &turn, place(from), by, &among)?;
            bodies.told(&met, by.length())
        })
    }

    /// Everything on the line from `from` to `to`, the nearest first.
    pub fn line_all3<'a>(&mut self, from: V3, to: V3, of: impl Into<Of3<'a>>) -> Vec<Hit3> {
        let of = of.into();
        self.ask_bodies3(|bodies| {
            let mut but = bodies.keys_of(of.but);
            let by = Way::of(along(to, from, -1.0));
            let mut found = Vec::new();
            while found.len() < MOST_THROUGH {
                let among = Among {
                    layers: of.layers,
                    but: &but,
                    ..Among::default()
                };
                let Some(met) = bodies.space().line(place(from), by, &among) else {
                    break;
                };
                found.extend(bodies.told(&met, by.length()));
                but.push(met.key);
            }
            found
        })
    }

    /// Everything that overlaps `asked`, its middle at `at`, in the order of the
    /// level.
    pub fn within_shape3<'a>(
        &mut self,
        asked: &Asked3,
        at: V3,
        of: impl Into<Of3<'a>>,
    ) -> Vec<EntityId> {
        let of = of.into();
        self.ask_bodies3(|bodies| {
            let mut found =
                bodies.overlapping(asked, at, of.layers, &bodies.keys_of(of.but), false);
            found.sort_unstable();
            found.dedup();
            let mut found: Vec<EntityId> = found
                .into_iter()
                .filter_map(|key| bodies.name_of(key))
                .collect();
            found.sort_unstable();
            found
        })
    }

    /// The nearest place to `at` on anything within `far` of it.
    pub fn nearest3<'a>(&mut self, at: V3, far: f32, of: impl Into<Of3<'a>>) -> Option<Hit3> {
        let of = of.into();
        self.ask_bodies3(|bodies| {
            let but = bodies.keys_of(of.but);
            let among = Among {
                layers: of.layers,
                but: &but,
                ..Among::default()
            };
            let found = bodies.space().nearest(place(at), far, &among)?;
            let point = found.at.near().three();
            let back = along(at, point, -1.0);
            let long = length(back);
            Some(Hit3 {
                id: bodies.name_of(found.key)?,
                point,
                normal: if long > 0.0 {
                    back.map(|v| v / long)
                } else {
                    [0.0, 1.0, 0.0]
                },
                distance: found.far,
            })
        })
    }

    /// How far what's solid of `one` is from that of `other`, in metres: 0 when
    /// they touch, none when one isn't solid.
    pub fn apart3(&mut self, one: EntityId, other: EntityId) -> Option<f32> {
        self.ask_bodies3(|bodies| {
            let (a, b) = (bodies.key_of(one)?, bodies.key_of(other)?);
            bodies.space().far_apart(a, b)
        })
    }

    /// The nearest place to `near`, within `far`, where a box measuring `size`
    /// standing on it overlaps nothing.
    pub fn free_place3<'a>(
        &mut self,
        near: V3,
        size: V3,
        far: f32,
        of: impl Into<Of3<'a>>,
    ) -> Option<V3> {
        let of = of.into();
        self.ask_bodies3(|bodies| {
            let but = bodies.keys_of(of.but);
            // A hair smaller, so it stands on a floor without being in it.
            let asked = Asked3::Box(size.map(|v| (v - 0.02).max(0.01)), Turn3::NONE);
            let is_free = |feet: V3| {
                let middle = along(feet, [0.0, 1.0, 0.0], 0.5 * size[1]);
                bodies
                    .overlapping(&asked, middle, of.layers, &but, false)
                    .is_empty()
            };
            let mut places = around(size, far);
            places.sort_by(|a, b| length(*a).total_cmp(&length(*b)));
            let mut all = places.into_iter().map(|by| along(near, by, 1.0));
            all.find(|at| is_free(*at))
        })
    }

    /// The way something thrown from `from` at `speed` goes, a place a tick
    /// `seconds` long for `lasts`, `round` being how big it is: up to what it
    /// meets.
    pub fn throw_path3(&mut self, from: V3, speed: V3, thrown: &Thrown3<'_>) -> Vec<V3> {
        let pull = Way::of(self.gravity3()) * thrown.gravity;
        let shape = Shape::ball(thrown.round.max(1.0e-4));
        let ticks = (thrown.lasts.clamp(0.0, LONGEST_THROW) / thrown.seconds).ceil() as usize;
        self.ask_bodies3(|bodies| {
            let but = bodies.keys_of(thrown.of.but);
            let among = Among {
                layers: thrown.of.layers,
                but: &but,
                ..Among::default()
            };
            let (mut at, mut going) = (place(from), Way::of(speed));
            let mut found = vec![from];
            for _ in 0..ticks {
                going += pull * thrown.seconds;
                let by = going * thrown.seconds;
                let met = bodies.space().sweep(&shape, &M3::NONE, at, by, &among);
                at = at.moved(by * met.map_or(1.0, |m| m.share));
                found.push(at.near().three());
                if met.is_some() {
                    break;
                }
            }
            found
        })
    }

    /// Pushes out from `at` everything loose no farther than `radius`,
    /// `strength` at the middle and fading to nothing at the edge; what never
    /// moves shelters what's behind it, if `sheltered`. What it pushed.
    pub fn blast3(&mut self, at: V3, radius: f32, strength: f32, sheltered: bool) -> Vec<EntityId> {
        let pushed = self.ask_bodies3(|bodies| {
            let mut found = Vec::new();
            for key in bodies.overlapping(&Asked3::Ball(radius), at, u32::MAX, &[], true) {
                let told = bodies
                    .name_of(key)
                    .zip(bodies.pushed_by(key, at, radius, sheltered));
                let Some((id, (share, hit))) = told else {
                    continue;
                };
                let Some(middle) = bodies.space().state(key).map(|s| s.middle.near().three())
                else {
                    continue;
                };
                let by = along(middle, at, -1.0);
                let far = length(by);
                let way = if far > UNDER_IT {
                    by.map(|v| v / far)
                } else {
                    [0.0, 1.0, 0.0]
                };
                let knock = way.map(|v| v * strength * share);
                if knock.iter().all(|v| v.is_finite()) && share > 0.0 {
                    found.push((id, knock, hit));
                }
            }
            found
        });
        self.blast_breaks3(at, radius, strength, sheltered);
        for (id, knock, hit) in &pushed {
            self.knock3(*id, *knock, Some(*hit), crate::body_calls3::Hits::Once);
        }
        let mut pushed: Vec<EntityId> = pushed.into_iter().map(|(id, ..)| id).collect();
        pushed.sort_unstable();
        pushed
    }
}

impl World {
    /// Has a blast at `at` break what breaks that easily, if it reaches it.
    fn blast_breaks3(&mut self, at: V3, radius: f32, strength: f32, sheltered: bool) {
        let all = self.having(crate::kinds::Kind::Breaks);
        if all.is_empty() {
            return;
        }
        let felt = self.ask_bodies3(|bodies| {
            let felt = |id: EntityId| {
                let key = bodies.key_of(id)?;
                let on = bodies.space().nearest_on(key, place(at))?;
                let to = on.at.near().three();
                let far = length(along(to, at, -1.0));
                let but = [key];
                let among = Among {
                    but: &but,
                    only_firm: true,
                    ..Among::default()
                };
                let by = Way::of(along(to, at, -1.0));
                let is_sheltered =
                    || sheltered && bodies.space().line(place(at), by, &among).is_some();
                (far < radius && !is_sheltered()).then(|| {
                    let way = by.unit_or(Way::UP).three();
                    (id, [to, way], strength * (1.0 - far / radius.max(1.0e-3)))
                })
            };
            all.into_iter().filter_map(felt).collect::<Vec<_>>()
        });
        for (id, to, knock) in felt {
            self.note_break3(id, to, knock);
        }
    }
}

/// How something thrown goes, but for where from and how fast.
#[derive(Debug, Clone, Copy)]
pub struct Thrown3<'a> {
    /// How long it's followed, in seconds.
    pub lasts: f32,
    /// How long a tick is.
    pub seconds: f32,
    /// Its share of gravity.
    pub gravity: f32,
    /// How big it is from its middle.
    pub round: f32,
    /// What it can meet.
    pub of: Of3<'a>,
}

/// Places round one, up to `far` off, as close as something measuring `size`
/// has to be moved.
fn around(size: V3, far: f32) -> Vec<V3> {
    const MOST: i32 = 12;
    let step = (0.5 * size[0].min(size[2]))
        .max(far / MOST as f32)
        .max(0.05);
    let high = (0.5 * size[1]).max(far / MOST as f32).max(0.05);
    let count = |step: f32| ((far / step) as i32).clamp(0, MOST);
    let (across, up) = (count(step), count(high));
    let mut found = Vec::new();
    for y in -up..=up {
        for x in -across..=across {
            for z in -across..=across {
                let by = [x as f32 * step, y as f32 * high, z as f32 * step];
                if length(by) <= far {
                    found.push(by);
                }
            }
        }
    }
    found
}

impl Bodies3 {
    /// What `asked`, its middle at `at`, overlaps: only what's loose, if so.
    fn overlapping(
        &self,
        asked: &Asked3,
        at: V3,
        layers: u32,
        but: &[Key],
        loose: bool,
    ) -> Vec<Key> {
        let (shape, turn) = asked.shape();
        let among = Among {
            layers,
            but,
            ..Among::default()
        };
        let mut found = Vec::new();
        self.space()
            .beside(&shape, &turn, place(at), &among, &mut |beside| {
                if beside.nearest() <= 0.0 && found.last() != Some(&beside.key) {
                    found.push(beside.key);
                }
            });
        if loose {
            let made = |key: &Key| self.space().made(*key).map(|b| b.kind);
            found.retain(|key| made(key) == Some(Kind::Falls));
        }
        found
    }

    /// How much of a blast at `at` reaching `radius` far the body `key` feels,
    /// 0 to 1, and where: none if it's sheltered.
    fn pushed_by(&self, key: Key, at: V3, radius: f32, sheltered: bool) -> Option<(f32, V3)> {
        let space = self.space();
        let area = space.bounds(key)?;
        let middle = space.state(key)?.middle.near();
        // Its corners, drawn in a little, and its middle.
        let corners = (0..8).map(|n| {
            let one = |bit: usize, low: f32, high: f32| if n >> bit & 1 == 0 { low } else { high };
            let corner = Way::of([
                one(0, area.low.x, area.high.x),
                one(1, area.low.y, area.high.y),
                one(2, area.low.z, area.high.z),
            ]);
            corner + (middle - corner) * 0.2
        });
        let places: Vec<Way> = corners.chain([middle]).collect();
        let but = [key];
        let among = Among {
            but: &but,
            only_firm: true,
            ..Among::default()
        };
        let from = place(at);
        let sees = |to: &&Way| {
            let by = **to - from.near();
            !sheltered || space.line(from, by, &among).is_none()
        };
        let seen: Vec<Way> = places.iter().filter(sees).copied().collect();
        if seen.is_empty() {
            return None;
        }
        let count = seen.len() as f32;
        let hit = seen
            .iter()
            .fold(Way::ZERO, |sum, p| sum + *p * (1.0 / count));
        let own = space.nearest_on(key, from).map_or(0.0, |n| n.far);
        let fades = (1.0 - own / radius).clamp(0.0, 1.0);
        Some((fades * count / places.len() as f32, hit.three()))
    }
}

#[cfg(test)]
#[path = "asking3_tests.rs"]
mod tests;
