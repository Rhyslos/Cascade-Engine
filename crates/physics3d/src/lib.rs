//! Cascade's own 3D physics: bodies that fall, stack, roll, float and tumble.
//! It knows nothing of entities, levels or game code; whoever uses it puts
//! bodies in a space, steps it, and reads where they went.
//!
//! The same start, build and calls go the same way on every computer.
//!
//! What's likely to grow is made of parts with one way in: a shape answers
//! [`shapes::Convex`], and something that pushes things [`forces::Force`].

// Tests may use the computer's own sines: nothing they check has to be the same
// to the last bit everywhere but the noted fingerprint, which uses none.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod areas;
pub mod asking;
pub mod body;
mod boxes;
pub mod breaking;
pub mod carving;
mod flow;
pub mod forces;
pub mod general;
pub mod ground;
mod joins;
pub mod joints;
mod lanes;
pub mod maths;
pub mod outlines;
pub mod ripples;
pub mod shapes;
pub mod solids;
mod solver;
pub mod space;
pub mod spinning;
pub mod tanks;
pub mod touching;
mod tree;
pub mod walker;
pub mod waves;
pub mod wrapping;
