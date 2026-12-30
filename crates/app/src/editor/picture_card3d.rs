//! How a 3D level's picture is finished: the project's look files, *The picture*
//! card that gives a level one and changes it, and the line in the view that
//! compares it with none.

use super::Editor;
use super::material_page::{coloured, slid, slid_between};
use super::new_files::NewFile;
use crate::library::{AssetId, Kind, Library};
use crate::ui::fields;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Stroke, pos2, vec2};
use game::look_files::{self, COLOURS, LevelLook, LookFile, Looks, MOST_GLOW, Named};
use render::finish::{Finish, Finishing};

/// Where a new look goes when the project has no place for them.
const FOLDER: &str = "looks";
/// How near the line's middle the mouse takes hold of it, in points.
const HOLDS: f32 = 8.0;

/// The project's looks as they were last read.
#[derive(Debug, Default)]
pub(super) struct KeptLooks {
    revision: Option<u64>,
    looks: Looks,
}

/// The looks `library` has, by the names code calls them.
fn read_all(library: &Library) -> Looks {
    let files = super::code_cards::look_files(library).into_iter();
    let read = |(name, key): (String, String)| {
        let entry = library.get(&AssetId::parse(&key)?)?;
        let text = crate::files::read_text(&library.full_path(entry), look_files::MAX_BYTES);
        let look = look_files::read(&text.ok()?).ok()?;
        Some(Named { name, key, look })
    };
    Looks::new(files.filter_map(read).collect())
}

/// `look` as what draws the picture has it.
pub(super) fn finish_of(look: &LookFile) -> Finish {
    Finish {
        settles: look.settles,
        glow: look.glow,
        warmth: look.warmth,
        colourful: look.colourful,
        contrast: look.contrast,
        dark: look.dark,
        bright: look.bright,
        edges: look.edges,
    }
}

/// What was chosen from the card's list of looks.
enum Chosen {
    None,
    Kept(String),
    Ready(&'static str, LookFile),
    New,
}

impl Editor {
    /// Reads the project's looks again if any changed since, and has every level
    /// open know them.
    pub(super) fn keep_looks(&mut self) {
        let Some(library) = self.library.as_ref().filter(|_| self.in_3d()) else {
            return;
        };
        if self.kept_looks.revision != Some(library.revision()) {
            self.kept_looks.revision = Some(library.revision());
            let now = read_all(library);
            let was = std::mem::replace(&mut self.kept_looks.looks, now);
            let now = &self.kept_looks.looks;
            // A file that changed is how its look is, whatever a level had of it.
            let changed: Vec<&Named> = now
                .iter()
                .filter(|one| was.keyed(&one.key).is_some_and(|had| had.look != one.look))
                .collect();
            let worlds = self.tabs.waiting_mut().map(|(world, ..)| world);
            for world in worlds.chain([&mut self.world]) {
                if let Some(own) = &mut world.look
                    && let Some(one) = changed.iter().find(|one| one.key == own.key)
                    && own.changed != Some(one.look)
                {
                    own.changed = None;
                }
            }
        }
        self.world.set_looks(&self.kept_looks.looks);
    }

    /// The project's looks, as they're read now.
    pub(super) fn looks_now(&self) -> Looks {
        let library = self.library.as_ref().filter(|_| self.in_3d());
        library.map(read_all).unwrap_or_default()
    }

    /// How the picture's finished now: none for as it's drawn. `edit` for the level
    /// as it's worked on, where it settles at once.
    pub(super) fn finishing3(&self, edit: bool, passed: f32) -> Option<Finishing> {
        let look = self.world.look_now()?;
        let compared = self.look3.compares.filter(|_| edit);
        Some(Finishing {
            how: finish_of(&look),
            passed: (!edit).then_some(passed),
            plain_to: compared.unwrap_or(0.0),
        })
    }

    /// Writes what was changed of the level's look into its file; why not, if it
    /// can't be.
    pub(super) fn save_look(&mut self) -> Result<(), String> {
        let Some(LevelLook {
            key,
            changed: Some(look),
        }) = &self.world.look
        else {
            return Ok(());
        };
        let Some(library) = &mut self.library else {
            return Ok(());
        };
        let Some(entry) = AssetId::parse(key).and_then(|id| library.get(&id)) else {
            return Ok(());
        };
        if self.kept_looks.looks.keyed(key).map(|one| one.look) == Some(*look) {
            return Ok(());
        }
        let full = library.full_path(entry);
        crate::files::write_whole(&full, look_files::write(look))
            .map_err(|why| format!("{}: {why}", entry.name()))?;
        library.rescan();
        self.keep_looks();
        Ok(())
    }

    /// Makes a look file called `stem` in the folder asked for: like the
    /// ready-made one its name says, if there's one.
    pub(super) fn new_look_file(&mut self, stem: &str) {
        let ready = look_files::ready_made();
        let plain = stem.to_lowercase();
        let like = ready
            .iter()
            .find(|(name, _)| plain.contains(&name.to_lowercase()));
        let look = like.map_or(ready[0].1, |(_, look)| *look);
        let folder = self.new_file_folder();
        if let Some(key) = self.make_look(&folder, stem, &look) {
            self.give_look(Some(key));
        }
    }

    /// Where the card makes new looks.
    fn look_folder(&self) -> String {
        let there = Some(self.home_folder(Kind::Look)).filter(|at| !at.is_empty());
        there.unwrap_or_else(|| FOLDER.to_string())
    }

    /// Makes the file; its key.
    fn make_look(&mut self, folder: &str, stem: &str, look: &LookFile) -> Option<String> {
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: looks are kept in it".to_string());
            return None;
        };
        let name = format!("{stem}.{}", look_files::EXTENSION);
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let full = library.root().join(&path);
        let made = full
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .map_err(|why| why.to_string())
            .and_then(|()| {
                crate::files::write_whole(&full, look_files::write(look))
                    .map_err(|why| why.to_string())
            });
        if let Err(why) = made {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return None;
        }
        library.rescan();
        let key = library.at(&path)?.id?.as_str().to_string();
        self.keep_looks();
        self.message = Some(format!("Made {name}"));
        Some(key)
    }

    /// Gives the level the look whose file's key is `key`, or none: one undo step.
    fn give_look(&mut self, key: Option<String>) {
        if self.running() || self.entity_file {
            return;
        }
        let name = key
            .as_ref()
            .and_then(|key| self.kept_looks.looks.keyed(key));
        let step = name.map_or("Take the level's look off".to_string(), |one| {
            format!("Give the level the look {}", one.name)
        });
        self.world.look = key.map(|key| LevelLook { key, changed: None });
        self.commit(&step);
        self.message = Some(step);
    }

    /// The look file at `path` in the project, opened: the level in front gets it.
    pub(super) fn wear_look_file(&mut self, path: &str) {
        let key = self
            .library
            .as_ref()
            .and_then(|library| Some(library.at(path)?.id?.as_str().to_string()));
        if key.is_some() {
            self.keep_looks();
            self.selection.clear();
            self.give_look(key);
        }
    }

    /// The level's look, while nothing's picked.
    pub(super) fn picture_card3(&mut self, ui: &mut egui::Ui) {
        self.keep_looks();
        let looks = self.kept_looks.looks.clone();
        let own = self.world.look.as_ref();
        let named = own.map(|own| looks.keyed(&own.key));
        let shown = match named {
            None => "None",
            Some(Some(one)) => &one.name,
            Some(None) => "One that's gone",
        };
        let before = self.world.level_look();
        let mut after = before;
        let mut chosen = None;
        let pending = &mut self.pending;
        let mut holding = false;
        fields::card(ui, "The picture", |ui| {
            fields::row(ui, "Look", |ui| {
                chosen = looks_list(ui, shown, &looks, own.map(|own| own.key.as_str()));
            });
            let Some(look) = &mut after else {
                fields::tip_line(
                    ui,
                    "How the picture's finished: what glows, and its colours.",
                );
                return;
            };
            fields::row(ui, "Brightness", |ui| {
                let both = [(true, "Settles"), (false, "Stays")];
                widgets::segmented(ui, "Brightness", &mut look.settles, &both);
            });
            let mut note = |r: egui::Response| holding |= pending.note(&r, changed);
            note(slid(ui, "Glow", &mut look.glow, f64::from(MOST_GLOW)));
            note(slid_between(ui, "Warmth", &mut look.warmth, [-1.0, 1.0]));
            let colours = COLOURS.map(f64::from);
            note(slid_between(ui, "Colourful", &mut look.colourful, colours));
            note(slid_between(ui, "Contrast", &mut look.contrast, colours));
            let was = *look;
            coloured(ui, "Dark parts", &mut look.dark);
            coloured(ui, "Bright parts", &mut look.bright);
            if *look != was {
                pending.step = Some(changed());
            }
            let r = slid(ui, "Edges darker", &mut look.edges, 1.0);
            holding |= pending.note(&r, changed);
            fields::tip_line(
                ui,
                "Settles: walking from a cave into the sun, it takes a moment to see, as eyes do. Dark and bright parts lean to a colour; grey leans to none. Every level with this look changes with it.",
            );
            fields::tip_line(ui, &format!("In code: World.setLook(Look.{shown});"));
        });
        match chosen {
            Some(Chosen::None) => self.give_look(None),
            Some(Chosen::Kept(key)) => self.give_look(Some(key)),
            Some(Chosen::Ready(name, look)) => {
                let folder = self.look_folder();
                if let Some(key) = self.make_look(&folder, name, &look) {
                    self.give_look(Some(key));
                }
            }
            Some(Chosen::New) => {
                self.ask_name_in(NewFile::Look, self.look_folder(), "Look");
            }
            None => {}
        }
        if let (Some(before), Some(after)) = (before, after)
            && before != after
        {
            if before.settles != after.settles {
                self.pending.step = Some(changed());
            }
            self.change_look(before, after);
        }
        if !holding && let Some(step) = self.pending.take() {
            self.commit(&step);
            self.message = Some(step);
        }
    }

    /// Has the level's look, that was as `before`, be as `after`.
    fn change_look(&mut self, before: LookFile, after: LookFile) {
        if let Some(own) = &mut self.world.look {
            if own.changed.is_none() {
                // Undone, it's as its file was, whatever the file is by then.
                own.changed = Some(before);
                self.history.follow_look(&self.world);
            }
            if let Some(own) = &mut self.world.look {
                own.changed = Some(after);
            }
        }
    }

    /// The line that has the level's look on its right and none on its left,
    /// dragged across the view.
    pub(super) fn compare_line3(&mut self, ui: &egui::Ui, area: Rect) {
        let Some(share) = &mut self.look3.compares else {
            return;
        };
        let x = area.left() + area.width() * *share;
        let line = Rect::from_x_y_ranges(x - HOLDS..=x + HOLDS, area.y_range());
        let held = ui.interact(line, ui.id().with("compare"), egui::Sense::drag());
        if let Some(at) = held.interact_pointer_pos().filter(|_| held.dragged()) {
            *share = ((at.x - area.left()) / area.width().max(1.0)).clamp(0.02, 0.98);
        }
        if held.hovered() || held.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let x = area.left() + area.width() * *share;
        let ink = colour::TEXT_PRIMARY;
        let painter = ui.painter();
        painter.vline(x, area.y_range(), Stroke::new(1.0, ink));
        let middle = pos2(x, area.center().y);
        painter.circle_filled(middle, HOLDS, ink);
        for side in [-1.0, 1.0] {
            let tip = middle + vec2(side * 5.0, 0.0);
            let back = [-2.5, 2.5].map(|y| tip + vec2(-side * 2.5, y));
            let stroke = Stroke::new(1.2, colour::PANEL);
            painter.line_segment([tip, back[0]], stroke);
            painter.line_segment([tip, back[1]], stroke);
        }
        for (words, side) in [("Without", -1.0), ("With", 1.0)] {
            let wide = widgets::pill_width(ui, words, false);
            let at = middle + vec2(side * (wide / 2.0 + size::CARD_GAP), 2.5 * size::PILL_H);
            let spot = Rect::from_center_size(at, vec2(wide, size::PILL_H));
            painter.rect_filled(spot, size::radius::CONTROL, colour::PILL);
            let (font, ink) = (text::row(), colour::TEXT_BODY);
            widgets::words(ui, spot, Align2::CENTER_CENTER, words, font, ink);
        }
    }
}

/// What a change on the card's called.
fn changed() -> String {
    "Change the level's look".to_string()
}

/// The list of looks: none, the project's, the ready-made it hasn't, and a new one.
fn looks_list(ui: &mut egui::Ui, shown: &str, looks: &Looks, own: Option<&str>) -> Option<Chosen> {
    let width = ui.available_width();
    let response = fields::dropdown_box(ui, "Look", shown, width);
    let mut chosen = None;
    egui::Popup::menu(&response)
        .id(response.id.with("list"))
        .width(width)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_width(width - 2.0 * size::MENU_PAD);
            let mark = |on: bool| if on { "✓" } else { "" };
            let mut row = |ui: &mut egui::Ui, name: &str, after: &str, what: Chosen| {
                if widgets::menu_row(ui, name, after).clicked() {
                    chosen = Some(what);
                    ui.close();
                }
            };
            widgets::popup_list(size::MENU_ROW_H * 12.0).show(ui, |ui| {
                row(ui, "None", mark(own.is_none()), Chosen::None);
                for one in looks.iter() {
                    let after = mark(own == Some(&one.key));
                    row(ui, &one.name, after, Chosen::Kept(one.key.clone()));
                }
                let ready = look_files::ready_made().into_iter();
                let has = |name: &str| looks.iter().any(|one| one.name == name);
                let ready: Vec<_> = ready.filter(|(name, _)| !has(name)).collect();
                if !ready.is_empty() {
                    widgets::menu_line(ui);
                    widgets::menu_heading(ui, "Ready-made");
                    for (name, look) in ready {
                        row(ui, name, "", Chosen::Ready(name, look));
                    }
                }
                widgets::menu_line(ui);
                row(ui, "New look…", "", Chosen::New);
            });
        });
    chosen
}

#[cfg(test)]
#[path = "picture_card3d_tests.rs"]
mod tests;
