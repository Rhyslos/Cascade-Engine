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
    std::fs::write(library.root().join(&path), tiles::write(map)).map_err(|e| e.to_string())?;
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
fn read_file(library: &Library, file: &str) -> Option<TileMap> {
    let text = crate::files::read_text(&path_of(library, file)?, tiles::MAX_BYTES).ok()?;
    let mut map = tiles::read(&text).ok()?;
    map.file = file.to_string();
    Some(map)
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
        let waiting = std::mem::take(&mut self.tile_files_waiting);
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

    /// Makes a tile map file for `map`, named after `name`, in the folder
    /// the Library is showing. Its ID, or why it couldn't be made.
    pub(super) fn new_tile_map_file(
        &mut self,
        map: &TileMap,
        name: &str,
    ) -> Result<String, String> {
        let folder = self.library_folder().to_string();
        let library = self.library.as_mut().ok_or("there's no Library")?;
        // Named so game code can use it (`TileMap2`, not `Tile map 2`).
        let stem = super::piece_names::code_name(name);
        new_file(library, &folder, map, &stem)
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
