//! A model's triangles laid out for asking what a line meets.

use crate::model::{Model, V3, cross, dot, less};

/// How few triangles are looked at one by one.
const FEW: usize = 8;

/// A box round some of the triangles.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Room {
    low: V3,
    high: V3,
    /// Its first triangle and how many, or where its two halves are: the
    /// second's number, the first being next to it.
    first: u32,
    count: u32,
}

/// A model's triangles, in a tree of boxes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shell {
    triangles: Vec<[V3; 3]>,
    /// Which each was as they were given.
    which: Vec<u32>,
    rooms: Vec<Room>,
    bounds: [V3; 2],
}

/// Where a line meets a triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Met {
    /// How much of the line's way it is there.
    pub far: f32,
    /// The way the triangle faces, not of any length.
    pub out: V3,
    /// Which triangle, as they were given.
    pub which: u32,
}

fn bounds_of(triangles: &[(u32, [V3; 3])]) -> [V3; 2] {
    let start = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    triangles
        .iter()
        .flat_map(|(_, t)| t)
        .fold(start, |[low, high], at| {
            [
                [0, 1, 2].map(|n| low[n].min(at[n])),
                [0, 1, 2].map(|n| high[n].max(at[n])),
            ]
        })
}

impl Shell {
    /// `model`'s.
    pub fn of(model: &Model) -> Self {
        let triangles = model.parts.iter().flat_map(|part| {
            let at = |n: u32| part.corners[n as usize].at;
            part.triangles.iter().map(move |t| t.map(at))
        });
        Self::new(triangles.collect())
    }

    /// One of these, each with its corners clockwise seen from outside.
    pub fn new(triangles: Vec<[V3; 3]>) -> Self {
        let mut triangles: Vec<(u32, [V3; 3])> = (0..).zip(triangles).collect();
        let mut rooms = Vec::with_capacity(triangles.len() / 2);
        let bounds = if triangles.is_empty() {
            [[0.0; 3]; 2]
        } else {
            bounds_of(&triangles)
        };
        // Halved along its longest side again and again, each half's room
        // right after its whole's.
        let mut waiting = vec![(0, triangles.len(), usize::MAX)];
        while let Some((from, to, whole)) = waiting.pop() {
            if from == to {
                break;
            }
            let own = rooms.len();
            if let Some(Room { first, .. }) = rooms.get_mut(whole) {
                *first = own as u32;
            }
            let part = &mut triangles[from..to];
            let [low, high] = bounds_of(part);
            let room = |first, count| Room {
                low,
                high,
                first,
                count,
            };
            if part.len() <= FEW {
                rooms.push(room(from as u32, part.len() as u32));
                continue;
            }
            let long = less(high, low);
            let axis = (0..3).fold(0, |a, n| if long[n] > long[a] { n } else { a });
            let half = part.len() / 2;
            let middle = |(_, t): &(u32, [V3; 3])| t[0][axis] + t[1][axis] + t[2][axis];
            part.select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
            rooms.push(room(0, 0));
            // The first half is next; the second says where it came.
            waiting.push((from + half, to, own));
            waiting.push((from, from + half, usize::MAX));
        }
        let (which, triangles) = triangles.into_iter().unzip();
        Self {
            triangles,
            which,
            rooms,
            bounds,
        }
    }

    /// Its least and its greatest corner.
    pub fn bounds(&self) -> [V3; 2] {
        self.bounds
    }

    /// Its triangles.
    pub fn triangles(&self) -> &[[V3; 3]] {
        &self.triangles
    }

    /// The first triangle met from its front by a line from `from` along `way`.
    pub fn meets(&self, from: V3, way: V3) -> Option<Met> {
        let over = way.map(|v| 1.0 / v);
        let enters = |room: &Room| {
            let (mut near, mut far) = (0.0f32, f32::INFINITY);
            for n in 0..3 {
                let [a, b] = [room.low[n], room.high[n]].map(|side| (side - from[n]) * over[n]);
                // A line along the side itself tells nothing.
                if a.is_nan() || b.is_nan() {
                    continue;
                }
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            (near <= far * 1.000_01).then_some(near)
        };
        let mut best: Option<Met> = None;
        let mut waiting: Vec<u32> = Vec::with_capacity(32);
        if !self.rooms.is_empty() {
            waiting.push(0);
        }
        while let Some(at) = waiting.pop() {
            let room = &self.rooms[at as usize];
            let is_nearer = enters(room).is_some_and(|near| best.is_none_or(|b| near < b.far));
            if !is_nearer {
                continue;
            }
            if room.count == 0 {
                waiting.extend([room.first, at + 1]);
                continue;
            }
            let few = room.first as usize..(room.first + room.count) as usize;
            for (three, which) in self.triangles[few.clone()].iter().zip(&self.which[few]) {
                if let Some((far, out)) = met(from, way, three)
                    && best.is_none_or(|b| far < b.far)
                {
                    let which = *which;
                    best = Some(Met { far, out, which });
                }
            }
        }
        best
    }
}

/// How much of `way` from `from` the triangle is met at from its front, and the
/// way it faces.
fn met(from: V3, way: V3, [a, b, c]: &[V3; 3]) -> Option<(f32, V3)> {
    let (ab, ac) = (less(*b, *a), less(*c, *a));
    let out = cross(ab, ac);
    let towards = -dot(way, out);
    let by = less(from, *a);
    let far = dot(by, out);
    if towards <= 0.0 || far < 0.0 {
        return None;
    }
    let side = cross(by, way);
    let (u, v) = (dot(ac, side), -dot(ab, side));
    (u >= 0.0 && v >= 0.0 && u + v <= towards).then(|| (far / towards, out))
}
