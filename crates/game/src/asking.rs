//! Asking what's where, whatever its shape: everything along a line, what a
//! shape meets as it's moved, what's inside one, the nearest place on a
//! collider, somewhere with room to stand, and the way a throw will go.
//!
//! Answers come from the colliders as they stand, with or without the
//! physics: tiles by their own outlines, turned boxes turned.

use crate::grid::Area;
use crate::mover::{Form, Near, Thing};
use crate::rays::{Hit, OneWay};
use crate::world::{EntityId, Transform, World, length};
use crate::zones::Placed;
use physics::maths::{Turn, V2, v2};
use physics::reaching::{apart, cast};
use physics::shapes::Bit;

/// What to look for.
#[derive(Debug, Clone, PartialEq)]
pub struct Looking {
    /// Only what's on one of these layers, one bit each.
    pub layers: u16,
    /// None of these entities, nor what's in them.
    pub but: Vec<EntityId>,
    /// None of this entity's family: who asks.
    pub caster: Option<EntityId>,
    /// How one-way things are met.
    pub one_way: OneWay,
    /// What it starts inside of counts, met at once.
    pub inside: bool,
    /// Zones count too.
    pub zones: bool,
}

impl Default for Looking {
    fn default() -> Self {
        Self {
            layers: u16::MAX,
            but: Vec::new(),
            caster: None,
            one_way: OneWay::FromAbove,
            inside: false,
            zones: false,
        }
    }
}

/// A shape to ask with, standing where it's asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Asked {
    /// A point.
    Point([f32; 2]),
    /// A circle: its middle, and how far it reaches.
    Circle([f32; 2], f32),
    /// A box: its middle, its size, and how it's turned, in radians.
    Box([f32; 2], [f32; 2], f32),
}

impl Asked {
    fn bit(&self) -> Bit {
        match *self {
            Asked::Point(at) => Bit::round(at.into(), 0.0),
            Asked::Circle(at, radius) => Bit::round(at.into(), radius.max(0.0)),
            Asked::Box(at, size, turned) => {
                let turn = Turn::by(turned);
                let [x, y] = size.map(|v| v.max(0.0) / 2.0);
                let corners = [v2(-x, -y), v2(x, -y), v2(x, y), v2(-x, y)];
                Bit::plain(&corners.map(|c| V2::from(at) + turn.turn(c)))
            }
        }
    }
}

/// The most steps a throw's way is worked out in.
pub const MOST_STEPS: usize = 600;

fn bounds(bit: &Bit, by: V2) -> Area {
    let bounds = physics::reaching::swept_bounds(bit, by);
    [bounds.low.into(), bounds.high.into()]
}

/// The way a shape goes: the box round it where it starts, and how far.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Along {
    from: Area,
    by: [f32; 2],
    /// The room left round it for rounding.
    room: f32,
}

impl Along {
    fn new(from: Area, by: [f32; 2]) -> Self {
        let far = from.iter().flatten().chain(&by).map(|v| v.abs());
        Self {
            from,
            by,
            room: 0.02 + far.fold(0.0, f32::max) * 4.0e-6,
        }
    }

    /// Whether the shape may come near `area` on its way.
    pub(crate) fn meets(&self, area: &Area) -> bool {
        let [low, high] = self.from;
        let apart = [0, 1].map(|n| (area[0][n] + area[1][n] - low[n] - high[n]) * 0.5);
        let half = [0, 1].map(|n| (area[1][n] - area[0][n] + high[n] - low[n]) * 0.5 + self.room);
        // Seen from the side of its way.
        let [x, y] = self.by;
        (apart[1] * x - apart[0] * y).abs() <= half[0] * y.abs() + half[1] * x.abs()
    }

    /// How far across it goes while it's between `low` and `high` up:
    /// nothing if it never is.
    pub(crate) fn across(&self, low: f32, high: f32) -> Option<[f32; 2]> {
        let [least, most] = self.from;
        let (low, high) = (low - self.room - most[1], high + self.room - least[1]);
        let (start, end) = match self.by[1] {
            0.0 if low <= 0.0 && high >= 0.0 => (0.0, 1.0),
            0.0 => return None,
            up => {
                let (a, b) = (low / up, high / up);
                (a.min(b).max(0.0), a.max(b).min(1.0))
            }
        };
        if start > end {
            return None;
        }
        let (a, b) = (self.by[0] * start, self.by[0] * end);
        Some([
            least[0] + a.min(b) - self.room,
            most[0] + a.max(b) + self.room,
        ])
    }
}

fn form_bit(form: &Form) -> Bit {
    match form {
        Form::Area([low, high]) => Bit::plain(&[
            v2(low[0], low[1]),
            v2(high[0], low[1]),
            v2(high[0], high[1]),
            v2(low[0], high[1]),
        ]),
        Form::Bit(bit) => *bit,
        Form::Line(_, [a, b]) => Bit::plain(&[V2::from(*a), V2::from(*b)]),
    }
}

impl World {
    /// Everything `looking` looks for near `bit` as it goes by `by`.
    fn asked_near(&mut self, bit: &Bit, by: V2, looking: &Looking, per_unit: f32) -> Vec<Thing> {
        let area = bounds(bit, by);
        // Straight across or up, the box round it all is as good.
        let slants = by.x != 0.0 && by.y != 0.0;
        let along = slants.then(|| Along::new(bounds(bit, V2::ZERO), by.into()));
        let mut things = Vec::new();
        self.things_near(
            looking.caster,
            looking.layers,
            Near {
                along: along.as_ref(),
                ..Near::area(area)
            },
            per_unit,
            &mut things,
        );
        let but = &looking.but;
        things.retain(|t| !but.iter().any(|b| self.is_family(*b, t.entity)));
        if looking.zones {
            for id in self.having(crate::kinds::Kind::Zone) {
                let Some(zone) = self.get(id).and_then(|e| e.zone.as_ref()) else {
                    continue;
                };
                let family = looking.caster.is_some_and(|c| self.is_family(c, id));
                let left_out = but.iter().any(|b| self.is_family(*b, id));
                if zone.layers & looking.layers == 0 || family || left_out {
                    continue;
                }
                let Some(placed) = self.world_transform(id) else {
                    continue;
                };
                if !zone
                    .area(&placed)
                    .is_some_and(|own| crate::grid::meet(&own, &area))
                {
                    continue;
                }
                let bits = match zone.placed(&placed) {
                    Placed::Box(area) => vec![form_bit(&Form::Area(area))],
                    Placed::Circle(middle, radius) => vec![Bit::round(middle.into(), radius)],
                    Placed::Outline(points) => {
                        let points: Vec<V2> = points.into_iter().map(V2::from).collect();
                        crate::mover::bits_of(&points)
                    }
                };
                things.extend(bits.into_iter().map(|bit| Thing::of(id, Form::Bit(bit))));
            }
        }
        things
    }

    /// Which cell of a tile map `thing` is at `at`.
    fn cell_of(&self, thing: &Thing, at: [f32; 2], per_unit: f32) -> Option<(i32, i32)> {
        let run = (thing.cell, thing.run);
        crate::colliders::cell_of_run(self, thing.entity, run, at, per_unit)
    }

    /// Everything `asked` meets as it goes by `by`, the nearest first, each
    /// thing once, where it's first met. A tile map's cells are measured at
    /// `per_unit` pixels a unit.
    pub fn sweep_all(
        &mut self,
        asked: &Asked,
        by: [f32; 2],
        looking: &Looking,
        per_unit: f32,
    ) -> Vec<Hit> {
        self.sweep_bits(&[asked.bit()], by, looking, per_unit)
    }

    /// Everything the collider of `id` would meet going by `by`, as
    /// [`World::sweep_all`].
    pub fn sweep_entity(
        &mut self,
        id: EntityId,
        by: [f32; 2],
        looking: &Looking,
        per_unit: f32,
    ) -> Vec<Hit> {
        let bits = self.own_bits(id, per_unit);
        self.sweep_bits(&bits, by, looking, per_unit)
    }

    /// The plain pieces `id`'s own collider is made of, where it stands.
    pub(crate) fn own_bits(&mut self, id: EntityId, per_unit: f32) -> Vec<Bit> {
        let Some(placed) = self.world_transform(id) else {
            return Vec::new();
        };
        let Some(area) = self
            .get(id)
            .and_then(|e| crate::colliders::area_of(e, &placed, per_unit))
        else {
            return Vec::new();
        };
        let mut things = Vec::new();
        self.things_near(None, u16::MAX, Near::area(area), per_unit, &mut things);
        things
            .iter()
            .filter(|t| t.entity == id)
            .map(|t| form_bit(&t.form))
            .collect()
    }

    fn sweep_bits(
        &mut self,
        bits: &[Bit],
        by: [f32; 2],
        looking: &Looking,
        per_unit: f32,
    ) -> Vec<Hit> {
        if !by.iter().all(|v| v.is_finite()) {
            return Vec::new();
        }
        let long = length(by);
        let by = V2::from(by);
        let mut found: Vec<Hit> = Vec::new();
        for bit in bits {
            for thing in self.asked_near(bit, by, looking, per_unit) {
                if thing.one_way && looking.one_way == OneWay::Never {
                    continue;
                }
                let own = form_bit(&thing.form);
                let near = apart(&own, bit);
                let met = if near.far < 0.0 {
                    if !looking.inside {
                        continue;
                    }
                    (0.0, near.on_a, near.way)
                } else {
                    let Some(met) = cast(&own, bit, by) else {
                        continue;
                    };
                    (met.part, met.at, met.out)
                };
                let (part, at, out) = met;
                if thing.one_way
                    && looking.one_way == OneWay::FromAbove
                    && !(out.y > 0.0 && by.y < 0.0)
                {
                    continue;
                }
                let hit = Hit {
                    entity: thing.entity,
                    point: at.into(),
                    normal: out.into(),
                    distance: long * part,
                    cell: self.cell_of(&thing, at.into(), per_unit),
                };
                match found.iter_mut().find(|f| f.entity == thing.entity) {
                    Some(was) if was.distance <= hit.distance => {}
                    Some(was) => *was = hit,
                    None => found.push(hit),
                }
            }
        }
        found.sort_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then(a.entity.cmp(&b.entity))
        });
        found
    }

    /// Everything that overlaps `asked`, in order: what's on a point's very
    /// edge counts for a point, and only touching doesn't for anything else.
    pub fn within_shape(
        &mut self,
        asked: &Asked,
        looking: &Looking,
        per_unit: f32,
    ) -> Vec<EntityId> {
        let bit = asked.bit();
        let least = match asked {
            Asked::Point(_) => crate::moving::TOUCHING,
            _ => -crate::moving::TOUCHING,
        };
        let mut found: Vec<EntityId> = self
            .asked_near(&bit.rounder(0.01), V2::ZERO, looking, per_unit)
            .iter()
            .filter(|t| !(t.one_way && looking.one_way == OneWay::Never))
            .filter(|t| apart(&form_bit(&t.form), &bit).far <= least)
            .map(|t| t.entity)
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The nearest place to `at` on anything `looking` looks for no farther
    /// than `far`: whose, where, which way it faces and how far; no distance
    /// when `at` is inside it.
    pub fn nearest_on(
        &mut self,
        at: [f32; 2],
        far: f32,
        looking: &Looking,
        per_unit: f32,
    ) -> Option<Hit> {
        let point = Bit::round(at.into(), 0.0);
        let far = far.clamp(0.0, crate::colliders::BIGGEST);
        let things = self.asked_near(&point.rounder(far), V2::ZERO, looking, per_unit);
        things
            .iter()
            .filter(|t| !(t.one_way && looking.one_way == OneWay::Never))
            .map(|t| (t, apart(&form_bit(&t.form), &point)))
            .filter(|(_, a)| a.far <= far)
            .min_by(|(s, a), (t, b)| a.far.total_cmp(&b.far).then(s.entity.cmp(&t.entity)))
            .map(|(t, a)| Hit {
                entity: t.entity,
                point: a.on_a.into(),
                normal: a.way.into(),
                distance: a.far.max(0.0),
                cell: self.cell_of(t, a.on_a.into(), per_unit),
            })
    }

    /// How far apart the colliders of `a` and `b` are, and the nearest places
    /// on each: under 0 when they overlap, nothing if one has none.
    pub fn between(
        &mut self,
        a: EntityId,
        b: EntityId,
        per_unit: f32,
    ) -> Option<(f32, [f32; 2], [f32; 2])> {
        let (ours, theirs) = (self.own_bits(a, per_unit), self.own_bits(b, per_unit));
        ours.iter()
            .flat_map(|a| theirs.iter().map(move |b| apart(a, b)))
            .min_by(|a, b| a.far.total_cmp(&b.far))
            .map(|n| (n.far, n.on_a.into(), n.on_b.into()))
    }

    /// The nearest middle to `at`, no farther than `far`, where a box `size`
    /// has room.
    pub fn free_place(
        &mut self,
        at: [f32; 2],
        size: [f32; 2],
        far: f32,
        looking: &Looking,
        per_unit: f32,
    ) -> Option<[f32; 2]> {
        let mut free = |at: [f32; 2]| {
            self.within_shape(&Asked::Box(at, size, 0.0), looking, per_unit)
                .is_empty()
        };
        if free(at) {
            return Some(at);
        }
        // Rings round it, each a quarter of its size farther out.
        let step = (size[0].min(size[1]) / 4.0).max(0.1);
        let rings = ((far / step).ceil() as usize).min(64);
        for ring in 1..=rings {
            let out = (ring as f32 * step).min(far);
            let count = 8 * ring.min(8);
            for n in 0..count {
                // Up first, then round both ways.
                let way = n.div_ceil(2) as f32 * if n % 2 == 0 { 1.0 } else { -1.0 };
                let turn = Turn::by(way * std::f32::consts::TAU / count as f32);
                let to = [at[0] - turn.s * out, at[1] + turn.c * out];
                if free(to) {
                    return Some(to);
                }
            }
        }
        None
    }

    /// The way a throw from `from` at `speed` goes for `seconds`, `steps`
    /// points a second, pulled as a body with `share` of the world's gravity
    /// that slows by `slows`, and what it meets first.
    #[allow(clippy::too_many_arguments)]
    pub fn throw_way(
        &mut self,
        from: [f32; 2],
        speed: [f32; 2],
        (share, slows): (f32, f32),
        radius: f32,
        seconds: f32,
        looking: &Looking,
        per_unit: f32,
    ) -> (Vec<[f32; 2]>, Option<Hit>) {
        let pull = self.gravity().map(|v| v * share);
        let tick = self.tick_seconds();
        let steps = ((seconds / tick).ceil().max(0.0) as usize).min(MOST_STEPS);
        let (mut at, mut speed) = (from, speed);
        let mut points = vec![from];
        for _ in 0..steps {
            // As the physics goes a tick: many small steps of it.
            let small = 12;
            let part = tick / small as f32;
            let mut by = [0.0, 0.0];
            for _ in 0..small {
                for n in 0..2 {
                    speed[n] = (speed[n] + pull[n] * part) / (1.0 + slows * part);
                    by[n] += speed[n] * part;
                }
            }
            if !by.iter().all(|v| v.is_finite()) {
                break;
            }
            let met = self.sweep_all(&Asked::Circle(at, radius), by, looking, per_unit);
            if let Some(hit) = met.into_iter().next() {
                let long = length(by).max(f32::EPSILON);
                let part = hit.distance / long;
                points.push([at[0] + by[0] * part, at[1] + by[1] * part]);
                return (points, Some(hit));
            }
            at = [at[0] + by[0], at[1] + by[1]];
            points.push(at);
        }
        (points, None)
    }

    /// Where `id`'s own place would be for its middle to be there.
    pub fn middle_of(&self, id: EntityId, per_unit: f32) -> Option<[f32; 2]> {
        let placed: Transform = self.world_transform(id)?;
        let area = crate::colliders::area_of(self.get(id)?, &placed, per_unit)?;
        Some([
            (area[0][0] + area[1][0]) / 2.0,
            (area[0][1] + area[1][1]) / 2.0,
        ])
    }
}

#[cfg(test)]
#[path = "asking_tests.rs"]
mod tests;
