//! The Changes tab: the review list (`review.rs`) drawn in the bottom
//! panel. A row a change made while playing, oldest first: its name and
//! what it touched, with Keep and Throw away. A click picks the row and
//! what it changed, in the view too. Keep all and Throw all away at the
//! top. Keeping waits for Stop, as the game's level is put back then.

use super::Editor;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, pos2, vec2};

/// What a click in the Changes tab asked for.
enum Asked {
    Pick(usize),
    Keep(usize),
    Throw(usize),
    KeepAll,
    ThrowAll,
}

impl Editor {
    /// Picks change `n` in the list, and what it changed in the level.
    pub(super) fn pick_change(&mut self, n: usize) {
        self.review.picked = Some(n);
        let ids = self.review.entities_of(n, &self.world);
        self.selection.set(ids);
    }

    /// Keeps change `n`: it's made in the level, as an undo step.
    fn keep_change(&mut self, n: usize) {
        if self.running() {
            return;
        }
        let Some(change) = self.review.take(n) else {
            return;
        };
        self.review.apply(&change, &mut self.world);
        let step = format!("Keep: {}", change.name);
        self.commit(&step);
        self.selection.keep_in(&self.world);
        self.message = Some(step);
    }

    /// Keeps every change, oldest first, as one undo step.
    fn keep_all_changes(&mut self) {
        if self.running() {
            return;
        }
        let count = self.review.changes.len();
        while let Some(change) = self.review.take(0) {
            self.review.apply(&change, &mut self.world);
        }
        let step = match count {
            1 => "Keep 1 change made while playing".to_string(),
            n => format!("Keep {n} changes made while playing"),
        };
        self.commit(&step);
        self.selection.keep_in(&self.world);
        self.message = Some(step);
    }

    /// Throws change `n` away: Undo brings it back.
    fn throw_change(&mut self, n: usize) {
        if let Some(name) = self.review.throw_away(n, self.history.steps_made()) {
            self.message = Some(format!("Threw away: {name} (Ctrl + Z brings it back)"));
        }
    }

    /// Throws every change away, newest first, so Undo brings them back
    /// one by one in their places.
    fn throw_all_changes(&mut self) {
        let steps = self.history.steps_made();
        let mut count = 0;
        while let Some(last) = self.review.changes.len().checked_sub(1) {
            self.review.throw_away(last, steps);
            count += 1;
        }
        self.message = Some(format!(
            "Threw away {count} change{} (Ctrl + Z brings them back one by one)",
            if count == 1 { "" } else { "s" }
        ));
    }

    /// The Changes tab over `area`.
    pub(super) fn changes_panel(&mut self, ui: &mut egui::Ui, area: Rect) {
        let running = self.running();
        let mut asked = None;
        let room = area.shrink2(vec2(size::PROBLEM_ROW_PAD, size::GAP));
        let head = Rect::from_min_size(room.min, vec2(room.width(), size::PAGE_BUTTON_H));
        let mut top = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(head)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let said = match (self.review.changes.is_empty(), running) {
            (true, true) => "Change the level while playing: each change waits here.",
            (true, false) => "Changes made while playing wait here, to keep or throw away.",
            (false, true) => "Stop the game to keep them. A click on one picks what it changed.",
            (false, false) => {
                "Keep each change in the level, or throw it away. A click on one picks what it changed."
            }
        };
        match self.play.elsewhere() {
            Some(level) => widgets::label(
                &mut top,
                &super::play::not_kept_in(level),
                text::row(),
                colour::WARNING,
            ),
            None => widgets::label(&mut top, said, text::row(), colour::TEXT_META),
        };
        if !self.review.changes.is_empty() {
            top.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = size::GAP;
                let keep = ui
                    .add_enabled_ui(!running, |ui| widgets::plain(ui, "Keep all"))
                    .inner;
                if keep.on_disabled_hover_text("Stop the game first").clicked() {
                    asked = Some(Asked::KeepAll);
                }
                if widgets::plain(ui, "Throw all away").clicked() {
                    asked = Some(Asked::ThrowAll);
                }
            });
        }
        let list = Rect::from_min_max(pos2(area.left(), head.bottom() + size::GAP), area.max);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(list));
        inside.set_clip_rect(list);
        let rows: Vec<(String, String)> = (0..self.review.changes.len())
            .map(|n| {
                let names = self.review.names_of(n, &self.world).join(", ");
                (self.review.changes[n].name.clone(), names)
            })
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("changes")
            .auto_shrink([false, false])
            .show_rows(&mut inside, size::CHANGE_ROW_H, rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for n in range {
                    let (name, names) = &rows[n];
                    let (row, response) = crate::ui::frame::message_row(
                        ui,
                        size::CHANGE_ROW_H,
                        None,
                        name,
                        names,
                        self.review.picked == Some(n),
                    );
                    let buttons = Rect::from_min_max(
                        pos2(row.right() - 260.0, row.top()),
                        pos2(row.right() - size::PROBLEM_ROW_PAD, row.bottom()),
                    );
                    let mut end = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(buttons)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    );
                    end.spacing_mut().item_spacing.x = size::GAP;
                    let keep = end
                        .add_enabled_ui(!running, |ui| widgets::plain(ui, "Keep"))
                        .inner;
                    if keep.on_disabled_hover_text("Stop the game first").clicked() {
                        asked = Some(Asked::Keep(n));
                    }
                    if widgets::plain(&mut end, "Throw away").clicked() {
                        asked = Some(Asked::Throw(n));
                    }
                    if asked.is_none() && response.clicked() {
                        asked = Some(Asked::Pick(n));
                    }
                }
            });
        match asked {
            Some(Asked::Pick(n)) => self.pick_change(n),
            Some(Asked::Keep(n)) => self.keep_change(n),
            Some(Asked::Throw(n)) => self.throw_change(n),
            Some(Asked::KeepAll) => self.keep_all_changes(),
            Some(Asked::ThrowAll) => self.throw_all_changes(),
            None => {}
        }
    }
}
