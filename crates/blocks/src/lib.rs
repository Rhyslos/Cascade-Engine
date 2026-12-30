//! Shapes a level is drawn out of: made of flat faces, pulled about by those, their
//! edges and their corners, cut out of each other and joined.
//!
//! A shape's closed, like something solid: every edge has a face on either side.

mod cutting;
mod faces;
mod making;
mod pulling;
mod walls;

pub use faces::{Block, Face, Laid, Piece, Trouble};
pub use walls::{Corners, Lighting};

/// A place or a way: right, up and forward.
pub type V3 = [f64; 3];

/// Nearer than this, two places are one, in metres.
pub(crate) const NEAR: f64 = 1.0e-5;

pub(crate) fn plus(a: V3, b: V3, times: f64) -> V3 {
    [0, 1, 2].map(|n| a[n] + b[n] * times)
}

pub(crate) fn minus(a: V3, b: V3) -> V3 {
    plus(a, b, -1.0)
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn long(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// `a` a unit long; nothing if it's no way at all.
pub(crate) fn unit(a: V3) -> Option<V3> {
    let far = long(a);
    (far > 1.0e-12).then(|| a.map(|v| v / far))
}

#[cfg(test)]
mod tests;
