//! The launcher's Samples page: the games that come with Cascade, as cards. A
//! click opens your copy of one, made the first time.

use super::projects::card;
use super::{Launcher, Opening};
use crate::samples::{SAMPLES, Sample};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Ui, vec2};

impl Launcher {
    /// Draws the Samples page; what it asked to open.
    pub(super) fn samples_page(&mut self, ui: &mut Ui) -> Option<Opening> {
        let folder = self.projects.folder.clone();
        let sentence = format!(
            "Small games to play and take apart. A click makes a copy that's yours, in {}.",
            folder.display()
        );
        widgets::page_head(ui, "Samples", &sentence, |_| {});
        if let Some(problem) = &self.problem {
            ui.add_space(size::PAGE_BLOCK_GAP);
            widgets::label(ui, problem, text::setting_hint(), colour::ERROR_TEXT);
        }
        ui.add_space(size::PAGE_BLOCK_GAP);
        // What was clicked, and whether it's to be a new copy.
        let mut asked: Option<(Sample, bool)> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (title, in_3d) in [("In 3D", true), ("In 2D", false)] {
                    widgets::label(ui, title, text::card_name(), colour::TEXT_LABEL);
                    ui.add_space(size::GAP);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing =
                            vec2(size::launcher::CARD_GAP, size::launcher::CARD_GAP);
                        for sample in SAMPLES.iter().filter(|s| s.in_3d == in_3d) {
                            let has_copy = sample.copy_in(&folder).is_some();
                            let mark = if has_copy { "You have a copy" } else { "" };
                            let card = card(ui, sample.name, mark, sample.about, colour::TEXT_META);
                            let card = card.on_hover_text(if has_copy {
                                "Open your copy; a right-click makes a new one"
                            } else {
                                "Make a copy of it and open that"
                            });
                            if card.clicked() {
                                asked = Some((*sample, false));
                            }
                            card.context_menu(|ui| {
                                ui.set_width(size::FILE_MENU_W);
                                if widgets::menu_row(ui, "Open a new copy", "").clicked() {
                                    asked = Some((*sample, true));
                                    ui.close();
                                }
                            });
                        }
                    });
                    ui.add_space(size::PAGE_BLOCK_GAP);
                }
            });
        let (sample, is_new) = asked?;
        let mine = sample.copy_in(&folder).filter(|_| !is_new);
        match mine.map_or_else(|| sample.copy_to(&folder), Ok) {
            Ok(root) => Some(Opening::Project(root)),
            Err(why) => {
                self.problem = Some(format!("{} couldn't be copied: {why}.", sample.name));
                None
            }
        }
    }
}
