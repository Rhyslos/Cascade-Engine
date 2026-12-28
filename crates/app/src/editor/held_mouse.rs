//! The mouse held by a game whose camera it turns: kept in place and out of
//! sight, only how far it moves told on. In the editor a click on the game's
//! picture gives it to the game and Esc takes it back; a game on its own has it
//! while its window's in front.

use super::Editor;
use super::view3d::moved_by;
use eframe::egui;

/// How far the arrow may stray, in points, before it's put back.
const STRAYS: f32 = 60.0;

/// Holds the arrow where it is, or lets it go, back at `from`.
pub(super) fn hold_arrow(ctx: &egui::Context, holds: bool, from: Option<egui::Pos2>) {
    // Locked to its one pixel on Windows, some mice freeze the window for as
    // long as it's held: there `keep_arrow` puts it back instead.
    if !cfg!(windows) {
        let grab = if holds {
            egui::CursorGrab::Locked
        } else {
            egui::CursorGrab::None
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(grab));
    }
    if !holds && let Some(at) = from {
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(at));
    }
}

/// Puts a held arrow back at `from` once it's strayed, where it isn't locked.
pub(super) fn keep_arrow(ctx: &egui::Context, from: Option<egui::Pos2>) {
    if cfg!(windows)
        && let Some(from) = from
        && strayed(from, ctx.input(|i| i.pointer.latest_pos()))
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(from));
    }
}

/// Whether the arrow, `now` out of the window or somewhere in it, is too far
/// from where it's held.
fn strayed(from: egui::Pos2, now: Option<egui::Pos2>) -> bool {
    now.is_none_or(|now| now.distance(from) > STRAYS)
}

/// Whether the game holds the mouse.
#[derive(Debug, Default)]
pub(super) struct HeldMouse {
    held: bool,
    /// Where the pointer was, and goes back to.
    from: Option<egui::Pos2>,
    /// A screen shown has something to click: the player has the mouse back.
    pub(super) needed: bool,
    /// Given back for a screen, to be taken again once that's gone.
    lent: bool,
    /// Where the game's picture is.
    pub(super) picture: Option<egui::Rect>,
}

impl HeldMouse {
    /// Whether the game has it now.
    pub(super) fn is_held(&self) -> bool {
        self.held
    }

    /// Where `at` is on the game's picture, from its middle, right and up, half
    /// its height being 1: always the middle while the game has the mouse.
    pub(super) fn place_of(&self, at: egui::Pos2) -> Option<[f32; 2]> {
        if self.held {
            return Some([0.0; 2]);
        }
        let picture = self.picture.filter(|p| p.contains(at))?;
        let from = at - picture.center();
        let half = 0.5 * picture.height().max(1.0);
        Some([from.x / half, -from.y / half])
    }

    /// Whether a click at `at` is the game's.
    pub(super) fn hears(&self, at: egui::Pos2) -> bool {
        self.held || self.picture.is_some_and(|p| p.contains(at))
    }
}

impl Editor {
    /// Gives the game the mouse, or takes it back: `may` it have it at all now?
    pub(super) fn hold_mouse(&mut self, ui: &egui::Ui, may: bool) {
        let wants = may && self.in_3d() && self.world.wants_mouse3();
        let (escape, clicked) = ui.input(|i| {
            let at = i.pointer.interact_pos();
            (
                i.key_pressed(egui::Key::Escape),
                at.filter(|_| i.pointer.any_pressed()),
            )
        });
        let mouse = &mut self.held_mouse;
        let was_lent = mouse.lent;
        let begins = clicked.filter(|at| mouse.picture.is_some_and(|p| p.contains(*at)));
        mouse.lent = wants && !escape && mouse.needed && (mouse.held || mouse.lent);
        let holds = if mouse.needed {
            false
        } else if self.alone.is_some() {
            wants
        } else {
            wants && !escape && (mouse.held || begins.is_some() || was_lent)
        };
        if holds {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            if mouse.held {
                let middle = mouse.picture.map(|p| p.center());
                keep_arrow(ui.ctx(), mouse.from.or(middle));
                self.devices.set_pointer([0.0; 2]);
                let egui::Vec2 { x, y } = ui.input(|i| moved_by(&i.pointer));
                self.devices.move_mouse([x, y]);
            }
        }
        if holds == mouse.held {
            return;
        }
        mouse.held = holds;
        if let Some(alone) = &mut self.alone {
            alone.holds_mouse = holds;
            return;
        }
        if holds {
            mouse.from = begins;
        }
        let from = if holds { mouse.from } else { mouse.from.take() };
        hold_arrow(ui.ctx(), holds, from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_arrow_is_put_back_once_it_strays_or_leaves_the_window() {
        let from = egui::pos2(300.0, 200.0);
        assert!(!strayed(from, Some(egui::pos2(340.0, 200.0))));
        assert!(strayed(from, Some(egui::pos2(300.0, 290.0))));
        assert!(strayed(from, None));
    }

    #[test]
    fn where_the_mouse_is_goes_by_the_pictures_height_and_held_its_the_middle() {
        let mut mouse = HeldMouse {
            picture: Some(egui::Rect::from_min_size(
                egui::pos2(100.0, 50.0),
                egui::vec2(400.0, 200.0),
            )),
            ..HeldMouse::default()
        };
        assert_eq!(mouse.place_of(egui::pos2(300.0, 150.0)), Some([0.0, 0.0]));
        assert_eq!(mouse.place_of(egui::pos2(500.0, 50.0)), Some([2.0, 1.0]));
        assert_eq!(mouse.place_of(egui::pos2(50.0, 50.0)), None);
        mouse.held = true;
        assert_eq!(mouse.place_of(egui::pos2(50.0, 50.0)), Some([0.0, 0.0]));
    }
}
