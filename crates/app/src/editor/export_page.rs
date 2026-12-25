//! File › Export…: the project's exports, and the settings of the one shown.
//! What's beside it is in `export_beside.rs`, making one in
//! `export_making.rs`, and what came of it in `export_done.rs`.

use super::Editor;
use super::doc_tabs::Front;
use super::export_beside::Looking;
use super::export_making::{Going, Made};
use super::export_rows::{self, Asks, Choices, Files, Part};
use crate::export::{OwnAbout, Settings};
use crate::level_file::Purpose;
use crate::library::Kind;
use crate::ui::fields::{self, Renamed};
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Rect, Ui};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The Export page's own state.
#[derive(Default)]
pub(super) struct ExportPage {
    pub(super) is_open: bool,
    /// The export shown, by its place among the project's.
    at: usize,
    search: String,
    /// The one being renamed, what's typed, and whether that's new.
    renaming: Option<(usize, String, bool)>,
    /// A part asked for from the list, and the one at the page's top.
    go_to: Option<Part>,
    part: Part,
    /// The files the rows offer, and which of the Library's revisions they're
    /// from.
    files: Option<(u64, Rc<Files>)>,
    pub(super) looking: Looking,
    pub(super) going: Option<Going>,
    /// Those still to be made after that one.
    pub(super) waiting: Vec<Settings>,
    /// What came of each made since the project opened, by its name.
    pub(super) made: BTreeMap<String, Made>,
    /// Whether what came of the one shown is in front, not its settings.
    pub(super) shows_made: bool,
    /// Whether the files left out are listed.
    pub(super) lists_unused: bool,
    /// The certificate's password, for as long as Cascade is open.
    pub(super) password: String,
    /// Those waiting for it to be typed.
    pub(super) asks_password: Option<Vec<Settings>>,
    /// What the window for a folder or a certificate was opened for.
    asked_for: usize,
}

/// A name not taken among `exports`, from `start`.
fn free_name(exports: &[Settings], start: &str) -> String {
    let is_free = |name: &String| !exports.iter().any(|e| e.name == *name);
    let start = start
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end();
    std::iter::once(start.to_string())
        .chain((2..).map(|n| format!("{start} {n}")))
        .find(is_free)
        .unwrap_or_default()
}

/// Why an export can't be called `name` among `exports`, if it can't.
fn name_trouble(exports: &[Settings], name: &str) -> Option<String> {
    if exports.iter().any(|e| e.name.eq_ignore_ascii_case(name)) {
        Some(format!("There's an export called {name} already"))
    } else if !crate::library::valid_name(name) {
        Some(format!(
            "{name} can't be a folder's name, which an export's is: leave out \\ / : * ? \" < > and |"
        ))
    } else {
        None
    }
}

impl Editor {
    /// Opens the Export page on its tab and brings it in front.
    pub(super) fn show_exports(&mut self) {
        if self.project.is_none() {
            self.message = Some("Only a project's game can be exported: open one first".into());
            return;
        }
        if !self.export_page.is_open {
            // From its top, wherever another project's was left.
            self.export_page.is_open = true;
            self.export_page.go_to = Some(Part::default());
        }
        self.in_front = Front::Export;
    }

    /// The project's exports: one to start from, until it has its own.
    pub(super) fn exports(&self) -> Vec<Settings> {
        let own = self.project.as_ref().map(|p| p.file.exports.clone());
        own.filter(|exports| !exports.is_empty())
            .unwrap_or_else(|| vec![Settings::default()])
    }

    /// The one shown.
    pub(super) fn export_shown(&self) -> Settings {
        let mut exports = self.exports();
        let at = self.export_page.at.min(exports.len() - 1);
        exports.swap_remove(at)
    }

    fn set_exports(&mut self, exports: Vec<Settings>) {
        let Some(project) = &mut self.project else {
            return;
        };
        if project.file.exports == exports {
            return;
        }
        project.file.exports = exports;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the exports' settings: {why}"));
        }
    }

    /// What File says of making one with a click: the one shown on the page,
    /// again once it's been made.
    pub(super) fn export_again_words(&self) -> String {
        let name = self.export_again();
        if self.export_page.made.contains_key(&name) {
            format!("Export {name} again")
        } else {
            format!("Export {name}")
        }
    }

    /// The export that makes: the last made, or the first.
    fn export_again(&self) -> String {
        let exports = self.exports();
        let shown = exports.get(self.export_page.at);
        let made = shown.filter(|e| self.export_page.made.contains_key(&e.name));
        made.or(exports.first())
            .map(|export| export.name.clone())
            .unwrap_or_default()
    }

    /// Makes that one, its page in front.
    pub(super) fn make_export_again(&mut self) {
        let name = self.export_again();
        self.show_exports();
        let exports = self.exports();
        if let Some(at) = exports.iter().position(|e| e.name == name) {
            self.export_page.at = at;
            self.make_exports(vec![exports[at].clone()]);
        }
    }

    // ---- The list at the left

    /// The left panel while the page is in front: the exports, and the parts
    /// of the settings of the one shown.
    pub(super) fn exports_list(&mut self, ui: &mut Ui, area: Rect) {
        let (under, add) = frame::column_head_add(ui, area, "Exports", "", "Add an export");
        let mut exports = self.exports();
        if add {
            let name = free_name(&exports, "Windows");
            exports.push(Settings {
                name: name.clone(),
                ..Settings::default()
            });
            self.export_page.at = exports.len() - 1;
            self.export_page.shows_made = false;
            self.export_page.renaming = Some((exports.len() - 1, name, true));
            self.set_exports(exports.clone());
        }
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(under.shrink2(egui::vec2(0.0, size::GAP)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inside.set_clip_rect(under);
        inside.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                self.export_names(ui, exports);
                ui.add_space(size::SECTION_GAP);
                ui.horizontal(|ui| {
                    ui.add_space(size::ROW_PAD);
                    widgets::label(ui, "Its settings", text::card_title(), colour::TEXT_PRIMARY);
                });
                ui.add_space(size::GAP);
                let page = &mut self.export_page;
                for part in Part::ALL {
                    let lit = !page.shows_made && page.part == part;
                    if frame::list_row(ui, None, part.name(), "", 0, lit).1.clicked() {
                        page.shows_made = false;
                        page.search.clear();
                        page.go_to = Some(part);
                    }
                }
                let note = "Each export keeps its own settings, in the project's file. A click on a part goes to it.";
                let room = ui.available_rect_before_wrap();
                frame::empty_note(ui, room, note);
            });
    }

    /// The exports' rows: a click shows one, and they're renamed, copied,
    /// deleted and dragged into order as every list is.
    fn export_names(&mut self, ui: &mut Ui, mut exports: Vec<Settings>) {
        let was = exports.clone();
        let mut act = None;
        let mut rows = Vec::new();
        for (n, export) in exports.iter().enumerate() {
            let page = &mut self.export_page;
            let renaming = page.renaming.as_ref().is_some_and(|(at, ..)| *at == n);
            let is_going = page
                .going
                .as_ref()
                .is_some_and(|g| g.settings.name == export.name);
            let quiet = match page.made.get(&export.name) {
                _ if renaming => "",
                _ if is_going => "being made",
                Some(made) if made.result.is_err() => "didn't work",
                Some(_) => "made",
                None => "",
            };
            let shown = if renaming { "" } else { &export.name };
            let picked = n == page.at.min(exports.len() - 1);
            let (row, response) = frame::list_row_sensing(
                ui,
                None,
                shown,
                quiet,
                0,
                picked,
                egui::Sense::click_and_drag(),
            );
            rows.push(row);
            if response.clicked() {
                page.at = n;
                page.shows_made = false;
                page.lists_unused = false;
            }
            if response.double_clicked() {
                act = Some((n, Act::Rename));
            }
            if response.drag_stopped() {
                act = Some((n, Act::Drop));
            }
            response.context_menu(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                for (words, asked) in [
                    ("Rename", Act::Rename),
                    ("Duplicate", Act::Duplicate),
                    ("Delete", Act::Delete),
                ] {
                    if widgets::menu_row(ui, words, "").clicked() {
                        act = Some((n, asked));
                        ui.close();
                    }
                }
            });
            if renaming && let Some((_, typed, first)) = &mut page.renaming {
                let id = egui::Id::new(("rename export", n));
                let room = row.shrink2(egui::vec2(size::ROW_PAD - 4.0, 1.0));
                let answer = fields::rename_in(ui, room, id, &export.name, typed, *first);
                *first = false;
                match answer {
                    Renamed::Typing => {}
                    Renamed::Leave => page.renaming = None,
                    Renamed::Keep(name) => act = Some((n, Act::Named(name))),
                }
            }
        }
        if let Some((n, act)) = act {
            self.change_exports(ui, &mut exports, n, act, &rows);
        }
        if exports != was {
            self.set_exports(exports);
        }
    }

    /// Does `act` to the export at `n`, the list's rows being at `rows`.
    fn change_exports(
        &mut self,
        ui: &Ui,
        exports: &mut Vec<Settings>,
        n: usize,
        act: Act,
        rows: &[Rect],
    ) {
        let page = &mut self.export_page;
        match act {
            Act::Rename => page.renaming = Some((n, exports[n].name.clone(), true)),
            Act::Named(name) => {
                page.renaming = None;
                if let Some(why) = name_trouble(exports, &name) {
                    self.message = Some(why);
                    return;
                }
                if let Some(made) = page.made.remove(&exports[n].name) {
                    page.made.insert(name.clone(), made);
                }
                exports[n].name = name;
            }
            Act::Duplicate => {
                let name = free_name(exports, &exports[n].name);
                let copy = Settings {
                    name: name.clone(),
                    // Never over the first one's game.
                    into: String::new(),
                    ..exports[n].clone()
                };
                exports.insert(n + 1, copy);
                page.at = n + 1;
                page.shows_made = false;
                page.renaming = Some((n + 1, name, true));
            }
            Act::Delete => {
                let gone = exports.remove(n);
                page.made.remove(&gone.name);
                page.at = page.at.min(exports.len().saturating_sub(1));
                page.shows_made = false;
                self.message = Some(format!(
                    "Deleted the export {}: a game made with it stays in its folder",
                    gone.name
                ));
            }
            Act::Drop => {
                let Some(at) = ui.input(|i| i.pointer.latest_pos()) else {
                    return;
                };
                let to = rows.iter().filter(|row| row.center().y < at.y).count();
                let to = if to > n { to - 1 } else { to };
                let shown = exports.get(page.at).map(|e| e.name.clone());
                let moved = exports.remove(n);
                exports.insert(to.min(exports.len()), moved);
                page.at = exports
                    .iter()
                    .position(|e| Some(&e.name) == shown.as_ref())
                    .unwrap_or(0);
            }
        }
    }

    // ---- The page

    /// Draws the page over `area`: the settings of the export shown, or what
    /// came of making it.
    pub(super) fn exports_page(&mut self, ui: &mut Ui, area: Rect) {
        self.look_at_export(ui.ctx());
        ui.painter().rect_filled(area, 0.0, colour::APP);
        let [pad_y, pad_x] = size::PAGE_PAD;
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area.shrink2(egui::vec2(pad_x, pad_y)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let ui = &mut page;
        let mut now = self.export_shown();
        if self.export_page.shows_made && self.export_page.made.contains_key(&now.name) {
            self.export_made(ui, &now);
            return;
        }
        let was = now.clone();
        let mut typed = self.export_page.search.clone();
        let subtitle = "For Windows 10 and later, 64-bit. Made with the settings below.";
        widgets::page_head(ui, &now.name, subtitle, |ui| {
            let name = "Search settings";
            fields::search_box(ui, name, &mut typed, name, size::SEARCH_SETTINGS_W);
        });
        ui.add_space(size::GAP);
        let choices = self.export_choices(&now);
        let go_to = self.export_page.go_to.take();
        let room = egui::vec2(
            size::SETTINGS_PAGE_W.min(ui.available_width()),
            ui.available_height(),
        );
        let (asks, seen) = ui
            .allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("export", self.export_page.at))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let done = export_rows::rows(ui, &mut now, &choices, &typed, go_to);
                        ui.add_space(size::SECTION_GAP);
                        done
                    })
                    .inner
            })
            .inner;
        let page = &mut self.export_page;
        page.search = typed;
        // One gone to stays lit though the page's end keeps it from the top.
        let is_moved =
            ui.input(|i| i.smooth_scroll_delta().y != 0.0 || i.pointer.is_decidedly_dragging());
        if let Some(part) = go_to {
            page.part = part;
        } else if is_moved {
            page.part = seen;
        }
        match asks {
            Some(Asks::Folder) => self.ask_for_export(Purpose::ExportFolder),
            Some(Asks::Certificate) => self.ask_for_export(Purpose::Certificate),
            None => {}
        }
        if now != was {
            now.tidy();
            self.change_shown(|export| *export = now);
        }
    }

    /// Changes the export shown.
    pub(super) fn change_shown(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut exports = self.exports();
        let at = self.export_page.at.min(exports.len() - 1);
        change(&mut exports[at]);
        self.set_exports(exports);
    }

    fn ask_for_export(&mut self, purpose: Purpose) {
        self.export_page.asked_for = self.export_page.at;
        self.file_window.ask(purpose, "", "");
    }

    /// Takes the folder or certificate chosen for an export: a place in the
    /// project from its folder, so it's there on another computer too.
    pub(super) fn chosen_for_export(&mut self, purpose: Purpose, path: &std::path::Path) {
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else {
            return;
        };
        let place = path.strip_prefix(&root).unwrap_or(path);
        let place = place.to_string_lossy().replace('\\', "/");
        if purpose != Purpose::Certificate && root.starts_with(path) {
            self.message = Some(
                "A game can't go in the project's own folder, or one round it: choose a folder of its own"
                    .into(),
            );
            return;
        }
        self.export_page.at = self.export_page.asked_for;
        self.change_shown(|export| match purpose {
            Purpose::Certificate => export.certificate = place,
            _ => export.into = place,
        });
    }

    /// The project's files as the rows offer them, listed again only once the
    /// Library changes.
    fn export_files(&mut self) -> Rc<Files> {
        let Some(library) = &self.library else {
            return Rc::default();
        };
        let revision = library.revision();
        if let Some((of, files)) = &self.export_page.files
            && *of == revision
        {
            return files.clone();
        }
        let entries = library.entries();
        let of = |kind: Kind| entries.iter().filter(move |e| e.kind == kind);
        let files = Rc::new(Files {
            pictures: self.picture_choices(),
            levels: of(Kind::Level).map(|e| e.path.clone()).collect(),
            folders: of(Kind::Folder).map(|e| e.path.clone()).collect(),
            places: entries.iter().map(|e| e.path.clone()).collect(),
        });
        self.export_page.files = Some((revision, files.clone()));
        files
    }

    fn export_choices(&mut self, now: &Settings) -> Choices {
        let files = self.export_files();
        let Some(project) = &self.project else {
            return Choices::default();
        };
        let about = &project.file.about;
        let mut features = project.file.features();
        features.retain(|word| !now.features.contains(word));
        Choices {
            about: OwnAbout {
                name: project.file.name.clone(),
                version: project.file.version.clone(),
                studio: about.studio.clone(),
                copyright: about.copyright.clone(),
                description: about.description.clone(),
            },
            files,
            first: project.file.main.clone(),
            languages: project
                .file
                .languages()
                .into_iter()
                .map(|code| {
                    let name = super::translations::language_name(&code);
                    (code, name)
                })
                .collect(),
            features,
            place: now.place(),
            graphics: project.file.graphics.clone(),
        }
    }
}

/// What a list's row was asked to do.
enum Act {
    Rename,
    Named(String),
    Duplicate,
    Delete,
    Drop,
}

#[cfg(test)]
#[path = "export_page_tests.rs"]
mod tests;
