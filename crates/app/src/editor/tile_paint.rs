//! Painting tile maps. A tile map is an entity with a grid of cells, each
//! showing a tile: a piece of the map's picture. With a map picked, the
//! paint bar above the view's tool bar offers the tools, with these keys:
//! Brush (`B`) paints the cells dragged over with the tile chosen in
//! Properties (the right button empties them), Fill (`G`) paints every
//! cell joined to the one clicked that shows the same, Pick (`I`) takes
//! the tile under the pointer to paint with, Rectangle (`U`) and Line
//! (`N`) paint every cell of the rectangle or line dragged out (the right
//! button empties them), and Erase empties cells. With a tool in hand,
//! `X` mirrors the tile painted with and `Z` turns it a quarter; it shows
//! under the pointer as it'll be painted. `Esc` puts the tool down. A
//! stroke is one undo step.

use super::Editor;
use super::viewport::View;
use crate::library::AssetId;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Sense, vec2};
use game::tiles::TileMap;
use game::turns::Turn;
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

/// The keys that mirror and turn the tile painted with.
const MIRROR: egui::Key = egui::Key::X;
const TURN: egui::Key = egui::Key::Z;

/// The tile painted with, as it'll look in the cell under the pointer: its
/// picture, the part of it shown (0 to 1), and its corners in the view,
/// round from the picture's top left.
#[derive(Debug, Clone, Copy)]
struct Ghost {
    texture: egui::TextureId,
    part: egui::Rect,
    corners: [egui::Pos2; 4],
}

/// What painting remembers between frames.
#[derive(Debug, Default)]
pub(super) struct Painting {
    /// The tool in hand, if one is.
    pub(super) tool: Option<PaintTool>,
    /// The tile painted with, by its piece's name.
    pub(super) with: Option<String>,
    /// How the tile is turned as it's painted.
    pub(super) turn: Turn,
    /// The tile shown under the pointer, if one is.
    ghost: Option<Ghost>,
    /// Whether the tools paint a cell value instead of tiles, and the
    /// value they paint: its name and what it's set to.
    pub(super) values: bool,
    pub(super) value: Option<(String, game::tiles::CellValue)>,
    /// The cell Pick last picked, whose values Properties shows.
    pub(super) picked_cell: Option<(EntityId, (i32, i32))>,
    /// Whether the stroke going on has changed anything, and the last cell
    /// it painted, so a fast drag paints every cell between.
    stroke: bool,
    last: Option<(i32, i32)>,
    /// The cell under the pointer, to outline.
    hover: Option<(i32, i32)>,
    /// Where a rectangle or line being dragged out started, and whether
    /// it empties (the right button).
    anchor: Option<((i32, i32), bool)>,
    /// Whether the tools paint with a random mix rather than one tile, and
    /// the mix: tiles by name, each with how often it's picked.
    pub(super) random: bool,
    pub(super) mix: Vec<(String, u32)>,
    /// The drawer's tag whose tiles alone are shown, if one is chosen.
    pub(super) drawer_filter: Option<String>,
    /// The sheet folder open in the drawer, by its path ("" the top).
    pub(super) drawer_folder: String,
    /// A number new each stroke, so painting the same cells again gives a
    /// new mix.
    seed: u64,
}

/// The most weight a tile in a random mix has.
pub(super) const MOST_MIX_WEIGHT: u32 = 100;

/// The tile of `mix` (names and weights) cell `at` gets in stroke `seed`:
/// picked by a hash of both, as often as the weights say.
pub(super) fn pick_from_mix(mix: &[(String, u32)], at: (i32, i32), seed: u64) -> Option<&str> {
    let total: u64 = mix
        .iter()
        .map(|(_, w)| u64::from((*w).clamp(1, MOST_MIX_WEIGHT)))
        .sum();
    if total == 0 {
        return None;
    }
    // A cheap, even hash of the cell and the stroke (splitmix64).
    let mut h = seed
        ^ (at.0 as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (at.1 as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    let mut left = h % total;
    for (name, weight) in mix {
        let weight = u64::from((*weight).clamp(1, MOST_MIX_WEIGHT));
        if left < weight {
            return Some(name);
        }
        left -= weight;
    }
    mix.last().map(|(n, _)| n.as_str())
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
        if self.painting.tool.is_some() {
            for (key, turned) in [
                (MIRROR, self.painting.turn.then_mirrored()),
                (TURN, self.painting.turn.then_turned()),
            ] {
                if crate::ui::widgets::pressed_alone(input, key) {
                    self.turn_brush(turned);
                    return true;
                }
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
        let turn = self.painting.turn;
        let button = |icon, name, key, on| crate::ui::tool_bar::ToolButton {
            icon,
            name,
            key: Some(key),
            on,
        };
        let buttons: Vec<_> = PaintTool::ALL
            .iter()
            .map(|(tool, icon, word, key)| crate::ui::tool_bar::ToolButton {
                icon: *icon,
                name: word,
                key: *key,
                on: self.painting.tool == Some(*tool),
            })
            .chain([
                button(Icon::Mirror, "Mirror the tile", MIRROR, turn.mirrored()),
                button(
                    Icon::Rotate,
                    "Turn the tile a quarter",
                    TURN,
                    turn.quarters() > 0,
                ),
            ])
            .collect();
        let (bar, clicked, _) =
            crate::ui::tool_bar::tool_bar(ui, area, above - size::GAP, "paint", &buttons);
        if let Some(n) = clicked {
            let Some((tool, ..)) = PaintTool::ALL.get(n).copied() else {
                self.turn_brush(if n == PaintTool::ALL.len() {
                    turn.then_mirrored()
                } else {
                    turn.then_turned()
                });
                return Some(bar);
            };
            self.painting.tool = if self.painting.tool == Some(tool) {
                None
            } else {
                Some(tool)
            };
        }
        Some(bar)
    }

    /// Turns the tile painted with to `turn`, saying how it now is.
    fn turn_brush(&mut self, turn: Turn) {
        self.painting.turn = turn;
        self.message = Some(format!("The tile painted with: {}", turn.words()));
    }

    /// The tile painted with as it'll look from cell `at` of `id`'s map
    /// standing as `seen`: none for a mix, a value or a missing picture.
    fn ghost(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        id: EntityId,
        seen: &Transform,
        at: (i32, i32),
    ) -> Option<Ghost> {
        let paints = matches!(
            self.painting.tool,
            Some(PaintTool::Brush | PaintTool::Fill | PaintTool::Rectangle | PaintTool::Line)
        );
        if !paints || self.painting.values || self.painting.random {
            return None;
        }
        let name = self.painting.with.clone()?;
        let map = self.world.get(id)?.tiles.as_deref()?;
        let tile = map.tile(&name);
        let turn = map.turn_painted(&name, self.painting.turn);
        let span = tile
            .and_then(|t| t.asset.as_ref())
            .map_or([1, 1], |a| a.span);
        let nudge = tile.map_or([0.0, 0.0], |t| map.nudge(t));
        let (picture, part) = match tile {
            Some(tile) => (tile.picture.clone(), map.part_of(tile)),
            None => {
                let pieces = self.pieces_of(&map.picture);
                let piece = pieces.iter().find(|p| p.name == name)?;
                (map.picture.clone(), piece.rect())
            }
        };
        let cell = map.cell.map(|v| v as f32);
        let (texture, size) = self.full_texture(ctx, &AssetId::parse(&picture)?)?;
        let [x, y, w, h] = part.map(|v| v as f32);
        let [whole_w, whole_h] = size.map(|v| v.max(1) as f32);
        // Its corners from the middle of the cells it covers, in pixels
        // right and up, turned, then from the map's corner.
        let [across, up] = turn.span(span).map(|v| v as f32 / 2.0);
        let foot = -(span[1] as f32) * cell[1] / 2.0 - nudge[1];
        let [left, right] = [nudge[0] - w / 2.0, nudge[0] + w / 2.0];
        let per_unit = self.pixels.per_unit.max(f32::EPSILON);
        let corner = |p: [f32; 2]| {
            let [right, over] = turn.point(p);
            let local = [
                ((at.0 as f32 + across) * cell[0] + right) / per_unit,
                ((at.1 as f32 + up) * cell[1] + over) / per_unit,
            ];
            view.screen_of(seen.then(&Transform::at(local)).position)
        };
        Some(Ghost {
            texture,
            part: egui::Rect::from_min_size(
                egui::pos2(x / whole_w, y / whole_h),
                vec2(w / whole_w, h / whole_h),
            ),
            corners: [
                corner([left, foot + h]),
                corner([right, foot + h]),
                corner([right, foot]),
                corner([left, foot]),
            ],
        })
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
        self.painting.ghost = self
            .painting
            .hover
            .and_then(|at| self.ghost(ui.ctx(), view, id, &seen, at));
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
                PaintTool::Brush if left && self.painting.values => line(self, Some("")),
                PaintTool::Brush if left => tile.as_deref().is_some_and(|t| line(self, Some(t))),
                // With Shift, a rectangle dragged out and cleared.
                PaintTool::Erase if left && (shift || self.painting.anchor.is_some()) => {
                    if self.painting.anchor.is_none() {
                        self.painting.anchor = Some((at, true));
                    }
                    false
                }
                PaintTool::Erase if left => line(self, None),
                // Values are painted cell by cell, not filled.
                PaintTool::Fill if self.painting.values => false,
                PaintTool::Fill if response.clicked() => {
                    let (random, seed) = (self.painting.random, self.painting.seed);
                    let mix = self.painting.mix.clone();
                    let turn = self.painting.turn;
                    let filled = self
                        .world
                        .get_mut(id)
                        .and_then(|e| e.tiles.as_deref_mut())
                        .map_or(0, |m| {
                            if random && !mix.is_empty() {
                                m.fill_mixed(at, turn, |cell| {
                                    pick_from_mix(&mix, cell, seed).map(str::to_string)
                                })
                            } else {
                                m.fill_turned(at, tile.as_deref(), turn)
                            }
                        });
                    self.painting.seed = self.painting.seed.wrapping_add(1);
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
                    self.painting.picked_cell = Some((id, at));
                    let picked = self
                        .world
                        .get(id)
                        .and_then(|e| e.tiles.as_deref())
                        .and_then(|m| Some((m.shown_name(at)?.to_string(), m.turn(at))));
                    if let Some((tile, turn)) = picked
                        && !self.painting.values
                    {
                        self.painting.with = Some(tile);
                        self.painting.turn = turn;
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
            } else if self.painting.values {
                Some(String::new())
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
            self.painting.seed = self.painting.seed.wrapping_add(1);
            let name = self
                .world
                .get(id)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            let step = if self.painting.values {
                format!("Paint {name}'s cell values")
            } else {
                format!("Paint {name}")
            };
            self.commit(&step);
            self.message = Some(step);
        }
        true
    }

    /// Paints `tile` (or empties, with none) at cell `at` of `id`'s map;
    /// with values in hand, sets the value painted with instead (or unsets
    /// it, with none).
    fn paint_cell(&mut self, id: EntityId, at: (i32, i32), tile: Option<&str>) -> bool {
        let value = self.painting.values.then(|| self.painting.value.clone());
        // With a random mix in hand, each cell painted gets one of it.
        let mixed = (tile.is_some() && value.is_none() && self.painting.random)
            .then(|| pick_from_mix(&self.painting.mix, at, self.painting.seed).map(str::to_string))
            .flatten();
        let tile = mixed.as_deref().or(tile);
        let turn = self.painting.turn;
        let Some(map) = self.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) else {
            return false;
        };
        match value {
            None => map.paint_turned(at, tile, turn),
            Some(None) => false,
            Some(Some((name, value))) => map.set_value(at, &name, tile.is_some().then_some(value)),
        }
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

    /// While painting a value, outlines each cell of `id`'s map that has it
    /// set, in the colour of cell values.
    pub(super) fn value_overlay(&self, ui: &egui::Ui, view: &View, id: EntityId) {
        let Some((name, _)) = self
            .painting
            .value
            .as_ref()
            .filter(|_| self.painting.values)
        else {
            return;
        };
        let (Some(seen), Some(map)) = (
            self.world.world_transform(id),
            self.world.get(id).and_then(|e| e.tiles.as_deref()),
        ) else {
            return;
        };
        let cell = cell_units(map, self.pixels.per_unit);
        let painter = ui.painter().with_clip_rect(view.picture);
        let stroke = egui::Stroke::new(2.0, colour::WARNING);
        for (at, values) in map.valued_cells().take(game::tiles::MOST_FILLED) {
            if values.contains_key(name) {
                let points: Vec<egui::Pos2> = cell_corners(&seen, cell, at)
                    .iter()
                    .map(|p| view.screen_of(*p))
                    .collect();
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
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
        if let Some(ghost) = &self.painting.ghost {
            let [least, most] = [ghost.part.min, ghost.part.max];
            let mut mesh = egui::Mesh::with_texture(ghost.texture);
            let uvs = [
                least,
                egui::pos2(most.x, least.y),
                most,
                egui::pos2(least.x, most.y),
            ];
            for (pos, uv) in ghost.corners.into_iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv,
                    color: egui::Color32::WHITE.gamma_multiply(0.6),
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
        }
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

    /// The Tile map card in Properties: its picture (of those cut into
    /// pieces), and its tiles to paint with.
    pub(super) fn tile_map_card(&mut self, ui: &mut egui::Ui, id: EntityId) {
        let Some(map) = self.world.get(id).and_then(|e| e.tiles.clone()) else {
            return;
        };
        if !map.tiles.is_empty() {
            self.tiles_of_file_card(ui, id, &map);
            self.picked_cell_card(ui, id, &map);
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
                    "Its picture isn't cut into pieces: right-click it in the Library, Create sprite sheet, to paint with it.",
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
    /// file it's made from, a click opening its page; its tiles to paint
    /// with are in the Tile map tab.
    fn tiles_of_file_card(&mut self, ui: &mut egui::Ui, id: EntityId, map: &game::tiles::TileMap) {
        let file = self
            .library
            .as_ref()
            .and_then(|l| l.get(&AssetId::parse(&map.file)?))
            .map(|e| (e.path.clone(), e.stem().to_string()));
        // An Asset's other cells are never painted with by hand.
        let paintable = |t: &&game::tiles::Tile| t.asset.as_ref().is_none_or(|a| a.at == [0, 0]);
        if !map
            .tiles
            .iter()
            .filter(paintable)
            .any(|t| self.painting.with.as_deref() == Some(t.name.as_str()))
        {
            self.painting.with = map.tiles.iter().find(paintable).map(|t| t.name.clone());
            self.painting.mix.clear();
            self.painting.random = false;
        }
        let mut open = None;
        let mut layer = false;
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
            widgets::sentence(
                ui,
                "Paint with its tiles from the Sheet drawer below; the brush is set in Brush.",
            );
            if widgets::plain(ui, "New layer above")
                .on_hover_text(
                    "An empty copy of this map, drawn over it: houses and fences on top of the ground, each erased on its own",
                )
                .clicked()
            {
                layer = true;
            }
        });
        self.brush_card(ui, map);
        if layer {
            self.new_tile_layer(id);
        }
        if let Some(path) = open {
            self.open_tile_map(&path);
        }
    }
}

impl Editor {
    /// Adds an empty copy of tile map `id` (the same file, its own cells)
    /// just over it: where it stands, under the same parent and category,
    /// drawn on its layer one order higher. Picked, named after it; one
    /// undo step.
    pub(super) fn new_tile_layer(&mut self, id: EntityId) {
        let Some(entity) = self.world.get(id) else {
            return;
        };
        let Some(map) = entity.tiles.as_deref() else {
            return;
        };
        let mut layer = TileMap::new(&map.picture, map.cell);
        layer.file.clone_from(&map.file);
        layer.take_tiles_from(map);
        let draw = entity.draw.as_deref().cloned().unwrap_or_default();
        let category = entity.category.clone();
        let parent = entity.parent();
        // A name game code can use: GroundLayer, then GroundLayer2.
        let base = format!("{}Layer", entity.name.replace(' ', ""));
        let name = (1..)
            .map(|n| match n {
                1 => base.clone(),
                n => format!("{base}{n}"),
            })
            .find(|name| !self.world.iter().any(|(_, e)| e.name == *name))
            .unwrap_or_default();
        let Some(local) = self.world.local(id) else {
            return;
        };
        let new = match parent {
            Some(parent) => self.world.spawn_child(parent, &name, local),
            None => self.world.spawn(&name, local),
        };
        if let Some(made) = self.world.get_mut(new) {
            made.tiles = Some(Box::new(layer));
            made.category = category;
            made.draw = Some(Box::new(game::drawing::Draw {
                order: draw.order.saturating_add(1),
                ..draw
            }));
        }
        let step = format!("Add {name} over it");
        self.commit(&step);
        self.selection.only(new);
        self.message = Some(step);
    }
}

impl Editor {
    /// The Brush card while a map painting with tiles from a file is
    /// picked: tiles or cell values, and for tiles what's painted with,
    /// several picked in the drawer making a random mix, each with how
    /// often it's picked.
    fn brush_card(&mut self, ui: &mut egui::Ui, map: &game::tiles::TileMap) {
        let mut values = self.painting.values;
        let mut value = self.painting.value.clone();
        let mut mix = self.painting.mix.clone();
        let random = self.painting.random;
        let with = self.painting.with.clone();
        fields::card(ui, "Brush", |ui| {
            fields::row(ui, "Paints", |ui| {
                widgets::segmented(
                    ui,
                    "paint tiles or values",
                    &mut values,
                    &[(false, "Tiles"), (true, "Cell values")],
                );
            });
            if values {
                super::tile_map_page::values_to_paint(ui, map, &mut value);
                return;
            }
            if random {
                widgets::label(ui, "Random mix", text::row(), colour::TEXT_LABEL);
                super::tile_map_page::mix_rows(ui, &mut mix);
                fields::tip_line(
                    ui,
                    "Ctrl + click tiles in the drawer to add or take them out; a plain click paints with one again.",
                );
            } else {
                fields::row(ui, "Tile", |ui| {
                    widgets::label(
                        ui,
                        with.as_deref().unwrap_or("None picked"),
                        text::row(),
                        colour::TEXT_PRIMARY,
                    );
                });
                fields::tip_line(
                    ui,
                    "Click a tile in the drawer below to paint with it; Ctrl + click several to paint a random mix of them.",
                );
            }
        });
        if values != self.painting.values || value != self.painting.value {
            self.painting.values = values;
            self.painting.value = value;
            if self.painting.tool.is_none() {
                self.painting.tool = Some(PaintTool::Brush);
            }
        }
        if mix != self.painting.mix {
            // Taken out to one: painting with that one alone again.
            self.painting.random = mix.len() > 1;
            self.painting.with = mix.first().map(|(n, _)| n.clone()).or(with);
            self.painting.mix = mix;
        }
    }
}

impl Editor {
    /// The cell Pick last picked on `id`'s map, if it did: its tile and
    /// its values, each changed here as an undo step.
    fn picked_cell_card(&mut self, ui: &mut egui::Ui, id: EntityId, map: &TileMap) {
        use game::tiles::{CellValue, ValueKind};
        let Some(at) = self
            .painting
            .picked_cell
            .filter(|(of, _)| *of == id)
            .map(|(_, at)| at)
        else {
            return;
        };
        let mut set: Vec<(String, Option<CellValue>)> = Vec::new();
        fields::card(ui, &format!("Cell {}, {}", at.0, at.1), |ui| {
            fields::row(ui, "Tile", |ui| {
                widgets::label(
                    ui,
                    &match map.look(at) {
                        None => "Empty".to_string(),
                        Some(look) if look.turn.is_none() => look.tile.clone(),
                        Some(look) => format!("{} · {}", look.tile, look.turn.words()),
                    },
                    text::row(),
                    colour::TEXT_PRIMARY,
                );
            });
            for kind in map.values.iter() {
                let now = map.value(at, &kind.name).cloned();
                fields::row(ui, &kind.name, |ui| match kind.kind {
                    ValueKind::YesNo => {
                        let mut on = matches!(now, Some(CellValue::Yes(true)));
                        if fields::checkbox_row(ui, "", &mut on).changed() {
                            set.push((kind.name.clone(), Some(CellValue::Yes(on))));
                        }
                    }
                    ValueKind::Number => {
                        let mut n = match now {
                            Some(CellValue::Number(n)) => n,
                            _ => 0.0,
                        };
                        let was = n;
                        fields::number_box(
                            ui,
                            &kind.name,
                            &mut n,
                            &fields::Number::default(),
                            f32::INFINITY,
                        );
                        if n != was {
                            set.push((kind.name.clone(), Some(CellValue::Number(n))));
                        }
                    }
                    ValueKind::Words => {
                        let mut w = match &now {
                            Some(CellValue::Words(w)) => w.clone(),
                            _ => String::new(),
                        };
                        if fields::text_box(ui, &kind.name, &mut w, "", f32::INFINITY).changed() {
                            set.push((kind.name.clone(), Some(CellValue::Words(w))));
                        }
                    }
                });
            }
            if map.values.is_empty() {
                widgets::sentence(
                    ui,
                    "Its tile map keeps no cell values: add them on its page.",
                );
            }
        });
        if set.is_empty() {
            return;
        }
        if let Some(map) = self.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) {
            for (name, value) in set {
                map.set_value(at, &name, value);
            }
        }
        let step = format!("Change cell {}, {}", at.0, at.1);
        self.commit(&step);
        self.message = Some(step);
    }
}

#[cfg(test)]
#[path = "tile_paint_tests.rs"]
mod tests;
