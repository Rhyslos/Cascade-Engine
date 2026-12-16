//! The Console, a tab of the bottom panel: what the editor said and what
//! game code printed, each line with its time and how serious it is.
//! Info, Warnings and Errors each show or hide with their chip, the
//! search box keeps only the lines with its words, and the bin and the
//! sheets clear the lines or copy those shown. The newest lines are at
//! the foot, and the list follows them while it's scrolled to the end.

use super::Editor;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Rect, Sense, pos2, vec2};
use std::collections::VecDeque;

/// The most lines kept: the oldest go first.
pub(crate) const KEEP: usize = 2_000;

/// How serious a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    /// Something happened.
    Info,
    /// Something works, but not quite as asked.
    Warning,
    /// Something failed.
    Error,
}

impl Level {
    /// Every level, in the chips' order.
    pub(crate) const ALL: [Self; 3] = [Self::Info, Self::Warning, Self::Error];

    fn slot(self) -> usize {
        match self {
            Self::Info => 0,
            Self::Warning => 1,
            Self::Error => 2,
        }
    }

    /// The word before a line of this level.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warning => "WARN",
            Self::Error => "ERROR",
        }
    }

    /// Its chip's name.
    fn name(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Warning => "Warnings",
            Self::Error => "Errors",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Info => Icon::Info,
            Self::Warning => Icon::Warning,
            Self::Error => Icon::Error,
        }
    }

    fn ink(self) -> Color32 {
        match self {
            Self::Info => colour::TEXT_META,
            Self::Warning => colour::WARNING,
            Self::Error => colour::ERROR,
        }
    }
}

/// One line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    /// When it was said, as the computer's clock read: `03:24:29`.
    pub(crate) when: String,
    pub(crate) level: Level,
    pub(crate) words: String,
}

/// The Console's lines and what it shows of them.
#[derive(Debug)]
pub(crate) struct Console {
    lines: VecDeque<Line>,
    /// Each level's count among the lines kept.
    counts: [usize; 3],
    /// Whether each level's lines are shown.
    pub(crate) shown: [bool; 3],
    /// Words a line must hold to be shown, any case.
    pub(crate) search: String,
    /// The status bar's last words, so each is written here once.
    pub(crate) last_said: Option<String>,
    /// What's being typed on the command line.
    pub(crate) typed: String,
    /// Lines said since last taken, kept only when asked for (`echo`):
    /// the command line prints them.
    heard: Option<Vec<(Level, String)>>,
}

impl Default for Console {
    fn default() -> Self {
        Self {
            lines: VecDeque::new(),
            counts: [0; 3],
            shown: [true; 3],
            search: String::new(),
            last_said: None,
            typed: String::new(),
            heard: None,
        }
    }
}

impl Console {
    /// Adds a line said now, each of `words`' own lines apart.
    pub(crate) fn add(&mut self, level: Level, words: &str) {
        self.add_at(&now(), level, words);
    }

    /// Adds a line said at `when`.
    pub(crate) fn add_at(&mut self, when: &str, level: Level, words: &str) {
        for part in words.lines().filter(|part| !part.trim().is_empty()) {
            if self.lines.len() == KEEP
                && let Some(gone) = self.lines.pop_front()
            {
                self.counts[gone.level.slot()] -= 1;
            }
            self.counts[level.slot()] += 1;
            if let Some(heard) = &mut self.heard {
                heard.push((level, part.to_string()));
            }
            self.lines.push_back(Line {
                when: when.to_string(),
                level,
                words: part.to_string(),
            });
        }
    }

    /// Keeps each line said from now on, to be taken (`take_heard`).
    pub(crate) fn echo(&mut self) {
        self.heard.get_or_insert_with(Vec::new);
    }

    /// The lines said since last taken, when echoing.
    pub(crate) fn take_heard(&mut self) -> Vec<(Level, String)> {
        self.heard.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// How many lines of `level` are kept.
    pub(crate) fn count(&self, level: Level) -> usize {
        self.counts[level.slot()]
    }

    /// The lines shown: of a level shown, holding the search's words.
    pub(crate) fn shown_lines(&self) -> Vec<&Line> {
        let search = self.search.trim().to_lowercase();
        self.lines
            .iter()
            .filter(|line| self.shown[line.level.slot()])
            .filter(|line| search.is_empty() || line.words.to_lowercase().contains(&search))
            .collect()
    }

    /// Forgets every line.
    pub(crate) fn clear(&mut self) {
        self.lines.clear();
        self.counts = [0; 3];
    }

    /// The lines shown, as text to paste elsewhere: `03:24:29 INFO Opened arena.`
    pub(crate) fn copied(&self) -> String {
        self.shown_lines()
            .iter()
            .map(|line| format!("{} {} {}\n", line.when, line.level.word(), line.words))
            .collect()
    }
}

/// The computer's clock now, as the Console shows it.
fn now() -> String {
    jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string()
}

impl Editor {
    /// The Console's tools, at the right of the bottom panel's tab bar
    /// while it's in front, laid from the right: copy, clear, the search
    /// box, then the chips. Where the bar is too narrow, the chips go
    /// first, then the search box: never over the tabs.
    pub(super) fn console_tools(&mut self, ui: &mut egui::Ui) {
        let console = &mut self.console;
        let room = |ui: &egui::Ui, wanted: f32| ui.available_width() >= wanted + size::GAP;
        if room(ui, size::ICON_BUTTON)
            && fields::icon_button(ui, Icon::Copy, "Copy the lines shown").clicked()
        {
            ui.ctx().copy_text(console.copied());
        }
        if room(ui, size::ICON_BUTTON)
            && fields::icon_button(ui, Icon::Trash, "Clear the Console").clicked()
        {
            console.clear();
        }
        if !room(ui, size::CONSOLE_SEARCH_W) {
            return;
        }
        fields::text_box(
            ui,
            "Search the Console",
            &mut console.search,
            "Search the log",
            size::CONSOLE_SEARCH_W,
        );
        for level in Level::ALL.into_iter().rev() {
            let label = format!("{} {}", level.name(), console.count(level));
            if !room(ui, widgets::filter_chip_width(ui, &label)) {
                return;
            }
            let quiet = console.count(level) == 0;
            let on = &mut console.shown[level.slot()];
            if chip(ui, level, &label, *on, quiet).clicked() {
                *on = !*on;
            }
        }
    }

    /// The Console's lines, in `area`: the newest at the foot, over the
    /// command line.
    pub(super) fn console_panel(&mut self, ui: &mut egui::Ui, area: Rect) {
        let (area, line) = area.split_top_bottom_at_y(area.bottom() - size::CONSOLE_LINE_H);
        self.command_line(ui, line);
        let lines = self.console.shown_lines();
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
        inside.set_clip_rect(area);
        if lines.is_empty() {
            let note = if self.console.search.trim().is_empty() {
                "Nothing yet: what the editor says and what game code prints show here."
            } else {
                "No line holds those words."
            };
            let mut room =
                inside.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::ROW_PAD)));
            widgets::label(&mut room, note, text::row(), colour::TEXT_META);
            return;
        }
        let font = text::mono();
        let when_w = widgets::width_of(&inside, "00:00:00", font.clone());
        let word_w = widgets::width_of(&inside, "ERROR", font.clone());
        egui::ScrollArea::vertical()
            .id_salt("console")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show_rows(
                &mut inside,
                size::CONSOLE_ROW_H,
                lines.len(),
                |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for line in &lines[range] {
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), size::CONSOLE_ROW_H),
                            Sense::hover(),
                        );
                        let painter = ui.painter();
                        let mut x = row.left() + size::ROW_PAD;
                        let y = row.center().y;
                        painter.text(
                            pos2(x, y),
                            Align2::LEFT_CENTER,
                            &line.when,
                            font.clone(),
                            colour::TEXT_FAINT,
                        );
                        x += when_w + size::GAP * 2.0;
                        painter.text(
                            pos2(x, y),
                            Align2::LEFT_CENTER,
                            line.level.word(),
                            font.clone(),
                            line.level.ink(),
                        );
                        x += word_w + size::GAP * 2.0;
                        let ink = match line.level {
                            Level::Info => colour::TEXT_BODY,
                            Level::Warning => colour::WARNING,
                            Level::Error => colour::ERROR_TEXT,
                        };
                        painter.text(
                            pos2(x, y),
                            Align2::LEFT_CENTER,
                            &line.words,
                            font.clone(),
                            ink,
                        );
                    }
                },
            );
    }

    /// The command line along the Console's foot: a command's name, and
    /// Enter does it; `help` lists them.
    fn command_line(&mut self, ui: &mut egui::Ui, room: Rect) {
        ui.painter().hline(
            room.x_range(),
            room.top() + 0.5,
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(room.shrink2(vec2(size::ROW_PAD, size::GAP)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        widgets::label(&mut inside, "›", text::mono(), colour::TEXT_META);
        let edit = fields::bare_line(
            &mut inside,
            "Command",
            &mut self.console.typed,
            "Type a command (help lists them)",
            text::mono(),
        );
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if entered {
            let typed = std::mem::take(&mut self.console.typed);
            self.run_typed(&typed);
            edit.request_focus();
        }
    }

    /// Runs what was typed on the command line.
    pub(super) fn run_typed(&mut self, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        self.console.add(Level::Info, &format!("› {typed}"));
        if typed.eq_ignore_ascii_case("help") {
            for (command, name, keys) in super::search::COMMANDS {
                let keys = if keys.is_empty() {
                    String::new()
                } else {
                    format!(" ({keys})")
                };
                let now = if self.can_do(*command) {
                    ""
                } else {
                    ", not now"
                };
                self.console
                    .add(Level::Info, &format!("  {name}{keys}{now}"));
            }
            return;
        }
        match super::search::command_named(typed) {
            Some(command) if self.can_do(command) => self.asked_command = Some(command),
            Some(_) => self.console.add(
                Level::Warning,
                &format!(
                    "\"{typed}\" can't be done now: the game must be running, or stopped, for it."
                ),
            ),
            None => self.console.add(
                Level::Warning,
                &format!("No command is called \"{typed}\". Type help to list them."),
            ),
        }
    }

    /// Writes the status bar's newest words to the Console, once each.
    pub(super) fn note_said(&mut self) {
        if self.message != self.console.last_said {
            if let Some(words) = &self.message {
                self.console.add(Level::Info, words);
            }
            self.console.last_said = self.message.clone();
        }
    }
}

/// A level's chip: its icon, name and count, lit while its lines show;
/// in its level's colour only while it has lines (`quiet` when none), so
/// "Errors 0" doesn't look like trouble.
fn chip(ui: &mut egui::Ui, level: Level, label: &str, on: bool, quiet: bool) -> egui::Response {
    let ink = match level {
        Level::Info => widgets::ChipInk::Plain,
        _ if quiet => widgets::ChipInk::Quiet,
        _ => widgets::ChipInk::Tint(level.ink()),
    };
    let name = format!("Show {}", level.name());
    widgets::filter_chip(ui, level.icon(), label, &name, on, ink)
}

#[cfg(test)]
#[path = "console_tests.rs"]
mod tests;
