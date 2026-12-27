//! The launcher's Projects page: the projects opened last as cards (a
//! click opens one in the editor; a right-click forgets it), **New
//! project** (a pop-up asking its name and the folder to make it in,
//! which is remembered), **Open…** (the system's folder window, for a
//! project's folder), and the test scene, for trying the editor.

use super::{Launcher, Opening};
use crate::level_file::{FileWindow, Purpose};
use crate::project::{self, Recent};
use crate::ui::fields;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Ui, vec2};
use std::path::PathBuf;

/// The settings keys the recent projects and the folder new ones are made
/// in are kept under.
pub(super) const RECENT_KEY: &str = crate::project::RECENT_KEY;
pub(super) const FOLDER_KEY: &str = "new_projects_folder";

/// What the Projects page remembers.
pub(super) struct ProjectsPage {
    /// The projects opened last.
    pub(super) recent: Recent,
    /// The folder new projects are made in.
    pub(super) folder: PathBuf,
    /// The New project pop-up, while it's open.
    making: Option<Making>,
    /// The system's folder window, for Open… and for choosing where new
    /// projects go; and which it was opened for.
    window: FileWindow,
    choosing_folder: bool,
    /// When the computer showed no folder window for Open…: a place to
    /// type the project's folder instead.
    typing_place: Option<String>,
    /// Whether what's remembered changed and should be saved.
    pub(super) changed: bool,
    /// A project being renamed or deleted from its card, while its pop-up
    /// is open.
    card: Option<CardAsk>,
}

/// A project about to be made.
#[derive(Debug, Clone, Default, PartialEq)]
struct Making {
    /// The name typed.
    name: String,
    /// Whether its game is in 3D.
    in_3d: bool,
    /// Why the last try failed.
    problem: Option<String>,
}

/// What a project card's right-click asked for.
#[derive(Debug, Clone, PartialEq)]
enum CardAsk {
    /// Renaming the project in `root`: the name typed, and why the last
    /// try failed.
    Rename {
        root: PathBuf,
        name: String,
        problem: Option<String>,
        /// Whether its box has been given the keyboard yet.
        focused: bool,
    },
    /// Deleting it, once agreed, and why the last try failed.
    Delete {
        root: PathBuf,
        problem: Option<String>,
    },
}

impl ProjectsPage {
    /// The page, remembering `recent` and `folder` from the settings.
    pub(super) fn new(recent: Recent, folder: Option<PathBuf>) -> Self {
        Self {
            recent,
            folder: folder.unwrap_or_else(project::first_folder),
            making: None,
            window: FileWindow::default(),
            choosing_folder: false,
            typing_place: None,
            changed: false,
            card: None,
        }
    }
}

impl Launcher {
    /// Draws the Projects page; what it asked to open.
    pub(super) fn projects_page(&mut self, ui: &mut Ui) -> Option<Opening> {
        let mut opening = None;
        widgets::page_head(
            ui,
            "Projects",
            "Each game is a folder of its own. Open one, or make a new one.",
            |ui| {
                if widgets::primary(ui, "New project").clicked() {
                    self.projects.making = Some(Making::default());
                }
                if widgets::plain(ui, "Open…").clicked() {
                    self.projects.choosing_folder = false;
                    self.projects
                        .window
                        .ask(Purpose::Folder, "", crate::level_file::EXTENSION);
                }
                if widgets::plain(ui, "Test scene")
                    .on_hover_text("Open the editor on the test scene, without a project")
                    .clicked()
                {
                    opening = Some(Opening::TestScene);
                }
            },
        );
        // No folder window on this computer: the project's place, typed.
        if let Some(mut place) = self.projects.typing_place.take() {
            let mut keep = true;
            widgets::sentence(
                ui,
                "This computer showed no folder window. Type the project's folder instead:",
            );
            ui.horizontal(|ui| {
                let field = fields::text_box(
                    ui,
                    "Project folder",
                    &mut place,
                    "/home/me/Games/My game",
                    size::NEW_PROJECT_W,
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (widgets::primary(ui, "Open").clicked() || enter) && !place.trim().is_empty() {
                    opening = Some(Opening::Project(std::path::PathBuf::from(place.trim())));
                    keep = false;
                }
                if widgets::plain(ui, "Cancel").clicked() {
                    keep = false;
                }
            });
            if keep {
                self.projects.typing_place = Some(place);
            }
        }
        if let Some(problem) = &self.problem {
            ui.add_space(size::PAGE_BLOCK_GAP);
            widgets::label(ui, problem, text::setting_hint(), colour::ERROR_TEXT);
        }
        ui.add_space(size::PAGE_BLOCK_GAP);
        if self.projects.recent.projects.is_empty() {
            widgets::sentence(
                ui,
                "No projects yet. Press New project to make your first, or Open… to open a project's folder.",
            );
        }
        let mut forget = None;
        let mut ask = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing =
                vec2(size::launcher::CARD_GAP, size::launcher::CARD_GAP);
            for root in &self.projects.recent.projects {
                let card = project_card(ui, root);
                if card.clicked() {
                    opening = Some(Opening::Project(root.clone()));
                }
                card.context_menu(|ui| {
                    ui.set_width(size::FILE_MENU_W);
                    if widgets::menu_row(ui, "Rename…", "").clicked() {
                        let name = project::open(root).map(|p| p.file.name).unwrap_or_default();
                        ask = Some(CardAsk::Rename {
                            root: root.clone(),
                            name,
                            problem: None,
                            focused: false,
                        });
                        ui.close();
                    }
                    if widgets::menu_row(ui, "Forget it here", "").clicked() {
                        forget = Some(root.clone());
                        ui.close();
                    }
                    widgets::menu_line(ui);
                    if widgets::menu_row(ui, "Delete…", "").clicked() {
                        ask = Some(CardAsk::Delete {
                            root: root.clone(),
                            problem: None,
                        });
                        ui.close();
                    }
                });
            }
        });
        if let Some(root) = forget {
            self.projects.recent.forget(&root);
            self.projects.changed = true;
        }
        if ask.is_some() {
            self.projects.card = ask;
        }
        self.card_pop_up(ui.ctx());
        match self.projects.window.chosen() {
            Some((Purpose::Folder, Some(path))) if self.projects.choosing_folder => {
                self.projects.folder = path;
                self.projects.changed = true;
            }
            Some((Purpose::Folder, Some(path))) => opening = Some(Opening::Project(path)),
            // No window came up: the folder is typed instead.
            Some((Purpose::Folder, None)) if self.projects.window.never_shown() => {
                if self.projects.choosing_folder {
                    if let Some(making) = &mut self.projects.making {
                        making.problem = Some("This computer showed no folder window: type the folder in the box above.".to_string());
                    }
                } else {
                    self.projects.typing_place = Some(String::new());
                }
            }
            _ => {}
        }
        if let Some(made) = self.new_project(ui.ctx()) {
            opening = Some(Opening::Project(made));
        }
        opening
    }

    /// The New project pop-up while it's open: the project made, once it
    /// is.
    fn new_project(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        let Making {
            mut name,
            mut in_3d,
            mut problem,
        } = self.projects.making.clone()?;
        let mut asked = None;
        let frame = widgets::dialog_frame();
        let folder = self.projects.folder.display().to_string();
        let modal = egui::Modal::new(egui::Id::new("new project"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(size::NEW_PROJECT_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                widgets::label(ui, "New project", text::card_name(), colour::TEXT_EMPHASIS);
                ui.add_space(size::GAP);
                fields::row(ui, "Name", |ui| {
                    let field =
                        fields::text_box(ui, "Project name", &mut name, "My game", f32::INFINITY);
                    if !ui.ctx().memory(|m| m.has_focus(field.id)) && name.is_empty() {
                        field.request_focus();
                    }
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        asked = Some(true);
                    }
                });
                ui.add_space(size::GAP);
                widgets::label(ui, "The game is", text::row(), colour::TEXT_LABEL);
                kind_cards(ui, &mut in_3d);
                widgets::label(
                    ui,
                    "A project is one or the other. This can't be changed later.",
                    text::small(),
                    colour::TEXT_META,
                );
                ui.add_space(size::GAP);
                // The folder it goes in, typed or chosen: typing works
                // whatever windows the computer offers.
                fields::row(ui, "Make it in", |ui| {
                    let mut typed = folder.clone();
                    if fields::text_box(ui, "Folder", &mut typed, "A folder", f32::INFINITY)
                        .changed()
                    {
                        self.projects.folder = std::path::PathBuf::from(typed.trim());
                        self.projects.changed = true;
                    }
                });
                widgets::label(
                    ui,
                    &format!(
                        "Makes {}",
                        std::path::Path::new(&folder).join(name.trim()).display()
                    ),
                    text::small(),
                    colour::TEXT_META,
                );
                ui.horizontal(|ui| {
                    ui.add_space(size::FIELD_LABEL_W + size::GAP);
                    if widgets::plain(ui, "Choose the folder…").clicked() {
                        self.projects.choosing_folder = true;
                        self.projects
                            .window
                            .ask(Purpose::Folder, "", crate::level_file::EXTENSION);
                    }
                });
                if let Some(problem) = &problem {
                    widgets::label(ui, problem, text::row(), colour::ERROR_TEXT);
                }
                widgets::label(
                    ui,
                    if in_3d {
                        "Starts with a sun, a floor and a camera."
                    } else {
                        "Starts with an empty level."
                    },
                    text::small(),
                    colour::TEXT_META,
                );
                ui.add_space(size::GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                    if ui
                        .add_enabled_ui(!name.trim().is_empty(), |ui| {
                            widgets::primary(ui, "Make the project")
                        })
                        .inner
                        .clicked()
                    {
                        asked = Some(true);
                    }
                    if widgets::plain(ui, "Cancel").clicked() {
                        asked = Some(false);
                    }
                });
            });
        if modal.should_close() && asked.is_none() {
            asked = Some(false);
        }
        match asked {
            Some(false) => {
                self.projects.making = None;
                None
            }
            Some(true) => {
                if !self.projects.folder.exists() {
                    let _ = std::fs::create_dir_all(&self.projects.folder);
                }
                match project::create_in(&self.projects.folder, &name, in_3d) {
                    Ok(made) => {
                        self.projects.making = None;
                        Some(made.root)
                    }
                    Err(why) => {
                        self.projects.making = Some(Making {
                            name,
                            in_3d,
                            problem: Some(why),
                        });
                        None
                    }
                }
            }
            None => {
                problem = problem.filter(|_| !name.is_empty());
                self.projects.making = Some(Making {
                    name,
                    in_3d,
                    problem,
                });
                None
            }
        }
    }
}

impl Launcher {
    /// The pop-up a project card's Rename… or Delete… opened, while open.
    fn card_pop_up(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.projects.card.clone() else {
            return;
        };
        let mut done: Option<Result<Option<PathBuf>, String>> = None;
        let mut closed = false;
        let mut next = ask.clone();
        let modal = egui::Modal::new(egui::Id::new("project card"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(size::NEW_PROJECT_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                let problem = match &mut next {
                    CardAsk::Rename {
                        name,
                        problem,
                        focused,
                        ..
                    } => {
                        widgets::label(ui, "Rename the project", text::card_name(), colour::TEXT_EMPHASIS);
                        widgets::sentence(ui, "Its name, its project file and its folder all take the new name.");
                        ui.add_space(size::GAP);
                        fields::row(ui, "Name", |ui| {
                            let field = fields::text_box(ui, "New name", name, "My game", f32::INFINITY);
                            // Ready to type into, its old name picked.
                            if !*focused {
                                field.request_focus();
                                if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), field.id) {
                                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(name.chars().count()),
                                    )));
                                    state.store(ui.ctx(), field.id);
                                }
                                *focused = true;
                            }
                            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                done = Some(Ok(None));
                            }
                        });
                        problem.clone()
                    }
                    CardAsk::Delete { root, problem } => {
                        let name = project::open(root).map_or_else(
                            |_| root.display().to_string(),
                            |p| p.file.name,
                        );
                        widgets::label(ui, &format!("Delete {name}?"), text::card_name(), colour::TEXT_EMPHASIS);
                        widgets::sentence(
                            ui,
                            &format!(
                                "Its whole folder, {}, goes to the Recycle Bin, with every level and picture in it. It can be brought back from there.",
                                root.display()
                            ),
                        );
                        problem.clone()
                    }
                };
                if let Some(problem) = &problem {
                    widgets::label(ui, problem, text::row(), colour::ERROR_TEXT);
                }
                ui.add_space(size::GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                    let word = match next {
                        CardAsk::Rename { .. } => "Rename",
                        CardAsk::Delete { .. } => "Delete",
                    };
                    if widgets::primary(ui, word).clicked() {
                        done = Some(Ok(None));
                    }
                    if widgets::plain(ui, "Cancel").clicked() {
                        closed = true;
                    }
                });
            });
        if modal.should_close() && done.is_none() {
            closed = true;
        }
        if closed {
            self.projects.card = None;
            return;
        }
        if done.is_some() {
            let result = match &next {
                CardAsk::Rename { root, name, .. } => project::rename(root, name).map(Some),
                CardAsk::Delete { root, .. } => project::delete(root).map(|()| None),
            };
            match result {
                Ok(renamed) => {
                    let root = match &next {
                        CardAsk::Rename { root, .. } | CardAsk::Delete { root, .. } => root.clone(),
                    };
                    match renamed {
                        // A renamed project keeps its place in the list.
                        Some(to) => {
                            for kept in &mut self.projects.recent.projects {
                                if *kept == root {
                                    kept.clone_from(&to);
                                }
                            }
                        }
                        None => self.projects.recent.forget(&root),
                    }
                    self.projects.changed = true;
                    self.projects.card = None;
                }
                Err(why) => {
                    match &mut next {
                        CardAsk::Rename { problem, .. } | CardAsk::Delete { problem, .. } => {
                            *problem = Some(why);
                        }
                    }
                    self.projects.card = Some(next);
                }
            }
            return;
        }
        self.projects.card = Some(next);
    }
}

/// The two kinds of game side by side, the one chosen outlined.
fn kind_cards(ui: &mut Ui, in_3d: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
        let width = (ui.available_width() - 2.0 * size::GAP) / 2.0;
        for (is, name, words) in [
            (
                false,
                "2D",
                "Pictures and tile maps, seen from the side or from above.",
            ),
            (
                true,
                "3D",
                "Shapes, lights and cameras, in a world you go round in.",
            ),
        ] {
            let on = *in_3d == is;
            let (rect, response) = ui.allocate_exact_size(
                vec2(width, size::launcher::KIND_CARD_H),
                egui::Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name)
            });
            #[cfg(test)]
            crate::ui::test_window::note(&response, name);
            if response.clicked() {
                *in_3d = is;
            }
            let line = if on {
                egui::Stroke::new(1.5, colour::ACCENT)
            } else {
                egui::Stroke::new(size::LINE, colour::CARD_BORDER)
            };
            let fill = if response.hovered() {
                colour::HOVER
            } else {
                colour::CARD
            };
            let round = egui::CornerRadius::same(size::radius::CARD);
            ui.painter().rect_filled(rect, round, fill);
            let split = rect.top() + size::launcher::KIND_PICTURE_H;
            let picture = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), split));
            paint_kind(&ui.painter_at(picture), picture, is);
            ui.painter()
                .rect_stroke(rect, round, line, egui::StrokeKind::Inside);
            let under = egui::Rect::from_min_max(egui::pos2(rect.left(), split), rect.max)
                .shrink2(vec2(size::CARD_PAD, size::GAP));
            let mut inside = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(under)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            inside.spacing_mut().item_spacing.y = 2.0;
            widgets::label(&mut inside, name, text::card_name(), colour::TEXT_EMPHASIS);
            inside.add(
                egui::Label::new(
                    egui::RichText::new(words)
                        .font(text::small())
                        .color(colour::TEXT_META),
                )
                .selectable(false)
                .wrap(),
            );
        }
    });
}

/// A small picture of a game in 2D, or in 3D, filling `room`.
fn paint_kind(painter: &egui::Painter, room: egui::Rect, in_3d: bool) {
    let rgb = egui::Color32::from_rgb;
    let at = |x: f32, y: f32| room.min + vec2(x * room.width(), y * room.height());
    let flat = |x0: f32, y0: f32, x1: f32, y1: f32, ink| {
        painter.rect_filled(egui::Rect::from_min_max(at(x0, y0), at(x1, y1)), 0.0, ink);
    };
    let side = |points: [[f32; 2]; 4], ink| {
        painter.add(egui::Shape::convex_polygon(
            points.map(|[x, y]| at(x, y)).to_vec(),
            ink,
            egui::Stroke::NONE,
        ));
    };
    let round = egui::CornerRadius {
        nw: size::radius::CARD,
        ne: size::radius::CARD,
        ..egui::CornerRadius::ZERO
    };
    painter.rect_filled(room, round, rgb(0x9c, 0xc6, 0xe0));
    if !in_3d {
        for (x, y) in [(0.12, 0.2), (0.62, 0.12)] {
            flat(x, y, x + 0.16, y + 0.07, rgb(0xe8, 0xf1, 0xf4));
        }
        flat(0.0, 0.72, 1.0, 1.0, rgb(0x8a, 0x5c, 0x3c));
        flat(0.0, 0.72, 1.0, 0.79, rgb(0x74, 0xa8, 0x4c));
        flat(0.55, 0.44, 0.84, 0.51, rgb(0xb0, 0x74, 0x40));
        flat(0.66, 0.31, 0.72, 0.41, rgb(0xf2, 0xc2, 0x4e));
        flat(0.26, 0.56, 0.34, 0.72, rgb(0x46, 0x78, 0xb4));
        flat(0.26, 0.44, 0.34, 0.56, rgb(0xe8, 0xb8, 0x90));
        return;
    }
    flat(0.0, 0.46, 1.0, 1.0, rgb(0x9f, 0xb8, 0x78));
    side(
        [[0.5, 0.44], [1.06, 0.66], [0.5, 0.98], [-0.06, 0.66]],
        rgb(0xb0, 0xc4, 0x80),
    );
    side(
        [[0.42, 0.73], [0.64, 0.62], [0.86, 0.7], [0.64, 0.82]],
        rgb(0x7e, 0x94, 0x62),
    );
    for ([x, y], [w, h], ink) in [
        ([0.42, 0.72], [0.17, 0.42], [0xd9, 0x92, 0x52]),
        ([0.24, 0.8], [0.1, 0.2], [0x5e, 0x94, 0xd2]),
    ] {
        let shade = |by: f32| {
            let [r, g, b] = ink.map(|v: u8| (f32::from(v) * by) as u8);
            rgb(r, g, b)
        };
        // As wide for its height as the ground is.
        let up = w * 0.42;
        side(
            [[x - w, y - h - up], [x, y - h], [x, y], [x - w, y - up]],
            shade(0.92),
        );
        side(
            [[x, y - h], [x + w, y - h - up], [x + w, y - up], [x, y]],
            shade(0.68),
        );
        side(
            [
                [x, y - h - 2.0 * up],
                [x + w, y - h - up],
                [x, y - h],
                [x - w, y - h - up],
            ],
            shade(1.12),
        );
    }
}

/// A recent project's card: its name (read from its file) and its folder,
/// or why it can't be opened now.
fn project_card(ui: &mut Ui, root: &std::path::Path) -> egui::Response {
    let read = project::open(root);
    let (name, note, ink) = match &read {
        Ok(p) => (
            p.file.name.clone(),
            root.display().to_string(),
            colour::TEXT_META,
        ),
        Err(why) => (
            root.file_name().map_or_else(
                || root.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            ),
            why.clone(),
            colour::ERROR_TEXT,
        ),
    };
    let kind = match &read {
        Ok(p) if p.file.in_3d => "3D",
        Ok(_) => "2D",
        Err(_) => "",
    };
    card(ui, &name, kind, &note, ink).on_hover_text("Open it in the editor")
}

/// A card to click: its name, a quiet word at its corner, and a note under them.
pub(super) fn card(
    ui: &mut Ui,
    name: &str,
    corner: &str,
    note: &str,
    ink: egui::Color32,
) -> egui::Response {
    let size = vec2(
        size::launcher::PROJECT_CARD_W,
        size::launcher::PROJECT_CARD_H,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if response.hovered() {
        colour::HOVER
    } else {
        colour::CARD
    };
    let radius = egui::CornerRadius::same(size::radius::PROJECT_CARD);
    ui.painter().rect(
        rect,
        radius,
        fill,
        egui::Stroke::new(size::LINE, colour::CARD_BORDER),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(size::CARD_PAD);
    widgets::words(
        ui,
        inner,
        egui::Align2::LEFT_TOP,
        name,
        text::card_name(),
        colour::TEXT_EMPHASIS,
    );
    widgets::words(
        ui,
        inner,
        egui::Align2::RIGHT_TOP,
        corner,
        text::small(),
        colour::TEXT_META,
    );
    let below = egui::Rect::from_min_max(inner.min + vec2(0.0, 22.0), inner.max);
    // Lines as close as in any words, not as far apart as rows of buttons.
    let layout = egui::Layout::top_down(egui::Align::Min);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(below).layout(layout));
    child.add(
        egui::Label::new(egui::RichText::new(note).font(text::small()).color(ink))
            .selectable(false)
            .wrap(),
    );
    response
}
