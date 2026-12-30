//! Lists of the entities with each kind of part the engine's own steps
//! work on, and of those with each tag, so a step looks only at those, not
//! at the whole level: flying projectiles, noticing zones, hearing clips'
//! events, moving cameras and game code's `World.tagged` each cost what
//! their own entities cost, whatever else the level holds (the scale study, 2026-12-10: walking 100,000 entities to find a
//! few cost 2.3 ms a tick).
//!
//! An entity is looked at again only once it changed: [`crate::world::World`]
//! marks each one changed (as it does for its grids) and the lists take the
//! marked ones in the next time they're asked. Each list keeps its entities
//! in the order of their slots, the order walking the whole level gives, so
//! every step does exactly what it did before, in the same order.

use crate::world::Entity;
use std::collections::{BTreeMap, BTreeSet};

/// A kind of part the engine's steps look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A look playing clips.
    Clips,
    /// A trigger zone.
    Zone,
    /// A projectile.
    Projectile,
    /// A camera.
    Camera,
    /// Something following a path.
    Follows,
    /// A camera area.
    CameraArea,
    /// A ready-made character.
    Character,
    /// A parallax layer.
    Parallax,
    /// Something playing an effect.
    Effect,
    /// Someone walking where they were sent.
    Walk,
    /// A light.
    Light,
    /// Something making a sound.
    Sound,
    /// Something leaving a trail.
    Trail,
    /// A body.
    Body,
    /// A Trace.
    Trace,
    /// A Joint.
    Joint,
    /// A zone that moves what's in it.
    Area,
    /// Bones gone limp.
    Limp,
    /// A skeleton.
    Skeleton,
    /// Strands.
    Strand,
    /// What breaks.
    Breaks,
    /// A shape in 3D.
    Shape3,
    /// A block in a 3D level.
    Block3,
    /// A model in a 3D level.
    Model3,
    /// A bit of something broken in a 3D level.
    Broken3,
    /// A shape in 3D that wears a material.
    Dressed3,
    /// Something fastened to a bone of a 3D model.
    OnBone3,
    /// Ground of hills in a 3D level.
    Ground3,
    /// A line in a 3D level.
    Line3,
    /// An area in a 3D level.
    Area3,
    /// A collider in a 3D level.
    Collider3,
    /// A body in a 3D level.
    Body3,
    /// A character in a 3D level.
    Character3,
    /// The sun of a 3D level.
    Sun3,
    /// Shines in 3D, besides the sun.
    Light3,
    /// A camera in 3D.
    Camera3,
}

impl Kind {
    /// Every kind, in order.
    const ALL: [Kind; 36] = [
        Kind::Clips,
        Kind::Zone,
        Kind::Projectile,
        Kind::Camera,
        Kind::Follows,
        Kind::CameraArea,
        Kind::Character,
        Kind::Parallax,
        Kind::Effect,
        Kind::Walk,
        Kind::Light,
        Kind::Sound,
        Kind::Trail,
        Kind::Body,
        Kind::Trace,
        Kind::Joint,
        Kind::Area,
        Kind::Limp,
        Kind::Skeleton,
        Kind::Strand,
        Kind::Breaks,
        Kind::Shape3,
        Kind::Block3,
        Kind::Model3,
        Kind::Broken3,
        Kind::Dressed3,
        Kind::OnBone3,
        Kind::Ground3,
        Kind::Line3,
        Kind::Area3,
        Kind::Collider3,
        Kind::Body3,
        Kind::Character3,
        Kind::Sun3,
        Kind::Light3,
        Kind::Camera3,
    ];

    /// Whether `entity` has this kind of part.
    fn of(self, entity: &Entity) -> bool {
        match self {
            Kind::Clips => entity.look.as_ref().is_some_and(|l| l.clips.is_some()),
            Kind::Zone => entity.zone.is_some(),
            Kind::Projectile => entity.projectile.is_some(),
            Kind::Camera => entity.camera.is_some(),
            Kind::Follows => entity.follows.is_some(),
            Kind::CameraArea => entity.camera_area.is_some(),
            Kind::Character => entity.character.is_some(),
            Kind::Parallax => entity.parallax.is_some(),
            Kind::Effect => entity.effect.is_some(),
            Kind::Walk => entity.walk.is_some(),
            Kind::Light => entity.light.is_some(),
            Kind::Sound => entity.sound.is_some(),
            Kind::Trail => entity.trail.is_some(),
            Kind::Body => entity.body.is_some(),
            Kind::Breaks => entity.breaks.is_some(),
            Kind::Strand => entity.strand.is_some(),
            Kind::Joint => entity.joint.is_some(),
            Kind::Skeleton => entity.skeleton.is_some(),
            Kind::Limp => entity.skeleton.as_ref().is_some_and(|s| s.limp.is_some()),
            Kind::Area => entity.zone.as_ref().is_some_and(|z| z.area.is_some()),
            Kind::Trace => entity.trace.is_some(),
            Kind::Shape3 => entity.in3d.as_ref().is_some_and(|i| i.shape.is_some()),
            Kind::Block3 => {
                let shape = entity.in3d.as_ref().and_then(|i| i.shape.as_ref());
                shape.is_some_and(|shape| shape.block.is_some())
            }
            Kind::OnBone3 => entity.in3d.as_ref().is_some_and(|i| !i.bone.is_empty()),
            Kind::Model3 => entity.in3d.as_ref().is_some_and(|i| i.model.is_some()),
            Kind::Dressed3 => {
                let shape = entity.in3d.as_ref().and_then(|i| i.shape.as_ref());
                shape.is_some_and(|shape| !shape.material.is_empty())
            }
            Kind::Broken3 => entity.in3d.as_ref().is_some_and(|i| i.broken.is_some()),
            Kind::Ground3 => entity.in3d.as_ref().is_some_and(|i| i.ground.is_some()),
            Kind::Line3 => entity.in3d.as_ref().is_some_and(|i| i.line.is_some()),
            Kind::Area3 => entity.in3d.as_ref().is_some_and(|i| i.area.is_some()),
            Kind::Collider3 => entity.in3d.as_ref().is_some_and(|i| i.collider.is_some()),
            Kind::Body3 => entity.in3d.as_ref().is_some_and(|i| i.body.is_some()),
            Kind::Character3 => entity.in3d.as_ref().is_some_and(|i| i.character.is_some()),
            Kind::Sun3 => entity.in3d.as_ref().is_some_and(|i| i.sun.is_some()),
            Kind::Light3 => entity.in3d.as_ref().is_some_and(|i| i.light.is_some()),
            Kind::Camera3 => entity.in3d.as_ref().is_some_and(|i| i.camera.is_some()),
        }
    }
}

/// The lists, and the slots marked changed since they were last brought up
/// to date.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kinds {
    /// The lists; none until first asked for, then built from the whole
    /// level once.
    lists: Option<Lists>,
    waiting: Vec<u32>,
    marked: Vec<bool>,
}

/// Each kind's slots and each tag's, in order, and the tags each slot had
/// when last looked at, so a slot whose tags change leaves the old ones.
#[derive(Debug, Clone)]
struct Lists {
    kinds: [BTreeSet<u32>; Kind::ALL.len()],
    /// The same in a row, for those asked for since they last changed.
    rows: [Option<Vec<u32>>; Kind::ALL.len()],
    tags: BTreeMap<String, BTreeSet<u32>>,
    tags_of: BTreeMap<u32, Vec<String>>,
    /// Which kinds each slot was filed under, a bit each.
    filed: Vec<u64>,
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            kinds: std::array::from_fn(|_| BTreeSet::new()),
            rows: std::array::from_fn(|_| None),
            tags: BTreeMap::new(),
            tags_of: BTreeMap::new(),
            filed: Vec::new(),
        }
    }
}

const _: () = assert!(Kind::ALL.len() <= u64::BITS as usize);

impl Lists {
    /// Puts `slot` in the lists `entity` belongs in, and takes it out of
    /// the rest.
    fn file(&mut self, slot: u32, entity: Option<&Entity>) {
        let kinds = Kind::ALL.iter().enumerate();
        let has = entity.map_or(0, |entity| {
            kinds.fold(0, |all, (n, each)| all | u64::from(each.of(entity)) << n)
        });
        if self.filed.len() <= slot as usize {
            self.filed.resize(slot as usize + 1, 0);
        }
        let had = std::mem::replace(&mut self.filed[slot as usize], has);
        // Most changes leave them all as they were.
        let mut changed = had ^ has;
        while changed != 0 {
            let n = changed.trailing_zeros() as usize;
            changed &= changed - 1;
            self.rows[n] = None;
            if has >> n & 1 == 1 {
                self.kinds[n].insert(slot);
            } else {
                self.kinds[n].remove(&slot);
            }
        }
        // Most changes (a move, a turn) leave the tags as they were.
        let unchanged = match (self.tags_of.get(&slot), entity) {
            (Some(old), Some(e)) => *old == e.tags,
            (None, Some(e)) => e.tags.is_empty(),
            (None, None) => true,
            (Some(_), None) => false,
        };
        if unchanged {
            return;
        }
        for tag in self.tags_of.remove(&slot).unwrap_or_default() {
            if let Some(list) = self.tags.get_mut(&tag) {
                list.remove(&slot);
                if list.is_empty() {
                    self.tags.remove(&tag);
                }
            }
        }
        if let Some(entity) = entity
            && !entity.tags.is_empty()
        {
            for tag in &entity.tags {
                self.tags.entry(tag.clone()).or_default().insert(slot);
            }
            self.tags_of.insert(slot, entity.tags.clone());
        }
    }
}

impl Kinds {
    /// The entity in `slot` may have changed.
    pub(crate) fn mark(&mut self, slot: usize) {
        if self.lists.is_none() {
            return;
        }
        if self.marked.len() <= slot {
            self.marked.resize(slot + 1, false);
        }
        if !self.marked[slot] {
            self.marked[slot] = true;
            self.waiting.push(slot as u32);
        }
    }

    /// The lists, brought up to date with `entity_at` (each slot's entity,
    /// if any; `slots` of them).
    fn current<'a>(
        &mut self,
        slots: usize,
        entity_at: impl Fn(usize) -> Option<&'a Entity>,
    ) -> &mut Lists {
        let lists = self.lists.get_or_insert_with(|| {
            let mut lists = Lists::default();
            for slot in 0..slots {
                if let Some(entity) = entity_at(slot) {
                    lists.file(slot as u32, Some(entity));
                }
            }
            lists
        });
        for slot in std::mem::take(&mut self.waiting) {
            if let Some(marked) = self.marked.get_mut(slot as usize) {
                *marked = false;
            }
            lists.file(slot, entity_at(slot as usize));
        }
        lists
    }

    /// Whether anything has a `kind` of part.
    pub(crate) fn any<'a>(
        &mut self,
        kind: Kind,
        slots: usize,
        entity_at: impl Fn(usize) -> Option<&'a Entity>,
    ) -> bool {
        let n = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        !self.current(slots, entity_at).kinds[n].is_empty()
    }

    /// The slots with a `kind` of part, in order.
    pub(crate) fn slots<'a>(
        &mut self,
        kind: Kind,
        slots: usize,
        entity_at: impl Fn(usize) -> Option<&'a Entity>,
    ) -> &[u32] {
        let n = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        let lists = self.current(slots, entity_at);
        lists.rows[n].get_or_insert_with(|| lists.kinds[n].iter().copied().collect())
    }

    /// The slots of the entities tagged `tag`, in order.
    pub(crate) fn tagged<'a>(
        &mut self,
        tag: &str,
        slots: usize,
        entity_at: impl Fn(usize) -> Option<&'a Entity>,
    ) -> Vec<u32> {
        self.current(slots, entity_at)
            .tags
            .get(tag)
            .map(|list| list.iter().copied().collect())
            .unwrap_or_default()
    }
}

/// The slots changed since they were last taken ([`crate::world::World::take_changed`]);
/// every one until the first time, and in a copy of the world.
#[derive(Debug, Default)]
pub(crate) struct Changed {
    known: bool,
    slots: Vec<u32>,
    marked: Vec<bool>,
}

impl Clone for Changed {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Changed {
    /// The entity in `slot` may have changed.
    pub(crate) fn mark(&mut self, slot: usize) {
        if !self.known {
            return;
        }
        if self.marked.len() <= slot {
            self.marked.resize(slot + 1, false);
        }
        if !self.marked[slot] {
            self.marked[slot] = true;
            self.slots.push(slot as u32);
        }
    }

    /// Those marked, letting them go; none when every slot counts.
    pub(crate) fn take(&mut self) -> Option<Vec<u32>> {
        if !std::mem::replace(&mut self.known, true) {
            return None;
        }
        let slots = std::mem::take(&mut self.slots);
        for slot in &slots {
            self.marked[*slot as usize] = false;
        }
        Some(slots)
    }
}

/// How many numbers each run of [`Stamps`] has.
const RUN: u64 = 1 << 32;

/// The next run of numbers not given to any world yet.
fn new_run() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static RUNS: AtomicU64 = AtomicU64::new(1);
    RUNS.fetch_add(1, Ordering::Relaxed) * RUN
}

/// When each slot last changed, as a number no other change has, in any world: a
/// copy goes on with numbers of its own. The later a change, the higher.
#[derive(Debug)]
pub(crate) struct Stamps {
    each: Vec<u64>,
    next: u64,
}

impl Default for Stamps {
    fn default() -> Self {
        Self {
            each: Vec::new(),
            next: new_run(),
        }
    }
}

impl Clone for Stamps {
    fn clone(&self) -> Self {
        Self {
            each: self.each.clone(),
            next: new_run(),
        }
    }
}

impl Stamps {
    /// The entity in `slot` may have changed.
    pub(crate) fn mark(&mut self, slot: usize) {
        if self.each.len() <= slot {
            self.each.resize(slot + 1, 0);
        }
        self.each[slot] = self.next;
        self.next += 1;
        if self.next.is_multiple_of(RUN) {
            self.next = new_run();
        }
    }

    /// When what's in `slot` last did.
    pub(crate) fn of(&self, slot: usize) -> u64 {
        self.each.get(slot).copied().unwrap_or(0)
    }
}

/// The lists as the world keeps them: behind a lock, so a world shared for
/// reading can still bring them up to date when asked, and copied with the
/// world.
#[derive(Debug, Default)]
pub(crate) struct Shared(std::sync::Mutex<Kinds>);

impl Shared {
    /// The lists, to change.
    pub(crate) fn get_mut(&mut self) -> &mut Kinds {
        self.0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The lists, locked while asked.
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Kinds> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Clone for Shared {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.lock().clone()))
    }
}
