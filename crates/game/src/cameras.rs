//! Cameras: what the game looks through. A camera is an entity with a
//! [`Camera`]: its place is the middle of the game's picture. The game
//! looks through the active one (the first ticked active, by number).
//!
//! Each tick, after game code, a camera that follows an entity moves
//! towards it ([`World::follow_cameras`]): not at all while the entity is
//! within its dead zone round the middle, then catching up in about its
//! smoothing's seconds, easing in and never going past; one told to stay
//! inside a tile map never shows past the map's edges, and a map smaller
//! than the picture stays in its middle.
//!
//! Game code shakes a camera ([`World::shake`]): by up to its intensity in
//! units, dying away over its seconds. Shakes add up. The shake moves only
//! what's seen ([`World::looking_at`]), never the camera's place, and is
//! worked out from the tick, so it's the same every Play and takes no
//! random numbers from game code.
//!
//! Game code also pans what's seen to a place and back ([`World::pan`]),
//! and zooms it ([`World::zoom_to`]). The camera goes on following beneath,
//! so panning back lands on what it follows, wherever that has got to.

use crate::world::{EntityId, World};

/// An entity's camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The one the game looks through: the first ticked, by number.
    pub active: bool,
    /// The entity it follows, if any.
    pub follows: Option<EntityId>,
    /// How far, across and up in units, what it follows can be from its
    /// middle before it moves.
    pub dead_zone: [f32; 2],
    /// About how many seconds it takes to catch up; 0 for at once.
    pub smoothing: f32,
    /// A tile map entity whose edges it never shows past, if any.
    pub stay_inside: Option<EntityId>,
    /// Kept inside the camera area what it follows is in (a platformer's
    /// rooms), moving to the next as that crosses into it.
    pub areas: bool,
    /// Where what it follows sits from the middle of the picture, across
    /// and up in units: `[-3, 0]` keeps the player left of the middle,
    /// seeing more ahead.
    pub offset: [f32; 2],
}

/// A camera area: a room the camera stays inside while what it follows is
/// in it. A box, upright however its entity is turned, `size` across and
/// up (at the entity's size 1), its middle `offset` from the entity's
/// place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraArea {
    /// Across and up, in units.
    pub size: [f32; 2],
    /// Its middle, from the entity's place.
    pub offset: [f32; 2],
    /// How long the camera takes to slide into it, in seconds: 0 cuts.
    pub slide: f32,
}

impl Default for CameraArea {
    fn default() -> Self {
        Self {
            size: [20.0, 11.25],
            offset: [0.0, 0.0],
            slide: 0.4,
        }
    }
}

/// The longest a camera may take to slide into an area, in seconds.
pub const LONGEST_SLIDE: f32 = 10.0;

/// A camera's room while the game runs: the area it's in, and its slide
/// into it, if sliding. Never saved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Room {
    area: Option<EntityId>,
    /// Where it slid from, how long it's slid, and for how long.
    slide: Option<([f32; 2], f32, f32)>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            active: true,
            follows: None,
            dead_zone: [1.0, 0.75],
            smoothing: 0.2,
            stay_inside: None,
            areas: false,
            offset: [0.0, 0.0],
        }
    }
}

/// The biggest dead zone a camera may have, each way, in units; also the
/// strongest shake.
pub const MOST_DEAD_ZONE: f32 = 1_000.0;

/// The longest a camera may take to catch up, in seconds.
pub const MOST_SMOOTHING: f32 = 10.0;

/// The furthest out and in the game's picture zooms: how many times as big
/// things look.
pub const ZOOMS: [f32; 2] = [0.1, 10.0];

/// Something sliding from one value to another, starting and ending gently.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slide<T> {
    from: T,
    to: T,
    gone: f32,
    seconds: f32,
}

impl<T: Copy> Slide<T> {
    fn new(from: T, to: T, seconds: f32) -> Self {
        Self {
            from,
            to,
            gone: 0.0,
            seconds: seconds.max(0.0),
        }
    }

    /// How far along it is, from 0 to 1.
    fn share(&self) -> f32 {
        if self.gone >= self.seconds {
            return 1.0;
        }
        eased(self.gone / self.seconds)
    }
}

/// `share` (0 to 1), starting and ending gently.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Where game code has panned the picture to, and how far it's zoomed.
/// A pan's ends are places, or none for where the camera itself is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Seeing {
    pan: Option<Slide<Option<[f32; 2]>>>,
    zoom: Option<Slide<f32>>,
    /// How much closer the moments playing have it, as a share, how far
    /// they lean it, across and up, and how far they shake it, in units.
    closer: f32,
    lean: [f32; 2],
    shake: f32,
}

impl Default for Felt {
    fn default() -> Self {
        Self {
            flash: None,
            stretch: [1.0, 1.0],
            moved: [0.0; 2],
        }
    }
}

/// What the moments playing do to an entity's look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Felt {
    /// A colour over it, by its see-through.
    pub flash: Option<[f32; 4]>,
    /// How much it's stretched, across and up.
    pub stretch: [f32; 2],
    /// How far it's shown from where it is, in units: on a moment's page,
    /// where nothing is really pushed.
    pub moved: [f32; 2],
}

/// One shake of a camera, while the game runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shake {
    camera: EntityId,
    intensity: f32,
    /// How long, in ticks.
    ticks: u64,
    /// The tick it started on.
    from: u64,
}

impl World {
    /// The camera the game looks through: the first, by number, with a
    /// camera ticked active.
    pub fn active_camera(&self) -> Option<EntityId> {
        self.having(crate::kinds::Kind::Camera)
            .into_iter()
            .filter(|id| {
                self.get(*id)
                    .and_then(|e| e.camera.as_deref().copied())
                    .is_some_and(|c| c.active)
            })
            .min()
    }

    /// Moves each camera that follows something, after a tick `seconds`
    /// long, for a picture `view` units across and up; a tile map's cells
    /// measured at `per_unit` pixels a unit. The cameras it moved.
    pub fn follow_cameras(&mut self, seconds: f32, view: [f32; 2], per_unit: f32) -> Vec<EntityId> {
        if let Some(pan) = &mut self.seeing.pan {
            pan.gone += seconds;
            if pan.gone >= pan.seconds && pan.to.is_none() {
                self.seeing.pan = None;
            }
        }
        if let Some(zoom) = &mut self.seeing.zoom {
            zoom.gone += seconds;
        }
        let view = view.map(|v| v / self.zoom());
        let cameras: Vec<(EntityId, Camera)> = self
            .having(crate::kinds::Kind::Camera)
            .into_iter()
            .filter_map(|id| Some((id, *self.get(id)?.camera.as_deref()?)))
            .collect();
        // Rooms of cameras removed are forgotten.
        if self.rooms.len() > cameras.len() {
            let kept: std::collections::BTreeSet<EntityId> =
                cameras.iter().map(|(id, _)| *id).collect();
            self.rooms.retain(|id, _| kept.contains(id));
        }
        let mut moved = Vec::new();
        for (id, camera) in cameras {
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            let mut at = placed.position;
            if let Some(target) = camera.follows.and_then(|t| self.world_transform(t)) {
                let catch = if camera.smoothing <= 0.0 {
                    1.0
                } else {
                    // About 95% of the way in `smoothing` seconds.
                    1.0 - (-3.0 * seconds / camera.smoothing).exp()
                };
                // What it follows, kept `offset` from the middle.
                let goals = [
                    target.position[0] - camera.offset[0],
                    target.position[1] - camera.offset[1],
                ];
                for ((now, goal), zone) in at.iter_mut().zip(goals).zip(camera.dead_zone) {
                    let gap = goal - *now;
                    let zone = zone.max(0.0);
                    if gap.abs() > zone {
                        let wanted = goal - zone * gap.signum();
                        *now += (wanted - *now) * catch;
                    }
                }
            }
            if camera.areas {
                at = self.keep_in_room(id, at, placed.position, camera.follows, seconds, view);
            }
            if let Some(bounds) = self.map_kept_to(&camera, per_unit) {
                at = kept_inside(at, bounds, view);
            }
            if at != placed.position && at.iter().all(|v| v.is_finite()) {
                let parent = self.get(id).and_then(|e| e.parent());
                let local = match parent.and_then(|p| self.world_transform(p)) {
                    Some(parent) => parent.into_local(at),
                    None => at,
                };
                if let Some(place) = self.place_mut(id) {
                    place.position = local;
                    moved.push(id);
                }
            }
        }
        moved
    }

    /// The box of the camera area on `id`, in the world.
    pub fn camera_area_box(&self, id: EntityId) -> Option<crate::grid::Area> {
        let area = self.get(id)?.camera_area?;
        let placed = self.world_transform(id)?;
        Some(crate::colliders::box_area(&placed, area.size, area.offset))
    }

    /// Where `camera`, wanting to be at `at` (it was at `was`), may be:
    /// inside the camera area what it follows (itself, for nothing) is in.
    /// Keeps the area it's in while that's still inside it, and stays in
    /// the last one when it's in none. Coming into another, it slides or
    /// cuts there, and game code is told on the next tick.
    fn keep_in_room(
        &mut self,
        camera: EntityId,
        at: [f32; 2],
        was: [f32; 2],
        follows: Option<EntityId>,
        seconds: f32,
        view: [f32; 2],
    ) -> [f32; 2] {
        let point = follows
            .and_then(|t| self.world_transform(t))
            .map_or(at, |t| t.position);
        let inside = |b: &crate::grid::Area| {
            point[0] >= b[0][0] && point[0] <= b[1][0] && point[1] >= b[0][1] && point[1] <= b[1][1]
        };
        let mut room = self.rooms.get(&camera).copied().unwrap_or_default();
        let still = room
            .area
            .and_then(|a| self.camera_area_box(a))
            .is_some_and(|b| inside(&b));
        if !still {
            let found = self
                .having(crate::kinds::Kind::CameraArea)
                .into_iter()
                .find(|a| self.camera_area_box(*a).is_some_and(|b| inside(&b)));
            if let Some(area) = found {
                let slide = self
                    .get(area)
                    .and_then(|e| e.camera_area)
                    .map_or(0.0, |a| a.slide);
                // The first room as the game starts is simply where it is.
                room.slide = (room.area.is_some() && slide > 0.0).then_some((was, 0.0, slide));
                room.area = Some(area);
                self.area_changes.push((camera, area));
            }
        }
        let Some(bounds) = room.area.and_then(|a| self.camera_area_box(a)) else {
            self.rooms.insert(camera, room);
            return at;
        };
        let mut goal = kept_inside(at, bounds, view);
        if let Some((from, gone, length)) = room.slide {
            let gone = gone + seconds;
            let share = (gone / length.max(f32::EPSILON)).clamp(0.0, 1.0);
            let eased = eased(share);
            goal = [
                from[0] + (goal[0] - from[0]) * eased,
                from[1] + (goal[1] - from[1]) * eased,
            ];
            room.slide = (share < 1.0).then_some((from, gone, length));
        }
        self.rooms.insert(camera, room);
        goal
    }

    /// The cameras that came into another area since this was last asked,
    /// each with the area, for game code's `CameraAreaChanged`.
    pub fn take_area_changes(&mut self) -> Vec<(EntityId, EntityId)> {
        std::mem::take(&mut self.area_changes)
    }

    /// Shakes `camera` (the active one if nothing) by up to `intensity`
    /// units, dying away over `ticks` ticks from `tick`. Whether there was
    /// a camera to shake.
    pub fn shake(
        &mut self,
        camera: Option<EntityId>,
        intensity: f32,
        ticks: u64,
        tick: u64,
    ) -> bool {
        let Some(camera) = camera
            .filter(|c| self.get(*c).is_some_and(is_camera))
            .or_else(|| self.active_camera())
            .or_else(|| self.camera3())
        else {
            return false;
        };
        if intensity.is_finite() && intensity > 0.0 && ticks > 0 {
            self.shakes.retain(|s| s.from + s.ticks > tick);
            self.shakes.push(Shake {
                camera,
                intensity: intensity.min(MOST_DEAD_ZONE),
                ticks,
                from: tick,
            });
        }
        true
    }

    /// Where the game looks as the level starts, for a picture `view` units
    /// big: its active camera on what it follows, kept in its camera area
    /// and its map. Nothing without an active camera.
    pub fn first_look(&self, view: [f32; 2], per_unit: f32) -> Option<[f32; 2]> {
        let id = self.active_camera()?;
        let camera = *self.get(id)?.camera.as_deref()?;
        let mut at = self.world_transform(id)?.position;
        let mut point = at;
        if let Some(target) = camera.follows.and_then(|t| self.world_transform(t)) {
            point = target.position;
            at = [0, 1].map(|n| point[n] - camera.offset[n]);
        }
        if camera.areas {
            let holds =
                |b: &crate::grid::Area| (0..2).all(|n| point[n] >= b[0][n] && point[n] <= b[1][n]);
            let area = self
                .having(crate::kinds::Kind::CameraArea)
                .into_iter()
                .filter_map(|a| self.camera_area_box(a))
                .find(holds);
            if let Some(area) = area {
                at = kept_inside(at, area, view);
            }
        }
        if let Some(bounds) = self.map_kept_to(&camera, per_unit) {
            at = kept_inside(at, bounds, view);
        }
        at.iter().all(|v| v.is_finite()).then_some(at)
    }

    /// The painted part of the map `camera` stays inside, if it does.
    fn map_kept_to(&self, camera: &Camera, per_unit: f32) -> Option<crate::grid::Area> {
        let map = self.get(camera.stay_inside?)?;
        let placed = self.world_transform(camera.stay_inside?)?;
        crate::tiles::painted_area(map.tiles.as_deref()?, &placed, per_unit)
    }

    /// Slides what's seen to the place `to` over `seconds`, or back to the
    /// camera for nothing. Whether there was a camera to pan.
    pub fn pan(&mut self, to: Option<[f32; 2]>, seconds: f32) -> bool {
        let Some(now) = self.panned() else {
            return false;
        };
        self.seeing.pan = match (self.seeing.pan, to) {
            (None, None) => None,
            (None, Some(_)) => Some(Slide::new(None, to, seconds)),
            (Some(_), _) => Some(Slide::new(Some(now), to, seconds)),
        };
        true
    }

    /// Zooms what's seen to `times` as big over `seconds`: 1 is as made.
    pub fn zoom_to(&mut self, times: f32, seconds: f32) {
        let times = times.clamp(ZOOMS[0], ZOOMS[1]);
        self.seeing.zoom = Some(Slide::new(self.own_zoom(), times, seconds));
    }

    /// How many times as big things look: 1 as made.
    pub fn zoom(&self) -> f32 {
        (self.own_zoom() * (1.0 + self.seeing.closer)).clamp(ZOOMS[0], ZOOMS[1])
    }

    /// What the moments playing did to what's seen is let go, before
    /// they're felt afresh.
    pub fn forget_felt(&mut self) {
        self.felt.clear();
        self.seeing.closer = 0.0;
        self.seeing.lean = [0.0; 2];
        self.seeing.shake = 0.0;
    }

    /// What a moment at `at`, on `on` if it's on an entity, does to what's
    /// seen now, on top of the others.
    pub fn feel(&mut self, at: [f32; 2], on: Option<EntityId>, feel: &crate::moments::Feel) {
        self.seeing.closer += feel.closer;
        self.seeing.shake += feel.shake;
        if feel.lean > 0.0
            && let Some([x, y]) = self.panned()
        {
            let (x, y) = (at[0] - x, at[1] - y);
            let far = x.hypot(y);
            if far > f32::EPSILON {
                let share = feel.lean.min(far) / far;
                self.seeing.lean[0] += x * share;
                self.seeing.lean[1] += y * share;
            }
        }
        if let Some(id) = on
            && (feel.on_it.is_some() || feel.stretch != [1.0, 1.0])
        {
            let felt = self.felt.entry(id).or_default();
            felt.flash = feel.on_it.or(felt.flash);
            felt.stretch[0] *= feel.stretch[0];
            felt.stretch[1] *= feel.stretch[1];
        }
    }

    /// Shows `id` moved by `by`, in units, without moving it.
    pub fn show_moved(&mut self, id: EntityId, by: [f32; 2]) {
        self.felt.entry(id).or_default().moved = by;
    }

    /// How far the moments playing move what's seen on `tick`: their lean,
    /// and their shake.
    pub fn felt_shift(&self, tick: u64) -> [f32; 2] {
        [0, 1].map(|axis| {
            let shake = self.seeing.shake;
            let shaken = if shake > 0.0 {
                shake * wobble(tick, u64::MAX, axis as u64)
            } else {
                0.0
            };
            self.seeing.lean[axis] + shaken
        })
    }

    /// What the moments playing do to the look of `id`, or of what it sits
    /// on; nothing while none plays on anything.
    pub fn felt(&self, id: EntityId) -> Option<Felt> {
        if self.felt.is_empty() {
            return None;
        }
        let mut at = Some(id);
        // Never more steps up than entities, however they're joined.
        for _ in 0..=self.len() {
            let now = at?;
            if let Some(felt) = self.felt.get(&now) {
                return Some(*felt);
            }
            at = self.get(now)?.parent();
        }
        None
    }

    /// The zoom game code asked for, moments aside.
    fn own_zoom(&self) -> f32 {
        // Slid by times, not by adding: in and out then go equally fast.
        self.seeing
            .zoom
            .map_or(1.0, |z| z.from * (z.to / z.from).powf(z.share()))
    }

    /// Whether a pan or a zoom is still on its way.
    pub fn camera_sliding(&self) -> bool {
        self.seeing.pan.is_some_and(|p| p.gone < p.seconds)
            || self.seeing.zoom.is_some_and(|z| z.gone < z.seconds)
    }

    /// Where the game looks, pans and all but without shakes; nothing
    /// without an active camera.
    pub fn panned(&self) -> Option<[f32; 2]> {
        let own = self.world_transform(self.active_camera()?)?.position;
        let Some(pan) = &self.seeing.pan else {
            return Some(own);
        };
        let (from, to) = (pan.from.unwrap_or(own), pan.to.unwrap_or(own));
        let share = pan.share();
        Some([0, 1].map(|n| from[n] + (to[n] - from[n]) * share))
    }

    /// How far a 3D level's camera is shaken on `tick`: turned down, round and
    /// over, in degrees.
    pub fn shaken3(&self, tick: u64) -> [f32; 3] {
        let Some(camera) = self.camera3() else {
            return [0.0; 3];
        };
        let mut by = [0.0; 3];
        if self.seeing.shake > 0.0 {
            by = [0, 1, 2].map(|axis| self.seeing.shake * wobble(tick, u64::MAX, axis));
        }
        for (n, shake) in self.shakes.iter().enumerate() {
            let size = shake.now(tick).filter(|_| shake.camera == camera);
            for (axis, value) in by.iter_mut().enumerate() {
                *value += size.unwrap_or(0.0) * wobble(tick, n as u64, axis as u64);
            }
        }
        by
    }

    /// Where the game looks on `tick`: the active camera's place, or where
    /// it's panned to, moved by its shakes; nothing without an active camera.
    pub fn looking_at(&self, tick: u64) -> Option<[f32; 2]> {
        let camera = self.active_camera()?;
        let mut at = self.panned()?;
        for (value, by) in at.iter_mut().zip(self.felt_shift(tick)) {
            *value += by;
        }
        for (n, shake) in self.shakes.iter().enumerate() {
            let Some(size) = shake.now(tick).filter(|_| shake.camera == camera) else {
                continue;
            };
            for (axis, value) in at.iter_mut().enumerate() {
                *value += size * wobble(tick, n as u64, axis as u64);
            }
        }
        Some(at)
    }
}

/// Whether `entity` is a camera, in 2D or 3D.
fn is_camera(entity: &crate::world::Entity) -> bool {
    let is = entity.in3d.as_deref();
    entity.camera.is_some() || is.is_some_and(|is| is.camera.is_some())
}

impl Shake {
    /// How far it shakes on `tick`, at most: nothing before or after it.
    fn now(&self, tick: u64) -> Option<f32> {
        let gone = tick.checked_sub(self.from).filter(|g| *g < self.ticks)?;
        let left = 1.0 - gone as f32 / self.ticks as f32;
        Some(self.intensity * left * left)
    }
}

/// `at`, moved so a picture `view` units big there shows nothing outside
/// `bounds`; in their middle where they're smaller than the picture.
fn kept_inside(mut at: [f32; 2], bounds: crate::grid::Area, view: [f32; 2]) -> [f32; 2] {
    for axis in 0..2 {
        let half = view[axis] / 2.0;
        let (low, high) = (bounds[0][axis] + half, bounds[1][axis] - half);
        at[axis] = if low > high {
            (bounds[0][axis] + bounds[1][axis]) / 2.0
        } else {
            at[axis].clamp(low, high)
        };
    }
    at
}

/// A number from -1 to 1 for `tick`, the same every time: a hash of the
/// tick, the shake and the axis.
fn wobble(tick: u64, shake: u64, axis: u64) -> f32 {
    let mut x = tick
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(shake.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(axis.wrapping_mul(0x94D0_49BB_1331_11EB));
    x ^= x >> 31;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^= x >> 32;
    (x as f64 / u64::MAX as f64 * 2.0 - 1.0) as f32
}

#[cfg(test)]
#[path = "cameras_tests.rs"]
mod tests;
