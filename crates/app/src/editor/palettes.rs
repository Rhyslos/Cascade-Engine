//! Palettes in the editor: the project's list in File › Project settings ›
//! Palettes, the pop-up a palette's colours are changed in (opened from
//! there, or from the Look card with the look's picture shown both ways),
//! the pictures drawn in them, and Problems for a palette that's gone.

use super::Editor;
use super::problems::{Cause, Problem, Weight};
use crate::library::AssetId;
use crate::ui::fields::{self, Renamed};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Rect, Sense, Ui, vec2};
use eframe::egui_wgpu;
use game::palettes::{MOST_PALETTES, Palette, Rgb, colours_of};
use game::world::{EntityId, World};
use render::{PictureId, Renderer};
use std::collections::{BTreeSet, HashMap};

/// The most of a picture's colours the pop-up lists.
const MOST_SHOWN: usize = 64;
/// The most of a palette's colours its row shows.
const MOST_SWATCHES: usize = 12;

/// Pictures drawn in palettes: for each palette, each picture's recoloured
/// copy, or the picture itself where it couldn't be made.
pub(crate) type Recoloured = HashMap<String, HashMap<PictureId, PictureId>>;

/// Lets go of `picture` and of its copies in every palette.
pub(super) fn forget_picture(
    renderer: &mut Renderer,
    recoloured: &mut Recoloured,
    picture: PictureId,
) {
    for made in recoloured.values_mut() {
        if let Some(copy) = made.remove(&picture)
            && copy != picture
        {
            renderer.forget(copy);
        }
    }
    renderer.forget(picture);
}

/// Project settings › Palettes' own state: the palette being renamed, as
/// typed.
#[derive(Debug, Default)]
pub(crate) struct PalettesPage {
    renaming: Option<(String, String, bool)>,
}

/// What the pop-up was opened for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Asked {
    /// A new palette for these entities' looks (none, from the settings).
    New(Vec<EntityId>),
    /// The palette of this name, shown on this entity's look if it's given.
    Edit(String, Option<EntityId>),
}

/// A palette open in its pop-up.
pub(super) struct PaletteWindow {
    asked: Asked,
    palette: Palette,
    /// Whether the name is still to be focused.
    first: bool,
    sample: Option<Sample>,
    /// The colours listed: the picture's, then the palette's others.
    colours: Vec<Rgb>,
    /// How many of the picture's colours are left out.
    left_out: usize,
}

/// The part of the look's picture shown as drawn and in the palette.
struct Sample {
    picture: image::RgbaImage,
    before: egui::TextureHandle,
    /// Made again when the palette it was made in changes.
    after: (Palette, egui::TextureHandle),
}

fn texture(ctx: &egui::Context, name: &str, picture: &image::RgbaImage) -> egui::TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [picture.width() as usize, picture.height() as usize],
            picture.as_raw(),
        ),
        egui::TextureOptions::NEAREST,
    )
}

/// `picture` drawn in `palette`.
fn drawn_in(palette: &Palette, picture: &image::RgbaImage) -> image::RgbaImage {
    let mut drawn = picture.clone();
    palette.recolour(&mut drawn);
    drawn
}

/// Why `was` (empty for a new one) can't be called `name` among
/// `palettes`, if it can't.
fn palette_name_trouble(palettes: &[Palette], was: &str, name: &str) -> Option<String> {
    if name == was && !name.is_empty() {
        None
    } else if name.is_empty() {
        Some("A palette needs a name, like Frozen".to_string())
    } else if palettes.iter().any(|p| p.name == name) {
        Some(format!("There's a palette called {name} already"))
    } else if !game::bridge::usable_action(name) {
        Some(format!(
            "A palette can't be called {name}: use letters, digits and _, starting with a letter, and not one of Cas's own words"
        ))
    } else {
        None
    }
}

/// `stem`, or `stem2` and on: the first no palette has.
fn free_name(palettes: &[Palette], stem: &str) -> String {
    let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    std::iter::once(stem.to_string())
        .chain((2..).map(|n| format!("{stem}{n}")))
        .find(|name| !palettes.iter().any(|p| p.name == *name))
        .unwrap_or_default()
}

/// Gives every look in `world` drawn in the palette `was` the palette `now`
/// instead, or its own colours for none. Whether any was.
fn repaint(world: &mut World, was: &str, now: Option<&str>) -> bool {
    let ids: Vec<EntityId> = world
        .iter()
        .filter(|(_, e)| in_palette(e, was))
        .map(|(id, _)| id)
        .collect();
    for id in &ids {
        if let Some(look) = world.get_mut(*id).and_then(|e| e.look.as_mut()) {
            look.palette = now.map(Into::into);
        }
    }
    !ids.is_empty()
}

fn in_palette(entity: &game::world::Entity, name: &str) -> bool {
    entity
        .look
        .as_ref()
        .is_some_and(|l| l.palette.as_deref() == Some(name))
}

/// The entities in `world` drawn in a palette the project's `palettes`
/// don't have.
pub(super) fn palette_problems(world: &World, palettes: &[Palette]) -> Vec<Problem> {
    world
        .iter()
        .filter_map(|(id, entity)| {
            let name = entity.look.as_ref()?.palette.as_deref()?;
            (!palettes.iter().any(|p| p.name == name)).then(|| Problem {
                weight: Weight::Warning,
                words: format!(
                    "{} is drawn in the palette {name}, which the project doesn't have, so it keeps its picture's colours: choose another on its Look card, or add {name} in File › Project settings › Palettes.",
                    entity.name
                ),
                place: entity.name.clone(),
                cause: Cause::Entity(id),
            })
        })
        .collect()
}

impl Editor {
    /// The project's palettes, by name.
    pub(super) fn project_palettes(&self) -> &[Palette] {
        self.project.as_ref().map_or(&[], |p| &p.file.palettes)
    }

    /// Keeps `palettes` as the project's, in its file and in the order of
    /// their names, and draws what's in one that changed again.
    fn set_palettes(&mut self, mut palettes: Vec<Palette>) {
        let Some(project) = &mut self.project else {
            return;
        };
        palettes.sort_by(|a, b| a.name.cmp(&b.name));
        let before = std::mem::replace(&mut project.file.palettes, palettes);
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's palettes: {why}"));
        }
        for was in before {
            if !self.project_palettes().contains(&was)
                && let Some(made) = self.recoloured.remove(&was.name)
                && let Some(renderer) = &mut self.renderer
            {
                for (_, copy) in made.into_iter().filter(|(own, copy)| own != copy) {
                    renderer.forget(copy);
                }
            }
        }
        self.sights_stamp += 1;
    }

    /// Makes the recoloured pictures the looks of `ids` need that aren't
    /// made yet, once their own pictures are loaded.
    pub(super) fn load_palettes(&mut self, gpu: &egui_wgpu::RenderState, ids: &[EntityId]) {
        let mut wanted: BTreeSet<(String, String)> = BTreeSet::new();
        for id in ids {
            let Some(look) = self.world.get(*id).and_then(|e| e.look.as_ref()) else {
                continue;
            };
            let Some(palette) = look.palette.as_deref() else {
                continue;
            };
            let clips = look.clips.as_ref().and_then(|c| self.clips_of(&c.file));
            let pictures = std::iter::once(&look.picture).chain(clips.iter().flat_map(|c| {
                std::iter::once(&c.picture).chain(c.looks.iter().map(|l| &l.picture))
            }));
            for key in pictures {
                let made = self
                    .pictures
                    .get(key)
                    .and_then(|(picture, _)| *picture)
                    .is_none_or(|own| {
                        self.recoloured
                            .get(palette)
                            .is_some_and(|r| r.contains_key(&own))
                    });
                if !made {
                    wanted.insert((palette.to_string(), key.clone()));
                }
            }
        }
        for (name, key) in wanted {
            let Some(own) = self.pictures.get(&key).and_then(|(picture, _)| *picture) else {
                continue;
            };
            let Some(palette) = self
                .project_palettes()
                .iter()
                .find(|p| p.name == name)
                .cloned()
            else {
                continue;
            };
            let copy = self.picture_pixels(&key).and_then(|mut picture| {
                palette.recolour(&mut picture);
                let size = [picture.width(), picture.height()];
                self.renderer
                    .as_mut()?
                    .add_picture(&gpu.device, &gpu.queue, size, picture.as_raw())
            });
            self.recoloured
                .entry(name)
                .or_default()
                .insert(own, copy.unwrap_or(own));
        }
    }

    /// The picture with look key `key`, read from its file.
    fn picture_pixels(&self, key: &str) -> Option<image::RgbaImage> {
        let library = self.library.as_ref()?;
        let entry = library.get(&AssetId::parse(key)?)?;
        let mut sheets = self.open_sheets.borrow_mut();
        super::library_panel::read_picture_with(&library.pixels_path(entry), &mut sheets).ok()
    }

    /// The parts of its picture entity `id`'s look shows, one under another:
    /// the one showing now first, then its clips' others.
    fn look_parts(&self, id: EntityId) -> Option<Vec<image::RgbaImage>> {
        let look = self.world.get(id)?.look.as_ref()?;
        let clips = look
            .clips
            .as_ref()
            .and_then(|playing| Some((playing, self.clips_of(&playing.file)?)));
        let (key, parts) = match clips {
            None => {
                let part = match (look.cut_part(), look.piece.as_deref()) {
                    (Some(cut), _) => Some(cut),
                    (None, Some(name)) => Some(
                        self.pieces_of(&look.picture)
                            .iter()
                            .find(|p| p.name == name)?
                            .rect(),
                    ),
                    (None, None) => None,
                };
                (look.picture.as_str(), vec![part])
            }
            Some((playing, clips)) => {
                let (key, now) = clips.shown(playing, 0.0)?;
                let mut names = vec![now];
                for clip in &clips.clips {
                    for facing in game::clips::Facing::of(clip.ways) {
                        for frame in clip.frames(*facing) {
                            if !names.contains(&frame.as_str()) {
                                names.push(frame);
                            }
                        }
                    }
                }
                let pieces = self.pieces_of(key);
                let part = |name: &str| pieces.iter().find(|p| p.name == name).map(|p| p.rect());
                (key, names.into_iter().filter_map(part).map(Some).collect())
            }
        };
        let picture = self.picture_pixels(key)?;
        Some(
            parts
                .into_iter()
                .map(|part| {
                    let [x, y, w, h] =
                        render::shown_part(part, [picture.width(), picture.height()]);
                    image::imageops::crop_imm(&picture, x, y, w, h).to_image()
                })
                .collect(),
        )
    }

    /// Opens the pop-up for what was `asked`.
    fn open_palette(&mut self, ctx: &egui::Context, asked: Asked) {
        let palettes = self.project_palettes();
        let (palette, on) = match &asked {
            Asked::New(ids) => (
                Palette {
                    name: free_name(palettes, "Palette"),
                    swaps: Vec::new(),
                },
                ids.first().copied(),
            ),
            Asked::Edit(name, on) => match palettes.iter().find(|p| p.name == *name) {
                Some(palette) => (palette.clone(), *on),
                None => return,
            },
        };
        let parts = on.and_then(|id| self.look_parts(id)).unwrap_or_default();
        let pixels: Vec<u8> = parts.iter().flat_map(|p| p.as_raw().clone()).collect();
        let mut colours = colours_of(&pixels);
        let left_out = colours.len().saturating_sub(MOST_SHOWN);
        colours.truncate(MOST_SHOWN);
        let others: Vec<Rgb> = palette
            .swaps
            .iter()
            .map(|s| s.from)
            .filter(|c| !colours.contains(c))
            .collect();
        colours.extend(others);
        let sample = parts.into_iter().next().map(|picture| Sample {
            before: texture(ctx, "palette before", &picture),
            after: (
                palette.clone(),
                texture(ctx, "palette after", &drawn_in(&palette, &picture)),
            ),
            picture,
        });
        self.palette_window = Some(PaletteWindow {
            asked,
            palette,
            first: true,
            sample,
            colours,
            left_out,
        });
    }

    /// The pop-up, while one is open: the name, the picture both ways, a
    /// row for each colour, and Cancel and Keep.
    pub(super) fn palette_dialog(&mut self, ctx: &egui::Context) {
        if let Some(asked) = self.palette_asked.take() {
            self.open_palette(ctx, asked);
        }
        let Some(mut window) = self.palette_window.take() else {
            return;
        };
        let was = match &window.asked {
            Asked::New(_) => String::new(),
            Asked::Edit(name, _) => name.clone(),
        };
        let trouble =
            palette_name_trouble(self.project_palettes(), &was, window.palette.name.trim());
        let mut keep = false;
        let mut cancel = false;
        let picking = egui::Popup::is_any_open(ctx);
        let modal = egui::Modal::new(egui::Id::new("palette"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(size::DIALOG_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                let title = if was.is_empty() {
                    "New palette".to_string()
                } else {
                    format!("Palette {was}")
                };
                widgets::label(ui, &title, text::card_name(), colour::TEXT_EMPHASIS);
                window.contents(ui);
                if let Some(why) = &trouble {
                    fields::tip_line_in(ui, why, colour::ERROR);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(trouble.is_none(), |ui| {
                        keep |= widgets::primary(ui, "Keep").clicked();
                    });
                    cancel |= widgets::plain(ui, "Cancel").clicked();
                });
            });
        // Esc closes an open colour picker first.
        cancel |= modal.should_close() && !picking;
        if keep {
            self.keep_palette(window);
        } else if !cancel {
            self.palette_window = Some(window);
        }
    }

    /// Keeps the pop-up's palette: a new one goes on the looks it was made
    /// for.
    fn keep_palette(&mut self, window: PaletteWindow) {
        let mut palette = window.palette;
        palette.name = palette.name.trim().to_string();
        let mut palettes = self.project_palettes().to_vec();
        match window.asked {
            Asked::New(ids) => {
                let name = palette.name.clone();
                palettes.push(palette);
                self.set_palettes(palettes);
                self.message = Some(format!("Made the palette {name}"));
                self.give_palette(&ids, Some(&name));
            }
            Asked::Edit(was, _) => {
                let now = palette.name.clone();
                if let Some(old) = palettes.iter_mut().find(|p| p.name == was) {
                    *old = palette;
                }
                self.set_palettes(palettes);
                self.message = Some(format!("Changed the palette {now}"));
                self.follow_palette_name(&was, &now);
            }
        }
    }

    /// Draws the looks of `ids` in the palette `name`, or in their own
    /// colours: one undo step.
    fn give_palette(&mut self, ids: &[EntityId], name: Option<&str>) {
        let mut given = 0;
        for id in ids {
            if let Some(look) = self.world.get_mut(*id).and_then(|e| e.look.as_mut())
                && look.palette.as_deref() != name
            {
                look.palette = name.map(Into::into);
                given += 1;
            }
        }
        if given > 0 {
            self.commit(&format!("Draw in palette {}", name.unwrap_or("None")));
        }
    }

    /// Gives the open level's looks in the palette `was` its new name.
    fn follow_palette_name(&mut self, was: &str, now: &str) {
        if was != now && repaint(&mut self.world, was, Some(now)) {
            self.commit(&format!("Rename palette {was} to {now}"));
        }
    }

    /// Project settings › Palettes: what they're for, + Add palette, and a
    /// row for each.
    pub(super) fn palettes_tab(&mut self, ui: &mut Ui) {
        let room = vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, Layout::top_down(Align::Min), |ui| {
            widgets::sentence(
                ui,
                "Other colours for a picture: a red slime and a frozen knight from the pictures you have. Choose one on an entity's Look card, or in game code with entity.palette. New… on the Look card makes one from its picture's own colours.",
            );
            ui.add_space(size::CARD_GAP);
            let bar = vec2(ui.available_width(), size::PAGE_BUTTON_H);
            ui.allocate_ui_with_layout(bar, Layout::right_to_left(Align::Center), |ui| {
                if self.project_palettes().len() < MOST_PALETTES
                    && widgets::primary(ui, "+ Add palette").clicked()
                {
                    self.palette_asked = Some(Asked::New(self.looks_picked()));
                }
            });
            ui.add_space(size::CARD_GAP);
            widgets::table_card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let palettes = self.project_palettes().to_vec();
                if palettes.is_empty() {
                    let (row, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), size::INPUT_ROW_H),
                        Sense::hover(),
                    );
                    widgets::words(
                        ui,
                        row.shrink2(vec2(size::ROW_PAD, 0.0)),
                        Align2::LEFT_CENTER,
                        "No palettes yet: Add palette makes one.",
                        text::row(),
                        colour::TEXT_META,
                    );
                }
                for palette in &palettes {
                    self.palette_row(ui, palette);
                }
            });
        });
    }

    /// The picked entities that have a look.
    fn looks_picked(&self) -> Vec<EntityId> {
        self.selection
            .ids()
            .iter()
            .copied()
            .filter(|id| {
                self.world
                    .get(*id)
                    .is_some_and(|e| e.look.is_some() && !e.in_copy)
            })
            .collect()
    }

    /// One palette's row: its name (a click renames it), its colours, how
    /// many in the open level are drawn in it, and Delete; a right-click
    /// offers the same and Duplicate.
    fn palette_row(&mut self, ui: &mut Ui, palette: &Palette) {
        let name = palette.name.as_str();
        let (row, response) = crate::ui::frame::table_row(ui, size::INPUT_ROW_H, name, false);
        let inside = row.shrink2(vec2(size::ROW_PAD, 0.0));
        let name_room = inside.with_max_x(inside.left() + inside.width() * 0.34);
        let renaming = self
            .palettes_page
            .renaming
            .clone()
            .filter(|(was, _, _)| was == name);
        if let Some((was, mut typed, first)) = renaming {
            let field = name_room.shrink2(vec2(0.0, (row.height() - size::FIELD_H) / 2.0));
            let id = egui::Id::new(("palette", &was));
            match fields::rename_in(ui, field, id, &was, &mut typed, first) {
                Renamed::Typing => self.palettes_page.renaming = Some((was, typed, false)),
                Renamed::Keep(now) => {
                    self.palettes_page.renaming = None;
                    self.rename_palette(&was, &now);
                }
                Renamed::Leave => self.palettes_page.renaming = None,
            }
        } else {
            widgets::words(
                ui,
                name_room,
                Align2::LEFT_CENTER,
                name,
                text::row(),
                colour::TEXT_PRIMARY,
            );
            if response.clicked() {
                self.palettes_page.renaming = Some((name.to_string(), name.to_string(), true));
            }
        }
        let mut left = name_room.right() + size::ROW_GAP;
        for swap in palette.swaps.iter().take(MOST_SWATCHES) {
            swatch(ui, egui::pos2(left, row.center().y), swap.to);
            left += size::SWATCH + 2.0;
        }
        let count = self
            .world
            .iter()
            .filter(|(_, e)| in_palette(e, name))
            .count();
        let buttons = 2.0 * size::ICON_BUTTON;
        widgets::words(
            ui,
            inside.with_max_x(inside.right() - buttons - size::ROW_GAP),
            Align2::RIGHT_CENTER,
            &format!("{count} in this level"),
            text::row(),
            colour::TEXT_META,
        );
        let button = |n: f32| {
            let x = inside.right() - size::ICON_BUTTON * (n + 0.5);
            Rect::from_center_size(
                egui::pos2(x, row.center().y),
                vec2(size::ICON_BUTTON, size::ICON_BUTTON),
            )
        };
        let mut at = ui.new_child(egui::UiBuilder::new().max_rect(button(1.0)));
        let mut edit =
            fields::icon_button(&mut at, Icon::Pencil, &format!("Change {name}'s colours"))
                .clicked();
        let mut at = ui.new_child(egui::UiBuilder::new().max_rect(button(0.0)));
        let mut delete =
            fields::icon_button(&mut at, Icon::Trash, &format!("Delete the palette {name}"))
                .clicked();
        response.context_menu(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Change its colours…", "").clicked() {
                edit = true;
                ui.close();
            }
            if widgets::menu_row(ui, "Rename", "").clicked() {
                self.palettes_page.renaming = Some((name.to_string(), name.to_string(), true));
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", "").clicked() {
                self.duplicate_palette(palette);
                ui.close();
            }
            if widgets::menu_row(ui, "Delete", "").clicked() {
                delete = true;
                ui.close();
            }
        });
        if edit {
            // Shown on something drawn in it, if the level has one.
            let on = self
                .world
                .iter()
                .find(|(_, e)| in_palette(e, name))
                .map(|(id, _)| id);
            self.palette_asked = Some(Asked::Edit(name.to_string(), on));
        }
        if delete {
            self.delete_palette(name);
        }
    }

    /// Renames the palette `was` to `now`, on the open level's looks too,
    /// unless game code can't use the name or it's taken.
    fn rename_palette(&mut self, was: &str, now: &str) {
        let mut palettes = self.project_palettes().to_vec();
        if let Some(why) = palette_name_trouble(&palettes, was, now) {
            self.message = Some(why);
            return;
        }
        if let Some(palette) = palettes.iter_mut().find(|p| p.name == was) {
            palette.name = now.to_string();
        }
        self.set_palettes(palettes);
        self.message = Some(format!("Renamed the palette {was} to {now}"));
        self.follow_palette_name(was, now);
    }

    /// Adds a copy of `palette` with a name of its own, being renamed.
    fn duplicate_palette(&mut self, palette: &Palette) {
        let mut palettes = self.project_palettes().to_vec();
        if palettes.len() >= MOST_PALETTES {
            return;
        }
        let name = free_name(&palettes, &palette.name);
        palettes.push(Palette {
            name: name.clone(),
            swaps: palette.swaps.clone(),
        });
        self.set_palettes(palettes);
        self.palettes_page.renaming = Some((name.clone(), name, true));
    }

    /// Deletes the palette `name`: the open level's looks in it get their
    /// own colours back (one undo step).
    fn delete_palette(&mut self, name: &str) {
        let mut palettes = self.project_palettes().to_vec();
        palettes.retain(|p| p.name != name);
        self.set_palettes(palettes);
        if repaint(&mut self.world, name, None) {
            self.commit(&format!("Delete palette {name}"));
        }
        self.message = Some(format!("Deleted the palette {name}"));
    }
}

/// `of` as a small square, its left edge and middle at `at`.
fn swatch(ui: &Ui, at: egui::Pos2, [r, g, b]: Rgb) -> Rect {
    let rect = Rect::from_min_size(
        at - vec2(0.0, size::SWATCH / 2.0),
        vec2(size::SWATCH, size::SWATCH),
    );
    let round = CornerRadius::same(size::radius::SMALL - 1);
    ui.painter()
        .rect_filled(rect, round, Color32::from_rgb(r, g, b));
    rect
}

impl PaletteWindow {
    /// The name, the picture both ways, and the colours.
    fn contents(&mut self, ui: &mut Ui) {
        let name = fields::row(ui, "Name", |ui| {
            fields::text_box(
                ui,
                "Palette name",
                &mut self.palette.name,
                "Frozen",
                f32::INFINITY,
            )
        });
        if std::mem::take(&mut self.first) && matches!(self.asked, Asked::New(_)) {
            name.request_focus();
            fields::choose_all(ui, &name, &self.palette.name);
        }
        if let Some(sample) = &mut self.sample {
            sample.show(ui, &self.palette);
        }
        if self.colours.is_empty() {
            widgets::sentence(
                ui,
                "Its colours come from a picture: pick an entity with one, then choose New… or this palette on its Look card.",
            );
            return;
        }
        widgets::sentence(
            ui,
            "On the left, a colour in the picture, the most used first; on the right, what it's drawn in. Click one to change it.",
        );
        egui::ScrollArea::vertical()
            .max_height(size::FIELD_H * 9.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = size::ROW_GAP;
                for &from in &self.colours {
                    colour_row(ui, &mut self.palette, from);
                }
            });
        if self.left_out > 0 {
            widgets::label(
                ui,
                &format!(
                    "{} more colours, used less, aren't shown: palettes suit pixel art with few colours.",
                    self.left_out
                ),
                text::small(),
                colour::TEXT_META,
            );
        }
    }
}

impl Sample {
    /// The picture as drawn and in `palette`, side by side.
    fn show(&mut self, ui: &mut Ui, palette: &Palette) {
        if self.after.0.swaps != palette.swaps {
            let drawn = drawn_in(palette, &self.picture);
            self.after = (palette.clone(), texture(ui.ctx(), "palette after", &drawn));
        }
        let size = [self.picture.width(), self.picture.height()];
        ui.horizontal_top(|ui| {
            let width = fields::share_of(ui, 2);
            for (shown, said) in [
                (&self.before, "As drawn"),
                (&self.after.1, "In the palette"),
            ] {
                ui.allocate_ui_with_layout(
                    vec2(width, 0.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        let (room, _) = ui.allocate_exact_size(vec2(width, 96.0), Sense::hover());
                        widgets::tile_back(ui, room, false, false);
                        let inside = room.shrink(size::GAP);
                        let whole = [0, 0, size[0], size[1]];
                        widgets::paint_piece(ui, inside, shown.id(), size, whole, false, true);
                        widgets::label(ui, said, text::small(), colour::TEXT_META);
                    },
                );
            }
        });
    }
}

/// One colour's row: `from` as the picture has it, what it's drawn in, and
/// a button putting it back.
fn colour_row(ui: &mut Ui, palette: &mut Palette, from: Rgb) {
    let [r, g, b] = from;
    let hex = format!("#{r:02X}{g:02X}{b:02X}");
    ui.push_id(from, |ui| {
        ui.horizontal(|ui| {
            let width = ui.available_width();
            let (left, _) =
                ui.allocate_exact_size(vec2(width * 0.36, size::FIELD_H), Sense::hover());
            let square = swatch(ui, egui::pos2(left.left(), left.center().y), from);
            widgets::words(
                ui,
                left.with_min_x(square.right() + size::GAP),
                Align2::LEFT_CENTER,
                &hex,
                text::row(),
                colour::TEXT_BODY,
            );
            let spot = Rect::from_center_size(
                left.right_center() - vec2(size::ICON_SMALL, 0.0),
                vec2(size::ICON_SMALL, size::ICON_SMALL),
            );
            icons::icon(ui.painter(), spot, Icon::ChevronRight, colour::TEXT_META);
            let to = palette.becomes(from);
            let share = |v: u8| f32::from(v) / 255.0;
            let mut rgba = [share(to[0]), share(to[1]), share(to[2]), 1.0];
            let box_w = ui.available_width() - size::ICON_BUTTON - ui.spacing().item_spacing.x;
            let changed = ui
                .allocate_ui(vec2(box_w, size::FIELD_H), |ui| {
                    fields::colour_box(ui, &format!("{hex} becomes"), &mut rgba, false).0
                })
                .inner;
            if changed {
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                palette.set(from, [byte(rgba[0]), byte(rgba[1]), byte(rgba[2])]);
            }
            ui.add_enabled_ui(to != from, |ui| {
                if fields::icon_button(ui, Icon::Reset, &format!("Put {hex} back")).clicked() {
                    palette.set(from, from);
                }
            });
        });
    });
}

#[cfg(test)]
#[path = "palettes_tests.rs"]
mod tests;
