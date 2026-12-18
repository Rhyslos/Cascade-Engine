//! Tile map files: a tile map is kept in a `.cmap` file of its own, so
//! several levels can show the same one. A level names it by the Library's
//! ID; opening the level reads its cells from the file, and saving the
//! level writes them back. Two entities showing the same file in a level
//! are kept alike as either is painted.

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
/// read.
fn read_file(library: &Library, file: &str) -> Option<TileMap> {
    let text = crate::files::read_text(&path_of(library, file)?, tiles::MAX_BYTES).ok()?;
    let mut map = tiles::read(&text).ok()?;
    map.file = file.to_string();
    Some(map)
}

/// Fills in `world`'s tile maps from their files. A map whose file is
/// missing or can't be read stays empty, and Problems says why.
pub(super) fn fill(world: &mut World, library: &Library) {
    let ids: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        if let Some(map) = world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
            && !map.file.is_empty()
            && let Some(found) = read_file(library, &map.file)
        {
            *map = found;
        }
    }
}

/// Writes every tile map in `world` that has a file to it. What's left to
/// save in the level: the world, with any map whose file has gone kept in
/// the level instead, so nothing painted is lost.
pub(super) fn write_all(world: &World, library: Option<&Library>) -> Result<World, String> {
    let mut world = world.clone();
    let mut written: Vec<String> = Vec::new();
    let ids: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        let Some(map) = world.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) else {
            continue;
        };
        if map.file.is_empty() || written.contains(&map.file) {
            continue;
        }
        let Some(path) = library.and_then(|l| path_of(l, &map.file)) else {
            map.file.clear();
            continue;
        };
        std::fs::write(&path, tiles::write(map)).map_err(|e| {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            format!("{} couldn't be written: {e}", name.unwrap_or_default())
        })?;
        written.push(map.file.clone());
    }
    Ok(world)
}

/// After `id`'s tile map changed: every other entity in `world` showing
/// its file shows the same.
pub(super) fn share(world: &mut World, id: EntityId) {
    let Some(map) = world.get(id).and_then(|e| e.tiles.clone()) else {
        return;
    };
    if map.file.is_empty() {
        return;
    }
    let others: Vec<EntityId> = world
        .iter()
        .filter(|(other, e)| *other != id && e.tiles.as_deref().is_some_and(|m| m.file == map.file))
        .map(|(other, _)| other)
        .collect();
    for other in others {
        if let Some(entity) = world.get_mut(other) {
            entity.tiles = Some(map.clone());
        }
    }
}

/// Each tile map file shown in `world`, as the world has it: by file ID.
pub(super) fn by_file(world: &World) -> std::collections::HashMap<String, TileMap> {
    world
        .iter()
        .filter_map(|(_, e)| e.tiles.as_deref())
        .filter(|map| !map.file.is_empty())
        .map(|map| (map.file.clone(), map.clone()))
        .collect()
}

/// What to do about a tile map file changed outside Cascade.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outside {
    /// The level shows it as the file now says: nothing to do.
    Same,
    /// Take the file's map in: the level hadn't changed it since it was
    /// last read or saved.
    TakeIn(TileMap),
    /// Both changed: the level's painting is kept, and saving will write
    /// it over the file.
    Both,
}

/// What to do when the file a level shows as `ours` now holds `theirs`,
/// having held `known` when last read or saved.
pub(super) fn outside(ours: &TileMap, known: Option<&TileMap>, theirs: TileMap) -> Outside {
    let mut theirs = theirs;
    theirs.file.clone_from(&ours.file);
    if *ours == theirs {
        Outside::Same
    } else if known.is_none_or(|known| known == ours) {
        Outside::TakeIn(theirs)
    } else {
        Outside::Both
    }
}

impl Editor {
    /// Takes in tile map files changed outside Cascade, the files `changed`
    /// among them, while their level is open: as one undo step each,
    /// unless the level has painted the map since it was last saved, when
    /// its painting is kept and saving writes it over the file. While the
    /// game runs, they wait for Stop.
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
        let shown = by_file(&self.world);
        let mut taken = Vec::new();
        for file in waiting {
            let (Some(ours), Some(theirs)) = (shown.get(&file), read_file(library, &file)) else {
                continue;
            };
            let name = AssetId::parse(&file)
                .and_then(|id| library.get(&id))
                .map_or_else(|| "A tile map".to_string(), |e| e.name().to_string());
            match outside(ours, self.tile_files_on_disk.get(&file), theirs.clone()) {
                Outside::Same => {}
                Outside::TakeIn(map) => taken.push((file.clone(), map, name)),
                Outside::Both => {
                    self.message = Some(format!(
                        "{name} changed outside Cascade as well: your painting is kept, and saving writes it over the file"
                    ));
                }
            }
            self.tile_files_on_disk.insert(file, theirs);
        }
        for (file, map, name) in taken {
            let ids: Vec<EntityId> = self
                .world
                .iter()
                .filter(|(_, e)| e.tiles.as_deref().is_some_and(|m| m.file == file))
                .map(|(id, _)| id)
                .collect();
            for id in ids {
                if let Some(entity) = self.world.get_mut(id) {
                    entity.tiles = Some(Box::new(map.clone()));
                }
            }
            let step = format!("Take in {name}, changed outside");
            self.commit(&step);
            self.message = Some(step);
        }
    }

    /// Notes each tile map file as the level now shows it, as just read
    /// or written.
    pub(super) fn note_tile_files(&mut self) {
        self.tile_files_on_disk = by_file(&self.world);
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
        let file = new_file(library, &folder, map, &stem)?;
        let mut kept = map.clone();
        kept.file.clone_from(&file);
        self.tile_files_on_disk.insert(file.clone(), kept);
        Ok(file)
    }

    /// Fills in `world`'s tile maps from their files.
    pub(super) fn read_tile_maps(&self, world: &mut World) {
        if let Some(library) = &self.library {
            fill(world, library);
        }
    }

    /// Writes the level's tile maps to their files; what's left to save in
    /// the level.
    pub(super) fn write_tile_maps(&self) -> Result<World, String> {
        write_all(&self.world, self.library.as_ref())
    }

    /// After `id`'s tile map changed: the others showing its file follow.
    pub(super) fn share_tile_map(&mut self, id: EntityId) {
        share(&mut self.world, id);
    }

    /// Places the tile map file dragged from the Library at `place`, as a
    /// new entity showing it: as the level shows it, if it does already.
    pub(super) fn place_tile_map(&mut self, dragged: &Dragged, place: [f32; 2]) {
        let Some(key) = &dragged.id else {
            return;
        };
        let file = key.as_str();
        let shown = self
            .world
            .iter()
            .find_map(|(_, e)| e.tiles.as_deref().filter(|m| m.file == file).cloned());
        let map = shown.or_else(|| read_file(self.library.as_ref()?, file));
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
