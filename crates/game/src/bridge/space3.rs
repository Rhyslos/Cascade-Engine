//! Game code in a 3D level: the library as a 3D game has it, made from the 2D
//! one with what's flat left out and what's 3D's own put in, and an entity's
//! place, turn, body and character there.

use super::context::{
    Context, change_entity, context, from_number, on_entity, real, to_number, wide,
};
use crate::body::HEAVIEST;
use crate::body_calls3::Hits;
use crate::in3d::{In3d, Place3, Turn3, V3};
use crate::world::{EntityId, World};
use cas::mlua::{self, Lua};

/// What of the library a 3D game keeps, by name: anything not here is for flat
/// games.
const KEPT: &[&str] = &[
    "Entity",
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
];

/// What of an entity a 3D game keeps as it is.
const KEPT_OF_ENTITY: &[&str] = &[
    "Touched",
    "Parted",
    "Rested",
    "Woke",
    "Landed",
    "HitWall",
    "Jumped",
    "size",
    "parent",
    "visible",
    "soundOn",
    "keepsRunning",
    "characterOn",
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

/// What of `World` a 3D game hasn't, though nothing about it is flat.
const NOT_OF_WORLD: &[&str] = &["tileMap", "setLight", "light", "setLook", "look", "visit"];

/// What an entity in 3D has of its own.
const OF_ENTITY: &str = "    -- Where it is, in metres, across, up and forward; relative to its parent, if it has one.
    Vector3 position: [0, 0, 0];
    -- How it's turned, in degrees about x, y and z; relative to its parent, if it has one.
    Rotation turn: [0, 0, 0];
    -- Its shape's colour.
    Colour colour: [1, 1, 1];
    -- How fast it goes, in metres a second. Set, its body goes that fast.
    Vector3 moving: [0, 0, 0];
    -- How fast it spins about each axis, in degrees a second. Set, its body does.
    Vector3 spinning: [0, 0, 0];
    -- What its body weighs, in tonnes. Set to nothing, what its shapes make it.
    float weight: 1;
    -- Its body's share of the world's gravity: 0 floats, under 0 rises.
    float gravity: 1;
    -- How well its collider grips: 0 is ice, 1 rubber.
    float grip: 0.6;
    -- How much of its speed something bounces off its collider with, from 0 to 1.
    float bounce: 0;
    -- Whether its area does what it does: water, wind, a pull.
    bool areaOn: true;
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
    -- How deep under water its place is, in metres: 0 out of it.
    method float depth() { return 0; }
    -- Where a place of its own is in the world: `[0, 0, 1]` is a metre ahead of it.
    method Vector3 toWorld(Vector3 own) { return [0, 0, 0]; }
    -- Where a place in the world is as it sees it.
    method Vector3 toOwn(Vector3 place) { return [0, 0, 0]; }
";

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
    -- Sets how gravity pulls bodies.
    method setGravity(Vector3 pull) { }
";

/// The modules only a 3D game has.
const OWN: &str = "-- The camera the game's seen through.
export single module Camera {
    -- Where it is, in the world.
    method Vector3 position() { return [0, 0, 0]; }
    -- How it's turned.
    method Rotation turn() { return [0, 0, 0]; }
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
                "Sound" => !member.contains("Vector2"),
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
local STRENGTH = "how hard, across, up and forward, like `[0, 5, 0]`"

local get, set = {}, {}
for _, name in { "weight", "gravity", "grip", "bounce" } do
	get[name] = function(id)
		local value, problem = engine.number3(id, name)
		check(problem)
		return value
	end
	set[name] = function(id, value)
		check(engine.set_number3(id, name, value))
	end
end
for _, name in { "characterOn", "areaOn" } do
	get[name] = function(id)
		local value, problem = engine.switch3(id, name)
		check(problem)
		return value
	end
	set[name] = function(id, value)
		check(engine.set_switch3(id, name, value == true))
	end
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
get.colour = function(id)
	local r, g, b, problem = engine.colour3(id)
	check(problem)
	return if r == nil then nil else V.colour(r, g, b)
end
set.colour = function(id, value)
	if value == nil then
		V.stop("entity.colour was given nothing: give it a colour, like `[1, 0.5, 0]`.")
	end
	check(engine.set_colour3(id, value.r, value.g, value.b))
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
		isOnGround = function(e)
			return engine.is3(ids[e], "ground")
		end,
		hitWall = function(e)
			return engine.is3(ids[e], "wall")
		end,
		isSwimming = function(e)
			return engine.is3(ids[e], "swimming")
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
			setGravity = function(_, pull)
				engine.set_gravity3(needs(pull, "World.setGravity( … )", "a pull across, up and forward, like `[0, -20, 0]`"))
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

fn read_number(c: &Context, id: f64, name: &str) -> Result<f64, String> {
    let tool = format!("entity.{name}");
    let value = match name {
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
                _ => body
                    .and_then(|b| b.weight)
                    .or_else(|| Some(is?.character.as_ref()?.weight))
                    .or_else(|| c.world.weight3(id)),
            }
        }
    };
    Ok(wide(value.unwrap_or(1.0)))
}

fn set_number(c: &mut Context, id: f64, name: &str, value: Option<f64>) -> Result<(), String> {
    let tool = format!("entity.{name}");
    let is_collider = matches!(name, "grip" | "bounce");
    let id = if is_collider {
        with(c, id, (&tool, "Collider"), |is| is.collider.is_some())?
    } else {
        with(c, id, (&tool, "Body"), has_body)?
    };
    let (low, high) = match name {
        "weight" => (0.0, HEAVIEST),
        "gravity" => (-crate::body::MOST_GRAVITY, crate::body::MOST_GRAVITY),
        "grip" => (0.0, crate::solid3::MOST_GRIP),
        _ => (0.0, 1.0),
    };
    if value.is_none() && name != "weight" {
        return Err(format!("{tool} was given nothing: give it a number."));
    }
    let fits =
        |v: f64| (f64::from(low)..=f64::from(high)).contains(&v) && !(name == "weight" && v == 0.0);
    if let Some(value) = value.filter(|v| !fits(*v)) {
        let low = if name == "weight" {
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
    match (name, &mut is.body, &mut is.character, &mut is.collider) {
        ("weight", Some(body), ..) => body.weight = value,
        ("weight", _, Some(character), _) => character.weight = value.unwrap_or(0.08),
        ("gravity", Some(body), ..) => body.gravity = value.unwrap_or(1.0),
        ("grip", .., Some(collider)) => collider.grip = value.unwrap_or(0.6),
        ("bounce", .., Some(collider)) => collider.bounce = value.unwrap_or(0.0),
        _ => {}
    }
    c.changed.insert(id);
    Ok(())
}

/// The character's or the area's switch `name`, read, and set to `on` if it's
/// given.
fn switch(c: &mut Context, id: f64, name: &str, on: Option<bool>) -> Result<bool, String> {
    let tool = format!("entity.{name}");
    let is_character = name == "characterOn";
    let needs = if is_character { "Character" } else { "Area" };
    let id = with(c, id, (&tool, needs), |is| {
        if is_character {
            is.character.is_some()
        } else {
            is.area.is_some()
        }
    })?;
    let read = |is: &In3d| {
        let character = is.character.as_ref().filter(|_| is_character);
        character.map_or_else(|| is.area.as_ref().is_some_and(|a| !a.off), |c| c.on)
    };
    let was = c.world.in3d(id).is_some_and(read);
    if let Some(on) = on.filter(|on| *on != was)
        && let Some(is) = c.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut())
    {
        match (&mut is.character, &mut is.area) {
            (Some(character), _) if is_character => character.on = on,
            (_, Some(area)) => area.off = !on,
            _ => {}
        }
        c.changed.insert(id);
        return Ok(on);
    }
    Ok(was)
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
                "position" => {
                    let most = crate::in3d::FARTHEST;
                    is.position = of.map(|v| v.clamp(-most, most));
                }
                "turn" => is.turn = of,
                _ => is.size = of[0].clamp(0.001, 1000.0),
            }
        })
    });
    call!(lua, engine, "colour3", |lua, id: f64| {
        context(lua, |c| {
            let has = |is: &In3d| is.shape.is_some();
            let id = with(c, id, ("entity.colour", "Shape"), has);
            let shape = |id| Some(c.world.in3d(id)?.shape.as_ref()?.colour);
            told(id.map(|id| shape(id).unwrap_or_default()))
        })
    });
    call!(lua, engine, "set_colour3", |lua,
                                       (id, r, g, b): (
        f64,
        f64,
        f64,
        f64
    )| {
        let colour = kept("entity.colour", r, g, b)?.map(|v| v.clamp(0.0, 1.0));
        context(lua, |c| {
            let has = |is: &In3d| is.shape.is_some();
            let id = match with(c, id, ("entity.colour", "Shape"), has) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let is = c.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
            if let Some(shape) = is.and_then(|is| is.shape.as_mut()) {
                shape.colour = colour;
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
            let is = c.world.in3d(id).and_then(|is| is.character.as_ref());
            let goes = is.and_then(|c| c.going).unwrap_or_default();
            match what.as_str() {
                "ground" => goes.ground,
                "wall" => goes.wall,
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
        let at = kept("entity.toWorld", x, y, z)?;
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
                c.world.put3(id, &Place3 { at, ..place });
                c.changed.insert(id);
            }
        })
    });
    Ok(())
}

#[cfg(test)]
#[path = "space3_tests.rs"]
mod tests;
