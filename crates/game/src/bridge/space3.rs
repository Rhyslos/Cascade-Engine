//! Game code in a 3D level: the library as a 3D game has it, made from the 2D
//! one with what's flat left out and what's 3D's own put in, and an entity's
//! place, turn, body and character there.

use super::context::{
    Context, change_entity, context, from_number, on_entity, real, to_number, wide,
};
use super::joints::{joint_of, keep as keep_joint};
use crate::asking3::{Asked3, Hit3, Of3, Thrown3};
use crate::body::HEAVIEST;
use crate::body_calls3::Hits;
use crate::hills::Brush;
use crate::in3d::{In3d, Place3, Turn3, V3, along, length};
use crate::joints::{Is, Joint};
use crate::joints3::About;
use crate::limp::Which;
use crate::solid3::Going3;
use crate::world::{EntityId, World};
use cas::mlua::{self, Lua};

/// A bone's own name, of the path code gives it by, after its model's.
fn last_of(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

/// What of the library a 3D game keeps, by name: anything not here is for flat
/// games.
const KEPT: &[&str] = &[
    "Entity",
    "Camera",
    "Action",
    "Input",
    "Tag",
    "EntityFile",
    "LevelFile",
    "World",
    "CameBack",
    "ScreenFile",
    "ScreenPart",
    "Screens",
    "TypingFinished",
    "ScreenLook",
    "Text",
    "Lang",
    "Language",
    "Conversation",
    "Speaker",
    "Dialogue",
    "DialogueStarted",
    "LineShown",
    "ChoicesShown",
    "DialogueEnded",
    "GraphicsMode",
    "Settings",
    "Feature",
    "Build",
    "Flow",
    "SoundFile",
    "Sound",
    "Material",
    "Moment",
    "Moments",
    "Animation",
    "FrameEvent",
    "Hitbox",
    "Bone",
];

/// What of an entity a 3D game keeps as it is.
const KEPT_OF_ENTITY: &[&str] = &[
    "Touched",
    "Parted",
    "Rested",
    "Woke",
    "Bumped",
    "Crushed",
    "JointBroke",
    "Frame",
    "AnimationEnded",
    "Struck",
    "StruckBy",
    "Dropped",
    "carried",
    "carriedBy",
    "drop",
    "passThrough",
    "jointOn",
    "jointTo",
    "motorSpeed",
    "motorStrength",
    "unjoin",
    "jointAngle",
    "jointLength",
    "jointPull",
    "jointAtLimit",
    "setJointLimits",
    "setJointSpring",
    "setJointBreaks",
    "inside",
    "Landed",
    "HitWall",
    "Jumped",
    "size",
    "parent",
    "visible",
    "soundOn",
    "keepsRunning",
    "characterOn",
    "layers",
    "children",
    "rest",
    "wake",
    "isResting",
    "touching",
    "touches",
    "isOnGround",
    "standsOn",
    "hitWall",
    "hasTag",
    "addTag",
    "removeTag",
    "get",
    "has",
    "all",
    "remove",
];

/// What `reachFor` is given: whose, which bone, where, and how it's turned there.
type Reached = (
    f64,
    String,
    f64,
    f64,
    f64,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

/// What of `World` a 3D game hasn't, though nothing about it is flat.
const NOT_OF_WORLD: &[&str] = &["tileMap", "setLight", "light", "setLook", "look", "visit"];

/// What an entity in 3D has of its own.
const OF_ENTITY: &str = "    -- Sent by an area as something that moves comes into it.
    event Entered(Entity who);
    -- Sent by an area as something goes out of it.
    event Exited(Entity who);
    -- Sent as it comes into an area.
    event EnteredZone(Entity zone);
    -- Sent as it goes out of an area.
    event LeftZone(Entity zone);
    -- Sent as something in its way holds up its body, which code moves only so hard.
    event HeldUp();
    -- Sent as a hit breaks it, just before it's gone: its bits are there already.
    event Broken();
    -- Where it is, in metres, across, up and forward; relative to its parent, if it has one.
    Vector3 position: [0, 0, 0];
    -- How it's turned, in degrees about x, y and z; relative to its parent, if it has one.
    Rotation turn: [0, 0, 0];
    -- Whether its body is part of the physics. Off, it's as if it had none, nor a collider.
    bool bodyOn: true;
    -- Whether its collider is solid.
    bool colliderOn: true;
    -- Holds its body still where it is; let go, it goes on as it was.
    bool frozen: false;
    -- The animation its model plays, or nothing to stand as it's made. Another is eased into;
    -- setting the one playing carries on, so it can be set every tick.
    Animation animation: nothing;
    -- How fast its animations go: 1 as made, 0 holds them still.
    float animationSpeed: 1;
    -- How far into its animation it is, in seconds.
    float animationAt: 0;
    -- Its ready-made character flies: nothing pulls it down, and it goes where the camera looks.
    bool characterFlies: false;
    -- Whether the game's seen through its camera. On, every other is off.
    bool cameraOn: true;
    -- How much its camera sees from top to bottom, in degrees.
    float cameraAngle: 50;
    -- How far off what it goes round its camera is: 0 sees with its eyes.
    float cameraFar: 4.5;
    -- Whether its light is lit.
    bool lightOn: true;
    -- How bright its light is a metre away: 1 as made.
    float lightBright: 1;
    -- How far its light reaches, in metres.
    float lightReach: 8;
    -- How wide its light's cone is, in degrees all across, forward from it: nothing for all round.
    float lightCone: nothing;
    -- Its light's colour.
    Colour lightColour: [1, 1, 1];
    -- Whether its Trace looks.
    bool traceOn: true;
    -- Where its Trace ends, from its own place: it goes along as the entity turns.
    Vector3 traceTo: [0, 0.5, 3];
    -- Its shape's colour.
    Colour colour: [1, 1, 1];
    -- How fast it goes, in metres a second. Set, its body goes that fast.
    Vector3 moving: [0, 0, 0];
    -- How fast it spins about each axis, in degrees a second. Set, its body does.
    Vector3 spinning: [0, 0, 0];
    -- What its body weighs, in tonnes. Set to nothing, what its shapes make it.
    float weight: 1;
    -- How hard its body pushes when code moves it, as the tonnes it could hold up: what's in its way
    -- can hold it up. Nothing for as hard as it takes.
    float pushStrength: nothing;
    -- Its body's share of the world's gravity: 0 floats, under 0 rises.
    float gravity: 1;
    -- What its collider is made of, as named in Project settings › Materials: its grip, bounce
    -- and weight, and how it's heard. Nothing for its own numbers.
    Material material: nothing;
    -- How well its collider grips: 0 is ice, 1 rubber.
    float grip: 0.6;
    -- How much of its speed something bounces off its collider with, from 0 to 1.
    float bounce: 0;
    -- Whether its area does what it does: water, wind, a pull.
    bool areaOn: true;
    -- How high the waves of its water get, in metres: a storm coming up.
    float waves: 0;
    -- How full of water its tank is, from 0 to 1: for an area that holds only so much.
    float howFull: 0;
    -- How much water runs through its opening, in cubic metres a second: under 0, against the way it faces.
    method float waterRuns() { return 0; }
    -- Knocks it once, as a hit does: the strength over its weight is how much faster it goes.
    -- Landing at a place in the world, it spins it too.
    method knock(Vector3 strength, Vector3 at: nothing) { }
    -- Knocks its body round once, about the way this goes.
    method knockRound(Vector3 strength) { }
    -- Pushes its body for this tick, as an engine does: use it in update.
    method pushOn(Vector3 strength, Vector3 at: nothing) { }
    -- Twists its body for this tick, about the way this goes: use it in update.
    method twist(Vector3 strength) { }
    -- Pushes it, in metres a second, as a hit knocks it back: its ready-made character, or its body.
    method push(Vector3 speed) { }
    -- How fast a place on it goes: spinning, its edges go faster than its middle.
    method Vector3 speedAt(Vector3 point) { return [0, 0, 0]; }
    -- Whether its ready-made character is swimming.
    method bool isSwimming() { return false; }
    -- Whether its ready-made character crouches, or has no room to stand up.
    method bool isCrouching() { return false; }
    -- Whether something in its way holds up its body, which code moves only so hard.
    method bool isHeldUp() { return false; }
    -- Breaks it into bits, more of them near a place in the world if one's given, and gives them.
    -- If its What breaks card says Only near, that's all that comes off.
    method Array(Entity) breakApart(int bits: 6, Vector3 at: nothing) { return []; }
    -- Slices it flat through a place in the world, facing a way: its parts, none if that misses it.
    method Array(Entity) slice(Vector3 at, Vector3 facing) { return []; }
    -- How deep under water its place is, in metres: 0 out of it.
    method float depth() { return 0; }
    -- Joins its body to another's as the two stand, or to the world where it is. At is where on it, and
    -- about which of its own ways it turns, a wheel's axle, or the way it slides or leans.
    method joinTo(Entity other: nothing, JointKind kind: JointKind.Pin, Vector3 at: [0, 0, 0], JointWay about: JointWay.Y) { }
    -- How far its ball joint leans from how it was joined, in degrees.
    method float jointLean() { return 0; }
    -- How far a ball joint lets it lean, in degrees, or nothing for any way; and how hard it is to turn.
    method setJointSwing(float lean: nothing, float stiff: 0) { }
    -- Steers its wheel, in degrees to the right.
    method steer(float degrees) { }
    -- Carries something whose body falls, its middle held at a place from its own. Walls still stop
    -- it, and the two pass through each other. It carries one thing at a time.
    method carry(Entity what, Vector3 at: [0, 1, 0.8]) { }
    -- Lets go of what it carries, going this fast: World.throwPath shows the way it will go.
    method toss(Vector3 speed) { }
    -- Pulls its body to a place in the world for this tick, as the mouse drags something: use it in
    -- update. Grip is where on it it's held: nothing for its middle.
    method pullTo(Vector3 place, Vector3 grip: nothing) { }
    -- Digs its Ground at a place in the world, so deep in the middle and less towards the edge of
    -- the radius; under 0, it heaps it up.
    method dig(Vector3 at, float radius, float deep) { }
    -- Levels its Ground round a place, to that place's height. Share 1 is all the way.
    method levelGround(Vector3 at, float radius, float share: 1) { }
    -- Makes a hole in its Ground round a place, or fills it again.
    method setHole(Vector3 at, float radius, bool on: true) { }
    -- How high its Ground is at a place, in the world: nothing in a hole or past its sides.
    method float groundAt(Vector3 at) { return nothing; }
    -- What it stands on is made of, or nothing: for footsteps.
    method Material groundMaterial() { return nothing; }
    -- What its Trace meets first now, or nothing.
    method Hit trace() { return nothing; }
    -- The first thing on the line between two places, itself left out, or nothing.
    method Hit lineTrace(Vector3 from, Vector3 to, Array(int) onLayers: nothing) { return nothing; }
    -- The first thing it would meet going this far, as a box round it, or nothing.
    method Hit sweep(Vector3 distance, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- How far what's solid of it is from another's, in metres: 0 when they touch.
    -- From place to place when either isn't solid.
    method float distanceTo(Entity other) { return 0; }
    -- Plays an animation of its model from its start, even one that's on, easing into it over so
    -- many seconds: nothing for as its Model card says.
    method play(Animation animation, float eases: nothing) { }
    -- Plays an animation over one bone and all that's on it, the rest going on as it was: a wave as
    -- it walks. One that goes round plays until entity.stopOver.
    method playOver(Animation animation, Bone bone) { }
    -- Asks its page of states for something, such as a jump: it waits a moment for an arrow it can take.
    method ask(Ask what) { }
    -- Has what's played over a bone ease out.
    method stopOver(Bone bone) { }
    -- Fastens something to one of its model's bones, such as a sword to a hand: it goes where the
    -- bone does, and is in nobody's way. At a place from the bone and turned so, as the model's own
    -- ways are at rest.
    method fasten(Entity what, Bone bone, Vector3 at: [0, 0, 0], Rotation turn: [0, 0, 0]) { }
    -- Lets go of something fastened to a bone: it stays where it is, on its own.
    method unfasten(Entity what) { }
    -- Has its head turn to look at a place in the level, as far as a neck goes: called again as that
    -- moves. What's behind it isn't looked at.
    method watch(Vector3 place) { }
    -- Has its head look where its animation has it again.
    method stopWatching() { }
    -- Has a hand, a foot, or another bone with two over it that bend, reach for a place in the
    -- level, turned so there from how it is at rest: called again as that moves.
    method reachFor(Bone bone, Vector3 place, Rotation turn: nothing) { }
    -- Has it go back to how it's played.
    method stopReaching(Bone bone) { }
    -- Gives all its bones over to the physics: it falls down limp, from the pose and speed it has.
    -- Stiff, from 0 to 1, is how much it pulls back towards its animation.
    method goLimp(float stiff: 0) { }
    -- Has one bone, and what hangs from it, go limp while the rest goes on: an arm, a tail.
    method loosen(Bone bone, float stiff: 0) { }
    -- Knocks a bone back, as a hit does: it and those round it bend with the blow, and go back to
    -- the animation in so many seconds.
    method stagger(Bone bone, Vector3 blow, float seconds: 0.6) { }
    -- Has its limp bones go back to its animation over so many seconds, on its feet where it lies:
    -- with the first animation if it lies on its back, and the second on its front. It says no, and
    -- lies on, where there's no room to stand.
    method bool getUp(float seconds: 0.5, Animation onBack: nothing, Animation onFront: nothing) { return false; }
    -- Whether any of its bones are limp.
    method bool isLimp() { return false; }
    -- A limp bone's body, to knock or hold it by, or nothing while it isn't limp.
    method Entity limb(Bone bone) { return nothing; }
    -- Turns a bone, in degrees about the model's own right, up and forward, from however its
    -- animation has it, and keeps it so: nothing hands it back.
    method turnBone(Bone bone, Rotation turn) { }
    -- Where a bone is in the world.
    method Vector3 bonePosition(Bone bone) { return [0, 0, 0]; }
    -- Where a place of its own is in the world: `[0, 0, 1]` is a metre ahead of it.
    method Vector3 toWorld(Vector3 own) { return [0, 0, 0]; }
    -- Where a place in the world is as it sees it.
    method Vector3 toOwn(Vector3 place) { return [0, 0, 0]; }
";

/// The state of what a game's pages of states can be asked for.
pub(super) fn ask_state(names: &[String]) -> String {
    let all = super::library::options(names, "NothingToAskForYet");
    format!("-- What the game's pages of states can be asked for.\nexport state Ask = [{all}];\n")
}

/// The game's looks for the picture, by the names of their files.
pub(super) fn look_state(names: &[String]) -> String {
    let all = super::library::options(names, "NoLooksYet");
    format!(
        "-- The game's looks for its picture, by the names of their files.\nexport state Look = [{all}];\n"
    )
}

/// What `World` in 3D has of its own.
const OF_WORLD: &str =
    "    -- Makes one of the game's saved entities at a place, and gives it back.
    method Entity make(EntityFile file, Vector3 at) { return nothing; }
    -- Every entity with a tag no farther from a place than this, nearest first.
    method Array(Entity) within(Vector3 at, float distance, Tag tag) { return []; }
    -- The entity with a tag nearest a place, or nothing.
    method Entity nearest(Vector3 at, Tag tag) { return nothing; }
    -- How gravity pulls bodies, in metres a second faster each second.
    method Vector3 gravity() { return [0, -20, 0]; }
    -- How high the water is over or under a place, waves and all, or nothing where there's none.
    method float waterAt(Vector3 at) { return nothing; }
    -- Lifts the water round a place, as something falling in does, and ripples go out from there:
    -- under 0, it's pressed down. Whether there's water there.
    method bool stirWater(Vector3 at, float radius: 0.5, float high: 0.3) { return false; }
    -- Sets how gravity pulls bodies.
    method setGravity(Vector3 pull) { }
    -- The look the picture has, or is on its way to, or nothing.
    method Look look() { return nothing; }
    -- Gives the picture a look, over a number of seconds, or takes it off with nothing.
    method setLook(Look chosen, float seconds: 0) { }
    -- Pushes everything out from a place at once, hardest at its middle; walls shelter what's behind them. What it pushed.
    method Array(Entity) blast(Vector3 at, float radius, float strength, bool sheltered: true) { return []; }
    -- The way something thrown from a place at a speed goes, until it meets something: a point a tick.
    method Array(Vector3) throwPath(Vector3 from, Vector3 speed, float seconds: 1, float gravityShare: 1, float radius: 0, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return []; }
";

/// What `Input` in 3D has of its own.
const OF_INPUT: &str = "    -- Where the mouse points: on the first solid thing under it, or a kilometre off. While the
    -- game holds the mouse, it's the middle of the picture that points.
    method Vector3 pointer() { return [0, 0, 0]; }
    -- What the mouse points at: the first solid thing under it, or nothing.
    method Hit pointed() { return nothing; }
";

/// What of `Camera` a 3D game keeps as it is.
const KEPT_OF_CAMERA: &[&str] = &["zoom", "isMoving", "flash", "fadeOut", "fadeIn"];

/// What `Camera` has of its own in 3D.
const OF_CAMERA: &str = "    -- Where it is, in the world.
    method Vector3 position() { return [0, 0, 0]; }
    -- How it's turned.
    method Rotation turn() { return [0, 0, 0]; }
    -- Shakes the camera by up to this many degrees, dying away over the seconds.
    method shake(float intensity, float seconds, Entity camera: nothing) { }
";

/// What `Sound` has of its own in 3D.
const OF_SOUND: &str = "    -- Plays a sound once at a place in the world.
    method playAt(SoundFile sound, Vector3 at, float volume: 1) { }
";

/// What `Moments` has of its own in 3D.
const OF_MOMENTS: &str =
    "    -- Plays a moment at a place in the world. Strength 2 is twice as strong.
    method play(Moment moment, Vector3 at, float strength: 1) { }
    -- Plays a moment on an entity: it's what flashes and is squashed, and it's pushed
    -- away from the place the hit came from, if there's one.
    method playOn(Moment moment, Entity who, Vector3 from: nothing, float strength: 1) { }
";

/// The modules only a 3D game has.
const OWN: &str = "-- What a joint is: what the two it joins can still do.
export state JointKind = [Pin, Ball, Rod, Rope, Elastic, Slider, Weld, Wheel, Pull];

-- Which of an entity's own ways a joint goes by.
export state JointWay = [X, Y, Z];

-- How two things came together, as `Bumped` tells it.
export module Bump {
    -- Where they met, in the world.
    Vector3 point: [0, 0, 0];
    -- Which way what was bumped into faces there.
    Vector3 normal: [0, 0, 0];
    -- How fast they came together, in metres a second.
    float speed: 0;
    -- How hard: the weight it stopped, times how fast.
    float strength: 0;
    -- What the other is made of there, or nothing.
    Material material: nothing;
}

-- What a line met: where, which way it faces there, and how far along; its `entity` is what
-- it met.
export module Hit {
    -- Where, in the world.
    Vector3 point: [0, 0, 0];
    -- Which way what it met faces there.
    Vector3 normal: [0, 0, 0];
    -- How far along the line it is, in metres.
    float distance: 0;
    -- What it's made of, or nothing.
    Material material: nothing;
    -- Which bone of its model, for one with limbs that go limp, or nothing: `hit.bone == Bone.Hero.Head`.
    Bone bone: nothing;
}

-- What's solid, asked from anywhere in the world. On some layers only, if they're given, and but for a list
-- of entities.
export single module Colliders {
    -- The first thing on the line between two places, or nothing.
    method Hit lineTrace(Vector3 from, Vector3 to, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- Everything on the line between two places, the nearest first.
    method Array(Hit) lineTraceAll(Vector3 from, Vector3 to, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return []; }
    -- The first thing a ball meets going from one place to another, or nothing.
    method Hit sweepBall(Vector3 from, Vector3 to, float radius, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- The first thing a box meets going from one place to another, or nothing.
    method Hit sweepBox(Vector3 from, Vector3 to, Vector3 size, Rotation turn: nothing, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- Everything that overlaps a ball.
    method Array(Entity) inBall(Vector3 middle, float radius, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return []; }
    -- Everything that overlaps a box.
    method Array(Entity) inBox(Vector3 middle, Vector3 size, Rotation turn: nothing, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return []; }
    -- The nearest place on anything within a distance, or nothing.
    method Hit nearest(Vector3 point, float distance, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- The nearest place to this one, within a distance, where a box this size can stand, or nothing.
    method Vector3 freePlace(Vector3 near, Vector3 size, float distance, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
}

";

/// The name of what `line` declares: the last word before its `:`, `;`, `(` or
/// ` {`, or of a list of options before its `=`.
fn declared(line: &str) -> &str {
    let end = line.find([':', ';', '(', '{', '=']).unwrap_or(line.len());
    // An array's own brackets come before its name.
    let head = match line[..end].rsplit(' ').next() {
        Some("Array") => {
            let rest = &line[end..];
            let from = end + rest.find(')').map_or(0, |n| n + 1);
            let end = line[from..]
                .find([':', ';', '(', '{', '='])
                .map_or(line.len(), |n| from + n);
            &line[from..end]
        }
        _ => &line[..end],
    };
    head.trim().rsplit(' ').next().unwrap_or_default()
}

/// What each module of a library has, by name.
pub(super) fn members(library: &str) -> Vec<(String, Vec<String>)> {
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    let mut is_inside = false;
    for line in library.lines() {
        let member = line.trim_start();
        if line == "}" {
            is_inside = false;
        } else if line.starts_with("export") && line.ends_with('{') {
            found.push((declared(line).to_string(), Vec::new()));
            is_inside = true;
        } else if is_inside
            && !member.starts_with("--")
            && let Some((_, names)) = found.last_mut()
        {
            names.push(declared(member).to_string());
        }
    }
    found
}

/// The library of a 3D game, from that of a flat one with the same names.
pub(super) fn library(flat: &str) -> String {
    let mut made = String::with_capacity(flat.len());
    let mut said = String::new();
    let mut inside: Option<(&str, bool)> = None;
    for line in flat.lines() {
        let whole = |said: &mut String| {
            said.push_str(line);
            said.push('\n');
        };
        if let Some((module, kept)) = inside {
            let member = line.trim_start();
            if line == "}" {
                if kept {
                    made.push_str(match module {
                        "Entity" => OF_ENTITY,
                        "World" => OF_WORLD,
                        "Input" => OF_INPUT,
                        "Camera" => OF_CAMERA,
                        "Sound" => OF_SOUND,
                        "Moments" => OF_MOMENTS,
                        _ => "",
                    });
                    made.push_str("}\n");
                }
                said.clear();
                inside = None;
                continue;
            }
            whole(&mut said);
            if member.starts_with("--") || !(line.ends_with(';') || line.ends_with('}')) {
                continue;
            }
            let name = declared(member);
            let stays = match module {
                "Entity" => KEPT_OF_ENTITY.contains(&name),
                "World" => !member.contains("Vector2") && !NOT_OF_WORLD.contains(&name),
                "Sound" | "Moments" => !member.contains("Vector2"),
                "Input" => name != "pointer",
                "Camera" => KEPT_OF_CAMERA.contains(&name),
                _ => true,
            };
            if kept && stays {
                made.push_str(&said);
            }
            said.clear();
            continue;
        }
        if line.starts_with("export") {
            let name = declared(line);
            let kept = KEPT.contains(&name);
            if line.ends_with('{') {
                if kept {
                    made.push_str(&said);
                    made.push_str(line);
                    made.push('\n');
                }
                said.clear();
                inside = Some((name, kept));
                continue;
            }
            whole(&mut said);
            if kept {
                made.push_str(&said);
            }
            said.clear();
            continue;
        }
        if line == "end" {
            made.push_str(OWN);
            made.push_str("end\n");
            continue;
        }
        if line.is_empty() && said.is_empty() {
            if !made.ends_with("\n\n") {
                made.push('\n');
            }
            continue;
        }
        whole(&mut said);
        if line.is_empty() {
            // Words over nothing: the library's own first lines.
            if made.is_empty() {
                made.push_str(&said);
            }
            said.clear();
        }
    }
    made
}

/// Its side in Luau, put over the flat one's.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids = E.ids

local function check(problem)
	if problem ~= nil then
		V.stop(problem)
	end
end
local function needs(value, tool: string, like: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it " .. like .. ".")
	end
	return value.x, value.y, value.z
end
local function three(value)
	if value == nil then
		return nil, nil, nil
	end
	return value.x, value.y, value.z
end
local function v3(x, y, z)
	return if x == nil then nil else V.vector3(x, y, z)
end
local PLACE = "a place in the world, like `entity.position`"
local SIZE = "how big it is, like `[1, 2, 1]`"

-- What's asked about: the layers, as one number, then the numbers of the entities left out.
local function asked_of(tool, layers, but)
	local of = { if layers == nil then 65535 else E.layer_bits(layers, tool) }
	if but ~= nil then
		for _, e in V.each(but) do
			if e ~= nil and ids[e] ~= nil then
				table.insert(of, ids[e])
			end
		end
	end
	return of
end
-- A `Hit` from its numbers, or nothing.
local function met(found)
	if found == nil then
		return nil
	end
	return V.attach_with("Hit", { entity = E.entity(found[1]) }, {
		point = V.vector3(found[2], found[3], found[4]),
		normal = V.vector3(found[5], found[6], found[7]),
		distance = found[8],
		material = E.option("Material", engine.material_at3(found[1], found[2], found[3], found[4])),
		bone = E.option("Bone", engine.bone_hit3(found[1], found[2], found[3], found[4])),
	})
end
local function entities(numbers)
	local found = {}
	for _, n in numbers do
		table.insert(found, E.entity(n))
	end
	return V.list(found, "Entity")
end
-- What goes along: a point, a ball by its radius, or a box by its size and turn.
local function going(tool, from, to, layers, but, shape, size, turn)
	local fx, fy, fz = needs(from, tool, PLACE)
	local tx, ty, tz = needs(to, tool, PLACE)
	return met(engine.sweep_of3({ fx, fy, fz, tx, ty, tz }, shape, size, { three(turn) }, asked_of(tool, layers, but)))
end
local MOMENTS = "moments, like `Moment.SwordHit`"
local STRENGTH = "how hard, across, up and forward, like `[0, 5, 0]`"

-- The bone `bone` names, as the engine knows it.
local function boned(bone, tool)
	if bone == nil then
		V.stop(tool .. " was given no bone: give it one of the model's, like `Bone.Hero.Head`.")
	end
	return V.option_path(bone)
end

local get, set = {}, {}
for _, name in { "weight", "gravity", "grip", "bounce", "cameraAngle", "cameraFar", "waves", "howFull", "lightBright", "lightReach" } do
	get[name] = function(id)
		local value, problem = engine.number3(id, name)
		check(problem)
		return value
	end
	set[name] = function(id, value)
		check(engine.set_number3(id, name, value))
	end
end
-- Those that may be nothing.
for _, name in { "pushStrength", "lightCone" } do
	get[name] = function(id)
		local value, problem = engine.number3(id, name)
		check(problem)
		return if value == nil or value < 0 then nil else value
	end
	set[name] = function(id, value)
		check(engine.set_number3(id, name, value))
	end
end
for _, name in { "characterOn", "characterFlies", "areaOn", "bodyOn", "colliderOn", "frozen", "traceOn", "cameraOn", "lightOn" } do
	get[name] = function(id)
		local value, problem = engine.switch3(id, name)
		check(problem)
		return value
	end
	set[name] = function(id, value)
		check(engine.set_switch3(id, name, value == true))
	end
end
get.material = function(id)
	return E.option("Material", engine.material3(id))
end
set.material = function(id, value)
	check(engine.set_material3(id, if value == nil then nil else V.option_path(value)))
end
get.animation = function(id)
	return E.option("Animation", engine.animation3(id))
end
set.animation = function(id, value)
	check(engine.play3(id, if value == nil then nil else V.option_path(value), nil, false))
end
for name, call in { animationSpeed = "animation_speed3", animationAt = "animation_at3" } do
	get[name] = function(id)
		return engine[call](id)
	end
end
set.animationSpeed = function(id, value)
	check(engine.set_animation_speed3(id, value))
end
set.animationAt = function()
	V.stop("entity.animationAt is only read: entity.play starts an animation again, and entity.animationSpeed says how fast it goes.")
end
get.traceTo = function(id)
	local x, y, z = engine.trace_to3(id)
	return v3(x, y, z)
end
set.traceTo = function(id, value)
	engine.trace_to3(id, needs(value, "entity.traceTo", "a place beside the entity, like `[0, 0.5, 3]`"))
end
get.position = function(id)
	return v3(engine.place3(id, "position"))
end
set.position = function(id, value)
	engine.set_place3(id, "position", needs(value, "entity.position", "a place, like `[0, 1, 5]`"))
end
get.turn = function(id)
	local x, y, z = engine.place3(id, "turn")
	return if x == nil then nil else V.rotation(x, y, z)
end
set.turn = function(id, value)
	engine.set_place3(id, "turn", needs(value, "entity.turn", "a turn about x, y and z, like `[0, 90, 0]`"))
end
get.size = function(id)
	return (engine.place3(id, "size"))
end
set.size = function(id, value)
	if value == nil then
		V.stop("entity.size was given nothing: give it a number, like `1.5`.")
	end
	engine.set_place3(id, "size", value, 0, 0)
end
for name, of in { colour = "Shape", lightColour = "Light" } do
	get[name] = function(id)
		local r, g, b, problem = engine.colour3(id, of)
		check(problem)
		return if r == nil then nil else V.colour(r, g, b)
	end
	set[name] = function(id, value)
		if value == nil then
			V.stop("entity." .. name .. " was given nothing: give it a colour, like `[1, 0.5, 0]`.")
		end
		check(engine.set_colour3(id, of, value.r, value.g, value.b))
	end
end
for _, name in { "moving", "spinning" } do
	get[name] = function(id)
		local x, y, z, problem = engine.speed3(id, name)
		check(problem)
		return v3(x, y, z)
	end
	set[name] = function(id, value)
		local x, y, z = needs(value, "entity." .. name, "a speed across, up and forward, like `[0, 0, 3]`")
		check(engine.set_speed3(id, name, x, y, z))
	end
end

local function hit(tool: string, how: string)
	return function(e, strength, at)
		local x, y, z = needs(strength, tool, STRENGTH)
		check(engine.hit3(ids[e], how, x, y, z, three(at)))
	end
end

return {
	get = get,
	set = set,
	entity = {
		knock = hit("entity.knock( … )", "knock"),
		pushOn = hit("entity.pushOn( … )", "pushOn"),
		knockRound = hit("entity.knockRound( … )", "knockRound"),
		twist = hit("entity.twist( … )", "twist"),
		push = hit("entity.push( … )", "push"),
		rest = function(e)
			engine.rest3(ids[e], true)
		end,
		wake = function(e)
			engine.rest3(ids[e], false)
		end,
		isResting = function(e)
			return engine.is3(ids[e], "resting")
		end,
		waterRuns = function(e)
			local runs, problem = engine.number3(ids[e], "waterRuns")
			check(problem)
			return runs
		end,
		breakApart = function(e, bits, at)
			local x, y, z
			if at ~= nil then
				x, y, z = needs(at, "entity.breakApart( … )", PLACE)
			end
			return entities(engine.break_apart3(ids[e], bits or 6, x, y, z))
		end,
		slice = function(e, at, facing)
			local x, y, z = needs(at, "entity.slice( … )", PLACE)
			local a, b, c = needs(facing, "entity.slice( … )", "the way the cut faces, like `[0, 1, 0]`")
			return entities(engine.slice3(ids[e], { x, y, z, a, b, c }))
		end,
		isHeldUp = function(e)
			return engine.is3(ids[e], "heldUp")
		end,
		isOnGround = function(e)
			return engine.is3(ids[e], "ground")
		end,
		hitWall = function(e)
			return engine.is3(ids[e], "wall")
		end,
		isSwimming = function(e)
			return engine.is3(ids[e], "swimming")
		end,
		isCrouching = function(e)
			return engine.is3(ids[e], "crouching")
		end,
		depth = function(e)
			return engine.depth3(ids[e])
		end,
		speedAt = function(e, point)
			return v3(engine.speed_at3(ids[e], needs(point, "entity.speedAt( … )", PLACE)))
		end,
		touching = function(e)
			local found = {}
			for _, n in engine.touching3(ids[e]) do
				table.insert(found, E.entity(n))
			end
			return V.list(found, "Entity")
		end,
		touches = function(e, other)
			if other == nil then
				return false
			end
			for _, n in engine.touching3(ids[e]) do
				if n == ids[other] then
					return true
				end
			end
			return false
		end,
		standsOn = function(e)
			local id = engine.stands_on3(ids[e])
			return if id == nil then nil else E.entity(id)
		end,
		joinTo = function(e, other, kind, at, about)
			local x, y, z = 0, 0, 0
			if at ~= nil then
				x, y, z = needs(at, "entity.joinTo( … )", "a place on it, like `[0, 1, 0]`")
			end
			local name = if kind == nil then "Pin" else V.option_path(kind)
			local way = if about == nil then "Y" else V.option_path(about)
			check(engine.join_to3(ids[e], if other == nil then nil else ids[other], name, { x, y, z }, way))
		end,
		carry = function(e, what, at)
			if what == nil then
				V.stop("entity.carry( … ) was given nothing: give it the entity to carry.")
			end
			local x, y, z = 0, 1, 0.8
			if at ~= nil then
				x, y, z = needs(at, "entity.carry( … )", "a place from its own, like `[0, 1, 0.8]`")
			end
			check(engine.carry3(ids[e], ids[what], { x, y, z }))
		end,
		toss = function(e, speed)
			local x, y, z = needs(speed, "entity.toss( … )", "a speed, like `[0, 4, 9]`")
			engine.toss3(ids[e], { x, y, z })
		end,
		pullTo = function(e, place, grip)
			local x, y, z = needs(place, "entity.pullTo( … )", "a place in the world, like `[0, 2, 5]`")
			check(engine.pull_to3(ids[e], { x, y, z }, if grip == nil then nil else { grip.x, grip.y, grip.z }))
		end,
		jointLean = function(e)
			return engine.joint_leans3(ids[e])
		end,
		setJointSwing = function(e, lean, stiff)
			check(engine.set_joint3(ids[e], "swings", lean, stiff or 0))
		end,
		steer = function(e, degrees)
			check(engine.set_joint3(ids[e], "steers", degrees or 0, 0))
		end,
		dig = function(e, at, radius, deep)
			local x, y, z = needs(at, "entity.dig( … )", PLACE)
			check(engine.dig3(ids[e], { x, y, z }, radius or 1, "raise", -(deep or 1)))
		end,
		levelGround = function(e, at, radius, share)
			local x, y, z = needs(at, "entity.levelGround( … )", PLACE)
			check(engine.dig3(ids[e], { x, y, z }, radius or 1, "level", share or 1))
		end,
		setHole = function(e, at, radius, on)
			local x, y, z = needs(at, "entity.setHole( … )", PLACE)
			check(engine.dig3(ids[e], { x, y, z }, radius or 1, "hole", if on == false then 0 else 1))
		end,
		groundAt = function(e, at)
			local up, problem = engine.ground_at3(ids[e], needs(at, "entity.groundAt( … )", PLACE))
			check(problem)
			return up
		end,
		groundMaterial = function(e)
			return E.option("Material", engine.ground_material3(ids[e]))
		end,
		trace = function(e)
			check(select(2, engine.switch3(ids[e], "traceOn")))
			return met(engine.traced3(ids[e]))
		end,
		lineTrace = function(e, from, to, layers)
			return going("entity.lineTrace( … )", from, to, layers, V.list({ e }, "Entity"), "point")
		end,
		sweep = function(e, by, layers, but)
			local tool = "entity.sweep( … )"
			local x, y, z = needs(by, tool, "how far, across, up and forward, like `[0, 0, 2]`")
			return met(engine.sweep_entity3(ids[e], x, y, z, asked_of(tool, layers, but)))
		end,
		distanceTo = function(e, other)
			if other == nil then
				V.stop("entity.distanceTo( … ) was given nothing: give it the other entity.")
			end
			return engine.apart3(ids[e], ids[other]) or 0
		end,
		play = function(e, animation, eases)
			if animation == nil then
				V.stop("entity.play( … ) was given nothing: give it one of the game's animations, like `Animation.Run`.")
			end
			check(engine.play3(ids[e], V.option_path(animation), eases, true))
		end,
		playOver = function(e, animation, bone)
			if animation == nil then
				V.stop("entity.playOver( … ) was given nothing: give it one of the game's animations, like `Animation.Wave`.")
			end
			check(engine.play_over3(ids[e], V.option_path(animation), boned(bone, "entity.playOver( … )")))
		end,
		ask = function(e, what)
			if what == nil then
				V.stop("entity.ask( … ) was given nothing: give it something its page of states can be asked for, like `Ask.Jump`.")
			end
			check(engine.ask3(ids[e], V.option_path(what)))
		end,
		stopOver = function(e, bone)
			check(engine.play_over3(ids[e], nil, boned(bone, "entity.stopOver( … )")))
		end,
		fasten = function(e, what, bone, at, turn)
			if what == nil then
				V.stop("entity.fasten( … ) was given nothing to fasten: give it an entity, like the sword it picks up.")
			end
			local x, y, z = three(at)
			local a, b, c = three(turn)
			check(engine.fasten3(ids[e], ids[what], boned(bone, "entity.fasten( … )"), x or 0, y or 0, z or 0, a or 0, b or 0, c or 0))
		end,
		unfasten = function(_, what)
			if what ~= nil then
				engine.unfasten3(ids[what])
			end
		end,
		watch = function(e, place)
			local x, y, z = needs(place, "entity.watch( … )", "a place, like `[0, 2, 5]`")
			check(engine.watch3(ids[e], x, y, z))
		end,
		stopWatching = function(e)
			check(engine.watch3(ids[e]))
		end,
		reachFor = function(e, bone, place, turn)
			local x, y, z = needs(place, "entity.reachFor( … )", "a place, like `[0, 2, 5]`")
			local a, b, c = three(turn)
			check(engine.reach_for3(ids[e], boned(bone, "entity.reachFor( … )"), x, y, z, a, b, c))
		end,
		stopReaching = function(e, bone)
			check(engine.stop_reaching3(ids[e], boned(bone, "entity.stopReaching( … )")))
		end,
		goLimp = function(e, stiff)
			check(engine.go_limp3(ids[e], nil, stiff or 0))
		end,
		loosen = function(e, bone, stiff)
			check(engine.go_limp3(ids[e], boned(bone, "entity.loosen( … )"), stiff or 0))
		end,
		stagger = function(e, bone, blow, seconds)
			local x, y, z = needs(blow, "entity.stagger( … )", STRENGTH)
			check(engine.stagger3(ids[e], boned(bone, "entity.stagger( … )"), x, y, z, seconds or 0.6))
		end,
		getUp = function(e, seconds, onBack, onFront)
			local back = if onBack == nil then nil else V.option_path(onBack)
			local front = if onFront == nil then nil else V.option_path(onFront)
			return engine.get_up3(ids[e], seconds or 0.5, back, front)
		end,
		isLimp = function(e)
			return engine.is_limp3(ids[e])
		end,
		limb = function(e, bone)
			local id = engine.limb3(ids[e], boned(bone, "entity.limb( … )"))
			return if id == nil then nil else E.entity(id)
		end,
		turnBone = function(e, bone, turn)
			local path = boned(bone, "entity.turnBone( … )")
			if turn == nil then
				check(engine.turn_bone3(ids[e], path))
			else
				check(engine.turn_bone3(ids[e], path, needs(turn, "entity.turnBone( … )", "a turn about x, y and z, like `[-20, 0, 0]`")))
			end
		end,
		bonePosition = function(e, bone)
			local at, problem = engine.bone_place3(ids[e], boned(bone, "entity.bonePosition( … )"))
			check(problem)
			return if at == nil then nil else V.vector3(at[1], at[2], at[3])
		end,
		toWorld = function(e, own)
			local x, y, z = needs(own, "entity.toWorld( … )", "a place of its own, like `[0, 0, 1]`")
			return v3(engine.seen3(ids[e], true, x, y, z)) or V.vector3(0, 0, 0)
		end,
		toOwn = function(e, place)
			local x, y, z = needs(place, "entity.toOwn( … )", PLACE)
			return v3(engine.seen3(ids[e], false, x, y, z)) or V.vector3(0, 0, 0)
		end,
	},
	hosted = {
		World = {
			within = function(_, at, distance, tag)
				local x, y, z = needs(at, "World.within( … )", PLACE)
				local name = E.named(tag, "World.within( … )", "tags, like `Tag.Enemy`")
				local found = {}
				for _, n in engine.within3(x, y, z, distance or 0, name) do
					table.insert(found, E.entity(n))
				end
				return V.list(found, "Entity")
			end,
			nearest = function(_, at, tag)
				local x, y, z = needs(at, "World.nearest( … )", PLACE)
				local name = E.named(tag, "World.nearest( … )", "tags, like `Tag.Enemy`")
				local id = engine.within3(x, y, z, math.huge, name)[1]
				return if id == nil then nil else E.entity(id)
			end,
			gravity = function(_)
				return V.vector3(engine.gravity3())
			end,
			blast = function(_, at, radius, strength, sheltered)
				local x, y, z = needs(at, "World.blast( … )", PLACE)
				return entities(engine.blast3({ x, y, z }, radius or 0, strength or 0, sheltered ~= false))
			end,
			throwPath = function(_, from, speed, seconds, share, radius, layers, but)
				local tool = "World.throwPath( … )"
				local x, y, z = needs(from, tool, PLACE)
				local at = { needs(speed, tool, "how fast it's thrown, across, up and forward, like `[0, 5, 8]`") }
				local numbers = engine.throw_path3({ x, y, z }, at, { seconds or 1, share or 1, radius or 0 }, asked_of(tool, layers, but))
				local found = {}
				for n = 1, #numbers, 3 do
					table.insert(found, V.vector3(numbers[n], numbers[n + 1], numbers[n + 2]))
				end
				return V.list(found, "Vector3")
			end,
			stirWater = function(_, at, radius, high)
				local x, y, z = needs(at, "World.stirWater( … )", PLACE)
				return engine.stir_water3({ x, y, z }, radius or 0.5, high or 0.3)
			end,
			waterAt = function(_, at)
				return engine.water3(needs(at, "World.waterAt( … )", PLACE))
			end,
			look = function(_)
				return E.option("Look", engine.look3())
			end,
			setLook = function(_, look, seconds)
				local name = if look == nil then nil else E.named(look, "World.setLook( … )", "a look, like `Look.WarmEvening`")
				engine.set_look3(name, seconds or 0)
			end,
			setGravity = function(_, pull)
				engine.set_gravity3(needs(pull, "World.setGravity( … )", "a pull across, up and forward, like `[0, -20, 0]`"))
			end,
		},
		Input = {
			pointer = function(_)
				return v3(engine.pointer3())
			end,
			pointed = function(_)
				return met(engine.pointed3())
			end,
		},
		Colliders = {
			lineTrace = function(_, from, to, layers, but)
				return going("Colliders.lineTrace( … )", from, to, layers, but, "point")
			end,
			lineTraceAll = function(_, from, to, layers, but)
				local tool = "Colliders.lineTraceAll( … )"
				local fx, fy, fz = needs(from, tool, PLACE)
				local tx, ty, tz = needs(to, tool, PLACE)
				local found = {}
				for _, one in engine.line_all3({ fx, fy, fz, tx, ty, tz }, asked_of(tool, layers, but)) do
					table.insert(found, met(one))
				end
				return V.list(found, "Hit")
			end,
			sweepBall = function(_, from, to, radius, layers, but)
				return going("Colliders.sweepBall( … )", from, to, layers, but, "ball", { radius or 0 })
			end,
			sweepBox = function(_, from, to, size, turn, layers, but)
				local tool = "Colliders.sweepBox( … )"
				return going(tool, from, to, layers, but, "box", { needs(size, tool, SIZE) }, turn)
			end,
			inBall = function(_, middle, radius, layers, but)
				local tool = "Colliders.inBall( … )"
				local x, y, z = needs(middle, tool, PLACE)
				return entities(engine.within_of3({ x, y, z }, "ball", { radius or 0 }, {}, asked_of(tool, layers, but)))
			end,
			inBox = function(_, middle, size, turn, layers, but)
				local tool = "Colliders.inBox( … )"
				local x, y, z = needs(middle, tool, PLACE)
				return entities(engine.within_of3({ x, y, z }, "box", { needs(size, tool, SIZE) }, { three(turn) }, asked_of(tool, layers, but)))
			end,
			nearest = function(_, point, distance, layers, but)
				local tool = "Colliders.nearest( … )"
				local x, y, z = needs(point, tool, PLACE)
				return met(engine.nearest_of3(x, y, z, distance or 0, asked_of(tool, layers, but)))
			end,
			freePlace = function(_, near, size, distance, layers, but)
				local tool = "Colliders.freePlace( … )"
				local x, y, z = needs(near, tool, PLACE)
				return v3(engine.free_place3({ x, y, z }, { needs(size, tool, SIZE) }, distance or 0, asked_of(tool, layers, but)))
			end,
		},
		Sound = {
			playAt = function(_, sound, at, volume)
				local tool = "Sound.playAt( … )"
				local x, y = engine.heard3(needs(at, tool, PLACE))
				if volume ~= nil and volume < 0 then
					V.stop(tool .. " was given a volume of " .. tostring(volume) .. ": 0 is silent, 1 as the file is, 2 twice as loud.")
				end
				engine.play_sound(E.named(sound, tool, "sounds, like `SoundFile.Shot`"), volume or 1, x, y)
			end,
		},
		Moments = {
			play = function(_, moment, at, strength)
				local tool = "Moments.play( … )"
				local x, y = engine.heard3(needs(at, tool, PLACE))
				engine.play_moment(E.named(moment, tool, MOMENTS), x, y, strength or 1)
			end,
			playOn = function(_, moment, who, from, strength)
				local tool = "Moments.playOn( … )"
				if who == nil then
					V.stop(tool .. " was given nothing for who: give it an entity, like `Moments.playOn(Moment.SwordHit, entity)`.")
				end
				engine.play_moment_on3(E.named(moment, tool, MOMENTS), ids[who], { three(from) }, strength or 1)
			end,
		},
		Camera = {
			position = function(_)
				return v3(engine.camera3("position")) or V.vector3(0, 0, 0)
			end,
			turn = function(_)
				local x, y, z = engine.camera3("turn")
				return V.rotation(x or 0, y or 0, z or 0)
			end,
		},
	},
}
"#;

const GONE: &str = "That entity isn't there any more.";

/// The entity `id` in 3D, or why not.
fn found(c: &Context, id: f64) -> Result<EntityId, String> {
    let id = from_number(&c.world, id).ok_or(GONE)?;
    c.world.in3d(id).ok_or(GONE)?;
    Ok(id)
}

/// The entity `id` if `has` says it has what `tool` is for, or that it needs
/// `needs` on it.
fn with(
    c: &Context,
    id: f64,
    (tool, needs): (&str, &str),
    has: impl FnOnce(&In3d) -> bool,
) -> Result<EntityId, String> {
    let id = found(c, id)?;
    if c.world.in3d(id).is_some_and(has) {
        return Ok(id);
    }
    let name = c.world.get(id).map_or("It", |e| e.name.as_str());
    Err(format!(
        "{tool} is for an entity with a {needs}, and {name} has none: give it one with + Component › {needs}."
    ))
}

fn has_body(is: &In3d) -> bool {
    is.body.is_some() || is.character.is_some()
}

/// A knock asked for: of which entity, how, how hard, and where if it's said.
type AskedHit = (
    f64,
    String,
    f64,
    f64,
    f64,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

/// Three numbers read, or why they can't be.
type Three = (Option<f64>, Option<f64>, Option<f64>, Option<String>);

fn told(three: Result<V3, String>) -> Three {
    match three {
        Ok([x, y, z]) => (Some(wide(x)), Some(wide(y)), Some(wide(z)), None),
        Err(why) => (None, None, None, Some(why)),
    }
}

/// `numbers` as the engine keeps them, for `tool`.
fn kept(tool: &str, x: f64, y: f64, z: f64) -> mlua::Result<V3> {
    Ok(real(tool, [x, y, z])?.map(|v| v as f32))
}

/// The place `at`, no farther off than anything can be.
fn placed(at: V3) -> V3 {
    let most = crate::in3d::FARTHEST;
    at.map(|v| v.clamp(-most, most))
}

/// `degrees` as a level can keep them: whole rounds are left out once there are
/// very many, as of what turns all the time.
fn turned(degrees: V3) -> V3 {
    degrees.map(|v| {
        if v.abs() > crate::in3d::MOST_TURNED {
            v % 360.0
        } else {
            v
        }
    })
}

/// The same of numbers there may be none of.
fn kept_if(tool: &str, three: (Option<f64>, Option<f64>, Option<f64>)) -> mlua::Result<Option<V3>> {
    let (Some(x), Some(y), Some(z)) = three else {
        return Ok(None);
    };
    kept(tool, x, y, z).map(Some)
}

fn read_number(c: &Context, id: f64, name: &str) -> Result<f64, String> {
    let tool = format!("entity.{name}");
    let value = match name {
        "cameraAngle" => {
            let id = with(c, id, (&tool, "Camera"), |is| is.camera.is_some())?;
            let camera = c.world.in3d(id).and_then(|is| is.camera.as_ref());
            camera.map(|c| c.angle)
        }
        "lightBright" | "lightReach" | "lightCone" => {
            let id = with(c, id, (&tool, "Light"), |is| is.light.is_some())?;
            let light = c.world.in3d(id).and_then(|is| is.light);
            light.map(|light| match name {
                "lightBright" => light.bright,
                "lightReach" => light.reach,
                // Under 0 for one that shines all round.
                _ => light.cone.unwrap_or(-1.0),
            })
        }
        "cameraFar" => {
            let id = goes_round(c, id)?;
            let camera = c.world.in3d(id).and_then(|is| is.camera.as_ref());
            camera.and_then(|c| Some(c.round.as_ref()?.far))
        }
        "waves" => {
            let id = with(c, id, (&tool, "Area"), |is| is.area.is_some())?;
            let area = c.world.in3d(id).and_then(|is| is.area.as_ref());
            area.map(|a| a.waves)
        }
        "waterRuns" => {
            let is_open = |is: &In3d| {
                let area = is.area.as_ref();
                area.is_some_and(|a| a.does == crate::areas::What::Opening)
            };
            let id = found(c, id)?;
            if !c.world.in3d(id).is_some_and(is_open) {
                let name = c.world.get(id).map_or("It", |e| e.name.as_str());
                return Err(format!(
                    "entity.waterRuns() is for an opening, and {name} isn't one: have the Area card of one do Opening."
                ));
            }
            Some(c.world.runs3(id))
        }
        "howFull" => {
            let id = holds_so_much(c, id)?;
            let area = c.world.in3d(id).and_then(|is| is.area.as_ref());
            area.and_then(|a| a.full)
        }
        "grip" | "bounce" => {
            let id = with(c, id, (&tool, "Collider"), |is| is.collider.is_some())?;
            let collider = c.world.in3d(id).and_then(|is| is.collider.as_ref());
            collider.map(|c| if name == "grip" { c.grip } else { c.bounce })
        }
        _ => {
            let id = with(c, id, (&tool, "Body"), has_body)?;
            let is = c.world.in3d(id);
            let body = is.and_then(|is| is.body.as_ref());
            match name {
                "gravity" => body.map(|b| b.gravity),
                // Under 0 for one that pushes as hard as it takes.
                "pushStrength" => body.map(|b| b.strength.unwrap_or(-1.0)),
                _ => body
                    .and_then(|b| b.weight)
                    .or_else(|| Some(is?.character.as_ref()?.weight))
                    .or_else(|| c.world.weight3(id)),
            }
        }
    };
    Ok(wide(value.unwrap_or(1.0)))
}

/// The entity `id` if it's water that holds only so much.
fn holds_so_much(c: &Context, id: f64) -> Result<EntityId, String> {
    let tool = "entity.howFull";
    let id = with(c, id, (tool, "Area"), |is| is.area.is_some())?;
    if c.world.tank3(id).is_some() {
        return Ok(id);
    }
    let name = c.world.get(id).map_or("It", |e| e.name.as_str());
    Err(format!(
        "{tool} is for water that holds only so much, and {name}'s doesn't: tick Only so much on its Area card."
    ))
}

/// The entity `id` if it has a camera that goes round something.
fn goes_round(c: &Context, id: f64) -> Result<EntityId, String> {
    let tool = "entity.cameraFar";
    let id = with(c, id, (tool, "Camera"), |is| is.camera.is_some())?;
    let camera = c.world.in3d(id).and_then(|is| is.camera.as_ref());
    if camera.is_some_and(|c| c.round.is_some()) {
        return Ok(id);
    }
    let name = c.world.get(id).map_or("It", |e| e.name.as_str());
    Err(format!(
        "{tool} is for a camera that goes round something, and {name}'s doesn't: tick Goes round what it's in on its Camera card."
    ))
}

fn set_number(c: &mut Context, id: f64, name: &str, value: Option<f64>) -> Result<(), String> {
    let tool = format!("entity.{name}");
    let id = match name {
        "grip" | "bounce" => with(c, id, (&tool, "Collider"), |is| is.collider.is_some())?,
        "cameraAngle" => with(c, id, (&tool, "Camera"), |is| is.camera.is_some())?,
        "cameraFar" => goes_round(c, id)?,
        "lightBright" | "lightReach" | "lightCone" => {
            with(c, id, (&tool, "Light"), |is| is.light.is_some())?
        }
        "waves" => with(c, id, (&tool, "Area"), |is| is.area.is_some())?,
        "howFull" => holds_so_much(c, id)?,
        _ => with(c, id, (&tool, "Body"), has_body)?,
    };
    let (low, high) = match name {
        "weight" | "pushStrength" => (0.0, HEAVIEST),
        "gravity" => (-crate::body::MOST_GRAVITY, crate::body::MOST_GRAVITY),
        "grip" => (0.0, crate::solid3::MOST_GRIP),
        "cameraAngle" => (1.0, 170.0),
        "cameraFar" => (0.0, 1000.0),
        "waves" => (0.0, crate::areas3::HIGHEST_WAVES),
        "lightBright" => (0.0, crate::lamps3::BRIGHTEST),
        "lightReach" => (0.0, crate::lamps3::FURTHEST3),
        "lightCone" => (crate::lamps3::CONES[0], crate::lamps3::CONES[1]),
        _ => (0.0, 1.0),
    };
    // None is a weight from its shapes, a push as hard as it takes, and light all
    // round.
    let may_be_none = matches!(name, "weight" | "pushStrength" | "lightCone");
    if value.is_none() && !may_be_none {
        return Err(format!("{tool} was given nothing: give it a number."));
    }
    let fits =
        |v: f64| (f64::from(low)..=f64::from(high)).contains(&v) && !(may_be_none && v == 0.0);
    if let Some(value) = value.filter(|v| !fits(*v)) {
        let low = if may_be_none && low == 0.0 {
            "more than 0".to_string()
        } else {
            low.to_string()
        };
        return Err(format!(
            "{tool} takes {low} to {high}, and was given {value}."
        ));
    }
    let value = value.map(|v| v as f32);
    let Some(is) = c.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut()) else {
        return Ok(());
    };
    if let Some((camera, value)) = is.camera.as_mut().zip(value) {
        match (name, &mut camera.round) {
            ("cameraAngle", _) => camera.angle = value,
            ("cameraFar", Some(round)) => round.far = value,
            _ => {}
        }
    }
    if let Some(light) = &mut is.light {
        match (name, value) {
            ("lightBright", Some(value)) => light.bright = value,
            ("lightReach", Some(value)) => light.reach = value,
            ("lightCone", value) => light.cone = value,
            _ => {}
        }
    }
    if let Some((area, value)) = is.area.as_mut().zip(value) {
        match name {
            "waves" => area.waves = value,
            "howFull" => area.full = Some(value),
            _ => {}
        }
    }
    match (name, &mut is.body, &mut is.character, &mut is.collider) {
        ("weight", Some(body), ..) => body.weight = value,
        ("weight", _, Some(character), _) => character.weight = value.unwrap_or(0.08),
        ("pushStrength", Some(body), ..) => body.strength = value,
        ("gravity", Some(body), ..) => body.gravity = value.unwrap_or(1.0),
        ("grip", .., Some(collider)) => collider.grip = value.unwrap_or(0.6),
        ("bounce", .., Some(collider)) => collider.bounce = value.unwrap_or(0.0),
        _ => {}
    }
    c.changed.insert(id);
    Ok(())
}

/// The entity `id` if it has what's coloured, its Shape or its Light.
fn coloured(c: &Context, id: f64, of: &str) -> Result<EntityId, String> {
    if of == "Light" {
        return with(c, id, ("entity.lightColour", of), |is| is.light.is_some());
    }
    with(c, id, ("entity.colour", of), |is| is.shape.is_some())
}

/// The switch `name` of the entity `id`, read, and set to `on` if it's given.
fn switch(c: &mut Context, id: f64, name: &str, on: Option<bool>) -> Result<bool, String> {
    let tool = format!("entity.{name}");
    let needs = match name {
        "areaOn" => "Area",
        "bodyOn" | "frozen" => "Body",
        "colliderOn" => "Collider",
        "traceOn" => "Trace",
        "lightOn" => "Light",
        "cameraOn" => "Camera",
        _ => "Character",
    };
    let id = with(c, id, (&tool, needs), |is| read_switch(is, name).is_some())?;
    let is_on = c.world.in3d(id).and_then(|is| read_switch(is, name));
    let was = match name {
        "cameraOn" => c.world.camera3() == Some(id),
        _ => is_on.unwrap_or(false),
    };
    if let Some(on) = on.filter(|on| *on != was)
        && name == "cameraOn"
    {
        c.world.see_through3(id, on);
        c.changed.insert(id);
        return Ok(on);
    }
    if let Some(on) = on.filter(|on| *on != was)
        && let Some(is) = c.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut())
    {
        set_switch(is, name, on);
        c.changed.insert(id);
        return Ok(on);
    }
    Ok(was)
}

/// Whether the switch `name` is on: none without what it's of.
fn read_switch(is: &In3d, name: &str) -> Option<bool> {
    let character = is.character.as_ref();
    let body = is.body.as_ref();
    match name {
        "areaOn" => is.area.as_ref().map(|a| !a.off),
        "traceOn" => is.trace.as_ref().map(|t| !t.off),
        "lightOn" => is.light.map(|light| !light.off),
        "cameraOn" => is.camera.as_ref().map(|c| !c.off),
        "bodyOn" => body.map(|b| !b.off),
        "frozen" => body.map(|b| b.going.is_some_and(|g| g.frozen)),
        "colliderOn" => is.collider.as_ref().map(|c| !c.off),
        "characterFlies" => character.map(|c| c.flies),
        _ => character.map(|c| c.on),
    }
}

fn set_switch(is: &mut In3d, name: &str, on: bool) {
    if let Some(area) = is.area.as_mut().filter(|_| name == "areaOn") {
        area.off = !on;
    }
    if let Some(trace) = is.trace.as_mut().filter(|_| name == "traceOn") {
        trace.off = !on;
    }
    if let Some(light) = is.light.as_mut().filter(|_| name == "lightOn") {
        light.off = !on;
    }
    if let Some(collider) = is.collider.as_mut().filter(|_| name == "colliderOn") {
        collider.off = !on;
    }
    if let Some(body) = &mut is.body {
        match name {
            "bodyOn" => body.off = !on,
            "frozen" => {
                let set_off = body.sets_off;
                let going = body.going.get_or_insert_with(|| Going3 {
                    moving: set_off,
                    ..Going3::default()
                });
                going.frozen = on;
            }
            _ => {}
        }
    }
    if let Some(character) = &mut is.character {
        match name {
            "characterOn" => character.on = on,
            "characterFlies" => character.flies = on,
            _ => {}
        }
    }
}

/// The entities with `tag` within `distance` of `at`, nearest first.
fn within(world: &World, at: V3, distance: f32, tag: &str) -> Vec<EntityId> {
    let far = |id: EntityId| {
        let place = world.place3(id)?.at;
        Some((id, crate::in3d::length(crate::in3d::along(place, at, -1.0))))
    };
    let mut all: Vec<(EntityId, f32)> = world.tagged(tag).into_iter().filter_map(far).collect();
    all.retain(|(_, far)| *far <= distance);
    all.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    all.into_iter().map(|(id, _)| id).collect()
}

/// What a line met, as its numbers.
type HitNumbers = Option<[f64; 8]>;

fn numbers_of(hit: Option<Hit3>) -> HitNumbers {
    let hit = hit?;
    let ([x, y, z], [nx, ny, nz]) = (hit.point.map(wide), hit.normal.map(wide));
    let far = wide(hit.distance);
    Some([to_number(hit.id), x, y, z, nx, ny, nz, far])
}

/// `numbers`, `N` of them, as the engine keeps them.
fn few<const N: usize>(tool: &str, numbers: &[f64]) -> mlua::Result<[f32; N]> {
    let all = std::array::from_fn(|n| numbers.get(n).copied().unwrap_or(0.0));
    Ok(real::<N>(tool, all)?.map(|v| v as f32))
}

/// What's asked about, by its name, its size and how it's turned.
fn asked(shape: &str, size: &[f64], turn: &[f64]) -> mlua::Result<Asked3> {
    let [w, h, d] = few("Colliders", size)?;
    Ok(match shape {
        "ball" => Asked3::Ball(w),
        "box" => Asked3::Box([w, h, d], Turn3::from_degrees(few("Colliders", turn)?)),
        _ => Asked3::Point,
    })
}

/// What's asked about, from its numbers: the layers, then who's left out.
struct Named {
    layers: u32,
    but: Vec<EntityId>,
}

impl Named {
    fn new(world: &World, numbers: &[f64]) -> Self {
        let (layers, but) = numbers.split_first().unwrap_or((&0.0, &[]));
        Self {
            layers: *layers as u32,
            but: but.iter().filter_map(|n| from_number(world, *n)).collect(),
        }
    }

    fn of(&self) -> Of3<'_> {
        Of3 {
            layers: self.layers,
            but: &self.but,
        }
    }
}

/// A list of numbers from Luau.
type Numbers = Vec<f64>;

/// The calls that ask the world what's where.
fn asks(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "sweep_of3", |lua,
                                     (
        ends,
        shape,
        size,
        turn,
        but,
    ): (
        Numbers,
        String,
        Option<Numbers>,
        Numbers,
        Numbers
    )| {
        let [a, b, c, d, e, f] = few("Colliders", &ends)?;
        let asked = asked(&shape, &size.unwrap_or_default(), &turn)?;
        context(lua, |ctx| {
            let named = Named::new(&ctx.world, &but);
            let (from, to) = ([a, b, c], [d, e, f]);
            numbers_of(match asked {
                Asked3::Point => ctx.world.shoot3(from, to, named.of()).into_iter().next(),
                _ => ctx.world.sweep3(&asked, from, to, named.of()),
            })
        })
    });
    call!(lua, engine, "join_to3", |lua,
                                    (id, to, kind, at, about): (
        f64,
        Option<f64>,
        String,
        Vec<f64>,
        String
    )| {
        let at = few("entity.joinTo", &at)?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let to = to.and_then(|to| from_number(&c.world, to));
            if to == Some(id) {
                return Some("entity.joinTo( … ) joins it to another entity, not itself.".into());
            }
            let mut joint = Joint {
                to,
                ..Joint::new(Is::named(&kind).unwrap_or_default())
            };
            let solid = joint.solid.get_or_insert_default();
            solid.at = at;
            solid.about = match about.as_str() {
                "X" => About::X,
                "Z" => About::Z,
                _ => About::Y,
            };
            keep_joint(c, id, joint)
        })
    });
    call!(lua, engine, "carry3", |lua,
                                  (by, what, at): (
        f64,
        f64,
        Vec<f64>
    )| {
        let at = few("entity.carry", &at)?;
        context(lua, |c| {
            let by = from_number(&c.world, by)?;
            let Some(what) = from_number(&c.world, what) else {
                return Some(
                    "entity.carry( … ) was given something that isn't there any more.".to_string(),
                );
            };
            let done = c.world.carry3(by, what, at);
            done.err().map(|why| format!("entity.carry( … ): {why}."))
        })
    });
    call!(lua, engine, "toss3", |lua, (id, speed): (f64, Vec<f64>)| {
        let speed = few("entity.toss", &speed)?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let what = c.world.carried_by(id)?;
            c.world.drop_held(what);
            c.world.set_speed3(what, Some(speed), None);
            Some(())
        })
        .map(|_| ())
    });
    call!(lua, engine, "pull_to3", |lua,
                                    (id, to, on): (
        f64,
        Vec<f64>,
        Option<Vec<f64>>
    )| {
        let to = few("entity.pullTo", &to)?;
        let on = on.map(|on| few("entity.pullTo", &on)).transpose()?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let done = c.world.pull_to3(id, to, on);
            (!done).then(|| {
                let name = c.world.get(id).map_or("It", |e| e.name.as_str());
                format!(
                    "entity.pullTo( … ): {name} has no body that falls: give it one with + Component › Body."
                )
            })
        })
    });
    call!(lua, engine, "set_joint3", |lua,
                                      (id, name, one, two): (
        f64,
        String,
        Option<f64>,
        f64
    )| {
        context(lua, |c| {
            let (id, mut joint) = match joint_of(c, id) {
                Ok(found) => found,
                Err(why) => return Some(why),
            };
            let solid = joint.solid.get_or_insert_default();
            let one = one.map(|v| v as f32);
            if name == "steers" {
                solid.steers = one.unwrap_or(0.0);
            } else {
                (solid.swings, solid.stiff) = (one, two as f32);
            }
            keep_joint(c, id, joint)
        })
    });
    call!(lua, engine, "joint_leans3", |lua, id: f64| {
        context(lua, |c| {
            let now = from_number(&c.world, id).and_then(|id| c.world.joint_now3(id));
            now.map_or(0.0, |now| wide(now.leans.to_degrees()))
        })
    });
    call!(lua, engine, "material3", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.material3(id).map(str::to_string)
        })
    });
    call!(lua, engine, "bone_hit3", |lua,
                                     (id, x, y, z): (
        f64,
        f64,
        f64,
        f64
    )| {
        let at = kept("A place", x, y, z)?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.bone_at3(id, at)
        })
    });
    call!(lua, engine, "material_at3", |lua,
                                        (id, x, y, z): (
        f64,
        f64,
        f64,
        f64
    )| {
        let at = kept("A place", x, y, z)?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.material_at3(id, at).map(str::to_string)
        })
    });
    call!(lua, engine, "dig3", |lua,
                                (id, at, wide, does, by): (
        f64,
        Vec<f64>,
        f64,
        String,
        f64
    )| {
        let tool = match does.as_str() {
            "raise" => "entity.dig",
            "level" => "entity.levelGround",
            _ => "entity.setHole",
        };
        let at = few(tool, &at)?;
        let [wide, by] = few(tool, &[wide, by])?;
        context(lua, |c| {
            let has = |is: &In3d| is.ground.is_some();
            let id = match with(c, id, (tool, "Ground"), has) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let place = c.world.place3(id)?;
            let [x, y, z] = place.into_own(at);
            let size = place.size.max(f32::EPSILON);
            let does = match does.as_str() {
                "raise" => Brush::Raise(by / size),
                "level" => Brush::Level(y, by),
                _ => Brush::Hole(by > 0.0),
            };
            let is = c.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
            if let Some(ground) = is.and_then(|is| is.ground.as_deref_mut()) {
                ground.brush([x, z], wide / size, does);
            }
            None
        })
    });
    call!(lua, engine, "ground_at3", |lua,
                                      (id, x, y, z): (
        f64,
        f64,
        f64,
        f64
    )| {
        let at = kept("entity.groundAt", x, y, z)?;
        context(lua, |c| {
            let has = |is: &In3d| is.ground.is_some();
            let id = match with(c, id, ("entity.groundAt", "Ground"), has) {
                Ok(id) => id,
                Err(why) => return (None, Some(why)),
            };
            let up = c.world.place3(id).and_then(|place| {
                let [x, _, z] = place.into_own(at);
                let ground = c.world.in3d(id)?.ground.as_deref()?;
                Some(place.point([x, ground.at(x, z)?.0, z])[1])
            });
            (up.map(wide), None)
        })
    });
    call!(lua, engine, "set_material3", |lua,
                                         (id, material): (
        f64,
        Option<String>
    )| {
        context(lua, |c| {
            let has = |is: &In3d| is.collider.is_some() || is.shape.is_some();
            let id = match with(c, id, ("entity.material", "Shape"), has) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            c.world.set_material3(id, &material.unwrap_or_default());
            None
        })
    });
    call!(lua, engine, "animation3", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.animation3(id).map(str::to_string)
        })
    });
    call!(lua, engine, "play3", |lua,
                                 (id, name, eases, again): (
        f64,
        Option<String>,
        Option<f64>,
        bool
    )| {
        let eases = eases.map(|v| real("entity.play", [v])).transpose()?;
        let eases = eases.map(|[v]| v as f32);
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let played = c.world.play3(id, name.as_deref(), eases, again);
            played.err()
        })
    });
    call!(lua, engine, "play_over3", |lua,
                                      (id, name, bone): (
        f64,
        Option<String>,
        String
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let bone = last_of(&bone);
            let done = match name {
                Some(name) => c.world.play_over3(id, &name, bone),
                None => c.world.stop_over3(id, bone),
            };
            done.err()
        })
    });
    call!(lua, engine, "ask3", |lua, (id, ask): (f64, String)| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.ask3(id, last_of(&ask)).err()
        })
    });
    call!(lua, engine, "fasten3", |lua,
                                   (
        id,
        what,
        bone,
        x,
        y,
        z,
        a,
        b,
        c,
    ): (
        f64,
        f64,
        String,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        let own = (
            placed(kept("entity.fasten", x, y, z)?),
            turned(kept("entity.fasten", a, b, c)?),
        );
        context(lua, |context| {
            let id = from_number(&context.world, id)?;
            let what = from_number(&context.world, what)?;
            let done = context.world.fasten3(id, what, last_of(&bone), own);
            done.err()
        })
    });
    call!(lua, engine, "unfasten3", |lua, what: f64| {
        context(lua, |c| {
            from_number(&c.world, what).is_some_and(|what| c.world.unfasten3(what))
        })
    });
    call!(lua, engine, "watch3", |lua,
                                  (id, x, y, z): (
        f64,
        Option<f64>,
        Option<f64>,
        Option<f64>
    )| {
        let at = kept_if("entity.watch", (x, y, z))?;
        context(lua, |context| {
            let id = from_number(&context.world, id)?;
            context.world.watch_place3(id, at).err()
        })
    });
    call!(
        lua,
        engine,
        "reach_for3",
        |lua, (id, bone, x, y, z, a, b, c): Reached| {
            let at = kept("entity.reachFor", x, y, z)?;
            let turn = kept_if("entity.reachFor", (a, b, c))?;
            context(lua, |context| {
                let id = from_number(&context.world, id)?;
                let world = &mut context.world;
                world.reach_for3(id, last_of(&bone), at, turn).err()
            })
        }
    );
    call!(lua, engine, "stop_reaching3", |lua,
                                          (id, bone): (
        f64,
        String
    )| {
        context(lua, |context| {
            let id = from_number(&context.world, id)?;
            context.world.stop_reaching3(id, last_of(&bone)).err()
        })
    });
    call!(lua, engine, "go_limp3", |lua,
                                    (id, bone, stiff): (
        f64,
        Option<String>,
        f64
    )| {
        let tool = match bone {
            Some(_) => "entity.loosen",
            None => "entity.goLimp",
        };
        let [stiff] = few(tool, &[stiff])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let which = bone.as_deref().map(last_of);
            let which = which.map_or(Which::All, Which::From);
            c.world.go_limp3(id, which, stiff, None).err()
        })
    });
    call!(lua, engine, "stagger3", |lua,
                                    (id, bone, x, y, z, over): (
        f64,
        String,
        f64,
        f64,
        f64,
        f64
    )| {
        let blow = kept("entity.stagger", x, y, z)?;
        let [over] = few("entity.stagger", &[over])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.stagger3(id, last_of(&bone), blow, over).err()
        })
    });
    call!(lua, engine, "get_up3", |lua,
                                   (id, over, back, front): (
        f64,
        f64,
        Option<String>,
        Option<String>
    )| {
        let [over] = few("entity.getUp", &[over])?;
        context(lua, |c| {
            let animations = [&back, &front].map(|name| name.as_deref().map(last_of));
            from_number(&c.world, id).is_some_and(|id| c.world.get_up3(id, over, animations))
        })
    });
    call!(lua, engine, "is_limp3", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id).is_some_and(|id| c.world.is_limp3(id))
        })
    });
    call!(lua, engine, "limb3", |lua, (id, bone): (f64, String)| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.limb3(id, last_of(&bone)).map(to_number)
        })
    });
    call!(lua, engine, "turn_bone3", |lua,
                                      (id, bone, x, y, z): (
        f64,
        String,
        Option<f64>,
        Option<f64>,
        Option<f64>
    )| {
        let turn = kept_if("entity.turnBone", (x, y, z))?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.turn_bone3(id, last_of(&bone), turn).err()
        })
    });
    call!(
        lua,
        engine,
        "bone_place3",
        |lua, (id, bone): (f64, String)| {
            context(lua, |c| {
                let id = from_number(&c.world, id);
                let at = id.map(|id| c.world.bone_place3(id, last_of(&bone)));
                match at {
                    Some(Ok(at)) => (Some(at.map(wide)), None),
                    Some(Err(why)) => (None, Some(why)),
                    None => (None, None),
                }
            })
        }
    );
    call!(lua, engine, "animation_at3", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.animation_at3(id).map(f64::from)
        })
    });
    call!(lua, engine, "animation_speed3", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.animation_speed3(id).map(f64::from)
        })
    });
    call!(lua, engine, "set_animation_speed3", |lua,
                                                (id, speed): (
        f64,
        f64
    )| {
        let [speed] = few("entity.animationSpeed", &[speed])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.set_animation_speed3(id, speed).err()
        })
    });
    call!(lua, engine, "ground_material3", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.ground_material3(id)
        })
    });
    call!(lua, engine, "heard3", |lua, (x, y, z): (f64, f64, f64)| {
        let at = kept("A place", x, y, z)?;
        context(lua, |c| {
            let [x, y] = c.world.heard_at3(at);
            (wide(x), wide(y))
        })
    });
    call!(lua, engine, "play_moment_on3", |lua,
                                           (
        moment,
        who,
        from,
        strong,
    ): (
        String,
        f64,
        Vec<f64>,
        f64
    )| {
        let from = match from.is_empty() {
            true => None,
            false => Some(few("Moments.playOn", &from)?),
        };
        let strong = if strong.is_finite() {
            strong as f32
        } else {
            0.0
        };
        context(lua, |c| {
            let place = from_number(&c.world, who).and_then(|id| Some((id, c.world.place3(id)?)));
            let Some((id, place)) = place else {
                return;
            };
            let away = from.map(|from| along(place.at, from, -1.0));
            let away = away.filter(|v| length(*v) > 1.0e-6);
            let play = super::moments::Play {
                at: c.world.heard_at3(place.at),
                on: Some(id),
                from: None,
                away: away.map(|v| v.map(|w| w / length(v))),
                strong,
            };
            c.play_moment(&moment, play);
        })
    });
    call!(lua, engine, "pointed3", |lua, (): ()| {
        context(lua, |c| {
            let at = c.frame.pointer.filter(|_| !c.frame.on_screen)?;
            numbers_of(c.world.pointed3(at))
        })
    });
    call!(lua, engine, "pointer3", |lua, (): ()| {
        context(lua, |c| {
            let at = c.frame.pointer.unwrap_or_default();
            let hit = c.world.pointed3(at).map(|hit| hit.point);
            let far = || {
                let (from, way) = c.world.points3(at)?;
                Some(crate::in3d::along(from, way, crate::pointing3::POINTS))
            };
            let [x, y, z] = hit.or_else(far).unwrap_or_default().map(wide);
            (x, y, z)
        })
    });
    call!(lua, engine, "traced3", |lua, id: f64| {
        context(lua, |c| {
            let id = found(c, id).ok()?;
            numbers_of(c.world.traced3(id))
        })
    });
    call!(lua, engine, "trace_to3", |lua,
                                     (id, x, y, z): (
        f64,
        Option<f64>,
        Option<f64>,
        Option<f64>
    )| {
        let to = match (x, y, z) {
            (Some(x), Some(y), Some(z)) => Some(kept("entity.traceTo", x, y, z)?),
            _ => None,
        };
        context(lua, |c| {
            let read = |is: &In3d| is.trace.as_ref().map(|t| t.to);
            let id = with(c, id, ("entity.traceTo", "Trace"), |is| is.trace.is_some())?;
            let trace = c.world.get_mut(id);
            let trace = trace.and_then(|e| e.in3d.as_deref_mut()?.trace.as_mut());
            if let Some((trace, to)) = trace.zip(to) {
                let most = crate::in3d::SIZES[1];
                trace.to = to.map(|v| v.clamp(-most, most));
            }
            let [x, y, z] = c.world.in3d(id).and_then(read).unwrap_or_default();
            Ok::<_, String>((wide(x), wide(y), wide(z)))
        })
        .and_then(|read| read.map_err(mlua::Error::runtime))
    });
    call!(lua, engine, "sweep_entity3", |lua,
                                         (id, x, y, z, but): (
        f64,
        f64,
        f64,
        f64,
        Numbers
    )| {
        let by = kept("entity.sweep", x, y, z)?;
        context(lua, |c| {
            let id = found(c, id).ok()?;
            let mut named = Named::new(&c.world, &but);
            named.but.push(id);
            let [low, high] = c.world.box3(id)?;
            let size = [0, 1, 2].map(|n| high[n] - low[n]);
            let from = [0, 1, 2].map(|n| (high[n] + low[n]) / 2.0);
            let to = [0, 1, 2].map(|n| from[n] + by[n]);
            let asked = Asked3::Box(size, Turn3::NONE);
            numbers_of(c.world.sweep3(&asked, from, to, named.of()))
        })
    });
    call!(lua, engine, "line_all3", |lua,
                                     (ends, but): (
        Numbers,
        Numbers
    )| {
        let [a, b, c, d, e, f] = few("Colliders.lineTraceAll", &ends)?;
        context(lua, |ctx| {
            let named = Named::new(&ctx.world, &but);
            let all = ctx.world.shoot3([a, b, c], [d, e, f], named.of());
            let all = all.into_iter().filter_map(|hit| numbers_of(Some(hit)));
            all.collect::<Vec<[f64; 8]>>()
        })
    });
    call!(
        lua,
        engine,
        "within_of3",
        |lua, (at, shape, size, turn, but): (Numbers, String, Numbers, Numbers, Numbers)| {
            let at = few("Colliders", &at)?;
            let asked = asked(&shape, &size, &turn)?;
            context(lua, |c| {
                let named = Named::new(&c.world, &but);
                let all = c.world.within_shape3(&asked, at, named.of()).into_iter();
                all.map(to_number).collect::<Vec<f64>>()
            })
        }
    );
    call!(lua, engine, "nearest_of3", |lua,
                                       (x, y, z, far, but): (
        f64,
        f64,
        f64,
        f64,
        Numbers
    )| {
        let at = kept("Colliders.nearest", x, y, z)?;
        let [far] = few("Colliders.nearest", &[far])?;
        context(lua, |c| {
            let named = Named::new(&c.world, &but);
            numbers_of(c.world.nearest3(at, far, named.of()))
        })
    });
    call!(lua, engine, "apart3", |lua, (one, other): (f64, f64)| {
        context(lua, |c| {
            let (one, other) = (found(c, one).ok()?, found(c, other).ok()?);
            let solid = c.world.apart3(one, other);
            let places = || {
                let (one, other) = (c.world.place3(one)?.at, c.world.place3(other)?.at);
                let by = [0, 1, 2].map(|n| one[n] - other[n]);
                Some((by[0] * by[0] + by[1] * by[1] + by[2] * by[2]).sqrt())
            };
            solid.or_else(places).map(wide)
        })
    });
    call!(lua, engine, "free_place3", |lua,
                                       (at, size, far, but): (
        Numbers,
        Numbers,
        f64,
        Numbers
    )| {
        let tool = "Colliders.freePlace";
        let (at, size, [far]) = (few(tool, &at)?, few(tool, &size)?, few(tool, &[far])?);
        context(lua, |c| {
            let named = Named::new(&c.world, &but);
            let free = c.world.free_place3(at, size, far, named.of());
            let [x, y, z] = free.map_or([None; 3], |v| v.map(|v| Some(wide(v))));
            (x, y, z)
        })
    });
    call!(lua, engine, "blast3", |lua,
                                  (
        at,
        radius,
        strength,
        sheltered,
    ): (Numbers, f64, f64, bool)| {
        let at = few("World.blast", &at)?;
        let [radius, strength] = few("World.blast", &[radius, strength])?;
        context(lua, |c| {
            let pushed = c.world.blast3(at, radius.max(0.0), strength, sheltered);
            c.changed.extend(pushed.iter().copied());
            pushed.into_iter().map(to_number).collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "throw_path3", |lua,
                                       (from, speed, how, but): (
        Numbers,
        Numbers,
        Numbers,
        Numbers
    )| {
        let tool = "World.throwPath";
        let (from, speed) = (few(tool, &from)?, few(tool, &speed)?);
        let [lasts, gravity, round] = few(tool, &how)?;
        context(lua, |c| {
            let named = Named::new(&c.world, &but);
            let thrown = Thrown3 {
                lasts,
                seconds: c.delta() as f32,
                gravity,
                round,
                of: named.of(),
            };
            let path = c.world.throw_path3(from, speed, &thrown);
            path.into_iter().flatten().map(wide).collect::<Vec<f64>>()
        })
    });
    Ok(())
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "place3", |lua, (id, what): (f64, String)| {
        let read = on_entity(lua, id, |e| {
            let is = e.in3d.as_deref()?;
            Some(match what.as_str() {
                "position" => is.position,
                "turn" => is.turn,
                _ => [is.size, 0.0, 0.0],
            })
        })?;
        let [x, y, z] = read
            .flatten()
            .map_or([None; 3], |of| of.map(|v| Some(wide(v))));
        Ok((x, y, z))
    });
    call!(lua, engine, "set_place3", |lua,
                                      (id, what, x, y, z): (
        f64,
        String,
        f64,
        f64,
        f64
    )| {
        let of = kept(&format!("entity.{what}"), x, y, z)?;
        change_entity(lua, id, |e| {
            let Some(is) = e.in3d.as_deref_mut() else {
                return;
            };
            match what.as_str() {
                "position" => is.position = placed(of),
                "turn" => is.turn = turned(of),
                _ => is.size = of[0].clamp(0.001, 1000.0),
            }
        })
    });
    call!(lua, engine, "colour3", |lua, (id, of): (f64, String)| {
        context(lua, |c| {
            told(coloured(c, id, &of).map(|id| {
                let is = c.world.in3d(id);
                let colour = is.and_then(|is| match of.as_str() {
                    "Light" => is.light.map(|light| light.colour),
                    _ => is.shape.as_ref().map(|shape| shape.colour),
                });
                colour.unwrap_or_default()
            }))
        })
    });
    call!(lua, engine, "set_colour3", |lua,
                                       (id, of, r, g, b): (
        f64,
        String,
        f64,
        f64,
        f64
    )| {
        let colour = kept("entity.colour", r, g, b)?.map(|v| v.clamp(0.0, 1.0));
        context(lua, |c| {
            let id = match coloured(c, id, &of) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let is = c.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
            if let Some(is) = is {
                match (of.as_str(), &mut is.light, &mut is.shape) {
                    ("Light", Some(light), _) => light.colour = colour,
                    ("Shape", _, Some(shape)) => shape.colour = colour,
                    _ => {}
                }
                c.changed.insert(id);
            }
            None
        })
    });
    call!(lua, engine, "speed3", |lua, (id, what): (f64, String)| {
        context(lua, |c| {
            let tool = format!("entity.{what}");
            told(with(c, id, (&tool, "Body"), has_body).map(|id| {
                let (moving, spinning) = c.world.speed3(id);
                if what == "moving" {
                    moving
                } else {
                    spinning.map(f32::to_degrees)
                }
            }))
        })
    });
    call!(lua, engine, "set_speed3", |lua,
                                      (id, what, x, y, z): (
        f64,
        String,
        f64,
        f64,
        f64
    )| {
        let tool = format!("entity.{what}");
        let speed = kept(&tool, x, y, z)?;
        context(lua, |c| {
            let id = match with(c, id, (&tool, "Body"), has_body) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            if what == "moving" {
                c.world.set_speed3(id, Some(speed), None);
            } else {
                let speed = speed.map(f32::to_radians);
                c.world.set_speed3(id, None, Some(speed));
            }
            c.changed.insert(id);
            None
        })
    });
    call!(lua, engine, "number3", |lua, (id, name): (f64, String)| {
        context(lua, |c| match read_number(c, id, &name) {
            Ok(value) => (Some(value), None),
            Err(why) => (None, Some(why)),
        })
    });
    call!(lua, engine, "set_number3", |lua,
                                       (id, name, value): (
        f64,
        String,
        Option<f64>
    )| {
        context(lua, |c| set_number(c, id, &name, value).err())
    });
    call!(lua, engine, "switch3", |lua, (id, name): (f64, String)| {
        context(lua, |c| match switch(c, id, &name, None) {
            Ok(on) => (Some(on), None),
            Err(why) => (None, Some(why)),
        })
    });
    call!(lua, engine, "set_switch3", |lua,
                                       (id, name, on): (
        f64,
        String,
        bool
    )| {
        context(lua, |c| switch(c, id, &name, Some(on)).err())
    });
    call!(lua, engine, "hit3", |lua, asked: AskedHit| {
        let (id, how, x, y, z, ax, ay, az) = asked;
        let tool = format!("entity.{how}( … )");
        let strength = kept(&tool, x, y, z)?;
        let at = match (ax, ay, az) {
            (Some(x), Some(y), Some(z)) => Some(kept(&tool, x, y, z)?),
            _ => None,
        };
        context(lua, |c| {
            let id = match with(c, id, (&tool, "Body"), has_body) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let world = &mut c.world;
            match how.as_str() {
                "knock" => world.knock3(id, strength, at, Hits::Once),
                "pushOn" => world.knock3(id, strength, at, Hits::ThisTick),
                "knockRound" => world.spin3(id, strength, Hits::Once),
                "twist" => world.spin3(id, strength, Hits::ThisTick),
                _ => {
                    world.push3(id, strength) || {
                        let (now, _) = world.speed3(id);
                        let speed = [0, 1, 2].map(|n| now[n] + strength[n]);
                        world.set_speed3(id, Some(speed), None)
                    }
                }
            };
            None
        })
    });
    call!(lua, engine, "rest3", |lua, (id, rests): (f64, bool)| {
        context(lua, |c| {
            if let Ok(id) = found(c, id) {
                c.world.rest3(id, rests);
            }
        })
    });
    call!(lua, engine, "is3", |lua, (id, what): (f64, String)| {
        context(lua, |c| {
            let Ok(id) = found(c, id) else {
                return false;
            };
            if what == "resting" {
                return c.world.is_resting3(id);
            }
            if what == "heldUp" {
                return c.world.is_held_up3(id);
            }
            let is = c.world.in3d(id).and_then(|is| is.character.as_ref());
            let goes = is.and_then(|c| c.going).unwrap_or_default();
            match what.as_str() {
                "ground" => goes.ground,
                "wall" => goes.wall,
                "crouching" => goes.low,
                _ => goes.swims,
            }
        })
    });
    call!(lua, engine, "depth3", |lua, id: f64| {
        context(lua, |c| {
            found(c, id).map_or(0.0, |id| wide(c.world.depth3(id)))
        })
    });
    call!(lua, engine, "speed_at3", |lua,
                                     (id, x, y, z): (
        f64,
        f64,
        f64,
        f64
    )| {
        let at = kept("entity.speedAt", x, y, z)?;
        context(lua, |c| {
            let speed = found(c, id).map(|id| c.world.speed_at3(id, at));
            let [x, y, z] = speed.unwrap_or_default().map(wide);
            (x, y, z)
        })
    });
    call!(lua, engine, "touching3", |lua, id: f64| {
        context(lua, |c| {
            let all = found(c, id).map(|id| c.world.touching3(id));
            let all = all.unwrap_or_default().into_iter();
            all.map(to_number).collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "stands_on3", |lua, id: f64| {
        context(lua, |c| {
            let id = found(c, id).ok()?;
            c.world.stands_on3(id).map(to_number)
        })
    });
    call!(lua, engine, "seen3", |lua,
                                 (id, out, x, y, z): (
        f64,
        bool,
        f64,
        f64,
        f64
    )| {
        let tool = if out {
            "entity.toWorld"
        } else {
            "entity.toOwn"
        };
        let at = kept(tool, x, y, z)?;
        context(lua, |c| {
            let place = found(c, id).ok().and_then(|id| c.world.place3(id));
            let seen = place.map(|p| if out { p.point(at) } else { p.into_own(at) });
            let [x, y, z] = seen.map_or([None; 3], |v| v.map(|v| Some(wide(v))));
            (x, y, z)
        })
    });
    call!(lua, engine, "within3", |lua,
                                   (x, y, z, distance, tag): (
        f64,
        f64,
        f64,
        f64,
        String
    )| {
        let at = kept("World.within", x, y, z)?;
        context(lua, |c| {
            let all = within(&c.world, at, distance as f32, &tag).into_iter();
            all.map(to_number).collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "break_apart3", |lua,
                                        (id, bits, x, y, z): (
        f64,
        f64,
        Option<f64>,
        Option<f64>,
        Option<f64>
    )| {
        let at = match (x, y, z) {
            (Some(x), Some(y), Some(z)) => Some(kept("entity.breakApart", x, y, z)?),
            _ => None,
        };
        context(lua, |c| {
            let Ok(id) = found(c, id) else {
                return Vec::new();
            };
            let made = c.world.shatter3(id, bits.clamp(2.0, 1000.0) as u32, at);
            c.broke(id, made)
        })
    });
    call!(lua, engine, "slice3", |lua, (id, line): (f64, Vec<f64>)| {
        let [x, y, z, a, b, d] = line[..] else {
            return Ok(Vec::new());
        };
        let at = kept("entity.slice", x, y, z)?;
        let facing = kept("entity.slice", a, b, d)?;
        context(lua, |c| {
            let Ok(id) = found(c, id) else {
                return Vec::new();
            };
            let made = c.world.slice3(id, at, facing);
            c.broke(id, made)
        })
    });
    call!(lua, engine, "stir_water3", |lua,
                                       (at, radius, high): (
        Vec<f64>,
        f64,
        f64
    )| {
        let at = few("World.stirWater", &at)?;
        let [radius, high, _] = kept("World.stirWater", radius, high, 0.0)?;
        context(lua, |c| c.world.stir_water3(at, radius, high))
    });
    call!(lua, engine, "water3", |lua, (x, y, z): (f64, f64, f64)| {
        let at = kept("World.waterAt", x, y, z)?;
        context(lua, |c| c.world.water3(at).map(wide))
    });
    call!(lua, engine, "gravity3", |lua, ()| {
        context(lua, |c| {
            let [x, y, z] = c.world.gravity3().map(wide);
            (x, y, z)
        })
    });
    call!(
        lua,
        engine,
        "set_gravity3",
        |lua, (x, y, z): (f64, f64, f64)| {
            let pull = kept("World.setGravity", x, y, z)?;
            context(lua, |c| c.world.set_gravity3(pull))
        }
    );
    call!(lua, engine, "look3", |lua, (): ()| {
        context(lua, |c| c.world.look_name().map(str::to_string))
    });
    call!(lua, engine, "set_look3", |lua,
                                     (name, seconds): (
        Option<String>,
        f64
    )| {
        let [seconds] = few("World.setLook", &[seconds])?;
        context(lua, |c| c.world.set_look(name, seconds))
    });
    call!(lua, engine, "camera3", |lua, what: String| {
        context(lua, |c| {
            let camera = c.world.camera3();
            let place: Option<Place3> = camera.and_then(|id| c.world.place3(id));
            let read = place.map(|p| match what.as_str() {
                "position" => p.at,
                _ => Turn3::degrees(&p.turn),
            });
            let [x, y, z] = read.map_or([None; 3], |v| v.map(|v| Some(wide(v))));
            (x, y, z)
        })
    });
    asks(lua, engine)?;
    // Where what's just been made stands.
    call!(lua, engine, "put3", |lua,
                                (id, x, y, z): (
        f64,
        f64,
        f64,
        f64
    )| {
        let at = kept("World.make", x, y, z)?;
        context(lua, |c| {
            let Ok(id) = found(c, id) else {
                return;
            };
            if let Some(place) = c.world.place3(id) {
                let family = super::things::family(&c.world, id).into_iter();
                let stood = family.filter_map(|id| Some((id, c.world.stood(id)?)));
                let stood: Vec<_> = stood.collect();
                c.world.put3(id, &Place3 { at, ..place });
                for (id, was) in stood {
                    c.world.hang_as(id, &was);
                }
                c.changed.insert(id);
            }
        })
    });
    Ok(())
}

#[cfg(test)]
#[path = "space3_tests.rs"]
mod tests;
