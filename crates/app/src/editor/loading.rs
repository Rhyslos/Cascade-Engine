//! What the level shows, loaded from the project's files as it's needed:
//! pictures, clips, skeletons and tile maps, and the lists of them to choose
//! from.

use super::{Editor, library_panel, tile_files};
use crate::pictures::{self, Picture, Pixels};
use eframe::egui_wgpu;
use game::world::{EntityId, NO_PICTURE};
use render::{PictureId, Renderer};

/// Reads a PNG and uploads it.
pub(super) fn load_picture(
    renderer: &mut Renderer,
    gpu: &egui_wgpu::RenderState,
    png: &[u8],
) -> Result<PictureId, String> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| format!("couldn't read the picture: {e}"))?
        .to_rgba8();
    let size = [picture.width(), picture.height()];
    renderer
        .add_picture(&gpu.device, &gpu.queue, size, picture.as_raw())
        .ok_or_else(|| "the picture couldn't be uploaded".to_string())
}

impl Editor {
    /// The pictures an entity's look can show, as the key its look keeps
    /// and the name people see: none (the placeholder slime shows), then
    /// the Library's.
    pub(super) fn picture_choices(&self) -> Vec<(String, String)> {
        let mut choices = vec![(NO_PICTURE.to_string(), "No picture".to_string())];
        if let Some(library) = &self.library {
            choices.extend(
                library.pictures().filter_map(|e| {
                    Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string()))
                }),
            );
        }
        choices
    }

    /// The clips files a look can play, as their ID and the name people
    /// see.
    pub(super) fn clips_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.clips_files())
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// Looks of `ids` that have just been given a clips file start on its
    /// first clip.
    pub(super) fn first_clips(&mut self, ids: &[EntityId]) {
        self.load_clips(ids);
        for id in ids {
            let file = match self
                .world
                .get(*id)
                .and_then(|e| e.look.as_ref()?.clips.as_ref())
            {
                Some(playing) if playing.clip.is_empty() => playing.file.clone(),
                _ => continue,
            };
            let Some(first) = self
                .clips_of(&file)
                .and_then(|c| c.clips.first())
                .map(|c| c.name.clone())
            else {
                continue;
            };
            if let Some(playing) = self
                .world
                .get_mut(*id)
                .and_then(|e| e.look.as_mut()?.clips.as_mut())
            {
                playing.clip = first;
            }
        }
    }

    /// The pieces the picture with look key `key` is cut into, by name and
    /// place; none for no picture or a picture that isn't cut.
    pub(super) fn pieces_of(&self, key: &str) -> &[crate::library::Piece] {
        match (&self.library, crate::library::AssetId::parse(key)) {
            (Some(library), Some(id)) => library.pieces_of(&id),
            _ => &[],
        }
    }

    /// The box of the piece called `name` of the picture `key`.
    pub(super) fn piece_box(&self, key: &str, name: &str) -> Option<[u32; 4]> {
        let id = crate::library::AssetId::parse(key)?;
        self.library.as_ref()?.piece_box(&id, name)
    }

    /// Reads the project's clips files that the level's looks play and
    /// that aren't read yet, or changed since. One that can't be read
    /// shows the placeholder; Problems says why.
    pub(super) fn load_clips(&mut self, ids: &[EntityId]) {
        // Only the files not read yet are copied out, so a frame with
        // nothing new costs a look at each entity, not a copy of its names.
        let wanted: std::collections::BTreeSet<String> = ids
            .iter()
            .filter_map(|id| {
                Some(
                    self.world
                        .get(*id)?
                        .look
                        .as_ref()?
                        .clips
                        .as_ref()?
                        .file
                        .as_str(),
                )
            })
            .filter(|key| !self.clips_files.contains_key(*key))
            .map(str::to_string)
            .collect();
        self.read_clips(wanted.iter().map(String::as_str));
    }

    /// Reads the clips files with IDs `keys` that aren't read yet.
    pub(super) fn read_clips<'a>(&mut self, keys: impl Iterator<Item = &'a str>) {
        let Some(library) = &self.library else {
            return;
        };
        for key in keys {
            if self.clips_files.contains_key(key) {
                continue;
            }
            let Some(entry) = crate::library::AssetId::parse(key).and_then(|id| library.get(&id))
            else {
                continue;
            };
            let read = crate::files::read_text(&library.full_path(entry), game::clips::MAX_BYTES)
                .ok()
                .and_then(|text| game::clips::read(&text).ok());
            self.clips_files
                .insert(key.to_string(), (read, entry.modified));
            self.sights_stamp += 1;
        }
    }

    /// Reads the skeleton files the level's entities use that aren't read
    /// yet, or changed since. One that can't be read isn't drawn; Problems
    /// says why.
    pub(super) fn load_skeletons(&mut self, ids: &[EntityId]) {
        let wanted: std::collections::BTreeSet<String> = ids
            .iter()
            .filter_map(|id| Some(self.world.get(*id)?.skeleton.as_deref()?.file.as_str()))
            .filter(|key| !self.skeleton_files.contains_key(*key))
            .map(str::to_string)
            .collect();
        let Some(library) = &self.library else {
            return;
        };
        for key in wanted {
            if self.skeleton_files.contains_key(&key) {
                continue;
            }
            let Some(entry) = crate::library::AssetId::parse(&key).and_then(|id| library.get(&id))
            else {
                continue;
            };
            let read =
                crate::files::read_text(&library.full_path(entry), game::skeletons::MAX_BYTES)
                    .ok()
                    .and_then(|text| game::skeletons::read(&text).ok());
            self.skeleton_files.insert(key, (read, entry.modified));
            self.sights_stamp += 1;
        }
    }

    /// The skeleton file with ID `key`, read, if an entity uses it.
    pub(super) fn skeleton_of(&self, key: &str) -> Option<&game::skeletons::Skeleton> {
        self.skeleton_files.get(key)?.0.as_ref()
    }

    /// The effects an entity can play, as their ID and the name people
    /// see.
    pub(super) fn effect_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == crate::library::Kind::Effect)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// The project's moments, as their ID and the name people see.
    pub(super) fn moment_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == crate::library::Kind::Moment)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// The project's sounds, as their ID and the name people see: those made
    /// here first, then the sound files.
    pub(super) fn sound_choices(&self) -> Vec<(String, String)> {
        use crate::library::Kind;
        let of = |kind: Kind| {
            self.library
                .iter()
                .flat_map(|library| library.entries())
                .filter(move |e| e.kind == kind)
                .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
        };
        of(Kind::MadeSound).chain(of(Kind::Sound)).collect()
    }

    /// The skeleton files an entity can use, as their ID and the name
    /// people see.
    pub(super) fn skeleton_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == crate::library::Kind::Skeleton)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// Every clips file in the project that can be read, by ID: their
    /// names are game code's, and the looks playing them are heard. Each
    /// is read once, then again only when it changes.
    pub(super) fn project_clips(
        &mut self,
    ) -> std::collections::BTreeMap<String, game::clips::Clips> {
        let keys = self.read_project_clips();
        keys.into_iter()
            .filter_map(|key| {
                let clips = self.clips_of(&key)?.clone();
                Some((key, clips))
            })
            .collect()
    }

    /// The names in the project's clips files, for game code and lists.
    pub(super) fn project_clip_names(&mut self) -> game::bridge::ClipNames {
        let keys = self.read_project_clips();
        game::bridge::ClipNames::of(keys.iter().filter_map(|key| self.clips_of(key)))
    }

    /// Reads the project's clips files that aren't read as they are now; the
    /// IDs of them all, in order.
    fn read_project_clips(&mut self) -> std::collections::BTreeSet<String> {
        let keys: std::collections::BTreeSet<String> = self
            .library
            .iter()
            .flat_map(|library| library.clips_files())
            .filter_map(|e| Some(e.id.as_ref()?.as_str().to_string()))
            .collect();
        self.read_clips(keys.iter().map(String::as_str));
        keys
    }

    /// Reads the project's tile map files again when the Library changed,
    /// for [`Editor::game_tiles`] and [`Editor::game_cell_values`].
    pub(super) fn read_tile_names(&mut self) {
        let Some(library) = &self.library else {
            self.tile_maps_read = None;
            return;
        };
        let now = (library.root().to_path_buf(), library.revision());
        if self
            .tile_maps_read
            .as_ref()
            .is_some_and(|(at, _)| *at == now)
        {
            return;
        }
        let maps = library
            .entries()
            .iter()
            .filter(|e| e.kind == crate::library::Kind::TileMap)
            .filter_map(|e| tile_files::read_file(library, e.id.as_ref()?.as_str()))
            .collect();
        self.tile_maps_read = Some((now, maps));
    }

    /// The level's tile maps, then the project's tile map files, so game
    /// code knows every level's tiles whichever is open.
    pub(super) fn game_tile_maps(&self) -> impl Iterator<Item = &game::tiles::TileMap> {
        self.world
            .iter()
            .filter_map(|(_, e)| e.tiles.as_deref())
            .chain(self.tile_maps_read.iter().flat_map(|(_, maps)| maps))
    }

    /// The game's tiles, each name once, sorted: every tile of its tile
    /// maps, and the pieces of the picture of each map without tiles of its
    /// own, so game code can paint any of them, not just those already
    /// painted.
    pub(super) fn game_tiles(&mut self) -> Vec<String> {
        self.read_tile_names();
        let maps: Vec<&game::tiles::TileMap> = self.game_tile_maps().collect();
        let mut names: std::collections::BTreeSet<String> = maps
            .iter()
            .flat_map(|map| {
                // An Asset's other cells are its; game code knows its name.
                map.tiles
                    .iter()
                    .filter(|t| t.asset.as_ref().is_none_or(|a| a.at == [0, 0]))
                    .map(|t| t.name.clone())
            })
            .collect();
        let pictures: std::collections::BTreeSet<&str> = maps
            .iter()
            .filter(|map| map.tiles.is_empty())
            .map(|map| map.picture.as_str())
            .collect();
        names.extend(
            pictures
                .into_iter()
                .flat_map(|picture| self.pieces_of(picture).iter().map(|p| p.name.clone())),
        );
        names.into_iter().collect()
    }

    /// The values the game's tile maps' cells keep, each name once, by
    /// kind.
    pub(super) fn game_cell_values(&self) -> Vec<(String, game::tiles::ValueKind)> {
        let mut found: Vec<(String, game::tiles::ValueKind)> = Vec::new();
        for value in self.game_tile_maps().flat_map(|m| m.values.iter()) {
            if !found.iter().any(|(n, _)| *n == value.name) {
                found.push((value.name.clone(), value.kind));
            }
        }
        found.sort();
        found
    }

    /// The clips file with ID `key`, read, if a look plays it.
    /// The size of the picture entity `id` shows (the part cut out by hand,
    /// its piece, or its clip's frame now), in units at its size 1, if it shows one: what a new
    /// collider or zone is made to fit.
    pub(super) fn look_units(&self, id: EntityId) -> Option<[f32; 2]> {
        let look = self.world.get(id)?.look.as_ref()?;
        match (&look.clips, look.cut_part()) {
            (None, Some([_, _, w, h])) => {
                let per_unit = self.pixels.per_unit.max(f32::EPSILON);
                (w > 0 && h > 0).then(|| [w as f32 / per_unit, h as f32 / per_unit])
            }
            (None, None) => self.picture_units(&look.picture, look.piece.as_deref()),
            (Some(playing), _) => {
                let (picture, piece) = self
                    .clips_of(&playing.file)?
                    .shown(playing, self.clock.time())?;
                self.picture_units(picture, Some(piece))
            }
        }
    }

    /// The size of the picture `key` (its piece `piece`, if given), in
    /// units: from the picture drawn, or its file's header when it hasn't
    /// been loaded for drawing yet.
    pub(super) fn picture_units(&self, key: &str, piece: Option<&str>) -> Option<[f32; 2]> {
        let [w, h] = match piece {
            Some(name) => {
                let [_, _, w, h] = self.pieces_of(key).iter().find(|p| p.name == name)?.rect();
                [w, h]
            }
            None => match self.pictures.get(key).and_then(|(p, _)| *p) {
                Some(picture) => self.renderer.as_ref()?.picture_size(picture)?,
                None => {
                    let library = self.library.as_ref()?;
                    let entry =
                        crate::library::AssetId::parse(key).and_then(|id| library.get(&id))?;
                    let (w, h) = image::image_dimensions(library.pixels_path(entry)).ok()?;
                    [w, h]
                }
            },
        };
        let per_unit = self.pixels.per_unit.max(f32::EPSILON);
        (w > 0 && h > 0).then(|| [w as f32 / per_unit, h as f32 / per_unit])
    }

    /// How far entity `id`'s picture reaches either side of its feet, in
    /// its parent's units; none without a picture.
    pub(super) fn half_width(&self, id: EntityId) -> f32 {
        let scale = self.world.local(id).map_or(1.0, |l| l.scale.abs());
        self.look_units(id).map_or(0.0, |[w, _]| w / 2.0 * scale)
    }

    pub(super) fn clips_of(&self, key: &str) -> Option<&game::clips::Clips> {
        self.clips_files.get(key)?.0.as_ref()
    }

    /// Uploads the project's pictures that the level's looks show (their
    /// own, or their clips' pictures and looks) and that aren't uploaded
    /// yet, or changed since. One that can't be read is said once in the
    /// status bar.
    pub(super) fn load_pictures(&mut self, gpu: &egui_wgpu::RenderState) {
        // Only what changed can show something new, unless a file did.
        let changed = self.world.take_changed();
        let ids: Vec<EntityId> = if self.loaded_stamp == Some(self.sights_stamp) {
            changed
        } else {
            self.world.iter().map(|(id, _)| id).collect()
        };
        self.loaded_stamp = Some(self.sights_stamp);
        self.load_clips(&ids);
        self.load_skeletons(&ids);
        let mut wanted = self.pictures_of(&ids, true);
        // The look everything's shown in, over the pictures it has one for.
        let stand_ins = self.stand_ins();
        for (_, other) in &stand_ins {
            if other != NO_PICTURE && !self.pictures.contains_key(other) {
                wanted.insert(other.clone());
            }
        }
        let some = !wanted.is_empty();
        let Some(library) = &self.library else {
            return;
        };
        let files: Vec<_> = wanted
            .into_iter()
            .filter_map(|key| {
                let entry = library.get(&crate::library::AssetId::parse(&key)?)?;
                let when = library.pixels_modified(entry);
                Some((
                    key,
                    library.pixels_path(entry),
                    entry.name().to_string(),
                    when,
                ))
            })
            .collect();
        for (key, full, name, when) in files {
            // Brought by another on the same sheet.
            if self.pictures.contains_key(&key) {
                continue;
            }
            let uploaded = match self.upload(gpu, &key, &full) {
                Ok(picture) => Some(picture),
                Err(why) => {
                    self.message = Some(format!("Couldn't show {name}: {why}"));
                    None
                }
            };
            self.pictures.insert(key, (uploaded, when));
            self.sights_stamp += 1;
        }
        if some {
            self.let_pictures_go(&stand_ins);
        }
        self.wear(&stand_ins);
        self.load_palettes(gpu, &ids);
    }

    /// Puts the picture `key`, its file at `path`, on the graphics card: with
    /// all those on its sheet, in a finished game that has it on one.
    fn upload(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        key: &str,
        path: &std::path::Path,
    ) -> Result<PictureId, String> {
        let damaged = || "it's damaged".to_string();
        let bytes = crate::files::read_bytes(path, crate::files::MOST_PICTURE)?;
        let read = pictures::read(&bytes).ok_or_else(damaged)?;
        if let Picture::OnSheet { sheet, .. } = read {
            self.load_sheet(gpu, path, sheet)?;
            let there = self.pictures.get(key).and_then(|(picture, _)| *picture);
            return there.ok_or_else(damaged);
        }
        let renderer = self.renderer.as_mut().ok_or("there's no graphics card")?;
        let (device, queue) = (&gpu.device, &gpu.queue);
        let added = match read {
            Picture::Alone { size, kept, pixels } => {
                renderer.add_trimmed(device, queue, size, kept, &pixels)
            }
            _ => {
                let picture = library_panel::read_picture_bytes(&bytes)?;
                let size = [picture.width(), picture.height()];
                renderer.add_picture(device, queue, size, picture.as_raw())
            }
        };
        let most = renderer.most_picture();
        added.ok_or_else(|| format!("a picture drawn in a level can be up to {most} pixels a side"))
    }

    /// Puts the sheet numbered `n` of the finished game the file at `path` is
    /// in on the graphics card, and every picture on it.
    fn load_sheet(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        path: &std::path::Path,
        n: u32,
    ) -> Result<(), String> {
        let damaged = || "its sheet of pictures is damaged".to_string();
        let root = pack::root_of(path).ok_or_else(damaged)?;
        let mut sheet = pictures::Sheet::open(&root, n)?;
        let renderer = self.renderer.as_mut().ok_or("there's no graphics card")?;
        let (device, queue) = (&gpu.device, &gpu.queue);
        // One this card can't read is made whole again here.
        if matches!(sheet.pixels, Pixels::Smaller(_)) && !render::takes_smaller(device) {
            sheet.pixels = Pixels::Exact(sheet.pixels.exact(sheet.size));
        }
        let places: Vec<render::InSheet> = sheet.pictures.iter().map(|p| p.place).collect();
        let ready = render::ReadySheet {
            size: sheet.size,
            pixels: sheet.pixels.as_sheet(),
            pictures: &places,
        };
        let mut ids: Vec<String> = Vec::new();
        ids.extend(sheet.pictures.iter().map(|p| p.id.clone()));
        let added: Vec<Option<PictureId>> = match renderer.add_sheet(device, queue, &ready) {
            Some(added) => {
                self.sheets_loaded.insert(n, ids.clone());
                added.into_iter().map(Some).collect()
            }
            // Bigger than this card can take: its pictures one by one.
            None => {
                let size = sheet.size;
                let pixels = image::RgbaImage::from_raw(size[0], size[1], sheet.pixels.exact(size))
                    .ok_or_else(damaged)?;
                let one = |place: &render::InSheet| {
                    let [x, y] = place.at;
                    let [_, _, wide, high] = place.kept;
                    let part = image::imageops::crop_imm(&pixels, x, y, wide, high).to_image();
                    let (size, kept) = (place.size, place.kept);
                    renderer.add_trimmed(device, queue, size, kept, part.as_raw())
                };
                places.iter().map(one).collect()
            }
        };
        for (id, picture) in ids.into_iter().zip(added) {
            // One of the player's own in its place stays.
            let entry = crate::library::AssetId::parse(&id)
                .and_then(|key| self.library.as_ref()?.get(&key).cloned());
            let is_theirs = entry.as_ref().is_some_and(|entry| {
                let library = self.library.as_ref();
                library.is_some_and(|l| pack::is_over(&l.pixels_path(entry)))
            });
            if !is_theirs {
                let old = self.pictures.insert(id, (picture, None));
                // One left from when the sheet was here before.
                if let (Some((Some(old), _)), Some(renderer)) = (old, &mut self.renderer) {
                    super::palettes::forget_picture(renderer, &mut self.recoloured, old);
                }
            }
        }
        self.sights_stamp += 1;
        Ok(())
    }

    /// The pictures `ids` show, and effects playing: with `new`, only those
    /// not loaded yet.
    fn pictures_of(&self, ids: &[EntityId], new: bool) -> std::collections::HashSet<String> {
        // Many entities show the same picture one after another: a key the
        // same as the last is passed over without looking it up.
        let mut wanted: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut last = String::new();
        let mut want = |key: &str| {
            if key == last {
                return;
            }
            last.clear();
            last.push_str(key);
            if key != NO_PICTURE
                && !(new && self.pictures.contains_key(key))
                && !wanted.contains(key)
            {
                wanted.insert(key.to_string());
            }
        };
        for e in ids.iter().filter_map(|id| self.world.get(*id)) {
            if let Some(look) = &e.look {
                want(&look.picture);
                if let Some(clips) = look.clips.as_ref().and_then(|c| self.clips_of(&c.file)) {
                    want(&clips.picture);
                    for each in &clips.looks {
                        want(&each.picture);
                    }
                }
            }
            if let Some(shows) = e.strand.as_deref().and_then(|s| s.shows.as_ref()) {
                want(&shows.picture);
            }
            if let Some(tiles) = &e.tiles {
                want(&tiles.picture);
                for tile in tiles.tiles.iter() {
                    want(&tile.picture);
                }
            }
            if let Some(skeleton) = e
                .skeleton
                .as_ref()
                .and_then(|on| self.skeleton_of(&on.file))
            {
                for bone in skeleton.bones.iter().filter(|b| !b.picture.is_empty()) {
                    want(&bone.picture);
                }
            }
        }
        // The effects' particles drawn as a picture, while they play.
        for key in self.particles.pictures() {
            want(key);
        }
        wanted
    }

    /// Lets go of pictures the level doesn't show, once they take more of
    /// the graphics card's memory than the project keeps ready. They're read
    /// again if a level needs them. `stand_ins` are kept.
    fn let_pictures_go(&mut self, stand_ins: &[(String, String)]) {
        let most = u64::from(self.graphics().pictures_kept) << 20;
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let room = |renderer: &Renderer, picture: PictureId| {
            renderer
                .picture_size(picture)
                .map_or(0, |[w, h]| u64::from(w) * u64::from(h) * 4)
        };
        let all = self.pictures.values().filter_map(|(picture, _)| *picture);
        let mut taken: u64 = all.map(|picture| room(renderer, picture)).sum();
        if most == 0 || taken <= most {
            return;
        }
        let ids: Vec<EntityId> = self.world.iter().map(|(id, _)| id).collect();
        let mut kept = self.pictures_of(&ids, false);
        kept.extend(stand_ins.iter().map(|(_, other)| other.clone()));
        // Those on a sheet go together, once none of them is wanted.
        let mut on_sheets = std::collections::HashSet::new();
        // A sheet's memory is free only once all on it are gone.
        let mut going = std::collections::HashSet::new();
        self.sheets_loaded.retain(|_, on_it| {
            let stays = on_it.iter().any(|key| kept.contains(key));
            let whose = if stays { &mut on_sheets } else { &mut going };
            whose.extend(on_it.iter().cloned());
            stays
        });
        let mut others: Vec<String> = self
            .pictures
            .keys()
            .filter(|key| !kept.contains(*key) && !on_sheets.contains(*key))
            .cloned()
            .collect();
        others.sort();
        others.sort_by_key(|key| !going.contains(key));
        for key in others {
            if taken <= most && !going.contains(&key) {
                break;
            }
            if let (Some((Some(picture), _)), Some(renderer)) =
                (self.pictures.remove(&key), &mut self.renderer)
            {
                taken -= room(renderer, picture);
                super::palettes::forget_picture(renderer, &mut self.recoloured, picture);
            }
        }
    }
}

#[cfg(test)]
#[path = "loading_tests.rs"]
mod tests;
