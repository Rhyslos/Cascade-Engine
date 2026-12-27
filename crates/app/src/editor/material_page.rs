//! A material's page, as the drawing the project lead approved
//! (`docs/design/model-page/`): the material on the stage, over the whole width,
//! and in Properties how it looks, how its pictures are laid, how it feels and
//! sounds, and how it is inside. A change is seen in the level at once.

use super::Editor;
use super::doc_tabs::Front;
use super::materials::file_row;
use super::stage3d::{Set, Stage};
use super::steps::Steps;
use super::used_by::UsedBy;
use crate::library::AssetId;
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Rect, Ui, vec2};
use eframe::egui_wgpu;
use game::colliders::{HEAVIEST_UNIT, MOST_GRIP};
use game::in3d::Is3;
use game::material_files::{self, LAID, Look, MOST_BUMPS, MaterialFile, Through};
use game::materials::Material;
use render::solid::{Solid, Stands};

/// The brightest the slider has it glow.
const GLOWS: f64 = 5.0;

/// A material open on its page.
struct OpenMaterial {
    unsaved: bool,
    /// Its place in the project.
    path: String,
    name: String,
    id: Option<AssetId>,
    file: MaterialFile,
    steps: Steps<MaterialFile>,
    used: UsedBy,
}

/// The materials open, and the one in front.
#[derive(Default)]
pub(super) struct MaterialPage {
    open: Vec<OpenMaterial>,
    front: Option<usize>,
    pub(super) stage: Stage,
    shape: Shown,
}

/// What it's shown on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Shown {
    #[default]
    Ball,
    Cube,
    Wall,
}

impl Shown {
    const ALL: [(Shown, &'static str); 3] = [
        (Shown::Ball, "Ball"),
        (Shown::Cube, "Cube"),
        (Shown::Wall, "Wall"),
    ];

    fn shape(self) -> (Is3, [f32; 3]) {
        match self {
            Self::Ball => (Is3::Ball, [2.0; 3]),
            Self::Cube => (Is3::Box, [1.6; 3]),
            Self::Wall => (Is3::Box, [3.0, 2.0, 0.2]),
        }
    }
}

impl MaterialPage {
    /// Follows a file's move from `from` to `to` (or its folder's).
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        for open in &mut self.open {
            if super::table_page::follow_path(&mut open.path, from, to) {
                let file = open.path.rsplit('/').next().unwrap_or(&open.path);
                open.name = file.split('.').next().unwrap_or(file).to_string();
            }
        }
    }

    fn front_mut(&mut self) -> Option<&mut OpenMaterial> {
        self.open.get_mut(self.front?)
    }

    /// The material in front, to be seen as it is now.
    pub(super) fn seen(&self) -> Option<AssetId> {
        self.open.get(self.front?)?.id
    }

    /// Whether the material in front has a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.front
            .and_then(|at| self.open.get(at))
            .is_some_and(|open| open.steps.can(back))
    }
}

impl Editor {
    /// Opens the material at `path` in the project on its tab, in front.
    pub(super) fn open_material_file(&mut self, path: &str) {
        if let Some(at) = self.material_page.open.iter().position(|o| o.path == path) {
            self.bring_material_forward(at);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let read = crate::files::read_text(&library.full_path(entry), material_files::MAX_BYTES)
            .and_then(|text| material_files::read(&text));
        match read {
            Ok(file) => {
                self.material_page.open.push(OpenMaterial {
                    unsaved: false,
                    path: path.to_string(),
                    name: entry.stem().to_string(),
                    id: entry.id,
                    file,
                    steps: Steps::default(),
                    used: UsedBy::default(),
                });
                self.bring_material_forward(self.material_page.open.len() - 1);
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new material called `stem` in the folder asked for: like the
    /// ready-made one its name says, if there's one.
    pub(super) fn new_material_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let plain = stem.to_lowercase();
        let ready = material_files::ready_made();
        let like = ready
            .into_iter()
            .find(|(name, _)| plain.contains(&name.to_lowercase()));
        let file = like.map(|(_, file)| file).unwrap_or_default();
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: materials are kept in it".to_string());
            return;
        };
        let name = format!("{stem}.{}", material_files::EXTENSION);
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let text = material_files::write(&file);
        if let Err(why) = crate::files::write_whole(&library.root().join(&path), text) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        self.message = Some(format!("Made {name}"));
        self.open_material_file(&path);
    }

    /// Undoes (`back`) or redoes a change to the material in front; what the
    /// status bar says.
    pub(super) fn step_material(&mut self, back: bool) -> String {
        let Some(open) = self.material_page.front_mut() else {
            return String::new();
        };
        let done = open.steps.step(back, &mut open.file);
        open.unsaved |= done;
        let name = open.name.clone();
        self.see_material();
        super::steps::said(done, back, &name)
    }

    /// Saves the material in front; whether it's saved.
    pub(super) fn save_material(&mut self) -> bool {
        let Some(library) = &mut self.library else {
            return false;
        };
        let Some(open) = self.material_page.front_mut() else {
            return false;
        };
        let full = library.root().join(&open.path);
        match crate::files::write_whole(&full, material_files::write(&open.file)) {
            Ok(()) => {
                open.unsaved = false;
                library.rescan();
                if self.running() {
                    let materials = self.materials_now();
                    self.world.set_materials(materials);
                }
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", open.name));
                false
            }
        }
    }

    /// Has the material in front seen everywhere as it is now.
    fn see_material(&mut self) {
        if let Some(open) = self.material_page.front_mut()
            && let Some(id) = open.id
        {
            self.material_looks
                .try_on(id, open.unsaved.then(|| open.file.look.clone()));
        }
    }

    /// Notes a change to the material in front as a step once it settles.
    fn keep_material(&mut self, ui: &Ui, before: MaterialFile) {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let Some(open) = self.material_page.front_mut() else {
            return;
        };
        let changed = open.file != before;
        open.unsaved |= changed;
        open.steps.watch(before, &open.file, settled);
        if changed {
            self.see_material();
        }
    }

    /// How many materials are open, each on its tab.
    pub(super) fn materials_open(&self) -> usize {
        self.material_page.open.len()
    }

    /// The material open at `at`: its place, its name and whether it has
    /// changes not saved.
    pub(super) fn material_open(&self, at: usize) -> Option<(&str, &str, bool)> {
        self.material_page
            .open
            .get(at)
            .map(|o| (o.path.as_str(), o.name.as_str(), o.unsaved))
    }

    /// Which open material is the one in front, when its tab is.
    pub(super) fn material_front(&self) -> Option<usize> {
        self.material_page
            .front
            .filter(|at| *at < self.material_page.open.len())
    }

    /// Brings the open material `at` to the front, on its tab.
    pub(super) fn bring_material_forward(&mut self, at: usize) {
        self.material_page.front = Some(at);
        self.in_front = Front::Material;
    }

    /// Closes the material open on `path`, if it is: it's seen as its file has
    /// it again.
    pub(super) fn close_material_at(&mut self, path: &str) {
        let page = &mut self.material_page;
        let Some(at) = page.open.iter().position(|o| o.path == path) else {
            return;
        };
        let closed = page.open.remove(at);
        page.front = match page.front {
            _ if page.open.is_empty() => None,
            Some(front) if front > at => Some(front - 1),
            Some(front) => Some(front.min(page.open.len() - 1)),
            None => None,
        };
        if page.front.is_none() {
            self.put_behind(Front::Material);
        }
        if let Some(id) = closed.id {
            self.material_looks.try_on(id, None);
        }
    }

    /// The middle of a material's page: the material on the stage.
    pub(super) fn material_centre(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        gpu: &egui_wgpu::RenderState,
    ) {
        let page = &mut self.material_page;
        let Some(id) = page.seen() else {
            return;
        };
        let drawn = self
            .drawn3
            .get_or_insert_with(|| super::view3d::Drawn3::new(gpu));
        let (is, measures) = page.shape.shape();
        let wears = self.material_looks.skin(id.as_str());
        let mut set = Set {
            middle: [0.0, measures[1] * 0.5, 0.0],
            reach: 0.5 * measures.iter().map(|v| v * v).sum::<f32>().sqrt() * 1.15,
            ..Set::default()
        };
        if let Some(mesh) = drawn.shape_of(is) {
            let [x, y, z] = measures;
            set.things.push(Solid {
                mesh,
                wears,
                stands: Stands {
                    ways: [[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]],
                    at: [0.0; 3],
                },
                tint: [1.0; 3],
                shades: true,
                picked: false,
                stays_out: false,
            });
        }
        page.stage.show(ui, area, gpu, drawn, &set);
        let row = Rect::from_min_size(
            area.min + vec2(size::GAP, size::GAP),
            vec2(area.width() * 0.5, size::FIELD_H),
        );
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        widgets::segmented(&mut at, "Shown on", &mut page.shape, &Shown::ALL);
        page.stage.light_pills(ui, area);
    }

    /// The right column on a material's page.
    pub(super) fn material_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(at) = self.material_front() else {
            return;
        };
        let name = self.material_page.open[at].name.clone();
        let head = frame::column_head(ui, area, "Properties", &name, "");
        let (moments, sounds) = (self.moment_choices(), self.sound_choices());
        let mut pictures = self.picture_choices();
        // The first's none, which a row has of its own.
        pictures.remove(0);
        let open = &mut self.material_page.open[at];
        if let Some(library) = &self.library {
            open.used.look(library, &open.path, &open.name, "Material");
        }
        let before = open.file.clone();
        let mut opened = None;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("material settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let look = &mut open.file.look;
                fields::card(ui, "Look", |ui| look_rows(ui, look, &pictures));
                ui.add_space(size::CARD_GAP);
                fields::card(ui, "How it's laid", |ui| laid_rows(ui, look));
                ui.add_space(size::CARD_GAP);
                fields::card(ui, "To the touch", |ui| {
                    touch_rows(ui, &mut open.file.touch, &moments, &sounds);
                });
                ui.add_space(size::CARD_GAP);
                fields::card(ui, "Broken", |ui| inside_rows(ui, &mut open.file.look));
                ui.add_space(size::CARD_GAP);
                opened = open.used.card(ui);
            });
        self.keep_material(ui, before);
        if let Some(path) = opened {
            let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
            if let Some(entry) = entry {
                self.open_entry(&entry);
            }
        }
    }
}

/// A row with a share on a slider, and its number.
fn slid(ui: &mut Ui, label: &str, value: &mut f32, most: f64) {
    fields::row(ui, label, |ui| {
        let width = fields::share_of(ui, 3);
        let room = vec2(ui.available_width() - width - size::GAP, size::FIELD_H);
        let mut wide = f64::from(*value);
        ui.allocate_ui(room, |ui| {
            if fields::slider(ui, label, &mut wide, 0.0, most).changed() {
                *value = ((wide * 100.0).round() / 100.0) as f32;
            }
        });
        let number = Number {
            range: 0.0..=most,
            speed: 0.01,
            ..Number::default()
        };
        fields::number_box(ui, label, value, &number, width);
    });
}

/// A row with a colour.
fn coloured(ui: &mut Ui, label: &str, rgb: &mut [f32; 3]) {
    fields::row(ui, label, |ui| {
        let [r, g, b] = *rgb;
        let mut rgba = [r, g, b, 1.0];
        if fields::colour_box(ui, label, &mut rgba, false).0 {
            *rgb = [rgba[0], rgba[1], rgba[2]];
        }
    });
}

fn look_rows(ui: &mut Ui, look: &mut Look, pictures: &[(String, String)]) {
    file_row(ui, "Picture", &mut look.picture, pictures);
    coloured(ui, "Colour", &mut look.colour);
    slid(ui, "Rough", &mut look.rough, 1.0);
    file_row(ui, "Rough where", &mut look.rough_picture, pictures);
    slid(ui, "Metal", &mut look.metal, 1.0);
    file_row(ui, "Metal where", &mut look.metal_picture, pictures);
    file_row(ui, "Bumps", &mut look.bump_picture, pictures);
    if !look.bump_picture.is_empty() {
        slid(ui, "How deep", &mut look.bumps, f64::from(MOST_BUMPS));
    }
    file_row(ui, "Dark where", &mut look.dark_picture, pictures);
    slid(ui, "Glow", &mut look.glow, GLOWS);
    if look.glow > 0.0 {
        coloured(ui, "Glows in", &mut look.glow_colour);
        file_row(ui, "Glows where", &mut look.glow_picture, pictures);
    }
    fields::row(ui, "See-through", |ui| {
        let ways = [Through::Solid, Through::Holes, Through::Clear];
        let words = ["Not at all", "Where its picture is", "All of it"];
        let mut chosen = ways.iter().position(|w| *w == look.through).unwrap_or(0);
        if fields::dropdown(ui, "See-through", &mut chosen, &words, f32::INFINITY) {
            look.through = ways[chosen];
            if look.through == Through::Clear && look.solid >= 1.0 {
                look.solid = 0.4;
            }
        }
    });
    if look.through == Through::Clear {
        slid(ui, "How solid", &mut look.solid, 1.0);
    }
    fields::checkbox_row(ui, "Seen from behind too", &mut look.both_sides);
    fields::tip_line(
        ui,
        "Rough: 0 is polished, 1 dull. White in a picture is as much as the slider says, black none. Bumps take a picture of heights, or the blue kind.",
    );
}

fn laid_rows(ui: &mut Ui, look: &mut Look) {
    let mut in_metres = look.size > 0.0;
    fields::row(ui, "Laid", |ui| {
        let words = ["In metres, on any size", "As a model has it"];
        let mut chosen = usize::from(!in_metres);
        if fields::dropdown(ui, "Laid", &mut chosen, &words, f32::INFINITY) {
            in_metres = chosen == 0;
            look.size = if in_metres { 1.0 } else { 0.0 };
        }
    });
    if in_metres {
        fields::row(ui, "One is", |ui| {
            let number = Number {
                range: f64::from(LAID[0])..=f64::from(LAID[1]),
                speed: 0.02,
                unit: " m",
                ..Number::default()
            };
            fields::number_box(ui, "One is", &mut look.size, &number, f32::INFINITY);
        });
        fields::tip_line(ui, "A picture keeps its size however big the wall is.");
    } else {
        fields::tip_line(ui, "It lies where the model's own pictures do.");
    }
}

fn touch_rows(
    ui: &mut Ui,
    touch: &mut Material,
    moments: &[(String, String)],
    sounds: &[(String, String)],
) {
    let numbers = [
        ("Grip", &mut touch.grip, MOST_GRIP),
        ("Bounce", &mut touch.bounce, 1.0),
        ("Slows rolling", &mut touch.rolls, MOST_GRIP),
        ("Weighs", &mut touch.heavy, HEAVIEST_UNIT),
    ];
    for (label, value, most) in numbers {
        fields::row(ui, label, |ui| {
            let number = Number {
                range: 0.0..=f64::from(most),
                speed: 0.01,
                ..Number::default()
            };
            fields::number_box(ui, label, value, &number, f32::INFINITY);
        });
    }
    let labels = ["A soft hit", "A middling hit", "A hard hit"];
    for (label, key) in labels.into_iter().zip(&mut touch.hits) {
        file_row(ui, label, key, moments);
    }
    file_row(ui, "Slides", &mut touch.slides, sounds);
    fields::checkbox_row(ui, "Its grip and bounce always count", &mut touch.wins);
    fields::tip_line(
        ui,
        "What's made of it feels and sounds so. Weighs is for each cubic metre: water is 1.",
    );
}

fn inside_rows(ui: &mut Ui, look: &mut Look) {
    let mut other = look.inside.is_some();
    if fields::checkbox_row(ui, "Another colour inside", &mut other).changed() {
        look.inside = other.then_some([0.4, 0.3, 0.25]);
    }
    if let Some(inside) = &mut look.inside {
        coloured(ui, "Inside", inside);
    }
}
