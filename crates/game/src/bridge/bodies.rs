//! Bodies as game code meets them: each tick, before it runs, the physics
//! moves them on.

use super::context::Context;

impl Context {
    /// Moves every body on by a tick.
    pub(super) fn simulate(&mut self) {
        let seconds = self.delta() as f32;
        self.world.tick = seconds;
        let (moved, _) = self.world.step_bodies(seconds, self.per_unit);
        self.changed.extend(moved);
    }
}
