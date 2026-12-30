//! A material's page, as the drawing the project lead approved
//! (`docs/design/model-page/`): the material on the stage, over the whole width,
//! and in Properties how it looks, how its pictures are laid, how it feels and
//! sounds, and how it is inside. A change is seen in the level at once.

use super::Editor;
use super::doc_tabs::Front;
use super::materials::file_row;
use super::open_files::OpenFiles;
use super::stage3d::{Set, Stage};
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

/// The materials open, and the one in front.
#[derive(Default)]
pub(super) struct MaterialPage {
    pub(super) files: OpenFiles<MaterialFile>,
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
    /// The material in front, to be seen as it is now.
    pub(super) fn seen(&self) -> Option<AssetId> {
        self.files.front()?.id
    }
}

impl Editor {
    /// Opens the material at `path` in the project on its tab, in front.
    pub(super) fn open_material_file(&mut self, path: &str) {
        if let Some(at) = self.material_page.files.find(path) {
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
                let named = (path, entry.stem());
                let at = self.material_page.files.add(named, entry.id, file);
                self.bring_material_forward(at);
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
        let said = self.material_page.files.step(back);
        self.see_material();
        said
    }

    /// Saves the material in front; whether it's saved.
    pub(super) fn save_material(&mut self) -> bool {
        let Some(library) = &mut self.library else {
            return false;
        };
        let Some(open) = self.material_page.files.front_mut() else {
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
        if let Some(open) = self.material_page.files.front_mut()
            && let Some(id) = open.id
        {
            self.material_looks
                .try_on(id, open.unsaved.then(|| open.file.look.clone()));
        }
    }

    /// Brings the open material `at` to the front, on its tab.
    pub(super) fn bring_material_forward(&mut self, at: usize) {
        self.material_page.files.bring(at);
        self.in_front = Front::Material;
    }

    /// Closes the material open on `path`, if it is: it's seen as its file has
    /// it again.
    pub(super) fn close_material_at(&mut self, path: &str) {
        let Some(closed) = self.material_page.files.close(path) else {
            return;
        };
        if self.material_page.files.front().is_none() {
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
                hooks: None,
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
        let Some(name) = self
            .material_page
            .files
            .front()
            .map(|open| open.name.clone())
        else {
            return;
        };
        let head = frame::column_head(ui, area, "Properties", &name, "");
        let (moments, sounds) = (self.moment_choices(), self.sound_choices());
        let mut pictures = self.picture_choices();
        // The first's none, which a row has of its own.
        pictures.remove(0);
        let materials = self.material_file_choices();
        let Some(open) = self.material_page.files.front_mut() else {
            return;
        };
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
                fields::card(ui, "Broken", |ui| {
                    inside_rows(ui, &mut open.file.look, &materials)
                });
                ui.add_space(size::CARD_GAP);
                opened = open.used.card(ui);
            });
        if self.material_page.files.watch(ui, before) {
            self.see_material();
        }
        if let Some(path) = opened {
            let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
            if let Some(entry) = entry {
                self.open_entry(&entry);
            }
        }
    }
}

/// A row with a share on a slider, and its number: what was done to either.
pub(super) fn slid(ui: &mut Ui, label: &str, value: &mut f32, most: f64) -> egui::Response {
    slid_between(ui, label, value, [0.0, most])
}

/// The same from the first of `ends` to the last.
pub(super) fn slid_between(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    [least, most]: [f64; 2],
) -> egui::Response {
    fields::row(ui, label, |ui| {
        let width = fields::share_of(ui, 3);
        let room = vec2(ui.available_width() - width - size::GAP, size::FIELD_H);
        let mut wide = f64::from(*value);
        let slides = ui.allocate_ui(room, |ui| {
            let slides = fields::slider(ui, label, &mut wide, least, most);
            if slides.changed() {
                *value = ((wide * 100.0).round() / 100.0) as f32;
            }
            slides
        });
        let number = Number {
            range: least..=most,
            speed: 0.01,
            ..Number::default()
        };
        fields::number_box(ui, label, value, &number, width).union(slides.inner)
    })
}

/// A row with a colour.
pub(super) fn coloured(ui: &mut Ui, label: &str, rgb: &mut [f32; 3]) {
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
    file_row(ui, "A footstep", &mut touch.steps, moments);
    file_row(ui, "Slides", &mut touch.slides, sounds);
    fields::checkbox_row(ui, "Its grip and bounce always count", &mut touch.wins);
    fields::tip_line(
        ui,
        "What's made of it feels and sounds so. Weighs is for each cubic metre: water is 1.",
    );
}

fn inside_rows(ui: &mut Ui, look: &mut Look, materials: &[(String, String)]) {
    file_row(ui, "Inside like", &mut look.inside_like, materials);
    if !look.inside_like.is_empty() {
        return;
    }
    let mut other = look.inside.is_some();
    if fields::checkbox_row(ui, "Another colour inside", &mut other).changed() {
        look.inside = other.then_some([0.4, 0.3, 0.25]);
    }
    if let Some(inside) = &mut look.inside {
        coloured(ui, "Inside", inside);
    }
}
