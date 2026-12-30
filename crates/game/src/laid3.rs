//! What lies along a line in a 3D level: a road, a wall or a pipe, bent as one with it,
//! without a gap or a crease where it bends and with a clean corner where it turns.

use crate::in3d::{SIZES, Shell3, V3, along, cross, dot, length};
use crate::lines3::{Stop3, halfway, pairs};
use crate::mine3::{Mine3, Own3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The widest a flat side is without being laid in strips, so a picture on it bends.
const STRIP: f32 = 0.75;
/// How many sides a pipe has round it.
const ROUND: usize = 24;

/// What runs along a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Runs3 {
    /// Flat, its picture up the way the line goes.
    #[default]
    Road,
    /// Upright, its picture upright on its sides.
    Wall,
    /// Round.
    Pipe,
}

impl Runs3 {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Road, Self::Wall, Self::Pipe];

    /// What it's called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Road => "Road",
            Self::Wall => "Wall",
            Self::Pipe => "Pipe",
        }
    }

    /// How wide and high one is made.
    pub fn size(self) -> [f32; 2] {
        match self {
            Self::Road => [3.0, 0.1],
            Self::Wall => [0.3, 1.0],
            Self::Pipe => [0.3, 0.3],
        }
    }
}

/// One thing along a line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Along3 {
    /// What it's called in the line's list.
    pub name: String,
    /// What it is.
    pub is: Runs3,
    /// How wide and how high.
    #[serde(with = "crate::short")]
    pub size: [f32; 2],
    /// How far beside the line it is, to the right, and how far up.
    #[serde(with = "crate::short", skip_serializing_if = "is_on_it")]
    pub beside: [f32; 2],
    /// The key of the material it's made of: empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub material: String,
    /// Its colour, multiplied with its material's.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// The key of the model that lies along it instead of a shape: empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// One stands after another, not bent with the line.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeats: bool,
    /// How far from one to the next, in metres: 0 for as long as it is.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub every: f32,
    /// As long as it's made, or as far apart: not stretched for a whole number to fit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub loose: bool,
    /// Each stands as the line's entity is turned, not the way the line goes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub straight: bool,
    /// How far the model's turned first, in degrees: none for its long side to go along.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub turned: Option<f32>,
    /// How many times as big as it's made.
    #[serde(with = "crate::short", skip_serializing_if = "is_as_made")]
    pub scale: f32,
    /// It's gone through, though its line's solid.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_solid: bool,
    /// It throws no shadow.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_shadow: bool,
}

fn is_as_made(scale: &f32) -> bool {
    *scale == 1.0
}

fn is_none(value: &f32) -> bool {
    *value == 0.0
}

fn is_on_it(beside: &[f32; 2]) -> bool {
    *beside == [0.0; 2]
}

impl Default for Along3 {
    fn default() -> Self {
        Self::new(Runs3::Road)
    }
}

impl Along3 {
    /// One as it's made first.
    pub fn new(is: Runs3) -> Self {
        Self {
            name: is.name().to_string(),
            is,
            size: is.size(),
            beside: [0.0; 2],
            material: String::new(),
            colour: crate::in3d::Shape3::default().colour,
            file: String::new(),
            repeats: false,
            every: 0.0,
            loose: false,
            straight: false,
            turned: None,
            scale: 1.0,
            not_solid: false,
            no_shadow: false,
        }
    }

    /// The model whose key is `file`, called `name`: one after another, its long side along
    /// the line.
    pub fn mine(name: &str, file: &str) -> Self {
        Self {
            name: name.to_string(),
            file: file.to_string(),
            repeats: true,
            colour: [1.0; 3],
            ..Self::new(Runs3::Wall)
        }
    }

    /// Has it wear the material whose file's key is `material`: its grey, that would only
    /// darken it, goes.
    pub fn wear(&mut self, material: &str) {
        let made = crate::in3d::Shape3::default().colour;
        if self.material.is_empty() && !material.is_empty() && self.colour == made {
            self.colour = [1.0; 3];
        }
        self.material = material.to_string();
    }

    /// What's wrong with it, in words, if anything is.
    pub(crate) fn problem(&self) -> Option<String> {
        let fits = |v: &f32| (SIZES[0]..=1_000.0).contains(v);
        if !self.size.iter().all(fits) {
            return Some("what lies along a line is from 1 mm to 1000 m wide and high".into());
        }
        if !self.beside.iter().all(|v| v.abs() <= 1_000.0) {
            return Some("what lies along a line is at most 1000 m beside it".into());
        }
        let is_far = |v: f32| (0.0..=10_000.0).contains(&v);
        let is_sized = (0.001..=1_000.0).contains(&self.scale)
            && self.turned.unwrap_or_default().abs() <= 360.0;
        if !is_far(self.every) || !is_sized {
            return Some("how a model lies along a line is ordinary numbers".into());
        }
        let is_colour = self.colour.iter().all(|v| (0.0..=1.0).contains(v));
        (!is_colour)
            .then(|| "the colour of what lies along a line is three numbers from 0 to 1".into())
    }
}

/// The triangles of one thing along a line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ran3 {
    /// Where each corner is, which way it's lit as facing, and where on the picture it is,
    /// in metres right and up.
    pub corners: Vec<(V3, V3, [f32; 2])>,
    /// Three for each triangle, clockwise from outside.
    pub each: Vec<[u32; 3]>,
}

/// A line's places, and what's made of what lies along it.
#[derive(Debug, Clone)]
pub struct Laid3 {
    /// The line's places.
    pub stops: Arc<[Stop3]>,
    /// How long the line is.
    pub long: f32,
    /// One for each thing along it: empty for a model.
    pub ran: Vec<Ran3>,
    /// How each lies that's a model that's known.
    pub mine: Vec<Option<Mine3>>,
    /// How many triangles each has.
    counts: Vec<usize>,
    /// All of it, to be met by a line.
    pub(crate) shell: Option<Arc<Shell3>>,
    /// What's solid of it.
    pub(crate) solid: Option<Arc<Shell3>>,
}

/// A side of what runs along: from one place of its outline to the next, which way each
/// is turned, and where on the picture they are.
struct Side {
    ends: [[f32; 2]; 2],
    outs: [[f32; 2]; 2],
    /// How far across the picture, and whether the line goes up it, or right or left.
    on: [f32; 2],
    goes: Goes,
}

#[derive(Clone, Copy)]
enum Goes {
    Up,
    Right,
    Left,
}

fn sides_of(own: &Along3) -> Vec<Side> {
    let [w, h] = own.size;
    let half = 0.5 * w;
    if own.is == Runs3::Pipe {
        let at = |n: usize| {
            let turn = std::f32::consts::TAU * n as f32 / ROUND as f32;
            let out = [turn.sin(), turn.cos()];
            ([half * out[0], 0.5 * h + 0.5 * h * out[1]], out)
        };
        let round = std::f32::consts::PI * 0.5 * (w + h);
        return (0..ROUND)
            .map(|n| {
                let ((a, out_a), (b, out_b)) = (at(n), at(n + 1));
                let on = [n, n + 1].map(|n| round * n as f32 / ROUND as f32);
                Side {
                    ends: [a, b],
                    outs: [out_a, out_b],
                    on,
                    goes: Goes::Up,
                }
            })
            .collect();
    }
    let flat = |a: [f32; 2], b: [f32; 2], out: [f32; 2], on: [f32; 2], goes: Goes| {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let strips = (long / STRIP).ceil().clamp(1.0, 24.0) as usize;
        let at = move |n: usize| {
            let share = n as f32 / strips as f32;
            let mix = |a: f32, b: f32| a + (b - a) * share;
            ([mix(a[0], b[0]), mix(a[1], b[1])], mix(on[0], on[1]))
        };
        (0..strips).map(move |n| {
            let ((a, on_a), (b, on_b)) = (at(n), at(n + 1));
            Side {
                ends: [a, b],
                outs: [out; 2],
                on: [on_a, on_b],
                goes,
            }
        })
    };
    let top = match own.is {
        Runs3::Wall => (Goes::Right, [half, -half]),
        _ => (Goes::Up, [-half, half]),
    };
    let (up, down) = ([0.0, 1.0], [0.0, -1.0]);
    let mut all: Vec<Side> = Vec::new();
    all.extend(flat([-half, h], [half, h], up, top.1, top.0));
    all.extend(flat(
        [half, h],
        [half, 0.0],
        [1.0, 0.0],
        [h, 0.0],
        Goes::Right,
    ));
    all.extend(flat(
        [half, 0.0],
        [-half, 0.0],
        down,
        [half, -half],
        Goes::Up,
    ));
    all.extend(flat(
        [-half, 0.0],
        [-half, h],
        [-1.0, 0.0],
        [0.0, h],
        Goes::Left,
    ));
    all
}

/// Which way's up for what stands at `stop`: straight up for what stands on the ground,
/// and away from the line for a pipe or where it goes up or down steeply.
pub(crate) fn up_at(stop: &Stop3, is: Runs3) -> V3 {
    let away = cross(stop.ahead, stop.right);
    if is == Runs3::Pipe {
        return away;
    }
    let level = stop.ahead[0].hypot(stop.ahead[2]);
    let share = ((level - 0.2) / 0.3).clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    let up = [0, 1, 2].map(|n| away[n] * (1.0 - share) + f32::from(u8::from(n == 1)) * share);
    let long = length(up).max(1.0e-6);
    up.map(|v| v / long)
}

/// Where a line beside this one goes, `x` to its right and `y` up: where it would run back
/// over itself inside a bend, it turns there instead.
fn rail(stops: &[Stop3], ups: &[V3], [x, y]: [f32; 2], closed: bool) -> Vec<V3> {
    let place = |(stop, up): (&Stop3, &V3)| along(along(stop.at, stop.across, x), *up, y);
    let mut at: Vec<V3> = stops.iter().zip(ups).map(place).collect();
    if x.abs() < 1.0e-4 {
        return at;
    }
    let count = at.len();
    let ahead: Vec<V3> = stops.iter().map(|stop| stop.ahead).collect();
    if closed && count > 3 {
        // Once more round, so its first place is like any other.
        let round: Vec<V3> = at.iter().chain(&at[1..]).copied().collect();
        let ways: Vec<V3> = ahead.iter().chain(&ahead[1..]).copied().collect();
        let mut round = round;
        unfold(&mut round, &ways, 4.0 * x.abs());
        let half = count / 2;
        for (n, at) in at.iter_mut().enumerate() {
            *at = if n < half {
                round[n + count - 1]
            } else {
                round[n]
            };
        }
        return at;
    }
    unfold(&mut at, &ahead, 4.0 * x.abs());
    at
}

/// Has what runs back over itself, seen from above, meet itself at one place instead:
/// where that's no farther than `most` along it, or it's no small fold.
fn unfold(at: &mut [V3], ahead: &[V3], most: f32) {
    let count = at.len();
    let is_back = |at: &[V3], n: usize| {
        let by = along(at[n + 1], at[n], -1.0);
        let way = along(ahead[n], ahead[n + 1], 1.0);
        by[0] * way[0] + by[2] * way[2] < -1.0e-7
    };
    let mut n = 0;
    while n + 1 < count {
        if !is_back(at, n) {
            n += 1;
            continue;
        }
        let first = n;
        let mut last = n;
        while last + 2 < count && is_back(at, last + 1) {
            last += 1;
        }
        let found = crossing(at, first, last + 1);
        let (a, b) = found.map_or((first, last + 1), |(a, b, _)| (a + 1, b));
        let bits = at[a..=b].windows(2);
        let far: f32 = bits.map(|two| length(along(two[1], two[0], -1.0))).sum();
        if far > most {
            n = last + 1;
            continue;
        }
        // Never crossing, all of what goes back is at its middle.
        let share = 1.0 / (b + 1 - a) as f32;
        let middle = at[a..=b]
            .iter()
            .fold([0.0; 3], |sum, on| along(sum, *on, share));
        let [x, z] = found.map_or([middle[0], middle[2]], |(.., on)| on);
        at[a..=b].fill([x, middle[1], z]);
        n = b.max(last + 1);
    }
}

/// The nearest bits before `first` and after `last` that cross from above: their numbers,
/// and where.
fn crossing(at: &[V3], first: usize, last: usize) -> Option<(usize, usize, [f32; 2])> {
    const FAR: usize = 160;
    let meet = |a: usize, b: usize| {
        let flat = |n: usize| [at[n][0], at[n][2]];
        let ([p, q], [r, s]) = ([flat(a), flat(a + 1)], [flat(b), flat(b + 1)]);
        let one = [q[0] - p[0], q[1] - p[1]];
        let two = [s[0] - r[0], s[1] - r[1]];
        let off = [r[0] - p[0], r[1] - p[1]];
        let under = one[0] * two[1] - one[1] * two[0];
        if under.abs() < 1.0e-12 {
            return None;
        }
        let share = (off[0] * two[1] - off[1] * two[0]) / under;
        let other = (off[0] * one[1] - off[1] * one[0]) / under;
        let is_on = |v: f32| (-1.0e-4..=1.0001).contains(&v);
        (is_on(share) && is_on(other)).then(|| [p[0] + one[0] * share, p[1] + one[1] * share])
    };
    let befores = first.min(FAR);
    let afters = at.len().saturating_sub(last + 1).min(FAR);
    // The nearest two, whichever way.
    for sum in 0..befores + afters {
        for back in 0..=sum.min(befores.saturating_sub(1)) {
            let on = sum - back;
            if back >= befores || on >= afters {
                continue;
            }
            let (a, b) = (first - 1 - back, last + on);
            if let Some(found) = meet(a, b) {
                return Some((a, b, found));
            }
        }
    }
    None
}

impl Ran3 {
    /// `own` along `stops`.
    fn of(stops: &[Stop3], closed: bool, own: &Along3) -> Self {
        let mut made = Self::default();
        if stops.len() < 2 {
            return made;
        }
        let ups: Vec<V3> = stops.iter().map(|stop| up_at(stop, own.is)).collect();
        // Two at one turn go up to the same place.
        let mut lifts = ups.clone();
        for [a, b] in pairs(stops, closed) {
            let lift = halfway(ups[a], ups[b]);
            (lifts[a], lifts[b]) = (lift, lift);
        }
        let rail = |[x, y]: [f32; 2]| {
            rail(
                stops,
                &lifts,
                [x + own.beside[0], y + own.beside[1]],
                closed,
            )
        };
        // How far along each is, where this lies.
        let middle = rail([0.0; 2]);
        let mut far = vec![0.0_f32];
        for pair in middle.windows(2) {
            let last = far[far.len() - 1];
            far.push(last + length(along(pair[1], pair[0], -1.0)));
        }
        let sides = sides_of(own);
        for side in &sides {
            let rails = side.ends.map(rail);
            let first = made.corners.len() as u32;
            for (n, stop) in stops.iter().enumerate() {
                for (end, rail) in rails.iter().enumerate() {
                    let [x, y] = side.outs[end];
                    let out = along(stop.right.map(|v| v * x), ups[n], y);
                    let out = along(out, stop.ahead, -dot(out, stop.ahead));
                    let long = length(out).max(1.0e-6);
                    let on = match side.goes {
                        Goes::Up => [side.on[end], far[n]],
                        Goes::Right => [far[n], side.on[end]],
                        Goes::Left => [-far[n], side.on[end]],
                    };
                    made.corners.push((rail[n], out.map(|v| v / long), on));
                }
            }
            for n in 0..stops.len() as u32 - 1 {
                let [a, b, c, d] = [0, 1, 2, 3].map(|k| first + 2 * n + k);
                made.three([a, c, b]);
                made.three([b, c, d]);
            }
        }
        if !closed {
            for (n, sign) in [(0, -1.0), (stops.len() - 1, 1.0)] {
                let out = stops[n].ahead.map(|v| v * sign);
                made.end(&sides, |at| rail(at)[n], out);
            }
        }
        made
    }

    /// The triangle through three of its corners, turned as they're lit: none with no
    /// size.
    fn three(&mut self, three: [u32; 3]) {
        let [a, b, c] = three.map(|n| self.corners[n as usize]);
        let out = cross(along(b.0, a.0, -1.0), along(c.0, a.0, -1.0));
        let longest = [(a, b), (b, c), (c, a)]
            .map(|(p, q)| length(along(p.0, q.0, -1.0)))
            .into_iter()
            .fold(0.0, f32::max);
        if length(out) <= 1.0e-5 * longest.max(1.0e-3) {
            return;
        }
        let lit = along(along(a.1, b.1, 1.0), c.1, 1.0);
        let [a, b, c] = three;
        let is_out = dot(out, lit) > 0.0;
        self.each.push(if is_out { [a, b, c] } else { [a, c, b] });
    }

    /// Closes it where it ends, `out`.
    fn end(&mut self, sides: &[Side], at: impl Fn([f32; 2]) -> V3, out: V3) {
        let count = sides.len() as f32;
        let middle = sides.iter().fold([0.0; 2], |sum, side| {
            [0, 1].map(|n| sum[n] + side.ends[0][n] / count)
        });
        let first = self.corners.len() as u32;
        let is_back = f32::from(u8::from(dot(out, [0.0, 0.0, 1.0]) < 0.0)) * 2.0 - 1.0;
        let mut corner = |on: [f32; 2]| {
            self.corners.push((at(on), out, [on[0] * is_back, on[1]]));
        };
        corner(middle);
        sides.iter().for_each(|side| corner(side.ends[0]));
        let count = sides.len() as u32;
        for n in 0..count {
            self.three([first, first + 1 + n, first + 1 + (n + 1) % count]);
        }
    }
}

impl Laid3 {
    /// Which of what lies along it a line from its own place `from` meets first, going
    /// `way`: its number.
    pub fn met(&self, from: V3, way: V3) -> Option<usize> {
        let met = self.shell.as_ref()?.shell().meets(from, way)?;
        let mut before = 0;
        self.counts.iter().position(|count| {
            before += count;
            (met.which as usize) < before
        })
    }

    /// What `all` make along a line that goes through `stops`, `known` saying which model
    /// each is that's one.
    pub(crate) fn of(
        stops: Vec<Stop3>,
        closed: bool,
        all: &[Along3],
        known: &[Option<Arc<Shell3>>],
    ) -> Self {
        let stops: Arc<[Stop3]> = stops.into();
        let shells = all.iter().zip(known);
        let ran: Vec<Ran3> = all
            .iter()
            .map(|own| {
                if own.file.is_empty() {
                    Ran3::of(&stops, closed, own)
                } else {
                    Ran3::default()
                }
            })
            .collect();
        let mine: Vec<Option<Mine3>> = shells
            .map(|(own, shell)| {
                let shell = shell.as_ref().filter(|_| stops.len() > 1)?.shell();
                let count = shell.triangles().len();
                Some(Mine3::of(&stops, closed, own, shell.bounds(), count))
            })
            .collect();
        // Each one's triangles.
        let each: Vec<Vec<[V3; 3]>> = ran
            .iter()
            .zip(mine.iter().zip(known))
            .map(|(ran, mine)| match mine {
                (Some(mine), Some(shell)) => {
                    let own = shell.shell().triangles();
                    let corners: Vec<Own3> = own
                        .iter()
                        .flatten()
                        .map(|at| (*at, [0.0, 1.0, 0.0], [0.0; 6]))
                        .collect();
                    let threes: Vec<[u32; 3]> = (0..own.len() as u32)
                        .map(|n| [3 * n, 3 * n + 1, 3 * n + 2])
                        .collect();
                    let (corners, threes) = mine.lay(&corners, &threes);
                    let at = |n: u32| corners[n as usize].0;
                    threes.iter().map(|three| three.map(at)).collect()
                }
                _ => {
                    let at = |n: u32| ran.corners[n as usize].0;
                    ran.each.iter().map(|three| three.map(at)).collect()
                }
            })
            .collect();
        let shell = |which: &dyn Fn(&Along3) -> bool| {
            let of = each.iter().zip(all).filter(|(_, own)| which(own));
            let triangles: Vec<[V3; 3]> = of.flat_map(|(each, _)| each).copied().collect();
            (!triangles.is_empty())
                .then(|| Arc::new(Shell3::that_stays(models::Shell::new(triangles))))
        };
        let whole = shell(&|_| true);
        let solid = if all.iter().any(|own| own.not_solid) {
            shell(&|own| !own.not_solid)
        } else {
            whole.clone()
        };
        Self {
            long: stops.last().map_or(0.0, |stop| stop.far),
            counts: each.iter().map(Vec::len).collect(),
            stops,
            ran,
            mine,
            shell: whole,
            solid,
        }
    }
}
