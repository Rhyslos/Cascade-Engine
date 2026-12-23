//! The bottom drawer while a tile map is picked in the level, to paint
//! with: the same drawer as a sprite sheet's (`sheet_panel.rs`), its tags
//! as chips over two halves, Cells on the left and Assets on the right,
//! for every sheet the map paints with. A click picks the tile to paint
//! with; Ctrl + click picks several, painted as a random mix (how often
//! each is set in Properties' Brush card). The sheets' folders show
//! first in each half, a click opening one and ↑ going back up. Only the
//! rows in view are drawn.

use super::Editor;
use super::sheet_panel::{NAME_H, PICTURE, TILE_H, TILE_W};
use super::tile_paint::PaintTool;
use crate::library::AssetId;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};
use game::tiles::Tile;
use game::world::EntityId;

/// The folders `tiles` are in, each with the folders round it, in order.
fn folders_of(tiles: &[Tile]) -> Vec<String> {
    let mut folders: Vec<String> = Vec::new();
    for tile in tiles {
        let mut path = tile.folder.as_str();
        while !path.is_empty() {
            if !folders.iter().any(|f| f == path) {
                folders.push(path.to_string());
            }
            path = crate::sheet::parent_of(path);
        }
    }
    folders.sort();
    folders
}

/// A thing a half of the drawer shows: the way up, a folder, a tile.
enum Item<'a> {
    Up,
    Folder(String),
    Tile(&'a Tile),
}

/// Whether `tile` is painted with by hand: not an Asset's other cells.
fn paintable(tile: &Tile) -> bool {
    tile.asset.as_ref().is_none_or(|a| a.at == [0, 0])
}

/// The tags of `tiles`, each once, in order.
fn labels_of(tiles: &[Tile]) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for tile in tiles {
        for label in &tile.labels {
            if !labels.contains(label) {
                labels.push(label.clone());
            }
        }
    }
    labels
}

impl Editor {
    /// The drawer of tiles to paint with for map `id`, over `area`.
    pub(super) fn paint_drawer(&mut self, ui: &mut Ui, area: Rect, id: EntityId) {
        let Some(map) = self.world.get(id).and_then(|e| e.tiles.clone()) else {
            return;
        };
        let mut textures = std::collections::HashMap::new();
        for tile in map.tiles.iter() {
            if !textures.contains_key(&tile.picture)
                && let Some(found) =
                    AssetId::parse(&tile.picture).and_then(|key| self.full_texture(ui.ctx(), &key))
            {
                textures.insert(tile.picture.clone(), found);
            }
        }
        // Painting with something from the start: the first tile.
        let tiles: Vec<&Tile> = map.tiles.iter().filter(|t| paintable(t)).collect();
        if !tiles
            .iter()
            .any(|t| self.painting.with.as_deref() == Some(t.name.as_str()))
        {
            self.painting.with = tiles.first().map(|t| t.name.clone());
            self.painting.mix.clear();
            self.painting.random = false;
        }
        let inner = area.shrink(size::GAP * 1.5);
        let chips = Rect::from_min_size(inner.min, vec2(inner.width(), size::KEYCAP + size::GAP));
        let labels = labels_of(&map.tiles);
        let mut filter = self.painting.drawer_filter.clone();
        {
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(chips)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            row.set_clip_rect(chips);
            row.spacing_mut().item_spacing.x = size::GAP / 2.0;
            let chosen_ring = |ui: &Ui, rect: Rect| {
                ui.painter().rect_stroke(
                    rect,
                    egui::CornerRadius::same(size::radius::TAB),
                    egui::Stroke::new(size::LINE, colour::ACCENT),
                    egui::StrokeKind::Inside,
                );
            };
            let (all, _) = widgets::tag_chip(&mut row, "All", false);
            if filter.is_none() {
                chosen_ring(&row, all.rect);
            }
            if all.clicked() {
                filter = None;
            }
            for label in &labels {
                let (chip, _) = widgets::tag_chip(&mut row, label, false);
                let on = filter.as_ref() == Some(label);
                if on {
                    chosen_ring(&row, chip.rect);
                }
                if chip.clicked() {
                    filter = (!on).then(|| label.clone());
                }
            }
            if labels.is_empty() {
                widgets::label(
                    &mut row,
                    "Tags made on a sprite sheet sort its tiles here.",
                    text::small(),
                    colour::TEXT_FAINT,
                );
            }
        }
        if filter.as_ref().is_some_and(|f| !labels.contains(f)) {
            filter = None;
        }
        let folders = folders_of(&map.tiles);
        let mut open = self.painting.drawer_folder.clone();
        if !open.is_empty() && !folders.contains(&open) {
            open.clear();
        }
        let shown: Vec<&Tile> = tiles
            .iter()
            .copied()
            .filter(|t| t.folder == open)
            .filter(|t| filter.as_ref().is_none_or(|f| t.labels.contains(f)))
            .collect();
        let inside: Vec<String> = folders
            .iter()
            .filter(|f| crate::sheet::parent_of(f) == open)
            .cloned()
            .collect();
        let (assets, cells): (Vec<&Tile>, Vec<&Tile>) =
            shown.into_iter().partition(|t| t.asset.is_some());
        let below = Rect::from_min_max(pos2(inner.left(), chips.bottom() + size::GAP), inner.max);
        let middle = below.center().x;
        let left = Rect::from_min_max(below.min, pos2(middle - size::GAP, below.bottom()));
        let right = Rect::from_min_max(pos2(middle + size::GAP, below.top()), below.max);
        ui.painter().vline(
            middle,
            below.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let [cw, ch] = map.cell;
        let marked: Vec<String> = if self.painting.random {
            self.painting.mix.iter().map(|(n, _)| n.clone()).collect()
        } else {
            self.painting.with.iter().cloned().collect()
        };
        let mut clicked: Option<(String, bool)> = None;
        let mut opened: Option<String> = None;
        let place = if open.is_empty() {
            String::new()
        } else {
            format!(" · {}", open.replace('/', " › "))
        };
        for (room, half_tiles, title, assets_half) in [
            (
                left,
                &cells,
                format!("Cells · {cw} × {ch}{place}  ({})", cells.len()),
                false,
            ),
            (
                right,
                &assets,
                format!("Assets{place}  ({})", assets.len()),
                true,
            ),
        ] {
            let mut list: Vec<Item> = Vec::new();
            if !open.is_empty() {
                list.push(Item::Up);
            }
            list.extend(inside.iter().map(|f| Item::Folder(f.clone())));
            list.extend(half_tiles.iter().map(|t| Item::Tile(t)));
            let title_h = 18.0;
            widgets::words_cut(
                ui,
                Rect::from_min_size(room.min, vec2(room.width(), title_h)),
                Align2::LEFT_CENTER,
                &title,
                text::small(),
                colour::TEXT_META,
            );
            let list_room = Rect::from_min_max(pos2(room.left(), room.top() + title_h), room.max);
            if list.is_empty() {
                let none = if assets_half {
                    "None: pieces bigger than a cell show here."
                } else {
                    "No tiles the map's cell size."
                };
                widgets::words(
                    ui,
                    list_room,
                    Align2::LEFT_TOP,
                    none,
                    text::small(),
                    colour::TEXT_FAINT,
                );
                continue;
            }
            let across = ((list_room.width() / TILE_W).floor() as usize).max(1);
            let rows = list.len().div_ceil(across);
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(list_room));
            inside.set_clip_rect(list_room);
            egui::ScrollArea::vertical()
                .id_salt(("paint drawer", assets_half))
                .auto_shrink([false, false])
                .show_rows(&mut inside, TILE_H, rows, |ui, seen| {
                    for row in seen {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for item in list.iter().skip(row * across).take(across) {
                                let tile = match item {
                                    Item::Tile(tile) => *tile,
                                    Item::Up | Item::Folder(_) => {
                                        let (rect, response) = ui.allocate_exact_size(
                                            vec2(TILE_W, TILE_H),
                                            Sense::click(),
                                        );
                                        let picture = Rect::from_center_size(
                                            pos2(rect.center().x, rect.top() + 2.0 + PICTURE / 2.0),
                                            vec2(PICTURE, PICTURE),
                                        );
                                        widgets::tile_back(ui, picture, false, response.hovered());
                                        let (icon, name, to) = match item {
                                            Item::Folder(path) => (
                                                crate::ui::icons::Icon::Library,
                                                path.rsplit('/').next().unwrap_or(path).to_string(),
                                                path.clone(),
                                            ),
                                            _ => (
                                                crate::ui::icons::Icon::ChevronUp,
                                                "Up".to_string(),
                                                crate::sheet::parent_of(&open).to_string(),
                                            ),
                                        };
                                        crate::ui::icons::icon(
                                            ui.painter(),
                                            Rect::from_center_size(
                                                picture.center(),
                                                vec2(PICTURE * 0.5, PICTURE * 0.5),
                                            ),
                                            icon,
                                            colour::KIND_FOLDER,
                                        );
                                        widgets::words_cut(
                                            ui,
                                            Rect::from_min_size(
                                                pos2(rect.left() + 2.0, picture.bottom() + 2.0),
                                                vec2(TILE_W - 4.0, NAME_H),
                                            ),
                                            Align2::CENTER_CENTER,
                                            &name,
                                            text::small(),
                                            colour::TEXT_LABEL,
                                        );
                                        if response.clicked() {
                                            opened = Some(to);
                                        }
                                        continue;
                                    }
                                };
                                let (rect, response) =
                                    ui.allocate_exact_size(vec2(TILE_W, TILE_H), Sense::click());
                                let picture = Rect::from_center_size(
                                    pos2(rect.center().x, rect.top() + 2.0 + PICTURE / 2.0),
                                    vec2(PICTURE, PICTURE),
                                );
                                let on = marked.contains(&tile.name);
                                widgets::tile_back(ui, picture, on, response.hovered());
                                if let Some((texture, size)) = textures.get(&tile.picture) {
                                    widgets::paint_piece(
                                        ui,
                                        picture.shrink(3.0),
                                        *texture,
                                        *size,
                                        map.part_of(tile),
                                        false,
                                        false,
                                    );
                                }
                                widgets::words_cut(
                                    ui,
                                    Rect::from_min_size(
                                        pos2(rect.left() + 2.0, picture.bottom() + 2.0),
                                        vec2(TILE_W - 4.0, NAME_H),
                                    ),
                                    Align2::CENTER_CENTER,
                                    &tile.name,
                                    text::small(),
                                    if on {
                                        colour::TEXT_PRIMARY
                                    } else {
                                        colour::TEXT_LABEL
                                    },
                                );
                                if response.on_hover_text(&tile.name).clicked() {
                                    let add = ui.input(|i| i.modifiers.command);
                                    clicked = Some((tile.name.clone(), add));
                                }
                            }
                        });
                    }
                });
        }
        self.painting.drawer_filter = filter;
        self.painting.drawer_folder = opened.unwrap_or(open);
        if let Some((name, add)) = clicked {
            self.pick_to_paint(&name, add);
        }
    }

    /// A tile clicked in the drawer: painted with alone, or with Ctrl
    /// (`add`) added to the tiles painted with, or taken out; two or more
    /// are painted as a random mix.
    pub(super) fn pick_to_paint(&mut self, name: &str, add: bool) {
        let painting = &mut self.painting;
        painting.put_pattern_down();
        if add {
            if painting.mix.is_empty()
                && let Some(with) = &painting.with
            {
                painting.mix.push((with.clone(), 1));
            }
            match painting.mix.iter().position(|(n, _)| n == name) {
                Some(k) if painting.mix.len() > 1 => {
                    painting.mix.remove(k);
                }
                Some(_) => {}
                None => painting.mix.push((name.to_string(), 1)),
            }
        } else {
            painting.mix = vec![(name.to_string(), 1)];
        }
        painting.random = painting.mix.len() > 1;
        painting.with = painting.mix.first().map(|(n, _)| n.clone());
        painting.values = false;
        if painting.tool.is_none() || painting.tool == Some(PaintTool::Pick) {
            painting.tool = Some(PaintTool::Brush);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_paints_with_one_tile_and_ctrl_clicks_make_a_mix() {
        let mut editor = Editor::headless();
        editor.pick_to_paint("Grass", false);
        assert_eq!(editor.painting.with.as_deref(), Some("Grass"));
        assert!(!editor.painting.random);
        assert_eq!(editor.painting.tool, Some(PaintTool::Brush));
        editor.pick_to_paint("Flowers", true);
        editor.pick_to_paint("Stones", true);
        assert!(editor.painting.random);
        let names: Vec<&str> = editor
            .painting
            .mix
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(names, vec!["Grass", "Flowers", "Stones"]);
        // Ctrl + click on one in the mix takes it out; the last one stays.
        editor.pick_to_paint("Stones", true);
        editor.pick_to_paint("Flowers", true);
        assert!(!editor.painting.random);
        editor.pick_to_paint("Grass", true);
        assert_eq!(editor.painting.mix.len(), 1, "never an empty brush");
        // A plain click starts again with one.
        editor.pick_to_paint("Flowers", true);
        editor.pick_to_paint("Path", false);
        assert_eq!(editor.painting.mix, vec![("Path".to_string(), 1)]);
        assert!(!editor.painting.random);
    }

    #[test]
    fn the_drawer_s_tags_are_its_tiles_sheet_tags_each_once() {
        let tile = |name: &str, labels: &[&str]| {
            let mut t = crate::editor::sheet_page::plain_tile(name, "pic", None);
            t.labels = labels.iter().map(|l| (*l).to_string()).collect();
            t
        };
        let tiles = vec![
            tile("Grass", &["Ground"]),
            tile("Path", &["Ground", "Roads"]),
            tile("Rock", &[]),
        ];
        assert_eq!(
            labels_of(&tiles),
            vec!["Ground".to_string(), "Roads".to_string()]
        );
    }
}
