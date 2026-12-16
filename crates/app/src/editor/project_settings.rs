//! File › Project settings: the open project's settings, on a tab of its
//! own beside the levels, tables and screens, kept in its project file. General holds the game's picture (its resolution, pixels
//! a unit, how it's scaled to the window and whether pictures stay sharp
//! or are drawn smooth) and its ticks a second; Input, its actions
//! (`input_page.rs`); Tags, its tags (`tags.rs`).

use super::Editor;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use render::{PixelSettings, Scaling};

/// The game's least and most resolution, each way, and pixels a unit.
const RESOLUTION: (f64, f64) = (16.0, 3840.0);
const PER_UNIT: (f64, f64) = (1.0, 1024.0);

/// The scaling's choices, in the dropdown's order.
const SCALINGS: [(Scaling, &str); 2] = [
    (Scaling::PixelPerfect, "Pixel-perfect"),
    (Scaling::Smooth, "Smooth"),
];

/// Project settings' tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SettingsTab {
    #[default]
    General,
    Input,
    Tags,
    Layers,
    Languages,
}

impl Editor {
    /// Opens Project settings on its tab and brings it in front.
    pub(super) fn show_project_settings(&mut self) {
        self.settings_open = true;
        self.front_settings = true;
        self.front_clips = false;
        self.front_game = false;
        self.front_skeleton = false;
        self.front_screen = false;
        self.front_table = None;
        self.front_code = false;
    }

    /// Draws the Project settings tab over `area`, padded like a page.
    pub(super) fn settings_page(&mut self, ui: &mut Ui, area: egui::Rect) {
        ui.painter().rect_filled(area, 0.0, colour::APP);
        let [pad_y, pad_x] = size::PAGE_PAD;
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area.shrink2(egui::vec2(pad_x, pad_y)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        self.project_settings(&mut page);
    }

    /// Draws File › Project settings: its head, its tabs and the tab in
    /// front.
    fn project_settings(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            widgets::sentence(
                ui,
                "Project settings belong to a project: open or make one first.",
            );
            return;
        };
        let subtitle = format!("Kept in the project file, {}.", project.file_name);
        widgets::page_head(ui, "Project settings", &subtitle, |_| {});
        ui.add_space(size::PAGE_BLOCK_GAP);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (tab, name) in [
                (SettingsTab::General, "General"),
                (SettingsTab::Input, "Input"),
                (SettingsTab::Tags, "Tags"),
                (SettingsTab::Layers, "Layers"),
                (SettingsTab::Languages, "Languages"),
            ] {
                if widgets::tab(ui, name, self.settings_tab == tab).clicked() {
                    self.settings_tab = tab;
                }
            }
        });
        ui.add_space(size::PAGE_BLOCK_GAP);
        match self.settings_tab {
            SettingsTab::General => self.general_tab(ui),
            SettingsTab::Input => self.input_tab(ui),
            SettingsTab::Tags => self.tags_tab(ui),
            SettingsTab::Layers => self.layers_tab(ui),
            SettingsTab::Languages => self.languages_tab(ui),
        }
    }

    /// The collision layers' names, layer 1 first; an empty one has none.
    pub(super) fn layer_names(&self) -> Vec<String> {
        self.project
            .as_ref()
            .map(|p| p.file.layers.clone())
            .unwrap_or_default()
    }

    /// Project settings › Layers: a name for each of the sixteen collision
    /// layers, shown when the layer squares on a card are pointed at. Kept
    /// in the project file once a name is typed and let go.
    fn layers_tab(&mut self, ui: &mut Ui) {
        let room = egui::vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        let mut names = self.layer_names();
        names.resize(game::colliders::LAYERS as usize, String::new());
        let mut done = false;
        ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
            widgets::sentence(
                ui,
                "Names for the collision layers, such as Ground, Player or Enemies, shown on the \
                 cards' layer squares. Game code can use a layer's name or its number alike: \
                 Layer.Enemies is 3 when layer 3 is called Enemies.",
            );
            ui.add_space(size::CARD_GAP);
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    fields::card(ui, "Layers", |ui| {
                        for n in 0..names.len() {
                            let label = (n + 1).to_string();
                            fields::row(ui, &label, |ui| {
                                let hint = format!("Layer {}", n + 1);
                                let r = fields::text_box(
                                    ui,
                                    &hint,
                                    &mut names[n],
                                    &hint,
                                    f32::INFINITY,
                                );
                                done |= r.lost_focus() || (r.changed() && !r.has_focus());
                            });
                            if let Some(trouble) = layer_name_trouble(&names, n) {
                                fields::tip_line_in(ui, &trouble, colour::WARNING);
                            }
                        }
                    });
                });
        });
        let Some(project) = &mut self.project else {
            return;
        };
        project.file.layers = names;
        if done && let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the layers' names: {why}"));
        }
    }

    /// Project settings › General: the game's picture and clock, with a
    /// button that puts them back. Changes are kept in the project file
    /// at once.
    fn general_tab(&mut self, ui: &mut Ui) {
        let room = egui::vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
            self.general_settings(ui);
        });
        self.keep_project_settings();
    }

    /// General's words, its card and its tip.
    fn general_settings(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::sentence(
                ui,
                "How big the game's picture is, how it fills the window, how often the game moves, where its random numbers start, and how steep a slope can be walked.",
            );
            if fields::icon_button(ui, Icon::Reset, "Put the game's settings back").clicked() {
                self.pixels = PixelSettings::default();
                self.ticks_per_second = game::TICKS_PER_SECOND;
                self.rules = crate::project::PlayRules::default();
            }
        });
        ui.add_space(size::CARD_GAP);
        self.game_card(ui);
        fields::tip_line(
            ui,
            "Sharp pixels keep pixel art crisp; Smooth blends between a picture's pixels, for \
             high-resolution art drawn bigger or turned.",
        );
    }

    /// The game's picture and clock, as a card.
    fn game_card(&mut self, ui: &mut Ui) {
        let pixels = &mut self.pixels;
        let ticks = &mut self.ticks_per_second;
        let rules = &mut self.rules;
        fields::card(ui, "The game", |ui| {
            fields::row(ui, "Resolution", |ui| {
                let width = fields::share_of(ui, 2);
                let whole = Number::whole(RESOLUTION.0, RESOLUTION.1).unit(" px");
                fields::number_box(
                    ui,
                    "Width",
                    &mut pixels.resolution[0],
                    &whole.clone().on(Axis::W),
                    width,
                );
                fields::number_box(
                    ui,
                    "Height",
                    &mut pixels.resolution[1],
                    &whole.on(Axis::H),
                    width,
                );
            });
            fields::row(ui, "Pixels a unit", |ui| {
                let number = Number::whole(PER_UNIT.0, PER_UNIT.1).unit(" px");
                fields::number_box(
                    ui,
                    "Pixels a unit",
                    &mut pixels.per_unit,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::row(ui, "Scaling", |ui| {
                let mut chosen = SCALINGS
                    .iter()
                    .position(|(s, _)| *s == pixels.scaling)
                    .unwrap_or(0);
                let names = SCALINGS.map(|(_, name)| name);
                if fields::dropdown(ui, "Scaling", &mut chosen, &names, f32::INFINITY)
                    && let Some((scaling, _)) = SCALINGS.get(chosen)
                {
                    pixels.scaling = *scaling;
                }
            });
            fields::row(ui, "Pictures", |ui| {
                let choices = [(false, "Sharp pixels"), (true, "Smooth")];
                widgets::segmented(ui, "Pictures", &mut pixels.smooth_pictures, &choices);
            });
            // How often the game moves: `update`, timers and waiting code run once a
            // tick. 60 unless the game wants another feel; it counts from the next Play.
            fields::row(ui, "Ticks a second", |ui| {
                let (least, most) = game::TICKS_A_SECOND_RANGE;
                let number = Number::whole(f64::from(least), f64::from(most));
                fields::number_box(ui, "Ticks a second", ticks, &number, f32::INFINITY);
            });
            // Where game code's random numbers start: the same each Play,
            // so a game plays the same way twice, unless it wants a new one.
            fields::row(ui, "Random seed", |ui| {
                let number = Number::whole(1.0, 999_999_999.0);
                ui.add_enabled_ui(!rules.new_seed_each_play, |ui| {
                    fields::number_box(ui, "Random seed", &mut rules.seed, &number, SEED_W);
                });
                let mut same = !rules.new_seed_each_play;
                if fields::checkbox(ui, "The same each Play", &mut same).changed() {
                    rules.new_seed_each_play = !same;
                }
                widgets::label(ui, "The same each Play", text::row(), colour::TEXT_META);
            });
            fields::row(ui, "Steepest slope", |ui| {
                let (least, most) = game::moving::STEEPEST_RANGE;
                let number = Number::whole(f64::from(least), f64::from(most)).unit("°");
                fields::number_box(
                    ui,
                    "Steepest slope",
                    &mut rules.steepest_slope,
                    &number,
                    SEED_W,
                );
                widgets::label(ui, "Steeper is a wall", text::row(), colour::TEXT_META);
            });
        });
    }
}

/// How wide the Random seed and Steepest slope boxes are, leaving room for
/// their words.
const SEED_W: f32 = 64.0;

/// Why game code can't reach layer `n` by its name, if it can't; nothing
/// for a layer with no name.
pub(super) fn layer_name_trouble(names: &[String], n: usize) -> Option<String> {
    let name = names.get(n)?.trim();
    if name.is_empty() {
        None
    } else if !game::bridge::usable_action(name) {
        Some(
            "Game code can't use this name: use letters, digits and _, starting with a letter, \
             and not one of Veer's own words."
                .to_string(),
        )
    } else {
        let first = names[..n].iter().position(|other| other.trim() == name)?;
        Some(format!(
            "Layer {} is called {name} already, so Layer.{name} is that one.",
            first + 1
        ))
    }
}

#[cfg(test)]
#[path = "project_settings_tests.rs"]
mod tests;
