//! File › Project settings: the open project's settings, on a tab of its
//! own beside the levels, tables and screens, kept in its project file.
//! While it's in front the left panel lists its categories and their pages
//! (`settings_list`): Game (Picture, Time), Rendering (Pictures), Moving and
//! colliding (Physics, Layers), Input (Actions, `input_page.rs`), Tags
//! (`tags.rs`) and Languages. Plain settings are rows, as Solis's settings
//! pages have them: a dot and Reset on one changed from how a new project
//! has it.

use super::Editor;
use super::doc_tabs::Front;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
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

/// What the game does on a screen of another shape: each choice, its
/// name, and what it does, in the menu's order.
const SHAPES: [(render::Shapes, &str, &str); 4] = [
    (
        render::Shapes::Bars,
        "Bars",
        "The game's shape kept, with bars where the screen's shape differs.",
    ),
    (
        render::Shapes::ShowMore,
        "Show more",
        "A wider or taller screen sees more of the world: nothing cut or stretched, but players see different amounts.",
    ),
    (
        render::Shapes::Crop,
        "Crop to fill",
        "Fills the screen keeping its shape: what doesn't fit is cut off at the edges.",
    ),
    (
        render::Shapes::Stretch,
        "Stretch to fill",
        "Fills the screen, the picture stretched out of shape (pixels no longer square).",
    ),
];

/// Screens the previews show: a name and size in pixels each.
const SCREENS: [(&str, [f32; 2]); 6] = [
    ("16:9 · 1920 × 1080", [1920.0, 1080.0]),
    ("21:9 ultrawide · 3440 × 1440", [3440.0, 1440.0]),
    ("16:10 · 2560 × 1600", [2560.0, 1600.0]),
    ("4:3 · 1024 × 768", [1024.0, 768.0]),
    ("32:9 · 5120 × 1440", [5120.0, 1440.0]),
    ("Handheld · 1280 × 800", [1280.0, 800.0]),
];

/// How the game's picture would sit on each of [`SCREENS`] with these
/// pixel settings: a small drawing of each screen, the picture green on it
/// (bars black, a picture cut off past the screen's edges, the game's own
/// view dashed when it shows more), and what it means in a line.
fn screen_previews(ui: &mut Ui, pixels: &PixelSettings) {
    use crate::ui::theme::{colour, size, text};
    const ACROSS: usize = 3;
    let gap = size::GAP * 2.0;
    let room_w = ui.available_width() - size::SETTING_INDENT * 2.0;
    let wide = ((room_w - gap * (ACROSS as f32 - 1.0)) / ACROSS as f32).clamp(60.0, 220.0);
    let ground = egui::Color32::from_rgb(0x3b, 0x6d, 0x11);
    if let Some((_, _, about)) = SHAPES.iter().find(|(s, _, _)| *s == pixels.shapes) {
        ui.horizontal(|ui| {
            ui.add_space(size::SETTING_INDENT);
            widgets::label(ui, about, text::small(), colour::TEXT_META);
        });
        ui.add_space(size::GAP);
    }
    for row in SCREENS.chunks(ACROSS) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.add_space(size::SETTING_INDENT);
            for &(name, screen) in row {
                ui.vertical(|ui| {
                    ui.set_width(wide);
                    let k = wide / screen[0];
                    let (room, _) = ui
                        .allocate_exact_size(egui::vec2(wide, screen[1] * k), egui::Sense::hover());
                    let fit = pixels.fit_shape(screen, pixels.shapes);
                    let painter = ui.painter_at(room);
                    let show_more = pixels.shapes == render::Shapes::ShowMore;
                    painter.rect_filled(room, 0.0, egui::Color32::BLACK);
                    let picture = egui::Rect::from_min_size(
                        room.min + egui::vec2(fit.offset[0], fit.offset[1]) * k,
                        egui::vec2(fit.size[0], fit.size[1]) * k,
                    );
                    painter.rect_filled(picture, 0.0, ground);
                    let own = [
                        pixels.resolution[0] as f32 * fit.scale[0],
                        pixels.resolution[1] as f32 * fit.scale[1],
                    ];
                    if show_more {
                        let frame = egui::Rect::from_center_size(
                            room.center(),
                            egui::vec2(own[0], own[1]) * k,
                        );
                        painter.add(egui::Shape::dashed_line(
                            &[
                                frame.left_top(),
                                frame.right_top(),
                                frame.right_bottom(),
                                frame.left_bottom(),
                                frame.left_top(),
                            ],
                            egui::Stroke::new(1.0, colour::WARNING),
                            3.0,
                            3.0,
                        ));
                    }
                    painter.rect_stroke(
                        room,
                        2.0,
                        egui::Stroke::new(2.0, colour::STRONG_LINE),
                        egui::StrokeKind::Inside,
                    );
                    let screen_area = screen[0] * screen[1];
                    let said = match pixels.shapes {
                        render::Shapes::Bars => format!(
                            "{}% of the screen used",
                            (fit.size[0] * fit.size[1] / screen_area * 100.0).round()
                        ),
                        render::Shapes::ShowMore => format!(
                            "sees {}% of the game's own view",
                            (fit.size[0] * fit.size[1] / (own[0] * own[1]).max(1.0) * 100.0)
                                .round()
                        ),
                        render::Shapes::Crop => format!(
                            "{}% of the picture seen",
                            (screen_area / (fit.size[0] * fit.size[1]).max(1.0) * 100.0)
                                .min(100.0)
                                .round()
                        ),
                        render::Shapes::Stretch => format!(
                            "stretched {:.2}× across",
                            fit.scale[0] / fit.scale[1].max(f32::EPSILON)
                        ),
                    };
                    widgets::label(ui, name, text::small(), colour::TEXT_BODY);
                    widgets::label(ui, &said, text::small(), colour::TEXT_META);
                });
            }
        });
        ui.add_space(gap);
    }
}

/// A page of Project settings, picked in the left panel's list of
/// categories while Project settings is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SettingsPage {
    Identity,
    Starting,
    #[default]
    Picture,
    Window,
    Time,
    SavedGames,
    Pictures,
    Graphics,
    DrawLayers,
    Palettes,
    Physics,
    Materials,
    Layers,
    Actions,
    Gamepad,
    Mouse,
    Tags,
    Languages,
    Sound,
    Logs,
    WhilePlaying,
}

/// The categories down the left panel, each with its pages. A category
/// whose one page has its own name is a page itself, with nothing to
/// fold.
pub(super) const CATEGORIES: [(&str, &[SettingsPage]); 8] = [
    (
        "Game",
        &[
            SettingsPage::Identity,
            SettingsPage::Starting,
            SettingsPage::Picture,
            SettingsPage::Window,
            SettingsPage::Time,
            SettingsPage::SavedGames,
        ],
    ),
    (
        "Rendering",
        &[
            SettingsPage::Graphics,
            SettingsPage::Pictures,
            SettingsPage::DrawLayers,
            SettingsPage::Palettes,
        ],
    ),
    ("Sound", &[SettingsPage::Sound]),
    (
        "Moving and colliding",
        &[
            SettingsPage::Physics,
            SettingsPage::Materials,
            SettingsPage::Layers,
        ],
    ),
    (
        "Input",
        &[
            SettingsPage::Actions,
            SettingsPage::Gamepad,
            SettingsPage::Mouse,
        ],
    ),
    ("Tags", &[SettingsPage::Tags]),
    ("Languages", &[SettingsPage::Languages]),
    (
        "When something's wrong",
        &[SettingsPage::Logs, SettingsPage::WhilePlaying],
    ),
];

impl SettingsPage {
    /// Its name, in the list and over the page.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Identity => "Identity",
            Self::Starting => "Starting",
            Self::Picture => "Picture",
            Self::Window => "Window",
            Self::Time => "Time",
            Self::SavedGames => "Saved games",
            Self::Pictures => "Pictures",
            Self::Graphics => "Graphics",
            Self::DrawLayers => "Draw layers",
            Self::Palettes => "Palettes",
            Self::Gamepad => "Gamepad",
            Self::Mouse => "Mouse",
            Self::Physics => "Physics",
            Self::Materials => "Materials",
            Self::Layers => "Layers",
            Self::Actions => "Actions",
            Self::Tags => "Tags",
            Self::Languages => "Languages",
            Self::Sound => "Sound",
            Self::Logs => "Logs and reports",
            Self::WhilePlaying => "While playing",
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
            Self::Identity => "version name studio website copyright description save folder",
            Self::Logs => "log report crash kept",
            Self::Picture => "resolution width height pixels a unit scaling pixel-perfect",
            Self::Starting => "starting first level loading picture splash background icon",
            Self::Window => {
                "window full screen exclusive maximised size smallest resizable alt enter place one copy awake away pause quiet focus bars colour"
            }
            Self::Time => "ticks a second clock speed random seed same each play caught up stutter",
            Self::SavedGames => "save load kept single modules code for the whole game",
            Self::Pictures => "pictures sharp pixels smooth blend filter",
            Self::Graphics => {
                "graphics directx vulkan opengl compatibility card driver vertical sync vsync tearing frames a second limit smooth"
            }
            Self::DrawLayers => {
                "draw layers order depth z front back behind sort feet background foreground"
            }
            Self::Palettes => "palettes colours recolour swap",
            Self::Physics => "steepest slope walk wall gravity fall body",
            Self::Materials => {
                "materials wood metal stone ice rubber grip bounce friction weight slide hit sound conveyor"
            }
            Self::Layers => "collision layers names",
            Self::Actions => "input actions keys gamepad mouse buttons axis",
            Self::Gamepad => "gamepad stick dead zone controller trigger rumble vibration away",
            Self::Mouse => "mouse pointer cursor picture hide still keep inside window",
            Self::Tags => "tags labels",
            Self::Languages => "languages translations",
            Self::Sound => {
                "sound music volume loud quiet fade talking paused heard far stereo mono options screen"
            }
            Self::WhilePlaying => {
                "debugging colliders zones layers frame rate fps line traces paths camera areas pause mistake error"
            }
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
        self.in_front = Front::Settings;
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
                    count_ink: colour::TEXT_META,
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
                        count_ink: colour::TEXT_META,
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
            | SettingsPage::Physics
            | SettingsPage::Identity
            | SettingsPage::Window
            | SettingsPage::Starting
            | SettingsPage::Graphics
            | SettingsPage::Gamepad
            | SettingsPage::Mouse
            | SettingsPage::Logs
            | SettingsPage::WhilePlaying => {
                let room = egui::vec2(
                    size::SETTINGS_PAGE_W.min(ui.available_width()),
                    ui.available_height(),
                );
                ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            self.settings_rows(ui, page);
                            self.more_rows(ui, page);
                            match page {
                                SettingsPage::Graphics => self.graphics_rows(ui),
                                SettingsPage::Window => self.window_rows(ui),
                                SettingsPage::Starting => self.starting_rows(ui),
                                SettingsPage::Identity => self.about_rows(ui),
                                SettingsPage::Logs => self.log_rows(ui),
                                SettingsPage::Gamepad => self.gamepad_rows(ui),
                                SettingsPage::Mouse => self.mouse_rows(ui),
                                _ => {}
                            }
                            fields::tip_line_in(
                                ui,
                                "A dot before a setting marks one changed from how a new project has it.",
                                colour::TEXT_META,
                            );
                        });
                });
                self.keep_project_settings();
            }
            SettingsPage::Sound => self.sound_settings(ui),
            SettingsPage::Layers => self.layers_tab(ui),
            SettingsPage::DrawLayers => self.draw_layers_tab(ui),
            SettingsPage::Palettes => self.palettes_tab(ui),
            SettingsPage::Materials => self.materials_tab(ui),
            SettingsPage::Actions => self.input_tab(ui),
            SettingsPage::Tags => self.tags_tab(ui),
            SettingsPage::Languages => self.languages_tab(ui),
            SettingsPage::SavedGames => self.saved_games_tab(ui),
        }
    }

    /// Project settings › Saved games: the code for the whole game a saved
    /// game keeps besides the level, each ticked unless it's left out.
    fn saved_games_tab(&mut self, ui: &mut Ui) {
        let singles = self.code.last.as_ref().map(|c| c.singles.clone());
        let singles = singles.unwrap_or_default();
        let Some(project) = &mut self.project else {
            return;
        };
        let left_out = &mut project.file.saving.left_out;
        let before = left_out.clone();
        let room = egui::vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
            widgets::sentence(
                ui,
                "World.saveGame keeps the level and everything in it, and the code for the whole \
                 game ticked here. Loading puts it all back.",
            );
            ui.add_space(size::CARD_GAP);
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if singles.is_empty() {
                        widgets::sentence(
                            ui,
                            "The game has no code for the whole game yet: a single module, for \
                             what goes on from level to level, such as the player's money.",
                        );
                        return;
                    }
                    for single in &singles {
                        let mut kept = !left_out.contains(&single.name);
                        if single_row(ui, single, &mut kept) {
                            left_out.retain(|name| *name != single.name);
                            if !kept {
                                left_out.push(single.name.clone());
                            }
                        }
                    }
                    ui.add_space(size::GAP);
                    widgets::sentence(
                        ui,
                        "New ones are ticked, so nothing is forgotten. Untick what belongs to the \
                         player's screen rather than their game, such as whether a menu is open.",
                    );
                });
        });
        if *left_out != before {
            left_out.sort();
            self.project_unkept = Some("what saved games keep");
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
                    self.who_meets_whom(ui, &names);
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
                fields::section_caps(ui, "Screens");
                let changed = pixels.shapes != new.shapes;
                if fields::setting_row(
                    ui,
                    "Other shapes",
                    "What the game does on a screen whose shape differs from its picture's: an ultrawide monitor, an old 4:3 one, a handheld.",
                    changed,
                    |ui| {
                        let mut chosen = SHAPES
                            .iter()
                            .position(|(s, _, _)| *s == pixels.shapes)
                            .unwrap_or(0);
                        let names = SHAPES.map(|(_, name, _)| name);
                        if fields::dropdown(ui, "Other shapes", &mut chosen, &names, f32::INFINITY)
                            && let Some((shapes, _, _)) = SHAPES.get(chosen)
                        {
                            pixels.shapes = *shapes;
                        }
                    },
                ) {
                    pixels.shapes = new.shapes;
                }
                screen_previews(ui, pixels);
                if let Some(project) = &mut self.project {
                    let fill = &mut project.file.game.fill_editor_view;
                    let was = *fill;
                    fields::setting_row(
                        ui,
                        "Editor view",
                        "While editing, the view fills its space, the game's frame outlined by its cameras; untick for bars round the game's picture, as Play shows it with Bars.",
                        !*fill,
                        |ui| {
                            fields::checkbox_words(
                                ui,
                                "Fill while editing",
                                "Fill while editing",
                                fill,
                            );
                        },
                    );
                    if *fill != was
                        && let Err(why) = project.save()
                    {
                        self.message = Some(format!("Couldn't keep the setting: {why}"));
                    }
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
                    "Where game code's random numbers start: new each Play, like the real game, its number shown in the Console; tick The same each Play to play one way again, such as to repeat a bug.",
                    changed,
                    |ui| {
                        let number = Number::whole(1.0, 999_999_999.0);
                        ui.add_enabled_ui(!rules.new_seed_each_play, |ui| {
                            fields::number_box(ui, "Random seed", &mut rules.seed, &number, SEED_W);
                        });
                        let mut same = !rules.new_seed_each_play;
                        if fields::checkbox_words(
                            ui,
                            "The same each Play",
                            "The same each Play",
                            &mut same,
                        )
                        .changed()
                        {
                            rules.new_seed_each_play = !same;
                        }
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
            SettingsPage::Physics => {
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
                fields::section_caps(ui, "Moving");
                if fields::setting_row(
                    ui,
                    "Movement",
                    "Full: characters meet real shapes, stand on bodies, ride them and push them. Legacy: only upright boxes and tiles, as before there were bodies, so older games play as they did.",
                    rules.full_movement != new_rules.full_movement,
                    |ui| {
                        let choices = [(true, "Full"), (false, "Legacy")];
                        widgets::segmented(ui, "Movement", &mut rules.full_movement, &choices);
                    },
                ) {
                    rules.full_movement = new_rules.full_movement;
                }
                fields::section_caps(ui, "Gravity");
                if fields::setting_row(
                    ui,
                    "Gravity",
                    "How what has a Body falls, in units a second faster each second, across and up. A game seen from above wants 0 and 0.",
                    rules.gravity != new_rules.gravity,
                    |ui| {
                        let most = f64::from(crate::project::MOST_GRAVITY);
                        for (n, axis, name) in
                            [(0, Axis::X, "Gravity across"), (1, Axis::Y, "Gravity up")]
                        {
                            let number = Number {
                                range: -most..=most,
                                speed: 0.5,
                                ..Number::default()
                            }
                            .on(axis);
                            fields::number_box(ui, name, &mut rules.gravity[n], &number, SEED_W);
                        }
                    },
                ) {
                    rules.gravity = new_rules.gravity;
                }
            }
            _ => {}
        }
    }

    /// The rows of the settings kept straight in the project file (its
    /// version, window, display, pausing and gamepad), kept as they change.
    fn more_rows(&mut self, ui: &mut Ui, page: SettingsPage) {
        let Some(project) = &self.project else {
            return;
        };
        let new = crate::project::Game::default();
        let mut game = project.file.game;
        let mut debug = project.file.debug;
        let mut version = project.file.version.clone();
        match page {
            SettingsPage::Identity => {
                fields::section_caps(ui, "Identity");
                if fields::setting_row(
                    ui,
                    "Version",
                    "The game's own version, not the engine's: shared games are stamped with it.",
                    version != FIRST_VERSION,
                    |ui| {
                        fields::text_box(ui, "Version", &mut version, FIRST_VERSION, f32::INFINITY);
                    },
                ) {
                    version = FIRST_VERSION.to_string();
                }
                if let Some(why) = version_trouble(&version) {
                    fields::tip_line_in(ui, &why, colour::WARNING);
                }
            }
            SettingsPage::Time => {
                fields::section_caps(ui, "Catching up");
                if fields::setting_row(
                    ui,
                    "Most ticks caught up",
                    "After a stutter, at most this many run at once, so a slow computer slows down rather than locking up. 0 for as many as a twelfth of a second has.",
                    game.most_caught_up != new.most_caught_up,
                    |ui| {
                        let most = Number::whole(0.0, f64::from(game::MOST_TICKS_A_FRAME));
                        fields::number_box(
                            ui,
                            "Most ticks caught up",
                            &mut game.most_caught_up,
                            &most,
                            f32::INFINITY,
                        );
                    },
                ) {
                    game.most_caught_up = new.most_caught_up;
                }
            }
            SettingsPage::Gamepad => {
                fields::section_caps(ui, "Sticks");
                if fields::setting_row(
                    ui,
                    "Stick dead zone",
                    "How far a stick must lean before it counts, 0 to 0.9 of the way: sticks rarely rest at exactly the middle.",
                    game.dead_zone != new.dead_zone,
                    |ui| {
                        let (least, most) = game::input::DEAD_ZONE_RANGE;
                        let number = Number {
                            range: f64::from(least)..=f64::from(most),
                            decimals: 2,
                            speed: 0.01,
                            ..Number::default()
                        };
                        fields::number_box(
                            ui,
                            "Stick dead zone",
                            &mut game.dead_zone,
                            &number,
                            f32::INFINITY,
                        );
                    },
                ) {
                    game.dead_zone = new.dead_zone;
                }
            }
            SettingsPage::WhilePlaying => {
                fields::section_caps(ui, "While playing");
                for (name, about, on) in [
                    (
                        "Show colliders and zones",
                        "Every collider and zone outlined, each with the layers it's on, by name where a layer has one: a crate on layer 3 that a layer 2 zone never notices shows at once.",
                        &mut debug.colliders,
                    ),
                    (
                        "Show the frame rate",
                        "How many frames a second the editor draws, in the view's corner.",
                        &mut debug.frame_rate,
                    ),
                    (
                        "Show line traces",
                        "Game code's line traces, as Show › Line traces draws them.",
                        &mut debug.traces,
                    ),
                    (
                        "Show paths and camera areas",
                        "Drawn while playing too, where the game is going.",
                        &mut debug.paths_and_areas,
                    ),
                    (
                        "Pause on a code mistake",
                        "A mistake pauses the whole game, instead of stopping only the module it's in while the rest goes on.",
                        &mut debug.pause_on_mistake,
                    ),
                ] {
                    if fields::setting_row(ui, name, about, *on, |ui| {
                        fields::checkbox(ui, name, on);
                    }) {
                        *on = false;
                    }
                }
            }
            _ => {}
        }
        let Some(project) = &mut self.project else {
            return;
        };
        let version = version.trim().to_string();
        let version_kept = version_trouble(&version).is_none() && version != project.file.version;
        if game == project.file.game && debug == project.file.debug && !version_kept {
            return;
        }
        project.file.game = game;
        project.file.debug = debug;
        if version_kept {
            project.file.version = version;
        }
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's settings: {why}"));
        }
    }
}

/// The version a new project has.
const FIRST_VERSION: &str = "0.1.0";

/// The longest a game's version may be.
const LONGEST_VERSION: usize = 32;

/// Why `version` can't be the game's version, if it can't.
pub(super) fn version_trouble(version: &str) -> Option<String> {
    let version = version.trim();
    if version.is_empty() {
        Some("Give the game a version, such as 1.0.0.".to_string())
    } else if version.chars().count() > LONGEST_VERSION {
        Some(format!("Use at most {LONGEST_VERSION} letters."))
    } else if !version
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    {
        Some("Use letters, digits, dots and dashes, such as 1.0.0 or 1.2-beta.".to_string())
    } else {
        None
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

/// A single module's row: whether it's `kept`, its name, and its file and
/// fields under it. Whether it was changed.
fn single_row(ui: &mut Ui, single: &game::code::Single, kept: &mut bool) -> bool {
    let about = match single.fields[..] {
        [] => single.file.clone(),
        _ => format!("{} · {}", single.file, single.fields.join(", ")),
    };
    ui.add_space(size::GAP);
    let changed = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            let name = format!("Keep {}", single.name);
            fields::checkbox_words(ui, &name, &single.name, kept).changed()
        })
        .inner;
    fields::tip_line_in(ui, &about, colour::TEXT_META);
    ui.add_space(size::GAP);
    widgets::menu_line(ui);
    changed
}

#[cfg(test)]
#[path = "project_settings_tests.rs"]
mod tests;
