//! Where two boxes touch: looked at along the ways out of their sides and the
//! ways across an edge of each, the pushing goes along the one they're least
//! into each other by.

use crate::maths::{M3, V3, within};
use crate::shapes::{Convex, Shape, Side};
use crate::touching::{MARGIN, Point, SLOP, Touch, lie};

/// An edge pushes only if it's better than the best side by more than this, so
/// what lies flat isn't pushed at a corner.
const EDGE_BY: f32 = SLOP;
/// The second's side is pushed along only if better by more than this.
const SECOND_BY: f32 = 0.1 * SLOP;

/// Where the boxes touch, `apart` from the first's middle to the second's.
pub(crate) fn touch(half_a: V3, turn_a: &M3, half_b: V3, turn_b: &M3, apart: V3) -> Touch {
    let (a, b) = (half_a.three(), half_b.three());
    // How the second's ways lie along the first's.
    let mut lies = [[0.0f32; 3]; 3];
    let mut size = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            lies[i][j] = turn_a.ways[i].dot(turn_b.ways[j]);
            size[i][j] = lies[i][j].abs();
        }
    }
    let from_a = turn_a.back(apart).three();
    let from_b = turn_b.back(apart).three();
    let (mut side_a, mut axis_a) = (f32::NEG_INFINITY, 0);
    for i in 0..3 {
        let [x, y, z] = size[i];
        let gap = from_a[i].abs() - (a[i] + b[0] * x + b[1] * y + b[2] * z);
        if gap > side_a {
            (side_a, axis_a) = (gap, i);
        }
    }
    if side_a > MARGIN {
        return Touch::NONE;
    }
    let (mut side_b, mut axis_b) = (f32::NEG_INFINITY, 0);
    for j in 0..3 {
        let reach = a[0] * size[0][j] + a[1] * size[1][j] + a[2] * size[2][j];
        let gap = from_b[j].abs() - (b[j] + reach);
        if gap > side_b {
            (side_b, axis_b) = (gap, j);
        }
    }
    if side_b > MARGIN {
        return Touch::NONE;
    }
    let (mut edge, mut edges) = (f32::NEG_INFINITY, (0, 0));
    for i in 0..3 {
        let (i1, i2) = ((i + 1) % 3, (i + 2) % 3);
        for j in 0..3 {
            let across = 1.0 - lies[i][j] * lies[i][j];
            // Nearly along each other they tell nothing the sides don't.
            if across < 0.0025 {
                continue;
            }
            let (j1, j2) = ((j + 1) % 3, (j + 2) % 3);
            let far = (from_a[i2] * lies[i1][j] - from_a[i1] * lies[i2][j]).abs();
            let reach_a = a[i1] * size[i2][j] + a[i2] * size[i1][j];
            let reach_b = b[j1] * size[i][j2] + b[j2] * size[i][j1];
            let gap = (far - reach_a - reach_b) / across.sqrt();
            if gap > edge {
                (edge, edges) = (gap, (i, j));
            }
        }
    }
    if edge > MARGIN {
        return Touch::NONE;
    }
    let side = if side_b > side_a { side_b } else { side_a };
    if edge > side + EDGE_BY {
        return on_edges(a, turn_a, b, turn_b, apart, edges, edge);
    }
    let shape = |half: V3| Shape::Box { half, rounded: 0.0 };
    if side_b > side_a + SECOND_BY {
        lie_on(
            &shape(half_b),
            turn_b,
            axis_b,
            &shape(half_a),
            turn_a,
            -apart,
        )
        .turned_round(-apart)
    } else {
        lie_on(
            &shape(half_a),
            turn_a,
            axis_a,
            &shape(half_b),
            turn_b,
            apart,
        )
    }
}

/// The second lying on the first's side along `axis`.
fn lie_on(first: &Shape, turn: &M3, axis: usize, second: &Shape, other: &M3, apart: V3) -> Touch {
    let out = turn.ways[axis];
    let out = if out.dot(apart) < 0.0 { -out } else { out };
    let (mut flat, mut on) = (Side::default(), Side::default());
    first.side(turn.back(out), &mut flat);
    second.side(-other.back(out), &mut on);
    let flat = flat.stood(V3::ZERO, turn);
    let on = on.stood(apart, other);
    lie(&flat, &on, 0.0, 0.0)
}

/// An edge of each across the other.
fn on_edges(
    a: [f32; 3],
    turn_a: &M3,
    b: [f32; 3],
    turn_b: &M3,
    apart: V3,
    (i, j): (usize, usize),
    gap: f32,
) -> Touch {
    let (along_a, along_b) = (turn_a.ways[i], turn_b.ways[j]);
    let way = along_a.cross(along_b).direction().0;
    let way = if way.dot(apart) < 0.0 { -way } else { way };
    // The middle of the edge of each that faces the other.
    let (mut on_a, mut on_b) = (V3::ZERO, apart);
    let mut name = 1 << 24 | (i as u32) << 8 | (j as u32) << 10;
    for k in 0..3 {
        let (up_a, up_b) = (turn_a.ways[k].dot(way) > 0.0, turn_b.ways[k].dot(way) > 0.0);
        if k != i {
            on_a += turn_a.ways[k] * if up_a { a[k] } else { -a[k] };
            name |= u32::from(up_a) << k;
        }
        if k != j {
            on_b += turn_b.ways[k] * if up_b { -b[k] } else { b[k] };
            name |= u32::from(up_b) << (3 + k);
        }
    }
    let between = on_b - on_a;
    let lean = along_a.dot(along_b);
    let over = 1.0 / (1.0 - lean * lean);
    let (from_a, from_b) = (along_a.dot(between), along_b.dot(between));
    let s = within((from_a - lean * from_b) * over, -a[i], a[i]);
    let t = within((lean * from_a - from_b) * over, -b[j], b[j]);
    let at = (on_a + along_a * s + on_b + along_b * t) * 0.5;
    Touch::at_one(way, Point { at, gap, name })
}
