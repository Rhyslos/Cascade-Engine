//! Things that break in 3D: what a body's made of, shapes and models, shattered
//! or sliced into bits, each a body of its own that weighs and goes as its part
//! of the whole did; or only what's near a hit knocked out of it, the rest
//! staying up while something holds it.

use crate::bodies3::{Bodies3, From3};
use crate::body::Moves;
use crate::breaking::{Breaks, Broke, FADES, FLIES, MOST_BITS};
use crate::broken3::{Broken3, Cell3};
use crate::in3d::{In3d, Place3, V3, along, length};
use crate::random::Random;
use crate::solid3::{Body3, Going3};
use crate::world::{EntityId, Transform, World};
use physics3d::asking::Among;
use physics3d::body::Part;
use physics3d::breaking::{Bit, Piece, Whole, places, shattered, sliced};
use physics3d::maths::{Place, Turn, V3 as Way};
use physics3d::shapes::{Convex, Shape};
use physics3d::solids::Sided;
use std::collections::BTreeSet;
use std::sync::Arc;

/// How many solids a model that's solid as it looks is taken as to break.
pub(crate) const AS_IT_LOOKS: u8 = 16;
/// Bits this near each other, or near what holds them, hold on.
const HOLDS: f32 = 0.03;
/// How much smaller what's knocked out of something is than its hole.
const LOOSE: f32 = 0.02;
/// How many of a bit's corners are felt round for what holds it.
const FELT: usize = 24;

/// A hit hard enough to break something in 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hit3 {
    /// What was hit.
    pub(crate) id: EntityId,
    /// Where, and which way that pushed it, one unit long.
    pub(crate) at: V3,
    pub(crate) way: V3,
    /// How hard.
    pub(crate) knock: f32,
}

/// How something's broken.
#[derive(Debug, Clone, Copy)]
enum How {
    /// Into so many bits, more of them near a place, if one's given.
    Bits(u32, Option<V3>),
    /// Flat through a place, facing a way.
    Along(V3, V3),
}

/// What's broken: a body, or a part of one, and how it was.
struct Breaking {
    id: EntityId,
    owner: EntityId,
    /// Where the body stands, at size 1: its solids are told from there.
    stands: Place3,
    from: Vec<From3>,
    /// Each thing its solids are told apart by: which of `from`, and which of
    /// that one's bits it already was in.
    tags: Vec<(usize, usize)>,
    breaks: Option<Breaks>,
    body: Option<Body3>,
    /// How fast its middle went, how fast it span, where that is, and how heavy
    /// all of the body was.
    moving: V3,
    spinning: V3,
    middle: V3,
    weight: f32,
}

/// What each of a bit's parts is left with: whose, and its cells.
type Left = Vec<(usize, Vec<Cell3>)>;

impl World {
    /// What says how `id` breaks, itself or what it's part of, and how that is.
    fn breaks3(&self, id: EntityId) -> Option<(EntityId, &Breaks)> {
        let mut on = Some(id);
        while let Some(now) = on {
            let entity = self.get(now)?;
            if let Some(breaks) = entity.breaks.as_deref() {
                return Some((now, breaks));
            }
            let has_body = entity.in3d.as_ref().is_some_and(|is| is.body.is_some());
            on = entity.parent().filter(|_| !has_body);
        }
        None
    }

    /// Whether `id`, or what it's part of, breaks.
    pub(crate) fn may_break3(&self, id: EntityId) -> bool {
        self.breaks3(id).is_some()
    }

    /// Notes a hit on `id` at `at`, pushing it `way`, if it, or what it's part
    /// of, breaks that easily.
    pub(crate) fn note_break3(&mut self, id: EntityId, [at, way]: [V3; 2], knock: f32) {
        let breaks = self.breaks3(id);
        let breaks = breaks.filter(|(_, b)| b.hard > 0.0 && knock >= b.hard);
        let Some((id, _)) = breaks else {
            return;
        };
        if !self.breaking3.iter().any(|h| h.id == id) {
            self.breaking3.push(Hit3 { id, at, way, knock });
        }
    }

    /// Breaks what was hit hard enough since last time.
    pub(crate) fn break_due3(&mut self, done: &mut Broke) {
        for hit in std::mem::take(&mut self.breaking3) {
            let breaks = self.get(hit.id).and_then(|e| e.breaks.as_deref());
            let Some(bits) = breaks.map(|b| b.bits) else {
                continue;
            };
            let how = How::Bits(bits, Some(hit.at));
            let made = self.break_up3(hit.id, how, Some(hit));
            if !made.is_empty() && self.get(hit.id).is_some_and(|e| e.hidden) {
                done.broken.push(hit.id);
            }
        }
    }

    /// Breaks `id` into `bits` bits, more of them near `at` in the world if
    /// it's given: the bits. Nothing's left of it, and it's to be taken away,
    /// unless only what's near comes off it.
    pub fn shatter3(&mut self, id: EntityId, bits: u32, at: Option<V3>) -> Vec<EntityId> {
        self.break_up3(id, How::Bits(bits.clamp(2, MOST_BITS), at), None)
    }

    /// Slices `id` flat through `at` in the world, facing `out`: its parts, or
    /// nothing if that misses it.
    pub fn slice3(&mut self, id: EntityId, at: V3, out: V3) -> Vec<EntityId> {
        if length(out) < 1.0e-6 {
            return Vec::new();
        }
        self.break_up3(id, How::Along(at, out), None)
    }

    /// What there is of `id` to break.
    fn breaking_of3(&mut self, id: EntityId) -> Option<Breaking> {
        let owner = Bodies3::owner(self, id);
        let is = self.in3d(owner)?;
        if is.character.is_some() || self.hidden(id) {
            return None;
        }
        let stands = Place3 {
            size: 1.0,
            ..self.place3(owner)?
        };
        let body = is.body.clone().filter(|b| !b.off);
        let breaks = self.get(id)?.breaks.as_deref().cloned();
        let own: BTreeSet<EntityId> = Bodies3::branch(self, id).into_iter().collect();
        let mut from = Bodies3::made_from(self, owner, &stands);
        from.retain(|f| own.contains(&f.whose));
        let state = self.on_body3(id, |bodies, key| bodies.space().state(key));
        let state = state.flatten();
        let tags = from.iter().enumerate().flat_map(|(n, from)| {
            let count = from.broken().map_or(1, |b| b.cells.len());
            (0..count).map(move |cell| (n, cell))
        });
        Some(Breaking {
            tags: tags.collect(),
            id,
            owner,
            stands,
            from,
            breaks,
            body,
            moving: state.map_or([0.0; 3], |s| s.moving.three()),
            spinning: state.map_or([0.0; 3], |s| s.spinning.three()),
            middle: state.map_or(stands.at, |s| s.middle.near().three()),
            weight: state.map_or(0.0, |s| s.weight),
        })
    }

    fn break_up3(&mut self, id: EntityId, how: How, hit: Option<Hit3>) -> Vec<EntityId> {
        let Some(of) = self.breaking_of3(id) else {
            return Vec::new();
        };
        let solids = of.solids();
        if solids.is_empty() {
            return Vec::new();
        }
        let wholes: Vec<Whole<'_>> = solids.iter().map(|(n, s)| s.whole(*n)).collect();
        self.broken_so_far += 1;
        let mut random = Random::new(self.broken_so_far ^ (id.slot() as u64) << 32);
        // Two bits of one model's look can't be told apart where a cut goes
        // through it twice.
        let is_model = |f: &From3| self.in3d(f.whose).is_some_and(|is| is.model.is_some());
        let apart = !of.from.iter().any(is_model);
        let own = |at: V3| Way::of(of.stands.into_own(at));
        let near = of.breaks.as_ref().map_or(0.0, |b| b.near);
        let (made, at) = match how {
            How::Along(at, out) => {
                let out = Way::of(of.stands.turn.back(out));
                (sliced(&wholes, own(at), out, apart), None)
            }
            How::Bits(count, at) => {
                let cells = of.cells();
                let made = if near > 0.0 && at.is_some() && cells.len() > 1 {
                    cells
                } else {
                    let mut chance = || random.float() as f32;
                    let round = places(&wholes, count as usize, at.map(own), &mut chance);
                    shattered(&wholes, &round, apart)
                };
                (made, at.filter(|_| near > 0.0))
            }
        };
        let all: f32 = made.iter().map(|bit| bit.room).sum();
        // Only what's near the hit comes off, and the nearest whatever.
        let (loose, stays): (Vec<Bit>, Vec<Bit>) = match at.map(own) {
            Some(at) => {
                let far = |bit: &Bit| (bit.middle - at).length();
                let least = made.iter().map(far).fold(f32::INFINITY, f32::min);
                made.into_iter()
                    .partition(|bit| far(bit) <= near.max(least))
            }
            None => (made, Vec::new()),
        };
        if loose.len() + stays.len() < 2 {
            return Vec::new();
        }
        // A hair smaller, bits come out of the hole they leave.
        let loose: Vec<Bit> = if stays.is_empty() {
            loose
        } else {
            loose.into_iter().map(drawn_in).collect()
        };
        let off = loose.iter().map(|bit| bit.room).sum::<f32>() / all;
        let mut bits = Vec::new();
        for (n, bit) in loose.iter().enumerate() {
            let name = format!("{}Bit{}", self.name_of(id), n + 1);
            let left = of.left(std::slice::from_ref(bit));
            let Some(made) = self.make_bit3(&of, &name, left, (bit.middle, bit.room / all)) else {
                continue;
            };
            if let Some(hit) = hit {
                self.fling3(&of, made, (bit, off), hit);
            }
            self.settle3(&of, made, bit.room, &mut random);
            bits.push(made);
        }
        bits.extend(self.leave3(&of, stays, all));
        let moment = of.breaks.as_ref().map(|b| b.moment.clone());
        if let Some(moment) = moment.filter(|m| !m.is_empty()) {
            let at = self.heard_at3(hit.map_or(of.middle, |hit| hit.at));
            self.play_felt(&moment, id, at, hit.map_or(1.0, |hit| hit.knock));
        }
        bits
    }

    fn name_of(&self, id: EntityId) -> String {
        self.get(id).map(|e| e.name.clone()).unwrap_or_default()
    }

    /// Makes the bit `left` of what breaks, its middle there and so much of it
    /// all: a body of its own, going as that part of the whole did.
    fn make_bit3(
        &mut self,
        of: &Breaking,
        name: &str,
        left: Left,
        (middle, share): (Way, f32),
    ) -> Option<EntityId> {
        let from = along(of.stands.point(middle.three()), of.middle, -1.0);
        let turns = Way::of(of.spinning).cross(Way::of(from)).three();
        let body = Body3 {
            moves: Moves::Falls,
            weight: (of.body.as_ref())
                .and_then(|b| b.weight)
                .map(|w| (w * share).max(1.0e-3)),
            strength: None,
            sets_off: [0.0; 3],
            locks: [false; 3],
            turn_locks: [false; 3],
            push: [0.0; 3],
            twist: [0.0; 3],
            middle: None,
            going: Some(Going3 {
                moving: along(of.moving, turns, 1.0),
                spinning: of.spinning,
                ..Going3::default()
            }),
            ..of.body.clone().unwrap_or_default()
        };
        let inside = of.breaks.as_ref().and_then(|b| b.inside);
        let mut parts = Vec::new();
        for (n, cells) in left {
            let whose = of.from.get(n)?.whose;
            let is = self.in3d(whose)?;
            let part = In3d {
                shape: is.shape.clone(),
                model: is.model.clone(),
                collider: is.collider.clone(),
                broken: Some(Arc::new(Broken3::new(
                    cells,
                    inside.or(is.broken.as_ref().and_then(|b| b.inside)),
                ))),
                ..In3d::at([0.0; 3])
            };
            parts.push((part, self.place3(whose)?));
        }
        let make = |world: &mut Self, is: In3d, place: &Place3, on: Option<EntityId>| {
            let made = world.spawn(name, Transform::default());
            world.get_mut(made)?.in3d = Some(Box::new(is));
            if on.is_some() {
                world.set_parent(made, on).ok()?;
            }
            world.put3(made, place);
            Some(made)
        };
        if parts.len() == 1 {
            let (part, place) = parts.pop()?;
            let is = In3d {
                body: Some(body),
                ..part
            };
            return make(self, is, &place, None);
        }
        // Of several, each is a part of one body.
        let is = In3d {
            body: Some(body),
            ..In3d::at([0.0; 3])
        };
        let whole = make(self, is, &of.stands, None)?;
        for (part, place) in parts {
            make(self, part, &place, Some(whole))?;
        }
        Some(whole)
    }

    /// Has the bit `made`, one of so much of it all that came `off`, fly from
    /// where it was hit and the way that went.
    fn fling3(&mut self, of: &Breaking, made: EntityId, (bit, off): (&Bit, f32), hit: Hit3) {
        let by = along(of.stands.point(bit.middle.three()), hit.at, -1.0);
        let far = length(by).max(0.05);
        let flies = of.breaks.as_ref().map_or(1.0, |b| b.flies);
        let heavy = (of.weight * off).max(0.01);
        let fast = (hit.knock / heavy * 0.6).min(FLIES) * flies / (1.0 + far);
        // Flung against the sides of the hole it leaves, it would stick there.
        let (sideways, along) = if off < 0.99 { (0.0, 1.0) } else { (0.6, 0.6) };
        let is = self.get_mut(made).and_then(|e| e.in3d.as_deref_mut());
        let body = is.and_then(|is| is.body.as_mut());
        if let Some(going) = body.and_then(|b| b.going.as_mut()) {
            let fastest = crate::body::FASTEST;
            going.moving = [0, 1, 2].map(|n| {
                let goes = going.moving[n] + (sideways * by[n] / far + along * hit.way[n]) * fast;
                if goes.is_finite() {
                    goes.clamp(-fastest, fastest)
                } else {
                    0.0
                }
            });
        }
    }

    /// Says whether the bit `made` breaks too, and for how long it lies about.
    fn settle3(&mut self, of: &Breaking, made: EntityId, room: f32, random: &mut Random) {
        let Some(breaks) = &of.breaks else {
            return;
        };
        if breaks.again
            && breaks.bits > 3
            && room > 1.0e-3
            && let Some(entity) = self.get_mut(made)
        {
            entity.breaks = Some(Box::new(Breaks {
                bits: (breaks.bits / 2).max(2),
                near: 0.0,
                ..breaks.clone()
            }));
        }
        if breaks.lasts > 0.0 {
            // Not all at once.
            let left = breaks.lasts * (0.8 + 0.4 * random.float() as f32) + FADES;
            self.lying.insert(made, left);
        }
    }

    /// Leaves what `stays` of what broke, out of `all` it was: where it is, for
    /// what's held up or, falling, the most of it; the rest comes down, each
    /// heap of it a body of its own. With nothing left, it's gone.
    fn leave3(&mut self, of: &Breaking, stays: Vec<Bit>, all: f32) -> Vec<EntityId> {
        let falls = of.body.as_ref().is_some_and(|b| b.moves == Moves::Falls);
        let mut heaps = heaps(stays);
        let room = |heap: &Vec<Bit>| heap.iter().map(|bit| bit.room).sum::<f32>();
        heaps.sort_by(|a, b| room(b).total_cmp(&room(a)));
        let mut kept: Vec<Bit> = Vec::new();
        let mut made = Vec::new();
        for (n, heap) in heaps.into_iter().enumerate() {
            if falls && n == 0 || !falls && self.is_held3(of, &heap) {
                kept.extend(heap);
                continue;
            }
            let share = room(&heap) / all;
            let middle = heap.iter().fold(Way::ZERO, |sum, bit| {
                sum + bit.middle * (bit.room / room(&heap))
            });
            let name = format!("{}Chunk{}", self.name_of(of.id), n + 1);
            let left = of.left(&heap);
            if let Some(chunk) = self.make_bit3(of, &name, left, (middle, share)) {
                if let Some(entity) = self.get_mut(chunk) {
                    entity.breaks = of.breaks.clone().map(Box::new);
                }
                made.push(chunk);
            }
        }
        let mut left = of.left(&kept);
        let inside = of.breaks.as_ref().and_then(|b| b.inside);
        for (n, from) in of.from.iter().enumerate() {
            let cells = left.iter().position(|(of, _)| *of == n);
            let cells = cells.map(|at| left.swap_remove(at).1);
            let is = self.get_mut(from.whose).and_then(|e| e.in3d.as_deref_mut());
            let Some(is) = is else {
                continue;
            };
            match cells {
                Some(cells) => is.broken = Some(Arc::new(Broken3::new(cells, inside))),
                // Its children may be left.
                None if !kept.is_empty() => {
                    (is.shape, is.model, is.collider, is.broken) = (None, None, None, None);
                }
                None => {}
            }
        }
        if kept.is_empty() {
            if let Some(entity) = self.get_mut(of.id) {
                entity.hidden = true;
                entity.breaks = None;
            }
        } else if let Some(body) = self
            .get_mut(of.owner)
            .and_then(|e| e.in3d.as_deref_mut()?.body.as_mut())
            && let Some(weight) = &mut body.weight
        {
            *weight = (*weight * room(&kept) / all).max(1.0e-3);
        }
        made
    }

    /// Whether anything but what breaks holds `heap` up: it touches something
    /// that stands still.
    fn is_held3(&mut self, of: &Breaking, heap: &[Bit]) -> bool {
        let corners = heap.iter().flat_map(|bit| {
            let all: Vec<Way> = bit.pieces.iter().flat_map(|p| p.corners.clone()).collect();
            let step = all.len().div_ceil(FELT).max(1);
            all.into_iter().step_by(step)
        });
        let corners: Vec<Way> = corners.collect();
        self.ask_bodies3(|bodies| {
            let own: Vec<_> = bodies.key_of(of.id).into_iter().collect();
            let among = Among {
                but: &own,
                only_firm: true,
                ..Among::default()
            };
            corners.iter().any(|corner| {
                let at = Place::at(Way::of(of.stands.point(corner.three())));
                bodies.space().nearest(at, HOLDS, &among).is_some()
            })
        })
    }

    /// How much of the bit `id` is still seen, 0 to 1, as it goes for good.
    pub fn lies3(&self, id: EntityId) -> f32 {
        let mut at = Some(id);
        let mut left = None;
        while let Some(now) = at.filter(|_| left.is_none()) {
            left = self.lying.get(&now).copied();
            at = self.get(now).and_then(|e| e.parent());
        }
        left.map_or(1.0, |left| (left / FADES).clamp(0.0, 1.0))
    }
}

/// `bit`, a hair smaller about its middle.
fn drawn_in(mut bit: Bit) -> Bit {
    for corner in bit.pieces.iter_mut().flat_map(|p| &mut p.corners) {
        *corner += (bit.middle - *corner) * LOOSE;
    }
    bit
}

/// `bits` in heaps that hold together.
fn heaps(bits: Vec<Bit>) -> Vec<Vec<Bit>> {
    let solids = |bit: &Bit| -> Vec<Sided> {
        let all = bit.pieces.iter();
        all.filter_map(|p| Sided::wrapped(&p.corners).ok())
            .collect()
    };
    let mut left: Vec<(Bit, Vec<Sided>)> = (bits.into_iter())
        .map(|bit| {
            let solids = solids(&bit);
            (bit, solids)
        })
        .collect();
    let mut found = Vec::new();
    while let Some(first) = left.pop() {
        let mut heap = vec![first];
        let mut n = 0;
        while n < heap.len() {
            let mut at = 0;
            while at < left.len() {
                let (a, b) = (&heap[n].1, &left[at].1);
                let touch = |a: &Sided| b.iter().any(|b| physics3d::breaking::touch(a, b));
                if a.iter().any(touch) {
                    heap.push(left.swap_remove(at));
                } else {
                    at += 1;
                }
            }
            n += 1;
        }
        found.push(heap.into_iter().map(|(bit, _)| bit).collect());
    }
    found
}

/// A solid of what breaks, told from its body's place.
struct Solid {
    shape: Arc<dyn Convex>,
    at: Way,
    turn: Turn,
}

impl Solid {
    fn of(part: Part) -> Self {
        let shape: Arc<dyn Convex> = match part.shape {
            Shape::Other(other) => other,
            own => Arc::new(own),
        };
        Self {
            shape,
            at: part.at,
            turn: part.turn,
        }
    }

    fn whole(&self, of: usize) -> Whole<'_> {
        Whole {
            solid: self.shape.as_ref(),
            at: self.at,
            turn: self.turn,
            of,
        }
    }
}

impl Breaking {
    /// Its solids, each with its tag.
    fn solids(&self) -> Vec<(usize, Solid)> {
        if self.from.iter().any(|from| from.broken().is_some()) {
            return self.solids_left();
        }
        let (parts, of) = Bodies3::parts_to_break(&self.from, AS_IT_LOOKS);
        let each = parts.into_iter().zip(of);
        each.map(|(part, n)| (n as usize, Solid::of(part)))
            .collect()
    }

    /// The same, some of its parts being bits already.
    fn solids_left(&self) -> Vec<(usize, Solid)> {
        let mut found = Vec::new();
        for (tag, (n, cell)) in self.tags.iter().enumerate() {
            let from = &self.from[*n];
            let Some(cell) = from.broken().and_then(|b| b.cells.get(*cell)) else {
                let (parts, _) = Bodies3::parts_to_break(std::slice::from_ref(from), AS_IT_LOOKS);
                found.extend(parts.into_iter().map(|part| (tag, Solid::of(part))));
                continue;
            };
            let place = from.stands();
            for corners in &cell.solids {
                let corners = corners.iter().map(|p| Way::of(place.point(*p)));
                if let Ok(solid) = Sided::wrapped(&corners.collect::<Vec<_>>()) {
                    let solid = Solid {
                        shape: Arc::new(solid),
                        at: Way::ZERO,
                        turn: Turn::NONE,
                    };
                    found.push((tag, solid));
                }
            }
        }
        found
    }

    /// The bits it's already in, for one that was hit before.
    fn cells(&self) -> Vec<Bit> {
        let mut found = Vec::new();
        for (tag, (n, cell)) in self.tags.iter().enumerate() {
            let from = &self.from[*n];
            let Some(cell) = from.broken().and_then(|b| b.cells.get(*cell)) else {
                return Vec::new();
            };
            let place = from.stands();
            let out = |p: &V3| Way::of(place.point(*p));
            let mut pieces = Vec::new();
            let (mut room, mut middle) = (0.0, Way::ZERO);
            for corners in &cell.solids {
                let corners: Vec<Way> = corners.iter().map(out).collect();
                let Ok(solid) = Sided::wrapped(&corners) else {
                    continue;
                };
                let bulk = solid.bulk();
                room += bulk.size;
                middle += bulk.middle * bulk.size;
                pieces.push(Piece {
                    of: tag,
                    corners,
                    room: bulk.size,
                });
            }
            if room > 0.0 {
                found.push(Bit {
                    // Those it has already are its own.
                    cuts: Vec::new(),
                    middle: middle * (1.0 / room),
                    room,
                    pieces,
                });
            }
        }
        found
    }

    /// What `bits` leave each of its parts with, in that part's own ways.
    fn left(&self, bits: &[Bit]) -> Left {
        let mut left: Left = Vec::new();
        for bit in bits {
            let of: BTreeSet<usize> = bit.pieces.iter().map(|p| p.of).collect();
            for tag in of {
                let Some((n, was)) = self.tags.get(tag).copied() else {
                    continue;
                };
                let from = &self.from[n];
                let place = from.stands();
                let pieces = bit.pieces.iter().filter(|p| p.of == tag);
                let own = |p: &Way| place.into_own(p.three());
                let mut cuts: Vec<(V3, f32)> = (bit.cuts.iter())
                    .map(|cut| {
                        let far = cut.far - cut.out.dot(Way::of(place.at));
                        let size = place.size.max(f32::EPSILON);
                        (place.turn.back(cut.out.three()), far / size)
                    })
                    .collect();
                // It was cut before too.
                if let Some(was) = from.broken().and_then(|b| b.cells.get(was)) {
                    cuts.extend(&was.cuts);
                }
                let cell = Cell3 {
                    solids: pieces
                        .map(|p| p.corners.iter().map(own).collect())
                        .collect(),
                    cuts,
                };
                match left.iter_mut().find(|(of, _)| *of == n) {
                    Some((_, cells)) => cells.push(cell),
                    None => left.push((n, vec![cell])),
                }
            }
        }
        left
    }
}

#[cfg(test)]
#[path = "breaking3_tests.rs"]
mod tests;
