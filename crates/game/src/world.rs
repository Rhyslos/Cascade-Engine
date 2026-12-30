//! The game's entities: things in the world, each with a place, a turn, a
//! size and a facing, and perhaps a parent. A child's place is kept
//! relative to its parent, so it moves, turns, grows and flips with it: a
//! hat on a head, a sword in a hand.

/// An entity, by its number. A number is never handed out again while
/// something might still hold it: one for a removed entity finds nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId {
    index: u32,
    generation: u32,
}

impl EntityId {
    /// The slot it lives in: what [`crate::history::History::commit_slots`]
    /// looks at.
    pub fn slot(&self) -> usize {
        self.index as usize
    }

    /// The number as one whole number, the same on every computer: the
    /// slot in the low 32 bits, the generation in the high.
    pub fn to_bits(self) -> u64 {
        (u64::from(self.generation) << 32) | u64::from(self.index)
    }

    /// Every entity that has lived or will live in `slot`, for looking among
    /// them in order.
    pub(crate) fn in_slot(slot: u32) -> std::ops::RangeInclusive<Self> {
        let first = Self {
            index: slot,
            generation: 0,
        };
        first..=Self {
            generation: u32::MAX,
            ..first
        }
    }

    /// The number [`EntityId::to_bits`] gave.
    pub fn from_bits(bits: u64) -> Self {
        Self {
            index: bits as u32,
            generation: (bits >> 32) as u32,
        }
    }
}

/// Where something is, how it's turned, how big and which way it faces:
/// relative to its parent for a child, to the world otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Its place, in units, y up.
    pub position: [f32; 2],
    /// Its turn, in radians, anticlockwise.
    pub rotation: f32,
    /// Its size: 1 as made.
    pub scale: f32,
    /// Mirrored left to right.
    pub flip_x: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self::at([0.0, 0.0])
    }
}

/// The sine and cosine of a turn, the same on every computer: none is the
/// common case, worked out without the sums.
pub(crate) fn turn(rotation: f32) -> (f32, f32) {
    if rotation == 0.0 {
        (0.0, 1.0)
    } else {
        let (sin, cos) = physics::maths::sine_and_cosine(f64::from(rotation));
        (sin as f32, cos as f32)
    }
}

/// How long `v` is, the same on every computer.
pub(crate) fn length([x, y]: [f32; 2]) -> f32 {
    (x * x + y * y).sqrt()
}

impl Transform {
    /// At `position`, unturned, as made, facing right.
    pub fn at(position: [f32; 2]) -> Self {
        Self {
            position,
            rotation: 0.0,
            scale: 1.0,
            flip_x: false,
        }
    }

    /// `child`, given relative to this, as the world sees it: mirrored if
    /// this is, then grown, turned and moved with it.
    pub fn then(&self, child: &Transform) -> Transform {
        let (x, rotation) = if self.flip_x {
            (-child.position[0], -child.rotation)
        } else {
            (child.position[0], child.rotation)
        };
        let (x, y) = (x * self.scale, child.position[1] * self.scale);
        let (sin, cos) = turn(self.rotation);
        Transform {
            position: [
                self.position[0] + x * cos - y * sin,
                self.position[1] + x * sin + y * cos,
            ],
            rotation: self.rotation + rotation,
            scale: self.scale * child.scale,
            flip_x: self.flip_x != child.flip_x,
        }
    }

    /// `world`, standing in the world, as something standing as this sees it:
    /// [`Self::then`] turned round, but for its size, which is kept as it's
    /// given.
    pub fn inside(&self, world: &Transform) -> Transform {
        let turned = world.rotation - self.rotation;
        Transform {
            position: self.into_local(world.position),
            rotation: if self.flip_x { -turned } else { turned },
            ..*world
        }
    }

    /// `world`, a point in the world, as something standing as this sees
    /// it: moved, turned, shrunk and mirrored back; [`Self::then`]'s
    /// position turned round.
    pub fn into_local(&self, world: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = turn(-self.rotation);
        let scale = if self.scale.abs() > f32::EPSILON {
            self.scale
        } else {
            1.0
        };
        let (dx, dy) = (world[0] - self.position[0], world[1] - self.position[1]);
        let x = (dx * cos - dy * sin) / scale;
        let y = (dx * sin + dy * cos) / scale;
        if self.flip_x { [-x, y] } else { [x, y] }
    }
}

/// A look's picture when it has none yet: the placeholder, the green
/// slime, shows instead, as it does for a picture that's missing.
pub const NO_PICTURE: &str = "";

/// What an entity looks like: a picture, by its name, perhaps one piece of
/// it, and a colour it's tinted.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The picture's name; [`NO_PICTURE`] for none yet.
    pub picture: String,
    /// Multiplied with each pixel: red, green, blue, see-through (0 to 1).
    pub tint: [f32; 4],
    /// A colour laid over each pixel after the tint, by its own
    /// see-through: none (0) as made; white at 0.8 flashes it nearly white.
    pub flash: [f32; 4],
    /// The piece of the picture it shows, by the piece's name, if the
    /// picture is cut into pieces; the whole picture if none.
    pub piece: Option<String>,
    /// The part of the picture it shows, cut out by hand (a sprite's
    /// Atlas): left, top, width and height in the picture's pixels, which
    /// are never more than 8,192 a side (kept small, as most entities have
    /// a look). Before its piece, when it has one; only this part is drawn.
    /// Read and set as whole numbers with [`Look::cut_part`] and
    /// [`Look::set_cut`].
    pub cut: Option<[u16; 4]>,
    /// The clips it plays, if any: its picture and piece then come from
    /// them, frame by frame, as the game's time goes on.
    pub clips: Option<crate::clips::Playing>,
    /// Stretched across and up, on top of its entity's size, from the
    /// middle of its feet: `[1, 1]` as made; a bar half full is `[0.5, 1]`.
    /// Only the picture: colliders and children keep the entity's size.
    pub stretch: [f32; 2],
    /// The project's palette it's drawn in, by name; its picture's own
    /// colours if none.
    pub palette: Option<Box<str>>,
    /// The only pieces of its picture that show, plain and going round, from
    /// its entity's place: a bit of something broken. All of it if none.
    pub shard: Option<std::sync::Arc<Shard>>,
}

/// The pieces of a picture that a bit of something broken shows.
pub type Shard = Vec<Vec<[f32; 2]>>;

/// The most a look is stretched either way.
pub const MOST_STRETCH: f32 = 1000.0;

impl Look {
    /// `picture`, whole and untinted.
    pub fn new(picture: &str) -> Self {
        Self {
            picture: picture.to_string(),
            tint: [1.0; 4],
            flash: [0.0; 4],
            piece: None,
            cut: None,
            clips: None,
            stretch: [1.0, 1.0],
            palette: None,
            shard: None,
        }
    }

    /// The part of the picture cut out by hand, if it's cut.
    pub fn cut_part(&self) -> Option<[u32; 4]> {
        self.cut.map(|cut| cut.map(u32::from))
    }

    /// Cuts it to `cut` of its picture (none: the whole picture), each
    /// number held to what a picture can be.
    pub fn set_cut(&mut self, cut: Option<[u32; 4]>) {
        self.cut = cut.map(|cut| cut.map(|v| u16::try_from(v).unwrap_or(u16::MAX)));
    }
}

/// One entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// Its name, as people see it. Its place is kept by the world, apart
    /// from this record ([`World::local`]).
    pub name: String,
    /// What it looks like, if it's seen.
    pub look: Option<Look>,
    /// Its tile map, if it has one: a grid of tiles from its place.
    pub tiles: Option<Box<crate::tiles::TileMap>>,
    /// What stops things moving through it, if anything.
    pub collider: Option<crate::colliders::Collider>,
    /// A camera the game can look through, if it is one.
    pub camera: Option<Box<crate::cameras::Camera>>,
    /// Its look as a parallax layer, moving with the camera at its own
    /// speed, if it is one.
    pub parallax: Option<crate::parallax::Parallax>,
    /// A trigger zone, if it is one: a place that blocks nothing and
    /// notices what comes in and goes out.
    pub zone: Option<crate::zones::Zone>,
    /// A projectile, if it is one: it flies the way it faces and says what it
    /// hits.
    pub projectile: Option<Box<crate::projectiles::Projectile>>,
    /// Its skeleton, if it has one: bones with pictures hung on them,
    /// from a skeleton file.
    pub skeleton: Option<Box<crate::skeletons::OnEntity>>,
    /// The effect it plays, by its file's key: particles where it stands,
    /// started as the game starts and played again as each round ends.
    pub effect: Option<String>,
    /// Whether its effect waits, starting nothing, until game code turns it
    /// on (`entity.effectOn`).
    pub effect_off: bool,
    /// Its light, shining where the level is dark.
    pub light: Option<Box<crate::lights::Light>>,
    /// Its trail: what it leaves behind it as it goes.
    pub trail: Option<Box<crate::trails::Trail>>,
    /// How it breaks: how hard a hit, into how many bits.
    pub breaks: Option<Box<crate::breaking::Breaks>>,
    /// Its strands: a rope, grass or a cape, for looks alone.
    pub strand: Option<Box<crate::strands::Strand>>,
    /// What it is in a 3D level, where it stands included.
    pub in3d: Option<Box<crate::in3d::In3d>>,
    /// Its Joint: what holds its body to another's, or to a place.
    pub joint: Option<Box<crate::joints::Joint>>,
    /// Its Trace: a line that says what's first in its way.
    pub trace: Option<Box<crate::traces::Trace>>,
    /// The sound it makes in the level.
    pub sound: Option<Box<crate::placed_sounds::PlacedSound>>,
    /// Its ready-made character: walking, jumping and falling by itself.
    pub character: Option<Box<crate::character::Character>>,
    /// Its body: it falls, stacks and is knocked about (`body.rs`).
    pub body: Option<Box<crate::body::Body>>,
    /// Its camera area: a room the camera stays inside.
    pub camera_area: Option<crate::cameras::CameraArea>,
    /// Its path: points another entity can follow.
    pub path: Option<crate::paths::Path>,
    /// The path it follows, and how.
    pub follows: Option<Box<crate::paths::Follows>>,
    /// The way it's walking to where game code sent it, while it is.
    pub walk: Option<Box<crate::routes::Walk>>,
    /// Words drawn on it in the world, if any.
    pub text: Option<Box<crate::texts::Text>>,
    /// How it's drawn among the rest: its draw layer, order and sort point
    /// (`drawing.rs`); with its parent, or on the default layer, for none.
    pub draw: Option<Box<crate::drawing::Draw>>,
    /// Its components written in code, in the order they were added: a
    /// module and the values chosen for its fields each.
    pub code: Vec<crate::code::Component>,
    /// Whether game code hid it: it isn't drawn, nor are its children,
    /// though it's still there (it moves, blocks and hears). Shown as made.
    pub hidden: bool,
    /// Whether it, and its children, keep running while the game is held
    /// still (a conversation's speaker, say): set by game code.
    pub keeps_running: bool,
    /// The category it's grouped under in the Level list, by name, if any:
    /// for an entity with no parent (a child goes with its parent). No part
    /// in the game.
    pub category: Option<String>,
    /// Its tags, by name: labels game code asks about (`hasTag`,
    /// `World.tagged`), from the project's list, each once.
    pub tags: Vec<String>,
    /// The links made in the editor from its events, each to a method of
    /// a component on an entity (step 39), in the order they were made.
    pub links: Vec<crate::links::Link>,
    /// Its link to a saved entity file, if it's a copy of one.
    pub link: Option<crate::copies::Link>,
    /// Whether it's one of a copy's children from the copy's file: never
    /// saved with the level, as the file has it.
    pub in_copy: bool,
    parent: Option<EntityId>,
    children: Vec<EntityId>,
}

impl Entity {
    /// Its collider, unless it's switched off.
    pub fn blocking(&self) -> Option<&crate::colliders::Collider> {
        self.collider.as_ref().filter(|c| c.on)
    }

    /// Its parent, if it has one.
    pub fn parent(&self) -> Option<EntityId> {
        self.parent
    }

    /// Its children, in the order they were given it.
    pub fn children(&self) -> &[EntityId] {
        &self.children
    }

    /// Takes everything `other` has but its name and its family (parent
    /// and children): its look, components, code, tags, links and the
    /// rest, so a copy misses nothing, now or as entities gain more.
    pub fn take_insides_of(&mut self, other: &Entity) {
        let name = std::mem::take(&mut self.name);
        let parent = self.parent;
        let children = std::mem::take(&mut self.children);
        *self = other.clone();
        self.name = name;
        self.parent = parent;
        self.children = children;
    }
}

/// The most tags an entity has.
pub const MOST_TAGS: usize = 32;

/// Why a parent can't be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentError {
    /// One of the two isn't in the world.
    Missing,
    /// The parent is the child, or one of its children's children: it
    /// would be its own grandparent.
    Loop,
}

/// Every entity in the game.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub(crate) slots: Vec<Slot>,
    /// Each slot's entity's place, relative to its parent if it has one:
    /// kept in one packed list beside the slots, the same length, so
    /// moving many things touches only their places, never their whole
    /// records. An emptied slot's place is left as it was, unused.
    pub(crate) places: Vec<Transform>,
    /// Each slot's links, in one more packed list the same length: whether
    /// something's there and which time round, its parent and whether it
    /// has children. Moving things, and the grids, walk these and the
    /// places, never the records.
    pub(crate) links: Vec<Link>,
    /// Slots emptied, to reuse.
    pub(crate) free: Vec<u32>,
    /// Where each entity is seen, kept current as entities change: what
    /// the view draws is found through it ([`World::seen_in`]).
    sights: Option<Box<crate::grid::Kept>>,
    /// Where each collider is, kept current the same way: what blocks is
    /// found through it ([`World::blocks_in`]).
    pub(crate) colliders: Option<Box<crate::grid::Kept>>,
    /// The cells found free or not by those who set off since anything that
    /// may block last changed, for the next to set off.
    pub(crate) known_cells: Option<Box<crate::routes::Known>>,
    /// The entities with each kind of part the engine's steps work on,
    /// kept current as entities change ([`World::having`]).
    kinds: crate::kinds::Shared,
    /// The entities changed since [`World::take_changed`] last gave them.
    changed: crate::kinds::Changed,
    /// When each slot last changed in any way but its 2D place.
    pub(crate) stamps: crate::kinds::Stamps,
    /// The physics, while anything in the world needs it (`bodies.rs`).
    /// Never copied with the world.
    pub(crate) bodies: crate::bodies::Lent,
    /// The 3D physics, while anything in a 3D level has a body. Never copied
    /// with the world.
    pub(crate) bodies3: crate::bodies3::Lent3,
    /// How gravity pulls in 3D, once game code has set it.
    pub(crate) pull3: Option<crate::in3d::V3>,
    /// What the physics is told, while the last seconds of play are kept
    /// (`recorder.rs`). Never copied with the world.
    pub(crate) recording: crate::recorder::Recording,
    /// It goes on from a saved game: what touches then began to before.
    pub(crate) goes_on: bool,
    /// How gravity pulls bodies: units a second each second, across and up.
    /// Never saved with a level: the project's settings give it.
    pub(crate) gravity: Gravity,
    /// The triangles of the project's models, for what shows one. Never saved.
    pub(crate) shells: std::sync::Arc<crate::in3d::Shells>,
    /// Where bones have what's fastened to them, each in its model. Never saved.
    pub(crate) hooks3: std::collections::BTreeMap<EntityId, crate::in3d::Place3>,
    /// Where models' bones are, kept till they move.
    pub(crate) bones3: crate::moves3::Bones3,
    /// What there is to hold on what's fastened to models' bones, by the model.
    /// Never saved.
    pub(crate) grips3: std::collections::BTreeMap<EntityId, Vec<crate::reaching3::Grip3>>,
    /// The project's pages of states, by their files' keys. Never saved.
    pub(crate) states3: std::sync::Arc<crate::moves3::Pages>,
    /// The project's materials.
    pub(crate) materials: crate::materials::Materials,
    /// The hits of materials being felt.
    pub(crate) felt_hits: crate::materials::Felt,
    /// What's heard sliding: who, on what sound, how loud.
    pub(crate) sliding: std::collections::BTreeMap<EntityId, (String, f32)>,
    /// What moving remembers about each entity between its moves (the
    /// one-way platforms it's dropping through), while the game runs;
    /// never saved.
    pub(crate) moves: crate::moving::Moves,
    /// The same for full movement (`mover.rs`): what each stands on, and
    /// what's beside it.
    pub(crate) feet: crate::mover::AllFeet,
    /// The pairs game code said never meet; saved with a game.
    pub(crate) never: crate::body_calls::Never,
    /// What's carried and pulled; what's carried is saved with a game.
    pub(crate) holds: crate::carrying::Holds,
    /// The areas as last looked at (`areas.rs`).
    pub(crate) areas: crate::areas::KnownAreas,
    /// How long the physics has gone on, for gusts to come and go by.
    pub(crate) area_time: f64,
    /// How much water runs through each opening in 3D now.
    pub(crate) runs3: std::collections::BTreeMap<EntityId, f32>,
    /// Hits that break something, and tiles, since they were last seen to.
    pub(crate) breaking: Vec<crate::breaking::Hit>,
    pub(crate) breaking3: Vec<crate::breaking3::Hit3>,
    pub(crate) tile_hits: Vec<((i32, i32), crate::breaking::Hit)>,
    pub(crate) broken_maps: Vec<EntityId>,
    /// The bits of what broke that go by themselves, and how long each has
    /// left, in seconds; saved with a game.
    pub(crate) lying: std::collections::BTreeMap<EntityId, f32>,
    /// How many things have broken, so no two break alike.
    pub(crate) broken_so_far: u64,
    /// Whose limb each limb is: a limb never meets its own.
    pub(crate) kin: std::collections::BTreeMap<EntityId, EntityId>,
    /// Whether things move by full movement rather than legacy movement.
    /// Never saved with a level: the project's settings say.
    pub(crate) full_movement: bool,
    /// How long a tick is, in seconds: 0 before the first.
    pub(crate) tick: f32,
    /// The cameras' shakes going on, while the game runs; never saved.
    pub(crate) shakes: Vec<crate::cameras::Shake>,
    /// Where game code has panned and zoomed the picture to, while the game
    /// runs; never saved.
    pub(crate) seeing: crate::cameras::Seeing,
    /// What the moments playing do to entities' looks; never saved.
    pub(crate) felt: std::collections::BTreeMap<EntityId, crate::cameras::Felt>,
    /// Each camera's room (its camera area) while the game runs; never
    /// saved.
    pub(crate) rooms: std::collections::BTreeMap<EntityId, crate::cameras::Room>,
    /// Cameras that came into another area, not yet told to game code.
    pub(crate) area_changes: Vec<(EntityId, EntityId)>,
    /// The steepest slope a walker can walk, in degrees, if the game sets
    /// one; [`crate::moving::STEEPEST`] otherwise. Never saved: the game's
    /// settings give it at each Play.
    pub(crate) steepest_slope: Option<f32>,
    /// Where the camera was as the level started; never saved with a level.
    pub(crate) camera_start: Option<[f32; 2]>,
    /// The project's draw layers ([`World::set_drawing`]). Never saved
    /// with a level: the project's settings give them.
    pub(crate) drawing: crate::drawing::Drawing,
    /// The level's categories, in order: names grouping entities in the
    /// editor's Level list, with no part in the game ([`Entity::category`]).
    pub categories: Vec<String>,
    /// The screens shown as the level starts, by name, in order.
    pub screens: Vec<String>,
    /// The music that starts with the level, if any.
    pub music: Option<LevelMusic>,
    /// How its picture is finished in 3D, if it is.
    pub look: Option<crate::look_files::LevelLook>,
    pub(crate) looks: crate::look_files::Looks,
    pub(crate) look_going: Option<crate::look_files::Going>,
    /// Code in this level: components written in code that are on no
    /// entity, running while the level is open. As the level starts
    /// playing they're put on an entity of their own
    /// ([`World::hold_level_code`]).
    pub level_code: Vec<crate::code::Component>,
    /// Whether the game is held still while it runs (game code's
    /// `World.hold`): what doesn't keep running ([`World::runs`]) stands
    /// where it is. Never saved here: the bridge keeps why it's held.
    pub held: bool,
}

/// How gravity pulls bodies, and whether game code said so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Gravity(pub(crate) [f32; 2], pub(crate) bool);

/// The world's gravity as made: about the ready-made character's own fall,
/// so things fall beside it as fast as it does.
pub const GRAVITY: [f32; 2] = [0.0, -50.0];

impl Default for Gravity {
    fn default() -> Self {
        Self(GRAVITY, false)
    }
}

/// A level's music: a sound file, by its name in `SoundFile`, looped as the
/// level starts, as game code's `Sound.playMusic` would.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelMusic {
    /// The sound's name (`Battle` for `battle.ogg`).
    pub sound: String,
    /// How loud: 0 silent, 1 as the file is, up to [`LevelMusic::LOUDEST`].
    pub volume: f32,
}

impl LevelMusic {
    /// The loudest a level's music may be, as for game code's sounds.
    pub const LOUDEST: f32 = 2.0;
}

/// One place for an entity: the entity in it now, if any, and how many
/// times it's been emptied, which makes old numbers for it find nothing.
/// A slot's links, kept beside its record (see [`World::links`]): copied
/// from it whenever it changes, so the two always agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Link {
    /// The slot's generation, as its record's.
    pub(crate) generation: u32,
    /// Its parent's slot, or [`NO_SLOT`].
    pub(crate) up: u32,
    /// Whether an entity is there.
    pub(crate) alive: bool,
    /// Whether it has children.
    pub(crate) parent_of: bool,
}

/// No slot: a link with no parent.
pub(crate) const NO_SLOT: u32 = u32::MAX;

impl Link {
    /// The links `slot` has, read from its record.
    pub(crate) fn of(slot: &Slot) -> Link {
        let entity = slot.entity.as_ref();
        Link {
            generation: slot.generation,
            up: entity.and_then(|e| e.parent).map_or(NO_SLOT, |p| p.index),
            alive: entity.is_some(),
            parent_of: entity.is_some_and(|e| !e.children.is_empty()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slot {
    pub(crate) generation: u32,
    pub(crate) entity: Option<Entity>,
}

/// The name of the entity the level's own code is put on as it plays.
pub const LEVEL_CODE: &str = "Level code";

impl World {
    /// Puts the level's own code ([`World::level_code`]) on a new entity of
    /// its own, named [`LEVEL_CODE`], as the level starts playing, so it
    /// runs, is saved and ends with the level as any entity's code does;
    /// that entity, if there was code to put on it.
    pub fn hold_level_code(&mut self) -> Option<EntityId> {
        if self.level_code.is_empty() {
            return None;
        }
        let code = std::mem::take(&mut self.level_code);
        let id = self.spawn(LEVEL_CODE, Transform::default());
        if let Some(entity) = self.get_mut(id) {
            entity.code = code;
        }
        Some(id)
    }

    /// Calls the module `was` by its new name `now` in every component and
    /// link, and in the level's own code. Whether any changed.
    pub fn rename_module(&mut self, was: &str, now: &str) -> bool {
        let ids: Vec<EntityId> = self.iter().map(|(id, _)| id).collect();
        let mut changed = false;
        let mut follow = |name: &mut String| {
            if name == was {
                *name = now.to_string();
                changed = true;
            }
        };
        for component in &mut self.level_code {
            follow(&mut component.module);
        }
        for id in ids {
            let has = self.get(id).is_some_and(|e| {
                e.code.iter().any(|c| c.module == was)
                    || e.links.iter().any(|l| l.module == was || l.from == was)
            });
            if !has {
                continue;
            }
            let Some(entity) = self.state_mut(id) else {
                continue;
            };
            for component in &mut entity.code {
                follow(&mut component.module);
            }
            for link in &mut entity.links {
                follow(&mut link.module);
                follow(&mut link.from);
            }
        }
        changed
    }

    /// Calls the variable (or with `event`, the event) `was` of the module
    /// `module` by its new name `now`: the values chosen for it, or the links
    /// from it. Whether any changed.
    pub fn rename_in_module(&mut self, module: &str, was: &str, now: &str, event: bool) -> bool {
        let mut changed = false;
        let mut values = |component: &mut crate::code::Component| {
            if !event
                && component.module == module
                && let Some(value) = component.values.remove(was)
            {
                component.values.insert(now.to_string(), value);
                changed = true;
            }
        };
        self.level_code.iter_mut().for_each(&mut values);
        let ids: Vec<EntityId> = self.iter().map(|(id, _)| id).collect();
        let mut linked = false;
        for id in ids {
            let has = self.get(id).is_some_and(|e| match event {
                false => (e.code.iter()).any(|c| c.module == module && c.values.contains_key(was)),
                true => (e.links.iter()).any(|l| l.from == module && l.event == was),
            });
            if !has {
                continue;
            }
            if let Some(entity) = self.state_mut(id) {
                entity.code.iter_mut().for_each(&mut values);
                for link in &mut entity.links {
                    if event && link.from == module && link.event == was {
                        link.event = now.to_string();
                        linked = true;
                    }
                }
            }
        }
        changed || linked
    }

    /// Renames the pieces of the picture `picture` (by key) its entities
    /// show, as `renames` says (old name to new): looks showing a piece of
    /// it, and tile maps of it. Whether any changed.
    pub fn rename_pieces(
        &mut self,
        picture: &str,
        renames: &std::collections::BTreeMap<String, String>,
    ) -> bool {
        let ids: Vec<EntityId> = self.iter().map(|(id, _)| id).collect();
        let mut changed = false;
        for id in ids {
            let Some(entity) = self.state_mut(id) else {
                continue;
            };
            if let Some(look) = entity.look.as_mut().filter(|l| l.picture == picture)
                && let Some(now) = look.piece.as_deref().and_then(|p| renames.get(p))
            {
                look.piece = Some(now.clone());
                changed = true;
            }
            let strand = entity.strand.as_deref_mut().and_then(|s| s.shows.as_mut());
            if let Some(shows) = strand.filter(|s| s.picture == picture)
                && let Some(now) = shows.piece.as_deref().and_then(|p| renames.get(p))
            {
                shows.piece = Some(now.clone());
                changed = true;
            }
            if let Some(map) = entity.tiles.as_deref_mut().filter(|m| m.picture == picture) {
                changed |= map.rename_tiles(renames);
                // Its floor tiles follow their new names.
                if let Some(collider) = entity.collider.as_mut() {
                    for tile in &mut collider.walked_over {
                        if let Some(now) = renames.get(tile.as_str()) {
                            *tile = now.clone();
                            changed = true;
                        }
                    }
                }
            }
        }
        changed
    }

    /// Adds an entity named `name` at `local` with no parent.
    pub fn spawn(&mut self, name: &str, local: Transform) -> EntityId {
        let entity = Entity {
            name: name.to_string(),
            look: None,
            tiles: None,
            collider: None,
            camera: None,
            parallax: None,
            zone: None,
            code: Vec::new(),
            hidden: false,
            keeps_running: false,
            category: None,
            tags: Vec::new(),
            projectile: None,
            skeleton: None,
            effect: None,
            effect_off: false,
            light: None,
            trail: None,
            breaks: None,
            strand: None,
            in3d: None,
            trace: None,
            joint: None,
            sound: None,
            path: None,
            follows: None,
            walk: None,
            camera_area: None,
            character: None,
            body: None,
            text: None,
            draw: None,
            links: Vec::new(),
            link: None,
            in_copy: false,
            parent: None,
            children: Vec::new(),
        };
        if let Some(index) = self.free.pop() {
            self.mark(index as usize);
            self.places[index as usize] = local;
            let slot = &mut self.slots[index as usize];
            slot.entity = Some(entity);
            self.links[index as usize] = Link::of(slot);
            return EntityId {
                index,
                generation: slot.generation,
            };
        }
        let index = u32::try_from(self.slots.len()).unwrap_or(u32::MAX);
        self.mark(index as usize);
        self.slots.push(Slot {
            generation: 0,
            entity: Some(entity),
        });
        self.places.push(local);
        self.links.push(Link::of(&self.slots[index as usize]));
        EntityId {
            index,
            generation: 0,
        }
    }

    /// Adds an entity as `parent`'s child, at `local` relative to it; with
    /// no parent if `parent` isn't in the world.
    pub fn spawn_child(&mut self, parent: EntityId, name: &str, local: Transform) -> EntityId {
        let child = self.spawn(name, local);
        // Only fails if the parent is missing: the child is then left alone.
        let _ = self.set_parent(child, Some(parent));
        child
    }

    /// The entity `id`, if it's in the world.
    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        let slot = self.slots.get(id.index as usize)?;
        (slot.generation == id.generation).then_some(slot.entity.as_ref()?)
    }

    /// The entity `id` to change, if it's in the world. It's marked as
    /// changed, so the grids of what's where look at it again.
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        self.mark(id.index as usize);
        self.slots.get_mut(id.index as usize)?.entity.as_mut()
    }

    /// The place of the entity `id` to set, if it's in the world: marked as
    /// moved only, so the grids of what's where box its branch again
    /// without measuring it (cheaper than [`World::get_mut`], which marks
    /// it changed in any way). For moving things: a step, a slide, a turn.
    pub fn place_mut(&mut self, id: EntityId) -> Option<&mut Transform> {
        if !self.lives(id) {
            return None;
        }
        self.unsettle(id.index as usize);
        if let Some(kept) = self.sights.as_mut() {
            kept.mark_moved(id.index as usize);
        }
        self.bodies.mark_moved(id.index);
        self.areas.mark_moved(id.index);
        self.recording.mark_moved(id.index);
        if let Some(kept) = self.colliders.as_mut() {
            kept.mark_moved(id.index as usize);
        }
        self.places.get_mut(id.index as usize)
    }

    /// Where the entity `id` is, relative to its parent if it has one; to
    /// the world otherwise.
    pub fn local(&self, id: EntityId) -> Option<Transform> {
        if !self.lives(id) {
            return None;
        }
        self.places.get(id.index as usize).copied()
    }

    /// Whether `id` is in the world, read from the packed links alone.
    pub(crate) fn lives(&self, id: EntityId) -> bool {
        self.links
            .get(id.index as usize)
            .is_some_and(|link| link.alive && link.generation == id.generation)
    }

    /// Copies `slot`'s links from its record again, after it changed.
    pub(crate) fn relink(&mut self, slot: usize) {
        if let (Some(record), Some(link)) = (self.slots.get(slot), self.links.get_mut(slot)) {
            *link = Link::of(record);
        }
    }

    /// Puts `record` in slot `n`, standing at `place`: all there was in it
    /// goes.
    pub(crate) fn put_slot(&mut self, n: usize, record: Slot, place: Transform) {
        while self.slots.len() <= n {
            self.slots.push(Slot {
                generation: 0,
                entity: None,
            });
            self.places.push(Transform::default());
            self.links.push(Link::of(&self.slots[self.slots.len() - 1]));
        }
        self.slots[n] = record;
        self.places[n] = place;
        self.relink(n);
        self.mark(n);
    }

    /// Whether the packed links agree with every record (for tests).
    #[cfg(test)]
    pub(crate) fn links_agree(&self) -> bool {
        self.links.len() == self.slots.len()
            && self
                .slots
                .iter()
                .zip(&self.links)
                .all(|(slot, link)| Link::of(slot) == *link)
    }

    /// The links of the entity in `slot` now, if there is one.
    pub(crate) fn link(&self, slot: usize) -> Option<Link> {
        self.links.get(slot).copied().filter(|link| link.alive)
    }

    /// The entity `id` and its place, both to change, if it's in the
    /// world: marked as changed in every way, as [`World::get_mut`] does.
    /// For changing its place and something else together.
    pub fn parts_mut(&mut self, id: EntityId) -> Option<(&mut Entity, &mut Transform)> {
        let slot = self.slots.get(id.index as usize)?;
        if slot.generation != id.generation || slot.entity.is_none() {
            return None;
        }
        self.mark(id.index as usize);
        let entity = self.slots[id.index as usize].entity.as_mut()?;
        let place = self.places.get_mut(id.index as usize)?;
        Some((entity, place))
    }

    /// The entity `id` to change only its running state, which no grid or
    /// list of parts looks at: how far a follower is along its path, a
    /// projectile's flight, a character's speed. Marks nothing, so it's
    /// cheap; anything else (its place, its look, its parts) is changed
    /// through [`World::place_mut`] or [`World::get_mut`], or the grids of
    /// what's where won't see it.
    pub fn state_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.entity.as_mut()
    }

    /// Marks the entity in `slot` as changed, for the grids of what's
    /// where: one changed without [`World::get_mut`], as undo does.
    pub(crate) fn mark(&mut self, slot: usize) {
        self.unsettle(slot);
        if let Some(kept) = self.sights.as_mut() {
            kept.mark(slot);
        }
        if let Some(kept) = self.colliders.as_mut() {
            kept.mark(slot);
        }
        self.kinds_mut().mark(slot);
        self.changed.mark(slot);
        self.stamps.mark(slot);
        self.bodies.mark(slot as u32);
        self.bodies3.mark(slot as u32);
        self.areas.mark(slot as u32);
        self.recording.mark(slot as u32);
    }

    /// Forgets the cells known free or not, as the entity in `slot` is about
    /// to change: but for a character alone, who never counts as in the way.
    fn unsettle(&mut self, slot: usize) {
        if self.known_cells.is_none() {
            return;
        }
        let entity = self.slots.get(slot).and_then(|s| s.entity.as_ref());
        if !entity.is_some_and(crate::routes::walks_alone) {
            self.known_cells = None;
        }
    }

    fn kinds_mut(&mut self) -> &mut crate::kinds::Kinds {
        self.kinds.get_mut()
    }

    /// The entities with a `kind` of part, in the order the whole level
    /// gives them: found through lists kept current as entities change,
    /// so asking costs what those entities cost, not the whole level.
    pub fn having(&self, kind: crate::kinds::Kind) -> Vec<EntityId> {
        let mut kinds = self.kinds.lock();
        let slots = kinds.slots(kind, self.slots.len(), |slot| {
            self.slots.get(slot)?.entity.as_ref()
        });
        let mut all = Vec::with_capacity(slots.len());
        all.extend(slots.iter().filter_map(|slot| self.at_slot(*slot as usize)));
        all
    }

    /// Whether any entity has a `kind` of part, without listing them.
    pub fn has_any(&self, kind: crate::kinds::Kind) -> bool {
        let mut kinds = self.kinds.lock();
        kinds.any(kind, self.slots.len(), |slot| {
            self.slots.get(slot)?.entity.as_ref()
        })
    }

    /// The entities changed in any way but their place since this was last
    /// asked: every one the first time, and in a copy of the world. For one
    /// asker, as asking lets them go.
    pub fn take_changed(&mut self) -> Vec<EntityId> {
        match self.changed.take() {
            None => self.iter().map(|(id, _)| id).collect(),
            Some(slots) => slots
                .into_iter()
                .filter_map(|slot| self.at_slot(slot as usize))
                .collect(),
        }
    }

    /// The entities tagged `tag`, in the order the whole level gives them,
    /// found through lists kept current as entities change.
    pub fn tagged(&self, tag: &str) -> Vec<EntityId> {
        let slots = {
            let mut kinds = self.kinds.lock();
            kinds.tagged(tag, self.slots.len(), |slot| {
                self.slots.get(slot)?.entity.as_ref()
            })
        };
        slots
            .into_iter()
            .filter_map(|slot| self.at_slot(slot as usize))
            .collect()
    }

    /// The entity in `slot` now, if there is one.
    pub(crate) fn at_slot(&self, slot: usize) -> Option<EntityId> {
        let link = self.link(slot)?;
        Some(EntityId {
            index: slot as u32,
            generation: link.generation,
        })
    }

    /// The entities seen within `area` of the world, in the order of their
    /// numbers, found through the grid of what's where: the cost is
    /// what's there, not the whole world. Each entity's box is what
    /// `area_of` gives for it, standing as the world sees it (none for one
    /// that isn't seen). Only entities changed since the last time are
    /// asked again, with their children; a `stamp` other than last time's
    /// says the boxes are worked out differently now (a picture has
    /// loaded, say), and asks every entity again.
    pub fn seen_in(
        &mut self,
        area: crate::grid::Area,
        stamp: u64,
        area_of: impl FnMut(EntityId, &Entity, &Transform) -> Option<crate::grid::Area>,
    ) -> Vec<EntityId> {
        let mut area_of = area_of;
        // Lent out of the world while it reads the world: a pointer moved,
        // not the whole grid copied.
        let mut sights = self.sights.take().unwrap_or_default();
        sights.update(self, stamp, &mut area_of);
        let found = sights.find(self, area, &mut area_of);
        self.sights = Some(sights);
        found
    }

    /// The colliders' kept grid, for tests to look inside.
    #[cfg(test)]
    pub(crate) fn kept_colliders(&self) -> &crate::grid::Kept {
        self.colliders.as_deref().expect("asked before")
    }

    /// How many entities there are.
    pub fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every entity, with its number.
    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &Entity)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            let entity = slot.entity.as_ref()?;
            Some((
                EntityId {
                    index: index as u32,
                    generation: slot.generation,
                },
                entity,
            ))
        })
    }

    /// Every entity with its number and its place, relative to its parent
    /// if it has one: for code that needs both.
    pub fn iter_placed(&self) -> impl Iterator<Item = (EntityId, &Transform, &Entity)> {
        self.slots
            .iter()
            .zip(&self.places)
            .enumerate()
            .filter_map(|(index, (slot, place))| {
                let entity = slot.entity.as_ref()?;
                Some((
                    EntityId {
                        index: index as u32,
                        generation: slot.generation,
                    },
                    place,
                    entity,
                ))
            })
    }

    /// What blocks within `area` of the world: each collider's box, and
    /// each painted cell of a tile map's collider, whose box meets it, in
    /// the order of their entities' numbers, then their cells (by row,
    /// then across). Found through the world's grid of colliders, so the
    /// cost is what's there. A tile map's cells are measured at
    /// `per_unit` pixels a unit, as they're drawn.
    pub fn blocks_in(
        &mut self,
        area: crate::grid::Area,
        per_unit: f32,
    ) -> Vec<crate::colliders::Block> {
        let mut found = Vec::new();
        self.blocks_into(area, per_unit, &mut found);
        found
    }

    /// As [`World::blocks_in`], into `found` (emptied first), so code that
    /// asks every tick can keep one list and never make a new one.
    pub fn blocks_into(
        &mut self,
        area: crate::grid::Area,
        per_unit: f32,
        found: &mut Vec<crate::colliders::Block>,
    ) {
        let mut colliders = self.lend_colliders(per_unit);
        self.blocks_with(&mut colliders, area, per_unit, found);
        self.colliders = Some(colliders);
    }

    /// The grid of colliders, up to date, out of the world to look much up
    /// in it at once: given back by setting `colliders`.
    pub(crate) fn lend_colliders(&mut self, per_unit: f32) -> Box<crate::grid::Kept> {
        let mut colliders = self.colliders.take().unwrap_or_default();
        let area_of = |_: EntityId, entity: &Entity, placed: &Transform| {
            crate::colliders::area_of(entity, placed, per_unit)
        };
        colliders.update(self, u64::from(per_unit.to_bits()), area_of);
        colliders
    }

    /// What blocks in `area`, as [`World::blocks_into`], found through
    /// `colliders` lent by the world.
    pub(crate) fn blocks_with(
        &self,
        colliders: &mut crate::grid::Kept,
        area: crate::grid::Area,
        per_unit: f32,
        found: &mut Vec<crate::colliders::Block>,
    ) {
        found.clear();
        // Each part near is checked exactly by `blocks`, once.
        let parts = colliders.parts_near(self, area);
        for (id, placed) in &parts {
            if let Some(entity) = self.get(*id) {
                crate::colliders::blocks(*id, entity, placed, area, per_unit, found);
            }
        }
        colliders.give_back(parts);
    }

    /// For each of `areas` in turn, the colliders meeting it: what a zone
    /// can hold. The grid of colliders is brought up to date once for
    /// them all, and tile maps and lines, which a zone never holds, aren't
    /// cut into cells.
    pub(crate) fn boxes_in_each(
        &mut self,
        areas: &[crate::grid::Area],
        per_unit: f32,
        found: &mut Vec<crate::shaped::Held>,
    ) {
        found.clear();
        let mut colliders = self.colliders.take().unwrap_or_default();
        colliders.update(self, u64::from(per_unit.to_bits()), |_, entity, placed| {
            crate::colliders::area_of(entity, placed, per_unit)
        });
        for (n, area) in areas.iter().enumerate() {
            colliders.each_near(self, *area, |id, placed| {
                let Some(entity) = self.get(id) else {
                    return;
                };
                let Some(collider) = entity.blocking() else {
                    return;
                };
                if matches!(
                    collider.shape,
                    crate::colliders::Shape::Tiles | crate::colliders::Shape::Line { .. }
                ) {
                    return;
                }
                if let Some(own) = crate::colliders::area_of(entity, placed, per_unit)
                    && crate::grid::meet(&own, area)
                {
                    let real = crate::shaped::Real::of(placed, collider);
                    found.push((n, id, own, real, collider.layers));
                }
            });
        }
        self.colliders = Some(colliders);
    }

    /// The box round every collider in the world, at `per_unit` pixels a
    /// unit; nothing if there are none.
    pub fn colliders_bounds(&mut self, per_unit: f32) -> Option<crate::grid::Area> {
        let mut colliders = self.colliders.take().unwrap_or_default();
        colliders.update(self, u64::from(per_unit.to_bits()), |_, entity, placed| {
            crate::colliders::area_of(entity, placed, per_unit)
        });
        let bounds = colliders.grid.bounds();
        self.colliders = Some(colliders);
        bounds
    }

    /// Gives `child` a new parent, or none. It keeps its local transform,
    /// so it jumps to the same place relative to the new parent.
    pub fn set_parent(
        &mut self,
        child: EntityId,
        parent: Option<EntityId>,
    ) -> Result<(), ParentError> {
        if self.get(child).is_none() {
            return Err(ParentError::Missing);
        }
        if let Some(parent) = parent {
            if self.get(parent).is_none() {
                return Err(ParentError::Missing);
            }
            let mut up = Some(parent);
            while let Some(at) = up {
                if at == child {
                    return Err(ParentError::Loop);
                }
                up = self.get(at).and_then(Entity::parent);
            }
        }
        let old = self.get(child).and_then(Entity::parent);
        if let Some(old) = old.and_then(|old| self.get_mut(old)) {
            old.children.retain(|c| *c != child);
        }
        if let Some(new) = parent.and_then(|p| self.get_mut(p)) {
            new.children.push(child);
        }
        if let Some(entity) = self.get_mut(child) {
            entity.parent = parent;
            // It's on no bone of what it isn't under any more.
            if let Some(is) = entity
                .in3d
                .as_deref_mut()
                .filter(|_| old.is_some() && old != parent)
            {
                is.bone.clear();
            }
        }
        for id in [Some(child), old, parent].into_iter().flatten() {
            self.relink(id.index as usize);
        }
        Ok(())
    }

    /// Removes `id` and all its children, and their children. Their
    /// numbers then find nothing.
    pub fn despawn(&mut self, id: EntityId) {
        let _ = self.set_parent(id, None);
        self.known_cells = None;
        let mut going = vec![id];
        while let Some(at) = going.pop() {
            let Some(slot) = self.slots.get_mut(at.index as usize) else {
                continue;
            };
            if slot.generation != at.generation {
                continue;
            }
            if let Some(entity) = slot.entity.take() {
                if let Some(kept) = self.sights.as_mut() {
                    kept.mark(at.index as usize);
                }
                if let Some(kept) = self.colliders.as_mut() {
                    kept.mark(at.index as usize);
                }
                self.kinds.get_mut().mark(at.index as usize);
                self.bodies.mark(at.index);
                self.bodies3.mark(at.index);
                self.areas.mark(at.index);
                self.recording.mark(at.index);
                going.extend(entity.children);
                slot.generation = slot.generation.wrapping_add(1);
                self.links[at.index as usize] = Link::of(slot);
                self.free.push(at.index);
            }
        }
    }

    /// Whether `id` runs now: always, unless the game is held still and
    /// neither it nor a parent keeps running.
    pub fn runs(&self, id: EntityId) -> bool {
        if !self.held {
            return true;
        }
        let mut at = Some(id);
        let mut steps = 0;
        while let Some(here) = at {
            let Some(entity) = self.get(here) else {
                return false;
            };
            if entity.keeps_running {
                return true;
            }
            steps += 1;
            if steps > self.slots.len() {
                return false;
            }
            at = entity.parent;
        }
        false
    }

    /// Whether `id` is hidden, or one of its parents is: hidden things
    /// aren't drawn.
    pub fn hidden(&self, id: EntityId) -> bool {
        let mut at = Some(id);
        let mut steps = 0;
        while let Some(here) = at {
            let Some(entity) = self.get(here) else {
                return false;
            };
            if entity.hidden {
                return true;
            }
            steps += 1;
            if steps > self.slots.len() {
                return false;
            }
            at = entity.parent;
        }
        false
    }

    /// Where `id` is as the world sees it: its local transform, carried
    /// through each of its parents in turn.
    pub fn world_transform(&self, id: EntityId) -> Option<Transform> {
        // From the top down, the way the grids place parts, so both give
        // the same place to the last bit; read from the packed lists alone.
        if !self.lives(id) {
            return None;
        }
        let first = self.links[id.index as usize];
        if first.up == NO_SLOT {
            // Most things have no parent: their place is the world's.
            return Some(self.places[id.index as usize]);
        }
        let mut few = [Transform::default(); 16];
        let mut more = Vec::new();
        let mut depth = 0;
        let mut at = id.index as usize;
        loop {
            let place = self.places[at];
            if depth < few.len() {
                few[depth] = place;
            } else {
                more.push(place);
            }
            depth += 1;
            match self.link(at) {
                Some(link) if link.up != NO_SLOT && self.link(link.up as usize).is_some() => {
                    at = link.up as usize;
                }
                _ => break,
            }
        }
        let local = |at: usize| {
            if at < few.len() {
                few[at]
            } else {
                more[at - few.len()]
            }
        };
        let mut transform = local(depth - 1);
        for at in (0..depth - 1).rev() {
            transform = transform.then(&local(at));
        }
        Some(transform)
    }
}

#[cfg(test)]
mod record_size {
    /// An entity's record stays small: the parts most entities never have
    /// (skeleton, tile map, character, path following, text, projectile,
    /// camera) are kept apart, so a level of many plain things doesn't
    /// pay for them.
    #[test]
    fn an_entitys_record_stays_small() {
        let size = std::mem::size_of::<super::Entity>();
        // 640 grew to 648 with a look's cut (step: sprites), which most
        // sprites have, so it's kept in the look rather than apart.
        // And to 664 with a look's palette, kept there for the same reason.
        // And to 672 with the way it walks, kept apart: a pointer is the least;
        // 680 with its light, 688 with its sound and 696 with its trail, the same.
        // 728 with its body, and what its collider is like to touch, the same.
        // 752 with the tags its collider never meets; 760 with its Trace;
        // 776 with the holes of a drawn collider; 784 with its joint;
        // 792 with what its zone does; 800 with its strands.
        // 808 with how it breaks; 816 with a bit's own piece of its picture;
        // 824 with its part in 3D, kept apart.
        assert!(size <= 824, "an entity's record is {size} bytes");
    }
}
