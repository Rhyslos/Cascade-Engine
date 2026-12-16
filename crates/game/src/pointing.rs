//! The mouse on game things: which entity it points at, and what that
//! entity hears as the mouse comes and goes, clicks and drags.
//!
//! An entity can be pointed at through its trigger zone, or else its box
//! collider: a coin to pick up, a villager to talk to, a card to drag. Of
//! several under the mouse, the smallest is pointed at, since a small thing
//! on a big one is the one meant. Hidden ones, tiles and lines are never
//! pointed at, and nothing is while the mouse is on a screen's panel,
//! button or pop-up.

use crate::input::ActionState;
use crate::world::{EntityId, World};
use crate::zones::Placed;

/// How far the mouse must move with its button down, in the game's
/// pixels, before a press is a drag rather than a click.
pub const DRAG_PIXELS: f32 = 3.0;

/// What the mouse is doing to game things, kept from tick to tick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pointing {
    /// The entity it's over.
    pub over: Option<EntityId>,
    /// The entity its button went down on, and where, while it's down.
    pub pressed: Option<(EntityId, [f32; 2])>,
    /// Whether that press has become a drag.
    pub dragging: bool,
}

/// One of the events the mouse sends an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerEvent {
    /// The mouse came onto it.
    Entered,
    /// The mouse went off it.
    Left,
    /// Its button went down and came up on it without moving far.
    Clicked,
    /// Its button went down on it and moved far enough to drag.
    DragStarted,
    /// The drag that began on it ended, wherever the mouse is.
    DragEnded,
}

impl PointerEvent {
    /// Its name in game code's `Entity`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Entered => "PointerEntered",
            Self::Left => "PointerLeft",
            Self::Clicked => "Clicked",
            Self::DragStarted => "DragStarted",
            Self::DragEnded => "DragEnded",
        }
    }
}

impl World {
    /// The entity the mouse at `at` (in the world) points at: of those
    /// whose zone, or else box collider, holds it, the smallest; none
    /// hidden. `per_unit` is the game's pixels a unit.
    pub fn pointed_at(&mut self, at: [f32; 2], per_unit: f32) -> Option<EntityId> {
        let size = |a: &crate::grid::Area| (a[1][0] - a[0][0]) * (a[1][1] - a[0][1]);
        let mut found: Vec<(f32, EntityId)> = Vec::new();
        for id in self.having(crate::kinds::Kind::Zone) {
            let Some(zone) = self.get(id).and_then(|e| e.zone.as_ref()) else {
                continue;
            };
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            let shape = zone.placed(&placed);
            if shape.contains(at) {
                let area = match &shape {
                    Placed::Box(a) => size(a),
                    Placed::Circle(_, r) => std::f32::consts::PI * r * r,
                    Placed::Outline(_) => zone.area(&placed).map_or(f32::MAX, |a| size(&a)),
                };
                found.push((area, id));
            }
        }
        let tiny = 0.5 / per_unit.max(1.0);
        let around = [[at[0] - tiny, at[1] - tiny], [at[0] + tiny, at[1] + tiny]];
        for block in self.blocks_in(around, per_unit) {
            let a = block.area;
            let holds =
                a[0][0] <= at[0] && at[0] <= a[1][0] && a[0][1] <= at[1] && at[1] <= a[1][1];
            if holds
                && block.cell.is_none()
                && block.line.is_none()
                && !found.iter().any(|(_, id)| *id == block.entity)
            {
                found.push((size(&a), block.entity));
            }
        }
        found.retain(|(_, id)| !self.hidden(*id));
        found
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, id)| id)
    }
}

impl Pointing {
    /// One tick's mouse: where it points in the world (none off the game),
    /// whether it's on a screen's part, its button, and what it's over
    /// now (`over`, from [`World::pointed_at`]). Gives the events each
    /// entity hears, in order: off the old one, onto the new, then a drag
    /// starting, then the button coming up (a click, or the drag ending).
    /// `pixel` is one game pixel in the world. An entity that's gone is
    /// told nothing: the caller leaves those out.
    pub fn step(
        &mut self,
        at: Option<[f32; 2]>,
        over: Option<EntityId>,
        button: ActionState,
        pixel: f32,
    ) -> Vec<(EntityId, PointerEvent)> {
        let mut told = Vec::new();
        if over != self.over {
            if let Some(old) = self.over {
                told.push((old, PointerEvent::Left));
            }
            if let Some(new) = over {
                told.push((new, PointerEvent::Entered));
            }
            self.over = over;
        }
        if button.pressed
            && self.pressed.is_none()
            && let (Some(on), Some(at)) = (over, at)
        {
            self.pressed = Some((on, at));
            self.dragging = false;
        }
        if let (Some((on, from)), Some(at)) = (self.pressed, at)
            && !self.dragging
            && (at[0] - from[0]).hypot(at[1] - from[1]) >= DRAG_PIXELS * pixel
        {
            self.dragging = true;
            told.push((on, PointerEvent::DragStarted));
        }
        if (button.released || !button.held)
            && let Some((on, _)) = self.pressed.take()
        {
            if self.dragging {
                told.push((on, PointerEvent::DragEnded));
            } else if over == Some(on) {
                told.push((on, PointerEvent::Clicked));
            }
            self.dragging = false;
        }
        told
    }
}

#[cfg(test)]
#[path = "pointing_tests.rs"]
mod tests;
