//! Painting tile maps. A tile map is an entity with a grid of cells, each
//! showing a tile: a piece of the map's picture. With a map picked, the
//! paint bar above the view's tool bar offers the tools, with these keys:
//! Brush (`B`) paints the cells dragged over with the tile chosen in
//! Properties (the right button empties them), Fill (`G`) paints every
//! cell joined to the one clicked that shows the same, Pick (`I`) takes
//! the tile under the pointer to paint with, Rectangle (`U`) and Line
//! (`N`) paint every cell of the rectangle or line dragged out (the right
//! button empties them), and Erase empties cells. `Esc` puts the tool
//! down. A stroke is one undo step.

use super::Editor;
use super::selection;
use super::viewport::View;
use crate::library::AssetId;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Sense, vec2};
use game::tiles::TileMap;
use game::world::{EntityId, Transform};

/// A painting tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaintTool {
    Brush,
    Fill,
    Rectangle,
    Line,
    Pick,
    Erase,
}

impl PaintTool {
    /// Every tool, in the ribbon's order, with its icon, word and key.
    pub(super) const ALL: [(Self, Icon, &'static str, Option<egui::Key>); 6] = [
        (Self::Brush, Icon::Brush, "Brush", Some(egui::Key::B)),
        (Self::Fill, Icon::Fill, "Fill", Some(egui::Key::G)),
        (
            Self::Rectangle,
            Icon::Rectangle,
            "Rectangle",
            Some(egui::Key::U),
        ),
        (Self::Line, Icon::Line, "Line", Some(egui::Key::N)),
        (Self::Pick, Icon::Eyedropper, "Pick", Some(egui::Key::I)),
        (
            Self::Erase,
            Icon::Eraser,
            "Erase: drag to clear, Shift + drag a rectangle",
            Some(egui::Key::E),
        ),
    ];
}

/// What painting remembers between frames.
#[derive(Debug, Default)]
pub(super) struct Painting {
    /// The tool in hand, if one is.
    pub(super) tool: Option<PaintTool>,
    /// The tile painted with, by its piece's name.
    pub(super) with: Option<String>,
    /// Whether the stroke going on has changed anything, and the last cell
    /// it painted, so a fast drag paints every cell between.
    stroke: bool,
    last: Option<(i32, i32)>,
    /// The cell under the pointer, to outline.
    hover: Option<(i32, i32)>,
    /// Where a rectangle or line being dragged out started, and whether
    /// it empties (the right button).
    anchor: Option<((i32, i32), bool)>,
}

/// Every cell of the rectangle with corners `a` and `b`, filled, row by
/// row. At most [`game::tiles::MOST_FILLED`], so a huge drag can't stall.
pub(super) fn cells_in_rectangle(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    let mut cells = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            if cells.len() >= game::tiles::MOST_FILLED {
                return cells;
            }
            cells.push((x, y));
        }
    }
    cells
}

/// The cells a rectangle or line from `a` to `b` covers.
pub(super) fn shape_cells(tool: PaintTool, a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    match tool {
        PaintTool::Rectangle | PaintTool::Erase => cells_in_rectangle(a, b),
        _ => cells_between(a, b),
    }
}

/// The most cells a line's preview outlines.
const PREVIEW_MOST: usize = 2000;

/// The size of a map's cell in world units.
pub(super) fn cell_units(map: &TileMap, per_unit: f32) -> [f32; 2] {
    let per_unit = per_unit.max(f32::EPSILON);
    [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit]
}

pub(super) use game::tiles::cell_at;

/// Every cell on the straight line from cell `from` to cell `to`, both
/// ends among them, each once, in order: so a fast drag leaves no gaps.
pub(super) fn cells_between(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (mut x, mut y) = (i64::from(from.0), i64::from(from.1));
    let (tx, ty) = (i64::from(to.0), i64::from(to.1));
    let (dx, dy) = ((tx - x).abs(), -(ty - y).abs());
    let (sx, sy) = (if x < tx { 1 } else { -1 }, if y < ty { 1 } else { -1 });
    let mut err = dx + dy;
    let mut cells = Vec::new();
    // A line longer than a map can be wide is cut short.
    for _ in 0..=(2 * game::tiles::FARTHEST as i64 + 2) {
        cells.push((x as i32, y as i32));
        if x == tx && y == ty {
            break;
        }
        let twice = 2 * err;
        if twice >= dy {
            err += dy;
            x += sx;
        }
        if twice <= dx {
            err += dx;
            y += sy;
        }
    }
    cells
}

/// A cell's four corners in the world.
pub(super) fn cell_corners(seen: &Transform, cell: [f32; 2], at: (i32, i32)) -> [[f32; 2]; 4] {
    let (x, y) = (at.0 as f32 * cell[0], at.1 as f32 * cell[1]);
    [
        [x, y],
        [x + cell[0], y],
        [x + cell[0], y + cell[1]],
        [x, y + cell[1]],
    ]
    .map(|p| seen.then(&Transform::at(p)).position)
}

impl Editor {
    /// The picked entity with a tile map, if the first picked has one.
    pub(super) fn picked_map(&self) -> Option<EntityId> {
        let id = *self.selection.ids().first()?;
        self.world.get(id)?.tiles.as_deref().map(|_| id)
    }

    /// The painting keys: `B`, `G` and `I` take up a tool while a map is
    /// picked; `Esc` puts the tool down. Whether a key was used.
    pub(super) fn paint_keys(&mut self, input: &egui::InputState) -> bool {
        if self.painting.tool.is_some() && input.key_pressed(egui::Key::Escape) {
            self.painting.tool = None;
            return true;
        }
        if self.picked_map().is_none() || !input.modifiers.is_none() {
            return false;
        }
        for (tool, _, _, key) in PaintTool::ALL {
            if key.is_some_and(|key| crate::ui::widgets::pressed_alone(input, key)) {
                self.painting.tool = Some(tool);
                return true;
            }
        }
        false
    }

    /// The painting tools' bar, floating in the view just above the
    /// transform tools' (whose top is `above`) while a tile map is picked:
    /// each tool with its key, the one in hand lit. Gives its place, if
    /// it's shown.
    pub(super) fn paint_bar(
        &mut self,
        ui: &mut egui::Ui,
        area: egui::Rect,
        above: f32,
    ) -> Option<egui::Rect> {
        if self.picked_map().is_none() || self.running() {
            self.painting.tool = None;
            return None;
        }
        let buttons: Vec<_> = PaintTool::ALL
            .iter()
            .map(|(tool, icon, word, key)| crate::ui::tool_bar::ToolButton {
                icon: *icon,
                name: word,
                key: *key,
                on: self.painting.tool == Some(*tool),
            })
            .collect();
        let (bar, clicked, _) =
            crate::ui::tool_bar::tool_bar(ui, area, above - size::GAP, "paint", &buttons);
        if let Some(n) = clicked {
            let tool = PaintTool::ALL[n].0;
            self.painting.tool = if self.painting.tool == Some(tool) {
                None
            } else {
                Some(tool)
            };
        }
        Some(bar)
    }

    /// Paints with the tool in hand where the view is pressed or dragged.
    /// Whether painting took the left button (so it doesn't pick).
    pub(super) fn paint_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
    ) -> bool {
        let (Some(tool), Some(id)) = (self.painting.tool, self.picked_map()) else {
            self.painting.hover = None;
            return false;
        };
        let Some(seen) = self.world.world_transform(id) else {
            return false;
        };
        let Some(map) = self.world.get(id).and_then(|e| e.tiles.as_deref()) else {
            return false;
        };
        let cell = cell_units(map, self.pixels.per_unit);
        let pointer = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| view.picture.contains(*p));
        self.painting.hover = pointer.map(|p| cell_at(&seen, cell, view.world_at(p)));
        let (left, right, shift) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.secondary_down(),
                i.modifiers.shift,
            )
        });
        let over = response.hovered() || response.dragged();
        if let (Some(at), true) = (self.painting.hover, over) {
            let tile = self.painting.with.clone();
            let from = self.painting.last.unwrap_or(at);
            let line = |editor: &mut Self, tile: Option<&str>| {
                let mut any = false;
                for cell in cells_between(from, at) {
                    any |= editor.paint_cell(id, cell, tile);
                }
                any
            };
            let changed = match tool {
                PaintTool::Brush if right => line(self, None),
                PaintTool::Brush if left => tile.as_deref().is_some_and(|t| line(self, Some(t))),
                // With Shift, a rectangle dragged out and cleared.
                PaintTool::Erase if left && (shift || self.painting.anchor.is_some()) => {
                    if self.painting.anchor.is_none() {
                        self.painting.anchor = Some((at, true));
                    }
                    false
                }
                PaintTool::Erase if left => line(self, None),
                PaintTool::Fill if response.clicked() => {
                    let filled = self
                        .world
                        .get_mut(id)
                        .and_then(|e| e.tiles.as_deref_mut())
                        .map_or(0, |m| m.fill(at, tile.as_deref()));
                    filled > 0
                }
                PaintTool::Rectangle | PaintTool::Line => {
                    // Dragged out from where the button went down; painted
                    // on letting go.
                    if (left || right) && self.painting.anchor.is_none() {
                        self.painting.anchor = Some((at, right));
                    }
                    false
                }
                PaintTool::Pick if response.clicked() => {
                    let picked = self
                        .world
                        .get(id)
                        .and_then(|e| e.tiles.as_deref())
                        .and_then(|m| m.get(at))
                        .map(str::to_string);
                    if picked.is_some() {
                        self.painting.with = picked;
                        self.painting.tool = Some(PaintTool::Brush);
                    }
                    false
                }
                _ => false,
            };
            self.painting.stroke |= changed;
            self.painting.last = (left || right).then_some(at);
        }
        if !left
            && !right
            && let Some((from, empties)) = self.painting.anchor.take()
            && let Some(to) = self.painting.hover
        {
            let tile = if empties {
                None
            } else {
                self.painting.with.clone()
            };
            if empties || tile.is_some() {
                let mut any = false;
                for cell in shape_cells(tool, from, to) {
                    any |= self.paint_cell(id, cell, tile.as_deref());
                }
                self.painting.stroke |= any;
            }
        }
        if !left && !right {
            self.painting.last = None;
        }
        if !left && !right && self.painting.stroke {
            self.painting.stroke = false;
            let name = self
                .world
                .get(id)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            let step = format!("Paint {name}");
            self.commit(&step);
            self.message = Some(step);
        }
        true
    }

    /// Paints `tile` (or empties, with none) at cell `at` of `id`'s map.
    fn paint_cell(&mut self, id: EntityId, at: (i32, i32), tile: Option<&str>) -> bool {
        self.world
            .get_mut(id)
            .and_then(|e| e.tiles.as_deref_mut())
            .is_some_and(|map| map.set(at, tile))
    }

    /// Outlines the painted cells of `id`'s map, round them all.
    pub(super) fn map_outline(&self, ui: &egui::Ui, view: &View, id: EntityId) {
        let (Some(seen), Some(map)) = (
            self.world.world_transform(id),
            self.world.get(id).and_then(|e| e.tiles.as_deref()),
        ) else {
            return;
        };
        let Some((min, max)) = map.bounds() else {
            return;
        };
        let cell = cell_units(map, self.pixels.per_unit);
        let corners = [
            cell_corners(&seen, cell, min)[0],
            cell_corners(&seen, cell, (max.0, min.1))[1],
            cell_corners(&seen, cell, max)[2],
            cell_corners(&seen, cell, (min.0, max.1))[3],
        ];
        let points: Vec<egui::Pos2> = corners.iter().map(|p| view.screen_of(*p)).collect();
        ui.painter()
            .with_clip_rect(view.picture)
            .add(egui::Shape::closed_line(
                points,
                egui::Stroke::new(1.5, colour::ACCENT),
            ));
    }

    /// Outlines the cell under the pointer while painting.
    pub(super) fn paint_outline(&self, ui: &egui::Ui, view: &View) {
        let (Some(at), Some(id)) = (self.painting.hover, self.picked_map()) else {
            return;
        };
        if self.painting.tool.is_none() {
            return;
        }
        let (Some(seen), Some(map)) = (
            self.world.world_transform(id),
            self.world.get(id).and_then(|e| e.tiles.as_deref()),
        ) else {
            return;
        };
        let cell = cell_units(map, self.pixels.per_unit);
        let painter = ui.painter().with_clip_rect(view.picture);
        let outline = |corners: [[f32; 2]; 4], stroke: egui::Stroke| {
            let points: Vec<egui::Pos2> = corners.iter().map(|p| view.screen_of(*p)).collect();
            painter.add(egui::Shape::closed_line(points, stroke));
        };
        // A rectangle or line being dragged out shows where it will paint.
        if let (Some((from, _)), Some(tool)) = (self.painting.anchor, self.painting.tool) {
            let stroke = egui::Stroke::new(1.0, colour::TEXT_EMPHASIS);
            if tool == PaintTool::Rectangle {
                let (min, max) = (
                    (from.0.min(at.0), from.1.min(at.1)),
                    (from.0.max(at.0), from.1.max(at.1)),
                );
                outline(
                    [
                        cell_corners(&seen, cell, min)[0],
                        cell_corners(&seen, cell, (max.0, min.1))[1],
                        cell_corners(&seen, cell, max)[2],
                        cell_corners(&seen, cell, (min.0, max.1))[3],
                    ],
                    stroke,
                );
            } else {
                for spot in cells_between(from, at).into_iter().take(PREVIEW_MOST) {
                    outline(cell_corners(&seen, cell, spot), stroke);
                }
            }
        }
        outline(
            cell_corners(&seen, cell, at),
            egui::Stroke::new(1.5, colour::ACCENT),
        );
    }

    /// Adds a tile map in the middle of the view, of the picture picked in
    /// the Library if it's cut into pieces, otherwise the first that is;
    /// picked, with the Brush in hand: one undo step.
    pub(super) fn add_tile_map(&mut self) {
        let picked = self.library_picked().map(str::to_string);
        let first = self.library.as_ref().and_then(|l| {
            let cut = |e: &&crate::library::Entry| !e.pieces.is_empty();
            picked
                .as_deref()
                .and_then(|path| l.at(path))
                .filter(cut)
                .or_else(|| l.pictures().find(cut))
                .map(|e| {
                    (
                        e.id.clone(),
                        e.grid
                            .map(|g| g.cell)
                            .or_else(|| e.pieces.first().map(|p| [p.w, p.h])),
                        e.pieces.first().map(|p| p.name.clone()),
                    )
                })
        });
        let Some((Some(id), cell, tile)) = first else {
            self.message =
                Some("Make a picture an atlas first: double-click it in the Library".to_string());
            return;
        };
        let name = if self.world.iter().any(|(_, e)| e.name == "Tile map") {
            selection::next_free_name(&self.world, "Tile map")
        } else {
            "Tile map".to_string()
        };
        let pixel = 1.0 / self.pixels.per_unit.max(f32::EPSILON);
        let place = self.camera.centre.map(|v| (v / pixel).round() * pixel);
        let mut map = TileMap::new(id.as_str(), cell.unwrap_or([16, 16]));
        match self.new_tile_map_file(&map, &name) {
            Ok(file) => map.file = file,
            Err(why) => {
                self.message = Some(format!("Couldn't make {name}'s file: {why}"));
                return;
            }
        }
        let entity = self.world.spawn(&name, Transform::at(place));
        if let Some(made) = self.world.get_mut(entity) {
            made.tiles = Some(Box::new(map));
        }
        self.put_under_the_top(entity);
        let step = format!("Add {name}");
        self.commit(&step);
        self.selection.only(entity);
        self.painting.tool = Some(PaintTool::Brush);
        self.painting.with = tile;
        self.message = Some(step);
    }

    /// The Tile map card in Properties: its picture (of those cut into
    /// pieces), and its tiles to paint with.
    pub(super) fn tile_map_card(&mut self, ui: &mut egui::Ui, id: EntityId) {
        let Some(map) = self.world.get(id).and_then(|e| e.tiles.clone()) else {
            return;
        };
        if !map.tiles.is_empty() {
            self.tiles_of_file_card(ui, &map);
            return;
        }
        let name = self
            .world
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let cut: Vec<(String, String, [u32; 2])> = self
            .library
            .as_ref()
            .map(|l| {
                l.pictures()
                    .filter(|e| !e.pieces.is_empty())
                    .filter_map(|e| {
                        let cell = e
                            .grid
                            .map(|g| g.cell)
                            .or_else(|| e.pieces.first().map(|p| [p.w, p.h]))?;
                        Some((
                            e.id.as_ref()?.as_str().to_string(),
                            e.stem().to_string(),
                            cell,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let pieces = self.pieces_of(&map.picture).to_vec();
        let texture = AssetId::parse(&map.picture).and_then(|id| self.full_texture(ui.ctx(), &id));
        let mut new_picture = None;
        fields::card(ui, "Tile map", |ui| {
            fields::row(ui, "Tiles from", |ui| {
                let mut names: Vec<&str> = cut.iter().map(|(_, n, _)| n.as_str()).collect();
                let known = cut.iter().position(|(k, _, _)| *k == map.picture);
                if known.is_none() {
                    names.insert(0, "A missing picture");
                }
                let mut chosen = known.unwrap_or(0);
                if fields::dropdown(ui, "Tiles from", &mut chosen, &names, f32::INFINITY) {
                    let n = if known.is_some() {
                        Some(chosen)
                    } else {
                        chosen.checked_sub(1)
                    };
                    new_picture = n
                        .and_then(|n| cut.get(n))
                        .map(|(k, _, cell)| (k.clone(), *cell));
                }
            });
            widgets::label(
                ui,
                &format!(
                    "{} × {} pixels a cell · {} painted",
                    map.cell[0],
                    map.cell[1],
                    map.len()
                ),
                text::small(),
                colour::TEXT_META,
            );
            if pieces.is_empty() {
                widgets::sentence(
                    ui,
                    "Its picture isn't an atlas: make it one in the Library to paint with it.",
                );
                return;
            }
            // A tile is always chosen to paint with: the first, until
            // another is picked (or the chosen one is no longer there).
            if !pieces
                .iter()
                .any(|p| self.painting.with.as_deref() == Some(p.name.as_str()))
            {
                self.painting.with = pieces.first().map(|p| p.name.clone());
            }
            widgets::label(ui, "Paint with", text::row(), colour::TEXT_LABEL);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(size::GAP / 2.0, size::GAP / 2.0);
                for piece in &pieces {
                    let (tile, response) = ui.allocate_exact_size(
                        vec2(size::PALETTE_TILE, size::PALETTE_TILE),
                        Sense::click(),
                    );
                    let chosen = self.painting.with.as_deref() == Some(piece.name.as_str());
                    widgets::tile_back(ui, tile, chosen, response.hovered());
                    if let Some((texture, size)) = texture {
                        widgets::paint_piece(
                            ui,
                            tile.shrink(2.0),
                            texture,
                            size,
                            piece.rect(),
                            true,
                            false,
                        );
                    }
                    if response.on_hover_text(&piece.name).clicked() {
                        self.painting.with = Some(piece.name.clone());
                        if self.painting.tool.is_none()
                            || self.painting.tool == Some(PaintTool::Pick)
                        {
                            self.painting.tool = Some(PaintTool::Brush);
                        }
                    }
                }
            });
        });
        if let Some((picture, cell)) = new_picture
            && let Some(map) = self.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
        {
            map.picture = picture;
            map.cell = cell;
            let step = format!("Change {name}'s tiles");
            self.commit(&step);
            self.message = Some(step);
        }
    }
}

impl Editor {
    /// The Tile map card for a map whose file has tiles of its own: the
    /// file it's made from, a click opening its page, and its tiles to
    /// paint with.
    fn tiles_of_file_card(&mut self, ui: &mut egui::Ui, map: &game::tiles::TileMap) {
        let file = self
            .library
            .as_ref()
            .and_then(|l| l.get(&AssetId::parse(&map.file)?))
            .map(|e| (e.path.clone(), e.stem().to_string()));
        let mut textures = std::collections::HashMap::new();
        for tile in map.tiles.iter() {
            if !textures.contains_key(&tile.picture)
                && let Some(found) =
                    AssetId::parse(&tile.picture).and_then(|key| self.full_texture(ui.ctx(), &key))
            {
                textures.insert(tile.picture.clone(), found);
            }
        }
        if !map
            .tiles
            .iter()
            .any(|t| self.painting.with.as_deref() == Some(t.name.as_str()))
        {
            self.painting.with = map.tiles.first().map(|t| t.name.clone());
        }
        let mut open = None;
        fields::card(ui, "Tile map", |ui| {
            fields::row(ui, "Made from", |ui| match &file {
                Some((path, stem)) => {
                    if ui
                        .link(format!("{stem} · Open"))
                        .on_hover_text("Open the tile map's page: its pictures and tiles")
                        .clicked()
                    {
                        open = Some(path.clone());
                    }
                }
                None => {
                    widgets::label(ui, "A missing file", text::row(), colour::TEXT_META);
                }
            });
            widgets::label(
                ui,
                &format!(
                    "{} × {} pixels a cell · {} painted",
                    map.cell[0],
                    map.cell[1],
                    map.len()
                ),
                text::small(),
                colour::TEXT_META,
            );
            widgets::label(ui, "Paint with", text::row(), colour::TEXT_LABEL);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(size::GAP / 2.0, size::GAP / 2.0);
                for tile in map.tiles.iter() {
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(size::PALETTE_TILE, size::PALETTE_TILE),
                        Sense::click(),
                    );
                    let chosen = self.painting.with.as_deref() == Some(tile.name.as_str());
                    widgets::tile_back(ui, rect, chosen, response.hovered());
                    if let Some((texture, size)) = textures.get(&tile.picture) {
                        widgets::paint_piece(
                            ui,
                            rect.shrink(2.0),
                            *texture,
                            *size,
                            map.part_of(tile),
                            true,
                            false,
                        );
                    }
                    if response.on_hover_text(&tile.name).clicked() {
                        self.painting.with = Some(tile.name.clone());
                        if self.painting.tool.is_none()
                            || self.painting.tool == Some(PaintTool::Pick)
                        {
                            self.painting.tool = Some(PaintTool::Brush);
                        }
                    }
                }
            });
        });
        if let Some(path) = open {
            self.open_tile_map(&path);
        }
    }
}

#[cfg(test)]
#[path = "tile_paint_tests.rs"]
mod tests;
