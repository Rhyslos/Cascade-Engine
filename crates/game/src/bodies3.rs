//! Bodies in a 3D level: before each tick's step the 3D physics is told what
//! was added, changed and moved, and after it the level is told where
//! everything went (`crates/physics3d` works it all out).
//!
//! What has a Body falls, or is moved or still as it's set, made of its own
//! shape and those of what's in it that have a Collider. Any other shape with
//! a Collider stands still. A Character is moved by its own rules
//! (`character3.rs`), and stands in among the rest as a pill.

use crate::areas3::Area3;
use crate::bodies::Happened;
use crate::body::Moves;
use crate::broken3::Broken3;
use crate::character3::{Came, Finds, Steps};
use crate::hills::Ground3;
use crate::in3d::{In3d, Is3, Place3, Shape3, Shell3, Turn3};
use crate::joints3::KnownJoint3;
use crate::kinds::Kind;
use crate::model_is::ModelIs;
use crate::solid3::{Body3, Collider3, Going3};
use crate::world::{EntityId, World};
use physics3d::asking::Among;
use physics3d::body::{Body, Hollow, Key, Kind as Goes, Part, Surface};
use physics3d::maths::{M3, Place, Turn, V3, v3};
use physics3d::shapes::{Shape, Unfit};
use physics3d::solids::{Barrel, Egg, Sided};
use physics3d::space::{Settings, Space, State};
use physics3d::walker::{Goes as Moves3, On, Stands, Walker, upright};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The first number of what has no Body: those that have are numbered from 1,
/// so what falls goes before what it falls on.
const FIRM: Key = 1 << 48;

/// The 3D physics of a level, if it's needed: never copied with the world, but
/// made anew.
#[derive(Debug, Default)]
pub(crate) struct Lent3(Option<Box<Bodies3>>);

impl Clone for Lent3 {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl Lent3 {
    /// Whether it's there.
    #[cfg(test)]
    pub(crate) fn is_there(&self) -> bool {
        self.0.is_some()
    }

    /// Has it be told everything again.
    pub(crate) fn tell_again(&mut self) {
        if let Some(bodies) = self.0.as_deref_mut() {
            bodies.tell_again();
        }
    }

    /// The physics, if it's there.
    pub(crate) fn get(&self) -> Option<&Bodies3> {
        self.0.as_deref()
    }

    /// The entity in `slot` changed in some way.
    pub(crate) fn mark(&mut self, slot: u32) {
        if let Some(bodies) = &mut self.0 {
            bodies.changed.insert(slot);
        }
    }
}

/// What something's solid as.
#[derive(Debug, Clone)]
enum As3 {
    Shape(Box<Shape3>),
    /// A model's own triangles.
    Model(Arc<Shell3>),
    /// Up to so many solids round a model.
    Cut(Arc<Shell3>, u8),
    /// What's left of a broken one.
    Bit(Arc<Broken3>),
    /// Ground of hills, and what each of its earths is like to touch.
    Hills(Box<Ground3>, Vec<Collider3>),
}

impl PartialEq for As3 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Shape(a), Self::Shape(b)) => a == b,
            (Self::Model(a), Self::Model(b)) => Arc::ptr_eq(a, b),
            (Self::Cut(a, into_a), Self::Cut(b, into_b)) => Arc::ptr_eq(a, b) && into_a == into_b,
            (Self::Hills(a, of_a), Self::Hills(b, of_b)) => a.is_same(b) && of_a == of_b,
            (Self::Bit(a), Self::Bit(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// What one part of a body is made from: whose shape, how big, and where it is
/// from the body's place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct From3 {
    pub(crate) whose: EntityId,
    is: As3,
    by: f32,
    at: [f32; 3],
    turn: Turn3,
    collider: Collider3,
}

/// Whether a body's made from the same as it was.
fn is_from_alike(was: &[From3], now: &[From3]) -> bool {
    let is_same = |(a, b): (&From3, &From3)| {
        (a.whose, a.by, &a.collider) == (b.whose, b.by, &b.collider)
            && is_near((a.at, &a.turn), (b.at, &b.turn))
            && a.is == b.is
    };
    was.len() == now.len() && was.iter().zip(now).all(is_same)
}

impl From3 {
    /// The bits it's of, for one that's broken.
    pub(crate) fn broken(&self) -> Option<&Broken3> {
        match &self.is {
            As3::Bit(bit) => Some(bit),
            _ => None,
        }
    }

    /// Where it stands from its body's place.
    pub(crate) fn stands(&self) -> Place3 {
        Place3 {
            at: self.at,
            turn: self.turn,
            size: self.by,
        }
    }
}

/// An area as the physics was last told of it, where, and what it stands on.
type Told3 = (Area3, Place3, Option<Key>);

/// An entity's body as the physics knows it.
#[derive(Debug, Clone)]
struct Known3 {
    key: Key,
    body: Body,
    from: Vec<From3>,
    /// Which of those each of its parts is of.
    of: Vec<u32>,
    /// Where it was as last told or written.
    placed: Place3,
    /// It's moved by its own rules.
    walks: Option<Walks3>,
}

/// A character as the physics knows it.
#[derive(Debug, Clone)]
struct Walks3 {
    walker: Walker,
    /// The same, crouching.
    low: Walker,
    /// It crouches.
    is_low: bool,
    /// What the walkers are made from: how high, wide, steep and high a step,
    /// its weight and how much it pushes, how high it is crouching, and whether
    /// it stands firm.
    from: [f32; 8],
    /// The layers it's on, and its tags as the physics has them.
    meets: (u32, u128),
    /// What it stands on.
    on: Option<On>,
    /// For how many ticks it's been squeezed.
    squeezed: u8,
    /// What it passes through until it's clear of it, having been crushed by it.
    through: Vec<Key>,
}

impl Walks3 {
    fn stands(&mut self, up: V3) {
        self.walker.stands(up);
        self.low.stands(up);
    }

    fn now(&self) -> &Walker {
        if self.is_low { &self.low } else { &self.walker }
    }
}

/// For how many ticks a character's squeezed before it's crushed.
const CRUSHES: u8 = 3;
/// What code moves got where it was asked if it's no farther off than this, in
/// metres and radians.
const ARRIVED: f32 = 0.001;
/// What loose things push it with slower than this, in metres a second, it
/// holds on its feet.
const HOLDS: f32 = 0.3;
/// How quickly one that stands any way tips to where up is, in radians a second.
const TIPS: f32 = 6.0;
/// Pulled less hard than this, there's no down.
const NO_PULL: f32 = 0.05;

/// The 3D physics of a level, and which entity is which body.
#[derive(Debug, Clone)]
pub(crate) struct Bodies3 {
    space: Space,
    known: BTreeMap<EntityId, Known3>,
    names: BTreeMap<Key, EntityId>,
    /// Whose body what's in each slot is part of.
    part_of: BTreeMap<u32, EntityId>,
    /// The areas it knows, by their entities' slots, each as it was then and
    /// where it stood.
    areas: BTreeMap<u32, Told3>,
    /// The areas on something with a body, and on which: they go along.
    aboard: BTreeMap<EntityId, EntityId>,
    /// The slots changed since the last step.
    changed: BTreeSet<u32>,
    /// The joints it knows, and those that what's in each slot has to do with.
    pub(crate) joints: BTreeMap<EntityId, KnownJoint3>,
    pub(crate) watching: BTreeMap<u32, BTreeSet<EntityId>>,
    /// What's held to a place for now, or by someone.
    pub(crate) pulled: BTreeSet<EntityId>,
    /// Those that go through something: what the physics knows of it.
    pub(crate) apart: BTreeSet<EntityId>,
    /// Each tag some collider never meets, a bit each.
    tags: BTreeMap<String, u128>,
    /// What game code holds still.
    frozen: BTreeSet<EntityId>,
    /// What code moves that can be held up, and whether it is.
    strong: BTreeMap<EntityId, bool>,
    /// The game was held still as it last stepped.
    held: bool,
    /// Everything's to be looked at: it's new.
    fresh: bool,
    next_loose: Key,
    next_firm: Key,
    /// What characters met since the last step.
    told: Vec<Happened>,
    /// For how many more ticks it's kept only because it was asked something.
    asked: u8,
}

/// How many ticks it's kept after it's asked something, with nothing in it that
/// moves.
const KEPT_ASKED: u8 = 120;

fn v(of: [f32; 3]) -> V3 {
    V3::of(of)
}

/// How `turn` is in the physics, and back.
pub(crate) fn turn_of(turn: &Turn3) -> Turn {
    Turn::to_ways(turn.0.map(v))
}

fn turned(turn: Turn) -> Turn3 {
    let M3 { ways } = turn.table();
    Turn3(ways.map(V3::three))
}

/// The solids a shape is made of, `by` times its size: each and where its
/// middle is from the shape's place.
fn solids_of(own: &Shape3, by: f32) -> Result<Vec<(Shape, V3)>, Unfit> {
    let (is, size) = (own.is, own.size);
    let edge = own.edges() * by;
    // Never so thin that nothing can lie on it.
    let [w, h, d] = size.map(|s| (s * by).max(0.01));
    let up = v3(0.0, 0.5 * h, 0.0);
    let one = |shape: Shape, at: V3| Ok(vec![(shape, at)]);
    match is {
        Is3::Box => {
            let half = v3(w, h, d) * 0.5;
            let rounded = edge.min(half.x).min(half.y).min(half.z);
            one(Shape::Box { half, rounded }, up)
        }
        Is3::Pill if w == d && h > w => {
            let round = 0.5 * w;
            let half = 0.5 * h - round;
            one(Shape::Pill { half, round }, up)
        }
        Is3::Drawn => {
            let pieces = own.pieces().unwrap_or_default();
            pieces
                .iter()
                .map(|piece| raised(piece, [w, h, d]))
                .collect()
        }
        Is3::Block => {
            let solids = crate::blocks3::solids(own, by);
            let one = |corners: Vec<V3>| {
                // Told from its own middle, as others are.
                let count = corners.len().max(1) as f32;
                let sum = corners.iter().fold(V3::ZERO, |sum, at| sum + *at);
                let middle = sum * (1.0 / count);
                let own: Vec<V3> = corners.iter().map(|at| *at - middle).collect();
                Ok((Shape::Other(Arc::new(Sided::wrapped(&own)?)), middle))
            };
            solids.into_iter().map(one).collect()
        }
        Is3::Ball if w == h && h == d => one(Shape::ball(0.5 * w), up),
        Is3::Ball => one(Shape::Other(Arc::new(Egg::new(v3(w, h, d) * 0.5)?)), up),
        Is3::Cylinder | Is3::Pill if w == d => {
            let barrel = Barrel::new(0.5 * h, 0.5 * w)?.rounded(edge);
            one(Shape::Other(Arc::new(barrel)), up)
        }
        Is3::Cylinder | Is3::Pill => {
            // One squashed, with rounded edges, is wrapped round its own corners,
            // unless it's too thin for that.
            let made = own.own_triangles().unwrap_or_default();
            let corners = made.corners.iter().map(|(at, _)| v(*at) * by);
            if let Ok(solid) = Sided::wrapped(&corners.collect::<Vec<_>>()) {
                return one(Shape::Other(Arc::new(solid)), V3::ZERO);
            }
            const ROUND: u16 = 24;
            let mut corners = Vec::new();
            for high in [0.0, h] {
                for n in 0..ROUND {
                    let turn = std::f64::consts::TAU * f64::from(n) / f64::from(ROUND);
                    let (s, c) = physics::maths::sine_and_cosine(turn);
                    corners.push(v3(0.5 * w * c as f32, high, 0.5 * d * s as f32));
                }
            }
            let mut sides: Vec<Vec<u16>> =
                vec![(0..ROUND).collect(), (ROUND..2 * ROUND).rev().collect()];
            for n in 0..ROUND {
                let next = (n + 1) % ROUND;
                sides.push(vec![n, n + ROUND, next + ROUND, next]);
            }
            one(
                Shape::Other(Arc::new(Sided::new(corners, sides)?)),
                V3::ZERO,
            )
        }
        Is3::Ramp => {
            let (w, d) = (0.5 * w, 0.5 * d);
            let corners = vec![
                v3(-w, 0.0, -d),
                v3(w, 0.0, -d),
                v3(w, 0.0, d),
                v3(-w, 0.0, d),
                v3(-w, h, d),
                v3(w, h, d),
            ];
            let sides = vec![
                vec![0, 1, 2, 3],
                vec![0, 4, 5, 1],
                vec![3, 2, 5, 4],
                vec![0, 3, 4],
                vec![1, 5, 2],
            ];
            one(
                Shape::Other(Arc::new(Sided::new(corners, sides)?)),
                V3::ZERO,
            )
        }
        Is3::Stairs => {
            // Each step whole from the ground up, so nothing falls between.
            let steps = crate::in3d::STEPS as f32;
            Ok((0..crate::in3d::STEPS)
                .map(|n| {
                    let high = h * (n + 1) as f32 / steps;
                    let deep = d / steps;
                    let along = (n as f32 + 0.5) * deep - 0.5 * d;
                    (Shape::a_box(w, high, deep), v3(0.0, 0.5 * high, along))
                })
                .collect())
        }
    }
}

/// The piece `which` of `ground`, `by` times its size, `earths` being what each
/// it's made of is like to touch.
fn hills(ground: &Ground3, earths: &[Collider3], which: usize, by: f32) -> Shape {
    let surfaces = earths.iter().map(surface_of).collect();
    Shape::from(ground.solid(which, by, surfaces))
}

/// Every piece of `ground` in turn, a wide one's worked out on all cores: a level
/// would be long in beginning.
fn all_hills(ground: &Ground3, earths: &[Collider3], by: f32) -> Vec<(Shape, V3)> {
    /// Fewer than these are quicker done by one.
    const FEW: usize = 32;
    let all: Vec<usize> = (0..ground.count()).collect();
    let one = |n: &usize| (hills(ground, earths, *n, by), V3::ZERO);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    if all.len() < FEW || cores < 2 {
        return all.iter().map(one).collect();
    }
    std::thread::scope(|scope| {
        let shares = all.chunks(all.len().div_ceil(cores));
        let shares: Vec<_> = shares
            .map(|share| {
                let work = move || share.iter().map(one).collect::<Vec<_>>();
                (share, scope.spawn(work))
            })
            .collect();
        // One that failed fails here, as it would have by itself.
        let done = shares.into_iter().flat_map(|(share, work)| {
            let again = |_| share.iter().map(one).collect();
            work.join().unwrap_or_else(again)
        });
        done.collect()
    })
}

/// What `collider` is like to touch, but for what it carries along.
fn surface_of(collider: &Collider3) -> Surface {
    Surface {
        grip: collider.grip,
        bounce: collider.bounce,
        rolls: collider.rolls,
        along: v(collider.along),
        wins: collider.wins,
    }
}

/// `own`, `by` times its size.
fn sized(own: &Arc<Sided>, by: f32) -> Option<Arc<Sided>> {
    match by {
        1.0 => Some(Arc::clone(own)),
        by => own.sized(by).ok().map(Arc::new),
    }
}

/// A piece of a drawn shape that's `size` big, as high as that says.
fn raised(piece: &[[f32; 2]], [w, h, d]: [f32; 3]) -> Result<(Shape, V3), Unfit> {
    let count = piece.len() as u16;
    let at = |up: f32| move |[x, z]: &[f32; 2]| v3(x * w, up, z * d);
    let mut corners: Vec<V3> = piece.iter().map(at(0.0)).collect();
    corners.extend(piece.iter().map(at(h)));
    let mut sides: Vec<Vec<u16>> = vec![(0..count).collect(), (count..2 * count).rev().collect()];
    for n in 0..count {
        let next = (n + 1) % count;
        sides.push(vec![n, n + count, next + count, next]);
    }
    let solid = Sided::new(corners, sides)?;
    Ok((Shape::Other(Arc::new(solid)), V3::ZERO))
}

/// `body`'s settings as the physics has them, standing at `place`.
fn made_body(body: Option<&Body3>, place: &Place3) -> Body {
    let stands = Body {
        kind: Goes::Still,
        place: Place::at(v(place.at)),
        turn: turn_of(&place.turn),
        ..Body::default()
    };
    let Some(body) = body else {
        return stands;
    };
    let going = body.going.unwrap_or(Going3 {
        moving: body.sets_off,
        ..Going3::default()
    });
    Body {
        kind: match body.moves {
            Moves::Falls => Goes::Falls,
            Moves::ByHand => Goes::Moved,
            Moves::Still => Goes::Still,
        },
        moving: v(going.moving),
        spinning: v(going.spinning),
        weight: body.weight,
        strength: (body.strength.filter(|_| body.moves == Moves::ByHand))
            .map(|holds_up| holds_up * GRAVITY3[1].abs()),
        gravity: body.gravity,
        slows: body.slows,
        spin_slows: body.spin_slows,
        locks: body.locks,
        turn_locks: body.turn_locks,
        fast: body.fast,
        push: v(body.push),
        twist: v(body.twist),
        middle: body.middle.map(|m| v(m) * place.size),
        sleeps: !body.wakeful,
        held: going.frozen,
        ..stands
    }
}

/// Whether two bodies are set alike, wherever they are and however they go.
fn is_alike(a: &Body, b: &Body) -> bool {
    let bare = |body: &Body| Body {
        place: Place::default(),
        turn: Turn::NONE,
        moving: V3::ZERO,
        spinning: V3::ZERO,
        held: false,
        hollows: Vec::new(),
        ..body.clone()
    };
    let hollows = a.hollows.iter().zip(&b.hollows);
    let near = |(a, b): (&Hollow, &Hollow)| {
        a.shape == b.shape
            && is_near(
                (a.at.three(), &turned(a.turn)),
                (b.at.three(), &turned(b.turn)),
            )
    };
    bare(a) == bare(b) && a.hollows.len() == b.hollows.len() && hollows.into_iter().all(near)
}

/// Whether two places are one, but for how numbers are rounded as what they're
/// in goes about.
fn is_near((a, turn_a): ([f32; 3], &Turn3), (b, turn_b): ([f32; 3], &Turn3)) -> bool {
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-4);
    near(a, b) && turn_a.0.iter().zip(turn_b.0).all(|(a, b)| near(*a, b))
}

/// How many solids the model of `collider`, that `is` so, is cut into at most,
/// by whether it falls: none for one that's solid as it looks, which only what stands still
/// or is moved by code can be.
fn cut_into(collider: &Collider3, is: &ModelIs, falls: bool) -> Option<u8> {
    match collider.pieces.or(is.pieces).unwrap_or(0) {
        0 => falls.then_some(1),
        most => Some(most),
    }
}

impl World {
    /// Whether the collider of `id` falls: its own Body does, or that of what
    /// it's in.
    pub fn collider_falls3(&self, id: EntityId) -> bool {
        let owner = self.in3d(Bodies3::owner(self, id));
        let body = owner.and_then(|is| is.body.as_ref());
        body.is_some_and(|b| b.moves == Moves::Falls)
    }

    /// How many solids the model of `id` is cut into at most, if it's solid and
    /// not as it looks.
    pub fn cut_into3(&self, id: EntityId) -> Option<u8> {
        let is = self.in3d(id)?;
        let (None, Some(_), Some(collider)) = (&is.shape, &is.model, &is.collider) else {
            return None;
        };
        let known = self.shells.get(&is.model.as_ref()?.file);
        let nothing = ModelIs::default();
        let own = known.map_or(&nothing, |k| &k.is);
        cut_into(collider, own, self.collider_falls3(id))
    }

    /// Has every model that's solid be so as its card says, worked out on every core
    /// and waited for: before a level's first tick, which would do it one by one.
    pub fn ready_solids3(&self) {
        let mut all: Vec<(&Arc<Shell3>, Option<u8>)> = Vec::new();
        for id in self.having(Kind::Collider3) {
            let is = self.in3d(id);
            let is_solid = is.is_some_and(|is| is.shape.is_none() && is.collider.is_some());
            let Some(shell) = self.shell(id).filter(|_| is_solid) else {
                continue;
            };
            let most = self.cut_into3(id);
            if !all.iter().any(|(s, m)| Arc::ptr_eq(s, shell) && *m == most) {
                all.push((shell, most));
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            use std::sync::atomic::Ordering::Relaxed;
            while let Some((shell, most)) = all.get(next.fetch_add(1, Relaxed)) {
                match most {
                    Some(most) => drop(shell.cut(*most)),
                    None => drop(shell.ground()),
                }
            }
        };
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::scope(|scope| {
            let beside = (1..cores.min(all.len())).map(|_| scope.spawn(work));
            let beside: Vec<_> = beside.collect();
            work();
            // One that failed is tried again as it's met.
            beside.into_iter().for_each(|one| drop(one.join()));
        });
    }
}

impl Bodies3 {
    fn new(gravity: V3) -> Self {
        Self {
            space: Space::new(Settings {
                gravity,
                ..Settings::default()
            }),
            known: BTreeMap::new(),
            names: BTreeMap::new(),
            part_of: BTreeMap::new(),
            areas: BTreeMap::new(),
            aboard: BTreeMap::new(),
            changed: BTreeSet::new(),
            joints: BTreeMap::new(),
            watching: BTreeMap::new(),
            pulled: BTreeSet::new(),
            apart: BTreeSet::new(),
            tags: BTreeMap::new(),
            frozen: BTreeSet::new(),
            strong: BTreeMap::new(),
            held: false,
            fresh: true,
            next_loose: 1,
            next_firm: FIRM,
            told: Vec::new(),
            asked: 0,
        }
    }

    /// Whose body `id`'s collider is part of: the nearest with a Body, itself
    /// or what it's in, or itself.
    pub(crate) fn owner(world: &World, id: EntityId) -> EntityId {
        let mut at = Some(id);
        while let Some(now) = at {
            let is_one = |is: &In3d| is.body.is_some() || is.character.is_some();
            if world.in3d(now).is_some_and(is_one) {
                return now;
            }
            at = world.get(now).and_then(|e| e.parent());
        }
        id
    }

    /// `id` and all that's in it.
    pub(crate) fn branch(world: &World, id: EntityId) -> Vec<EntityId> {
        let mut found = vec![id];
        let mut next = 0;
        while let Some(at) = found.get(next).copied() {
            next += 1;
            found.extend(world.get(at).map(|e| e.children()).unwrap_or_default());
        }
        found
    }

    /// What `owner`'s body, standing at `place`, is made from.
    pub(crate) fn made_from(world: &World, owner: EntityId, place: &Place3) -> Vec<From3> {
        let body = world.in3d(owner).and_then(|is| is.body.as_ref());
        let has_body = body.is_some();
        let falls = body.is_some_and(|b| b.moves == Moves::Falls);
        let of = if has_body {
            Self::branch(world, owner)
        } else {
            vec![owner]
        };
        let straight = Place3 {
            size: 1.0,
            ..*place
        };
        of.into_iter()
            .filter(|id| Self::owner(world, *id) == owner && !world.hidden(*id))
            .filter_map(|id| {
                let (is, stands) = world.in3d(id).zip(world.place3(id))?;
                let collider = is.collider.as_ref().filter(|c| !c.off)?;
                if world.is_fastened3(id) {
                    return None;
                }
                let own = straight.inside(&stands);
                if let Some(limb) = &is.limb {
                    let shape = Shape3 {
                        is: limb.is,
                        size: limb.size,
                        colour: [0.0; 3],
                        ..Shape3::default()
                    };
                    return Some(From3 {
                        whose: id,
                        is: As3::Shape(Box::new(shape)),
                        by: stands.size,
                        at: own.point(limb.at),
                        turn: own.turn,
                        collider: collider.clone(),
                    });
                }
                let is = match &is.shape {
                    _ if is.broken.is_some() => As3::Bit(is.broken.clone()?),
                    Some(shape) => {
                        // Its look makes no difference to how solid it is.
                        let bare = Shape3 {
                            colour: [0.0; 3],
                            material: String::new(),
                            no_shadow: false,
                            ..shape.clone()
                        };
                        As3::Shape(Box::new(bare))
                    }
                    // Ground stands still, whatever its body's told.
                    None if is.ground.is_some() => {
                        let ground = is.ground.as_deref().filter(|_| !has_body)?;
                        let earths = ground.earths.iter().map(|earth| {
                            let mut own = collider.clone();
                            if !earth.material.is_empty() {
                                own.material.clone_from(&earth.material);
                            }
                            world.materials.felt3(&own, "")
                        });
                        As3::Hills(Box::new(ground.clone()), earths.collect())
                    }
                    // So does what lies along a line.
                    None if is.line.is_some() => {
                        let line = is.line.as_deref().filter(|_| !has_body)?;
                        As3::Model(line.laid().solid.clone()?)
                    }
                    None => {
                        let known = world.known3(id)?;
                        let shell = known.shell.clone();
                        match cut_into(collider, &known.is, falls) {
                            Some(most) => As3::Cut(shell, most),
                            None => As3::Model(shell),
                        }
                    }
                };
                let worn = world.worn3(id).unwrap_or_default();
                Some(From3 {
                    whose: id,
                    is,
                    by: stands.size,
                    at: own.at,
                    turn: own.turn,
                    collider: world.materials.felt3(collider, worn),
                })
            })
            .collect()
    }

    /// The rooms in `owner`'s body, standing at `place`, that keep water out:
    /// its tanks.
    fn hollows_of(world: &World, owner: EntityId, place: &Place3) -> Vec<Hollow> {
        let is_body = |is: &In3d| is.body.is_some();
        if !world.in3d(owner).is_some_and(is_body) || !world.has_any(Kind::Area3) {
            return Vec::new();
        }
        let straight = Place3 {
            size: 1.0,
            ..*place
        };
        let aboard = Self::branch(world, owner).into_iter();
        aboard
            .filter(|id| Self::owner(world, *id) == owner && !world.hidden(*id))
            .filter_map(|id| {
                let area = world.in3d(id)?.area.as_deref()?;
                let own = straight.inside(&world.place3(id)?);
                let tank = area.tank(&own)?;
                Some(Hollow {
                    shape: Shape::a_box(2.0 * tank.half.x, 2.0 * tank.half.y, 2.0 * tank.half.z),
                    at: tank.middle.near(),
                    turn: tank.turn,
                })
            })
            .collect()
    }

    /// The same, to be broken: a model solid as it looks is up to `most` solids,
    /// and ground none.
    pub(crate) fn parts_to_break(from: &[From3], most: u8) -> (Vec<Part>, Vec<u32>) {
        let mut from = from.to_vec();
        for one in &mut from {
            match &one.is {
                As3::Model(model) => one.is = As3::Cut(Arc::clone(model), most),
                As3::Hills(..) => return (Vec::new(), Vec::new()),
                _ => {}
            }
        }
        Self::parts_of(&from)
    }

    /// Has the models among `from` that may break cut into solids beside the game:
    /// done as one breaks, a big one would hold it up.
    fn ready_to_break(world: &World, from: &[From3]) {
        for from in from {
            if let As3::Model(model) = &from.is
                && world.may_break3(from.whose)
            {
                model.cut_soon(crate::breaking3::AS_IT_LOOKS);
            }
        }
    }

    /// The parts made of `from`, and which of them each is of: those that can't
    /// be are left out.
    fn parts_of(from: &[From3]) -> (Vec<Part>, Vec<u32>) {
        let mut parts = Vec::with_capacity(from.len());
        let mut of = Vec::with_capacity(from.len());
        for (n, from) in from.iter().enumerate() {
            let turn = turn_of(&from.turn);
            let solids = match &from.is {
                As3::Hills(ground, earths) => all_hills(ground, earths, from.by),
                As3::Shape(own) => solids_of(own, from.by).unwrap_or_default(),
                As3::Bit(bit) => {
                    let sized = bit.wrapped().iter().filter_map(|own| sized(own, from.by));
                    sized.map(|own| (Shape::Other(own), V3::ZERO)).collect()
                }
                As3::Cut(model, most) => {
                    let cut = model.cut(*most);
                    let cut = cut.0.iter().filter_map(|own| sized(own, from.by));
                    cut.map(|own| (Shape::Other(own), V3::ZERO)).collect()
                }
                As3::Model(model) => {
                    let ground = model.ground().map(|ground| match from.by {
                        1.0 => Arc::clone(ground),
                        by => Arc::new(ground.sized(by)),
                    });
                    ground
                        .map(|g| (Shape::Ground(g), V3::ZERO))
                        .into_iter()
                        .collect()
                }
            };
            for (solid, at) in solids {
                let mut part = Part::new(solid);
                part.at = v(from.at) + turn.turn(at);
                part.turn = turn;
                part.surface = Surface {
                    along: turn.turn(v(from.collider.along)),
                    ..surface_of(&from.collider)
                };
                part.layers = u32::from(from.collider.layers);
                part.weight = from.collider.heavy;
                parts.push(part);
                of.push(n as u32);
            }
        }
        (parts, of)
    }

    /// What a body born as `was` is called: as it was, if that's free, or the
    /// next, 0 being one never born.
    fn born(&mut self, was: Key) -> Key {
        let taken = was == 0 || was >= FIRM || self.names.contains_key(&was);
        let key = if taken { self.next_loose } else { was };
        self.next_loose = self.next_loose.max(key + 1);
        key
    }

    /// The tags `tags`, a bit each: only those some collider never meets.
    fn tag_bits<'a>(&self, tags: impl Iterator<Item = &'a String>) -> u128 {
        let bits = tags.filter_map(|tag| self.tags.get(tag));
        bits.fold(0, |all, bit| all | bit)
    }

    /// Gives every tag the collider of `id` never meets a bit, up to 128 of
    /// them: whether there's a new one.
    fn learn_tags(&mut self, world: &World, id: EntityId) -> bool {
        let collider = world.in3d(id).and_then(|is| is.collider.as_ref());
        let mut learnt = false;
        for tag in collider.iter().flat_map(|c| &c.never) {
            let next = self.tags.len();
            if next < 128 && !self.tags.contains_key(tag) {
                self.tags.insert(tag.clone(), 1 << next);
                learnt = true;
            }
        }
        learnt
    }

    /// Holds still what doesn't run while the game is held, and what game code
    /// holds, and lets it go after.
    fn hold(&mut self, world: &World) {
        let is_frozen = |id: EntityId| {
            let body = world.in3d(id).and_then(|is| is.body.as_ref());
            body.and_then(|b| b.going).is_some_and(|g| g.frozen)
        };
        let all = world.held != self.held || world.held;
        self.held = world.held;
        let loose = |known: &Known3| known.body.kind == Goes::Falls && known.walks.is_none();
        if all {
            for (id, known) in self.known.iter().filter(|(_, k)| loose(k)) {
                let held = is_frozen(*id) || !world.runs(*id);
                self.space.hold(known.key, held);
            }
        } else {
            for id in &self.frozen {
                if let Some(known) = self.known.get(id).filter(|k| loose(k)) {
                    self.space.hold(known.key, is_frozen(*id));
                }
            }
        }
        self.frozen.retain(|id| is_frozen(*id));
    }

    /// Takes `owner`'s body out, if it's in.
    fn forget(&mut self, owner: EntityId) {
        let Some(known) = self.known.remove(&owner) else {
            return;
        };
        self.space.remove(known.key);
        self.strong.remove(&owner);
        self.names.remove(&known.key);
        self.part_of.remove(&(owner.slot() as u32));
        for from in known.from {
            self.part_of.remove(&(from.whose.slot() as u32));
        }
    }

    /// Tells the physics of what's changed since it was last told.
    fn follow(&mut self, world: &mut World) {
        let fresh = self.fresh;
        let slots = self.follow_bodies(world);
        self.follow_apart(world);
        if world.has_any(Kind::Joint) || !self.joints.is_empty() {
            self.follow_joints(world, (!fresh).then_some(&slots));
        }
    }

    /// The same of its bodies alone: the slots of what changed.
    fn follow_bodies(&mut self, world: &World) -> BTreeSet<u32> {
        let mut owners: BTreeSet<EntityId> = BTreeSet::new();
        let mut slots = std::mem::take(&mut self.changed);
        let mut fresh = std::mem::take(&mut self.fresh);
        if fresh {
            // The numbers saved bodies were born with are theirs.
            for id in world.having(Kind::Body3) {
                let body = world.in3d(id).and_then(|is| is.body.as_ref());
                let born = body.and_then(|b| b.going).map_or(0, |g| g.born);
                if born < FIRM {
                    self.next_loose = self.next_loose.max(born + 1);
                }
            }
            for id in world.having(Kind::Collider3) {
                self.learn_tags(world, id);
            }
        } else {
            for slot in &slots {
                let id = world.at_slot(*slot as usize);
                // What it never meets is to be told of all that has that tag.
                fresh |= id.is_some_and(|id| self.learn_tags(world, id));
            }
        }
        if fresh {
            for kind in [Kind::Collider3, Kind::Body3, Kind::Character3, Kind::Area3] {
                let all = world.having(kind);
                slots.extend(all.into_iter().map(|id| id.slot() as u32));
            }
        }
        let mut areas: Vec<(u32, Option<EntityId>)> = Vec::new();
        for slot in slots.iter().copied() {
            // Whose it was, and whose it is.
            owners.extend(self.part_of.get(&slot));
            let Some(id) = world.at_slot(slot as usize) else {
                areas.push((slot, None));
                continue;
            };
            for id in Self::branch(world, id) {
                areas.push((id.slot() as u32, Some(id)));
                owners.extend(self.part_of.get(&(id.slot() as u32)));
                owners.insert(Self::owner(world, id));
            }
        }
        for owner in owners {
            self.tell(world, owner);
        }
        // Once what they stand on is there.
        areas.extend(self.aboard.keys().map(|id| (id.slot() as u32, Some(*id))));
        for (slot, id) in areas {
            self.tell_area(world, slot, id);
        }
        slots
    }

    /// Tells the physics of the area of `id`, in `slot`, as it is now.
    fn tell_area(&mut self, world: &World, slot: u32, id: Option<EntityId>) {
        let id = id.filter(|id| world.get(*id).is_some());
        self.aboard.retain(|is, _| is.slot() as u32 != slot);
        let now = id.filter(|id| !world.hidden(*id)).and_then(|id| {
            let area = world.in3d(id)?.area.as_deref()?.clone();
            let owner = Self::owner(world, id);
            let known = self.known.get(&owner);
            // On a character itself, it goes along as well.
            if owner != id || known.is_some() {
                self.aboard.insert(id, owner);
            }
            let on = known.filter(|k| k.walks.is_none());
            Some((area, world.place3(id)?, on.map(|k| k.key)))
        });
        if self.areas.get(&slot) == now.as_ref() {
            return;
        }
        let force = now.as_ref().and_then(|(area, place, on)| {
            let (middle, _) = area.room(place);
            let goes = |key: Key| self.space.speed_at(key, middle).unwrap_or(V3::ZERO);
            area.force(place, on.map(|key| (key, goes(key))))
        });
        match force {
            Some(force) => self.space.put_force(u64::from(slot), force),
            None => {
                self.space.take_force(u64::from(slot));
            }
        }
        match now {
            Some(now) => self.areas.insert(slot, now),
            None => self.areas.remove(&slot),
        };
    }

    /// Tells the physics how `owner`'s body is now.
    fn tell(&mut self, world: &World, owner: EntityId) {
        let is = world.in3d(owner).filter(|_| !world.hidden(owner));
        let Some((is, place)) = is.zip(world.place3(owner)) else {
            self.forget(owner);
            return;
        };
        if let Some(character) = &is.character {
            if character.going.is_some_and(|goes| goes.limp) {
                self.forget(owner);
                return;
            }
            self.tell_walker(world, is, owner, &place);
            return;
        }
        if self.known.get(&owner).is_some_and(|k| k.walks.is_some()) {
            self.forget(owner);
        }
        if is.body.as_ref().is_some_and(|b| b.off) || world.is_fastened3(owner) {
            self.forget(owner);
            return;
        }
        let from = Self::made_from(world, owner, &place);
        Self::ready_to_break(world, &from);
        let mut body = made_body(is.body.as_ref(), &place);
        if let Some(limb) = &is.limb {
            let keys = limb.never.iter().filter_map(|id| self.key_of(*id));
            body.never = keys.collect();
        }
        body.hollows = Self::hollows_of(world, owner, &place);
        let never = from.iter().flat_map(|f| &f.collider.never);
        body.never_tags = self.tag_bits(never);
        let whose = from.iter().filter_map(|f| world.get(f.whose));
        let tags = whose.chain(world.get(owner)).flat_map(|e| &e.tags);
        body.tags = self.tag_bits(tags);
        if body.held {
            self.frozen.insert(owner);
        }
        if let Some(known) = self.known.get_mut(&owner)
            && known.placed == place
            && is_alike(&known.body, &body)
            && let ([was], [now]) = (known.from.as_slice(), from.as_slice())
            && let (As3::Hills(old, of_old), As3::Hills(new, of_new)) = (&was.is, &now.is)
            && old.is_as_big(new)
            && of_old == of_new
            && (was.by, was.at, was.turn, &was.collider)
                == (now.by, now.at, now.turn, &now.collider)
        {
            // Dug: only those of its pieces are made again.
            for n in (0..new.count()).filter(|n| !old.is_same_piece(new, *n)) {
                let shape = hills(new, of_new, n, now.by);
                self.space.reshape(known.key, n, shape);
            }
            known.from = from;
            return;
        }
        if let Some(known) = self.known.get_mut(&owner) {
            if is_from_alike(&known.from, &from) && is_alike(&known.body, &body) {
                if known.placed != place {
                    known.placed = place;
                    if body.kind == Goes::Moved {
                        self.space.glide(known.key, body.place, body.turn);
                    } else {
                        self.space.place(known.key, body.place, body.turn);
                    }
                }
                return;
            }
            self.forget(owner);
        }
        let (parts, of) = Self::parts_of(&from);
        if parts.is_empty() {
            return;
        }
        let key = if let Some(body) = &is.body {
            self.born(body.going.map_or(0, |g| g.born))
        } else {
            self.next_firm += 1;
            self.next_firm - 1
        };
        if self.space.put(key, body.clone(), parts).is_err() {
            return;
        }
        self.names.insert(key, owner);
        self.part_of.insert(owner.slot() as u32, owner);
        for from in &from {
            self.part_of.insert(from.whose.slot() as u32, owner);
        }
        if body.strength.is_some() {
            self.strong.insert(owner, false);
        }
        let placed = place;
        self.known.insert(
            owner,
            Known3 {
                key,
                body,
                from,
                of,
                placed,
                walks: None,
            },
        );
    }

    /// What stands in for a character among the bodies.
    fn stand_in(
        walker: &Walker,
        feet: Place,
        weight: f32,
        (layers, tags): (u32, u128),
    ) -> (Body, Vec<Part>) {
        let (mut body, mut parts) = walker.body(feet, weight);
        body.tags = tags;
        for part in &mut parts {
            part.layers = layers;
        }
        (body, parts)
    }

    /// Tells the physics of the character of `owner`, standing at `place`.
    fn tell_walker(&mut self, world: &World, is: &In3d, owner: EntityId, place: &Place3) {
        let Some(c) = is.character.as_deref() else {
            return;
        };
        let size = place.size;
        let from = [
            c.high * size,
            c.wide * size,
            c.steepest,
            c.climbs * size,
            c.weight,
            c.pushes,
            c.low * size,
            f32::from(u8::from(c.firm)),
        ];
        let feet = Place::at(v(place.at));
        let tags = world.get(owner).map(|e| self.tag_bits(e.tags.iter()));
        let meets = (u32::from(c.layers), tags.unwrap_or(0));
        if let Some(known) = self.known.get_mut(&owner)
            && let Some(walks) = known.walks.as_mut()
            && walks.from == from
            && walks.meets == meets
        {
            if known.placed != *place {
                known.placed = *place;
                walks.on = None;
                let middle = walks.now().middle(feet);
                self.space.place(known.key, middle, Turn::NONE);
            }
            return;
        }
        self.forget(owner);
        let Some((walker, low)) = c.walker(size).ok().zip(c.crouched(size).ok()) else {
            return;
        };
        // Down already, with no room to stand up perhaps.
        let is_low = c.going.is_some_and(|goes| goes.low);
        let stands = if is_low { &low } else { &walker };
        let (body, parts) = Self::stand_in(stands, feet, c.weight, meets);
        let key = self.born(0);
        if self.space.put(key, body.clone(), parts).is_err() {
            return;
        }
        self.names.insert(key, owner);
        self.part_of.insert(owner.slot() as u32, owner);
        self.known.insert(
            owner,
            Known3 {
                key,
                body,
                from: Vec::new(),
                of: Vec::new(),
                placed: *place,
                walks: Some(Walks3 {
                    walker,
                    low,
                    is_low,
                    from,
                    meets,
                    on: None,
                    squeezed: 0,
                    through: Vec::new(),
                }),
            },
        );
    }

    /// Has the character of `id`, whose head was the way `up`, stand the way
    /// things fall where it is, if it stands `any_way`, turning to it over a few
    /// ticks: the way its head is then, and how hard it's pulled, 1 as usual.
    pub(crate) fn stand_up(
        &mut self,
        id: EntityId,
        any_way: bool,
        up: V3,
        seconds: f32,
    ) -> Option<(V3, f32)> {
        if !any_way && up == V3::UP {
            return Some((up, 1.0));
        }
        let known = self.known.get_mut(&id)?;
        let walks = known.walks.as_mut()?;
        let feet = Place::at(v(known.placed.at));
        let mut middle = walks.now().middle(feet);
        if walks.now().up() != up {
            // Just put in, it stands as it did.
            walks.stands(up);
            middle = walks.now().middle(feet);
        }
        let (down, hard) = self.space.pull(middle).direction();
        let to = match any_way {
            true if hard < NO_PULL => up,
            true => -down,
            false => V3::UP,
        };
        let share = if any_way {
            hard / GRAVITY3[1].abs()
        } else {
            1.0
        };
        if to == up {
            return Some((up, share));
        }
        let turn = upright(up, to).as_way();
        let to = if turn.length() > TIPS * seconds {
            let (about, _) = turn.direction();
            Turn::about(about, TIPS * seconds).turn(up).direction().0
        } else {
            to
        };
        walks.stands(to);
        if walks.on.is_none() {
            // In the air it turns about its middle.
            let feet = middle.moved(middle.seen_from(walks.now().middle(middle)));
            known.placed.at = feet.near().three();
        }
        let is_up = to == V3::UP;
        self.space.remake(known.key, |body| body.locks[1] = is_up);
        Some((to, share))
    }

    /// Moves the character of `id` on by a tick `seconds` long, as `steps` says
    /// of what it finds: where its feet are then, how far round what it's on
    /// turned it in degrees, what it did, and what came of that.
    pub(crate) fn walk(
        &mut self,
        id: EntityId,
        steps: impl FnOnce(&Finds) -> Steps,
        seconds: f32,
    ) -> Option<([f32; 3], f32, Steps, Came)> {
        let known = self.known.get_mut(&id)?;
        let key = known.key;
        let feet = Place::at(v(known.placed.at));
        let walks = known.walks.as_mut()?;
        let on = walks.on.and_then(|on| Some((on, on.key?)));
        let carries = on.and_then(|(on, key)| {
            let speed = self.space.speed_at(key, on.at)?;
            if by_hand(&self.space, key) {
                return Some(speed);
            }
            // What's loose is pressed down on, not ridden up and down, and
            // carries the less the lighter than the rider it is.
            let state = self.space.state(key)?;
            let share = (state.weight / walks.from[4]).min(1.0);
            let up = walks.now().up();
            Some((speed - up * speed.dot(up)) * share)
        });
        // What carries things along carries him too.
        let belt = on.and_then(|(on, key)| {
            let along = on.surface.along;
            (along != V3::ZERO).then(|| Some(self.space.state(key)?.turn.turn(along)))?
        });
        let carries = carries.unwrap_or(V3::ZERO) + belt.unwrap_or(V3::ZERO);
        let spins = on.filter(|(_, key)| by_hand(&self.space, *key));
        let up = walks.now().up();
        let spins = spins.and_then(|(_, key)| Some(self.space.state(key)?.spinning.dot(up)));
        // Itself, and what it carries.
        let mut own = vec![key];
        own.extend(self.space.made(key).iter().flat_map(|made| &made.never));
        let mut among = Among {
            layers: walks.meets.0,
            tags: walks.meets.1,
            but: &own,
            ..Among::default()
        };
        if !walks.through.is_empty() {
            let into = walks.now().into(&self.space, feet, 0.0, &among);
            let still = |key: &Key| into.iter().any(|(k, _)| k == key);
            walks.through.retain(still);
        }
        let but: Vec<Key> = walks
            .through
            .iter()
            .copied()
            .chain(own.iter().copied())
            .collect();
        among.but = &but;
        let steps = steps(&Finds {
            on: walks.on,
            pulls: 1.0,
            carries,
            deep: self.space.deep(feet).unwrap_or(0.0),
            shoved: if walks.from[7] > 0.0 {
                V3::ZERO
            } else {
                shoved(&self.space, key, up, walks.on.and_then(|on| on.key))
            },
            is_low: walks.is_low && !walks.walker.fits(&self.space, feet, &among),
        });
        if steps.low != walks.is_low {
            walks.is_low = steps.low;
            // The pill among the bodies changes with it, in the place of the last
            // one: what's joined to it stays so.
            let (body, parts) = Self::stand_in(walks.now(), feet, walks.from[4], walks.meets);
            self.space.put(key, body, parts).ok()?;
        }
        let by = steps.speed * seconds;
        let walked = if steps.swims || steps.flies {
            walks.now().float(&self.space, feet, by, &among)
        } else {
            let goes = Moves3 {
                by: by - up * by.dot(up),
                rises: by.dot(up),
                on: walks.on.filter(|_| !steps.leaves),
                carried: if steps.leaves {
                    V3::ZERO
                } else {
                    carries * seconds
                },
            };
            walks.now().go(&self.space, feet, &goes, &among)
        };
        let gives = |key: Key| {
            let made = self.space.made(key);
            made.is_some_and(|b| b.kind == Goes::Falls)
        };
        // Out of the water onto a bank as high as itself.
        let climbs = steps.swims && walked.on.is_none() && {
            let (ahead, far) = (steps.wants - up * steps.wants.dot(up)).direction();
            let (walker, high) = (walks.now(), walks.from[0]);
            far > 0.0 && walker.bank(&self.space, walked.feet, ahead * 0.1, high, &among)
        };
        let came = Came {
            climbs,
            ground: walked.on.is_some(),
            head: walked.head,
            wall: walked.met.iter().any(|(key, _)| !gives(*key)),
            carries,
        };
        walks.on = walked.on;
        let crushes = |walks: &Walks3| {
            let into = walks.now().into(&self.space, walked.feet, 0.01, &among);
            let moved = into
                .into_iter()
                .filter(|(key, _)| by_hand(&self.space, *key))
                // What can be held up stops at him instead.
                .filter(|(key, _)| self.space.made(*key).is_some_and(|b| b.strength.is_none()));
            moved.max_by(|a, b| a.1.total_cmp(&b.1)).map(|(key, _)| key)
        };
        let by = walked.squeezed.then(|| crushes(walks)).flatten();
        walks.squeezed = by.map_or(0, |_| walks.squeezed + 1);
        if let Some(by) = by.filter(|_| walks.squeezed >= CRUSHES) {
            walks.squeezed = 0;
            walks.through.push(by);
            if let Some(by) = self.names.get(&by) {
                self.told.push(Happened::Crushed { who: id, by: *by });
            }
        }
        let stands = Stands {
            was: feet,
            walked: &walked,
            wants: steps.wants - up * steps.wants.dot(up),
            pushes: walks.from[5],
            pull: self.space.settings().gravity.length(),
            firm: walks.from[7] > 0.0,
        };
        let walker = walks.now().clone();
        walker.stand(&mut self.space, key, &stands, seconds);
        let turned = spins.unwrap_or(0.0) * seconds * (180.0 / std::f32::consts::PI);
        Some((walked.feet.near().three(), turned, steps, came))
    }

    /// Whose the part `part` of the body `key` is, and the material it's made
    /// of: empty for none.
    pub(crate) fn made_of(&self, key: Key, part: u32) -> Option<(EntityId, &str)> {
        let known = self.known.get(self.names.get(&key)?)?;
        let from = known.from.get(*known.of.get(part as usize)? as usize)?;
        Some((from.whose, &from.collider.material))
    }

    /// Has everything be told to the physics again.
    pub(crate) fn tell_again(&mut self) {
        self.fresh = true;
    }

    /// What the body of `id` weighs, in tonnes.
    pub(crate) fn weight(&self, id: EntityId) -> Option<f32> {
        Some(self.space.state(self.key_of(id)?)?.weight)
    }

    /// The space they're in.
    pub(crate) fn space(&self) -> &Space {
        &self.space
    }

    /// The same, to change it.
    pub(crate) fn space_mut(&mut self) -> &mut Space {
        &mut self.space
    }

    /// What the body holding `id` is called in the space, whether `id` is solid
    /// itself or not.
    pub(crate) fn key_under(&self, world: &World, id: EntityId) -> Option<Key> {
        self.key_as_owner(Self::owner(world, id))
    }

    /// What the body of `owner` itself is called in the space.
    pub(crate) fn key_as_owner(&self, owner: EntityId) -> Option<Key> {
        self.known.get(&owner).map(|known| known.key)
    }

    /// What the body `id` is part of is called in the space.
    pub(crate) fn key_of(&self, id: EntityId) -> Option<Key> {
        let owner = self.part_of.get(&(id.slot() as u32))?;
        self.known.get(owner).map(|known| known.key)
    }

    /// Whether `id` is moved by a ready-made character.
    pub(crate) fn walks(&self, id: EntityId) -> bool {
        self.known.get(&id).is_some_and(|k| k.walks.is_some())
    }

    /// Whose body `key` is.
    pub(crate) fn name_of(&self, key: Key) -> Option<EntityId> {
        self.names.get(&key).copied()
    }

    /// What the character of `id` stands on.
    pub(crate) fn stood_on(&self, id: EntityId) -> Option<Key> {
        self.known.get(&id)?.walks.as_ref()?.on?.key
    }

    /// Notes that the character of `id` is at `place` now, as the level has it.
    pub(crate) fn walked(&mut self, id: EntityId, place: Place3) {
        if let Some(known) = self.known.get_mut(&id) {
            known.placed = place;
        }
    }

    /// How far something `round` across from its middle goes from `from` along
    /// `way`, `far` at most, before what doesn't give, but for `whose`.
    pub(crate) fn room_to(
        &self,
        whose: EntityId,
        from: [f32; 3],
        way: [f32; 3],
        far: f32,
        round: f32,
    ) -> f32 {
        let own = self.known.get(&whose).map(|k| k.key);
        let made = own.and_then(|key| self.space.made(key));
        let mut but: Vec<Key> = own.into_iter().collect();
        but.extend(made.iter().flat_map(|made| &made.never));
        let among = Among {
            but: &but,
            only_firm: true,
            ..Among::default()
        };
        let ball = Shape::ball(round);
        let met = self
            .space
            .sweep(&ball, &M3::NONE, Place::at(v(from)), v(way) * far, &among);
        met.map_or(far, |met| met.share * far)
    }

    /// Writes where what code moves, and can be held up, got to: what began to
    /// be.
    fn write_strong(&mut self, world: &mut World) -> Vec<EntityId> {
        let mut began = Vec::new();
        for (id, was) in &mut self.strong {
            let Some(known) = self.known.get_mut(id) else {
                continue;
            };
            let is = self.space.is_held_up(known.key);
            if is && !*was {
                began.push(*id);
            }
            *was = is;
            let Some(state) = self.space.state(known.key) else {
                continue;
            };
            let place = Place3 {
                at: state.place.near().three(),
                turn: turned(state.turn),
                size: known.placed.size,
            };
            let of = &known.placed;
            let short = crate::in3d::length(crate::in3d::along(of.at, place.at, -1.0));
            let off = state.turn.seen_from(turn_of(&of.turn)).as_way().length();
            if short > ARRIVED || off > ARRIVED {
                world.put3(*id, &place);
                known.placed = world.place3(*id).unwrap_or(place);
            }
        }
        began
    }

    /// Writes where everything went back to the level: what moved.
    fn write(&mut self, world: &mut World, slept: &[Key]) -> Vec<EntityId> {
        let mut keys: Vec<Key> = self.space.awake().collect();
        keys.extend(slept);
        // What something's in goes before it.
        let deep = |id: EntityId| {
            let mut deep = 0;
            let mut at = world.get(id).and_then(|e| e.parent());
            while let Some(now) = at {
                deep += 1;
                at = world.get(now).and_then(|e| e.parent());
            }
            deep
        };
        let mut all: Vec<(usize, Key, EntityId)> = keys
            .into_iter()
            .filter_map(|key| {
                let id = *self.names.get(&key)?;
                Some((deep(id), key, id))
            })
            .collect();
        all.sort_unstable();
        let mut moved = Vec::with_capacity(all.len());
        for (_, key, id) in all {
            let (Some(state), Some(known)) = (self.space.state(key), self.known.get_mut(&id))
            else {
                continue;
            };
            if known.body.kind != Goes::Falls || known.walks.is_some() {
                continue;
            }
            let place = stands_at(&state, known.placed.size);
            world.put3(id, &place);
            if let Some(body) = world
                .get_mut(id)
                .and_then(|e| e.in3d.as_deref_mut()?.body.as_mut())
            {
                let was = body.going.unwrap_or_default();
                body.going = Some(Going3 {
                    moving: state.moving.three(),
                    spinning: state.spinning.three(),
                    asleep: !state.awake,
                    born: key,
                    ..was
                });
            }
            // As the level tells it, so it's only told again if something else
            // moves it.
            known.placed = world.place3(id).unwrap_or(place);
            self.bring_below(world, id);
            moved.push(id);
        }
        moved
    }

    /// `id` was moved by the physics: what code moves below it goes along, and
    /// what falls below it stays where it is.
    pub(crate) fn bring_below(&mut self, world: &mut World, id: EntityId) {
        if world.get(id).is_none_or(|e| e.children().is_empty()) {
            return;
        }
        for id in Self::branch(world, id).into_iter().skip(1) {
            let Some(known) = self.known.get_mut(&id).filter(|k| k.walks.is_none()) else {
                continue;
            };
            if known.body.kind != Goes::Falls {
                self.changed.insert(id.slot() as u32);
            } else if let Some(state) = self.space.state(known.key) {
                let place = stands_at(&state, known.placed.size);
                world.put3(id, &place);
                known.placed = world.place3(id).unwrap_or(place);
            }
        }
    }
}

/// Where the level has what's in `state` to the physics, `size` times as big.
fn stands_at(state: &State, size: f32) -> Place3 {
    Place3 {
        at: state.place.near().three(),
        turn: turned(state.turn),
        size,
    }
}

impl World {
    /// How gravity pulls bodies in 3D: metres a second each second, across, up
    /// and forward.
    pub fn gravity3(&self) -> [f32; 3] {
        self.pull3.unwrap_or(GRAVITY3)
    }

    /// Sets how gravity pulls bodies in 3D: what sleeps wakes.
    pub fn set_gravity3(&mut self, pull: [f32; 3]) {
        if pull.iter().all(|v| v.is_finite()) {
            let most = crate::bodies::MOST_PULL;
            self.pull3 = Some(pull.map(|v| v.clamp(-most, most)));
        }
    }

    /// What the shapes of `id`'s body weigh, in tonnes.
    pub fn weight3(&self, id: EntityId) -> Option<f32> {
        let bodies = self.bodies3.0.as_deref()?;
        let state = bodies.space.state(bodies.key_of(id)?)?;
        Some(state.weight)
    }

    /// The 3D physics, told of all that's changed: to be given back with
    /// [`World::take_bodies3`].
    pub(crate) fn lend_bodies3(&mut self) -> Box<Bodies3> {
        let gravity = v(self.gravity3());
        let bodies = self.bodies3.0.take();
        if bodies.is_none() {
            // What's fastened is in nobody's way from the first.
            self.hang3();
        }
        let mut bodies = bodies.unwrap_or_else(|| Box::new(Bodies3::new(gravity)));
        let settings = *bodies.space.settings();
        if settings.gravity != gravity {
            bodies.space.set_settings(Settings {
                gravity,
                ..settings
            });
        }
        bodies.follow(self);
        bodies
    }

    /// What `with` gives of the 3D physics, told of all that's changed.
    pub(crate) fn ask_bodies3<T>(&mut self, with: impl FnOnce(&Bodies3) -> T) -> T {
        let mut bodies = self.lend_bodies3();
        bodies.asked = KEPT_ASKED;
        let gave = with(&bodies);
        self.take_bodies3(bodies);
        gave
    }

    /// Takes the 3D physics back.
    pub(crate) fn take_bodies3(&mut self, bodies: Box<Bodies3>) {
        self.bodies3 = Lent3(Some(bodies));
    }

    /// How much the 3D physics is doing: nothing without any.
    pub(crate) fn body_counts3(&self) -> physics::space::Counts {
        let counts = self.bodies3.0.as_ref().map(|b| b.space.counts());
        counts.map_or_else(Default::default, |counts| physics::space::Counts {
            bodies: counts.bodies,
            awake: counts.awake,
            near: counts.near,
            ..Default::default()
        })
    }

    /// Whether what code moves, a Body with a strength, is held up by what's in
    /// its way.
    pub fn is_held_up3(&self, id: EntityId) -> bool {
        let Some(bodies) = self.bodies3.0.as_deref() else {
            return false;
        };
        bodies
            .key_of(id)
            .is_some_and(|key| bodies.space.is_held_up(key))
    }

    /// Moves every body of a 3D level on by `seconds`: what moved, and what
    /// happened.
    pub(crate) fn step_bodies3(&mut self, seconds: f32) -> (Vec<EntityId>, Vec<Happened>) {
        let needs = [Kind::Body3, Kind::Character3].map(|kind| self.has_any(kind));
        let asked = self.bodies3.0.as_ref().is_some_and(|b| b.asked > 0);
        if needs == [false; 2] && !asked && !self.camera_goes_round3() {
            self.bodies3 = Lent3(None);
            return (Vec::new(), Vec::new());
        }
        let mut bodies = self.lend_bodies3();
        bodies.asked = bodies.asked.saturating_sub(1);
        bodies.hold(self);
        bodies.follow_holds(self);
        // As it was before this tick, that the step then goes on from.
        bodies.space.set_now(self.area_time - f64::from(seconds));
        let report = bodies.space.step(seconds).clone();
        // Where it all went is written down by itself, not all of each.
        let recording = std::mem::take(&mut self.recording);
        let moved = bodies.write(self, &report.slept);
        self.recording = recording;
        self.note_went(&moved);
        let broke = bodies.write_joints(self, &report.broke);
        let dropped = bodies.write_holds(self);
        let held_up = bodies.write_strong(self);
        let name = |key: &Key| bodies.names.get(key).copied();
        let both = |(a, b): &(Key, Key)| Some((name(a)?, name(b)?));
        let mut happened = Vec::new();
        happened.extend(
            report
                .ended
                .iter()
                .filter_map(both)
                .map(|(a, b)| Happened::Parted(a, b)),
        );
        happened.extend(
            report
                .began
                .iter()
                .filter_map(both)
                .map(|(a, b)| Happened::Touched(a, b)),
        );
        for hit in &report.hits {
            let sides = [(hit.a, hit.parts.0), (hit.b, hit.parts.1)];
            let at = hit.at.near().three();
            for ((key, part), way) in sides.into_iter().zip([-hit.way, hit.way]) {
                if let Some((whose, _)) = bodies.made_of(key, part) {
                    self.note_break3(whose, [at, way.three()], hit.knock);
                }
            }
            for (whose, material) in sides
                .iter()
                .filter_map(|(k, part)| bodies.made_of(*k, *part))
            {
                let material = self.earth3(whose, at).unwrap_or(material).to_string();
                if !material.is_empty() {
                    let at = self.heard_at3(at);
                    self.feel_hit(&material, whose, at, hit.speed);
                }
            }
        }
        for splash in &report.splashes {
            let water = u32::try_from(splash.water).ok();
            let water = water.and_then(|slot| self.at_slot(slot as usize));
            if let Some((who, water)) = name(&splash.who).zip(water) {
                self.splash3(water, who, splash.at.near().three(), splash.speed);
            }
        }
        self.note_sliding3(&bodies);
        happened.extend(report.hits.iter().filter_map(|hit| {
            let made_of = |key, part| {
                let found = bodies.made_of(key, part);
                let at = hit.at.near().three();
                found.map_or(String::new(), |(whose, material)| {
                    self.earth3(whose, at).unwrap_or(material).to_string()
                })
            };
            Some(Happened::Bumped3 {
                a: name(&hit.a)?,
                b: name(&hit.b)?,
                at: hit.at.near().three(),
                way: hit.way.three(),
                speed: hit.speed,
                knock: hit.knock,
                made_of: [made_of(hit.a, hit.parts.0), made_of(hit.b, hit.parts.1)],
            })
        }));
        happened.append(&mut bodies.told);
        happened.extend(broke.into_iter().map(Happened::Broke));
        happened.extend(held_up.into_iter().map(Happened::HeldUp));
        let let_go = |(by, what)| Happened::Dropped { by, what };
        happened.extend(dropped.into_iter().map(let_go));
        happened.extend(report.slept.iter().filter_map(name).map(Happened::Rested));
        happened.extend(report.woke.iter().filter_map(name).map(Happened::Woke));
        happened.extend(report.lost.iter().filter_map(name).map(Happened::Lost));
        self.take_bodies3(bodies);
        (moved, happened)
    }

    /// Why `is` can't be solid as it is, if it can't: its card says so.
    pub fn solid_problem(is: &In3d) -> Option<String> {
        let shape = is.shape.as_ref()?;
        solids_of(shape, is.size).err().map(|why| why.to_string())
    }
}

/// How gravity pulls in 3D as made: twice the real thing, as games have it.
const GRAVITY3: [f32; 3] = [0.0, -20.0, 0.0];

/// Whether the body `key` is moved by code.
fn by_hand(space: &Space, key: Key) -> bool {
    let made = space.made(key);
    made.is_some_and(|b| b.kind == Goes::Moved)
}

/// How fast what's loose shoves the character called `key`, whose head is the
/// way `up`, but for what it stands `on`.
fn shoved(space: &Space, key: Key, up: V3, on: Option<Key>) -> V3 {
    let mut shoved = V3::ZERO;
    for met in space.meetings(key) {
        let is_loose = space.made(met.other).is_some_and(|b| b.kind == Goes::Falls);
        if !is_loose || on == Some(met.other) {
            continue;
        }
        let (way, level) = (met.way - up * met.way.dot(up)).direction();
        let speed = space.speed_at(met.other, met.at).unwrap_or(V3::ZERO);
        let lack = speed.dot(way) - HOLDS - shoved.dot(way);
        if level > 0.3 && lack > 0.0 {
            shoved += way * lack;
        }
    }
    shoved
}

#[cfg(test)]
#[path = "bodies3_tests.rs"]
mod tests;
