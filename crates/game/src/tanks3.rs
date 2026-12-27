//! Water in a 3D level that's only so much: tanks, baths and the holds of
//! ships, and how it runs between them, and the sea, through what's open.

use crate::areas::What;
use crate::areas3::Area3;
use crate::in3d::{Place3, V3};
use crate::kinds::Kind;
use crate::world::{EntityId, World};
use physics3d::maths::{Place, V3 as Way};
use physics3d::tanks::{Beyond, Opening, Tank, run};

/// How far past an opening's ends what it opens to is looked for, in metres.
const PAST: f32 = 0.05;

impl Area3 {
    /// The tank it is, standing at `place`: none for what isn't water, or never
    /// runs out.
    pub fn tank(&self, place: &Place3) -> Option<Tank> {
        let full = self
            .full
            .filter(|_| self.does == What::Water && !self.off)?;
        let (middle, half) = self.room(place);
        Some(Tank {
            middle,
            turn: crate::bodies3::turn_of(&place.turn),
            half,
            full,
        })
    }
}

impl Area3 {
    /// The skin of its tank's water, standing at `place`, a hair of `within`
    /// inside it: triangles from that place, and the way each faces.
    pub fn water_skin(&self, place: &Place3, within: f32) -> Vec<([V3; 3], V3)> {
        let Some(tank) = self.tank(place) else {
            return Vec::new();
        };
        let [w, h, d] = [tank.half.x, tank.half.y, tank.half.z].map(|v| (v - within).max(within));
        let tank = Tank {
            half: Way::of([w, h, d]),
            ..tank
        };
        let from = tank.middle.seen_from(Place::at(Way::of(place.at)));
        let mut found = Vec::new();
        tank.skin(&mut |corners, out| {
            found.push((corners.map(|p| (from + p).three()), out.three()));
        });
        found
    }
}

/// The tanks of a level: whose each is, the tank, and whether it has a lid.
type Tanks = Vec<(EntityId, Tank, bool)>;

impl World {
    /// The tank `id` is, as it is now.
    pub fn tank3(&self, id: EntityId) -> Option<Tank> {
        let area = self.in3d(id)?.area.as_deref()?;
        area.tank(&self.place3(id).filter(|_| !self.hidden(id))?)
    }

    fn tanks3(&self) -> Tanks {
        let all = self.having(Kind::Area3).into_iter();
        all.filter_map(|id| {
            let lid = self.in3d(id)?.area.as_deref()?.lid;
            Some((id, self.tank3(id)?, lid))
        })
        .collect()
    }

    /// What's at the place `at`: a tank but for number `but`, or else a sea, or
    /// else air; and whose it is.
    fn beyond3(&self, tanks: &Tanks, at: V3, but: Option<usize>) -> (Beyond, Option<EntityId>) {
        let place = Place::at(Way::of(at));
        let mut all = tanks.iter().enumerate();
        let is_there = |n: usize, tank: &Tank| Some(n) != but && tank.has(place, 0.0);
        if let Some((n, (id, ..))) = all.find(|(n, (_, tank, _))| is_there(*n, tank)) {
            return (Beyond::Tank(n), Some(*id));
        }
        let under = Self::under3(tanks, place, but);
        let is_under = |high: f32| f64::from(high) >= place.y;
        match (self.sea_at3(at), under) {
            // Falling, it's in what stands over the sea first.
            (Some((_, high)), Some(n))
                if !is_under(high) && tanks[n].1.middle.y > f64::from(high) =>
            {
                (Beyond::Air(under), Some(tanks[n].0))
            }
            (Some((id, high)), _) => (Beyond::Water(f64::from(high)), Some(id)),
            (None, _) => (Beyond::Air(under), under.map(|n| tanks[n].0)),
        }
    }

    /// The first tank under the place `at` that's open on top, but for number
    /// `but`: what falls from there falls in it.
    fn under3(tanks: &Tanks, at: Place, but: Option<usize>) -> Option<usize> {
        let mut found: Option<(usize, f64)> = None;
        for (n, (_, tank, lid)) in tanks.iter().enumerate() {
            let own = tank.turn.back(at.seen_from(tank.middle));
            let is_over = own.x.abs() < tank.half.x && own.z.abs() < tank.half.z;
            if Some(n) == but || *lid || !is_over || own.y < 0.0 {
                continue;
            }
            if found.is_none_or(|(_, high)| tank.middle.y > high) {
                found = Some((n, tank.middle.y));
            }
        }
        Some(found?.0)
    }

    /// The highest water that never runs out over or under the place `at`, but
    /// for any whose foot is over it, and how high it is there.
    fn sea_at3(&self, at: V3) -> Option<(EntityId, f32)> {
        let mut found: Option<(EntityId, f32)> = None;
        for id in self.having(Kind::Area3) {
            let Some((sea, place)) = self.sea3(id, 0.0).zip(self.place3(id)) else {
                continue;
            };
            let Some(area) = self.in3d(id).and_then(|is| is.area.as_deref()) else {
                continue;
            };
            let [x, y, z] = place.into_own(at);
            let [w, _, d] = area.size;
            if area.full.is_none() && x.abs() <= 0.5 * w && z.abs() <= 0.5 * d && y >= 0.0 {
                let high = sea.high(at[0], at[2]).0;
                if found.is_none_or(|(_, was)| high > was) {
                    found = Some((id, high));
                }
            }
        }
        found
    }

    /// The opening `id` is, and whose water is on either side.
    fn opening3(&self, tanks: &Tanks, id: EntityId) -> Option<(Opening, [Option<EntityId>; 2])> {
        let area = self.in3d(id)?.area.as_deref()?;
        let place = self.place3(id).filter(|_| area.does == What::Opening)?;
        let (middle, half) = area.room(&place);
        let table = place.turn.0.map(Way::of);
        let end = |by: f32| {
            let at = middle.moved(table[2] * (by * (half.z + PAST)));
            self.beyond3(tanks, at.near().three(), None)
        };
        let [(from, a), (to, b)] = [end(-1.0), end(1.0)];
        let opening = Opening {
            middle,
            edges: [table[0] * half.x, table[1] * half.y],
            sides: [from, to],
        };
        Some((opening, [a, b]))
    }

    /// Whose water is behind the opening `id` and ahead of it: none where
    /// there's only air. Nothing for what isn't an opening.
    pub fn joins3(&self, id: EntityId) -> Option<[Option<EntityId>; 2]> {
        Some(self.opening3(&self.tanks3(), id)?.1)
    }

    /// Lets water run for a tick of `seconds` through every opening, and over
    /// the rim of every tank with no lid.
    pub(crate) fn run_water3(&mut self, seconds: f32) {
        self.runs3.clear();
        if !self.has_any(Kind::Area3) {
            return;
        }
        let tanks = self.tanks3();
        let (mut whose, mut openings) = (Vec::new(), Vec::new());
        for (n, (id, tank, lid)) in tanks.iter().enumerate() {
            let Some(place) = self.place3(*id).filter(|_| !lid) else {
                continue;
            };
            let table = place.turn.0.map(Way::of);
            let top = tank.middle.moved(table[1] * tank.half.y);
            let over = top.moved(table[1] * PAST).near().three();
            whose.push(None);
            openings.push(Opening {
                middle: top,
                edges: [table[0] * tank.half.x, table[2] * tank.half.z],
                sides: [Beyond::Tank(n), self.beyond3(&tanks, over, Some(n)).0],
            });
        }
        for id in self.having(Kind::Area3) {
            let area = self.in3d(id).and_then(|is| is.area.as_deref());
            if area.is_none_or(|a| a.off) || self.hidden(id) {
                continue;
            }
            if let Some((opening, _)) = self.opening3(&tanks, id) {
                whose.push(Some(id));
                openings.push(opening);
            }
        }
        let falls = -self.gravity3()[1];
        let mut now: Vec<Tank> = tanks.iter().map(|(_, tank, _)| *tank).collect();
        let runs = run(&mut now, &openings, falls.max(0.0), seconds);
        for ((id, was, _), now) in tanks.iter().zip(&now) {
            if was.full == now.full {
                continue;
            }
            let is = self.get_mut(*id).and_then(|e| e.in3d.as_deref_mut());
            if let Some(area) = is.and_then(|is| is.area.as_deref_mut()) {
                area.full = Some(now.full);
            }
        }
        let runs = whose.into_iter().zip(runs);
        self.runs3 = runs.filter_map(|(id, runs)| Some((id?, runs))).collect();
    }

    /// How much water runs through the opening `id`, the way it faces, in cubic
    /// metres a second.
    pub fn runs3(&self, id: EntityId) -> f32 {
        self.runs3.get(&id).copied().unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tanks3_tests.rs"]
mod tests;
