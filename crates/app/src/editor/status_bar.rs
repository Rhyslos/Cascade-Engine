//! The bar along the bottom: what was last said, what's picked and where the
//! game is.

use super::commands::Command;
use super::{BottomTab, Editor, snapping};
use crate::ui::frame::{self};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, pos2, vec2};

impl Editor {
    /// The status bar: Ready with its dot and what the last step said; the
    /// game's resolution and Cascade's version at the right.
    pub(super) fn status_bar(&mut self, ui: &egui::Ui, bar: Rect) {
        let painter = ui.painter();
        painter.rect_filled(bar, 0.0, colour::STATUS);
        painter.hline(
            bar.x_range(),
            bar.top() + 0.5,
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let inner = bar.shrink2(vec2(size::ROW_PAD, 0.0));
        let after_dot = frame::status_dot(ui, inner.left(), bar.center().y, colour::SUCCESS);
        let font = text::small();
        // At the right, as Solis's: snapping, the level and its kind, and
        // Cascade's version.
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        widgets::words_cut(
            ui,
            inner,
            Align2::RIGHT_CENTER,
            &version,
            text::mono(),
            colour::TEXT_LABEL,
        );
        let mut right =
            inner.right() - widgets::width_of(ui, &version, text::mono()) - size::STATUS_GAP;
        // Worded as the tool bar's Snap is.
        let kind = if self.in_3d() { "3D" } else { "2D" };
        let snap = match self.snapping.snap {
            _ if self.in_3d() => self.snapping.words3(),
            snapping::Snap::Grid => format!("Snap: Grid · {} px", self.snapping.grid),
            other => format!("Snap: {}", other.name()),
        };
        for (n, words) in [format!("{} · {kind}", self.level_name()), snap]
            .into_iter()
            .enumerate()
        {
            let room = Rect::from_min_max(inner.min, pos2(right, inner.bottom()));
            let width = widgets::width_of(ui, &words, font.clone());
            let mut ink = colour::TEXT_LABEL;
            // The snapping's words open the same menu as the tool bar's Snap.
            if n == 1 {
                let spot =
                    Rect::from_min_max(pos2(right - width, bar.top()), pos2(right, bar.bottom()));
                let click = ui
                    .interact(spot, egui::Id::new("status snap"), egui::Sense::click())
                    .on_hover_text("Where moved things land");
                if click.hovered() {
                    ink = colour::TEXT_EMPHASIS;
                }
                self.snap_menu(&click);
            }
            widgets::words_cut(ui, room, Align2::RIGHT_CENTER, &words, font.clone(), ink);
            right -= width + size::STATUS_GAP;
        }
        // The left's words stop short of the right's.
        let inner = Rect::from_min_max(inner.min, pos2(right, inner.bottom()));
        let ready = Rect::from_min_max(pos2(after_dot, bar.top()), inner.max);
        widgets::words_cut(
            ui,
            ready,
            Align2::LEFT_CENTER,
            "Ready",
            font.clone(),
            colour::TEXT_LABEL,
        );
        let mut left = after_dot + widgets::width_of(ui, "Ready", font.clone()) + size::STATUS_GAP;
        // Saved or not, as Solis's: quiet when saved, amber when not.
        let (saved, ink) = if self.has_unsaved() {
            ("Not saved", colour::WARNING)
        } else {
            ("Saved", colour::TEXT_LABEL)
        };
        let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
        widgets::words_cut(ui, room, Align2::LEFT_CENTER, saved, font.clone(), ink);
        let saved_w = widgets::width_of(ui, saved, font.clone());
        if self.has_unsaved() {
            // Not saved: a click saves, as Ctrl + S does.
            let spot = Rect::from_min_size(pos2(left, bar.top()), vec2(saved_w, bar.height()));
            if ui
                .interact(
                    spot,
                    egui::Id::new("status not saved"),
                    egui::Sense::click(),
                )
                .on_hover_text("Save (Ctrl + S)")
                .clicked()
            {
                self.asked_command = Some(Command::Save);
            }
        }
        left += saved_w + size::STATUS_GAP;
        if self.running() {
            let state = if self.stops.now.is_some() {
                "Stopped at a line"
            } else if self.clock.paused {
                "Paused"
            } else {
                "Playing"
            };
            let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
            widgets::words_cut(
                ui,
                room,
                Align2::LEFT_CENTER,
                state,
                font.clone(),
                colour::TEXT_PRIMARY,
            );
            left += widgets::width_of(ui, state, font.clone()) + size::STATUS_GAP;
        }
        let (errors, warnings) = self.problem_counts();
        let counts_start = left;
        for (n, ink) in [(errors, colour::ERROR), (warnings, colour::WARNING)] {
            if n == 0 {
                continue;
            }
            let words_at = frame::status_dot(ui, left, bar.center().y, ink);
            let count = n.to_string();
            let room = Rect::from_min_max(pos2(words_at, bar.top()), inner.max);
            widgets::words_cut(
                ui,
                room,
                Align2::LEFT_CENTER,
                &count,
                font.clone(),
                colour::TEXT_LABEL,
            );
            left = words_at + widgets::width_of(ui, &count, font.clone()) + size::GAP;
        }
        if errors + warnings > 0 {
            // Only the counts open Problems, the bottom panel opening with them.
            let counts =
                Rect::from_min_max(pos2(counts_start, bar.top()), pos2(left, bar.bottom()));
            if ui
                .interact(
                    counts,
                    egui::Id::new("problem counts"),
                    egui::Sense::click(),
                )
                .on_hover_text("Show the problems")
                .clicked()
            {
                self.bottom_tab = BottomTab::Problems;
                self.drawer_open = true;
            }
            left += size::STATUS_GAP - size::GAP;
        }
        if let Some(picked) = self.picked_words() {
            let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
            let width = widgets::width_of(ui, &picked, font.clone());
            // What's picked: a click brings it into view, as F does.
            let spot = Rect::from_min_size(pos2(left, bar.top()), vec2(width, bar.height()))
                .intersect(room);
            let click = ui
                .interact(spot, egui::Id::new("status picked"), egui::Sense::click())
                .on_hover_text("Bring it into view (F)");
            let ink = if click.hovered() {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_LABEL
            };
            if click.clicked() {
                self.asked_command = Some(Command::Frame);
            }
            widgets::words_cut(ui, room, Align2::LEFT_CENTER, &picked, font.clone(), ink);
            left += width + size::STATUS_GAP;
        }
        if let Some(message) = self.message.clone() {
            let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
            // The last thing said: a click opens the Console, where it's kept.
            let click = ui
                .interact(room, egui::Id::new("status message"), egui::Sense::click())
                .on_hover_text("Open the Console");
            let ink = if click.hovered() {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_LABEL
            };
            if click.clicked() {
                self.bottom_tab = BottomTab::Console;
                self.drawer_open = true;
            }
            widgets::words_cut(ui, room, Align2::LEFT_CENTER, &message, font.clone(), ink);
        }
    }

    /// What the status bar says is picked: its name for one, a count for
    /// more, nothing for none.
    pub(super) fn picked_words(&self) -> Option<String> {
        match self.selection.ids() {
            [] => None,
            [one] => self.world.get(*one).map(|e| format!("{} selected", e.name)),
            many => Some(format!("{} selected", many.len())),
        }
    }
}
