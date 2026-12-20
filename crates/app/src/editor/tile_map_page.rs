//! A tile map's page: a `.cmap` file opened on a tab of its own, like a
//! level, as the mock-up in `docs/design/tile-maps/` draws it. Down the
//! left, the pictures its tiles come from (+ adds one of the project's);
//! in the middle, the picked picture cut by the cell size, where dragging
//! over cells adds them as tiles and a click picks one; in the bottom
//! panel, in the Library's place, its tiles and the picked tile's settings;
//! in Properties, the map's name and cell size. Saved with Ctrl + S, its
//! tab showing a dot until then; renamed tiles are renamed wherever a
//! level paints them as it saves.

use super::Editor;
use super::piece_names::{self, Renames};
use super::steps::Steps;
use crate::library::{AssetId, Kind};
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Sense, Ui, pos2, vec2};
use game::tiles::{self, Tile, TileMap};
use std::sync::Arc;

/// A tile map open on its page.
#[derive(Debug)]
pub(crate) struct OpenTileMap {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// Its place in the Library.
    pub(super) path: String,
    /// Its file's ID.
    pub(super) id: String,
    /// Its name, as game code names it.
    pub(super) name: String,
    /// What its file holds: its pictures, cell size and tiles.
    pub(super) map: TileMap,
    /// The picture shown in the middle, by its place among them.
    picture: usize,
    /// The tile picked, by its place among them.
    pub(super) tile: Option<usize>,
    /// Undo and redo.
    steps: Steps<TileMap>,
    /// The cell a drag over the picture started on.
    dragged_from: Option<[u32; 2]>,
    /// A tile's name being typed, with why it can't be had yet.
    typed: Option<(String, Option<String>)>,
    /// Tiles renamed since it was saved: renamed wherever they're painted
    /// as it saves.
    renames: Renames,
    /// Cell values renamed since it was saved, renamed in every level as
    /// it saves.
    pub(super) value_renames: Renames,
    /// A cell value's name being typed, by its place, with why it can't be
    /// had yet.
    value_typed: Option<(usize, String, Option<String>)>,
    /// The tile whose collision outline is being changed in the middle,
    /// by its place, with its point picked and the one being dragged.
    pub(super) outline: Option<OutlineEdit>,
    /// A tile whose outline was asked to be traced from its picture, by
    /// its place: traced once the panel is drawn.
    pub(super) trace_asked: Vec<usize>,
}

/// Changing a tile's collision outline in the middle of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OutlineEdit {
    /// The tile, by its place.
    pub(super) tile: usize,
    /// The point picked (Delete takes it away).
    pub(super) picked: Option<usize>,
    /// The point being dragged.
    dragging: Option<usize>,
    /// Create collision: the next drag in the middle draws a box, which
    /// becomes the outline; where that drag started, once it has.
    pub(super) boxing: bool,
    boxed_from: Option<[f32; 2]>,
}

impl OpenTileMap {
    /// The tile map file at `path`, with ID `id`, holding `map`.
    pub(super) fn new(path: &str, id: &str, map: TileMap) -> Self {
        let file = path.rsplit('/').next().unwrap_or(path);
        Self {
            unsaved: false,
            path: path.to_string(),
            id: id.to_string(),
            name: file.split('.').next().unwrap_or(file).to_string(),
            map,
            picture: 0,
            tile: None,
            steps: Steps::default(),
            dragged_from: None,
            outline: None,
            trace_asked: Vec::new(),
            typed: None,
            renames: Renames::new(),
            value_renames: Renames::new(),
            value_typed: None,
        }
    }

    /// Its file's place in the Library.
    pub(super) fn file(&self) -> &str {
        &self.path
    }

    /// Whether there's a step to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes a change: whether there was one.
    pub(super) fn step(&mut self, back: bool) -> bool {
        let done = self.steps.step(back, &mut self.map);
        if done {
            self.unsaved = true;
            self.picture = self.picture.min(self.map.pictures.len().saturating_sub(1));
            self.tile = self.tile.filter(|t| *t < self.map.tiles.len());
            self.typed = None;
        }
        done
    }
}

/// The tiles an older map named by its picture's pieces become: each piece
/// that is exactly one cell of the grid, by its name.
pub(super) fn tiles_from_pieces(
    picture: &str,
    cell: [u32; 2],
    pieces: &[crate::library::Piece],
) -> Vec<Tile> {
    let [w, h] = [cell[0].max(1), cell[1].max(1)];
    pieces
        .iter()
        .filter(|p| p.w == w && p.h == h && p.x % w == 0 && p.y % h == 0)
        .map(|p| Tile {
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            frames: Vec::new(),
            speed: game::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            tag: String::new(),
            name: p.name.clone(),
            picture: picture.to_string(),
            at: [p.x / w, p.y / h],
        })
        .collect()
}

/// A name for a new tile of the picture called `stem`, one game code can
/// use and none of `tiles` has (`Grass1`, `Grass2`…).
pub(super) fn free_tile_name(tiles: &[Tile], stem: &str) -> String {
    let start = piece_names::code_name(stem);
    let start = if start.is_empty() {
        "Tile".to_string()
    } else {
        start
    };
    (1..)
        .map(|n| format!("{start}{n}"))
        .find(|name| !tiles.iter().any(|t| &t.name == name))
        .unwrap_or(start)
}

/// Adds every cell from `from` to `to` (corners, either way) of picture
/// `picture` that isn't a tile yet, each named for `stem`: how many.
pub(super) fn add_cells(
    map: &mut TileMap,
    picture: &str,
    stem: &str,
    from: [u32; 2],
    to: [u32; 2],
) -> usize {
    let mut tiles = map.tiles.to_vec();
    let mut added = 0;
    for y in from[1].min(to[1])..=from[1].max(to[1]) {
        for x in from[0].min(to[0])..=from[0].max(to[0]) {
            if tiles.iter().any(|t| t.picture == picture && t.at == [x, y]) {
                continue;
            }
            tiles.push(Tile {
                asset: None,
                part: None,
                outline: Vec::new(),
                random: Vec::new(),
                weight: 1,
                frames: Vec::new(),
                speed: game::tiles::FRAME_SPEED,
                joins: String::new(),
                sides: 0,
                solid: true,
                tag: String::new(),
                name: free_tile_name(&tiles, stem),
                picture: picture.to_string(),
                at: [x, y],
            });
            added += 1;
        }
    }
    map.tiles = Arc::new(tiles);
    added
}

/// Renames the tiles of the tile map file `file` painted in `world`, as
/// `renames` says, and its cells' values as `values` says: whether any
/// changed.
pub(super) fn rename_painted(
    world: &mut game::World,
    file: &str,
    renames: &Renames,
    values: &Renames,
) -> bool {
    let ids: Vec<game::world::EntityId> = world.iter().map(|(id, _)| id).collect();
    let mut changed = false;
    for id in ids {
        if let Some(map) = world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
            && map.file == file
        {
            changed |= map.rename_tiles(renames);
            for (was, now) in values {
                changed |= map.rename_value(was, now);
            }
        }
    }
    changed
}

impl Editor {
    /// Whether the tile map's tab is in front.
    pub(super) fn tile_map_in_front(&self) -> bool {
        self.front_tile_map
            && self.tile_map_page.is_some()
            && !(self.front_clips
                || self.front_picture
                || self.front_sheet
                || self.front_screen
                || self.front_skeleton
                || self.front_conversation
                || self.front_translations
                || self.front_settings
                || self.front_code
                || self.front_game
                || self.front_effect
                || self.front_table.is_some())
    }

    /// Puts the tile map's tab in front.
    pub(super) fn bring_tile_map_forward(&mut self) {
        self.all_pages_behind();
        self.front_tile_map = true;
    }

    /// Opens the tile map file at `path` (in the project) on its page. An
    /// older map, naming its tiles by its picture's pieces, shows them as
    /// tiles, kept as such once saved.
    pub(super) fn open_tile_map(&mut self, path: &str) {
        if self.tile_map_page.as_ref().is_some_and(|p| p.unsaved) {
            self.keep_unsaved_page(super::doc_tabs::DocTab::TileMap, path);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let Some(id) = entry.id.as_ref().map(|id| id.as_str().to_string()) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.name().to_string();
        match crate::files::read_text(&full, tiles::MAX_BYTES).and_then(|t| tiles::read(&t)) {
            Ok(mut map) => {
                map.file.clone_from(&id);
                if map.pictures.is_empty() && !map.picture.is_empty() {
                    map.pictures.push(map.picture.clone());
                }
                if map.tiles.is_empty() && !map.picture.is_empty() {
                    let pieces = self.pieces_of(&map.picture).to_vec();
                    map.tiles = Arc::new(tiles_from_pieces(&map.picture, map.cell, &pieces));
                }
                if let Some(library) = &self.library {
                    super::tile_files::fill_from_sheets(library, &mut map);
                }
                self.tile_map_page = Some(OpenTileMap::new(path, &id, map));
                self.bring_tile_map_forward();
            }
            Err(why) => self.message = Some(format!("Couldn't open {name}: {why}")),
        }
    }

    /// Makes a new tile map called `stem` in the folder its name was asked
    /// for in, with no pictures yet and 16-pixel cells, and opens its page.
    pub(super) fn new_tile_map_file_named(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: tile maps are kept in it".to_string());
            return;
        };
        let name = format!("{stem}.{}", tiles::EXTENSION);
        let full = library.root().join(&folder).join(&name);
        if let Err(why) = std::fs::write(&full, tiles::write(&TileMap::new("", [16, 16]))) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!(
            "Made {name}: add a sprite sheet with the + over Sprite sheets"
        ));
        self.open_tile_map(&path);
    }

    /// Saves the open tile map, and renames its renamed tiles wherever
    /// they're painted; whether it's saved. Levels showing it take its
    /// tiles again.
    pub(super) fn save_tile_map(&mut self) -> bool {
        let (Some(page), Some(library)) = (&mut self.tile_map_page, &self.library) else {
            return false;
        };
        let Some(entry) = library.at(&page.path) else {
            self.message = Some(format!("Couldn't save {}: its file has gone", page.name));
            return false;
        };
        let full = library.full_path(entry);
        let mut beside = full.as_os_str().to_owned();
        beside.push(".saving");
        let beside = std::path::PathBuf::from(beside);
        let written = std::fs::write(&beside, tiles::write(&page.map))
            .and_then(|()| std::fs::rename(&beside, &full));
        if let Err(why) = written {
            let _ = std::fs::remove_file(&beside);
            self.message = Some(format!("Couldn't save {}: {why}", page.name));
            return false;
        }
        page.unsaved = false;
        let renames = std::mem::take(&mut page.renames);
        let values = std::mem::take(&mut page.value_renames);
        let id = page.id.clone();
        self.rename_tiles_everywhere(&id, &renames, &values);
        if let Some(id) = AssetId::parse(&id) {
            self.follow_tile_files(&[id]);
        }
        true
    }

    /// Renames the tiles of tile map file `file` as `renames` says, in
    /// every level and entity file painting them: open ones changed where
    /// they are, as an undo step, the others rewritten.
    pub(super) fn rename_tiles_everywhere(
        &mut self,
        file: &str,
        renames: &Renames,
        values: &Renames,
    ) {
        if renames.is_empty() && values.is_empty() {
            return;
        }
        let step = "Rename painted tiles".to_string();
        let mut open: Vec<std::path::PathBuf> = Vec::new();
        if rename_painted(&mut self.world, file, renames, values) {
            self.commit(&step);
        }
        open.extend(self.path.clone());
        for (world, path, history) in self.tabs.waiting_mut() {
            if rename_painted(world, file, renames, values) {
                history.commit(world, &step);
            }
            open.extend(path.map(std::path::Path::to_path_buf));
        }
        let Some(library) = &mut self.library else {
            return;
        };
        let levels: Vec<std::path::PathBuf> = library
            .entries()
            .iter()
            .filter(|e| matches!(e.kind, Kind::Level | Kind::Entity | Kind::Sprite))
            .map(|e| library.full_path(e))
            .filter(|full| !open.contains(full))
            .collect();
        for full in levels {
            if let Ok(mut world) = crate::level_file::read(&full)
                && rename_painted(&mut world, file, renames, values)
                && let Err(why) = crate::level_file::save(&full, &world)
            {
                self.message = Some(format!(
                    "Couldn't rename tiles in {}: {why}",
                    full.display()
                ));
            }
        }
        library.rescan();
    }

    /// Undoes (`back`) or redoes a change to the open tile map; what the
    /// status bar says.
    pub(super) fn step_tile_map(&mut self, back: bool) -> String {
        let Some(page) = &mut self.tile_map_page else {
            return String::new();
        };
        let done = page.step(back);
        super::steps::said(done, back, &page.name)
    }

    /// Notes a change to the open tile map: one undo step once a drag or
    /// typing ends.
    pub(super) fn keep_tile_map(&mut self, ui: &Ui, before: TileMap) {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        if page.map != before {
            page.unsaved = true;
        }
        page.steps.watch(before, &page.map, settled);
    }

    /// The left column while the tile map is in front: its pictures, a
    /// click picking one, + adding one of the project's, a right-click
    /// offering to take one away with its tiles.
    pub(super) fn tile_map_pictures(&mut self, ui: &mut Ui, area: Rect) {
        if self
            .tile_map_page
            .as_ref()
            .is_some_and(OpenTileMap::of_sheets)
        {
            self.tile_map_sheet_list(ui, area);
            return;
        }
        let choices: Vec<(String, String)> = self
            .library
            .as_ref()
            .map(|l| {
                l.pictures()
                    .filter_map(|e| {
                        Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &self.tile_map_page else {
            return;
        };
        let before = page.map.clone();
        let shown: Vec<(String, String)> = page
            .map
            .pictures
            .iter()
            .map(|id| {
                let name = choices
                    .iter()
                    .find(|(k, _)| k == id)
                    .map_or_else(|| "A missing picture".to_string(), |(_, n)| n.clone());
                (id.clone(), name)
            })
            .collect();
        let (head, plus) = crate::ui::frame::column_head_plus(
            ui,
            area,
            "Pictures",
            &shown.len().to_string(),
            "Add a picture",
        );
        let mut added = None;
        egui::Popup::menu(&plus).show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            let mut any = false;
            for (id, name) in &choices {
                // Greyed, not hidden, once it's added: the menu keeps its rows.
                let has = shown.iter().any(|(k, _)| k == id);
                let row = ui
                    .add_enabled_ui(!has, |ui| widgets::menu_row(ui, name, ""))
                    .inner;
                if row.clicked() {
                    added = Some(id.clone());
                }
                any = true;
            }
            if !any {
                widgets::sentence(ui, "The project has no pictures yet: import one first.");
            }
        });
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let picked = page.picture;
        let mut pick = None;
        let mut removed = None;
        for (n, (_, name)) in shown.iter().enumerate() {
            let (_, response) = crate::ui::frame::list_row(
                &mut inside,
                Some((
                    super::library_panel::kind_icon(Kind::Picture),
                    colour::KIND_PICTURE,
                )),
                name,
                "",
                0,
                n == picked,
            );
            if response.clicked() {
                pick = Some(n);
            }
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Take it off, with its tiles", "").clicked() {
                    removed = Some(n);
                    ui.close();
                }
            });
        }
        if shown.is_empty() {
            inside.add_space(size::GAP);
            widgets::sentence(
                &mut inside,
                "+ adds a picture from the project, to cut tiles from.",
            );
        }
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        if let Some(id) = added {
            if page.map.picture.is_empty() {
                page.map.picture.clone_from(&id);
            }
            page.map.pictures.push(id);
            page.picture = page.map.pictures.len() - 1;
        }
        if let Some(n) = pick {
            page.picture = n;
        }
        if let Some(n) = removed
            && n < page.map.pictures.len()
        {
            let id = page.map.pictures.remove(n);
            let kept: Vec<Tile> = page
                .map
                .tiles
                .iter()
                .filter(|t| t.picture != id)
                .cloned()
                .collect();
            page.map.tiles = Arc::new(kept);
            if page.map.picture == id {
                page.map.picture = page.map.pictures.first().cloned().unwrap_or_default();
            }
            page.picture = page.picture.min(page.map.pictures.len().saturating_sub(1));
            page.tile = None;
        }
        self.keep_tile_map(ui, before);
    }

    /// The middle while the tile map is in front: the picked picture cut
    /// by the cell size, its tiles tinted and the picked one outlined.
    /// Dragging over cells adds them as tiles; a click on a tile picks it.
    pub(super) fn tile_map_centre(&mut self, ui: &mut Ui, view: Rect) {
        if self
            .tile_map_page
            .as_ref()
            .is_some_and(OpenTileMap::of_sheets)
        {
            self.tile_map_sheets_centre(ui, view);
            return;
        }
        ui.painter().rect_filled(view, 0.0, colour::VIEWPORT);
        let Some(page) = &self.tile_map_page else {
            return;
        };
        let Some(id) = page.map.pictures.get(page.picture).cloned() else {
            ui.put(
                view.shrink(size::GAP * 4.0),
                egui::Label::new(
                    egui::RichText::new("Add a picture with the + over Pictures, then drag over its cells to make them tiles.")
                        .color(colour::TEXT_META),
                ),
            );
            return;
        };
        let stem = self
            .library
            .as_ref()
            .and_then(|l| l.get(&AssetId::parse(&id)?))
            .map(|e| e.stem().to_string())
            .unwrap_or_default();
        let Some((texture, [w, h])) =
            AssetId::parse(&id).and_then(|key| self.full_texture(ui.ctx(), &key))
        else {
            ui.put(
                view.shrink(size::GAP * 4.0),
                egui::Label::new("This picture is missing from the project."),
            );
            return;
        };
        if self
            .tile_map_page
            .as_ref()
            .and_then(|p| p.outline)
            .is_some()
        {
            self.outline_centre(ui, view);
            return;
        }
        // Clicked in, the picture has the Delete key: it removes the
        // picked tile, as its menu's Remove the tile does.
        self.claim_keys(ui, view, super::KeysOn::Tiles);
        let delete_tile = self.delete_key_on(ui, super::KeysOn::Tiles);
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        let before = page.map.clone();
        let cell = [page.map.cell[0].max(1), page.map.cell[1].max(1)];
        // The picture at the largest whole zoom that fits, in the middle.
        let room = view.shrink(size::GAP * 6.0);
        let zoom = ((room.width() / w as f32).min(room.height() / h as f32))
            .floor()
            .max(1.0);
        let shown = Rect::from_center_size(view.center(), vec2(w as f32 * zoom, h as f32 * zoom));
        let painter = ui.painter_at(view);
        painter.image(
            texture,
            shown,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        let across = w / cell[0];
        let down = h / cell[1];
        let cell_rect = |x: u32, y: u32| {
            Rect::from_min_size(
                shown.min + vec2((x * cell[0]) as f32 * zoom, (y * cell[1]) as f32 * zoom),
                vec2(cell[0] as f32 * zoom, cell[1] as f32 * zoom),
            )
        };
        let grid = egui::Stroke::new(1.0, egui::Color32::from_black_alpha(110));
        for x in 0..=across {
            let at = shown.left() + (x * cell[0]) as f32 * zoom;
            painter.vline(
                at,
                shown.top()..=shown.top() + (down * cell[1]) as f32 * zoom,
                grid,
            );
        }
        for y in 0..=down {
            let at = shown.top() + (y * cell[1]) as f32 * zoom;
            painter.hline(
                shown.left()..=shown.left() + (across * cell[0]) as f32 * zoom,
                at,
                grid,
            );
        }
        for (n, tile) in page
            .map
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.picture == id)
        {
            let rect = cell_rect(tile.at[0], tile.at[1]);
            painter.rect_filled(rect, 0.0, colour::ACCENT.gamma_multiply(0.22));
            if page.tile == Some(n) {
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(2.0, colour::ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let response = ui.interact(
            shown,
            ui.id().with("tile map picture"),
            Sense::click_and_drag(),
        );
        let cell_under = |p: egui::Pos2| {
            let x = ((p.x - shown.left()) / zoom / cell[0] as f32).floor();
            let y = ((p.y - shown.top()) / zoom / cell[1] as f32).floor();
            (x >= 0.0 && y >= 0.0 && (x as u32) < across && (y as u32) < down)
                .then_some([x as u32, y as u32])
        };
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if response.drag_started()
            || response.is_pointer_button_down_on() && page.dragged_from.is_none()
        {
            page.dragged_from = pointer.and_then(cell_under);
        }
        if let (Some(from), Some(now)) = (page.dragged_from, pointer.and_then(cell_under)) {
            let outline = cell_rect(from[0].min(now[0]), from[1].min(now[1]))
                .union(cell_rect(from[0].max(now[0]), from[1].max(now[1])));
            painter.rect_stroke(
                outline,
                0.0,
                egui::Stroke::new(1.5, colour::TEXT_PRIMARY),
                egui::StrokeKind::Inside,
            );
        }
        if response.drag_stopped() || response.clicked() {
            // A quick click may press and let go between two frames.
            let to = pointer.and_then(cell_under);
            if let (Some(from), Some(to)) = (page.dragged_from.or(to), to) {
                let existing = page
                    .map
                    .tiles
                    .iter()
                    .position(|t| t.picture == id && t.at == from);
                if from == to && existing.is_some() {
                    page.tile = existing;
                    page.typed = None;
                } else {
                    let added = add_cells(&mut page.map, &id, &stem, from, to);
                    page.tile = page
                        .map
                        .tiles
                        .len()
                        .checked_sub(1)
                        .filter(|_| added > 0)
                        .or(page.tile);
                    page.typed = None;
                }
            }
            page.dragged_from = None;
        }
        if !ui.input(|i| i.pointer.any_down()) {
            page.dragged_from = None;
        }
        // The right-click takes a tile away.
        let mut remove = if delete_tile { page.tile } else { None };
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            let at = ui
                .ctx()
                .input(|i| i.pointer.press_origin())
                .and_then(cell_under);
            let tile = at.and_then(|at| {
                page.map
                    .tiles
                    .iter()
                    .position(|t| t.picture == id && t.at == at)
            });
            let row = ui
                .add_enabled_ui(tile.is_some(), |ui| {
                    widgets::menu_row(ui, "Remove the tile", "")
                })
                .inner;
            if row.clicked() {
                remove = tile;
                ui.close();
            }
        });
        if let Some(n) = remove {
            let mut kept = page.map.tiles.to_vec();
            kept.remove(n);
            page.map.tiles = Arc::new(kept);
            page.tile = None;
        }
        let words = format!(
            "{stem} · {w} × {h} px · drag over cells to add them as tiles, a click picks one"
        );
        painter.text(
            pos2(
                view.left() + size::GAP * 2.0,
                view.bottom() - size::GAP * 2.0,
            ),
            egui::Align2::LEFT_BOTTOM,
            words,
            text::small(),
            colour::TEXT_META,
        );
        self.keep_tile_map(ui, before);
    }

    /// Properties while the tile map is in front: its name and the size of
    /// its cells.
    pub(super) fn tile_map_properties(&mut self, ui: &mut Ui, area: Rect) {
        if self
            .tile_map_page
            .as_ref()
            .is_some_and(OpenTileMap::of_sheets)
        {
            self.tile_map_sheets_properties(ui, area);
            return;
        }
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let modules: Vec<String> = self
            .code
            .last
            .as_ref()
            .map(|c| c.modules.iter().map(|m| m.name.clone()).collect())
            .unwrap_or_default();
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
                "Each tile's size, in its picture's pixels. Rename the map in the Library.",
            );
        });
        cell_values_card(&mut side, page);
        code_card(&mut side, page, &modules);
        self.keep_tile_map(ui, before);
    }

    /// The bottom panel's Tile map tab, in the Library's place while the
    /// tile map is in front: its tiles, a click picking one, and the picked
    /// tile's settings.
    pub(super) fn tile_map_tiles_panel(&mut self, ui: &mut Ui, area: Rect) {
        if self
            .tile_map_page
            .as_ref()
            .is_some_and(OpenTileMap::of_sheets)
        {
            self.tile_map_sheets_tiles(ui, area);
            return;
        }
        let Some(page) = &self.tile_map_page else {
            return;
        };
        let pictures = page.map.pictures.clone();
        let mut textures = std::collections::HashMap::new();
        for id in &pictures {
            if let Some(found) =
                AssetId::parse(id).and_then(|key| self.full_texture(ui.ctx(), &key))
            {
                textures.insert(id.clone(), found);
            }
        }
        let names: std::collections::HashMap<String, String> = self
            .library
            .as_ref()
            .map(|l| {
                pictures
                    .iter()
                    .filter_map(|id| {
                        Some((id.clone(), l.get(&AssetId::parse(id)?)?.stem().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let tags: Vec<String> = self
            .project
            .as_ref()
            .map(|p| p.file.tags.clone())
            .unwrap_or_default();
        let Some(page) = &mut self.tile_map_page else {
            return;
        };
        let before = page.map.clone();
        let settings_w = 360.0_f32.min(area.width() / 2.0);
        let list = Rect::from_min_max(area.min, pos2(area.right() - settings_w, area.bottom()));
        let settings = Rect::from_min_max(pos2(list.right(), area.top()), area.max);
        ui.painter().vline(
            list.right(),
            area.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(size::GAP * 1.5)));
        left.set_clip_rect(list);
        egui::ScrollArea::vertical()
            .id_salt("tile map tiles")
            .auto_shrink([false, false])
            .show(&mut left, |ui| {
                ui.horizontal(|ui| {
                    widgets::label(ui, "Tiles", text::card_name(), colour::TEXT_EMPHASIS);
                    widgets::label(
                        ui,
                        &page.map.tiles.len().to_string(),
                        text::small(),
                        colour::TEXT_META,
                    );
                });
                if page.map.tiles.is_empty() {
                    widgets::sentence(
                        ui,
                        "None yet: drag over a picture's cells in the middle to add them.",
                    );
                }
                for id in &pictures {
                    let of: Vec<(usize, &Tile)> = page
                        .map
                        .tiles
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| &t.picture == id)
                        .collect();
                    if of.is_empty() {
                        continue;
                    }
                    widgets::label(
                        ui,
                        names.get(id).map_or("A missing picture", String::as_str),
                        text::small(),
                        colour::TEXT_META,
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(size::GAP / 2.0, size::GAP / 2.0);
                        for (n, tile) in of {
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(size::PALETTE_TILE, size::PALETTE_TILE),
                                Sense::click(),
                            );
                            widgets::tile_back(ui, rect, page.tile == Some(n), response.hovered());
                            if let Some((texture, size)) = textures.get(id) {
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
                                page.typed = None;
                            }
                        }
                    });
                }
            });
        let mut outer =
            ui.new_child(egui::UiBuilder::new().max_rect(settings.shrink(size::GAP * 1.5)));
        outer.set_clip_rect(settings);
        egui::ScrollArea::vertical()
            .id_salt("tile settings")
            .auto_shrink([false, false])
            .show(&mut outer, |right| {
                tile_settings(right, page, &names, &tags, false)
            });
        self.trace_asked_outline();
        self.keep_tile_map(ui, before);
    }
}

impl Editor {
    /// The entity picked alone in the level, while stopped, when it shows a
    /// tile map whose file has tiles: its tiles take the Library's place.
    pub(super) fn tile_map_picked(&self) -> Option<game::world::EntityId> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let map = self.world.get(*id)?.tiles.as_deref()?;
        (!map.tiles.is_empty()).then_some(*id)
    }

    /// The tile map picked alone in the level, while stopped: where it
    /// stands and its cells' size in units, for its grid in the view.
    pub(super) fn tile_grid(&self) -> Option<(game::world::Transform, [f32; 2])> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let map = self.world.get(*id)?.tiles.as_deref()?;
        let per_unit = self.pixels.per_unit.max(f32::EPSILON);
        let seen = self.world.world_transform(*id)?;
        Some((
            seen,
            [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit],
        ))
    }

    /// The bottom panel's Tile map tab while a level's tile map is picked:
    /// its tiles, a click (or a drag over several) choosing what to paint
    /// with, and the chosen tile's settings, changed on the map's page.
    pub(super) fn level_tiles_panel(&mut self, ui: &mut Ui, area: Rect, id: game::world::EntityId) {
        let Some(map) = self.world.get(id).and_then(|e| e.tiles.clone()) else {
            return;
        };
        let mut pictures: Vec<String> = Vec::new();
        for tile in map.tiles.iter() {
            if !pictures.contains(&tile.picture) {
                pictures.push(tile.picture.clone());
            }
        }
        let mut textures = std::collections::HashMap::new();
        for picture in &pictures {
            if let Some(found) =
                AssetId::parse(picture).and_then(|key| self.full_texture(ui.ctx(), &key))
            {
                textures.insert(picture.clone(), found);
            }
        }
        let (names, file): (
            std::collections::HashMap<String, String>,
            Option<(String, String)>,
        ) = match &self.library {
            Some(l) => (
                pictures
                    .iter()
                    .filter_map(|p| {
                        Some((p.clone(), l.get(&AssetId::parse(p)?)?.stem().to_string()))
                    })
                    .collect(),
                AssetId::parse(&map.file)
                    .and_then(|k| l.get(&k))
                    .map(|e| (e.path.clone(), e.stem().to_string())),
            ),
            None => (std::collections::HashMap::new(), None),
        };
        // An Asset's other cells are never painted with by hand.
        let paintable = |t: &&Tile| t.asset.as_ref().is_none_or(|a| a.at == [0, 0]);
        if !map
            .tiles
            .iter()
            .filter(paintable)
            .any(|t| self.painting.with.as_deref() == Some(t.name.as_str()))
        {
            self.painting.with = map.tiles.iter().find(paintable).map(|t| t.name.clone());
        }
        let settings_w = 360.0_f32.min(area.width() / 2.0);
        let list = Rect::from_min_max(area.min, pos2(area.right() - settings_w, area.bottom()));
        let settings = Rect::from_min_max(pos2(list.right(), area.top()), area.max);
        ui.painter().vline(
            list.right(),
            area.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(size::GAP * 1.5)));
        left.set_clip_rect(list);
        let mut chosen = None;
        let mut mode = self.painting.values;
        let mut value = self.painting.value.clone();
        let with = self.painting.with.clone();
        let mut random = self.painting.random;
        let mut mix = self.painting.mix.clone();
        egui::ScrollArea::vertical()
            .id_salt("level tiles")
            .auto_shrink([false, false])
            .show(&mut left, |ui| {
                widgets::segmented(
                    ui,
                    "paint tiles or values",
                    &mut mode,
                    &[(false, "Tiles"), (true, "Values")],
                );
                ui.add_space(size::GAP);
                if mode {
                    values_to_paint(ui, &map, &mut value);
                    return;
                }
                widgets::segmented(
                    ui,
                    "paint one tile or a random mix",
                    &mut random,
                    &[(false, "One tile"), (true, "Random mix")],
                );
                ui.add_space(size::GAP);
                ui.horizontal(|ui| {
                    widgets::label(ui, "Tiles", text::card_name(), colour::TEXT_EMPHASIS);
                    let said = if random {
                        match mix.len() {
                            0 => "click tiles to add them to the mix".to_string(),
                            n => format!("painting with a mix of {n}"),
                        }
                    } else {
                        format!("painting with {}", with.as_deref().unwrap_or("nothing"))
                    };
                    widgets::label(ui, &said, text::small(), colour::TEXT_META);
                });
                if random {
                    mix_rows(ui, &mut mix);
                }
                for picture in &pictures {
                    widgets::label(
                        ui,
                        names
                            .get(picture)
                            .map_or("A missing picture", String::as_str),
                        text::small(),
                        colour::TEXT_META,
                    );
                    // Cells, then Assets (pieces covering several cells,
                    // shown by their first cell's tile alone).
                    let of_picture = |assets: bool| {
                        map.tiles
                            .iter()
                            .filter(move |t| &t.picture == picture)
                            .filter(move |t| match &t.asset {
                                None => !assets,
                                Some(a) => assets && a.at == [0, 0],
                            })
                    };
                    for (assets, title) in [(false, "Cells"), (true, "Assets")] {
                        if of_picture(assets).next().is_none() {
                            continue;
                        }
                        widgets::label(ui, title, text::small(), colour::TEXT_FAINT);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(size::GAP / 2.0, size::GAP / 2.0);
                            for tile in of_picture(assets) {
                                let side = if assets {
                                    size::PALETTE_TILE * 1.5
                                } else {
                                    size::PALETTE_TILE
                                };
                                let (rect, response) =
                                    ui.allocate_exact_size(vec2(side, side), Sense::click());
                                let on = if random {
                                    mix.iter().any(|(n, _)| *n == tile.name)
                                } else {
                                    with.as_deref() == Some(tile.name.as_str())
                                };
                                widgets::tile_back(ui, rect, on, response.hovered());
                                if let Some((texture, size)) = textures.get(picture) {
                                    widgets::paint_piece(
                                        ui,
                                        rect.shrink(2.0),
                                        *texture,
                                        *size,
                                        map.part_of(tile),
                                        !assets,
                                        false,
                                    );
                                }
                                if response.on_hover_text(&tile.name).clicked() {
                                    // In a random mix, a click adds the tile
                                    // to it or takes it out.
                                    if random {
                                        match mix.iter().position(|(n, _)| *n == tile.name) {
                                            Some(k) => {
                                                mix.remove(k);
                                            }
                                            None => mix.push((tile.name.clone(), 1)),
                                        }
                                    } else {
                                        chosen = Some(tile.name.clone());
                                    }
                                }
                            }
                        });
                    }
                }
            });
        if random != self.painting.random || mix != self.painting.mix {
            self.painting.random = random;
            self.painting.mix = mix;
            // The tools paint once they have something: the mix's first.
            if random && let Some((first, _)) = self.painting.mix.first() {
                self.painting.with = Some(first.clone());
                if self.painting.tool.is_none()
                    || self.painting.tool == Some(super::tile_paint::PaintTool::Pick)
                {
                    self.painting.tool = Some(super::tile_paint::PaintTool::Brush);
                }
            }
        }
        if mode != self.painting.values || value != self.painting.value {
            self.painting.values = mode;
            self.painting.value = value;
            if self.painting.tool.is_none() {
                self.painting.tool = Some(super::tile_paint::PaintTool::Brush);
            }
        }
        if let Some(name) = chosen {
            self.painting.with = Some(name);
            if self.painting.tool.is_none()
                || self.painting.tool == Some(super::tile_paint::PaintTool::Pick)
            {
                self.painting.tool = Some(super::tile_paint::PaintTool::Brush);
            }
        }
        let mut right =
            ui.new_child(egui::UiBuilder::new().max_rect(settings.shrink(size::GAP * 1.5)));
        right.set_clip_rect(settings);
        widgets::label(
            &mut right,
            "Tile settings",
            text::card_name(),
            colour::TEXT_EMPHASIS,
        );
        if let Some(tile) = self
            .painting
            .with
            .as_deref()
            .and_then(|n| map.tile(n))
            .cloned()
        {
            fields::row(&mut right, "Name", |ui| {
                widgets::label(ui, &tile.name, text::row(), colour::TEXT_PRIMARY);
            });
            fields::row(&mut right, "From", |ui| {
                let from = names
                    .get(&tile.picture)
                    .map_or("A missing picture", String::as_str);
                widgets::label(
                    ui,
                    &format!("{from}, cell {}, {}", tile.at[0], tile.at[1]),
                    text::row(),
                    colour::TEXT_PRIMARY,
                );
            });
            fields::row(&mut right, "Solid", |ui| {
                let words = if tile.solid {
                    "Yes: it blocks"
                } else {
                    "No: walked over"
                };
                widgets::label(ui, words, text::row(), colour::TEXT_PRIMARY);
            });
            fields::row(&mut right, "Tag", |ui| {
                let words = if tile.tag.is_empty() {
                    "None"
                } else {
                    tile.tag.as_str()
                };
                widgets::label(ui, words, text::row(), colour::TEXT_PRIMARY);
            });
        }
        widgets::sentence(
            &mut right,
            "A tile is changed on its tile map's page, everywhere it's painted at once.",
        );
        if let Some((path, stem)) = file
            && right.link(format!("Open {stem}")).clicked()
        {
            self.open_tile_map(&path);
        }
    }
}

/// Properties' Code card: the game code's modules put on every entity
/// showing the map as the game starts, + offering the game's modules
/// (greyed once on it), each taken off with its bin.
pub(super) fn code_card(ui: &mut Ui, page: &mut OpenTileMap, modules: &[String]) {
    let mut code = page.map.code.clone();
    let mut changed = false;
    fields::card(ui, "Code", |ui| {
        if code.is_empty() {
            widgets::sentence(
                ui,
                "Game code put on every entity showing this tile map as the game starts: a farm's crops growing, once for every field.",
            );
        }
        let mut remove = None;
        for (n, module) in code.iter().enumerate() {
            ui.horizontal(|ui| {
                widgets::label(ui, module, text::row(), colour::TEXT_PRIMARY);
                if !modules.contains(module) {
                    widgets::label(ui, "missing from the code", text::small(), colour::ERROR);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if fields::icon_button(ui, Icon::Trash, &format!("Take {module} off")).clicked()
                    {
                        remove = Some(n);
                    }
                });
            });
        }
        if let Some(n) = remove {
            code.remove(n);
            changed = true;
        }
        let add = widgets::dashed_button(ui, "+ Code");
        egui::Popup::menu(&add).show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if modules.is_empty() {
                widgets::sentence(
                    ui,
                    "The game's code has no modules yet: write one in a .cas file.",
                );
            }
            for module in modules {
                let has = code.contains(module);
                let row = ui
                    .add_enabled_ui(!has, |ui| widgets::menu_row(ui, module, ""))
                    .inner;
                if row.clicked() {
                    code.push(module.clone());
                    changed = true;
                    ui.close();
                }
            }
        });
    });
    if changed {
        page.map.code = code;
    }
}

/// The Tile map tab's settings for the picked tile on its page: its name,
/// renamed in place, where it's from, Solid, its Tag and its joining.
pub(super) fn tile_settings(
    right: &mut Ui,
    page: &mut OpenTileMap,
    names: &std::collections::HashMap<String, String>,
    tags: &[String],
    in_sheet: bool,
) {
    // A sprite sheet's card has its own title, and names its pieces
    // itself.
    if !in_sheet {
        widgets::label(
            right,
            "Tile settings",
            text::card_name(),
            colour::TEXT_EMPHASIS,
        );
    }
    let Some(n) = page.tile.filter(|n| *n < page.map.tiles.len()) else {
        widgets::sentence(right, "Pick a tile to see its settings.");
        return;
    };
    let current = page.map.tiles[n].name.clone();
    let (mut typed, mut why) = page.typed.take().unwrap_or_else(|| (current.clone(), None));
    let done = !in_sheet
        && fields::row(right, "Name", |ui| {
            let field = fields::text_box(ui, "Tile's name", &mut typed, "Grass1", f32::INFINITY);
            if field.changed() {
                why = None;
            }
            field.lost_focus()
        });
    if let Some(why) = &why {
        fields::tip_line_in(right, why, colour::ERROR);
    }
    let tile = page.map.tiles[n].clone();
    fields::row(right, "From", |ui| {
        let from = names
            .get(&tile.picture)
            .map_or("A missing picture", String::as_str);
        let words = match tile.part {
            Some([x, y, w, h]) => format!("{from}, x {x}, y {y} · {w} × {h} px"),
            None => format!("{from}, cell {}, {}", tile.at[0], tile.at[1]),
        };
        widgets::label(ui, &words, text::row(), colour::TEXT_PRIMARY);
    });
    fields::tip_line(right, "Game code paints it as Tile.<name>.");
    let mut solid = tile.solid;
    // A sheet's pieces collide as its Collision mode sets them.
    if in_sheet {
        fields::tip_line(
            right,
            "Its collision is set in Collision mode: the blue Collision toggle over the picture.",
        );
    } else {
        right.horizontal(|ui| {
            ui.add_space(size::FIELD_LABEL_W + size::GAP);
            fields::checkbox_row(ui, "Solid", &mut solid);
        });
        fields::tip_line(
            right,
            if solid {
                "Blocks, where its map has a collider of its tiles."
            } else {
                "Walked over: a floor."
            },
        );
    }
    let mut choices: Vec<&str> = vec!["None"];
    choices.extend(tags.iter().map(String::as_str));
    let mut chosen = tags
        .iter()
        .position(|t| *t == tile.tag)
        .map_or(0, |n| n + 1);
    let tagged = fields::row(right, "Tag", |ui| {
        fields::dropdown(ui, "Tile's tag", &mut chosen, &choices, f32::INFINITY)
    });
    if tags.is_empty() {
        fields::tip_line(right, "Make tags in File › Project settings › Tags.");
    } else {
        fields::tip_line(
            right,
            "Game code asks a cell: entity.tileHasTag(cell, Tag.<name>).",
        );
    }
    if solid != tile.solid || tagged {
        let mut kept = page.map.tiles.to_vec();
        kept[n].solid = solid;
        kept[n].tag = chosen
            .checked_sub(1)
            .and_then(|t| tags.get(t))
            .cloned()
            .unwrap_or_default();
        page.map.tiles = Arc::new(kept);
    }
    joining_settings(right, page, n);
    animation_settings(right, page, n);
    // A sheet's pieces are mixed at random when a map is painted (the
    // level's Tile map tab, Random mix), not set up on the sheet.
    if !in_sheet {
        random_settings(right, page, n);
        collision_settings(right, page, n);
    }
    if done && typed != current {
        let taken = page.map.tile(&typed).is_some();
        let trouble = piece_names::name_trouble(&typed, std::iter::empty())
            .map(|t| t.replace("A piece", "A tile"));
        match trouble {
            Some(trouble) => why = Some(trouble),
            None if taken => {
                why = Some(format!(
                    "Another tile is called {typed}: give it a name of its own"
                ))
            }
            None => {
                let mut kept = page.map.tiles.to_vec();
                kept[n].name.clone_from(&typed);
                // Frames naming it follow.
                for other in &mut kept {
                    for frame in &mut other.frames {
                        if *frame == current {
                            frame.clone_from(&typed);
                        }
                    }
                    for look in &mut other.random {
                        if look.tile == current {
                            look.tile.clone_from(&typed);
                        }
                    }
                }
                page.map.tiles = Arc::new(kept);
                // A chain of renames keeps naming the first name.
                let first = page
                    .renames
                    .iter()
                    .find(|(_, now)| **now == current)
                    .map(|(was, _)| was.clone())
                    .unwrap_or(current.clone());
                page.renames.insert(first, typed.clone());
                why = None;
            }
        }
    }
    if !done || why.is_some() {
        page.typed = Some((typed, why));
    }
}

/// A random mix's tiles, each with how often it's picked (a number from 1
/// to 100, against the others') and a × taking it out.
fn mix_rows(ui: &mut Ui, mix: &mut Vec<(String, u32)>) {
    let mut gone = None;
    for (k, (name, weight)) in mix.iter_mut().enumerate() {
        fields::row(ui, name, |ui| {
            let width = fields::share_of(ui, 2);
            let number = Number::whole(1.0, f64::from(super::tile_paint::MOST_MIX_WEIGHT));
            fields::number_box(ui, "How often", weight, &number, width);
            if fields::icon_button(ui, crate::ui::icons::Icon::Close, "Take it out of the mix")
                .clicked()
            {
                gone = Some(k);
            }
        });
    }
    if let Some(k) = gone {
        mix.remove(k);
    }
    if mix.len() >= 2 {
        let total: u32 = mix.iter().map(|(_, w)| (*w).max(1)).sum();
        let shares: Vec<String> = mix
            .iter()
            .map(|(n, w)| format!("{n} {}%", ((*w).max(1) * 100 + total / 2) / total))
            .collect();
        fields::tip_line(
            ui,
            &format!("Each cell painted gets one: {}.", shares.join(", ")),
        );
    }
}

/// The picked tile's animation: the tiles it shows after itself, one
/// after another (+ Frame adds one of the map's tiles, the bin takes one
/// away), and how many a second.
fn animation_settings(ui: &mut Ui, page: &mut OpenTileMap, n: usize) {
    let Some(tile) = page.map.tiles.get(n).cloned() else {
        return;
    };
    let mut frames = tile.frames.clone();
    let mut speed = tile.speed;
    let mut remove = None;
    widgets::label(ui, "Animation", text::row(), colour::TEXT_LABEL);
    for (k, frame) in frames.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_space(size::FIELD_LABEL_W + size::GAP);
            widgets::label(
                ui,
                &format!("{}. {frame}", k + 2),
                text::row(),
                colour::TEXT_PRIMARY,
            );
            if fields::icon_button(ui, Icon::Trash, &format!("Take frame {} away", k + 2)).clicked()
            {
                remove = Some(k);
            }
        });
    }
    if let Some(k) = remove {
        frames.remove(k);
    }
    let add = ui
        .horizontal(|ui| {
            ui.add_space(size::FIELD_LABEL_W + size::GAP);
            widgets::dashed_button(ui, "+ Frame")
        })
        .inner;
    egui::Popup::menu(&add).show(|ui| {
        ui.set_width(size::FILE_MENU_W);
        for other in page.map.tiles.iter() {
            if widgets::menu_row(ui, &other.name, "").clicked() {
                frames.push(other.name.clone());
                ui.close();
            }
        }
    });
    if frames.is_empty() {
        fields::tip_line(
            ui,
            "Still. Frames are other tiles of the map, shown after it in turn: water, flowers.",
        );
    } else {
        fields::row(ui, "Speed", |ui| {
            let number = Number {
                range: 0.1..=60.0,
                decimals: 1,
                unit: " a second",
                ..Number::default()
            };
            fields::number_box(ui, "Frames a second", &mut speed, &number, f32::INFINITY);
        });
        fields::tip_line(
            ui,
            "It plays as the game runs; game code's tileAt still names this tile.",
        );
    }
    if frames != tile.frames || speed != tile.speed {
        let mut kept = page.map.tiles.to_vec();
        kept[n].frames = frames;
        kept[n].speed = speed;
        page.map.tiles = Arc::new(kept);
    }
}

/// The picked tile's random looks: other tiles of the map a cell painted
/// with it may show instead, each with how often (+ Look adds one, the bin
/// takes one away), and how often it shows itself.
fn random_settings(ui: &mut Ui, page: &mut OpenTileMap, n: usize) {
    use game::tiles::{MOST_WEIGHT, RandomLook};
    let Some(tile) = page.map.tiles.get(n).cloned() else {
        return;
    };
    let mut random = tile.random.clone();
    let mut own = tile.weight as f32;
    let mut remove = None;
    let weight_box = |ui: &mut Ui, id: &str, weight: &mut f32| {
        let number = Number {
            range: 1.0..=f64::from(MOST_WEIGHT),
            decimals: 0,
            unit: " ×",
            ..Number::default()
        };
        fields::number_box(ui, id, weight, &number, size::SLIDER_NUMBER_W);
    };
    widgets::label(ui, "Random looks", text::row(), colour::TEXT_LABEL);
    let mut weights: Vec<f32> = random.iter().map(|r| r.weight as f32).collect();
    for (k, look) in random.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_space(size::FIELD_LABEL_W + size::GAP);
            widgets::label(ui, &look.tile, text::row(), colour::TEXT_PRIMARY);
            weight_box(
                ui,
                &format!("How often {} shows", look.tile),
                &mut weights[k],
            );
            if fields::icon_button(ui, Icon::Trash, &format!("Take {} away", look.tile)).clicked() {
                remove = Some(k);
            }
        });
    }
    for (look, weight) in random.iter_mut().zip(&weights) {
        look.weight = weight.round().clamp(1.0, MOST_WEIGHT as f32) as u32;
    }
    if let Some(k) = remove {
        random.remove(k);
    }
    let add = ui
        .horizontal(|ui| {
            ui.add_space(size::FIELD_LABEL_W + size::GAP);
            widgets::dashed_button(ui, "+ Look")
        })
        .inner;
    egui::Popup::menu(&add).show(|ui| {
        ui.set_width(size::FILE_MENU_W);
        for other in page.map.tiles.iter() {
            let taken = other.name == tile.name || random.iter().any(|r| r.tile == other.name);
            let row = ui.add_enabled_ui(!taken, |ui| widgets::menu_row(ui, &other.name, ""));
            if row.inner.clicked() {
                random.push(RandomLook {
                    tile: other.name.clone(),
                    weight: 1,
                });
                ui.close();
            }
        }
    });
    if random.is_empty() {
        fields::tip_line(
            ui,
            "Always itself. Random looks are other tiles of the map a cell may show instead: grass with flowers.",
        );
    } else {
        fields::row(ui, "Itself", |ui| {
            weight_box(ui, "How often the tile shows itself", &mut own);
        });
        fields::tip_line(
            ui,
            "Each cell picks by its place, so the map looks the same every time; game code's tileAt still names this tile.",
        );
    }
    let own = own.round().clamp(1.0, MOST_WEIGHT as f32) as u32;
    if random != tile.random || own != tile.weight {
        let mut kept = page.map.tiles.to_vec();
        kept[n].random = random;
        kept[n].weight = own;
        page.map.tiles = Arc::new(kept);
    }
}

/// The picked tile's shape for collisions: its whole cell, or an outline
/// traced from its picture and changed point by point in the middle.
pub(super) fn collision_settings(ui: &mut Ui, page: &mut OpenTileMap, n: usize) {
    let Some(tile) = page.map.tiles.get(n).cloned() else {
        return;
    };
    widgets::label(ui, "Collision", text::row(), colour::TEXT_LABEL);
    let editing = page.outline.is_some_and(|e| e.tile == n);
    let has = tile.outline.len() >= 3;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(size::FIELD_LABEL_W + size::GAP);
        if widgets::dashed_button(ui, "Create collision")
            .on_hover_text("Drag a box over the tile in the middle; then add and move its points")
            .clicked()
        {
            page.outline = Some(OutlineEdit {
                tile: n,
                picked: None,
                dragging: None,
                boxing: true,
                boxed_from: None,
            });
        }
        if widgets::dashed_button(
            ui,
            if has {
                "Trace again"
            } else {
                "Trace from picture"
            },
        )
        .clicked()
        {
            page.trace_asked = vec![n];
        }
        if has {
            let label = if editing { "Done" } else { "Change points" };
            if widgets::dashed_button(ui, label).clicked() {
                page.outline = (!editing).then_some(OutlineEdit {
                    tile: n,
                    picked: None,
                    dragging: None,
                    boxing: false,
                    boxed_from: None,
                });
            }
            if widgets::dashed_button(ui, "Whole cell").clicked() {
                let mut kept = page.map.tiles.to_vec();
                kept[n].outline.clear();
                page.map.tiles = Arc::new(kept);
                page.outline = None;
            }
        }
    });
    fields::tip_line(
        ui,
        match (has, tile.solid) {
            (_, false) => "Not solid: walked over, whatever its shape.",
            _ if editing && page.outline.is_some_and(|e| e.boxing) => {
                "Drag a box over the tile in the middle: its corners become the shape's points."
            }
            (false, true) => {
                "Blocks its whole cell. Create collision drags a box to shape from; Trace from picture follows its pixels."
            }
            (true, true) if editing => {
                "Drag a point to move it, click an edge to add one, Delete takes the picked one away, Esc is done."
            }
            (true, true) => "Its body blocks; its slopes and tops are walked on, from above.",
        },
    );
}

/// Where a tile's outline is drawn in the middle: the cell, as big as fits.
fn outline_view(view: Rect, cell: [u32; 2]) -> (Rect, f32) {
    let room = view.shrink(size::GAP * 8.0);
    let zoom = (room.width() / cell[0] as f32)
        .min(room.height() / cell[1] as f32)
        .floor()
        .max(1.0);
    (
        Rect::from_center_size(
            view.center(),
            vec2(cell[0] as f32 * zoom, cell[1] as f32 * zoom),
        ),
        zoom,
    )
}

/// How near the pointer must be to a point or an edge of an outline, in
/// screen points, to take it.
const OUTLINE_REACH: f32 = 8.0;

impl Editor {
    /// Traces the outline of the tile asked for from its picture's seen
    /// pixels, saying so when there's nothing to trace.
    pub(super) fn trace_asked_outline(&mut self) {
        let Some(n) = self.tiles_editing_mut().and_then(|p| p.trace_asked.pop()) else {
            return;
        };
        let Some(page) = self.tiles_editing() else {
            return;
        };
        let Some(tile) = page.map.tiles.get(n).cloned() else {
            return;
        };
        // Its own part of the picture: a map's cell, or a sheet's piece.
        let [x0, y0, cw, ch] = page.map.part_of(&tile);
        let cell = [cw, ch];
        let picture = self.library.as_ref().and_then(|library| {
            let entry = library.get(&AssetId::parse(&tile.picture)?)?;
            super::library_panel::read_picture(&library.full_path(entry)).ok()
        });
        let Some(picture) = picture else {
            self.message = Some(format!(
                "Couldn't trace {}: its picture can't be read",
                tile.name
            ));
            return;
        };
        let alpha: Vec<u8> = (0..cell[1])
            .flat_map(|y| (0..cell[0]).map(move |x| (x, y)))
            .map(|(x, y)| {
                picture
                    .get_pixel_checked(x0 + x, y0 + y)
                    .map_or(0, |p| p.0[3])
            })
            .collect();
        let outline = game::tiles::trace_outline(&alpha, cell);
        let said = if outline.is_empty() {
            format!(
                "{} fills its whole cell, or shows nothing: it blocks its whole cell",
                tile.name
            )
        } else {
            format!(
                "Traced {}: {} points, to change in the middle",
                tile.name,
                outline.len()
            )
        };
        self.message = Some(said);
        let Some(page) = self.tiles_editing_mut() else {
            return;
        };
        if !outline.is_empty() {
            page.outline = Some(OutlineEdit {
                tile: n,
                picked: None,
                dragging: None,
                boxing: false,
                boxed_from: None,
            });
        }
        let mut kept = page.map.tiles.to_vec();
        kept[n].outline = outline;
        page.map.tiles = Arc::new(kept);
    }

    /// The middle while a tile's outline is changed: the tile alone, as big
    /// as fits, its outline over it. A drag moves a point (onto whole
    /// pixels, inside the cell), a click on an edge adds one there, Delete
    /// takes the picked one away (never below three), Esc is done. A move
    /// that would make the outline cross itself isn't made.
    pub(super) fn outline_centre(&mut self, ui: &mut Ui, view: Rect) {
        let Some(page) = self.tiles_editing() else {
            return;
        };
        let Some(edit) = page.outline else {
            return;
        };
        let Some(tile) = page.map.tiles.get(edit.tile).cloned() else {
            if let Some(page) = self.tiles_editing_mut() {
                page.outline = None;
            }
            return;
        };
        let [_, _, cw, ch] = page.map.part_of(&tile);
        let cell = [cw.max(1), ch.max(1)];
        let texture =
            AssetId::parse(&tile.picture).and_then(|key| self.full_texture(ui.ctx(), &key));
        let Some(page) = self.tiles_editing_mut() else {
            return;
        };
        let before = page.map.clone();
        let (shown, zoom) = outline_view(view, cell);
        let painter = ui.painter_at(view);
        painter.rect_filled(shown, 0.0, colour::APP);
        if let Some((texture, [w, h])) = texture {
            let part = page.map.part_of(&tile);
            let uv = Rect::from_min_max(
                pos2(part[0] as f32 / w as f32, part[1] as f32 / h as f32),
                pos2(
                    (part[0] + part[2]) as f32 / w as f32,
                    (part[1] + part[3]) as f32 / h as f32,
                ),
            );
            painter.image(texture, shown, uv, egui::Color32::WHITE);
        }
        painter.rect_stroke(
            shown,
            0.0,
            egui::Stroke::new(1.0, egui::Color32::from_black_alpha(110)),
            egui::StrokeKind::Outside,
        );
        let to_screen = |p: [f32; 2]| shown.min + vec2(p[0] * zoom, p[1] * zoom);
        let to_pixels = |p: egui::Pos2| {
            [
                ((p.x - shown.left()) / zoom)
                    .round()
                    .clamp(0.0, cell[0] as f32),
                ((p.y - shown.top()) / zoom)
                    .round()
                    .clamp(0.0, cell[1] as f32),
            ]
        };
        let mut points = tile.outline.clone();
        let response = ui.interact(view, ui.id().with("tile outline"), Sense::click_and_drag());
        let pointer = ui.input(|i| i.pointer.interact_pos());
        // The nearest point within reach, so close points are each held.
        let near_point = |at: egui::Pos2, points: &[[f32; 2]]| {
            points
                .iter()
                .enumerate()
                .map(|(k, p)| (k, to_screen(*p).distance(at)))
                .filter(|(_, d)| *d <= OUTLINE_REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(k, _)| k)
        };
        let mut edit = edit;
        // Create collision: a box dragged out becomes the shape.
        if edit.boxing {
            if response.drag_started()
                && let Some(at) = ui.input(|i| i.pointer.press_origin())
            {
                edit.boxed_from = Some(to_pixels(at));
            }
            if let (Some(from), Some(at)) = (edit.boxed_from, pointer) {
                let to = to_pixels(at);
                let ghost = Rect::from_two_pos(to_screen(from), to_screen(to));
                painter.rect_stroke(
                    ghost,
                    0.0,
                    egui::Stroke::new(2.0, colour::ACCENT),
                    egui::StrokeKind::Middle,
                );
                if response.drag_stopped() {
                    let [x0, y0] = [from[0].min(to[0]), from[1].min(to[1])];
                    let [x1, y1] = [from[0].max(to[0]), from[1].max(to[1])];
                    if x1 > x0 && y1 > y0 {
                        points = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                    }
                    edit.boxing = false;
                    edit.boxed_from = None;
                }
            }
        } else if response.drag_started()
            && let Some(at) = pointer
        {
            edit.dragging = near_point(at, &points);
            edit.picked = edit.dragging.or(edit.picked);
        }
        if let (Some(k), Some(at)) = (edit.dragging, pointer)
            && response.dragged()
        {
            // A point goes where it's dragged, whatever's under it: a
            // shape that crosses itself is shown in red, never refused.
            points[k] = to_pixels(at);
        }
        if response.drag_stopped() {
            edit.dragging = None;
        }
        if response.clicked()
            && let Some(at) = pointer
        {
            match near_point(at, &points) {
                Some(k) => edit.picked = Some(k),
                None => {
                    // On an edge: a point there.
                    let edge = (0..points.len()).find(|&k| {
                        let [a, b] = [
                            to_screen(points[k]),
                            to_screen(points[(k + 1) % points.len()]),
                        ];
                        distance_to_piece(at, a, b) <= OUTLINE_REACH
                    });
                    match edge {
                        Some(k) if points.len() < game::tiles::MOST_OUTLINE_POINTS => {
                            points.insert(k + 1, to_pixels(at));
                            edit.picked = Some(k + 1);
                        }
                        _ => edit.picked = None,
                    }
                }
            }
        }
        let typing = ui.ctx().text_edit_focused();
        let (delete, escape) = ui.input_mut(|i| {
            (
                edit.picked.is_some()
                    && !typing
                    && i.consume_key(egui::Modifiers::NONE, egui::Key::Delete),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if delete && let Some(k) = edit.picked {
            if points.len() > 3 {
                points.remove(k);
                edit.picked = None;
            } else {
                self.message = Some(
                    "An outline keeps at least three points; Whole cell takes it away".to_string(),
                );
            }
        }
        let Some(page) = self.tiles_editing_mut() else {
            return;
        };
        // The outline, red while it crosses itself or folds back.
        let trouble = (!points.is_empty() && !outline_fits(&points, cell)).then(|| {
            let scaled: Vec<[f32; 2]> = points
                .iter()
                .map(|p| [p[0] / cell[0] as f32, p[1] / cell[1] as f32])
                .collect();
            game::zones::outline_problem(&scaled).unwrap_or_default()
        });
        let ink = if trouble.is_some() {
            colour::ERROR
        } else {
            colour::ACCENT
        };
        let screen: Vec<egui::Pos2> = points.iter().map(|p| to_screen(*p)).collect();
        painter.add(egui::Shape::closed_line(
            screen.clone(),
            egui::Stroke::new(2.0, ink),
        ));
        if let Some(why) = &trouble {
            painter.text(
                pos2(view.left() + size::GAP * 2.0, view.top() + size::GAP * 2.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "This shape doesn't work yet: {why}. Move its points until it's blue again."
                ),
                text::small(),
                colour::ERROR,
            );
        }
        for (k, at) in screen.iter().enumerate() {
            let picked = edit.picked == Some(k);
            painter.circle(
                *at,
                if picked { 5.0 } else { 4.0 },
                if picked { ink } else { colour::PANEL },
                egui::Stroke::new(1.5, ink),
            );
        }
        painter.text(
            pos2(view.left() + size::GAP * 2.0, view.bottom() - size::GAP * 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "{}'s outline · drag a point, click an edge to add one, Delete takes the picked one away, Esc is done",
                tile.name
            ),
            text::small(),
            colour::TEXT_META,
        );
        if points != tile.outline {
            let mut kept = page.map.tiles.to_vec();
            kept[edit.tile].outline = points;
            page.map.tiles = Arc::new(kept);
        }
        page.outline = (!escape).then_some(edit);
        // A sheet's pieces are kept with the sheet, each frame.
        if !self.sheet_in_front() {
            self.keep_tile_map(ui, before);
        }
    }

    /// The tiles whose settings are being changed: an open sprite sheet's
    /// pieces while it's in front, otherwise the tile map page's.
    pub(super) fn tiles_editing(&self) -> Option<&OpenTileMap> {
        if self.sheet_in_front() {
            self.sheet_page.as_ref()?.tiles.as_ref()
        } else {
            self.tile_map_page.as_ref()
        }
    }

    /// [`Editor::tiles_editing`], to change.
    pub(super) fn tiles_editing_mut(&mut self) -> Option<&mut OpenTileMap> {
        if self.sheet_in_front() {
            self.sheet_page.as_mut()?.tiles.as_mut()
        } else {
            self.tile_map_page.as_mut()
        }
    }
}

/// Whether `points`, in a tile `cell` pixels big, make an outline that
/// doesn't cross itself.
fn outline_fits(points: &[[f32; 2]], cell: [u32; 2]) -> bool {
    let scaled: Vec<[f32; 2]> = points
        .iter()
        .map(|p| [p[0] / cell[0] as f32, p[1] / cell[1] as f32])
        .collect();
    game::zones::outline_problem(&scaled).is_none()
}

/// How far `p` is from the piece from `a` to `b`, on the screen.
fn distance_to_piece(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let along = b - a;
    let long = along.length_sq();
    if long <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(along) / long).clamp(0.0, 1.0);
    p.distance(a + along * t)
}

/// The picked tile's joining: the set it joins with (or a new one named
/// after it), whether corners count in that set, and which of its
/// neighbours it joins, clicked on a little 3 by 3 grid round it.
fn joining_settings(ui: &mut Ui, page: &mut OpenTileMap, n: usize) {
    use game::tiles::{DOWN, DOWN_LEFT, DOWN_RIGHT, JoinSet, LEFT, RIGHT, UP, UP_LEFT, UP_RIGHT};
    let Some(tile) = page.map.tiles.get(n).cloned() else {
        return;
    };
    let mut sets = page.map.sets.to_vec();
    let mut joins = tile.joins.clone();
    let mut sides = tile.sides;
    let mut choices: Vec<String> = vec!["None".to_string()];
    choices.extend(sets.iter().map(|s| s.name.clone()));
    choices.push("New set".to_string());
    let words: Vec<&str> = choices.iter().map(String::as_str).collect();
    let mut chosen = sets
        .iter()
        .position(|s| s.name == joins)
        .map_or(0, |at| at + 1);
    let picked = fields::row(ui, "Joins with", |ui| {
        fields::dropdown(ui, "Set it joins with", &mut chosen, &words, f32::INFINITY)
    });
    if picked {
        if chosen == 0 {
            joins.clear();
        } else if chosen == choices.len() - 1 {
            let stem = tile
                .name
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .to_string();
            let stem = if stem.is_empty() {
                "Set".to_string()
            } else {
                stem
            };
            let name = (1..)
                .map(|k| {
                    if k == 1 {
                        stem.clone()
                    } else {
                        format!("{stem}{k}")
                    }
                })
                .find(|name| !sets.iter().any(|s| &s.name == name))
                .unwrap_or_default();
            sets.push(JoinSet {
                name: name.clone(),
                corners: false,
            });
            joins = name;
        } else {
            joins.clone_from(&choices[chosen]);
        }
    }
    if let Some(set) = sets.iter_mut().find(|s| s.name == joins) {
        ui.horizontal(|ui| {
            ui.add_space(size::FIELD_LABEL_W + size::GAP);
            fields::checkbox_row(ui, "Corners count (47 tiles)", &mut set.corners);
        });
        let corners = set.corners;
        fields::row(ui, "Joins", |ui| {
            let cell = 18.0;
            let (room, _) = ui.allocate_exact_size(vec2(cell * 3.0, cell * 3.0), Sense::hover());
            let grid = [
                [UP_LEFT, UP, UP_RIGHT],
                [LEFT, 0, RIGHT],
                [DOWN_LEFT, DOWN, DOWN_RIGHT],
            ];
            for (row, bits) in grid.iter().enumerate() {
                for (col, bit) in bits.iter().enumerate() {
                    let rect = Rect::from_min_size(
                        room.min + vec2(col as f32 * cell, row as f32 * cell),
                        vec2(cell - 2.0, cell - 2.0),
                    );
                    if *bit == 0 {
                        ui.painter().rect_filled(rect, 2.0, colour::TEXT_FAINT);
                        continue;
                    }
                    let corner = *bit >= UP_RIGHT;
                    let usable = !corner || corners;
                    let response = ui.interact(rect, ui.id().with(("joins", *bit)), Sense::click());
                    let on = sides & bit != 0 && usable;
                    let fill = if on {
                        colour::ACCENT
                    } else if usable && response.hovered() {
                        colour::PRESSED
                    } else {
                        colour::CARD_BORDER
                    };
                    ui.painter().rect_filled(rect, 2.0, fill);
                    if usable && response.clicked() {
                        sides ^= bit;
                    }
                }
            }
        });
        fields::tip_line(
            ui,
            "The sides it joins its set on. Painting any tile of the set picks, for each cell, the one whose sides match.",
        );
    }
    if joins != tile.joins || sides != tile.sides || sets != *page.map.sets {
        let mut kept = page.map.tiles.to_vec();
        kept[n].joins = joins;
        kept[n].sides = sides;
        page.map.tiles = Arc::new(kept);
        // A set no tile joins any more goes.
        sets.retain(|s| page.map.tiles.iter().any(|t| t.joins == s.name));
        page.map.sets = Arc::new(sets);
    }
}

/// The names a cell value's kind is shown by, in its dropdown's order.
const KINDS: [(game::tiles::ValueKind, &str); 3] = [
    (game::tiles::ValueKind::YesNo, "Yes or no"),
    (game::tiles::ValueKind::Number, "Number"),
    (game::tiles::ValueKind::Words, "Words"),
];

/// A name for a new cell value no other has: `Value1`, `Value2`…
pub(super) fn free_value_name(values: &[game::tiles::CellValueKind]) -> String {
    (1..)
        .map(|n| format!("Value{n}"))
        .find(|name| !values.iter().any(|v| &v.name == name))
        .unwrap_or_default()
}

/// Properties' Cell values card: the values every cell of the map keeps,
/// each renamed in place, its kind chosen, and taken away; + adds one.
pub(super) fn cell_values_card(ui: &mut Ui, page: &mut OpenTileMap) {
    let mut values = page.map.values.to_vec();
    let mut changed = false;
    let mut remove = None;
    fields::card(ui, "Cell values", |ui| {
        if values.is_empty() {
            widgets::sentence(
                ui,
                "Values each cell keeps for itself, such as Tilled or Days: painted in a level, read and set by game code, saved with the level.",
            );
        }
        for (n, value) in values.iter_mut().enumerate() {
            let typing = page.value_typed.as_ref().filter(|(at, ..)| *at == n);
            let (mut typed, mut why) = typing
                .map(|(_, t, w)| (t.clone(), w.clone()))
                .unwrap_or_else(|| (value.name.clone(), None));
            let mut kind = KINDS
                .iter()
                .position(|(k, _)| *k == value.kind)
                .unwrap_or(0);
            let names: Vec<&str> = KINDS.iter().map(|(_, w)| *w).collect();
            let done = ui
                .horizontal(|ui| {
                    let room = (ui.available_width() - size::ICON_BUTTON - 4.0 * size::GAP) / 2.0;
                    let field = fields::text_box(ui, "Value's name", &mut typed, "Tilled", room);
                    if field.changed() {
                        why = None;
                    }
                    if fields::dropdown(ui, "Value's kind", &mut kind, &names, room) {
                        value.kind = KINDS[kind].0;
                        changed = true;
                    }
                    if fields::icon_button(ui, Icon::Trash, &format!("Take {} away", value.name))
                        .clicked()
                    {
                        remove = Some(n);
                    }
                    field.lost_focus()
                })
                .inner;
            if done && typed != value.name {
                let taken = page.map.values.iter().any(|v| v.name == typed);
                match piece_names::name_trouble(&typed, std::iter::empty())
                    .map(|t| t.replace("A piece", "A value"))
                {
                    Some(trouble) => why = Some(trouble),
                    None if taken => {
                        why = Some(format!(
                            "Another value is called {typed}: give it a name of its own"
                        ));
                    }
                    None => {
                        let first = page
                            .value_renames
                            .iter()
                            .find(|(_, now)| **now == value.name)
                            .map(|(was, _)| was.clone())
                            .unwrap_or(value.name.clone());
                        page.value_renames.insert(first, typed.clone());
                        value.name.clone_from(&typed);
                        changed = true;
                        why = None;
                    }
                }
            }
            if let Some(why) = &why {
                fields::tip_line_in(ui, why, colour::ERROR);
            }
            if !done || why.is_some() {
                if typed != value.name || why.is_some() {
                    page.value_typed = Some((n, typed, why));
                } else if page.value_typed.as_ref().is_some_and(|(at, ..)| *at == n) {
                    page.value_typed = None;
                }
            } else if page.value_typed.as_ref().is_some_and(|(at, ..)| *at == n) {
                page.value_typed = None;
            }
        }
        if widgets::dashed_button(ui, "+ Value").clicked() {
            let name = free_value_name(&values);
            values.push(game::tiles::CellValueKind {
                name,
                kind: game::tiles::ValueKind::YesNo,
            });
            changed = true;
        }
    });
    if let Some(n) = remove {
        values.remove(n);
        page.value_typed = None;
        changed = true;
    }
    if changed {
        page.map.values = Arc::new(values);
    }
}

/// The Tile map tab's Values side in a level: the map's cell values, a
/// click choosing the one to paint, and what it's painted as. The right
/// button, or Erase, unsets it.
fn values_to_paint(
    ui: &mut Ui,
    map: &TileMap,
    value: &mut Option<(String, game::tiles::CellValue)>,
) {
    use game::tiles::{CellValue, ValueKind};
    if map.values.is_empty() {
        widgets::sentence(
            ui,
            "This tile map has no cell values yet: add them on its page, in Properties › Cell values.",
        );
        return;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    for kind in map.values.iter() {
        let on = value.as_ref().is_some_and(|(n, _)| *n == kind.name);
        let (_, response) =
            crate::ui::frame::list_row(ui, None, &kind.name, kind_words(kind.kind), 0, on);
        if response.clicked() && !on {
            let start = match kind.kind {
                ValueKind::YesNo => CellValue::Yes(true),
                ValueKind::Number => CellValue::Number(1.0),
                ValueKind::Words => CellValue::Words(String::new()),
            };
            *value = Some((kind.name.clone(), start));
        }
    }
    ui.spacing_mut().item_spacing.y = size::GAP / 2.0;
    ui.add_space(size::GAP);
    let Some((name, painted)) = value.as_mut().filter(|(n, _)| map.value_kind(n).is_some()) else {
        widgets::sentence(ui, "Pick a value to paint onto cells with the paint tools.");
        return;
    };
    match painted {
        CellValue::Yes(_) => {
            widgets::sentence(
                ui,
                &format!("Painting sets {name} to yes; the right button, or Erase, back to no."),
            );
        }
        CellValue::Number(n) => {
            fields::row(ui, "Paint as", |ui| {
                fields::number_box(ui, "Number painted", n, &Number::default(), f32::INFINITY);
            });
            fields::tip_line(ui, "The right button, or Erase, sets it back to 0.");
        }
        CellValue::Words(w) => {
            fields::row(ui, "Paint as", |ui| {
                fields::text_box(ui, "Words painted", w, "Parsnip", f32::INFINITY);
            });
            fields::tip_line(ui, "The right button, or Erase, takes the words away.");
        }
    }
}

/// A cell value's kind, in a few words.
fn kind_words(kind: game::tiles::ValueKind) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or("", |(_, w)| *w)
}

#[cfg(test)]
#[path = "tile_map_page_tests.rs"]
mod tests;
