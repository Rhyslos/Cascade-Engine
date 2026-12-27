//! What moving air or water does to a body: each piece of its skin pushed by
//! how the flow meets it, and the part of it under a surface.

use crate::body::KeptPart;
use crate::forces::{Felt, Who};
use crate::maths::{M3, S3, V3, most};
use crate::shapes::Convex;
use std::sync::Arc;

/// How hard a flow pushes on a side it meets, and pulls on one it leaves, as a
/// share of what stopping it dead takes.
const MEETS: f32 = 0.8;
const LEAVES: f32 = 0.4;
/// How hard it drags along a side, and what slowly slides or turns in it.
const RUBS: f32 = 0.02;
const CLINGS: f32 = 0.04;
/// How fast the flow in a slow swirl is, in units a second: what slows things
/// down that hardly move.
const SWIRLS: f32 = 0.8;
/// How fast waves carry off what bobs in a surface, in units a second.
const WAVES: f32 = 2.0;
/// How much of the water in its way goes along with something.
const GOES_ALONG: f32 = 0.5;

/// Something that flows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Flow {
    /// How fast it goes.
    pub(crate) goes: V3,
    /// What a cubic unit of it weighs.
    pub(crate) heavy: f32,
    /// How thick it is: 1 as water and air are.
    pub(crate) thick: f32,
}

/// A surface something's under, near enough flat round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Level {
    /// The way out of it.
    pub(crate) up: V3,
    /// How far along that it is from the body's middle.
    pub(crate) high: f32,
}

/// What of a body is under a surface.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Under {
    /// How much room that takes.
    pub(crate) room: f32,
    /// Its middle, from the body's, times its room.
    middle: V3,
    /// How much of the surface the body takes up.
    flat: f32,
    /// How that's spread about the body's middle: what rights it.
    spread: S3,
}

/// `by` along each axis alike.
fn even(by: f32) -> S3 {
    S3([by, by, by, 0.0, 0.0, 0.0])
}

/// A flat piece of a shape's skin, from the shape's middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Face {
    corners: [V3; 4],
    count: u8,
    middle: V3,
    /// The way it faces.
    out: V3,
    size: f32,
}

impl Face {
    /// The one with these `corners`, going round the way it faces.
    fn new(corners: &[V3]) -> Self {
        let (mut twice, mut middle, mut all) = (V3::ZERO, V3::ZERO, 0.0);
        for n in 1..corners.len().saturating_sub(1) {
            let [a, b, c] = [corners[0], corners[n], corners[n + 1]];
            let one = (b - a).cross(c - a);
            let size = one.length();
            twice += one;
            middle += (a + b + c) * (size / 3.0);
            all += size;
        }
        let one = 1.0 / most(all, 1.0e-30);
        let mut kept = [V3::ZERO; 4];
        let count = corners.len().min(4);
        kept[..count].copy_from_slice(&corners[..count]);
        Self {
            corners: kept,
            count: count as u8,
            middle: middle * one,
            out: twice * one,
            size: 0.5 * all,
        }
    }
}

/// The skin of `solid` in as few flat pieces as its triangles come to, two by
/// two.
fn faces(solid: &dyn Convex) -> Arc<[Face]> {
    let mut all: Vec<Face> = Vec::new();
    solid.skin(&mut |[a, c, d]| {
        let next = Face::new(&[a, c, d]);
        // Two halves of a four sided one come after each other.
        if let Some(last) = all.last_mut()
            && last.count == 3
            && (last.corners[0], last.corners[2]) == (a, c)
            && last.out.dot(next.out) > 0.999_99
        {
            *last = Face::new(&[a, last.corners[1], c, d]);
            return;
        }
        all.push(next);
    });
    all.into()
}

/// What's felt of a flow, as it's added up: in a part's own ways.
#[derive(Debug, Clone, Copy, Default)]
struct Sums {
    push: V3,
    twist: V3,
    slows: S3,
    spin_slows: S3,
    /// How much less push, and twist, whichever way.
    evenly: f32,
    spin_evenly: f32,
}

/// A flow as a part of a body sees it, in its own ways.
#[derive(Debug, Clone, Copy)]
struct Seen {
    /// How fast it goes past the body's middle.
    goes: V3,
    /// How the body spins.
    spins: V3,
    /// Where the part's middle is from the body's.
    from: V3,
    /// Half its weight, by how thick it is.
    by: f32,
}

impl Seen {
    /// Counts in what it does to a piece of skin at `middle`, facing `out`.
    #[inline(always)]
    fn pushes(&self, middle: V3, out: V3, size: f32, sums: &mut Sums) {
        let by = self.by * size;
        let at = self.from + middle;
        let flows = self.goes - self.spins.cross(at);
        let into = flows.dot(out);
        let along = flows - out * into;
        let hits = by * if into < 0.0 { MEETS } else { LEAVES };
        let fast = along.length();
        let rubs = by * (RUBS * fast + CLINGS);
        let firm = hits * (into.abs() + SWIRLS);
        let push = out * (into * firm) + along * rubs;
        sums.push += push;
        // Turning over, a wide piece meets it with its sides though its middle
        // stands still.
        let wide = firm * size * (1.0 / 12.0);
        sums.twist += at.cross(push) - self.spins * wide;
        let stops = hits * (2.0 * into.abs() + SWIRLS);
        let holds = rubs + by * RUBS * fast;
        sums.slows = sums.slows.with(&S3::squared(out, stops));
        let turns = S3::squared(at.cross(out), stops);
        sums.spin_slows = sums.spin_slows.with(&turns);
        sums.evenly += holds;
        // Two of the three ways it may turn slide it along.
        sums.spin_evenly += holds * at.length_squared() * (2.0 / 3.0) + wide;
    }
}

impl Sums {
    /// As the world's ways lie, for a part turned by `table`.
    fn felt(&self, table: &M3) -> Felt {
        let turned = |s: &S3, more: f32| table.squares(&s.with(&even(more)));
        Felt {
            push: table.turn(self.push),
            twist: table.turn(self.twist),
            slows: turned(&self.slows, self.evenly),
            spin_slows: turned(&self.spin_slows, self.spin_evenly),
            ..Felt::default()
        }
    }
}

impl Under {
    /// Its middle, from the body's.
    fn middle(&self) -> V3 {
        self.middle * (1.0 / most(self.room, 1.0e-30))
    }

    /// Counts in a flat piece of the skin that's under, as the end of what
    /// narrows down to `from`, a place on the surface.
    #[inline(always)]
    fn takes_in(&mut self, middle: V3, out: V3, size: f32, from: V3) {
        let room = (middle - from).dot(out) * size * (1.0 / 3.0);
        self.room += room;
        self.middle += (from * 0.25 + middle * 0.75) * room;
    }

    /// Two parts' together.
    fn with(&self, other: &Self) -> Self {
        Self {
            room: self.room + other.room,
            middle: self.middle + other.middle,
            flat: self.flat + other.flat,
            spread: self.spread.with(&other.spread),
        }
    }

    /// As the world's ways lie, for a part turned by `table`.
    fn turned(&self, table: &M3) -> Self {
        Self {
            middle: table.turn(self.middle),
            spread: table.squares(&self.spread),
            ..*self
        }
    }

    /// Counts in an edge of where the body goes through the surface.
    fn goes_through(&mut self, p: V3, q: V3, level: &Level, from: V3) {
        let area = 0.5 * level.up.dot((p - from).cross(q - from));
        self.flat += area;
        let (a, b) = (p.cross(level.up), q.cross(level.up));
        let of_all = S3::squared(a, area / 12.0)
            .with(&S3::squared(b, area / 12.0))
            .with(&S3::squared(a + b, area / 12.0));
        self.spread = self.spread.with(&of_all);
    }

    /// What holds it up in something weighing `heavy` a cubic unit, where
    /// `pull` is how things fall: how firmly, too, as it goes up and down and
    /// heels; `goes` and `spins` are how fast it does past the water, which
    /// carries some of that off in waves.
    pub(crate) fn held_up(
        &self,
        level: &Level,
        heavy: f32,
        pull: V3,
        [goes, spins]: [V3; 2],
    ) -> Felt {
        let up = pull * -heavy;
        let middle = self.middle();
        let push = up * self.room;
        let hard = up.length();
        // The middle of what's under turns with it: what's above the body's own
        // rights it, what's below upsets it.
        let hangs = hard * self.room * middle.dot(level.up);
        let sideways = even(hangs).with(&S3::squared(level.up, -hangs));
        let spread = S3(self.spread.0.map(|v| v * hard));
        let bobs = heavy * WAVES;
        Felt {
            push,
            twist: middle.cross(push),
            firm: S3::squared(level.up, hard * self.flat),
            firm_turns: spread.with(&sideways),
            heavier: heavy * GOES_ALONG * self.room,
            ..Felt::default()
        }
        .with(&{
            let slows = S3::squared(level.up, bobs * self.flat);
            let spin_slows = S3(self.spread.0.map(|v| v * bobs));
            Felt {
                push: -slows.of(goes),
                twist: -spin_slows.of(spins),
                slows,
                spin_slows,
                ..Felt::default()
            }
        })
    }
}

impl Flow {
    /// How `part` of `who` sees it.
    fn seen(&self, who: &Who<'_>, part: &KeptPart) -> Seen {
        let own = |v: V3| part.table.back(v);
        Seen {
            goes: own(self.goes - who.moving),
            spins: own(who.spinning),
            from: own(part.from),
            by: 0.5 * self.heavy * self.thick,
        }
    }

    /// What it does to `who`, all of it in it.
    pub(crate) fn round(&self, who: &Who<'_>) -> Felt {
        let mut felt = Felt::default();
        for part in who.parts {
            let seen = self.seen(who, part);
            let mut sums = Sums::default();
            for face in faces_of(part) {
                seen.pushes(face.middle, face.out, face.size, &mut sums);
            }
            felt = felt.with(&sums.felt(&part.table));
        }
        felt
    }

    /// What it does to the part of `who` under `level`, and what that part is.
    pub(crate) fn under(&self, who: &Who<'_>, level: &Level) -> (Felt, Under) {
        let (mut felt, mut under) = (Felt::default(), Under::default());
        let hollow = who.hollows.iter().map(|part| (part, false));
        for (part, is_solid) in who.parts.iter().map(|part| (part, true)).chain(hollow) {
            let seen = self.seen(who, part);
            let own = Level {
                up: part.table.back(level.up),
                high: level.high,
            };
            let high = own.high - own.up.dot(seen.from);
            if high < -part.reach {
                continue;
            }
            // A place on the surface, from the body's middle.
            let from = own.up * own.high;
            let (mut sums, mut wet) = (Sums::default(), Under::default());
            if high > part.reach {
                for face in faces_of(part) {
                    wet.takes_in(seen.from + face.middle, face.out, face.size, from);
                    // The solid round a hollow is what the water goes by.
                    if is_solid {
                        seen.pushes(face.middle, face.out, face.size, &mut sums);
                    }
                }
                felt = felt.with(&sums.felt(&part.table));
                under = under.with(&wet.turned(&part.table));
                continue;
            }
            for face in faces_of(part) {
                let corners = &face.corners[..usize::from(face.count)];
                let mut above = [0.0; 4];
                for (above, corner) in above.iter_mut().zip(corners) {
                    *above = own.up.dot(*corner) - high;
                }
                let above = &above[..corners.len()];
                if above.iter().all(|a| *a < 0.0) {
                    wet.takes_in(seen.from + face.middle, face.out, face.size, from);
                    // The solid round a hollow is what the water goes by.
                    if is_solid {
                        seen.pushes(face.middle, face.out, face.size, &mut sums);
                    }
                } else if above.iter().any(|a| *a < 0.0) {
                    let (cut, count, edge) = cut(corners, above);
                    let face = Face {
                        out: face.out,
                        ..Face::new(&cut[..count])
                    };
                    wet.takes_in(seen.from + face.middle, face.out, face.size, from);
                    // The solid round a hollow is what the water goes by.
                    if is_solid {
                        seen.pushes(face.middle, face.out, face.size, &mut sums);
                    }
                    if let [Some(p), Some(q)] = edge {
                        wet.goes_through(seen.from + p, seen.from + q, &own, from);
                    }
                }
            }
            felt = felt.with(&sums.felt(&part.table));
            under = under.with(&wet.turned(&part.table));
        }
        (felt, under)
    }
}

fn faces_of(part: &KeptPart) -> &[Face] {
    part.skin.get_or_init(|| faces(part.made.shape.solid()))
}

/// What's left under the surface of a piece of skin with `corners`, each so far
/// `above` it, how many corners that has, and where the skin goes through the
/// surface: from where it comes out of the air to where it goes back.
fn cut(corners: &[V3], above: &[f32]) -> ([V3; 5], usize, [Option<V3>; 2]) {
    let (mut left, mut count) = ([V3::ZERO; 5], 0);
    let mut edge = [None; 2];
    let mut add = |p: V3| {
        if count < left.len() {
            left[count] = p;
            count += 1;
        }
    };
    for n in 0..corners.len() {
        let next = (n + 1) % corners.len();
        let (a, b) = (above[n], above[next]);
        if a < 0.0 {
            add(corners[n]);
        }
        if (a < 0.0) != (b < 0.0) {
            let p = corners[n] + (corners[next] - corners[n]) * (a / (a - b));
            add(p);
            edge[usize::from(a < 0.0)] = Some(p);
        }
    }
    (left, count, edge)
}
