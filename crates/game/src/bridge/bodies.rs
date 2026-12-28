//! Bodies in game code: how fast they go, knocking and pushing them, what
//! they touch and hear as they do, what never meets, and gravity. In game
//! code, `entity.moving`, `spinning`, `weight` and the like, `knock`,
//! `pushOn`, `touching`, `contacts`, `standsOn`, and the events `Touched`,
//! `Parted`, `Bumped`, `Rested`, `Woke` and `Crushed`; `World.gravity`.

use super::context::{
    Carried, Context, Told, context, degrees, from_number, real, to_number, wide,
};
use crate::bodies::Happened;
use crate::body::HEAVIEST;
use crate::colliders::{MOST_GRIP, Surface};
use crate::world::EntityId;
use cas::mlua::{self, Lua};

/// Its modules in game code's library.
pub(super) const LIBRARY: &str = "-- How two things came together, as `Bumped` tells it.
export module Bump {
    -- Where they met, in the world.
    Vector2 point: [0, 0];
    -- Which way what was bumped into faces there.
    Vector2 normal: [0, 0];
    -- How fast they came together, in units a second.
    float speed: 0;
    -- How hard: the weight it stopped, times how fast.
    float strength: 0;
    -- What it bumped into is made of, or nothing.
    Material material: nothing;
}

-- A place something is touched; its `entity` is what's touched there.
export module Contact {
    -- Where, in the world.
    Vector2 point: [0, 0];
    -- Which way what's touched faces.
    Vector2 normal: [0, 0];
    -- How hard they press on each other: a weight of 1 resting presses with gravity's strength.
    float push: 0;
}
";

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str =
    "    -- Sent as it begins to touch something, when one of the two has a body or walks.
    event Touched(Entity other);
    -- Sent as it no longer touches it: once for every Touched.
    event Parted(Entity other);
    -- Sent as it comes together with something fast enough to bounce.
    event Bumped(Entity other, Bump how);
    -- Sent as its body comes to rest and falls asleep.
    event Rested();
    -- Sent as something wakes its body.
    event Woke();
    -- Sent when something pressed it with nowhere to go. It passes through that from then on.
    event Crushed(Entity by);
    -- Sent as a hit breaks it, just before it's gone: its bits are there already.
    event Broken();
";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- How fast it goes, in units a second. Set, its body goes that fast.
        Vector2 moving: [0, 0];
        -- How fast it spins, in degrees a second, anticlockwise. Set, its body does.
        float spinning: 0;
        -- Whether its body is part of the physics. Off, it passes through everything.
        bool bodyOn: true;
        -- Whether its collider is on. Off, it's as if it had none.
        bool colliderOn: true;
        -- Whether its body is held still. Let go, it goes on as it was.
        bool frozen: false;
        -- What its body weighs. Set to nothing, what its size makes it.
        float weight: 1;
        -- Its body's share of the world's gravity: 0 floats, under 0 rises.
        float gravity: 1;
        -- How well its collider grips: 0 is ice, 1 rubber.
        float grip: 0.6;
        -- How much of its speed something bounces off its collider with, from 0 to 1.
        float bounce: 0;
        -- Whether its collider is solid only from above.
        bool oneWay: false;
        -- What its collider is made of, or nothing.
        Material material: nothing;
";

/// Its methods in game code's `Entity`, stand-ins for the engine's own.
pub(super) const ENTITY_METHODS: &str = "    -- Knocks it once, as a hit does: the strength over its weight is how much faster it goes.
    -- Landing at a place in the world, it spins it too. Turned, the strength is its own way round.
    method knock(Vector2 strength, Vector2 at: nothing, bool turned: false) { }
    -- Knocks its body round once, anticlockwise.
    method knockRound(float strength) { }
    -- Pushes its body for this tick, as an engine does: use it in update.
    method pushOn(Vector2 strength, Vector2 at: nothing, bool turned: false) { }
    -- Twists its body for this tick, anticlockwise: use it in update.
    method twist(float strength) { }
    -- Sends its body to a place over the next tick, pushing what's in its way. Times it's used in a row, it follows.
    method glideTo(Vector2 to, float turn: nothing) { }
    -- Puts its body to rest at once, until something wakes it.
    method rest() { }
    -- Wakes its body.
    method wake() { }
    -- Whether its body is at rest.
    method bool isResting() { return false; }
    -- How fast a place on it goes: spinning, its edges go faster than its middle.
    method Vector2 speedAt(Vector2 point) { return [0, 0]; }
    -- What it touches now, when one of the two has a body or walks.
    method Array(Entity) touching() { return []; }
    -- Whether it touches this now.
    method bool touches(Entity other) { return false; }
    -- Everywhere it's touched now, and how hard.
    method Array(Contact) contacts() { return []; }
    -- What it stands on, or nothing.
    method Entity standsOn() { return nothing; }
    -- Which way what it stands on faces: straight up on level ground, nothing in the air.
    method Vector2 groundNormal() { return nothing; }
    -- What the ground under it is made of, or nothing: for footsteps.
    method Material groundMaterial() { return nothing; }
    -- Which way the wall it last went against faces, or nothing.
    method Vector2 wallNormal() { return nothing; }
    -- The body it's pushing, or nothing.
    method Entity isPushing() { return nothing; }
    -- Holds on to something, going where it goes, until it stands on something else or lets go.
    method holdOnto(Entity other) { }
    -- Lets go of what it holds on to.
    method letGo() { }
    -- Has it and another pass through each other, or meet again.
    method passThrough(Entity other, bool on: true) { }
    -- Gives its collider the shape going round these places, each from its own place: three or
    -- more, never crossing itself. Holes are cut out of it with cutHole.
    method setShape(Array(Vector2) points) { }
    -- Cuts a hole in its collider's shape, going round these places inside it.
    method cutHole(Array(Vector2) points) { }
    -- The places its collider's shape goes round, each from its own place.
    method Array(Vector2) shape() { return []; }
    -- Breaks it into bits, more of them near a place, and takes it away: the bits.
    method Array(Entity) breakApart(int bits: 6, Vector2 at: nothing) { return []; }
    -- Slices it along the line through a place going a way, and takes it away: its parts, or none if the line misses it.
    method Array(Entity) slice(Vector2 at, Vector2 along) { return []; }
    -- Why it and another don't touch, in words, for finding out while making the game.
    method string whyApart(Entity other) { return \"\"; }
";

/// `World`'s methods about gravity, in game code's library.
pub(super) const WORLD_METHODS: &str =
    "    -- How gravity pulls bodies, in units a second faster each second, across and up.
    method Vector2 gravity() { return [0, -50]; }
    -- Sets how gravity pulls bodies.
    method setGravity(Vector2 pull) { }
    -- Breaks the tiles with strength near a place, whatever their strength if none's given: how many.
    method int breakTiles(Vector2 at, float radius: 0.1, float strength: nothing) { return 0; }
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids = E.ids

local function check(problem)
	if problem ~= nil then
		V.stop(problem)
	end
end

-- A place or a strength given, as its two numbers, or none.
local function pair(value)
	if value == nil then
		return nil, nil
	end
	return value.x, value.y
end

local function needs(value, tool: string, like: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it " .. like .. ".")
	end
end

-- A number of the body or collider, read and set by name.
local function number(name: string)
	return function(id)
		local value, problem = engine.body_number(id, name)
		check(problem)
		return value
	end, function(id, value)
		check(engine.set_body_number(id, name, value))
	end
end
local function switch(name: string)
	return function(id)
		local value, problem = engine.body_switch(id, name)
		check(problem)
		return value
	end, function(id, value)
		check(engine.set_body_switch(id, name, value == true))
	end
end

local get, set = {}, {}
for _, name in { "spinning", "weight", "gravity", "grip", "bounce" } do
	get[name], set[name] = number(name)
end
for _, name in { "bodyOn", "colliderOn", "frozen", "oneWay" } do
	get[name], set[name] = switch(name)
end
get.moving = function(id)
	local x, y, problem = engine.body_moving(id)
	check(problem)
	return if x == nil then nil else E.v2(x, y)
end
set.moving = function(id, value)
	needs(value, "entity.moving", "a speed across and up, like `[3, 0]`")
	check(engine.set_body_moving(id, value.x, value.y))
end

get.material = function(id)
	return E.option("Material", engine.material_of(id))
end
set.material = function(id, value)
	check(engine.set_material(id, if value == nil then nil else V.option_path(value)))
end

-- A list of places as their numbers in a row.
local function places(list, tool: string)
	if list == nil then
		V.stop(tool .. " was given nothing: give it a list of places, like `[[0, 0], [1, 0], [0, 1]]`.")
	end
	local numbers = {}
	for _, place in V.each(list) do
		table.insert(numbers, place.x)
		table.insert(numbers, place.y)
	end
	return numbers
end

local function entity_or_nothing(id)
	return if id == nil then nil else E.entity(id)
end
local function way_or_nothing(x, y)
	return if x == nil then nil else E.v2(x, y)
end

return {
	get = get,
	set = set,
	entity = {
		knock = function(e, strength, at, turned)
			needs(strength, "entity.knock( … )", "how hard, across and up, like `[0, 5]`")
			local x, y = pair(at)
			check(engine.body_knock(ids[e], strength.x, strength.y, x, y, turned == true, false))
		end,
		pushOn = function(e, strength, at, turned)
			needs(strength, "entity.pushOn( … )", "how hard, across and up, like `[0, 60]`")
			local x, y = pair(at)
			check(engine.body_knock(ids[e], strength.x, strength.y, x, y, turned == true, true))
		end,
		knockRound = function(e, strength)
			check(engine.body_turn(ids[e], tonumber(strength) or 0, false))
		end,
		twist = function(e, strength)
			check(engine.body_turn(ids[e], tonumber(strength) or 0, true))
		end,
		glideTo = function(e, to, turn)
			needs(to, "entity.glideTo( … )", "a place in the world, like `door.position`")
			check(engine.body_glide(ids[e], to.x, to.y, turn))
		end,
		rest = function(e)
			check(engine.body_rest(ids[e], true))
		end,
		wake = function(e)
			check(engine.body_rest(ids[e], false))
		end,
		isResting = function(e)
			return engine.body_resting(ids[e])
		end,
		speedAt = function(e, point)
			needs(point, "entity.speedAt( … )", "a place in the world, like `entity.position + [1, 0]`")
			local x, y = engine.body_speed_at(ids[e], point.x, point.y)
			return E.v2(x or 0, y or 0)
		end,
		touching = function(e)
			local found = {}
			for _, n in engine.body_touching(ids[e]) do
				table.insert(found, E.entity(n))
			end
			return V.list(found, "Entity")
		end,
		touches = function(e, other)
			return other ~= nil and engine.body_touches(ids[e], ids[other])
		end,
		contacts = function(e)
			local found = {}
			for _, c in engine.body_contacts(ids[e]) do
				table.insert(
					found,
					V.attach_with(
						"Contact",
						{ entity = E.entity(c[1]) },
						{ point = E.v2(c[2], c[3]), normal = E.v2(c[4], c[5]), push = c[6] }
					)
				)
			end
			return V.list(found, "Contact")
		end,
		standsOn = function(e)
			local id = engine.stands_on(ids[e])
			return entity_or_nothing(id)
		end,
		groundNormal = function(e)
			local _, x, y = engine.stands_on(ids[e])
			return way_or_nothing(x, y)
		end,
		groundMaterial = function(e)
			return E.option("Material", engine.ground_material(ids[e]))
		end,
		wallNormal = function(e)
			return way_or_nothing(engine.wall_normal(ids[e]))
		end,
		isPushing = function(e)
			return entity_or_nothing(engine.pushing(ids[e]))
		end,
		holdOnto = function(e, other)
			needs(other, "entity.holdOnto( … )", "the entity to hold on to")
			engine.hold_onto(ids[e], ids[other])
		end,
		letGo = function(e)
			engine.hold_onto(ids[e], nil)
		end,
		passThrough = function(e, other, on)
			needs(other, "entity.passThrough( … )", "the entity it's to pass through")
			engine.pass_through(ids[e], ids[other], on ~= false)
		end,
		breakApart = function(e, bits, at)
			local x, y = pair(at)
			local found = {}
			for _, n in engine.break_apart(ids[e], bits or 6, x, y) do
				table.insert(found, E.entity(n))
			end
			return V.list(found, "Entity")
		end,
		slice = function(e, at, along)
			needs(at, "entity.slice( … )", "a place in the world the line goes through")
			needs(along, "entity.slice( … )", "the way the line goes, like `[1, 0]`")
			local found = {}
			for _, n in engine.slice(ids[e], at.x, at.y, along.x, along.y) do
				table.insert(found, E.entity(n))
			end
			return V.list(found, "Entity")
		end,
		setShape = function(e, points)
			check(engine.set_shape(ids[e], places(points, "entity.setShape( … )"), false))
		end,
		cutHole = function(e, points)
			check(engine.set_shape(ids[e], places(points, "entity.cutHole( … )"), true))
		end,
		shape = function(e)
			local numbers, found = engine.shape_of(ids[e]), {}
			for n = 1, #numbers, 2 do
				table.insert(found, E.v2(numbers[n], numbers[n + 1]))
			end
			return V.list(found, "Vector2")
		end,
		whyApart = function(e, other)
			needs(other, "entity.whyApart( … )", "the other entity")
			return engine.why_apart(ids[e], ids[other])
		end,
	},
	hosted = {
		World = {
			gravity = function(_)
				return E.v2(engine.gravity())
			end,
			setGravity = function(_, pull)
				needs(pull, "World.setGravity( … )", "a pull across and up, like `[0, -50]`")
				engine.set_gravity(pull.x, pull.y)
			end,
			breakTiles = function(_, at, radius, strength)
				needs(at, "World.breakTiles( … )", "a place in the world, like `entity.position`")
				return engine.break_tiles(at.x, at.y, radius or 0.1, strength or math.huge)
			end,
		},
	},
}
"#;

/// The entity `id`, which must be there and have a body for `tool`, or why
/// not.
fn with_body(c: &Context, id: f64, tool: &str) -> Result<EntityId, String> {
    let gone = || "That entity isn't there any more.".to_string();
    let id = from_number(&c.world, id).ok_or_else(gone)?;
    let entity = c.world.get(id).ok_or_else(gone)?;
    if entity.body.is_none() {
        return Err(format!(
            "{tool} is for an entity with a Body, and {} has none: give it one with + Component › Body.",
            entity.name
        ));
    }
    Ok(id)
}

/// As [`with_body`], for one with a collider.
fn with_collider(c: &Context, id: f64, tool: &str) -> Result<EntityId, String> {
    let gone = || "That entity isn't there any more.".to_string();
    let id = from_number(&c.world, id).ok_or_else(gone)?;
    let entity = c.world.get(id).ok_or_else(gone)?;
    if entity.collider.is_none() {
        return Err(format!(
            "{tool} is for an entity with a collider, and {} has none: give it one with + Component › Collider.",
            entity.name
        ));
    }
    Ok(id)
}

/// The entity `id` if it has a body and no ready-made character.
pub(super) fn loose(c: &Context, id: f64) -> Option<EntityId> {
    let id = from_number(&c.world, id)?;
    let entity = c.world.get(id)?;
    (entity.body.is_some() && entity.character.is_none()).then_some(id)
}

/// Has the body of `id` go faster by `speed`.
pub(super) fn push(c: &mut Context, id: EntityId, speed: [f64; 2]) {
    let Some((now, _)) = c.world.speed_of(id) else {
        return;
    };
    let speed = [0, 1].map(|n| now[n] + speed[n] as f32);
    let per_unit = c.per_unit;
    c.world.set_speed(id, Some(speed), None, per_unit);
}

/// Whether `name` is about the collider, not the body.
fn of_collider(name: &str) -> bool {
    matches!(name, "grip" | "bounce" | "colliderOn" | "oneWay")
}

fn whose(c: &Context, id: f64, name: &str) -> Result<EntityId, String> {
    let tool = format!("entity.{name}");
    if of_collider(name) {
        with_collider(c, id, &tool)
    } else {
        with_body(c, id, &tool)
    }
}

fn read_number(c: &Context, id: f64, name: &str) -> Result<f64, String> {
    let id = whose(c, id, name)?;
    let gone = || "That entity isn't there any more.".to_string();
    let entity = c.world.get(id).ok_or_else(gone)?;
    let own = entity.collider.as_ref().and_then(|c| c.surface.as_deref());
    let surface = c.world.materials().felt(own);
    let body = entity.body.as_deref();
    let value = match name {
        "spinning" => {
            let spinning = c.world.speed_of(id).map_or(0.0, |(_, spinning)| spinning);
            return Ok(degrees(spinning));
        }
        "weight" => body
            .and_then(|b| b.weight)
            .or_else(|| Some(c.world.weight_of(id)?.0))
            .unwrap_or(1.0),
        "gravity" => body.map_or(1.0, |b| b.gravity),
        "grip" => surface.grip,
        _ => surface.bounce,
    };
    Ok(wide(value))
}

fn set_number(c: &mut Context, id: f64, name: &str, value: Option<f64>) -> Result<(), String> {
    let id = whose(c, id, name)?;
    let per_unit = c.per_unit;
    let Some(value) = value else {
        if name == "weight" {
            if let Some(body) = c.world.get_mut(id).and_then(|e| e.body.as_mut()) {
                body.weight = None;
            }
            return Ok(());
        }
        return Err(format!(
            "entity.{name} was given nothing: give it a number."
        ));
    };
    let (low, high) = match name {
        "weight" => (0.0, HEAVIEST),
        "gravity" => (-crate::body::MOST_GRAVITY, crate::body::MOST_GRAVITY),
        "grip" => (0.0, MOST_GRIP),
        "bounce" => (0.0, 1.0),
        _ => (-1.0e6, 1.0e6),
    };
    let fits = value.is_finite() && (f64::from(low)..=f64::from(high)).contains(&value);
    if !fits || (name == "weight" && value == 0.0) {
        let from = if name == "weight" {
            "more than 0"
        } else {
            "from"
        };
        let from = if name == "weight" {
            from.to_string()
        } else {
            format!("{from} {low}")
        };
        return Err(format!(
            "entity.{name} takes {from} to {high}, and was given {value}."
        ));
    }
    let value = value as f32;
    if name == "spinning" {
        c.world
            .set_speed(id, None, Some(value.to_radians()), per_unit);
        return Ok(());
    }
    // A number set by itself is no longer its material's.
    let felt = c.world.felt_at(id, None);
    let Some(entity) = c.world.get_mut(id) else {
        return Ok(());
    };
    match name {
        "weight" | "gravity" => {
            if let Some(body) = &mut entity.body {
                if name == "weight" {
                    body.weight = Some(value);
                } else {
                    body.gravity = value;
                }
            }
        }
        _ => {
            if let Some(collider) = &mut entity.collider {
                let surface = collider.surface.get_or_insert_default();
                if !felt.material.is_empty() {
                    **surface = Surface {
                        material: String::new(),
                        ..felt
                    };
                }
                if name == "grip" {
                    surface.grip = value;
                } else {
                    surface.bounce = value;
                }
            }
        }
    }
    Ok(())
}

fn read_switch(c: &Context, id: f64, name: &str) -> Result<bool, String> {
    let id = whose(c, id, name)?;
    let entity = c.world.get(id);
    let collider = entity.and_then(|e| e.collider.as_ref());
    let body = entity.and_then(|e| e.body.as_deref());
    Ok(match name {
        "colliderOn" => collider.is_some_and(|c| c.on),
        "oneWay" => collider.is_some_and(|c| c.one_way),
        "frozen" => body.is_some_and(|b| b.frozen),
        _ => body.is_some_and(|b| b.on),
    })
}

fn set_switch(c: &mut Context, id: f64, name: &str, on: bool) -> Result<(), String> {
    let id = whose(c, id, name)?;
    let Some(entity) = c.world.get_mut(id) else {
        return Ok(());
    };
    match name {
        "colliderOn" | "oneWay" => {
            if let Some(collider) = &mut entity.collider {
                if name == "oneWay" {
                    collider.one_way = on;
                } else {
                    collider.on = on;
                }
            }
        }
        _ => {
            if let Some(body) = &mut entity.body {
                if name == "frozen" {
                    body.frozen = on;
                } else {
                    body.on = on;
                }
            }
        }
    }
    c.changed.insert(id);
    Ok(())
}

/// Knocks the ready-made character of `id`, one with no body, by `knock` over
/// its weight: whether it has one.
fn knock_character(c: &mut Context, id: f64, knock: [f32; 2]) -> bool {
    let Some(id) = from_number(&c.world, id) else {
        return false;
    };
    let weight = c.world.weight_of(id).map_or(1.0, |(weight, _)| weight);
    let Some(entity) = c.world.get_mut(id).filter(|e| e.body.is_none()) else {
        return false;
    };
    let Some(character) = entity.character.as_deref_mut() else {
        return false;
    };
    let most = crate::character::HARDEST_PUSH;
    let weight = character.weight.unwrap_or(weight).max(0.001);
    character.push(knock.map(|v| (v / weight).clamp(-most, most)))
}

/// Two numbers as a place, if both are there and real.
fn place(x: Option<f64>, y: Option<f64>) -> Option<[f32; 2]> {
    let (x, y) = (x? as f32, y? as f32);
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(
        lua,
        engine,
        "body_number",
        |lua, (id, name): (f64, String)| {
            context(lua, |c| match read_number(c, id, &name) {
                Ok(value) => (Some(value), None),
                Err(why) => (None, Some(why)),
            })
        }
    );
    call!(lua, engine, "set_body_number", |lua,
                                           (id, name, value): (
        f64,
        String,
        Option<f64>
    )| {
        context(lua, |c| set_number(c, id, &name, value).err())
    });
    call!(
        lua,
        engine,
        "body_switch",
        |lua, (id, name): (f64, String)| {
            context(lua, |c| match read_switch(c, id, &name) {
                Ok(value) => (Some(value), None),
                Err(why) => (None, Some(why)),
            })
        }
    );
    call!(lua, engine, "set_body_switch", |lua,
                                           (id, name, on): (
        f64,
        String,
        bool
    )| {
        context(lua, |c| set_switch(c, id, &name, on).err())
    });
    // Its collider's shape round these places, or a hole cut in it.
    call!(lua, engine, "set_shape", |lua,
                                     (id, numbers, hole): (
        f64,
        Vec<f64>,
        bool
    )| {
        context(lua, |c| {
            let tool = if hole {
                "entity.cutHole"
            } else {
                "entity.setShape"
            };
            let id = match with_collider(c, id, tool) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let pairs = numbers.chunks_exact(2);
            let ring: Vec<[f32; 2]> = pairs.map(|p| [p[0] as f32, p[1] as f32]).collect();
            c.world
                .shape_by_code(id, ring, hole)
                .err()
                .map(|why| format!("{tool}: {why}"))
        })
    });
    call!(lua, engine, "shape_of", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            let collider = id.and_then(|id| c.world.get(id)?.collider.as_ref());
            let points = collider
                .map(crate::colliders::points_of)
                .unwrap_or_default();
            points.into_iter().flatten().map(wide).collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "body_moving", |lua, id: f64| {
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return (None, None, None);
            };
            match c.world.speed_of(id) {
                Some(([x, y], _)) => (Some(f64::from(x)), Some(f64::from(y)), None),
                None => {
                    let name = c.world.get(id).map_or("It", |e| e.name.as_str());
                    let why = format!(
                        "entity.moving is for an entity with a Body or a Character, and {name} has neither: give it one with + Component."
                    );
                    (None, None, Some(why))
                }
            }
        })
    });
    call!(lua, engine, "set_body_moving", |lua,
                                           (id, x, y): (
        f64,
        f64,
        f64
    )| {
        let [x, y] = real("entity.moving", [x, y])?;
        context(lua, |c| {
            let id = match with_body(c, id, "Setting entity.moving") {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let per_unit = c.per_unit;
            c.world
                .set_speed(id, Some([x as f32, y as f32]), None, per_unit);
            None
        })
    });
    // A knock once, or a push for this tick if it `lasts`, turned with the
    // body if `turned`.
    call!(lua, engine, "body_knock", |lua,
                                      (
        id,
        x,
        y,
        ax,
        ay,
        turned,
        lasts,
    ): (
        f64,
        f64,
        f64,
        Option<f64>,
        Option<f64>,
        bool,
        bool
    )| {
        let tool = if lasts {
            "entity.pushOn"
        } else {
            "entity.knock"
        };
        let [x, y] = real(tool, [x, y])?;
        context(lua, |c| {
            if !lasts && knock_character(c, id, [x as f32, y as f32]) {
                return None;
            }
            let id = match with_body(c, id, tool) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let mut by = [x as f32, y as f32];
            if turned && let Some(placed) = c.world.world_transform(id) {
                let (sin, cos) = crate::world::turn(placed.rotation);
                let across = if placed.flip_x { -by[0] } else { by[0] };
                by = [across * cos - by[1] * sin, across * sin + by[1] * cos];
            }
            let (at, per_unit) = (place(ax, ay), c.per_unit);
            if lasts {
                c.world.push_body(id, by, at, per_unit);
            } else {
                c.world.knock(id, by, at, per_unit);
            }
            None
        })
    });
    call!(lua, engine, "body_turn", |lua,
                                     (id, strength, lasts): (
        f64,
        f64,
        bool
    )| {
        let tool = if lasts {
            "entity.twist"
        } else {
            "entity.knockRound"
        };
        let [strength] = real(tool, [strength])?;
        context(lua, |c| {
            let id = match with_body(c, id, tool) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let per_unit = c.per_unit;
            if lasts {
                c.world.twist_body(id, strength as f32, per_unit);
            } else {
                c.world.knock_round(id, strength as f32, per_unit);
            }
            None
        })
    });
    call!(lua, engine, "body_glide", |lua,
                                      (id, x, y, turned): (
        f64,
        f64,
        f64,
        Option<f64>
    )| {
        let [x, y] = real("entity.glideTo", [x, y])?;
        context(lua, |c| {
            let id = match with_body(c, id, "entity.glideTo") {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let turned = turned
                .filter(|t| t.is_finite())
                .map(|t| (t as f32).to_radians());
            let per_unit = c.per_unit;
            c.world
                .glide_body(id, [x as f32, y as f32], turned, per_unit);
            None
        })
    });
    call!(lua, engine, "body_rest", |lua, (id, rests): (f64, bool)| {
        context(lua, |c| {
            let tool = if rests { "entity.rest" } else { "entity.wake" };
            let id = match with_body(c, id, tool) {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            let per_unit = c.per_unit;
            c.world.rest_body(id, rests, per_unit);
            None
        })
    });
    call!(lua, engine, "body_resting", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id)
                .and_then(|id| c.world.get(id)?.body.as_deref())
                .is_some_and(|b| b.asleep)
        })
    });
    call!(lua, engine, "body_speed_at", |lua,
                                         (id, x, y): (
        f64,
        f64,
        f64
    )| {
        let [x, y] = real("entity.speedAt", [x, y])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.speed_at(id, [x as f32, y as f32])
        })
        .map(|speed| match speed {
            Some([x, y]) => (Some(f64::from(x)), Some(f64::from(y))),
            None => (None, None),
        })
    });
    call!(lua, engine, "body_touching", |lua, id: f64| {
        context(lua, |c| {
            let found = from_number(&c.world, id).map(|id| c.world.touching(id));
            let numbers = found.unwrap_or_default().into_iter().map(to_number);
            numbers.collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "body_touches", |lua,
                                        (id, other): (
        f64,
        Option<f64>
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let other = from_number(&c.world, other?)?;
            Some(c.world.touching(id).contains(&other))
        })
        .map(|touches| touches.unwrap_or(false))
    });
    call!(lua, engine, "body_contacts", |lua, id: f64| {
        context(lua, |c| {
            let found = from_number(&c.world, id).map(|id| c.world.contacts(id));
            found
                .unwrap_or_default()
                .into_iter()
                .map(|m| {
                    let [x, y, nx, ny] = [m.point[0], m.point[1], m.normal[0], m.normal[1]];
                    let numbers = [x, y, nx, ny, m.push].map(f64::from);
                    [&[to_number(m.part)][..], &numbers[..]].concat()
                })
                .collect::<Vec<Vec<f64>>>()
        })
    });
    call!(lua, engine, "stands_on", |lua, id: f64| {
        context(lua, |c| {
            let (on, [x, y]) = c.world.stands_on(from_number(&c.world, id)?)?;
            Some((to_number(on), f64::from(x), f64::from(y)))
        })
        .map(|found| match found {
            Some((on, x, y)) => (Some(on), Some(x), Some(y)),
            None => (None, None, None),
        })
    });
    call!(lua, engine, "material_of", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let material = c.world.felt_at(id, None).material;
            Some(material).filter(|m| !m.is_empty())
        })
    });
    call!(lua, engine, "set_material", |lua,
                                        (id, material): (
        f64,
        Option<String>
    )| {
        context(lua, |c| {
            let id = match with_collider(c, id, "entity.material") {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            if let Some(collider) = c.world.get_mut(id).and_then(|e| e.collider.as_mut()) {
                let surface = collider.surface.get_or_insert_default();
                surface.material = material.unwrap_or_default();
            }
            None
        })
    });
    call!(lua, engine, "ground_material", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.ground_material(id, c.per_unit)
        })
    });
    call!(lua, engine, "wall_normal", |lua, id: f64| {
        context(lua, |c| c.world.wall_of(from_number(&c.world, id)?)).map(|found| match found {
            Some((_, [x, y])) => (Some(f64::from(x)), Some(f64::from(y))),
            None => (None, None),
        })
    });
    call!(lua, engine, "pushing", |lua, id: f64| {
        context(lua, |c| {
            let pushed = c.world.pushed_by(from_number(&c.world, id)?)?;
            Some(to_number(pushed))
        })
    });
    call!(lua, engine, "hold_onto", |lua,
                                     (id, other): (
        f64,
        Option<f64>
    )| {
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return;
            };
            match other.and_then(|o| from_number(&c.world, o)) {
                Some(other) => {
                    c.world.hold_on(id, other);
                }
                None => c.world.let_go(id),
            }
        })
    });
    call!(lua, engine, "pass_through", |lua,
                                        (id, other, on): (
        f64,
        Option<f64>,
        bool
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            let other = other.and_then(|o| from_number(&c.world, o));
            if let (Some(id), Some(other)) = (id, other) {
                c.world.set_never_meet(id, other, on);
            }
        })
    });
    call!(lua, engine, "why_apart", |lua,
                                     (id, other): (
        f64,
        Option<f64>
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            let other = other.and_then(|o| from_number(&c.world, o));
            let per_unit = c.per_unit;
            match (id, other) {
                (Some(id), Some(other)) => c.world.why_apart(id, other, per_unit),
                _ => "One of them isn't there any more.".to_string(),
            }
        })
    });
    call!(lua, engine, "gravity", |lua, ()| {
        context(lua, |c| {
            let [x, y] = c.world.gravity().map(f64::from);
            (x, y)
        })
    });
    call!(lua, engine, "break_apart", |lua,
                                       (id, bits, x, y): (
        f64,
        f64,
        Option<f64>,
        Option<f64>
    )| {
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return Vec::new();
            };
            let at = x.zip(y).map(|(x, y)| [x as f32, y as f32]);
            let at = at.filter(|at| at.iter().all(|v| v.is_finite()));
            let made = c.world.shatter(id, bits as u32, at, c.per_unit);
            c.broke(id, made)
        })
    });
    call!(lua, engine, "slice", |lua,
                                 (id, x, y, along, up): (
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        let line = real("entity.slice", [x, y, along, up])?;
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return Vec::new();
            };
            let [x, y, along, up] = line.map(|v| v as f32);
            let made = c.world.slice(id, [x, y], [along, up], c.per_unit);
            c.broke(id, made)
        })
    });
    call!(lua, engine, "break_tiles", |lua,
                                       (x, y, radius, strength): (
        f64,
        f64,
        f64,
        f64
    )| {
        let [x, y, radius] = real("World.breakTiles", [x, y, radius])?;
        context(lua, |c| {
            let at = [x as f32, y as f32];
            let radius = (radius as f32).clamp(0.0, 256.0);
            c.world.break_tiles(at, radius, strength as f32, c.per_unit)
        })
    });
    call!(lua, engine, "set_gravity", |lua, (x, y): (f64, f64)| {
        let [x, y] = real("World.setGravity", [x, y])?;
        context(lua, |c| c.world.pull_by_code([x as f32, y as f32]))
    });
    Ok(())
}

impl Context {
    /// Has `id`, broken into `made`, taken away once this tick's code is done:
    /// the bits' numbers.
    pub(super) fn broke(&mut self, id: EntityId, made: Vec<EntityId>) -> Vec<f64> {
        if !made.is_empty() {
            // Something of it may still stand.
            if self.world.get(id).is_some_and(|e| e.hidden) {
                self.spent.push(id);
            }
            self.changed.insert(id);
            self.changed.extend(made.iter().copied());
        }
        made.into_iter().map(to_number).collect()
    }

    /// Moves every body on by this tick, before characters go and game code
    /// runs, so both see where everything is, and tells game code what
    /// happened to them.
    pub(super) fn simulate(&mut self) {
        let seconds = self.delta() as f32;
        self.world.tick = seconds;
        let time = self.time();
        let skeletons = &self.skeletons;
        let of = |file: &str| skeletons.get(file).map(|(_, skeleton)| skeleton);
        self.world.hold_limbs(&of, time, self.per_unit);
        self.world.hold_limbs3(seconds);
        let (moved, happened) = self.world.step_bodies(seconds, self.per_unit);
        self.world.follow_limbs3(seconds);
        self.changed.extend(moved);
        let limp = self.world.follow_limbs(&of, time, seconds, self.per_unit);
        self.changed.extend(limp);
        let swinging = self.world.jiggle(&of, time, seconds, self.per_unit);
        self.changed.extend(swinging);
        for hit in self.world.take_felt(self.tick) {
            let play = super::moments::Play {
                at: hit.at,
                on: Some(hit.on),
                strong: 1.0,
                ..super::moments::Play::default()
            };
            self.play_moment(&hit.moment, play);
        }
        let broke = self.world.break_due(seconds, self.per_unit);
        self.changed.extend(broke.maps);
        self.spent.extend(broke.faded);
        for id in broke.broken {
            let event = "Broken";
            let carries = Carried::Nothing;
            self.told.push((id, Told { event, carries }));
            self.spent.push(id);
        }
        let mut tell = |who, event, carries| self.told.push((who, Told { event, carries }));
        for what in happened {
            match what {
                Happened::Touched(a, b) => {
                    tell(a, "Touched", Carried::Entity(b));
                    tell(b, "Touched", Carried::Entity(a));
                }
                Happened::Parted(a, b) => {
                    tell(a, "Parted", Carried::Entity(b));
                    tell(b, "Parted", Carried::Entity(a));
                }
                Happened::Bumped {
                    a,
                    b,
                    at,
                    way,
                    speed,
                    knock,
                    made_of,
                } => {
                    let bump = |other, normal: [f32; 2], made_of| Carried::Bump {
                        other,
                        how: vec![at[0], at[1], normal[0], normal[1], speed, knock],
                        made_of,
                    };
                    let [of_a, of_b] = made_of;
                    tell(a, "Bumped", bump(b, way.map(|v| -v), of_b));
                    tell(b, "Bumped", bump(a, way, of_a));
                }
                Happened::Bumped3 {
                    a,
                    b,
                    at,
                    way,
                    speed,
                    knock,
                    made_of,
                } => {
                    let bump = |other, side: f32, made_of| Carried::Bump {
                        other,
                        how: [at, way.map(|v| v * side), [speed, knock, 0.0]].concat()[..8]
                            .to_vec(),
                        made_of,
                    };
                    let [of_a, of_b] = made_of;
                    tell(a, "Bumped", bump(b, -1.0, of_b));
                    tell(b, "Bumped", bump(a, 1.0, of_a));
                }
                Happened::Dropped { by, what } => tell(by, "Dropped", Carried::Entity(what)),
                Happened::Broke(id) => tell(id, "JointBroke", Carried::Nothing),
                Happened::HeldUp(id) => tell(id, "HeldUp", Carried::Nothing),
                Happened::Rested(id) => tell(id, "Rested", Carried::Nothing),
                Happened::Woke(id) => tell(id, "Woke", Carried::Nothing),
                Happened::Crushed { who, by } => tell(who, "Crushed", Carried::Entity(by)),
                Happened::Lost(_) => {}
            }
        }
    }
}
