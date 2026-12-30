//! A line through a 3D level that bends smoothly from point to point, or turns sharply
//! where it's told to: for a road, a wall or a pipe to lie along, and for things to go
//! along.

use crate::in3d::{FARTHEST, Place3, Shell3, Shells, Turn3, V3, along, cross, dot, length};
use crate::laid3::{Along3, Laid3};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, PoisonError};

/// How many points one may have.
pub const MOST_POINTS: usize = 500;
/// How many things may lie along one.
pub const MOST_ALONG: usize = 32;
/// The most it turns from one place it's laid on to the next, in degrees.
const TURNS: f32 = 3.0;
/// How much of the way to the next point it's pulled straight on.
const PULLS: f32 = 0.36;

/// A point of a line, from the line's own place.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Point3 {
    /// Where it is.
    #[serde(with = "crate::short")]
    pub at: V3,
    /// The line turns there at once.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sharp: bool,
    /// Where the line's pulled to just before it, from it: none for as the points beside
    /// it have it.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub before: Option<V3>,
    /// The same just after it.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub after: Option<V3>,
}

/// A line an entity has, and what lies along it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Line3 {
    /// Its points, in order.
    #[serde(rename = "point", skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Point3>,
    /// It goes on from its last point to its first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// What lies along it.
    #[serde(rename = "along", skip_serializing_if = "Vec::is_empty")]
    pub along: Vec<Along3>,
    #[serde(skip)]
    way: Kept<(WayIs, Arc<[Stop3]>)>,
    #[serde(skip)]
    made: Kept<(LineIs, Arc<Laid3>)>,
}

/// What was made of a line last, and of which.
#[derive(Debug)]
struct Kept<T>(Mutex<Option<T>>);

/// What a line goes by, and what lies along it too: with the triangles of its models.
type WayIs = (Vec<Point3>, bool);
type LineIs = (WayIs, Vec<Along3>, Vec<Option<Arc<Shell3>>>);

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T: Clone> Clone for Kept<T> {
    fn clone(&self) -> Self {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Self(Mutex::new(kept.clone()))
    }
}

impl<T> PartialEq for Kept<T> {
    /// It's worked out of the rest, that says whether two are the same.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A place along a line, near enough to the next for a straight bit between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop3 {
    /// Where it is.
    pub at: V3,
    /// The way the line goes there, a unit long.
    pub ahead: V3,
    /// To its right, level.
    pub right: V3,
    /// The way to its right that what lies there goes to: farther where the line turns
    /// at once, halfway between both ways.
    pub across: V3,
    /// How far along the line it is.
    pub far: f32,
    /// How far on to the next point from the one before, that one's number and more.
    pub on: f32,
}

fn unit(way: V3) -> Option<V3> {
    let long = length(way);
    (long > 1.0e-6).then(|| way.map(|v| v / long))
}

fn less(a: V3, b: V3) -> V3 {
    along(a, b, -1.0)
}

/// A bend between two points, by its ends and what pulls them.
type Bend = [V3; 4];

fn bend_at([a, b, c, d]: &Bend, share: f32) -> V3 {
    let left = 1.0 - share;
    let by = [
        left * left * left,
        3.0 * left * left * share,
        3.0 * left * share * share,
        share * share * share,
    ];
    [0, 1, 2].map(|n| a[n] * by[0] + b[n] * by[1] + c[n] * by[2] + d[n] * by[3])
}

/// The way the bend goes at `share` of it.
fn bend_way(bend: &Bend, share: f32) -> Option<V3> {
    let [a, b, c, d] = *bend;
    let left = 1.0 - share;
    let by = [left * left, 2.0 * left * share, share * share];
    let [one, two, three] = [less(b, a), less(c, b), less(d, c)];
    let way = [0, 1, 2].map(|n| one[n] * by[0] + two[n] * by[1] + three[n] * by[2]);
    // Pulled nowhere at an end, it goes for what pulls it next.
    let small = 1.0e-4 * length(less(d, a)).max(1.0e-3);
    if length(way) > small {
        return unit(way);
    }
    if share < 0.5 {
        unit(less(c, a)).or_else(|| unit(less(d, a)))
    } else {
        unit(less(d, b)).or_else(|| unit(less(d, a)))
    }
}

impl Line3 {
    /// One through these places, bending smoothly.
    pub fn through(points: &[V3]) -> Self {
        let point = |at: &V3| Point3 {
            at: *at,
            ..Point3::default()
        };
        Self {
            points: points.iter().map(point).collect(),
            ..Self::default()
        }
    }

    /// How many bends there are between its points.
    pub fn bends(&self) -> usize {
        match self.points.len() {
            0 | 1 => 0,
            count if self.closed && count > 2 => count,
            count => count - 1,
        }
    }

    /// Where the point `n` pulls the line to, before and after it, from it.
    pub fn pulls(&self, n: usize) -> [V3; 2] {
        let none = [[0.0; 3]; 2];
        let Some(point) = self.points.get(n) else {
            return none;
        };
        let own = [point.before, point.after];
        if point.sharp {
            return own.map(Option::unwrap_or_default);
        }
        let count = self.points.len();
        let closed = self.closed && count > 2;
        let to = |other: Option<usize>| {
            let by = less(self.points[other?].at, point.at);
            Some((unit(by)?, length(by)))
        };
        let last = to(match n {
            0 => closed.then(|| count - 1),
            n => Some(n - 1),
        });
        let next = to(if n + 1 < count {
            Some(n + 1)
        } else {
            closed.then_some(0)
        });
        let made = match (last, next) {
            (Some((back, far_back)), Some((on, far_on))) => {
                // Between the two ways, the nearer one's counting for more.
                let way = unit(less(on, back)).unwrap_or(on);
                [
                    way.map(|v| -v * PULLS * far_back),
                    way.map(|v| v * PULLS * far_on),
                ]
            }
            (None, None) => none,
            // An end leans to where the point beside it pulls.
            (one, other) => {
                let beside = if other.is_some() { n + 1 } else { n - 1 };
                let pulled = self.end_leans(n, beside);
                if one.is_some() {
                    [pulled, [0.0; 3]]
                } else {
                    [[0.0; 3], pulled]
                }
            }
        };
        match own {
            [None, None] => made,
            [before, after] => {
                // One of its own goes straight through to the other side.
                let through = |own: V3, other: V3| {
                    unit(own).map_or(other, |way| way.map(|v| -v * length(other)))
                };
                [
                    before.unwrap_or_else(|| through(after.unwrap_or_default(), made[0])),
                    after.unwrap_or_else(|| through(before.unwrap_or_default(), made[1])),
                ]
            }
        }
    }

    /// Where the end `n` is pulled to for the point `beside` it.
    fn end_leans(&self, n: usize, beside: usize) -> V3 {
        let (at, to) = (self.points[n].at, &self.points[beside]);
        let is_after = beside < n;
        let pull = if self.points.len() > 2 {
            self.pulls(beside)[usize::from(is_after)]
        } else {
            let own = if is_after { to.after } else { to.before };
            own.unwrap_or_default()
        };
        less(along(to.at, pull, 1.0), at).map(|v| 0.5 * v)
    }

    fn bend(&self, n: usize) -> Bend {
        let next = (n + 1) % self.points.len();
        let (a, d) = (self.points[n].at, self.points[next].at);
        let after = self.pulls(n)[1];
        let before = self.pulls(next)[0];
        [a, along(a, after, 1.0), along(d, before, 1.0), d]
    }

    /// The places along it, near enough for straight bits between them to look bent. One
    /// that turns at once has two there, the way it came and the way it goes.
    pub fn stops(&self) -> Vec<Stop3> {
        let mut stops: Vec<Stop3> = Vec::new();
        let mut right = [1.0, 0.0, 0.0];
        for n in 0..self.bends() {
            let bend = self.bend(n);
            let mut shares = vec![0.0];
            split(&bend, [0.0, 1.0], 0, &mut shares);
            for share in shares {
                let Some(ahead) = bend_way(&bend, share) else {
                    continue;
                };
                let at = bend_at(&bend, share);
                let far = stops.last().map_or(0.0, |s| s.far + length(less(at, s.at)));
                // Straight up or down it stays turned as it was.
                let level = cross([0.0, 1.0, 0.0], ahead);
                right = if length(level) > 0.02 {
                    level
                } else {
                    along(right, ahead, -dot(right, ahead))
                };
                right = unit(right).unwrap_or([1.0, 0.0, 0.0]);
                let stop = Stop3 {
                    at,
                    ahead,
                    right,
                    across: right,
                    far,
                    on: n as f32 + share,
                };
                // Where a bend goes on from the last as smoothly, one's enough.
                let goes_on = stops.last().is_some_and(|last| {
                    share == 0.0
                        && length(less(last.at, at)) < 1.0e-4
                        && dot(last.ahead, ahead) > 0.999_95
                });
                if goes_on {
                    stops.pop();
                }
                stops.push(stop);
            }
        }
        self.join(&mut stops);
        stops
    }

    /// Has the two at each sharp turn go across to the same place, halfway between.
    fn join(&self, stops: &mut [Stop3]) {
        for [a, b] in pairs(stops, self.closed && self.points.len() > 2) {
            let across = halfway(stops[a].right, stops[b].right);
            (stops[a].across, stops[b].across) = (across, across);
        }
    }

    /// Its places, made once for as long as it goes the same way.
    fn way(&self) -> Arc<[Stop3]> {
        let mut kept = self.way.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(((points, closed), way)) = &*kept
            && (points, *closed) == (&self.points, self.closed)
        {
            return Arc::clone(way);
        }
        let way: Arc<[Stop3]> = self.stops().into();
        *kept = Some(((self.points.clone(), self.closed), Arc::clone(&way)));
        way
    }

    /// How long it is.
    pub fn long(&self) -> f32 {
        self.way().last().map_or(0.0, |stop| stop.far)
    }

    /// Where something `far` along it stands, turned the way it goes: past its ends, at
    /// them, or round again if it's closed.
    pub fn place_at(&self, far: f32) -> Option<Place3> {
        let stop = stop_at(&self.way(), self.closed, far)?;
        Some(Place3 {
            at: stop.at,
            turn: Turn3([stop.right, cross(stop.ahead, stop.right), stop.ahead]),
            size: 1.0,
        })
    }

    /// What lies along it, its models as `shells` has them: made once for as long as it's
    /// the same.
    pub fn laid(&self, shells: &Shells) -> Arc<Laid3> {
        let known = |own: &Along3| {
            let known = shells.get(&own.file).filter(|_| !own.file.is_empty())?;
            Some(Arc::clone(&known.shell))
        };
        let known: Vec<Option<Arc<Shell3>>> = self.along.iter().map(known).collect();
        let is_same = |was: &[Option<Arc<Shell3>>]| {
            was.len() == known.len()
                && was.iter().zip(&known).all(|two| match two {
                    (Some(was), Some(now)) => Arc::ptr_eq(was, now),
                    (was, now) => was.is_none() && now.is_none(),
                })
        };
        let mut kept = self.made.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((((points, closed), along, was), made)) = &*kept
            && (points, *closed, along) == (&self.points, self.closed, &self.along)
            && is_same(was)
        {
            return Arc::clone(made);
        }
        let made = Arc::new(Laid3::of(self.stops(), self.closed, &self.along, &known));
        let way = (self.points.clone(), self.closed);
        *kept = Some(((way, self.along.clone(), known), Arc::clone(&made)));
        made
    }

    /// Adds a point in the bend `on` says, a point's number and how far on to the next,
    /// without the line going any other way: its number.
    pub fn put_in(&mut self, on: f32) -> Option<usize> {
        let n = (on.max(0.0) as usize).min(self.bends().checked_sub(1)?);
        let share = (on - n as f32).clamp(0.01, 0.99);
        let [a, b, c, d] = self.bend(n);
        let mix = |a: V3, b: V3| along(a, less(b, a), share);
        let (one, two, three) = (mix(a, b), mix(b, c), mix(c, d));
        let (left, right) = (mix(one, two), mix(two, three));
        let at = mix(left, right);
        let next = (n + 1) % self.points.len();
        let is_straight = self.points[n].sharp && self.points[next].sharp;
        let is_pulled = |v: V3| length(v) > 1.0e-5;
        if is_pulled(less(b, a)) {
            let before = self.pulls(n)[0];
            self.points[n].before.get_or_insert(before);
            self.points[n].after = Some(less(one, a));
        }
        if is_pulled(less(c, d)) {
            let after = self.pulls(next)[1];
            self.points[next].after.get_or_insert(after);
            self.points[next].before = Some(less(three, d));
        }
        let point = Point3 {
            at,
            sharp: false,
            before: (!is_straight).then(|| less(left, at)),
            after: (!is_straight).then(|| less(right, at)),
        };
        self.points.insert(n + 1, point);
        Some(n + 1)
    }
}

/// The place `far` along a line that goes through `stops`: past its ends, at them, or round
/// again if it's `closed`.
pub(crate) fn stop_at(stops: &[Stop3], closed: bool, far: f32) -> Option<Stop3> {
    let (first, last) = (stops.first()?, stops.last()?);
    let far = if closed && last.far > 0.0 && !(0.0..=last.far).contains(&far) {
        far.rem_euclid(last.far)
    } else {
        far.clamp(0.0, last.far)
    };
    let n = stops.partition_point(|stop| stop.far <= far);
    let (a, b) = match (n.checked_sub(1), stops.get(n)) {
        (Some(a), Some(b)) => (&stops[a], b),
        (None, _) => (first, first),
        (_, None) => (last, last),
    };
    let share = ((far - a.far) / (b.far - a.far).max(1.0e-6)).clamp(0.0, 1.0);
    let between = |a: V3, b: V3| along(a, less(b, a), share);
    let ahead = unit(between(a.ahead, b.ahead))?;
    let right = between(a.right, b.right);
    let right = unit(along(right, ahead, -dot(right, ahead)))?;
    Some(Stop3 {
        at: between(a.at, b.at),
        ahead,
        right,
        across: between(a.across, b.across),
        far,
        on: a.on,
    })
}

/// Which of `stops` are two at one place: a sharp turn's, and a closed line's ends.
pub(crate) fn pairs(stops: &[Stop3], closed: bool) -> Vec<[usize; 2]> {
    let count = stops.len();
    let is_there = |n: &usize| length(less(stops[*n].at, stops[n - 1].at)) < 1.0e-4;
    let mut pairs: Vec<[usize; 2]> = (1..count).filter(is_there).map(|n| [n - 1, n]).collect();
    if closed && count > 2 {
        pairs.push([count - 1, 0]);
    }
    pairs
}

/// Halfway between two ways, as far as keeps what's either way as wide: but no spike where
/// it turns right back.
pub(crate) fn halfway(one: V3, other: V3) -> V3 {
    let middle = unit(along(one, other, 1.0)).unwrap_or(one);
    let wide = 1.0 / dot(middle, one).max(0.35);
    middle.map(|v| v * wide)
}

/// Halves the bend from one share of it to another until what's left hardly turns, and
/// is hardly off the straight way: the ends of those bits after the first.
fn split(bend: &Bend, [from, to]: [f32; 2], deep: u8, into: &mut Vec<f32>) {
    let half = 0.5 * (from + to);
    let (a, b) = (bend_at(bend, from), bend_at(bend, to));
    let ways = [from, half, to].map(|share| bend_way(bend, share));
    let is_even = match ways {
        [Some(a), Some(b), Some(c)] => {
            let least = TURNS.to_radians().cos();
            dot(a, b) > least && dot(b, c) > least && dot(a, c) > least
        }
        _ => true,
    };
    let off = length(less(bend_at(bend, half), along(a, less(b, a), 0.5)));
    let is_straight = off < 0.002 * length(less(b, a)) + 1.0e-3;
    if deep >= 9 || (deep > 0 && is_even && (is_straight || deep > 6)) {
        into.push(to);
        return;
    }
    // One that's straight all along needs nothing between.
    if deep == 0 && is_even && off < 1.0e-4 {
        let quarter = [0.25, 0.75].map(|share| {
            let on = bend_at(bend, share);
            let by = less(b, a);
            let along_it = dot(less(on, a), by) / dot(by, by).max(1.0e-12);
            length(less(on, along(a, by, along_it)))
        });
        if quarter.iter().all(|off| *off < 1.0e-4) {
            into.push(to);
            return;
        }
    }
    split(bend, [from, half], deep + 1, into);
    split(bend, [half, to], deep + 1, into);
}

/// What's wrong with a line, in words, if anything is.
pub(crate) fn line3_problem(line: &Line3) -> Option<String> {
    if line.points.len() > MOST_POINTS {
        return Some(format!("a line has at most {MOST_POINTS} points"));
    }
    if line.along.len() > MOST_ALONG {
        return Some(format!("at most {MOST_ALONG} things lie along a line"));
    }
    let is_near = |v: &V3| v.iter().all(|n| n.is_finite() && n.abs() <= FARTHEST);
    let is_fine = |point: &Point3| {
        let pulls = [point.before, point.after];
        is_near(&point.at) && pulls.iter().flatten().all(is_near)
    };
    if !line.points.iter().all(is_fine) {
        return Some("a line's points are ordinary places".into());
    }
    line.along.iter().find_map(Along3::problem)
}

#[cfg(test)]
#[path = "lines3_tests.rs"]
mod tests;
