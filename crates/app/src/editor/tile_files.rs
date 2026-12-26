//! Tile map files: a `.cmap` file says what a tile map's tiles are, so
//! several levels can paint with the same ones. A level names it by the
//! Library's ID and keeps its own painted cells; opening the level gives
//! each map its tiles from its file.

use super::{Editor, library_panel::Dragged, selection};
use crate::library::{AssetId, Library};
use game::tiles::{self, TileMap};
use game::world::{EntityId, Transform, World};
use std::path::PathBuf;

/// Makes a tile map file for `map`, named after `name` (`Ground`, then `Ground2`), in `folder` of
/// `library` (`/` between folders; empty for the top). Its ID, or why it
/// couldn't be made.
#[cfg(test)]
pub(super) fn new_file(
    library: &mut Library,
    folder: &str,
    map: &TileMap,
    name: &str,
) -> Result<String, String> {
    let place = |n: u32| {
        let file = if n < 2 {
            format!("{name}.{}", tiles::EXTENSION)
        } else {
            format!("{name}{n}.{}", tiles::EXTENSION)
        };
        if folder.is_empty() {
            file
        } else {
            format!("{folder}/{file}")
        }
    };
    let mut n = 1;
    while library.root().join(place(n)).exists() {
        n += 1;
    }
    let path = place(n);
    crate::files::write_whole(&library.root().join(&path), tiles::write(map))
        .map_err(|e| e.to_string())?;
    library.rescan();
    library
        .at(&path)
        .and_then(|entry| entry.id.as_ref())
        .map(|id| id.as_str().to_string())
        .ok_or_else(|| format!("{path} was made but has no ID"))
}

/// Where the tile map file with ID `file` is.
fn path_of(library: &Library, file: &str) -> Option<PathBuf> {
    let entry = library.get(&AssetId::parse(file)?)?;
    Some(library.root().join(&entry.path))
}

/// The map in the tile map file with ID `file`, if it's there and can be
/// read: its tiles, and any cells an older level kept in it.
pub(super) fn read_file(library: &Library, file: &str) -> Option<TileMap> {
    let text = crate::files::read_text(&path_of(library, file)?, tiles::MAX_BYTES).ok()?;
    let mut map = tiles::read(&text).ok()?;
    map.file = file.to_string();
    fill_from_sheets(library, &mut map);
    Some(map)
}

/// The sprite sheet with ID `id`, if it's there and can be read.
fn read_sheet(library: &Library, id: &str) -> Option<crate::sheet::Sheet> {
    let entry = library.get(&AssetId::parse(id)?)?;
    let text = crate::files::read_text(&library.full_path(entry), crate::sheet::MAX_BYTES).ok()?;
    crate::sheet::read(&text).ok()
}

/// Gives a map painting with sprite sheets its tiles from them: each
/// sheet's pieces the map's cell size, with their settings (solid, tag,
/// joining, animation, random looks, collision), and the sheets' join
/// sets, cell values and code. A name two sheets both have is the first
/// sheet's. A sheet that's gone or can't be read gives nothing (Problems
/// says so).
pub(super) fn fill_from_sheets(library: &Library, map: &mut TileMap) {
    if map.sheets.is_empty() {
        return;
    }
    let mut tiles: Vec<tiles::Tile> = Vec::new();
    let mut sets: Vec<tiles::JoinSet> = Vec::new();
    let mut values: Vec<tiles::CellValueKind> = Vec::new();
    let mut code: Vec<String> = Vec::new();
    let mut pictures: Vec<String> = Vec::new();
    for id in &map.sheets {
        let Some(sheet) = read_sheet(library, id) else {
            continue;
        };
        if !pictures.contains(&sheet.picture) {
            pictures.push(sheet.picture.clone());
        }
        let [cw, ch] = [map.cell[0].max(1), map.cell[1].max(1)];
        for piece in &sheet.pieces {
            if tiles.iter().any(|t| t.name == piece.name) {
                continue;
            }
            // A piece bigger than a cell is an Asset: it takes the cells
            // it covers, standing on the first, at its bottom left.
            let span = [
                piece.w.div_ceil(cw).clamp(1, tiles::MOST_ASSET_SPAN),
                piece.h.div_ceil(ch).clamp(1, tiles::MOST_ASSET_SPAN),
            ];
            let mut tile = sheet
                .settings
                .iter()
                .find(|t| t.name == piece.name)
                .cloned()
                .unwrap_or_else(|| {
                    super::sheet_page::plain_tile(&piece.name, &sheet.picture, None)
                });
            tile.picture.clone_from(&sheet.picture);
            tile.part = Some(piece.rect());
            // The sheet's tags, to find it by while painting.
            tile.labels = sheet
                .tags
                .iter()
                .filter(|t| t.pieces.contains(&piece.rect()))
                .map(|t| t.name.clone())
                .collect();
            // Its folder, to find it in while painting.
            tile.folder = sheet
                .folders
                .iter()
                .find(|f| f.pieces.contains(&piece.rect()))
                .map(|f| f.path.clone())
                .unwrap_or_default();
            if span == [1, 1] {
                tiles.push(tile);
                continue;
            }
            // Its other cells hold their place and block as it does.
            for j in 0..span[1] {
                for i in 0..span[0] {
                    if [i, j] == [0, 0] {
                        continue;
                    }
                    let mut cell = super::sheet_page::plain_tile(
                        &tiles::asset_cell_name(&piece.name, [i, j]),
                        &sheet.picture,
                        Some(piece.rect()),
                    );
                    // Of one standing up, only its foot blocks.
                    cell.solid = tile.solid && (tile.stands == 0 || j < u32::from(tile.stands));
                    cell.kept_off = tile.kept_off;
                    cell.stops_light = tile.stops_light;
                    cell.one_way = tile.one_way;
                    cell.tag.clone_from(&tile.tag);
                    cell.material.clone_from(&tile.material);
                    cell.asset = Some(tiles::AssetPart {
                        name: piece.name.clone(),
                        at: [i, j],
                        span,
                    });
                    tiles.push(cell);
                }
            }
            // A whole Asset blocks cell by cell: its own outline is for
            // a sprite of it.
            tile.outline.clear();
            tile.asset = Some(tiles::AssetPart {
                name: piece.name.clone(),
                at: [0, 0],
                span,
            });
            tiles.push(tile);
        }
        // Each animation: a tile showing its first frame's piece, with
        // that piece's settings, then its other frames in turn.
        for animation in &sheet.animations {
            let names: Vec<String> = animation
                .frames
                .iter()
                .filter_map(|r| sheet.pieces.iter().find(|p| p.rect() == *r))
                .map(|p| p.name.clone())
                .collect();
            let Some(first) = names.first() else {
                continue;
            };
            if tiles.iter().any(|t| t.name == animation.name) {
                continue;
            }
            let Some(mut tile) = tiles.iter().find(|t| t.name == *first).cloned() else {
                continue;
            };
            tile.name.clone_from(&animation.name);
            tile.frames = names[1..].to_vec();
            tile.speed = animation.speed;
            tile.plays = animation.plays;
            tile.random_start = animation.random_start;
            tile.labels = vec![crate::sheet::ANIMATION_TAG.to_string()];
            tile.folder.clone_from(&animation.folder);
            // Bigger than a cell, it's drawn whole from its cell and
            // blocks that cell.
            tile.asset = None;
            tiles.push(tile);
        }
        for set in sheet.sets {
            if !sets.iter().any(|s| s.name == set.name) {
                sets.push(set);
            }
        }
        for value in sheet.values {
            if !values.iter().any(|v| v.name == value.name) {
                values.push(value);
            }
        }
        for module in sheet.code {
            if !code.contains(&module) {
                code.push(module);
            }
        }
    }
    tiles.truncate(tiles::MOST_TILE_NAMES);
    map.picture = pictures.first().cloned().unwrap_or_default();
    map.pictures = pictures;
    map.tiles = std::sync::Arc::new(tiles);
    map.sets = std::sync::Arc::new(sets);
    map.values = std::sync::Arc::new(values);
    map.code = code;
}

/// Gives `world`'s tile maps their tiles from their files. A map an older
/// level kept its cells in its file for takes them from there, so nothing
/// painted is lost; from then on its cells are the level's. A map whose
/// file is missing or can't be read keeps its cells, and Problems says
/// why.
pub(super) fn fill(world: &mut World, library: &Library) {
    let ids: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        if let Some(map) = world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
            && !map.file.is_empty()
            && let Some(found) = read_file(library, &map.file)
        {
            if map.cells_in_file {
                *map = found;
            } else {
                map.take_tiles_from(&found);
            }
            map.cells_in_file = false;
        }
    }
}

/// What's left to save in the level: the world, with any map whose file
/// has gone kept in the level instead (its picture and cells' size with
/// it), so nothing painted is lost. Tile map files aren't written: they
/// hold the tiles, which only their own page changes.
pub(super) fn write_all(world: &World, library: Option<&Library>) -> World {
    let mut world = world.clone();
    let ids: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        let Some(map) = world.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) else {
            continue;
        };
        if !map.file.is_empty() && library.and_then(|l| path_of(l, &map.file)).is_none() {
            map.file.clear();
        }
    }
    world
}

impl Editor {
    /// Takes in tile map files changed outside Cascade (or on their
    /// page), the files `changed` among them: every map showing one takes
    /// its tiles again, keeping its cells. While the game runs, they wait
    /// for Stop.
    pub(super) fn follow_tile_files(&mut self, changed: &[crate::library::AssetId]) {
        self.tile_files_waiting
            .extend(changed.iter().map(|id| id.as_str().to_string()));
        if self.running() || self.tile_files_waiting.is_empty() {
            return;
        }
        let Some(library) = &self.library else {
            self.tile_files_waiting.clear();
            return;
        };
        let mut waiting = std::mem::take(&mut self.tile_files_waiting);
        // A sprite sheet changed changes every map painting with it.
        let through_sheets: Vec<String> = self
            .world
            .iter()
            .filter_map(|(_, e)| e.tiles.as_deref())
            .filter(|m| m.sheets.iter().any(|s| waiting.contains(s)))
            .map(|m| m.file.clone())
            .collect();
        waiting.extend(through_sheets);
        for file in waiting {
            let Some(theirs) = read_file(library, &file) else {
                continue;
            };
            let ids: Vec<EntityId> = self
                .world
                .iter()
                .filter(|(_, e)| e.tiles.as_deref().is_some_and(|m| m.file == file))
                .map(|(id, _)| id)
                .collect();
            for id in ids {
                if let Some(map) = self.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) {
                    map.take_tiles_from(&theirs);
                }
            }
        }
    }

    /// Fills in `world`'s tile maps from their files.
    pub(super) fn read_tile_maps(&self, world: &mut World) {
        if let Some(library) = &self.library {
            fill(world, library);
        }
    }

    /// What's left to save in the level, its tile maps' files checked.
    pub(super) fn write_tile_maps(&self) -> World {
        write_all(&self.world, self.library.as_ref())
    }

    /// Places the tile map file dragged from the Library at `place`, as a
    /// new entity showing it: as the level shows it, if it does already.
    pub(super) fn place_tile_map(&mut self, dragged: &Dragged, place: [f32; 2]) {
        let Some(key) = &dragged.id else {
            return;
        };
        let file = key.as_str();
        // A new entity paints its own cells with the file's tiles.
        let map = self
            .library
            .as_ref()
            .and_then(|l| read_file(l, file))
            .map(|found| {
                let mut map = TileMap::new(&found.picture, found.cell);
                map.file = file.to_string();
                map.take_tiles_from(&found);
                map
            });
        let Some(map) = map else {
            self.message = Some(format!("{} can't be read", dragged.name));
            return;
        };
        let name = if self.world.iter().any(|(_, e)| e.name == dragged.name) {
            selection::next_free_name(&self.world, &dragged.name)
        } else {
            dragged.name.clone()
        };
        let id = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(id) {
            entity.tiles = Some(Box::new(map));
        }
        let step = format!("Add {name}");
        self.commit(&step);
        self.selection.only(id);
        self.message = Some(step);
    }
}

#[cfg(test)]
#[path = "tile_files_tests.rs"]
mod tests;
