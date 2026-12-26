//! Cascade's own 2D physics: bodies that fall, stack, roll, swing and
//! break. It knows nothing of entities, levels or game code; whoever uses
//! it puts bodies in a space, steps it, and reads where they went.
//!
//! The same start, build and calls go the same way on every computer.

pub mod areas;
pub mod asking;
pub mod body;
pub mod breaking;
pub mod cutting;
mod four;
mod fours;
pub mod joints;
pub mod maths;
pub mod reaching;
pub mod shapes;
mod solver;
pub mod space;
mod touching;
mod tree;

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod asking_tests;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod joints_tests;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod scenes_tests;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod shapes_tests;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod soak_tests;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod touching_tests;

/// How many random cases a test tries: the same ones every time, so it never
/// fails on one computer and passes on another.
#[cfg(test)]
fn same_cases(cases: u32) -> proptest::test_runner::Config {
    proptest::test_runner::Config {
        rng_seed: proptest::test_runner::RngSeed::Fixed(2_026),
        failure_persistence: None,
        ..proptest::test_runner::Config::with_cases(cases)
    }
}
