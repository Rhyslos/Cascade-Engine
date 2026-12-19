//! A tile map that paints with sprite sheets: its page shows only what it
//! paints with, as the mock-up has it. The left column lists its sheets
//! (+ adds one of the project's, a right-click takes one off, a
//! double-click opens it), the middle says what it holds, Properties has
//! its cell size, and the bottom panel shows its tiles, their settings
//! changed on their sheet. Everything about a piece is set on its sheet;
//! the map only puts pieces into the world.

use super::Editor;
use super::tile_map_page::OpenTileMap;
use crate::library::{AssetId, Kind};
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Sense, Ui, vec2};

impl OpenTileMap {
    /// Whether it paints with sprite sheets: it names some, or it's new,
    /// with no pictures or tiles of its own yet.
    pub(super) fn of_sheets(&self) -> bool {
        !self.map.sheets.is_empty() || (self.map.pictures.is_empty() && self.map.tiles.is_empty())
    }
}

impl Editor {
    /// The project's sprite sheets, as their ID and name.
    fn sheet_choices(&self) -> Vec<(String, String)> {
        self.library
            .as_ref()
            .map(|l| {
                l.entries()
                    .iter()
                    .filter(|e| e.kind == Kind::Sheet)
                    .filter_map(|e| {
                        Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The open map's tiles again from its sheets, after they changed.
    pub(super) fn refill_tile_map_page(&mut self) {
        if let (Some(page), Some(library)) = (&mut self.tile_map_page, &self.library) {
            super::tile_files::fill_from_sheets(library, &mut page.map);
            page.tile = page.tile.filter(|n| *n < page.map.tiles.len());
        }
    }

    /// The left column of a map painting with sheets: its sheets.
    pub(super) fn tile_map_sheet_list(&mut self, ui: &mut Ui, area: Rect) {
        let choices = self.sheet_choices();
        let Some(page) = &self.tile_map_page else {
            return;
        };
        let before = page.map.clone();
        let shown: Vec<(String, String)> = page
            .map
            .sheets
            .iter()
            .map(|id| {
                let name = choices
                    .iter()
                    .find(|(k, _)| k == id)
                    .map_or_else(|| "A missing sheet".to_string(), |(_, n)| n.clone());
                (id.clone(), name)
            })
            .collect();
        let (head, plus) = crate::ui::frame::column_head_plus(
            ui,
            area,
            "Sprite sheets",
            &shown.len().to_string(),
            "Paint with a sprite sheet",
        );
        let mut added = None;
        egui::Popup::menu(&plus).show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            for (id, name) in &choices {
                // Greyed, not hidden, once it's added: the menu keeps its rows.
                let has = shown.iter().any(|(k, _)| k == id);
                if ui
                    .add_enabled_ui(!has, |ui| widgets::menu_row(ui, name, ""))
                    .inner
                    .clicked()
                {
                    added = Some(id.clone());
                }
            }
            if choices.is_empty() {
                widgets::sentence(
                    ui,
                    "The project has no sprite sheets yet: right-click a picture in the Library › Create sprite sheet.",
                );
            }
        });
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let mut removed = None;
        let mut open = None;
        for (n, (id, name)) in shown.iter().enumerate() {
            let (_, response) = crate::ui::frame::list_row(
                &mut inside,
                Some((
                    super::library_panel::kind_icon(Kind::Sheet),
                    colour::KIND_PICTURE,
                )),
                name,
                "",
                0,
                false,
            );
            if response.double_clicked() {
                open = Some(id.clone());
            }
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Open the sheet", "").clicked() {
                    open = Some(id.clone());
                    ui.close();
                }
                if widgets::menu_row(ui, "Take it off", "").clicked() {
                    removed = Some(n);
                    ui.close();
                }
            });
        }
        if shown.is_empty() {
            inside.add_space(size::GAP);
            widgets::sentence(
                &mut inside,
                "+ adds a sprite sheet: its pieces the map's cell size become its tiles.",
            );
        }
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        let changed = added.is_some() || removed.is_some();
        if let Some(id) = added {
            page.map.sheets.push(id);
        }
        if let Some(n) = removed
            && n < page.map.sheets.len()
        {
            page.map.sheets.remove(n);
        }
        if changed {
            self.refill_tile_map_page();
        }
        self.keep_tile_map(ui, before);
        if let Some(id) = open {
            self.open_sheet_by_id(&id);
        }
    }

    /// Opens the sprite sheet with ID `id` on its page.
    pub(super) fn open_sheet_by_id(&mut self, id: &str) {
        let path = self
            .library
            .as_ref()
            .and_then(|l| l.get(&AssetId::parse(id)?))
            .map(|e| e.path.clone());
        if let Some(path) = path {
            self.open_sheet(&path);
        }
    }

    /// The middle of a map painting with sheets: what it holds, and where
    /// it's painted.
    pub(super) fn tile_map_sheets_centre(&mut self, ui: &mut Ui, view: Rect) {
        ui.painter().rect_filled(view, 0.0, colour::VIEWPORT);
        let Some(page) = &self.tile_map_page else {
            return;
        };
        let [w, h] = page.map.cell;
        let words = if page.map.sheets.is_empty() {
            "Add a sprite sheet with the + over Sprite sheets: its pieces the map's cell size become its tiles.".to_string()
        } else {
            let sheets = match page.map.sheets.len() {
                1 => "1 sprite sheet".to_string(),
                n => format!("{n} sprite sheets"),
            };
            format!(
                "{} tiles, {w} × {h} px, from {sheets}. Their settings are set on each sheet (double-click it on the left). Drag this map from the Library into a level to paint it.",
                page.map.tiles.len()
            )
        };
        widgets::words(
            ui,
            view.shrink(size::GAP * 6.0),
            Align2::CENTER_CENTER,
            &words,
            text::row(),
            colour::TEXT_META,
        );
    }

    /// Properties of a map painting with sheets: its name and cell size.
    pub(super) fn tile_map_sheets_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        let head = crate::ui::frame::column_head(ui, area, "Properties", &page.name, "");
        let before = page.map.clone();
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        fields::card(&mut side, "Tile map", |ui| {
            fields::row(ui, "Name", |ui| {
                widgets::label(ui, &page.name, text::row(), colour::TEXT_PRIMARY);
            });
            fields::row(ui, "Cell size", |ui| {
                let number = Number::whole(1.0, 8192.0).unit(" px");
                let width = fields::share_of(ui, 2);
                fields::number_box(ui, "Cell width", &mut page.map.cell[0], &number, width);
                fields::number_box(ui, "Cell height", &mut page.map.cell[1], &number, width);
            });
            fields::tip_line(
                ui,
                "Its sheets' pieces this size are its tiles. Each piece's settings, the cell values and code are set on its sheet. Rename the map in the Library.",
            );
        });
        if page.map.cell != before.cell {
            self.refill_tile_map_page();
        }
        self.keep_tile_map(ui, before);
    }

    /// The bottom panel of a map painting with sheets: its tiles, a click
    /// picking one, and a way to its sheet, where it's set.
    pub(super) fn tile_map_sheets_tiles(&mut self, ui: &mut Ui, area: Rect) {
        let Some(page) = &self.tile_map_page else {
            return;
        };
        let mut textures = std::collections::HashMap::new();
        for id in page.map.pictures.clone() {
            if let Some(found) =
                AssetId::parse(&id).and_then(|key| self.full_texture(ui.ctx(), &key))
            {
                textures.insert(id, found);
            }
        }
        // Each sheet's picture, to find a tile's sheet by its picture.
        let picture_of: std::collections::HashMap<String, String> = self
            .library
            .as_ref()
            .map(|l| {
                l.entries()
                    .iter()
                    .filter(|e| e.kind == Kind::Sheet)
                    .filter_map(|e| {
                        Some((e.id?.as_str().to_string(), e.sheet_of?.as_str().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::GAP * 1.5)));
        inner.set_clip_rect(area);
        let mut open = None;
        egui::ScrollArea::vertical()
            .id_salt("tile map sheet tiles")
            .auto_shrink([false, false])
            .show(&mut inner, |ui| {
                widgets::label(
                    ui,
                    &format!("Tiles  {}", page.map.tiles.len()),
                    text::card_name(),
                    colour::TEXT_EMPHASIS,
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(size::GAP / 2.0, size::GAP / 2.0);
                    for (n, tile) in page.map.tiles.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(size::PALETTE_TILE, size::PALETTE_TILE),
                            Sense::click(),
                        );
                        widgets::tile_back(ui, rect, page.tile == Some(n), response.hovered());
                        if let Some((texture, size)) = textures.get(&tile.picture) {
                            widgets::paint_piece(
                                ui,
                                rect.shrink(2.0),
                                *texture,
                                *size,
                                page.map.part_of(tile),
                                true,
                                false,
                            );
                        }
                        if response.on_hover_text(&tile.name).clicked() {
                            page.tile = Some(n);
                        }
                    }
                });
                if let Some(tile) = page.tile.and_then(|n| page.map.tiles.get(n)) {
                    widgets::sentence(
                        ui,
                        &format!("{} is set on its sprite sheet: solid, tag, joining, animation, random looks and collision.", tile.name),
                    );
                    // The sheet it's from: the map's sheet with its picture.
                    let sheet = page
                        .map
                        .sheets
                        .iter()
                        .find(|id| picture_of.get(*id) == Some(&tile.picture))
                        .cloned();
                    if let Some(id) = sheet
                        && widgets::plain(ui, "Open its sheet").clicked()
                    {
                        open = Some(id);
                    }
                }
            });
        if let Some(id) = open {
            self.open_sheet_by_id(&id);
        }
    }
}
