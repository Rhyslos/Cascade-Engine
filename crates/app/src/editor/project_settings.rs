//! File › Project settings: the open project's settings, on a tab of its
//! own beside the levels, tables and screens, kept in its project file.
//! While it's in front the left panel lists its categories and their pages
//! (`settings_list`): Game (Picture, Time), Rendering (Pictures), Moving and
//! colliding (Slopes, Layers), Input (Actions, `input_page.rs`), Tags
//! (`tags.rs`) and Languages. Plain settings are rows, as Solis's settings
//! pages have them: a dot and Reset on one changed from how a new project
//! has it.

use super::Editor;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::frame;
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

/// A page of Project settings, picked in the left panel's list of
/// categories while Project settings is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SettingsPage {
    #[default]
    Picture,
    Time,
    Pictures,
    Slopes,
    Layers,
    Actions,
    Tags,
    Languages,
}

/// The categories down the left panel, each with its pages. A category
/// whose one page has its own name is a page itself, with nothing to
/// fold.
pub(super) const CATEGORIES: [(&str, &[SettingsPage]); 6] = [
    ("Game", &[SettingsPage::Picture, SettingsPage::Time]),
    ("Rendering", &[SettingsPage::Pictures]),
    (
        "Moving and colliding",
        &[SettingsPage::Slopes, SettingsPage::Layers],
    ),
    ("Input", &[SettingsPage::Actions]),
    ("Tags", &[SettingsPage::Tags]),
    ("Languages", &[SettingsPage::Languages]),
];

impl SettingsPage {
    /// Its name, in the list and over the page.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Picture => "Picture",
            Self::Time => "Time",
            Self::Pictures => "Pictures",
            Self::Slopes => "Slopes",
            Self::Layers => "Layers",
            Self::Actions => "Actions",
            Self::Tags => "Tags",
            Self::Languages => "Languages",
        }
    }

    /// The category it's in.
    pub(super) fn category(self) -> &'static str {
        CATEGORIES
            .iter()
            .find(|(_, pages)| pages.contains(&self))
            .map_or("", |(name, _)| name)
    }

    /// The words a search finds it by: its settings' names and what they're
    /// about.
    fn words(self) -> &'static str {
        match self {
            Self::Picture => {
                "resolution width height pixels a unit scaling pixel-perfect window size"
            }
            Self::Time => "ticks a second clock speed random seed same each play",
            Self::Pictures => "pictures sharp pixels smooth blend filter",
            Self::Slopes => "steepest slope walk wall",
            Self::Layers => "collision layers names",
            Self::Actions => "input actions keys gamepad mouse buttons axis",
            Self::Tags => "tags labels",
            Self::Languages => "languages translations",
        }
    }

    /// Whether a search for `typed` finds it.
    pub(super) fn found_by(self, typed: &str) -> bool {
        let typed = typed.trim().to_lowercase();
        typed.is_empty()
            || [self.name(), self.category(), self.words()]
                .iter()
                .any(|words| words.to_lowercase().contains(&typed))
    }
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

    /// The left panel while Project settings is in front: its categories,
    /// each folding its pages away, the page in front lit; a click opens a
    /// page. A search over the page narrows them to the pages it finds.
    pub(super) fn settings_list(&mut self, ui: &mut Ui, area: egui::Rect) {
        let under = frame::column_head(ui, area, "Project settings", "", "");
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(under.shrink2(egui::vec2(0.0, size::GAP)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inside.spacing_mut().item_spacing.y = 0.0;
        let typed = self.settings_search.clone();
        let mut opened = None;
        for (category, pages) in CATEGORIES {
            let found: Vec<SettingsPage> = pages
                .iter()
                .copied()
                .filter(|p| p.found_by(&typed))
                .collect();
            if found.is_empty() {
                continue;
            }
            let alone = pages.len() == 1 && pages[0].name() == category;
            let folded = self.settings_folded.contains(category);
            let answer = frame::tree_row(
                &mut inside,
                &frame::TreeRow {
                    name: category,
                    icon: if alone {
                        Icon::Properties
                    } else {
                        Icon::Library
                    },
                    depth: 0,
                    fold_room: true,
                    folded: (!alone).then_some(folded),
                    fold_id: egui::Id::new(("settings category", category)),
                    picked: alone && self.settings_page == pages[0],
                    quiet: false,
                    band: None,
                    line_above: false,
                    drop_here: false,
                    marks: &[],
                    count: "",
                    draggable: false,
                },
            );
            if alone {
                if answer.response.clicked() {
                    opened = Some(pages[0]);
                }
                continue;
            }
            if answer.fold_clicked || answer.response.clicked() {
                if folded {
                    self.settings_folded.remove(category);
                } else if answer.fold_clicked {
                    self.settings_folded.insert(category);
                } else {
                    opened = found.first().copied();
                }
            }
            if folded {
                continue;
            }
            for page in found {
                let answer = frame::tree_row(
                    &mut inside,
                    &frame::TreeRow {
                        name: page.name(),
                        icon: Icon::Properties,
                        depth: 1,
                        fold_room: true,
                        folded: None,
                        fold_id: egui::Id::new(("settings page", page.name())),
                        picked: self.settings_page == page,
                        quiet: false,
                        band: None,
                        line_above: false,
                        drop_here: false,
                        marks: &[],
                        count: "",
                        draggable: false,
                    },
                );
                if answer.response.clicked() {
                    opened = Some(page);
                }
            }
        }
        if let Some(page) = opened {
            self.settings_page = page;
        }
    }

    /// Draws File › Project settings: the page in front's head, with the
    /// search over every page, and its settings.
    fn project_settings(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            widgets::sentence(
                ui,
                "Project settings belong to a project: open or make one first.",
            );
            return;
        };
        let page = self.settings_page;
        let subtitle = if page.category() == page.name() {
            format!("Kept in the project file, {}.", project.file_name)
        } else {
            format!(
                "{} › {}. Kept in the project file, {}.",
                page.category(),
                page.name(),
                project.file_name
            )
        };
        let mut typed = self.settings_search.clone();
        widgets::page_head(ui, page.name(), &subtitle, |ui| {
            fields::search_box(
                ui,
                "Search settings",
                &mut typed,
                "Search settings",
                size::SEARCH_SETTINGS_W,
            );
        });
        if typed != self.settings_search {
            self.settings_search = typed;
            // A search that no longer finds the page in front opens the
            // first page it finds.
            if !self.settings_page.found_by(&self.settings_search)
                && let Some(first) = CATEGORIES
                    .iter()
                    .flat_map(|(_, pages)| pages.iter())
                    .find(|p| p.found_by(&self.settings_search))
            {
                self.settings_page = *first;
            }
        }
        ui.add_space(size::GAP);
        match page {
            SettingsPage::Picture
            | SettingsPage::Time
            | SettingsPage::Pictures
            | SettingsPage::Slopes => {
                let room = egui::vec2(
                    size::SETTINGS_PAGE_W.min(ui.available_width()),
                    ui.available_height(),
                );
                ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .show(ui, |ui| self.settings_rows(ui, page));
                });
                self.keep_project_settings();
            }
            SettingsPage::Layers => self.layers_tab(ui),
            SettingsPage::Actions => self.input_tab(ui),
            SettingsPage::Tags => self.tags_tab(ui),
            SettingsPage::Languages => self.languages_tab(ui),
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

    /// The rows of one of the pages of plain settings, each kept in the
    /// project file as it changes.
    fn settings_rows(&mut self, ui: &mut Ui, page: SettingsPage) {
        let new = PixelSettings::default();
        let new_rules = crate::project::PlayRules::default();
        let pixels = &mut self.pixels;
        let rules = &mut self.rules;
        match page {
            SettingsPage::Picture => {
                fields::section_caps(ui, "Picture");
                let changed = pixels.resolution != new.resolution;
                if fields::setting_row(
                    ui,
                    "Resolution",
                    "How many pixels the game's picture is across and up.",
                    changed,
                    |ui| {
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
                    },
                ) {
                    pixels.resolution = new.resolution;
                }
                let changed = pixels.per_unit != new.per_unit;
                if fields::setting_row(
                    ui,
                    "Pixels a unit",
                    "How many of the picture's pixels one unit of the world is.",
                    changed,
                    |ui| {
                        let number = Number::whole(PER_UNIT.0, PER_UNIT.1).unit(" px");
                        fields::number_box(
                            ui,
                            "Pixels a unit",
                            &mut pixels.per_unit,
                            &number,
                            f32::INFINITY,
                        );
                    },
                ) {
                    pixels.per_unit = new.per_unit;
                }
                let changed = pixels.scaling != new.scaling;
                if fields::setting_row(
                    ui,
                    "Scaling",
                    "How the picture fills a bigger window: whole steps keep pixels square.",
                    changed,
                    |ui| {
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
                    },
                ) {
                    pixels.scaling = new.scaling;
                }
            }
            SettingsPage::Time => {
                fields::section_caps(ui, "Clock");
                let ticks = &mut self.ticks_per_second;
                if fields::setting_row(
                    ui,
                    "Ticks a second",
                    "How often the game moves: update, timers and waiting code run once a tick. It counts from the next Play.",
                    *ticks != game::TICKS_PER_SECOND,
                    |ui| {
                        let (least, most) = game::TICKS_A_SECOND_RANGE;
                        let number = Number::whole(f64::from(least), f64::from(most));
                        fields::number_box(ui, "Ticks a second", ticks, &number, f32::INFINITY);
                    },
                ) {
                    *ticks = game::TICKS_PER_SECOND;
                }
                fields::section_caps(ui, "Random numbers");
                let changed = rules.seed != new_rules.seed
                    || rules.new_seed_each_play != new_rules.new_seed_each_play;
                if fields::setting_row(
                    ui,
                    "Random seed",
                    "Where game code's random numbers start: the same each Play, so a game plays the same way twice, unless it wants a new one.",
                    changed,
                    |ui| {
                        let number = Number::whole(1.0, 999_999_999.0);
                        ui.add_enabled_ui(!rules.new_seed_each_play, |ui| {
                            fields::number_box(ui, "Random seed", &mut rules.seed, &number, SEED_W);
                        });
                        let mut same = !rules.new_seed_each_play;
                        if fields::checkbox(ui, "The same each Play", &mut same).changed() {
                            rules.new_seed_each_play = !same;
                        }
                        widgets::label(ui, "The same each Play", text::row(), colour::TEXT_META);
                    },
                ) {
                    rules.seed = new_rules.seed;
                    rules.new_seed_each_play = new_rules.new_seed_each_play;
                }
            }
            SettingsPage::Pictures => {
                fields::section_caps(ui, "Pictures");
                if fields::setting_row(
                    ui,
                    "Pictures",
                    "Sharp pixels keep pixel art crisp; Smooth blends between a picture's pixels, for high-resolution art drawn bigger or turned.",
                    pixels.smooth_pictures != new.smooth_pictures,
                    |ui| {
                        let choices = [(false, "Sharp pixels"), (true, "Smooth")];
                        widgets::segmented(ui, "Pictures", &mut pixels.smooth_pictures, &choices);
                    },
                ) {
                    pixels.smooth_pictures = new.smooth_pictures;
                }
            }
            SettingsPage::Slopes => {
                fields::section_caps(ui, "Slopes");
                if fields::setting_row(
                    ui,
                    "Steepest slope",
                    "The steepest ground a walker walks up and down; steeper is a wall.",
                    rules.steepest_slope != new_rules.steepest_slope,
                    |ui| {
                        let (least, most) = game::moving::STEEPEST_RANGE;
                        let number = Number::whole(f64::from(least), f64::from(most)).unit("°");
                        fields::number_box(
                            ui,
                            "Steepest slope",
                            &mut rules.steepest_slope,
                            &number,
                            SEED_W,
                        );
                    },
                ) {
                    rules.steepest_slope = new_rules.steepest_slope;
                }
            }
            SettingsPage::Layers
            | SettingsPage::Actions
            | SettingsPage::Tags
            | SettingsPage::Languages => {}
        }
        fields::tip_line_in(
            ui,
            "A dot before a setting marks one changed from how a new project has it.",
            colour::TEXT_META,
        );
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
             and not one of Cas's own words."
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
