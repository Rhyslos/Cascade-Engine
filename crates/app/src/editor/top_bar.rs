//! The bar across the top: File, Undo, Redo and the tools on the left, Play
//! over Properties, and the search with the project's and level's names.

use super::commands::Command;
use super::{Editor, Leaving, code_cards, library_panel, new_files, templates};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{ribbon, widgets};
use eframe::egui::{self, Align2, Rect, pos2, vec2};
use std::path::PathBuf;

/// A ribbon button's hint: what it does, what it would undo or redo, and
/// its key.
pub(super) fn hint(what: &str, next: Option<&str>, key: &str) -> String {
    match next {
        Some(step) => format!("{what}: {step} ({key})"),
        None => format!("Nothing to {} ({key})", what.to_lowercase()),
    }
}

/// The File menu, opened by its tab: opening and saving the level, the
/// project's settings and exports (`export` says the last again, with a
/// project open), and quitting.
pub(super) fn file_menu(
    tab: &egui::Response,
    settings: &mut bool,
    speed: &mut bool,
    command: &mut Option<Command>,
    export: Option<&str>,
) {
    egui::Popup::menu(tab).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        // A new file of each kind, as the Library's right-click offers.
        for new in new_files::NewFile::ALL {
            if new == new_files::NewFile::Folder {
                continue;
            }
            let kind = new.kind();
            let label = format!("New {}…", new.word());
            let row = widgets::menu_row_icon(
                ui,
                library_panel::kind_icon(kind),
                library_panel::kind_colour(kind),
                &label,
                "",
            );
            if row.clicked() {
                *command = Some(if new == new_files::NewFile::Entity {
                    Command::NewEntity
                } else {
                    Command::New(new)
                });
                ui.close();
            }
        }
        widgets::menu_line(ui);
        for (row, keys, chosen) in [
            ("Open…", "Ctrl + O", Command::Open),
            ("Import…", "", Command::Import),
            ("Save", "Ctrl + S", Command::Save),
            ("Save as…", "Ctrl + Shift + S", Command::SaveAs),
        ] {
            if widgets::menu_row(ui, row, keys).clicked() {
                *command = Some(chosen);
                ui.close();
            }
        }
        widgets::menu_line(ui);
        if let Some(export) = export {
            if widgets::menu_row(ui, "Project settings…", "").clicked() {
                *settings = true;
                ui.close();
            }
            if widgets::menu_row(ui, "Export…", "").clicked() {
                *command = Some(Command::Export);
                ui.close();
            }
            if widgets::menu_row(ui, export, "").clicked() {
                *command = Some(Command::ExportAgain);
                ui.close();
            }
        }
        if widgets::menu_row(ui, "Speed test…", "").clicked() {
            *speed = true;
            ui.close();
        }
        if widgets::menu_row(ui, "Documentation", "F1").clicked() {
            *command = Some(Command::Documentation);
            ui.close();
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Quit Cascade", "").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

impl Editor {
    /// Create › Sprite: in a project, a sprite file named first and a copy
    /// of it placed; without one, a sprite kept in the level alone.
    pub(super) fn create_sprite(&mut self, command: &mut Option<Command>) {
        if self.library.is_some() {
            self.ask_sprite_to_place();
        } else {
            *command = Some(Command::AddSprite);
        }
    }

    /// The tab bar: the tabs, and the level's name at the right. No logo:
    /// the window's own title bar shows it just above (the project lead,
    /// 2 December 2026).
    /// The ribbon's right end, before the play strip: the project's and
    /// the level's names, each opening its menu, an amber dot after the
    /// level's while it has changes not saved, and the search in the room
    /// left between them and the tools (`tools_end`).
    pub(super) fn ribbon_end(
        &mut self,
        ui: &mut egui::Ui,
        bar: Rect,
        tools_end: f32,
        command: &mut Option<Command>,
    ) {
        let inner = bar.shrink2(vec2(size::RIBBON_GROUP_PAD, 0.0));
        let mut right = inner.right();
        if self.has_unsaved() {
            let at = pos2(right - size::STATUS_DOT / 2.0, bar.center().y);
            ui.painter()
                .circle_filled(at, size::STATUS_DOT / 2.0, colour::WARNING);
            // A click on the dot saves, as Ctrl + S does.
            let spot = Rect::from_center_size(at, vec2(size::ICON_BUTTON, bar.height()));
            if ui
                .interact(spot, egui::Id::new("unsaved dot"), egui::Sense::click())
                .on_hover_text("Not saved: click to save (Ctrl + S)")
                .clicked()
            {
                *command = Some(Command::Save);
            }
            right -= size::STATUS_DOT + size::GAP;
        }
        // The level's name, then the project's, each opening its menu: the
        // project's levels to switch to, and the projects opened lately.
        let level = self.level_name();
        let level_w = widgets::width_of(ui, &level, text::tab());
        let level_spot =
            Rect::from_min_max(pos2(right - level_w, bar.top()), pos2(right, bar.bottom()));
        let level_click = ui
            .interact(
                level_spot,
                egui::Id::new("level name"),
                egui::Sense::click(),
            )
            .on_hover_text("Switch to another of the project's levels");
        let lit = |r: &egui::Response| {
            r.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(r))
        };
        let level_ink = if lit(&level_click) {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_PRIMARY
        };
        widgets::words(
            ui,
            level_spot,
            Align2::RIGHT_CENTER,
            &level,
            text::tab(),
            level_ink,
        );
        right -= level_w;
        self.levels_menu(&level_click);
        if let Some(project) = &self.project {
            let between = " / ";
            let room = Rect::from_min_max(inner.min, pos2(right, inner.bottom()));
            widgets::words(
                ui,
                room,
                Align2::RIGHT_CENTER,
                between,
                text::tab(),
                colour::TEXT_SEPARATOR,
            );
            right -= widgets::width_of(ui, between, text::tab());
            let name = project.file.name.clone();
            let name_w = widgets::width_of(ui, &name, text::tab());
            let spot =
                Rect::from_min_max(pos2(right - name_w, bar.top()), pos2(right, bar.bottom()));
            let click = ui
                .interact(spot, egui::Id::new("project name"), egui::Sense::click())
                .on_hover_text("Open a project opened lately");
            let ink = if lit(&click) {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_LABEL
            };
            widgets::words(ui, spot, Align2::RIGHT_CENTER, &name, text::tab(), ink);
            right -= name_w;
            self.projects_menu(&click);
        }

        // The search, at the right of the room left between the tools and
        // the names, as wide as it may be.
        right -= size::RIBBON_GAP;
        // Open, it widens over the tools to the left, for room to type.
        let left = if self.search.open {
            inner.left()
        } else {
            tools_end + size::RIBBON_GAP
        };
        let width = size::SEARCH_BOX_W.min((right - left).max(0.0));
        let search = Rect::from_min_size(
            pos2(right - width, bar.center().y - size::SEARCH_BOX_H / 2.0),
            vec2(width, size::SEARCH_BOX_H),
        );
        if width >= size::SEARCH_BOX_H * 1.5 {
            if self.search.open {
                let cover = Rect::from_min_max(
                    pos2(search.left() - size::RIBBON_GAP * 2.0, bar.top()),
                    pos2(search.right(), bar.bottom()),
                );
                ui.painter().rect_filled(cover, 0.0, colour::RIBBON);
            }
            self.search_box(ui, search);
        }
    }

    /// The level name's menu: the project's levels, the one open ticked, a
    /// click opening one on its tab.
    pub(super) fn levels_menu(&mut self, clicked: &egui::Response) {
        let levels = self
            .library
            .as_ref()
            .map(code_cards::level_files)
            .unwrap_or_default();
        let open = self.path.clone();
        let mut chosen = None;
        egui::Popup::menu(clicked).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            widgets::menu_heading(ui, "Levels");
            if levels.is_empty() {
                widgets::sentence(ui, "This project has no levels yet.");
            }
            for (_, path) in &levels {
                let full = self.library.as_ref().map(|l| l.root().join(path));
                let mark = if full.is_some() && full == open {
                    "✓"
                } else {
                    ""
                };
                if widgets::menu_row(ui, path, mark).clicked() {
                    chosen = full;
                    ui.close();
                }
            }
        });
        if let Some(path) = chosen {
            self.leave(Leaving::Level(path));
        }
    }

    /// The project name's menu: the projects the launcher opened lately,
    /// this one ticked, a click opening another (asking first about
    /// changes not saved).
    pub(super) fn projects_menu(&mut self, clicked: &egui::Response) {
        let here = self.project.as_ref().map(|p| p.root.clone());
        let mut chosen = None;
        egui::Popup::menu(clicked).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            widgets::menu_heading(ui, "Recent projects");
            let recent: Vec<PathBuf> = crate::project::recent_from_launcher()
                .into_iter()
                .filter(|p| p.is_dir())
                .collect();
            if recent.is_empty() {
                widgets::sentence(ui, "No other projects opened lately.");
            }
            for root in recent {
                let name = root.file_name().map_or_else(
                    || root.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let mark = if Some(&root) == here.as_ref() {
                    "✓"
                } else {
                    ""
                };
                if widgets::menu_row(ui, &name, mark)
                    .on_hover_text(root.display().to_string())
                    .clicked()
                {
                    if Some(&root) != here.as_ref() {
                        chosen = Some(root);
                    }
                    ui.close();
                }
            }
        });
        if let Some(root) = chosen {
            self.leave(Leaving::Project(root));
        }
    }

    /// Home's ribbon, in one row: Undo and Redo, Create's buttons, and
    /// the play strip at the right end, over Properties.
    pub(super) fn ribbon(
        &mut self,
        ui: &mut egui::Ui,
        band: Rect,
        over_properties: egui::Rangef,
        command: &mut Option<Command>,
    ) {
        if band.height() < 1.0 {
            return;
        }
        ui.painter().rect_filled(band, 0.0, colour::RIBBON);
        // The groups stop where the play strip, over Properties, starts.
        let groups = Rect::from_min_max(band.min, pos2(over_properties.min, band.bottom()));
        // One row: Undo and Redo, then Create's buttons.
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(groups.shrink2(vec2(size::RIBBON_GROUP_PAD, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.set_clip_rect(groups);
        row.spacing_mut().item_spacing.x = size::RIBBON_GAP;
        // File first, opening its menu, as the one row of tools starts.
        // Lit while its menu is open, which egui names after the File row.
        let menu_open = egui::Popup::is_id_open(row.ctx(), row.next_auto_id().with("popup"));
        let file = ribbon::menu_row(&mut row, "File", menu_open);
        let mut settings = false;
        let mut speed = false;
        let export = self.project.is_some().then(|| self.export_again_words());
        file_menu(&file, &mut settings, &mut speed, command, export.as_deref());
        if settings {
            self.show_project_settings();
        }
        if speed {
            self.open_speed_test(row.ctx());
        }
        ribbon::divider(&mut row);
        let bring_back = self.review.can_bring_back(self.history.steps_made());
        // A file's own page in front undoes on that file.
        let page = self.page_steps();
        let undo = row
            .add_enabled_ui(
                page.map_or(
                    bring_back.is_some() || (self.history.next_undo().is_some() && !self.running()),
                    |[back, _]| back,
                ),
                |ui| ribbon::icon_row(ui, Icon::Undo, "Undo"),
            )
            .inner;
        if undo.clicked() {
            *command = Some(Command::Undo);
        }
        let undoes = bring_back.map(|name| format!("bringing back {name}"));
        undo.on_hover_text(hint(
            "Undo",
            undoes.as_deref().or(self.history.next_undo()),
            "Ctrl + Z",
        ));
        let redo = row
            .add_enabled_ui(
                page.map_or(
                    self.history.next_redo().is_some() && !self.running(),
                    |[_, on]| on,
                ),
                |ui| ribbon::icon_row(ui, Icon::Redo, "Redo"),
            )
            .inner;
        if redo.clicked() {
            *command = Some(Command::Redo);
        }
        redo.on_hover_text(hint("Redo", self.history.next_redo(), "Ctrl + Y"));
        ribbon::divider(&mut row);
        if self.front() == super::doc_tabs::Front::Flow {
            self.flow_ribbon(&mut row);
        } else if self.effect_in_front() {
            self.effects_ribbon(&mut row);
        } else if self.front() == super::doc_tabs::Front::Screen {
            self.screen_ribbon(&mut row);
        } else {
            self.home_ribbon(&mut row, command);
        }
        let tools_end = row.min_rect().right();
        self.ribbon_end(ui, groups, tools_end, command);
        self.play_strip(ui, band, over_properties, command);
    }

    /// Home's part of the ribbon's row: Create's buttons.
    pub(super) fn home_ribbon(&mut self, row: &mut egui::Ui, command: &mut Option<Command>) {
        ribbon::part_name(row, "Create");
        // Entity: an empty one, or one of the Library's New entity
        // templates, made as its file and placed in the middle of the view.
        let entity = ribbon::row(row, Icon::Empty, "Entity");
        let mut asked = None;
        egui::Popup::menu(&entity).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Empty entity", "").clicked() {
                *command = Some(Command::AddEntity);
                ui.close();
            }
            widgets::menu_line(ui);
            // The templates are of 2D things.
            let can = self.library.is_some() && !self.in_3d();
            for template in templates::Template::ALL
                .into_iter()
                .filter(|t| *t != templates::Template::Empty)
            {
                let row = ui.add_enabled_ui(can, |ui| {
                    widgets::menu_row_icon(
                        ui,
                        template.icon(),
                        colour::KIND_ENTITY,
                        template.label(),
                        "",
                    )
                });
                if row.inner.clicked() {
                    asked = Some(template);
                    ui.close();
                }
            }
        });
        if let Some(template) = asked {
            self.ask_entity_to_place(template);
        }
        entity.on_hover_text(
            "Add an entity in the middle of the view: an empty one (a place to group things under, or to mark a spot), or one made from a template, saved as its own file",
        );
        if self.in_3d() {
            self.create3(row, command);
            self.grid_ribbon(row);
            return;
        }
        let sprite = ribbon::row(row, Icon::Sprite, "Sprite");
        if sprite.clicked() {
            self.create_sprite(command);
        }
        sprite.on_hover_text(
            "Add a sprite in the middle of the view: one picture, or a shape cut from it, saved as its own sprite file",
        );
        let camera = ribbon::row(row, Icon::Camera, "Camera");
        if camera.clicked() {
            *command = Some(Command::AddCamera);
        }
        camera.on_hover_text(
            "Add a camera in the middle of the view: what the game looks through, once ticked Active",
        );
        let path = ribbon::row(row, Icon::Route, "Path");
        if path.clicked() {
            *command = Some(Command::AddPath);
        }
        path.on_hover_text(
            "Add a path, then click its points in the view: a route for platforms and patrols to follow",
        );
        self.grid_ribbon(row);
    }

    /// Create's buttons in a 3D game, after Entity: a shape, an area, a
    /// character, the sun and a camera.
    fn create3(&mut self, row: &mut egui::Ui, command: &mut Option<Command>) {
        let shape = ribbon::row(row, Icon::Cube, "Shape");
        egui::Popup::menu(&shape).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            for is in game::in3d::Is3::ALL {
                if widgets::menu_row(ui, is.name(), "").clicked() {
                    *command = Some(Command::AddShape(is));
                    ui.close();
                }
            }
            if widgets::menu_row(ui, "Ground", "hills to shape").clicked() {
                *command = Some(Command::AddGround);
                ui.close();
            }
            if widgets::menu_row(ui, "Line", "for a road or a wall").clicked() {
                *command = Some(Command::AddLine);
                ui.close();
            }
        });
        shape.on_hover_text("Add a shape where the view looks: a box, a ball, a ramp…");
        let area = ribbon::row(row, Icon::Zone, "Area");
        egui::Popup::menu(&area).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            for does in super::area_card3d::ALL {
                if widgets::menu_row(ui, does.name(), "").clicked() {
                    *command = Some(Command::AddArea(does));
                    ui.close();
                }
            }
        });
        area.on_hover_text(
            "Add a room that does something to what's in it: water, wind, its own gravity…",
        );
        let hero = ribbon::row(row, Icon::Person, "Character");
        if hero.clicked() {
            *command = Some(Command::AddCharacter);
        }
        hero.on_hover_text(
            "Add someone the player walks, runs, jumps and swims with, and a camera that goes round them",
        );
        let light = ribbon::row(row, Icon::Bulb, "Light");
        egui::Popup::menu(&light).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            let kinds = [
                (
                    "Lamp",
                    "shines all round",
                    Command::AddLight { is_spot: false },
                ),
                (
                    "Spotlight",
                    "a cone of light",
                    Command::AddLight { is_spot: true },
                ),
                ("Sun and sky", "one for the level", Command::AddSun),
            ];
            for (name, quiet, add) in kinds {
                if widgets::menu_row(ui, name, quiet).clicked() {
                    *command = Some(add);
                    ui.close();
                }
            }
        });
        light.on_hover_text("Add a lamp, a spotlight, or the sun and sky");
        let camera = ribbon::row(row, Icon::Camera, "Camera");
        if camera.clicked() {
            *command = Some(Command::AddCamera);
        }
        camera.on_hover_text("Add a camera that sees what the view sees now");
    }

    /// The play strip at the ribbon's right end, over Properties.
    pub(super) fn play_strip(
        &mut self,
        ui: &mut egui::Ui,
        band: Rect,
        over_properties: egui::Rangef,
        command: &mut Option<Command>,
    ) {
        let running = self.running();
        let paused = self.clock.paused;
        let stopped = self.stops.now.is_some();
        // The play strip, over the Properties column: Play (Stop while the
        // game runs), Pause and Step, always in the same places; Pause and
        // Step wait greyed until the game runs.
        // A bar sitting on Properties, its width in three equal cells:
        // Play (Stop while it runs), Pause and Step, greyed until the game
        // runs (Step until it's paused).
        let (icon, word, hint, then) = if running {
            (
                Icon::Stop,
                "Stop",
                "Stop, putting the level back as it was",
                Command::Stop,
            )
        } else {
            (
                Icon::Play,
                "Play",
                "Play the level; Stop puts it back",
                Command::Play,
            )
        };
        let cells = [
            ribbon::Cell {
                icon,
                word: Some(word),
                enabled: true,
                hint,
            },
            ribbon::Cell {
                icon: Icon::Pause,
                word: None,
                enabled: running,
                hint: if running && paused { "Go on" } else { "Pause" },
            },
            ribbon::Cell {
                icon: Icon::Step,
                word: None,
                enabled: running && paused,
                hint: if stopped {
                    "Next line: run this line of code, and stop on the next"
                } else {
                    "Step: run one tick"
                },
            },
        ];
        match ribbon::cell_bar(ui, band, over_properties, &cells) {
            Some(0) => *command = Some(then),
            Some(1) => *command = Some(Command::Pause),
            Some(2) => *command = Some(Command::Step),
            _ => {}
        }
    }
}
