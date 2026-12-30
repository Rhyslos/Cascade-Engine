//! Copies of saved entities in the editor: grafting each copy's file into
//! it when a level opens (`expand`), working out what a copy has as its
//! own when the level saves (`own_parts`), placing a copy dragged from the
//! Library (`Editor::place_copy`), and saving an entity out of a level as
//! an entity file (`Editor::save_as_entity_file`). The engine's side is in
//! `game::copies`.

use super::Editor;
use crate::library::{AssetId, Library};
use game::World;
use game::copies::{Link, Part};
use game::world::{EntityId, Transform};

/// The saved entity file with ID `file`, read, its tile maps filled in and
/// its own copies grafted in; nothing, saying why, if it can't be. Files
/// in `visiting` are being read already: one of them again would be a
/// file holding a copy of itself.
pub(super) fn file_world(
    library: &Library,
    file: &str,
    visiting: &mut Vec<String>,
) -> Result<(World, EntityId), String> {
    let path = AssetId::parse(file)
        .and_then(|id| library.get(&id))
        .map(|entry| library.root().join(&entry.path))
        .ok_or("its file isn't in the Library")?;
    let name = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if visiting.iter().any(|v| v == file) {
        return Err(format!("{name} would hold a copy of itself"));
    }
    let mut world = crate::level_file::read(&path).map_err(|why| format!("{name}: {why}"))?;
    super::tile_files::fill(&mut world, library);
    visiting.push(file.to_string());
    let problems = expand(&mut world, library, visiting);
    visiting.pop();
    if let Some(why) = problems.into_iter().next() {
        return Err(why);
    }
    let top = only_top(&world).ok_or_else(|| format!("{name} doesn't hold one entity"))?;
    Ok((world, top))
}

/// The one entity at the top of `world`, if it has exactly one.
fn only_top(world: &World) -> Option<EntityId> {
    let mut tops = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(id, _)| id);
    let top = tops.next()?;
    tops.next().is_none().then_some(top)
}

/// Grafts each copy in `world` from its file. What went wrong, a line each
/// (a copy whose file is gone stays as it is, with only what it has).
pub(super) fn expand(
    world: &mut World,
    library: &Library,
    visiting: &mut Vec<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for copy in world.copies() {
        let Some(link) = world.get(copy).and_then(|e| e.link.clone()) else {
            continue;
        };
        match file_world(library, &link.file, visiting) {
            Ok((file, top)) => {
                world.graft(&file, top, copy);
            }
            Err(why) => {
                let name = world.get(copy).map(|e| e.name.clone()).unwrap_or_default();
                problems.push(format!("{name}, a copy: {why}"));
            }
        }
    }
    problems
}

/// Works out, for each copy in `world`, the parts it has as its own: those
/// that differ from its file's, as it was when the copy was last grafted
/// from it (`grafted`, by file), so a change made to the file since is
/// never counted as the copy's; a file not in `grafted` is read now.
pub(super) fn own_parts(
    world: &mut World,
    library: &Library,
    grafted: &std::collections::HashMap<String, (World, EntityId)>,
) {
    for copy in world.copies() {
        let Some(file) = world
            .get(copy)
            .and_then(|e| e.link.as_ref())
            .map(|l| l.file.clone())
        else {
            continue;
        };
        let read;
        let (file_world, top) = match grafted.get(&file) {
            Some((w, top)) => (w, *top),
            None => match file_world(library, &file, &mut Vec::new()) {
                Ok(found) => {
                    read = found;
                    (&read.0, read.1)
                }
                // A file that can't be read: what it had is kept.
                Err(_) => continue,
            },
        };
        let Some(own) = differing_at(world, copy, file_world, top) else {
            continue;
        };
        if let Some(link) = world.get_mut(copy).and_then(|e| e.link.as_mut()) {
            link.own = own;
        }
    }
}

/// The copy `id` is, or is one of the file's children of: itself, or the
/// nearest parent with a link that isn't itself from a file.
pub(super) fn copy_of(world: &World, id: EntityId) -> Option<EntityId> {
    let mut at = Some(id);
    while let Some(now) = at {
        let entity = world.get(now)?;
        if entity.link.is_some() && !entity.in_copy {
            return Some(now);
        }
        at = entity.parent();
    }
    None
}

/// The parts of the copy `id` that differ from its file's, whose top is `top`
/// of `file`: none if either's gone. One held by a place in the world is as
/// its file has it as long as it's held as far from it.
fn differing_at(world: &World, id: EntityId, file: &World, top: EntityId) -> Option<Vec<Part>> {
    let (mine, theirs) = (world.get(id)?, file.get(top)?);
    let mut own = differing(mine, theirs);
    let hung = |world: &World, id: EntityId| {
        let mut joint = world.get(id)?.joint.as_deref()?.settings();
        let solid = joint.solid.as_mut().and_then(|solid| solid.there.take());
        let from = match (solid, joint.there.take()) {
            (Some(there), _) => world.place3(id)?.into_own(there),
            (None, there) => {
                let [x, y] = world.world_transform(id)?.into_local(there?);
                [x, y, 0.0]
            }
        };
        Some((joint, from))
    };
    let to = |e: &game::world::Entity| e.joint.as_deref().and_then(|j| j.to);
    if to(mine).is_none()
        && to(theirs).is_none()
        && let (Some((mine, a)), Some((theirs, b))) = (hung(world, id), hung(file, top))
        && mine == theirs
        && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-3)
    {
        own.retain(|part| *part != Part::Joint);
    }
    Some(own)
}

/// The parts of `mine` that differ from `theirs`, a copy's and its file's.
pub(super) fn differing(mine: &game::world::Entity, theirs: &game::world::Entity) -> Vec<Part> {
    let in_3d = |part| match (&mine.in3d, &theirs.in3d) {
        (Some(mine), Some(theirs)) => mine.part_differs(theirs, part),
        (mine, theirs) => part == Part::Look && mine.is_some() != theirs.is_some(),
    };
    let flat = |part: &Part| {
        match part {
            Part::Look => mine.look != theirs.look,
            Part::Tiles => mine.tiles != theirs.tiles,
            Part::Collider => mine.collider != theirs.collider,
            // What it follows and stays inside are other entities in each
            // world, so only whether it has them can be compared.
            Part::Camera => {
                let settings = |c: &game::cameras::Camera| {
                    (
                        (c.active, c.dead_zone, c.smoothing, c.areas, c.offset),
                        (c.follows.is_some(), c.stay_inside.is_some()),
                    )
                };
                mine.camera.as_deref().map(settings) != theirs.camera.as_deref().map(settings)
            }
            Part::Parallax => mine.parallax != theirs.parallax,
            Part::Zone => mine.zone != theirs.zone,
            Part::Projectile => {
                let settings = |p: &game::projectiles::Projectile| {
                    (
                        p.speed,
                        p.range,
                        p.stops_on_walls,
                        p.stops_on_things,
                        p.layers,
                        p.one_way,
                    )
                };
                mine.projectile.as_deref().map(settings)
                    != theirs.projectile.as_deref().map(settings)
            }
            Part::Skeleton => {
                mine.skeleton.as_deref().map(|s| (&s.file, &s.clip))
                    != theirs.skeleton.as_deref().map(|s| (&s.file, &s.clip))
            }
            Part::Effect => (&mine.effect, mine.effect_off) != (&theirs.effect, theirs.effect_off),
            Part::Light => mine.light != theirs.light,
            Part::Trail => mine.trail != theirs.trail,
            Part::Sound => mine.sound != theirs.sound,
            Part::Path => mine.path != theirs.path,
            Part::CameraArea => mine.camera_area != theirs.camera_area,
            Part::Body => {
                let settings =
                    |e: &game::world::Entity| e.body.as_deref().map(game::body::Body::settings);
                settings(mine) != settings(theirs)
            }
            Part::Character => {
                mine.character
                    .as_deref()
                    .map(game::character::Character::settings)
                    != theirs
                        .character
                        .as_deref()
                        .map(game::character::Character::settings)
            }
            Part::Follows => {
                let settings = |f: &game::paths::Follows| {
                    let has = f.path.is_some();
                    let plain = game::paths::Follows {
                        path: None,
                        ..f.settings()
                    };
                    (has, plain)
                };
                mine.follows.as_deref().map(settings) != theirs.follows.as_deref().map(settings)
            }
            Part::Trace => mine.trace != theirs.trace,
            Part::Joint => {
                let settings = |j: &game::joints::Joint| (j.to.is_some(), j.settings());
                mine.joint.as_deref().map(settings) != theirs.joint.as_deref().map(settings)
            }
            Part::Strand => mine.strand != theirs.strand,
            Part::Breaks => mine.breaks != theirs.breaks,
            Part::Text => mine.text != theirs.text,
            Part::Code => mine.code != theirs.code,
            Part::Tags => mine.tags != theirs.tags,
            Part::Draw => mine.draw != theirs.draw,
        }
    };
    let all = Part::ALL.into_iter();
    all.filter(|part| flat(part) || in_3d(*part)).collect()
}

/// A part's name, on the Copy card.
fn part_name(part: Part, in_3d: bool) -> &'static str {
    match part {
        Part::Look if in_3d => "Shape or model",
        Part::Zone if in_3d => "Area",
        Part::Light if in_3d => "Light",
        Part::Look => "Look",
        Part::Tiles => "Tile map",
        Part::Collider => "Collider",
        Part::Camera => "Camera",
        Part::Parallax => "Parallax",
        Part::Zone => "Zone",
        Part::Projectile => "Projectile",
        Part::Skeleton => "Skeleton",
        Part::Effect => "Effect",
        Part::Light => "Light",
        Part::Trail => "Trail",
        Part::Sound => "Sound",
        Part::Path => "Path",
        Part::Follows => "Follows a path",
        Part::CameraArea => "Camera area",
        Part::Character => "Character",
        Part::Body => "Body",
        Part::Trace => "Trace",
        Part::Joint => "Joint",
        Part::Strand => "Strand",
        Part::Breaks => "Breaks",
        Part::Text => "Text",
        Part::Code => "Code",
        Part::Tags => "Tags",
        Part::Draw => "Draw order",
    }
}

impl Editor {
    /// Reads and keeps the file of each copy in the level, as the copies
    /// were grafted from it: what a copy's own changes are told against.
    pub(super) fn remember_copy_files(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let files: std::collections::BTreeSet<String> = self
            .world
            .copies()
            .into_iter()
            .filter_map(|c| self.world.get(c)?.link.as_ref().map(|l| l.file.clone()))
            .collect();
        for file in files {
            if let Ok(found) = file_world(library, &file, &mut Vec::new()) {
                self.copy_files.insert(file, found);
            }
        }
    }

    /// Follows the files of the level's copies that changed (`changed`,
    /// by Library ID): each copy of one is grafted from it again, keeping
    /// what it changed itself (against the file as it was grafted), so a
    /// copy never keeps the file's old values, nor a save takes them as
    /// its own. One undo step; nothing while the game runs.
    pub(super) fn follow_copy_files(&mut self, changed: &[crate::library::AssetId]) {
        if self.running() || changed.is_empty() {
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let mut followed = Vec::new();
        for id in changed {
            let file = id.as_str().to_string();
            let copies: Vec<EntityId> = self
                .world
                .copies()
                .into_iter()
                .filter(|c| {
                    self.world
                        .get(*c)
                        .and_then(|e| e.link.as_ref())
                        .is_some_and(|l| l.file == file)
                })
                .collect();
            if copies.is_empty() {
                continue;
            }
            let Ok(fresh) = file_world(library, &file, &mut Vec::new()) else {
                continue;
            };
            // Its children are looked at too: a change may be only to one.
            if self
                .copy_files
                .get(&file)
                .is_some_and(|(w, _)| w.iter().eq(fresh.0.iter()))
            {
                continue;
            }
            for copy in copies {
                let own = (self.copy_files.get(&file))
                    .and_then(|(w, top)| differing_at(&self.world, copy, w, *top));
                if let (Some(own), Some(link)) =
                    (own, self.world.get_mut(copy).and_then(|e| e.link.as_mut()))
                {
                    link.own = own;
                }
                self.world.ungraft(copy);
                self.world.graft(&fresh.0, fresh.1, copy);
            }
            let name = library
                .get(id)
                .map(|e| e.stem().to_string())
                .unwrap_or_default();
            followed.push(name);
            self.copy_files.insert(file, fresh);
        }
        if !followed.is_empty() {
            let step = format!("Follow {}'s changes", followed.join(", "));
            self.commit(&step);
            self.message = Some(step);
        }
    }

    /// The file of the copy `id`, read once and kept: its world and its
    /// top entity.
    fn copy_file(&mut self, file: &str) -> Option<&(World, EntityId)> {
        if !self.copy_files.contains_key(file) {
            let library = self.library.as_ref()?;
            let found = file_world(library, file, &mut Vec::new()).ok()?;
            self.copy_files.insert(file.to_string(), found);
        }
        self.copy_files.get(file)
    }

    /// The Copy card of the copy `id`, in Properties: the file it's a copy
    /// of, the parts it changed (its own, kept whatever the file says),
    /// each with Reset to put the file's back, and Open the file.
    pub(super) fn copy_card(&mut self, ui: &mut eframe::egui::Ui, id: EntityId) {
        use crate::ui::theme::{colour, text};
        use crate::ui::{fields, widgets};
        let Some(file) = self
            .world
            .get(id)
            .and_then(|e| e.link.as_ref())
            .map(|l| l.file.clone())
        else {
            return;
        };
        let file_name = self
            .library
            .as_ref()
            .and_then(|l| l.get(&AssetId::parse(&file)?))
            .map(|e| e.name().to_string())
            .unwrap_or_else(|| "a missing file".to_string());
        let theirs = self
            .copy_file(&file)
            .and_then(|(w, top)| w.get(*top).cloned());
        let last_read = self.copy_files.get(&file);
        let changed = last_read.and_then(|(w, top)| differing_at(&self.world, id, w, *top));
        let changed = changed.unwrap_or_default();
        let stood = last_read.and_then(|(w, top)| w.stood(*top));
        let in_3d = self.world.in3d(id).is_some();
        let mut reset = None;
        let mut open = false;
        let update = std::cell::Cell::new(false);
        let open_asked = std::cell::Cell::new(false);
        fields::card_folding(
            ui,
            "Copy",
            |ui| {
                if widgets::menu_row(ui, "Update from its file", "").clicked() {
                    update.set(true);
                    ui.close();
                }
                if widgets::menu_row(ui, "Open its file", "").clicked() {
                    open_asked.set(true);
                    ui.close();
                }
            },
            |ui| {
                widgets::sentence(
                    ui,
                    &format!("A copy of {file_name}: what it changed is its own."),
                );
                if theirs.is_none() {
                    widgets::label(ui, "Its file can't be read.", text::row(), colour::WARNING);
                } else if changed.is_empty() {
                    widgets::sentence(ui, "Nothing changed: all of it is its file's.");
                }
                for part in &changed {
                    fields::row(ui, part_name(*part, in_3d), |ui| {
                        ui.horizontal(|ui| {
                            widgets::label(ui, "Its own", text::row(), colour::ACCENT);
                            if widgets::plain(
                                ui,
                                &format!("Reset {}", part_name(*part, in_3d).to_lowercase()),
                            )
                            .clicked()
                            {
                                reset = Some(*part);
                            }
                        });
                    });
                }
                if widgets::plain(ui, "Open the file").clicked() {
                    open = true;
                }
            },
        );
        open |= open_asked.get();
        if update.get() {
            self.update_copy(id);
            return;
        }
        if let (Some(part), Some(theirs)) = (reset, theirs) {
            let name = self
                .world
                .get(id)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            if let Some(mine) = self.world.get_mut(id) {
                if let (Some(mine), Some(theirs)) = (&mut mine.in3d, &theirs.in3d) {
                    mine.take_part(theirs, part);
                }
                match part {
                    Part::Look => mine.look.clone_from(&theirs.look),
                    Part::Tiles => mine.tiles.clone_from(&theirs.tiles),
                    Part::Collider => mine.collider.clone_from(&theirs.collider),
                    Part::Body => mine.body.clone_from(&theirs.body),
                    // What it follows stays its own entities.
                    Part::Camera => {
                        let kept = mine.camera.as_deref().map(|c| (c.follows, c.stay_inside));
                        mine.camera = theirs.camera.as_deref().map(|&c| {
                            let mut c = c;
                            if let Some((follows, stay_inside)) = kept {
                                c.follows = follows;
                                c.stay_inside = stay_inside;
                            }
                            Box::new(c)
                        });
                    }
                    Part::Parallax => mine.parallax = theirs.parallax,
                    Part::Zone => mine.zone.clone_from(&theirs.zone),
                    Part::Projectile => mine.projectile.clone_from(&theirs.projectile),
                    Part::Skeleton => mine.skeleton.clone_from(&theirs.skeleton),
                    Part::Effect => {
                        mine.effect.clone_from(&theirs.effect);
                        mine.effect_off = theirs.effect_off;
                    }
                    Part::Light => mine.light.clone_from(&theirs.light),
                    Part::Trail => mine.trail.clone_from(&theirs.trail),
                    Part::Sound => mine.sound.clone_from(&theirs.sound),
                    Part::Path => mine.path.clone_from(&theirs.path),
                    // The path it follows stays one of its own entities.
                    Part::Follows => {
                        let kept = mine.follows.as_deref().map(|f| f.path);
                        mine.follows = theirs.follows.clone().map(|mut f| {
                            f.path = kept.flatten();
                            f
                        });
                    }
                    Part::CameraArea => mine.camera_area = theirs.camera_area,
                    Part::Character => mine.character.clone_from(&theirs.character),
                    Part::Trace => mine.trace.clone_from(&theirs.trace),
                    // What it's joined to stays one of its own entities.
                    Part::Joint => {
                        let to = mine.joint.as_deref().and_then(|j| j.to);
                        mine.joint = theirs.joint.clone().map(|mut joint| {
                            joint.to = joint.to.and(to);
                            joint
                        });
                    }
                    Part::Strand => mine.strand.clone_from(&theirs.strand),
                    Part::Breaks => mine.breaks.clone_from(&theirs.breaks),
                    Part::Text => mine.text.clone_from(&theirs.text),
                    Part::Draw => mine.draw.clone_from(&theirs.draw),
                    Part::Code => mine.code.clone_from(&theirs.code),
                    Part::Tags => mine.tags.clone_from(&theirs.tags),
                }
                if let Some(link) = mine.link.as_mut() {
                    link.own.retain(|p| *p != part);
                }
            }
            if let Some(stood) = stood.filter(|_| part == Part::Joint) {
                self.world.hang_as(id, &stood);
            }
            let step = format!("Reset {name}'s {}", part_name(part, in_3d).to_lowercase());
            self.commit(&step);
            self.message = Some(step);
        }
        if open {
            self.open_copy_file(id);
        }
    }

    /// Brings the copy `id` up to date with its file as it is on disk now,
    /// as opening its level would: its own parts are kept, the rest and its
    /// children from the file are the file's again. One undo step.
    pub(super) fn update_copy(&mut self, id: EntityId) {
        let Some(file) = self
            .world
            .get(id)
            .and_then(|e| e.link.as_ref())
            .map(|l| l.file.clone())
        else {
            return;
        };
        let name = self
            .world
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        // What it changed, against the file as the Copy card last read it
        // (never the file now, which would count the file's own changes as
        // the copy's), stays its own; with no such reading, what the level
        // last kept as its own.
        let own = (self.copy_files.get(&file))
            .and_then(|(w, top)| differing_at(&self.world, id, w, *top));
        let Some(library) = &self.library else {
            return;
        };
        let fresh = match file_world(library, &file, &mut Vec::new()) {
            Ok(fresh) => fresh,
            Err(why) => {
                self.message = Some(format!("Couldn't update {name}: {why}"));
                return;
            }
        };
        if let (Some(own), Some(link)) = (own, self.world.get_mut(id).and_then(|e| e.link.as_mut()))
        {
            link.own = own;
        }
        self.world.ungraft(id);
        self.world.graft(&fresh.0, fresh.1, id);
        self.copy_files.insert(file, fresh);
        let step = format!("Update {name} from its file");
        self.commit(&step);
        self.message = Some(step);
    }

    /// The card shown for one of a copy's children from its file: whose
    /// file it's from, with Open the file; its other cards are greyed.
    pub(super) fn file_child_card(&mut self, ui: &mut eframe::egui::Ui, id: EntityId) {
        use crate::ui::{fields, widgets};
        let file_name = copy_of(&self.world, id)
            .and_then(|c| self.world.get(c)?.link.as_ref().map(|l| l.file.clone()))
            .and_then(|file| {
                self.library
                    .as_ref()?
                    .get(&AssetId::parse(&file)?)
                    .map(|e| e.name().to_string())
            })
            .unwrap_or_else(|| "its copy's file".to_string());
        let mut open = false;
        fields::card(ui, "From a file", |ui| {
            widgets::sentence(
                ui,
                &format!(
                    "This comes from {file_name}: open it to change this, and every copy follows."
                ),
            );
            if widgets::plain(ui, "Open the file").clicked() {
                open = true;
            }
        });
        if open {
            self.open_copy_file(id);
        }
    }

    /// Opens the file of the copy `id` is, or is in, asking about unsaved
    /// changes first.
    pub(super) fn open_copy_file(&mut self, id: EntityId) {
        let file = copy_of(&self.world, id)
            .and_then(|c| self.world.get(c)?.link.as_ref().map(|l| l.file.clone()));
        let path = file.and_then(|file| {
            let library = self.library.as_ref()?;
            let entry = library.get(&AssetId::parse(&file)?)?;
            Some(library.root().join(&entry.path))
        });
        match path {
            Some(path) => self.leave(super::Leaving::Level(path)),
            None => self.message = Some("Its file isn't in the Library".to_string()),
        }
    }

    /// The ID of the open entity file, if what's open is one saved in the
    /// Library.
    fn open_file_id(&self) -> Option<String> {
        let library = self.library.as_ref()?;
        let path = self.path.as_ref()?;
        let relative = path.strip_prefix(library.root()).ok()?;
        let relative = relative.to_string_lossy().replace('\\', "/");
        library
            .at(&relative)?
            .id
            .as_ref()
            .map(|id| id.as_str().to_string())
    }

    /// Places a copy of the saved entity `dragged` at `place`, or in 3D where
    /// the view looks.
    pub(super) fn place_copy(&mut self, dragged: &super::library_panel::Dragged, place: [f32; 2]) {
        let in_3d = self.in_3d().then(|| self.new_place3());
        self.place_copy_at(dragged, place, in_3d);
    }

    /// Places a copy of the saved entity `dragged` at `place`, and `in_3d` in a
    /// 3D level, picked: one undo step. Refused, saying why, when it would hold
    /// a copy of itself.
    pub(super) fn place_copy_at(
        &mut self,
        dragged: &super::library_panel::Dragged,
        place: [f32; 2],
        in_3d: Option<game::in3d::V3>,
    ) {
        let (Some(id), Some(library)) = (&dragged.id, &self.library) else {
            return;
        };
        let file = id.as_str().to_string();
        // An entity file can't hold a copy of itself, nor of anything that
        // holds one of it.
        let mut visiting: Vec<String> = self.open_file_id().into_iter().collect();
        let (file_world, top) = match file_world(library, &file, &mut visiting) {
            Ok(found) => found,
            Err(why) => {
                self.message = Some(format!("Couldn't place {}: {why}", dragged.name));
                return;
            }
        };
        let name = if self.world.iter().any(|(_, e)| e.name == dragged.name) {
            super::selection::next_free_name(&self.world, &dragged.name)
        } else {
            dragged.name.clone()
        };
        let theirs = file_world.local(top);
        let at = theirs.map_or(Transform::at(place), |theirs| Transform {
            position: place,
            ..theirs
        });
        let copy = self.world.spawn(&name, at);
        if let (Some(entity), Some(_)) = (self.world.get_mut(copy), theirs) {
            entity.link = Some(Link {
                file,
                own: Vec::new(),
            });
        }
        if let Some(position) = in_3d
            && let Some(entity) = self.world.get_mut(copy)
        {
            let mut is = file_world.in3d(top).cloned().unwrap_or_default();
            is.position = position;
            entity.in3d = Some(Box::new(is));
        }
        self.world.graft(&file_world, top, copy);
        self.put_under_the_top(copy);
        let step = format!("Place {name}");
        self.commit(&step);
        self.selection.only(copy);
        self.message = Some(step);
    }

    /// Saves the entity `id`, with its children, as an entity file in the
    /// Library's open folder, named after it, and makes it a copy of the
    /// file where it stands: one undo step.
    pub(super) fn save_as_entity_file(&mut self, id: EntityId) {
        let Some(entity) = self.world.get(id) else {
            return;
        };
        if entity.in_copy {
            self.message = Some(format!(
                "{} comes from a copy's file: open that file to save part of it",
                entity.name
            ));
            return;
        }
        let name = entity.name.clone();
        let folder = self.library_folder().to_string();
        let Some(library) = &mut self.library else {
            self.message =
                Some("Saving an entity file needs a Library: choose a folder first".to_string());
            return;
        };
        // The entity and its children, as a world of their own: at its
        // middle, turned, sized and facing as it is.
        let mut alone = World::default();
        let at = self
            .world
            .local(id)
            .map_or(Transform::default(), |local| Transform {
                position: [0.0, 0.0],
                ..local
            });
        let top = alone.spawn(&name, at);
        if let Some(made) = alone.get_mut(top)
            && let Some(entity) = self.world.get(id)
        {
            // All of it: components, code and tags too. The level's own
            // grouping stays in the level.
            made.take_insides_of(entity);
            made.category = None;
        }
        let mut mapped = std::collections::BTreeMap::new();
        mapped.insert(id, top);
        let mut waiting: Vec<(EntityId, EntityId)> = self
            .world
            .get(id)
            .map(|e| e.children().iter().rev().map(|c| (*c, top)).collect())
            .unwrap_or_default();
        while let Some((child, parent)) = waiting.pop() {
            let Some(entity) = self.world.get(child) else {
                continue;
            };
            if entity.in_copy {
                continue;
            }
            let Some(local) = self.world.local(child) else {
                continue;
            };
            let made = alone.spawn_child(parent, &entity.name, local);
            if let Some(copy) = alone.get_mut(made) {
                copy.take_insides_of(entity);
                copy.category = None;
            }
            mapped.insert(child, made);
            waiting.extend(entity.children().iter().rev().map(|c| (*c, made)));
        }
        for (id, made) in &mapped {
            if let Some(stood) = self.world.stood(*id) {
                alone.hang_as(*made, &stood);
            }
            let Some(entity) = alone.get_mut(*made) else {
                continue;
            };
            if let Some(camera) = entity.camera.as_deref_mut() {
                camera.follows = camera.follows.and_then(|f| mapped.get(&f).copied());
                camera.stay_inside = camera.stay_inside.and_then(|m| mapped.get(&m).copied());
            }
            if let Some(follows) = entity.follows.as_deref_mut() {
                follows.path = follows.path.and_then(|p| mapped.get(&p).copied());
            }
            if let Some(joint) = entity.joint.as_deref_mut() {
                joint.to = joint.to.and_then(|to| mapped.get(&to).copied());
            }
            // Links within the family point at its own copies; links out of
            // it can't be kept in a file of its own.
            entity.links.retain_mut(|link| match mapped.get(&link.to) {
                Some(to) => {
                    link.to = *to;
                    true
                }
                None => false,
            });
        }
        let extension = crate::level_file::ENTITY_EXTENSION;
        let mut file_name = format!("{name}.{extension}");
        let mut n = 2;
        while library.root().join(&folder).join(&file_name).exists() {
            file_name = format!("{name} {n}.{extension}");
            n += 1;
        }
        let full = library.root().join(&folder).join(&file_name);
        if let Err(why) = crate::level_file::save(&full, &alone) {
            self.message = Some(format!("Couldn't save {file_name}: {why}"));
            return;
        }
        library.rescan();
        let relative = if folder.is_empty() {
            file_name.clone()
        } else {
            format!("{folder}/{file_name}")
        };
        let Some(file) = library
            .at(&relative)
            .and_then(|e| e.id.as_ref())
            .map(|i| i.as_str().to_string())
        else {
            self.message = Some(format!("Saved {file_name}, but the Library didn't find it"));
            return;
        };
        // Where it stands, it's now a copy of the file: its children the
        // file's.
        if let Some(entity) = self.world.get_mut(id) {
            entity.link = Some(Link {
                file,
                own: Vec::new(),
            });
        }
        for child in mapped.keys().filter(|c| **c != id) {
            if let Some(entity) = self.world.get_mut(*child) {
                entity.in_copy = true;
            }
        }
        let step = format!("Save {name} as an entity file");
        self.commit(&step);
        self.message = Some(format!("Saved {file_name}: {name} is now a copy of it"));
    }
}

#[cfg(test)]
#[path = "copies_tests.rs"]
mod tests;
