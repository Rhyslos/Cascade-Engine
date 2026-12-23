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
    /// The line picked by a click, lit until another is.
    picked: Option<Line>,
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
            picked: None,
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

    /// How many lines of `level` hold the search's words: what its chip
    /// says, so it matches the lines shown (all of them, with no search).
    pub(crate) fn count_found(&self, level: Level) -> usize {
        let search = self.search.trim().to_lowercase();
        if search.is_empty() {
            return self.count(level);
        }
        self.lines
            .iter()
            .filter(|line| line.level == level && line.words.to_lowercase().contains(&search))
            .count()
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
            .map(|line| line_text(line))
            .collect()
    }

    /// Every line kept, whatever's shown, as text to paste elsewhere: the
    /// whole log, for sharing it.
    pub(crate) fn copied_all(&self) -> String {
        self.lines.iter().map(line_text).collect()
    }
}

/// A line as text to paste elsewhere, with its end.
fn line_text(line: &Line) -> String {
    format!("{} {} {}\n", line.when, line.level.word(), line.words)
}

/// The code file a line names, if it names one: the first word ending in
/// `.cas` or `.cflow`, with any `:line` after it and quotes or brackets round it left
/// off.
pub(crate) fn code_file_in(words: &str) -> Option<String> {
    words.split_whitespace().find_map(|word| {
        let word = word.trim_matches(|c: char| "()[]{}<>\"'`,;".contains(c));
        let file = word.split(':').next().unwrap_or(word);
        let file = file.trim_end_matches(['.', ',']);
        [".cas", ".cflow"]
            .iter()
            .any(|end| file.len() > end.len() && file.ends_with(end))
            .then(|| file.to_string())
    })
}

/// What a click on a Console line asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineAct {
    Pick,
    Copy,
    CopyAll,
    OpenCode,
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
        if room(ui, size::ICON_BUTTON * 3.0)
            && widgets::plain(ui, "Copy all")
                .on_hover_text("Copy the whole log, every line kept, to share it")
                .clicked()
        {
            ui.ctx().copy_text(console.copied_all());
            self.message = Some("Copied the whole Console log".to_string());
            return;
        }
        let console = &mut self.console;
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
            let found = console.count_found(level);
            let label = format!("{} {found}", level.name());
            if !room(ui, widgets::filter_chip_width(ui, &label)) {
                return;
            }
            let quiet = found == 0;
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
        let picked = self.console.picked.clone();
        let mut chosen: Option<(Line, LineAct)> = None;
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
                        let (row, response) = ui.allocate_exact_size(
                            vec2(ui.available_width(), size::CONSOLE_ROW_H),
                            Sense::click(),
                        );
                        // A click picks a line; a right-click offers to copy
                        // it or open the code it names, as a double-click does.
                        let lit = picked.as_ref() == Some(*line);
                        if lit {
                            ui.painter().rect_filled(row, 0.0, colour::SELECT_ROW);
                        } else if response.hovered() {
                            ui.painter().rect_filled(row, 0.0, colour::ROW_HOVER);
                        }
                        let code = code_file_in(&line.words);
                        if response.clicked() || response.secondary_clicked() {
                            chosen = Some(((*line).clone(), LineAct::Pick));
                        }
                        if response.double_clicked() && code.is_some() {
                            chosen = Some(((*line).clone(), LineAct::OpenCode));
                        }
                        response.context_menu(|ui| {
                            ui.set_width(size::FILE_MENU_W);
                            if widgets::menu_row(ui, "Copy the line", "").clicked() {
                                chosen = Some(((*line).clone(), LineAct::Copy));
                                ui.close();
                            }
                            if widgets::menu_row(ui, "Copy all", "").clicked() {
                                chosen = Some(((*line).clone(), LineAct::CopyAll));
                                ui.close();
                            }
                            if let Some(file) = &code {
                                widgets::menu_line(ui);
                                if widgets::menu_row(ui, &format!("Open {file}"), "").clicked() {
                                    chosen = Some(((*line).clone(), LineAct::OpenCode));
                                    ui.close();
                                }
                            }
                        });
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
        let Some((line, act)) = chosen else {
            return;
        };
        match act {
            LineAct::Pick => self.console.picked = Some(line),
            LineAct::Copy => ui.ctx().copy_text(line_text(&line)),
            LineAct::CopyAll => ui.ctx().copy_text(self.console.copied_all()),
            LineAct::OpenCode => {
                if let Some(file) = code_file_in(&line.words) {
                    self.open_named_code(&file);
                }
            }
        }
    }

    /// Opens the code file `file` a line names: as it's placed in the
    /// Library, or the one there of that name.
    fn open_named_code(&mut self, file: &str) {
        let found = self.library.as_ref().and_then(|library| {
            if library.at(file).is_some() {
                return Some(file.to_string());
            }
            let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
            library
                .entries()
                .iter()
                .find(|e| e.name() == name)
                .map(|e| e.path.clone())
        });
        match found {
            Some(path) => {
                self.open_code_of(&path);
                // A flow opens at the node that stopped it.
                let stopped = self.watching.stopped.iter().rev().find(|(p, _)| *p == path);
                if let Some((_, mistake)) = stopped.cloned() {
                    self.show_flow_node(&path, mistake.inside.as_deref(), &mistake.node);
                }
            }
            None if game::code::built_in_file(file).is_some() => self.open_code_of(file),
            None => self.message = Some(format!("Couldn't find {file} in the project")),
        }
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
