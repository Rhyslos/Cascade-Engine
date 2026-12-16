//! The mouse in game code: an entity's `PointerEntered`, `PointerLeft`,
//! `Clicked`, `DragStarted` and `DragEnded` (worked out in
//! `crate::pointing`), told at the start of a tick after the zones'.
//! A screen's buttons are heard as game-wide events, sent by the bridge
//! once those are told.

use super::context::{Carried, Context, Told};

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    event PointerEntered();
    event PointerLeft();
    event Clicked();
    event DragStarted();
    event DragEnded();
";

impl Context {
    /// What the mouse did to game things since the last tick, added to
    /// the events told this tick (after the zones'). The mouse on a
    /// screen's part points at nothing in the world.
    pub(super) fn point(&mut self) {
        let at = self.frame.pointer;
        let over = match at {
            Some(at) if !self.frame.on_screen => self.world.pointed_at(at, self.per_unit),
            _ => None,
        };
        let pixel = 1.0 / self.per_unit.max(1.0);
        let button = self.frame.button;
        for (id, event) in self.pointing.step(at, over, button, pixel) {
            if self.world.get(id).is_some() {
                self.told.push((
                    id,
                    Told {
                        event: event.name(),
                        carries: Carried::Nothing,
                    },
                ));
            }
        }
    }
}
