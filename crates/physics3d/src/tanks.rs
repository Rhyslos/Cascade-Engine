//! Rooms that hold only so much water: how high it stands however they're
//! turned, and how it runs from one to another through what's open.

use crate::maths::{Place, Turn, V3, least, most, within};

/// How much narrower a stream gets than the opening it goes through.
const NARROWS: f32 = 0.6;
/// How many places each way an opening's looked at.
const LOOKS: usize = 5;

/// A box with water in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tank {
    /// Its middle.
    pub middle: Place,
    /// How it's turned.
    pub turn: Turn,
    /// From its middle to its sides.
    pub half: V3,
    /// How much of it is water, 0 to 1.
    pub full: f32,
}

/// The water of a tank, up to some height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Held {
    /// How much there is, in cubic units.
    pub room: f32,
    /// Its middle, from the tank's as the world's ways lie.
    pub middle: V3,
    /// How big its surface is.
    pub flat: f32,
}

impl Tank {
    /// How much it holds at most, in cubic units.
    pub fn most(&self) -> f32 {
        8.0 * self.half.x * self.half.y * self.half.z
    }

    /// How far over and under its middle it goes.
    fn tall(&self) -> f32 {
        let [a, b, c] = self.turn.table().ways;
        (a.y * self.half.x).abs() + (b.y * self.half.y).abs() + (c.y * self.half.z).abs()
    }

    /// Each of its six sides: its corners from the middle, going round the way
    /// it faces as x goes to y round z.
    fn sides(&self) -> [([V3; 4], V3); 6] {
        let ways = self.turn.table().ways;
        let far = [
            ways[0] * self.half.x,
            ways[1] * self.half.y,
            ways[2] * self.half.z,
        ];
        let one = |n: usize, by: f32| {
            let (out, a, b) = (far[n] * by, far[(n + 1) % 3], far[(n + 2) % 3] * by);
            let corners = [out - a - b, out + a - b, out + a + b, out - a + b];
            (corners, ways[n] * by)
        };
        [
            one(0, 1.0),
            one(0, -1.0),
            one(1, 1.0),
            one(1, -1.0),
            one(2, 1.0),
            one(2, -1.0),
        ]
    }

    /// The skin of its water when that stands `high` over its middle, in
    /// triangles from there, each with the way it faces: its sides and foot
    /// first, then the surface.
    fn skin_at(&self, high: f32, hear: &mut dyn FnMut([V3; 3], V3, bool)) {
        let mut through: [(V3, V3); 6] = [(V3::ZERO, V3::ZERO); 6];
        let mut count = 0;
        for (corners, out) in self.sides() {
            let above = corners.map(|p| p.y - high);
            let (mut kept, mut all) = ([V3::ZERO; 5], 0);
            let (mut comes, mut goes) = (None, None);
            for n in 0..4 {
                let next = (n + 1) % 4;
                if above[n] <= 0.0 && all < 5 {
                    kept[all] = corners[n];
                    all += 1;
                }
                if (above[n] <= 0.0) != (above[next] <= 0.0) {
                    let share = above[n] / (above[n] - above[next]);
                    let p = corners[n] + (corners[next] - corners[n]) * share;
                    if all < 5 {
                        kept[all] = p;
                        all += 1;
                    }
                    if above[n] <= 0.0 {
                        comes = Some(p);
                    } else {
                        goes = Some(p);
                    }
                }
            }
            for n in 2..all {
                hear([kept[0], kept[n - 1], kept[n]], out, false);
            }
            if let (Some(a), Some(b)) = (comes, goes)
                && count < 6
            {
                through[count] = (b, a);
                count += 1;
            }
        }
        let through = &through[..count];
        if count >= 3 {
            // Round a place within the surface.
            let middle = through
                .iter()
                .fold(V3::ZERO, |all, (a, b)| all + (*a + *b) * 0.5);
            let middle = middle * (1.0 / count as f32);
            for (a, b) in through {
                hear([middle, *a, *b], V3::UP, true);
            }
        }
    }

    /// Its water when that stands `high` over its middle.
    fn held_at(&self, high: f32) -> Held {
        let from = V3::UP * high;
        let mut held = Held::default();
        self.skin_at(high, &mut |[a, b, c], out, is_top| {
            let size = 0.5 * (b - a).cross(c - a).length();
            if is_top {
                held.flat += size;
                return;
            }
            let middle = (a + b + c) * (1.0 / 3.0);
            // What narrows down from it to a place on the surface.
            let room = (middle - from).dot(out) * size * (1.0 / 3.0);
            held.room += room;
            held.middle += (from * 0.25 + middle * 0.75) * room;
        });
        held.middle = held.middle * (1.0 / most(held.room, 1.0e-12));
        held
    }

    /// How high its water stands over its middle.
    fn stands(&self) -> f32 {
        let tall = self.tall();
        let full = within(self.full, 0.0, 1.0);
        if self.turn.table().ways[1].y.abs() > 0.999_999 {
            return self.half.y * (2.0 * full - 1.0);
        }
        let wants = full * self.most();
        let (mut low, mut top) = (-tall, tall);
        let mut at = tall * (2.0 * full - 1.0);
        for _ in 0..24 {
            let held = self.held_at(at);
            let lacks = wants - held.room;
            if lacks.abs() < 1.0e-5 * self.most() {
                break;
            }
            if lacks > 0.0 {
                low = at;
            } else {
                top = at;
            }
            // As far as its surface says, or else halfway.
            let next = at + lacks / most(held.flat, 1.0e-9);
            at = if next > low && next < top {
                next
            } else {
                0.5 * (low + top)
            };
        }
        at
    }

    /// How high its water stands.
    pub fn level(&self) -> f64 {
        self.middle.y + f64::from(self.stands())
    }

    /// Its water: how much, and where.
    pub fn held(&self) -> Held {
        self.held_at(self.stands())
    }

    /// Its water's skin as triangles from its middle, as the world's ways lie,
    /// each going round the way it faces as x goes to y round z, and that way.
    pub fn skin(&self, hear: &mut dyn FnMut([V3; 3], V3)) {
        if self.full > 0.0 {
            self.skin_at(self.stands(), &mut |corners, out, _| hear(corners, out));
        }
    }

    /// Whether the place `at` is in it, or no farther than `by` from it.
    pub fn has(&self, at: Place, by: f32) -> bool {
        let own = self.turn.back(at.seen_from(self.middle)).sizes();
        own.x < self.half.x + by && own.y < self.half.y + by && own.z < self.half.z + by
    }
}

/// What's on one side of an opening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beyond {
    /// One of the tanks.
    Tank(usize),
    /// Water that never runs out or over, its surface this high.
    Water(f64),
    /// Air: water runs out into it and falls into a tank under there, or is
    /// gone.
    Air(Option<usize>),
}

/// Something water runs through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    /// Its middle.
    pub middle: Place,
    /// From there to its sides, one way and the other.
    pub edges: [V3; 2],
    /// What's on either side.
    pub sides: [Beyond; 2],
}

/// Lets water run through each of `openings` for `seconds`, as hard as `falls`
/// has things fall: how much goes through each, in cubic units a second, from
/// its first side to its second.
pub fn run(tanks: &mut [Tank], openings: &[Opening], falls: f32, seconds: f32) -> Vec<f32> {
    let mut goes = Vec::with_capacity(openings.len());
    for opening in openings {
        goes.push(runs_through(tanks, opening, falls, seconds));
    }
    goes
}

/// A side as the water in an opening sees it.
struct Side {
    level: f64,
    /// How big its surface is: what comes in spreads over that.
    flat: f32,
    /// How much is there, and how much more there's room for.
    has: f32,
    room: f32,
}

fn side_of(tanks: &[Tank], beyond: Beyond) -> Side {
    let endless = |level: f64| Side {
        level,
        flat: f32::INFINITY,
        has: f32::INFINITY,
        room: f32::INFINITY,
    };
    match beyond {
        Beyond::Water(level) => endless(level),
        Beyond::Air(_) => endless(f64::NEG_INFINITY),
        Beyond::Tank(n) => {
            let Some(tank) = tanks.get(n) else {
                return endless(f64::NEG_INFINITY);
            };
            let (high, all) = (tank.stands(), tank.most());
            let has = within(tank.full, 0.0, 1.0) * all;
            Side {
                level: if has > 0.0 {
                    tank.middle.y + f64::from(high)
                } else {
                    f64::NEG_INFINITY
                },
                // Right at the bottom or the top there's hardly any.
                flat: most(tank.held_at(high).flat, 0.05 * all / tank.tall()),
                has,
                room: all - has,
            }
        }
    }
}

fn runs_through(tanks: &mut [Tank], opening: &Opening, falls: f32, seconds: f32) -> f32 {
    let [a, b] = opening.sides;
    if a == b || seconds <= 0.0 {
        return 0.0;
    }
    let [from, to] = [side_of(tanks, a), side_of(tanks, b)];
    let size = 4.0 * opening.edges[0].cross(opening.edges[1]).length();
    let each = NARROWS * size / (LOOKS * LOOKS) as f32;
    let mut goes = 0.0;
    for m in 0..LOOKS {
        for n in 0..LOOKS {
            let along = |n: usize| (2.0 * n as f32 + 1.0) / LOOKS as f32 - 1.0;
            let at = opening.edges[0] * along(m) + opening.edges[1] * along(n);
            let at = opening.middle.y + f64::from(at.y);
            // How far under water it is on either side.
            let deep = |side: &Side| within((side.level - at) as f32, 0.0, 1.0e6);
            let harder = deep(&from) - deep(&to);
            let fast = (2.0 * falls * harder.abs()).sqrt();
            goes += each * if harder < 0.0 { -fast } else { fast };
        }
    }
    let (gives, takes) = if goes > 0.0 { (from, to) } else { (to, from) };
    let mut much = least(goes.abs() * seconds, least(gives.has, takes.room));
    // Never past where both stand alike, or it would swing to and fro.
    let apart = (gives.level - takes.level) as f32;
    if apart.is_finite() {
        let level = most(apart, 0.0) / (1.0 / gives.flat + 1.0 / takes.flat);
        much = least(much, 0.5 * level);
    }
    let much = if goes > 0.0 { much } else { -much };
    for (beyond, by) in [(a, -much), (b, much)] {
        if let Beyond::Tank(n) | Beyond::Air(Some(n)) = beyond
            && let Some(tank) = tanks.get_mut(n)
        {
            tank.full = within(tank.full + by / most(tank.most(), 1.0e-12), 0.0, 1.0);
        }
    }
    much / seconds
}

#[cfg(test)]
#[path = "tanks_tests.rs"]
mod tests;
