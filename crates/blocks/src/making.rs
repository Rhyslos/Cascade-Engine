//! The shapes that are drawn out: a box, a room, stairs, a ramp and a round one, each
//! as wide, high and deep as it's told, standing in the middle of its foot.

use crate::{Block, Face, V3};

/// The most steps stairs have, and the most sides a round one has.
const MOST_STEPS: usize = 200;
const MOST_SIDES: usize = 64;

fn face(ring: &[u32]) -> Face {
    Face {
        rings: vec![ring.to_vec()],
        ..Face::default()
    }
}

/// An outline seen from its right side, forward and up, drawn out to be `wide`.
fn drawn_out(outline: &[[f64; 2]], wide: f64) -> Block {
    let count = outline.len() as u32;
    let half = wide / 2.0;
    let at = |x: f64| move |[z, y]: &[f64; 2]| -> V3 { [x, *y, *z] };
    let mut corners: Vec<V3> = outline.iter().map(at(half)).collect();
    corners.extend(outline.iter().map(at(-half)));
    let round: Vec<u32> = (0..count).collect();
    let back: Vec<u32> = (0..count).rev().map(|n| n + count).collect();
    // Seen from the right, forward is to the left: anticlockwise in the outline's own
    // numbers is clockwise there.
    let mut faces = vec![face(&back), face(&round)];
    for n in 0..count {
        let next = (n + 1) % count;
        faces.push(face(&[n, n + count, next + count, next]));
    }
    let mut made = Block {
        corners,
        faces,
        ..Block::default()
    };
    if made.holds() < 0.0 {
        made.turn_out();
    }
    made
}

impl Block {
    /// Turns it inside out.
    pub(crate) fn turn_out(&mut self) {
        for ring in self.faces.iter_mut().flat_map(|face| &mut face.rings) {
            ring.reverse();
        }
    }

    /// A box.
    pub fn a_box([w, h, d]: V3) -> Self {
        let half = d / 2.0;
        drawn_out(&[[-half, 0.0], [half, 0.0], [half, h], [-half, h]], w)
    }

    /// A box with nothing on top or in it but a floor, its walls and its floor this
    /// `thick`.
    pub fn room(size: V3, thick: f64) -> Self {
        let [w, h, d] = size;
        let thick = thick.min(0.45 * w.min(d)).min(0.9 * h).max(0.001);
        let mut inside = Self::a_box([w - 2.0 * thick, h, d - 2.0 * thick]);
        inside.move_all([0.0, thick, 0.0]);
        Self::a_box(size)
            .cut(&inside)
            .unwrap_or_else(|_| Self::a_box(size))
    }

    /// Stairs that go up forwards, each step about `high`.
    pub fn stairs([w, h, d]: V3, high: f64) -> Self {
        let steps = (h / high.max(0.01)).round().clamp(1.0, MOST_STEPS as f64) as usize;
        let mut outline = vec![[-d / 2.0, 0.0], [d / 2.0, 0.0], [d / 2.0, h]];
        for n in (0..steps).rev() {
            let back = d * (n as f64 / steps as f64 - 0.5);
            outline.push([back, h * (n + 1) as f64 / steps as f64]);
            if n > 0 {
                outline.push([back, h * n as f64 / steps as f64]);
            }
        }
        drawn_out(&outline, w)
    }

    /// A slope that goes up forwards.
    pub fn ramp([w, h, d]: V3) -> Self {
        drawn_out(&[[-d / 2.0, 0.0], [d / 2.0, 0.0], [d / 2.0, h]], w)
    }

    /// A pillar with so many `sides`.
    pub fn round([w, h, d]: V3, sides: usize) -> Self {
        let sides = sides.clamp(3, MOST_SIDES);
        let ring = |y: f64| {
            (0..sides).map(move |n| {
                let turn = std::f64::consts::TAU * (n as f64 + 0.5) / sides as f64;
                [w / 2.0 * turn.sin(), y, d / 2.0 * turn.cos()]
            })
        };
        let corners: Vec<V3> = ring(0.0).chain(ring(h)).collect();
        let count = sides as u32;
        let foot: Vec<u32> = (0..count).rev().collect();
        let top: Vec<u32> = (0..count).map(|n| n + count).collect();
        let mut faces = vec![face(&foot), face(&top)];
        for n in 0..count {
            let next = (n + 1) % count;
            faces.push(face(&[n, next, next + count, n + count]));
        }
        let mut made = Self {
            corners,
            faces,
            ..Self::default()
        };
        if made.holds() < 0.0 {
            made.turn_out();
        }
        let round: Vec<usize> = (2..made.faces.len()).collect();
        made.bend(2, &round);
        made
    }
}
