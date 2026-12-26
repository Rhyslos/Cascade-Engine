//! Paths: a line of points an entity follows. A path is a part of its own
//! entity (`Path`): its points from the entity's place, moving, turning,
//! growing and mirroring with it, open or closed round. Another entity
//! follows it (`Follows`) at a speed: back and forth, round and round, or
//! once, waiting a moment at each point if asked. Several can follow one
//! path. A platform on a path carries what stands on it if its collider
//! carries.
//!
//! Each tick, before game code, every follower moves along
//! ([`World::travel`]); one that goes once and reaches the end tells game
//! code (`PathEnded`).

use crate::world::{EntityId, Transform, World, length};

/// How close to a point counts as at it, in units.
const HAIR: f32 = 1e-4;

/// The most points a path may have.
pub const MOST_POINTS: usize = 1_000;
/// The furthest a point may be from its entity, in units.
pub const FURTHEST: f32 = 100_000.0;
/// The fastest a follower may go, in units a second.
pub const FASTEST: f32 = 10_000.0;
/// The longest a follower may wait at a point, in seconds.
pub const LONGEST_WAIT: f32 = 600.0;

/// An entity's path: points from its place, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Path {
    /// Its points, from the entity's place at its size 1.
    pub points: Vec<[f32; 2]>,
    /// Whether it goes on from the last point back to the first.
    pub closed: bool,
}

/// How a follower goes along its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Goes {
    /// To the end, then back to the start, and so on.
    #[default]
    BackAndForth,
    /// To the end, then on to the start again (from the last point to the
    /// first), round and round.
    Round,
    /// To the end, once, and stays there.
    Once,
}

impl Goes {
    /// Its name in a level file.
    pub fn word(self) -> &'static str {
        match self {
            Goes::BackAndForth => "back and forth",
            Goes::Round => "round",
            Goes::Once => "once",
        }
    }

    /// It, from its name in a level file.
    pub fn from_word(word: &str) -> Option<Self> {
        [Goes::BackAndForth, Goes::Round, Goes::Once]
            .into_iter()
            .find(|g| g.word() == word)
    }
}

/// An entity following a path: the settings on its card, and how far
/// it's gone while the game runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Follows {
    /// The entity whose path it follows.
    pub path: Option<EntityId>,
    /// How fast, in units a second.
    pub speed: f32,
    /// How it goes along.
    pub goes: Goes,
    /// Where it starts, 0 (the first point) to 1 (the end), of the way.
    pub start: f32,
    /// How long it waits at each point it comes to, in seconds.
    pub wait: f32,
    /// Stopped where it is, by game code (`entity.pathPaused`).
    pub paused: bool,
    /// How far along it is, in units, once the game has moved it: kept in
    /// 64 bits, so a slow follower on a long path never stalls for lack of
    /// precision.
    pub along: Option<f64>,
    /// Going from the end back to the start.
    pub backwards: bool,
    /// How long it still waits where it is.
    pub waiting: f32,
    /// Gone once to the end.
    pub ended: bool,
    /// The point it last came to, by its place in the path, so it's never
    /// come to twice where it stands.
    pub last_point: Option<usize>,
}

impl Default for Follows {
    fn default() -> Self {
        Self {
            path: None,
            speed: 3.0,
            goes: Goes::BackAndForth,
            start: 0.0,
            wait: 0.0,
            paused: false,
            along: None,
            backwards: false,
            waiting: 0.0,
            ended: false,
            last_point: None,
        }
    }
}

impl Follows {
    /// It as set on its card, with nothing of a game's run.
    pub fn settings(&self) -> Self {
        Self {
            path: self.path,
            speed: self.speed,
            goes: self.goes,
            start: self.start,
            wait: self.wait,
            ..Self::default()
        }
    }
}

/// A path's points placed in the world by its entity's place, `placed`,
/// with the first again at the end if it goes round (`round`, or closed).
pub fn world_points(path: &Path, placed: &Transform, round: bool) -> Vec<[f32; 2]> {
    let mut points: Vec<[f32; 2]> = path
        .points
        .iter()
        .map(|p| placed.then(&Transform::at(*p)).position)
        .collect();
    if (round || path.closed) && points.len() > 1 {
        points.push(points[0]);
    }
    points
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    length([b[0] - a[0], b[1] - a[1]])
}

/// How far along `points` each point is, from the first.
fn marks(points: &[[f32; 2]]) -> Vec<f32> {
    let mut total = 0.0;
    let mut out = Vec::with_capacity(points.len());
    for (n, p) in points.iter().enumerate() {
        if n > 0 {
            total += distance(points[n - 1], *p);
        }
        out.push(total);
    }
    out
}

/// The place `along` units along `points` (held to its ends).
pub fn place_along(points: &[[f32; 2]], along: f32) -> Option<[f32; 2]> {
    place_at(points, &marks(points), f64::from(along))
}

/// The place `along` units along `points`, each `marks` along it (held to
/// its ends): the stretch it's on found by halving.
fn place_at(points: &[[f32; 2]], marks: &[f32], along: f64) -> Option<[f32; 2]> {
    let first = *points.first()?;
    let along = along.clamp(0.0, f64::from(*marks.last()?));
    // The first point at or past it; the stretch ends there.
    let n = marks.partition_point(|m| f64::from(*m) < along);
    if n == 0 || n >= points.len() {
        return Some(if n == 0 { first } else { *points.last()? });
    }
    let (from, to) = (f64::from(marks[n - 1]), f64::from(marks[n]));
    let length = to - from;
    let share = if length > f64::from(f32::EPSILON) {
        ((along - from) / length) as f32
    } else {
        0.0
    };
    let (a, b) = (points[n - 1], points[n]);
    Some([a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share])
}

/// Moves `follows` along a path through `points` (each `marks` along it)
/// for `seconds`: waiting where it waits, turning back or going round at
/// the ends as it goes, stopping at the end if it goes once. Whether it
/// came to the end this time, going once.
fn step(follows: &mut Follows, marks: &[f32], seconds: f32) -> bool {
    let Some(&total) = marks.last() else {
        return false;
    };
    let total = f64::from(total);
    let hair = f64::from(HAIR);
    let mut along = follows
        .along
        .unwrap_or(f64::from(follows.start.clamp(0.0, 1.0)) * total)
        .clamp(0.0, total);
    if follows.along.is_none() {
        follows.along = Some(along);
        // Starting on a point isn't coming to it.
        follows.last_point = marks
            .iter()
            .position(|m| (f64::from(*m) - along).abs() < hair);
    }
    if follows.paused || follows.ended || total <= f64::from(f32::EPSILON) || follows.speed <= 0.0 {
        return false;
    }
    let speed = f64::from(follows.speed);
    let mut time = f64::from(seconds.max(0.0));
    let mut ended = false;
    // Each round of this comes to a point or runs out of time; a cap keeps
    // a path of points on top of each other from going on for ever.
    for _ in 0..(marks.len() * 4 + 8) {
        if follows.waiting > 0.0 {
            let w = f64::from(follows.waiting).min(time);
            follows.waiting = (f64::from(follows.waiting) - w).max(0.0) as f32;
            time -= w;
        }
        if time <= 0.0 {
            break;
        }
        // The next point it comes to, its way: one within a hair ahead
        // counts, so adding up small steps never slips past a point, and
        // the one it last came to doesn't.
        // Found by halving: the first ahead, past the one it last came to.
        let last = follows.last_point;
        let found = if follows.backwards {
            let mut n = marks.partition_point(|m| f64::from(*m) < along + hair);
            loop {
                if n == 0 {
                    break None;
                }
                n -= 1;
                if Some(n) != last {
                    break Some(n);
                }
            }
        } else {
            let mut n = marks.partition_point(|m| f64::from(*m) <= along - hair);
            while n < marks.len() && Some(n) == last {
                n += 1;
            }
            (n < marks.len()).then_some(n)
        };
        let Some(point) = found else {
            break;
        };
        let next = f64::from(marks[point]);
        let gap = (next - along).abs();
        let can = speed * time;
        if can < gap {
            along += if follows.backwards { -can } else { can };
            break;
        }
        along = next;
        follows.last_point = Some(point);
        time -= gap / speed;
        let at_end = if follows.backwards {
            along <= 0.0
        } else {
            along >= total
        };
        if at_end {
            match follows.goes {
                Goes::Once => {
                    follows.ended = true;
                    ended = true;
                    break;
                }
                Goes::BackAndForth => follows.backwards = !follows.backwards,
                Goes::Round => {
                    along = if follows.backwards { total } else { 0.0 };
                    // The start is the end come round to.
                    follows.last_point = Some(if follows.backwards {
                        marks.len() - 1
                    } else {
                        0
                    });
                }
            }
        }
        follows.waiting = follows.wait;
    }
    follows.along = Some(along);
    ended
}

impl World {
    /// Moves every entity following a path on by `seconds`, placing it
    /// where it's got to (as a child, from its parent's place). Gives the
    /// entities moved, and those that came to the end going once.
    pub fn travel(&mut self, seconds: f32) -> (Vec<EntityId>, Vec<EntityId>) {
        let mut moved = Vec::new();
        let mut ended = Vec::new();
        for id in self.having(crate::kinds::Kind::Follows) {
            if !self.runs(id) {
                continue;
            }
            let Some(mut follows) = self.get(id).and_then(|e| e.follows.clone()) else {
                continue;
            };
            let Some(path_id) = follows.path else {
                continue;
            };
            let (Some(path), Some(placed)) = (
                self.get(path_id).and_then(|e| e.path.clone()),
                self.world_transform(path_id),
            ) else {
                continue;
            };
            let points = world_points(&path, &placed, follows.goes == Goes::Round);
            if points.is_empty() {
                continue;
            }
            let marks = marks(&points);
            if step(&mut follows, &marks, seconds) {
                ended.push(id);
            }
            let Some(at) = place_at(&points, &marks, follows.along.unwrap_or(0.0)) else {
                continue;
            };
            let parent = self.get(id).and_then(|e| e.parent());
            let local = match parent.and_then(|p| self.world_transform(p)) {
                Some(up) => up.into_local(at),
                None => at,
            };
            if let Some(place) = self.place_mut(id) {
                place.position = local;
                moved.push(id);
            }
            if let Some(entity) = self.state_mut(id) {
                entity.follows = Some(follows);
            }
        }
        (moved, ended)
    }
}

impl World {
    /// The world points of the path `id` follows, going round as it goes,
    /// if it follows one that has points.
    fn followed_points(&self, id: EntityId) -> Option<(Follows, Vec<[f32; 2]>)> {
        let follows = self.get(id)?.follows.clone()?;
        let path_id = follows.path?;
        let path = self.get(path_id)?.path.as_ref()?;
        let placed = self.world_transform(path_id)?;
        let points = world_points(path, &placed, follows.goes == Goes::Round);
        (!points.is_empty()).then_some((*follows, points))
    }

    /// Where the follower `id` starts in the world, as Play puts it: its
    /// start of the way along its path.
    pub fn follower_start(&self, id: EntityId) -> Option<[f32; 2]> {
        let (follows, points) = self.followed_points(id)?;
        let total = *marks(&points).last()?;
        place_along(&points, follows.start.clamp(0.0, 1.0) * total)
    }

    /// How far along its path the follower `id` is, 0 to 1 of the way,
    /// once the game has moved it.
    pub fn follower_share(&self, id: EntityId) -> Option<f32> {
        let (follows, points) = self.followed_points(id)?;
        let total = *marks(&points).last()?;
        let along = follows.along?;
        Some(if total > f32::EPSILON {
            (along / f64::from(total)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        })
    }
}

/// What's wrong with a path, if anything: too many points, or one that
/// isn't a real number or is too far.
pub fn path_problem(path: &Path) -> Option<String> {
    if path.points.len() > MOST_POINTS {
        return Some(format!(
            "it has {} points: a path can have up to {MOST_POINTS}",
            path.points.len()
        ));
    }
    if !path
        .points
        .iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= FURTHEST)
    {
        return Some(format!(
            "a point isn't a real number, or is more than {FURTHEST} units away"
        ));
    }
    None
}

/// What's wrong with a follower's settings, if anything.
pub fn follows_problem(follows: &Follows) -> Option<String> {
    let fine = |v: f32, low: f32, high: f32| v.is_finite() && (low..=high).contains(&v);
    if !fine(follows.speed, 0.0, FASTEST) {
        return Some(format!("its speed can be 0 to {FASTEST} units a second"));
    }
    if !fine(follows.start, 0.0, 1.0) {
        return Some("where it starts can be 0 to 1 of the way".to_string());
    }
    if !fine(follows.wait, 0.0, LONGEST_WAIT) {
        return Some(format!("its wait can be 0 to {LONGEST_WAIT} seconds"));
    }
    // Where a saved game left it.
    if follows.along.is_some_and(|a| {
        !(a.is_finite() && (0.0..=f64::from(FURTHEST) * MOST_POINTS as f64 * 2.0).contains(&a))
    }) || !fine(follows.waiting, 0.0, LONGEST_WAIT)
        || follows.last_point.is_some_and(|p| p > MOST_POINTS)
    {
        return Some("where a saved game left it doesn't fit its path".to_string());
    }
    None
}
