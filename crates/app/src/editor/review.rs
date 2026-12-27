//! The review list: changes made to the level while the game runs. Each
//! edit while playing (a move, a rename, a look, painted tiles, an entity
//! added or removed) is kept as one change: only what the edit changed,
//! never what the game itself did. Stop puts the level back as it was,
//! and the changes wait in the Changes tab, each to be kept (made in the
//! level, as an undo step) or thrown away (and Undo brings it back). A
//! change picked in the list picks what it changed, in the game too.

use super::cards3d::carried3;
use game::body::Body;
use game::cameras::Camera;
use game::clips::{Facing, Playing};
use game::colliders::Collider;
use game::in3d::In3d;
use game::parallax::Parallax;
use game::tiles::TileMap;
use game::world::{EntityId, Look, Transform, World};
use std::collections::HashMap;

/// One field of an entity, as an edit left it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Field {
    Name(String),
    /// The position across, and up: apart, so an edit that moved it one
    /// way doesn't keep where the game had moved it the other.
    Across(f32),
    Up(f32),
    Rotation(f32),
    Scale(f32),
    Mirrored(bool),
    /// Its look given or taken away, whole.
    Look(Option<Look>),
    /// One part of a look it had before and after: apart, so an edit to
    /// one part (a tint, say) never keeps the parts the game set (the clip
    /// playing, the way it faces).
    Picture(String),
    Tint([f32; 4]),
    Palette(Option<Box<str>>),
    Stretch([f32; 2]),
    Piece(Option<String>),
    /// Its clips given, taken away or swapped for another file's, whole.
    Clips(Option<Playing>),
    Clip(String),
    ClipLook(Option<String>),
    Facing(Facing),
    Tiles(Option<TileMap>),
    /// Cells of its tile map painted (or emptied, with none), the map
    /// otherwise the same: only those, so painting by hand while playing
    /// never keeps the cells the game painted.
    Cells(Vec<((i32, i32), Option<game::tiles::Painted>)>),
    Collider(Option<Collider>),
    /// Its body given, taken away or its settings changed, whole.
    Body(Option<Box<Body>>),
    /// Its camera given, taken away or changed, whole.
    Camera(Option<Camera>),
    /// Its parallax layer given, taken away or changed, whole.
    Parallax(Option<Parallax>),
    /// Its trigger zone given, taken away or changed, whole.
    Zone(Option<game::zones::Zone>),
    /// In a 3D level, its 3D part before the edit and after it, as set: only
    /// what differs between the two is kept.
    In3d(Box<In3d>, Box<In3d>),
    /// That part given or taken away, whole.
    WholeIn3d(Option<Box<In3d>>),
    Parent(Option<EntityId>),
}

/// What an edit did to one entity.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Edit {
    /// It was added, as it is.
    Added {
        name: String,
        local: Transform,
        look: Option<Box<Look>>,
        tiles: Option<Box<TileMap>>,
        collider: Option<Box<Collider>>,
        body: Option<Box<Body>>,
        camera: Option<Box<Camera>>,
        parallax: Option<Parallax>,
        zone: Option<game::zones::Zone>,
        in3d: Option<Box<In3d>>,
        parent: Option<EntityId>,
    },
    Removed,
    /// These of its fields changed, to these values.
    Changed(Vec<Field>),
}

/// One change made while playing: its name, as an undo step's, and what
/// it did to each entity it touched.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Change {
    pub(super) name: String,
    pub(super) edits: Vec<(EntityId, Edit)>,
}

/// What changed from `before` to `after`, entity by entity: those added
/// (parents before children), removed, and the fields changed.
pub(super) fn diff(before: &World, after: &World) -> Vec<(EntityId, Edit)> {
    let mut edits = Vec::new();
    for (id, now_local, now) in after.iter_placed() {
        let now_local = *now_local;
        let (Some(was), Some(was_local)) = (before.get(id), before.local(id)) else {
            edits.push((
                id,
                Edit::Added {
                    name: now.name.clone(),
                    local: now_local,
                    look: now.look.clone().map(Box::new),
                    tiles: now.tiles.clone(),
                    collider: now.collider.clone().map(Box::new),
                    body: settled(now.body.as_deref()),
                    camera: now.camera.clone(),
                    parallax: now.parallax,
                    zone: now.zone.clone(),
                    in3d: now.in3d.as_deref().map(|i| Box::new(i.settings())),
                    parent: now.parent(),
                },
            ));
            continue;
        };
        let mut fields = Vec::new();
        if was.name != now.name {
            fields.push(Field::Name(now.name.clone()));
        }
        if was_local.position[0] != now_local.position[0] {
            fields.push(Field::Across(now_local.position[0]));
        }
        if was_local.position[1] != now_local.position[1] {
            fields.push(Field::Up(now_local.position[1]));
        }
        if was_local.rotation != now_local.rotation {
            fields.push(Field::Rotation(now_local.rotation));
        }
        if was_local.scale != now_local.scale {
            fields.push(Field::Scale(now_local.scale));
        }
        if was_local.flip_x != now_local.flip_x {
            fields.push(Field::Mirrored(now_local.flip_x));
        }
        match (&was.look, &now.look) {
            (Some(was), Some(now)) => look_parts(was, now, &mut fields),
            (was, now) if was != now => fields.push(Field::Look(now.clone())),
            _ => {}
        }
        if was.tiles != now.tiles {
            fields.push(match (&was.tiles, &now.tiles) {
                (Some(was), Some(now))
                    if (&was.file, &was.picture, was.cell)
                        == (&now.file, &now.picture, now.cell) =>
                {
                    Field::Cells(now.cells_changed_since(was))
                }
                _ => Field::Tiles(now.tiles.as_deref().cloned()),
            });
        }
        if was.collider != now.collider {
            fields.push(Field::Collider(now.collider.clone()));
        }
        if was.body != now.body {
            let body = settled(now.body.as_deref());
            if settled(was.body.as_deref()) != body {
                fields.push(Field::Body(body));
            }
        }
        if was.camera != now.camera {
            fields.push(Field::Camera(now.camera.as_deref().copied()));
        }
        if was.parallax != now.parallax {
            fields.push(Field::Parallax(now.parallax));
        }
        if was.zone != now.zone {
            fields.push(Field::Zone(now.zone.clone()));
        }
        match (was.in3d.as_deref(), now.in3d.as_deref()) {
            (Some(was), Some(now)) if was != now => {
                let (was, now) = (was.settings(), now.settings());
                if was != now {
                    fields.push(Field::In3d(Box::new(was), Box::new(now)));
                }
            }
            (was, now) if was.is_some() != now.is_some() => {
                let now = now.map(|i| Box::new(i.settings()));
                fields.push(Field::WholeIn3d(now));
            }
            _ => {}
        }
        if was.parent() != now.parent() {
            fields.push(Field::Parent(now.parent()));
        }
        if !fields.is_empty() {
            edits.push((id, Edit::Changed(fields)));
        }
    }
    for (id, _) in before.iter() {
        if after.get(id).is_none() {
            edits.push((id, Edit::Removed));
        }
    }
    edits
}

/// A body as set on its card, without how it's moving in the game.
fn settled(body: Option<&Body>) -> Option<Box<Body>> {
    body.map(|b| Box::new(b.settings()))
}

/// The parts of a look that changed from `was` to `now`, each its own
/// field.
fn look_parts(was: &Look, now: &Look, fields: &mut Vec<Field>) {
    if was.picture != now.picture {
        fields.push(Field::Picture(now.picture.clone()));
    }
    if was.tint != now.tint {
        fields.push(Field::Tint(now.tint));
    }
    if was.palette != now.palette {
        fields.push(Field::Palette(now.palette.clone()));
    }
    if was.stretch != now.stretch {
        fields.push(Field::Stretch(now.stretch));
    }
    if was.piece != now.piece {
        fields.push(Field::Piece(now.piece.clone()));
    }
    match (&was.clips, &now.clips) {
        (Some(was), Some(now)) if was.file == now.file => {
            if was.clip != now.clip {
                fields.push(Field::Clip(now.clip.clone()));
            }
            if was.look != now.look {
                fields.push(Field::ClipLook(now.look.clone()));
            }
            if was.facing != now.facing {
                fields.push(Field::Facing(now.facing));
            }
        }
        (was, now) if was != now => fields.push(Field::Clips(now.clone())),
        _ => {}
    }
}

/// A change thrown away, for Undo to bring back: where it was in the list,
/// and how many undo steps had been made then.
#[derive(Debug, Clone)]
struct Thrown {
    place: usize,
    change: Change,
    steps: u64,
}

/// The review list, and what it needs while the game runs.
#[derive(Debug, Default)]
pub(super) struct Review {
    /// The changes waiting to be kept or thrown away, oldest first.
    pub(super) changes: Vec<Change>,
    /// The change picked in the list.
    pub(super) picked: Option<usize>,
    /// While the game runs: the level as the game and the edits recorded
    /// so far left it, so the next edit is told from the game's moves.
    seen: Option<World>,
    thrown: Vec<Thrown>,
    /// Entities added by kept changes: their number while playing, and in
    /// the level.
    made: HashMap<EntityId, EntityId>,
}

impl Review {
    /// The game starts from `world`.
    pub(super) fn start(&mut self, world: &World) {
        self.seen = Some(world.clone());
    }

    /// The game stops.
    pub(super) fn stop(&mut self) {
        self.seen = None;
    }

    /// Game code changed `id`'s transform, look or tiles to what they are
    /// in `world`: not an edit.
    pub(super) fn game_changed(&mut self, id: EntityId, world: &World) {
        let (Some(now), Some(local)) = (world.get(id), world.local(id)) else {
            return;
        };
        if let Some((entity, place)) = self.seen.as_mut().and_then(|w| w.parts_mut(id)) {
            *place = local;
            // Most only moved: the rest is copied only when it changed.
            if entity.look != now.look {
                entity.look.clone_from(&now.look);
            }
            if entity.tiles != now.tiles {
                entity.tiles.clone_from(&now.tiles);
            }
            if entity.collider != now.collider {
                entity.collider.clone_from(&now.collider);
            }
            if entity.body != now.body {
                entity.body.clone_from(&now.body);
            }
            if entity.in3d != now.in3d {
                entity.in3d.clone_from(&now.in3d);
            }
        }
    }

    /// After a tick: what the game took away is gone from what was seen
    /// too, so the next edit's change never counts it as the edit's own
    /// (Keep would take it out of the level).
    pub(super) fn game_removed(&mut self, world: &World) {
        let Some(seen) = &mut self.seen else {
            return;
        };
        if seen.len() <= world.len() && seen.iter().all(|(id, _)| world.get(id).is_some()) {
            return;
        }
        let gone: Vec<EntityId> = seen
            .iter()
            .map(|(id, _)| id)
            .filter(|id| world.get(*id).is_none())
            .collect();
        for id in gone {
            seen.despawn(id);
        }
    }

    /// An edit called `name` left the running game's level as `world`:
    /// it's kept as a change, unless it changed nothing.
    pub(super) fn record(&mut self, world: &World, name: &str) {
        let Some(seen) = &self.seen else {
            return;
        };
        let edits = diff(seen, world);
        self.seen = Some(world.clone());
        if !edits.is_empty() {
            self.changes.push(Change {
                name: name.to_string(),
                edits,
            });
        }
    }

    /// Takes change `n` out of the list, to keep.
    pub(super) fn take(&mut self, n: usize) -> Option<Change> {
        if n >= self.changes.len() {
            return None;
        }
        self.picked = None;
        Some(self.changes.remove(n))
    }

    /// Throws change `n` away; `steps` is how many undo steps have been
    /// made, so Undo knows whether it's still the last thing done.
    pub(super) fn throw_away(&mut self, n: usize, steps: u64) -> Option<String> {
        let change = self.take(n)?;
        let name = change.name.clone();
        self.thrown.push(Thrown {
            place: n,
            change,
            steps,
        });
        Some(name)
    }

    /// The change Undo would bring back: the last thrown away, if no undo
    /// step has been made since.
    pub(super) fn can_bring_back(&self, steps: u64) -> Option<&str> {
        self.thrown
            .last()
            .filter(|t| t.steps == steps)
            .map(|t| t.change.name.as_str())
    }

    /// Brings back the last change thrown away, where it was in the list.
    pub(super) fn bring_back(&mut self, steps: u64) -> Option<String> {
        self.can_bring_back(steps)?;
        let thrown = self.thrown.pop()?;
        let place = thrown.place.min(self.changes.len());
        let name = thrown.change.name.clone();
        self.changes.insert(place, thrown.change);
        self.picked = Some(place);
        Some(name)
    }

    /// Where an entity numbered `id` while playing is in the level.
    fn in_level(&self, id: EntityId) -> EntityId {
        self.made.get(&id).copied().unwrap_or(id)
    }

    /// Makes `change` in `level`: entities added are added anew, those
    /// removed are removed, and the fields changed are set. What can't be
    /// made (an entity already gone) is left.
    pub(super) fn apply(&mut self, change: &Change, level: &mut World) {
        for (id, edit) in &change.edits {
            match edit {
                Edit::Added {
                    name,
                    local,
                    look,
                    tiles,
                    collider,
                    body,
                    camera,
                    parallax,
                    zone,
                    in3d,
                    parent,
                } => {
                    let made = level.spawn(name, *local);
                    if let Some(entity) = level.get_mut(made) {
                        entity.look = look.as_deref().cloned();
                        entity.tiles.clone_from(tiles);
                        entity.collider = collider.as_deref().cloned();
                        entity.body.clone_from(body);
                        entity.camera.clone_from(camera);
                        entity.parallax = *parallax;
                        entity.zone.clone_from(zone);
                        entity.in3d.clone_from(in3d);
                    }
                    if let Some(parent) = parent {
                        let parent = self.in_level(*parent);
                        if level.get(parent).is_some() {
                            let _ = level.set_parent(made, Some(parent));
                        }
                    }
                    self.made.insert(*id, made);
                }
                Edit::Removed => {
                    let target = self.in_level(*id);
                    if level.get(target).is_some() {
                        level.despawn(target);
                    }
                }
                Edit::Changed(fields) => {
                    let target = self.in_level(*id);
                    for field in fields {
                        if let Field::Parent(parent) = field {
                            let parent = parent.map(|p| self.in_level(p));
                            if parent.is_none_or(|p| level.get(p).is_some()) {
                                let _ = level.set_parent(target, parent);
                            }
                            continue;
                        }
                        let Some((entity, place)) = level.parts_mut(target) else {
                            break;
                        };
                        match field {
                            Field::Name(name) => entity.name = name.clone(),
                            Field::Across(x) => place.position[0] = *x,
                            Field::Up(y) => place.position[1] = *y,
                            Field::Rotation(turn) => place.rotation = *turn,
                            Field::Scale(scale) => place.scale = *scale,
                            Field::Mirrored(flip) => place.flip_x = *flip,
                            Field::Look(look) => entity.look = look.clone(),
                            Field::Picture(picture) => {
                                if let Some(look) = &mut entity.look {
                                    look.picture.clone_from(picture);
                                }
                            }
                            Field::Tint(tint) => {
                                if let Some(look) = &mut entity.look {
                                    look.tint = *tint;
                                }
                            }
                            Field::Palette(palette) => {
                                if let Some(look) = &mut entity.look {
                                    look.palette.clone_from(palette);
                                }
                            }
                            Field::Stretch(stretch) => {
                                if let Some(look) = &mut entity.look {
                                    look.stretch = *stretch;
                                }
                            }
                            Field::Piece(piece) => {
                                if let Some(look) = &mut entity.look {
                                    look.piece.clone_from(piece);
                                }
                            }
                            Field::Clips(clips) => {
                                if let Some(look) = &mut entity.look {
                                    look.clips.clone_from(clips);
                                }
                            }
                            Field::Clip(clip) => {
                                if let Some(playing) =
                                    entity.look.as_mut().and_then(|l| l.clips.as_mut())
                                {
                                    playing.clip.clone_from(clip);
                                }
                            }
                            Field::ClipLook(shown) => {
                                if let Some(playing) =
                                    entity.look.as_mut().and_then(|l| l.clips.as_mut())
                                {
                                    playing.look.clone_from(shown);
                                }
                            }
                            Field::Facing(facing) => {
                                if let Some(playing) =
                                    entity.look.as_mut().and_then(|l| l.clips.as_mut())
                                {
                                    playing.facing = *facing;
                                }
                            }
                            Field::Tiles(tiles) => entity.tiles = tiles.clone().map(Box::new),
                            Field::Cells(cells) => {
                                if let Some(map) = &mut entity.tiles {
                                    for (at, tile) in cells {
                                        let name = tile.as_ref().map(|p| p.tile.as_str());
                                        let turn = tile.as_ref().map(|p| p.turn);
                                        map.set_turned(*at, name, turn.unwrap_or_default());
                                    }
                                }
                            }
                            Field::Collider(collider) => entity.collider = collider.clone(),
                            Field::Body(body) => entity.body.clone_from(body),
                            Field::Camera(camera) => entity.camera = camera.map(Box::new),
                            Field::Parallax(layer) => entity.parallax = *layer,
                            Field::Zone(zone) => entity.zone.clone_from(zone),
                            Field::In3d(before, after) => {
                                if let Some(own) = &mut entity.in3d {
                                    **own = carried3(own, before, after, false);
                                }
                            }
                            Field::WholeIn3d(whole) => entity.in3d.clone_from(whole),
                            Field::Parent(_) => {}
                        }
                    }
                }
            }
        }
    }

    /// The entities change `n` touched that are in `world` now, for
    /// picking: while playing, the game's; once stopped, the level's.
    pub(super) fn entities_of(&self, n: usize, world: &World) -> Vec<EntityId> {
        let running = self.seen.is_some();
        let Some(change) = self.changes.get(n) else {
            return Vec::new();
        };
        change
            .edits
            .iter()
            .filter(|(_, edit)| !matches!(edit, Edit::Removed))
            .filter(|(_, edit)| running || !matches!(edit, Edit::Added { .. }))
            .map(|(id, _)| if running { *id } else { self.in_level(*id) })
            .filter(|id| world.get(*id).is_some())
            .collect()
    }

    /// The names of what change `n` touched, as `world` or the change has
    /// them, for its row.
    pub(super) fn names_of(&self, n: usize, world: &World) -> Vec<String> {
        let Some(change) = self.changes.get(n) else {
            return Vec::new();
        };
        let mut names: Vec<String> = Vec::new();
        for (id, edit) in &change.edits {
            let name = match edit {
                Edit::Added { name, .. } => name.clone(),
                _ => match world.get(self.in_level(*id)) {
                    Some(entity) => entity.name.clone(),
                    None => continue,
                },
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// Forgets everything: a new level is shown.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
