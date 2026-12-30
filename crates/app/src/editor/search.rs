//! One search for everything: the box in the middle of the tab bar, or
//! `Space` while nothing is being typed and the game isn't running,
//! opens a list that finds everything the editor can do (with its keys
//! beside it, so the list teaches them), every entity in the level and
//! every file in the project. Typing narrows it, Up and Down choose,
//! Enter does it, Esc or a click elsewhere closes it. The Console's
//! command line runs the same commands by name.

use super::Editor;
use super::aligning::{Align, command};
use super::commands::Command;
use super::new_files::NewFile;
use crate::library::Kind as FileKind;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use game::areas::What;
use game::in3d::Is3;
use game::world::EntityId;

/// Everything the editor can do by name: the command, its name in the
/// search and the Console, and its keys.
pub(super) const COMMANDS: &[(Command, &str, &str)] = &[
    (Command::Play, "Play", ""),
    (Command::Stop, "Stop", ""),
    (Command::Pause, "Pause", ""),
    (Command::Step, "Step one tick", ""),
    (Command::Settle, "Let bodies settle", ""),
    (Command::Undo, "Undo", "Ctrl + Z"),
    (Command::Redo, "Redo", "Ctrl + Y"),
    (Command::Save, "Save the level", "Ctrl + S"),
    (Command::SaveAs, "Save the level as…", "Ctrl + Shift + S"),
    (Command::Open, "Open a level…", "Ctrl + O"),
    (Command::Import, "Import pictures, sounds and fonts…", ""),
    (Command::New(NewFile::Level), "New level…", ""),
    (Command::NewEntity, "New entity…", ""),
    (Command::New(NewFile::Sprite), "New sprite…", ""),
    (Command::New(NewFile::Table), "New table…", ""),
    (Command::New(NewFile::Screen), "New screen…", ""),
    (Command::New(NewFile::Conversation), "New conversation…", ""),
    (Command::New(NewFile::Skeleton), "New skeleton…", ""),
    (Command::New(NewFile::Effect), "New effect…", ""),
    (Command::New(NewFile::Sound), "New sound…", ""),
    (Command::New(NewFile::Moment), "New moment…", ""),
    (Command::New(NewFile::Material), "New material…", ""),
    (Command::New(NewFile::Look), "New look…", ""),
    (Command::New(NewFile::States), "New page of states…", ""),
    (Command::New(NewFile::TileMap), "New tile map…", ""),
    (Command::New(NewFile::Code), "New code file…", ""),
    (Command::New(NewFile::Flow), "New flow…", ""),
    (Command::New(NewFile::Folder), "New folder…", ""),
    (Command::AddEntity, "Add an empty entity", ""),
    (Command::AddCamera, "Add a camera", ""),
    (Command::AddSprite, "Add a sprite", ""),
    (Command::AddPath, "Add a path", ""),
    (Command::AddShape(Is3::Box), "Add a box", ""),
    (Command::AddShape(Is3::Ball), "Add a ball", ""),
    (Command::AddShape(Is3::Cylinder), "Add a cylinder", ""),
    (Command::AddShape(Is3::Ramp), "Add a ramp", ""),
    (Command::AddShape(Is3::Stairs), "Add stairs", ""),
    (Command::AddGround, "Add ground", "hills to shape"),
    (Command::AddLine, "Draw a line", "a road, a wall or a pipe"),
    (Command::AddArea(What::Water), "Add water", ""),
    (Command::AddArea(What::Wind), "Add wind", ""),
    (
        Command::AddArea(What::Gravity),
        "Add a place with its own gravity",
        "",
    ),
    (Command::AddArea(What::Pull), "Add a pull", ""),
    (Command::AddArea(What::Slow), "Add thick air", ""),
    (
        Command::AddArea(What::Opening),
        "Add an opening for water",
        "",
    ),
    (Command::AddCharacter, "Add a character", ""),
    (Command::AddSun, "Add the sun and sky", ""),
    (Command::AddLight { is_spot: false }, "Add a lamp", ""),
    (Command::AddLight { is_spot: true }, "Add a spotlight", ""),
    (
        Command::PutDown,
        "Stand what's picked on what's under it",
        "End",
    ),
    (Command::Duplicate, "Duplicate what's picked", "Ctrl + D"),
    (Command::Delete, "Delete what's picked", "Delete"),
    (Command::Rename, "Rename what's picked", "F2"),
    (Command::Scatter, "Scatter what's picked with a brush", ""),
    command(Align::Left),
    command(Align::Centre),
    command(Align::Right),
    command(Align::Top),
    command(Align::Middle),
    command(Align::Bottom),
    command(Align::SpreadAcross),
    command(Align::SpreadUp),
    (Command::Frame, "Frame what's picked", "F"),
    (Command::Deselect, "Pick nothing", "Esc"),
    (
        Command::FoldDrawer,
        "Fold or open the bottom panel",
        "Ctrl + Space",
    ),
    (Command::Export, "Export…", ""),
    (Command::ExportAgain, "Export the game", ""),
    (Command::Documentation, "Documentation", "F1"),
];

/// The most results shown at once.
pub(crate) const MAX_SHOWN: usize = 50;

/// What a result is: its group, and its little label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Action,
    Entity,
    File,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Entity => "entity",
            Self::File => "file",
        }
    }

    /// Its icon in a result's row.
    fn icon(self) -> Icon {
        match self {
            Self::Action => Icon::ChevronRight,
            Self::Entity => Icon::Sprite,
            Self::File => Icon::Library,
        }
    }
}

/// What choosing a result does.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Target {
    /// Something the editor does.
    Command(Command),
    /// Pick an entity and frame it.
    Entity(EntityId),
    /// Open a file (a folder: show it), by its place in the Library.
    File(String),
}

/// One result.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Item {
    pub(super) name: String,
    pub(super) kind: Kind,
    /// Greyed after the name: a file's folder.
    pub(super) detail: String,
    /// An action's keys.
    pub(super) keys: &'static str,
    pub(super) target: Target,
}

/// The search's state.
#[derive(Debug, Clone, Default)]
pub(crate) struct Search {
    pub(crate) open: bool,
    pub(crate) query: String,
    /// The chosen result, counted in the list shown.
    pub(crate) chosen: usize,
    /// Set on the frame it opens, to put the cursor in its box.
    focus: bool,
}

/// How well `query` matches `text`, or none: each word typed must be in
/// it. A word at the start of one of its words counts most, anywhere in
/// it less, and its letters in order ("svl" for "Save the level") least.
pub(crate) fn score(query: &str, text: &str) -> Option<u32> {
    let text = text.to_lowercase();
    let starts: Vec<usize> = std::iter::once(0)
        .chain(
            text.char_indices()
                .filter(|(_, c)| !c.is_alphanumeric())
                .map(|(i, c)| i + c.len_utf8()),
        )
        .collect();
    let mut total = 0;
    for word in query.to_lowercase().split_whitespace() {
        total += if starts.iter().any(|&s| text[s..].starts_with(word)) {
            3
        } else if text.contains(word) {
            2
        } else {
            let mut letters = text.chars();
            if word.chars().all(|w| letters.any(|t| t == w)) {
                1
            } else {
                return None;
            }
        };
    }
    Some(total)
}

/// The results for `query`: the best first, then actions before entities
/// and files, then the shortest name; at most [`MAX_SHOWN`]. With nothing
/// typed, every action, in the table's order.
pub(super) fn results<'a>(items: &'a [Item], query: &str) -> Vec<&'a Item> {
    if query.trim().is_empty() {
        return items
            .iter()
            .filter(|i| i.kind == Kind::Action)
            .take(MAX_SHOWN)
            .collect();
    }
    let mut found: Vec<(u32, &Item)> = items
        .iter()
        .filter_map(|i| {
            let by_name = score(query, &i.name);
            let by_detail = score(query, &format!("{} {}", i.name, i.detail)).map(|s| s / 2);
            by_name.max(by_detail).map(|s| (s, i))
        })
        .collect();
    found.sort_by(|(a, x), (b, y)| {
        b.cmp(a)
            .then(x.kind.cmp(&y.kind))
            .then(x.name.len().cmp(&y.name.len()))
    });
    found.into_iter().take(MAX_SHOWN).map(|(_, i)| i).collect()
}

/// The command named `typed` in the Console: the one whose name it
/// matches best, if any does.
pub(super) fn command_named(typed: &str) -> Option<Command> {
    let first = typed.trim().to_lowercase();
    COMMANDS
        .iter()
        .filter_map(|(command, name, _)| {
            let from_start = name.to_lowercase().starts_with(&first);
            score(typed, name).map(|s| (s, from_start, *command, name.len()))
        })
        // The best; then one whose name starts with what's typed (`fold`
        // is Fold…, not New folder); then the shortest.
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(b.3.cmp(&a.3)))
        .map(|(_, _, command, _)| command)
}

impl Editor {
    /// Whether `command` can be done now: Play while stopped, Stop, Pause
    /// and Step while the game runs.
    pub(super) fn can_do(&self, command: Command) -> bool {
        match command {
            Command::Play => !self.running(),
            Command::Stop | Command::Pause | Command::Step => self.running(),
            // What only a 2D game has, and only a 3D one.
            Command::Scatter
            | Command::Align(_)
            | Command::AddSprite
            | Command::AddPath
            | Command::New(
                NewFile::Sprite | NewFile::Skeleton | NewFile::Effect | NewFile::TileMap,
            ) => !self.in_3d(),
            Command::New(NewFile::Material | NewFile::Look | NewFile::States)
            | Command::AddShape(_)
            | Command::AddLine
            | Command::AddCharacter
            | Command::AddSun
            | Command::AddLight { .. }
            | Command::PutDown => self.in_3d(),
            Command::Settle => !self.running(),
            _ => true,
        }
    }

    /// Everything the search can find now.
    fn search_items(&self) -> Vec<Item> {
        let mut items: Vec<Item> = COMMANDS
            .iter()
            .filter(|(command, _, _)| self.can_do(*command))
            .map(|(command, name, keys)| Item {
                name: (*name).to_string(),
                kind: Kind::Action,
                detail: String::new(),
                keys,
                target: Target::Command(*command),
            })
            .collect();
        items.extend(self.world.iter().map(|(id, entity)| Item {
            name: entity.name.clone(),
            kind: Kind::Entity,
            detail: String::new(),
            keys: "",
            target: Target::Entity(id),
        }));
        if let Some(library) = &self.library {
            items.extend(
                library
                    .entries()
                    .iter()
                    .filter(|e| !matches!(e.kind, FileKind::Project | FileKind::Other))
                    .map(|entry| Item {
                        name: entry.name().to_string(),
                        kind: Kind::File,
                        detail: entry
                            .path
                            .rsplit_once('/')
                            .map(|(folder, _)| folder.to_string())
                            .unwrap_or_default(),
                        keys: "",
                        target: Target::File(entry.path.clone()),
                    }),
            );
        }
        items
    }

    /// Opens the search.
    pub(super) fn open_search(&mut self) {
        self.search = Search {
            open: true,
            query: String::new(),
            chosen: 0,
            focus: true,
        };
    }

    /// `Space`, while nothing is typed and the game isn't running (it has
    /// the keys then), opens the search.
    pub(super) fn search_key(&mut self, ui: &egui::Ui, typing: bool) {
        if self.search.open || typing || self.running() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            self.open_search();
        }
    }

    /// The search box in the tab bar, over `room`; while it's open, its
    /// list under it. What's chosen is done.
    pub(super) fn search_box(&mut self, ui: &mut egui::Ui, room: Rect) {
        let radius = CornerRadius::same(size::radius::CONTROL);
        if !self.search.open {
            let response = ui.interact(room, egui::Id::new("search box"), Sense::click());
            let clicked = response.clicked();
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Search or run a command")
            });
            let painter = ui.painter();
            painter.rect_filled(room, radius, colour::FIELD);
            let line = if response.hovered() {
                colour::STRONG_LINE
            } else {
                colour::FIELD_BORDER
            };
            painter.rect_stroke(
                room,
                radius,
                Stroke::new(size::LINE, line),
                StrokeKind::Inside,
            );
            let spot = Rect::from_min_size(
                pos2(
                    room.left() + size::GAP * 2.0,
                    room.center().y - size::ICON_SMALL / 2.0,
                ),
                vec2(size::ICON_SMALL, size::ICON_SMALL),
            );
            icons::icon(painter, spot, Icon::Search, colour::TEXT_META);
            // As much of its words as fits: all, then just "Search", then
            // only the magnifier, with its key when there's room.
            let room_for = room.right() - spot.right() - size::GAP * 4.0;
            let key_w = widgets::width_of(ui, "Space", text::small()) + size::GAP * 2.0;
            let long = "Search or run a command";
            let words = [(long, true), (long, false), ("Search", false)]
                .into_iter()
                .find(|(words, key)| {
                    widgets::width_of(ui, words, text::row()) + if *key { key_w } else { 0.0 }
                        <= room_for
                });
            let painter = ui.painter();
            if let Some((words, key)) = words {
                painter.text(
                    pos2(spot.right() + size::GAP * 2.0, room.center().y),
                    Align2::LEFT_CENTER,
                    words,
                    text::row(),
                    colour::TEXT_META,
                );
                if key {
                    painter.text(
                        pos2(room.right() - size::GAP * 2.0, room.center().y),
                        Align2::RIGHT_CENTER,
                        "Space",
                        text::small(),
                        colour::TEXT_FAINT,
                    );
                }
            }
            response.on_hover_text("Search or run a command (Space)");
            if clicked {
                self.open_search();
            }
            return;
        }
        let items = self.search_items();
        let shown = results(&items, &self.search.query);
        let count = shown.len();
        let (up, down, enter, escape) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if down && count > 0 {
            self.search.chosen = (self.search.chosen + 1) % count;
        }
        if up && count > 0 {
            self.search.chosen = (self.search.chosen + count - 1) % count;
        }
        self.search.chosen = self.search.chosen.min(count.saturating_sub(1));
        let mut done: Option<Target> = None;
        if enter {
            done = shown.get(self.search.chosen).map(|i| i.target.clone());
        }

        // The box, being typed in.
        ui.painter().rect_filled(room, radius, colour::FIELD);
        ui.painter().rect_stroke(
            room,
            radius,
            Stroke::new(size::LINE, colour::ACCENT),
            StrokeKind::Inside,
        );
        let field = room.shrink2(vec2(size::GAP * 2.0, 0.0));
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(field)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let (spot, _) =
            inside.allocate_exact_size(vec2(size::ICON_SMALL, size::ICON_SMALL), Sense::hover());
        icons::icon(inside.painter(), spot, Icon::Search, colour::TEXT_LABEL);
        let edit = inside.add(
            egui::TextEdit::singleline(&mut self.search.query)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(text::row())
                .text_color(colour::TEXT_PRIMARY)
                .hint_text(egui::RichText::new("Search or run a command").color(colour::TEXT_META))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.search.focus) {
            edit.request_focus();
        }
        if edit.changed() {
            self.search.chosen = 0;
        }

        // The list under it.
        let list_w = room.width().max(size::SEARCH_LIST_W);
        let list = egui::Area::new(egui::Id::new("search list"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(
                room.center().x - list_w / 2.0,
                room.bottom() + size::GAP,
            ))
            .show(ui.ctx(), |ui| {
                widgets::dialog_frame().show(ui, |ui| {
                    ui.set_width(list_w - 2.0 * size::GAP);
                    let rows: Vec<widgets::Result<'_>> = shown
                        .iter()
                        .map(|item| widgets::Result {
                            icon: Some(item.kind.icon()),
                            name: &item.name,
                            detail: &item.detail,
                            right: if item.keys.is_empty() {
                                item.kind.label()
                            } else {
                                item.keys
                            },
                        })
                        .collect();
                    let clicked = widgets::result_list(
                        ui,
                        &rows,
                        &mut self.search.chosen,
                        size::SEARCH_LIST_H,
                        "Nothing found.",
                    );
                    if let Some(n) = clicked {
                        done = Some(shown[n].target.clone());
                    }
                });
            });
        let clicked_away = ui.input(|i| i.pointer.any_pressed())
            && !list.response.contains_pointer()
            && !room.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default());
        if escape || clicked_away || done.is_some() {
            self.search.open = false;
        }
        if let Some(target) = done {
            self.do_target(target);
        }
    }

    /// Does what a result is for.
    fn do_target(&mut self, target: Target) {
        match target {
            Target::Command(command) => self.asked_command = Some(command),
            Target::Entity(id) => {
                self.selection.only(id);
                self.asked_command = Some(Command::Frame);
            }
            Target::File(path) => {
                let entry = self
                    .library
                    .as_ref()
                    .and_then(|l| l.entries().iter().find(|e| e.path == path).cloned());
                if let Some(entry) = entry {
                    self.open_entry(&entry);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
