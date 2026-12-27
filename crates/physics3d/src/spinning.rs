//! Carrying a spin on. Something with nothing pushing it keeps its spin's
//! strength and way in the world while its own ways turn, so how it spins
//! changes by itself: a thrown plank tumbles, and turns over now and then.
//!
//! Five small turns about its own ways, one after another, keep that strength
//! exactly, and lose or make no energy however long it goes on.

use crate::maths::{Turn, V3, v3};

/// Turned by a small turn about its own `axis`, `t` being half its angle's
/// tangent: `store` is its spin's strength about its own ways.
#[inline(always)]
fn about(axis: usize, t: f32, store: &mut V3, turn: &mut Turn) {
    let over = 1.0 / (1.0 + t * t);
    let (c, s) = ((1.0 - t * t) * over, 2.0 * t * over);
    let (v, w) = (turn.v, turn.w);
    let l = *store;
    match axis {
        0 => {
            (store.y, store.z) = (c * l.y + s * l.z, c * l.z - s * l.y);
            turn.v = v3(v.x + t * w, v.y + t * v.z, v.z - t * v.y);
            turn.w = w - t * v.x;
        }
        1 => {
            (store.z, store.x) = (c * l.z + s * l.x, c * l.x - s * l.z);
            turn.v = v3(v.x - t * v.z, v.y + t * w, v.z + t * v.x);
            turn.w = w - t * v.y;
        }
        _ => {
            (store.x, store.y) = (c * l.x + s * l.y, c * l.y - s * l.x);
            turn.v = v3(v.x + t * v.y, v.y - t * v.x, v.z + t * w);
            turn.w = w - t * v.z;
        }
    }
}

/// How something is turned and spins `h` seconds on, with nothing pushing it.
/// `turn` is how its own three ways lie, `hard` how hard it is to turn about
/// each and `ease` one over that.
#[inline]
pub fn carried(turn: Turn, spin: V3, hard: V3, ease: V3, h: f32) -> (Turn, V3) {
    let mut turn = turn;
    let mut store = hard.each_by(turn.back(spin));
    let was = store.length_squared();
    let by = v3(0.25 * h * ease.x, 0.25 * h * ease.y, 0.5 * h * ease.z);
    about(0, by.x * store.x, &mut store, &mut turn);
    about(1, by.y * store.y, &mut store, &mut turn);
    about(2, by.z * store.z, &mut store, &mut turn);
    about(1, by.y * store.y, &mut store, &mut turn);
    about(0, by.x * store.x, &mut store, &mut turn);
    let turn = turn.tidied();
    let spin = turn.turn(ease.each_by(store));
    // Rounding creeps the same way each time: what the way there and back
    // loses is put back.
    if was <= 0.0 {
        return (turn, spin);
    }
    let now = hard.each_by(turn.back(spin)).length_squared();
    (turn, spin * (1.0 + 0.5 * (was - now) / was))
}

/// Whether something `hard` to turn so spins evenly however it's turned, as a
/// ball or a cube does.
pub fn is_even(hard: V3) -> bool {
    let V3 { x, y, z } = hard;
    let near = |a: f32, b: f32| (a - b).abs() <= 0.01 * a;
    near(x, y) && near(x, z)
}

#[cfg(test)]
#[path = "spinning_tests.rs"]
mod tests;
