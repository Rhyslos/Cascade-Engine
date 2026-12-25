//! What came of an export, on the Export page: what it did, whether it draws,
//! what's in its folder and what's still to think of.

use super::Editor;
use super::export_beside::{line_with_size, mark, marked_line, room_card};
use crate::export::{Done, Good, Line, Settings};
use crate::ui::fields;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Ui};

/// One thing done: its mark, what, and in what way.
fn done_row(ui: &mut Ui, (good, what, words): &Line) {
    ui.add_space(size::SETTING_PAD);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        ui.add_space(size::SETTING_INDENT);
        mark(ui, *good);
        let wide = size::SETTING_CONTROL_W;
        ui.allocate_ui(egui::vec2(wide, size::ICON_SMALL), |ui| {
            ui.set_width(wide);
            widgets::label(ui, what, text::setting_name(), colour::TEXT_PRIMARY);
        });
        ui.vertical(|ui| fields::tip_line_in(ui, words, colour::TEXT_BODY));
    });
    ui.add_space(size::SETTING_PAD);
    let line = egui::vec2(ui.available_width(), size::LINE);
    let (line, _) = ui.allocate_exact_size(line, egui::Sense::hover());
    let line = line.with_min_x(line.left() + size::SETTING_INDENT);
    ui.painter().rect_filled(line, 0.0, colour::LINE);
}

/// What the page's buttons ask.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    Play,
    Folder,
    Again,
    Settings,
}

impl Editor {
    /// The page while what came of making `shown` is in front.
    pub(super) fn export_made(&mut self, ui: &mut Ui, shown: &Settings) {
        let Some(made) = self.export_page.made.get(&shown.name) else {
            return;
        };
        let took = made.took.as_secs_f64();
        let subtitle = match &made.result {
            Ok(_) => format!("Exported to {} in {took:.1} s", shown.place()),
            Err(_) => {
                "It couldn't be exported. The last one, if there was one, is as it was.".into()
            }
        };
        let is_going = self.export_page.going.is_some();
        let mut asked = None;
        widgets::page_head(ui, &shown.name, &subtitle, |ui| {
            // From the right.
            ui.add_enabled_ui(!is_going, |ui| {
                if widgets::plain(ui, "Export again").clicked() {
                    asked = Some(Asked::Again);
                }
            });
            if widgets::plain(ui, "Its settings").clicked() {
                asked = Some(Asked::Settings);
            }
            if let Ok(done) = &made.result {
                if widgets::plain(ui, "Open its folder").clicked() {
                    asked = Some(Asked::Folder);
                }
                if done.program.is_some() && widgets::primary(ui, "Play it").clicked() {
                    asked = Some(Asked::Play);
                }
            }
        });
        ui.add_space(size::GAP);
        let room = egui::vec2(
            size::SETTINGS_PAGE_W.min(ui.available_width()),
            ui.available_height(),
        );
        let result = &made.result;
        ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("what came of it")
                .auto_shrink([false, true])
                .show(ui, |ui| match result {
                    Ok(done) => {
                        fields::section_caps(ui, "What it did");
                        done.did().iter().for_each(|line| done_row(ui, line));
                        let tried = done.tried_lines();
                        if !tried.is_empty() {
                            fields::section_caps(ui, "Tried in every graphics mode");
                            tried.iter().for_each(|line| done_row(ui, line));
                        }
                    }
                    Err(why) => {
                        fields::section_caps(ui, "What went wrong");
                        let why = why.trim_end_matches('.').to_string();
                        done_row(ui, &(Good::No, "It stopped".to_string(), why));
                    }
                });
        });
        let done = made.result.as_ref().ok().cloned();
        match (asked, done) {
            (Some(Asked::Again), _) => self.make_exports(vec![shown.clone()]),
            (Some(Asked::Settings), _) => self.export_page.shows_made = false,
            (Some(Asked::Play), Some(done)) => self.play_export(&done),
            (Some(Asked::Folder), Some(done)) => self.open_export_folder(&done.folder),
            _ => {}
        }
    }

    /// The right side meanwhile.
    pub(super) fn beside_made(&mut self, ui: &mut Ui, shown: &Settings) {
        let missing = self.missing_from(shown);
        let made = self.export_page.made.get(&shown.name);
        let Some(Ok(done)) = made.map(|made| &made.result) else {
            return;
        };
        fields::card(ui, "What's in the folder", |ui| {
            for name in &done.files {
                let long = std::fs::metadata(done.folder.join(name)).map_or(0, |a| a.len());
                line_with_size(ui, name, long);
            }
            fields::tip_line_in(
                ui,
                "Nothing to install. Saves go in the player's own folder, never here.",
                colour::TEXT_META,
            );
        });
        room_card(ui, "What takes room", &done.room, "");
        if !done.biggest.is_empty() {
            fields::card(ui, "The biggest files", |ui| {
                for (name, bytes) in &done.biggest {
                    line_with_size(ui, name, *bytes);
                }
            });
        }
        let think = still_to_think_of(done, &missing);
        if !think.is_empty() {
            fields::card(ui, "Still to think of", |ui| {
                for words in think {
                    marked_line(ui, Good::Hint, &words, "");
                }
            });
        }
    }
}

/// What could be better about the game made.
fn still_to_think_of(done: &Done, missing: &[&str]) -> Vec<String> {
    let mut think: Vec<String> = missing
        .iter()
        .map(|what| format!("It has no {what}"))
        .collect();
    if !done.is_signed {
        think.push("Not signed: Windows may warn players the first time".to_string());
    }
    if !done.is_dressed {
        think.push(
            "Its program has no icon or name of its own, as it isn't one for Windows".to_string(),
        );
    }
    think
}
