//! Colliders: what blocks at a point in the world (solid, one-way or
//! nothing), moving an entity against them and saying what it touched,
//! dropping through one-way platforms, a collider's layers (one bit
//! each), and line traces. In game code, `entity.move`, `isOnGround`,
//! `hitWall`, `hitCeiling`, `dropDown`, `layers`, a box's
//! `colliderSize` and `colliderOffset`, and `lineTrace`,
//! `Colliders.at` and `Colliders.lineTrace`, and `Collider`,
//! `TraceOneWay` and `Hit`.

use super::context::{change_entity, context, from_number, on_entity, real, to_number, wide};
use cas::mlua::{self, Lua};

/// Its states and modules in game code's library.
const LIBRARY: &str = "-- What blocks at a point: solid from every side, or one-way (solid
-- only from above).
export state Collider = [Solid, OneWay];

-- How a line trace meets one-way platforms and lines of ground.
export state TraceOneWay = [FromAbove, Always, Never];

-- What a line trace hit first: where, which way the surface faces, and
-- how far along; its `entity` is the one whose collider it hit.
export module Hit {
    -- Where the line met it, in the world.
    Vector2 point: [0, 0];
    -- Which way the surface it met faces.
    Vector2 normal: [0, 0];
    -- How far along the line it is, in units.
    float distance: 0;
    -- What the surface it met is made of, or nothing.
    Material material: nothing;
}

-- What blocks, asked from anywhere in the world.
export single module Colliders {
    -- What blocks at this point, or nothing.
    method Collider at(Vector2 point) { return nothing; }
    -- The first collider on the line between two points, or nothing if the way is clear.
    method Hit lineTrace(Vector2 from, Vector2 to, Array(int) onLayers: nothing, TraceOneWay oneWay: TraceOneWay.FromAbove, bool infinite: false) { return nothing; }
";

/// Its states and modules in game code's library, with those of bodies and
/// of asking the world.
pub(super) fn library(materials: &[String]) -> String {
    let asking = super::asking::COLLIDERS_METHODS;
    let materials = super::library::options(materials, "NoMaterialsYet");
    format!(
        "-- The game's materials, as named in Project settings › Materials.\nexport state Material = [{materials}];\n\n{LIBRARY}{asking}}}\n\n{}",
        super::bodies::LIBRARY
    )
}

/// The collision layers by name, as named in Project settings › Layers:
/// `Layer.Enemies` is that layer's number, so a name and a number can be
/// used alike (`entity.layers: [Layer.Ground, 2]`). A name Cas can't use,
/// or one a layer before it has, is left out.
pub(super) fn layers_library(names: &[String]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut fields = String::new();
    for (n, name) in names.iter().enumerate().take(game_layers()) {
        let name = name.trim();
        if !super::usable_action(name) || seen.contains(&name) {
            continue;
        }
        seen.push(name);
        fields.push_str(&format!("    lock int {name}: {};\n", n + 1));
    }
    format!(
        "-- The collision layers by name, as named in Project settings › Layers: each
-- is its layer's number.
export single module Layer {{
{fields}}}
"
    )
}

/// How many collision layers there are.
fn game_layers() -> usize {
    crate::colliders::LAYERS as usize
}

/// Its events in game code's `Entity`, sent by its moves: `Landed`, as a
/// move comes down onto the ground after being in the air, and `HitWall`,
/// as a move starts touching a wall going across.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent as a move comes down onto the ground.
    event Landed();
    -- Sent as a move starts touching a wall.
    event HitWall();
";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- The layers its collider is on, as numbers from 1 to 16.
        Array(int) layers: [1];
        -- Its box collider's size, across and up, in units.
        Vector2 colliderSize: [1, 1];
        -- Where its collider's middle is from its place, in units.
        Vector2 colliderOffset: [0, 0.5];
";

/// Its methods in game code's `Entity`, stand-ins for the engine's own.
pub(super) const ENTITY_METHODS: &str = "    -- Moves it by this distance, as far as colliders let it. Times delta for a speed.
    method move(Vector2 distance) { }
    -- Whether it stood on something after its last move.
    method bool isOnGround() { return false; }
    -- Whether something stopped its last move going across.
    method bool hitWall() { return false; }
    -- Whether something stopped its last move going up.
    method bool hitCeiling() { return false; }
    -- Lets it fall through the one-way platforms it stands on.
    method dropDown() { }
    -- The first collider on the line between two points, or nothing if the way is clear.
    method Hit lineTrace(Vector2 from, Vector2 to, Array(int) onLayers: nothing, TraceOneWay oneWay: TraceOneWay.FromAbove, bool infinite: false) { return nothing; }
";

/// Its side of game code's library in Luau: `entity.move(distance)` and
/// what its last move touched (kept on the Luau side for each entity),
/// `entity.dropDown()`, `entity.layers` (a plain list of the layers'
/// numbers, lowest first; a plain mistake naming the entity for one with
/// no collider), line traces giving a `Hit`, and `Colliders`.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, option = E.ids, E.option

-- What each entity's last `move` touched, kept until its next one.
local touched = setmetatable({}, { __mode = "k" })

-- `entity.move(by)`: moves it by `by` in the world as far as colliders let it. It sends
-- `Landed` coming down onto the ground after a move in the air (not on its first move, which
-- only finds where it stands), and `HitWall` as it starts touching a wall, each heard when
-- the code that moved it ends.
local function move(e, by)
	if by == nil then
		V.stop("entity.move( … ) was given nothing: give it how far to go, like `[1, 0] * delta`.")
	end
	local ground, wall, ceiling = engine.move_by(ids[e], by.x, by.y)
	local last = touched[e]
	local now = { ground = ground == true, wall = wall == true, ceiling = ceiling == true }
	touched[e] = now
	if now.ground and last ~= nil and not last.ground then
		E.send(e, "Landed")
	end
	if now.wall and (last == nil or not last.wall) then
		E.send(e, "HitWall")
	end
end

-- `entity.isOnGround()`, `entity.hitWall()`, `entity.hitCeiling()`: what its last move
-- touched; false before it has moved. A character that's on answers from its own moves.
local function toucher(what: string)
	return function(e)
		-- A character that's on moves itself: what its own moves touched.
		local ground, wall, ceiling = engine.character_touched(ids[e])
		if ground ~= nil then
			return ({ ground = ground, wall = wall, ceiling = ceiling })[what]
		end
		local last = touched[e]
		return last ~= nil and last[what]
	end
end

-- `entity.layers`: its collider's layers, as a plain list of their numbers, from 1 to 16, so
-- `entity.layers.has(value: 2)` asks about layer 2. An entity with no collider has no layers:
-- a plain problem saying how to give it one.
local layer_bits = E.layer_bits
local function no_collider(id, tool: string?)
	local name = engine.name(id) or "This entity"
	V.stop(
		(tool or "entity.layers")
			.. " is for an entity with a collider, and "
			.. name
			.. " has none: give it one in Properties, with + Component › Collider."
	)
end

-- A box collider's size and offset, read and set. Why it can't be, in plain words.
local function box_problem(id, problem, tool: string)
	if problem == "none" then
		no_collider(id, tool)
	elseif problem == "shape" then
		local name = engine.name(id) or "This entity"
		V.stop(
			tool
				.. " is for a box collider, and "
				.. name
				.. "'s is another shape (a tile map's or a line of ground): pick Box as its Shape in Properties."
		)
	end
end

local function box_part(id, which: string, tool: string)
	if not engine.exists(id) then
		return nil
	end
	local w, h, x, y, problem = engine.collider_box(id)
	box_problem(id, problem, tool)
	return if which == "size" then E.v2(w, h) else E.v2(x, y)
end

local function set_box_part(id, which: string, value, tool: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it " .. (if which == "size" then "a size across and up, like `[1, 0.6]`." else "a place from the entity's, like `[0, 0.3]`."))
	end
	if not engine.exists(id) then
		return
	end
	local w, h, x, y, problem = engine.collider_box(id)
	box_problem(id, problem, tool)
	if which == "size" then
		w, h = value.x, value.y
		if w < 0 or h < 0 then
			V.stop(tool .. " can't be smaller than nothing, and was given " .. tostring(value) .. ": give it sizes of 0 or more.")
		end
	else
		x, y = value.x, value.y
	end
	engine.set_collider_box(id, w, h, x, y)
end

local function layers(id)
	local bits = engine.layers(id)
	if bits == nil then
		if engine.exists(id) then
			no_collider(id)
		end
		return nil
	end
	return E.layer_list(bits)
end

local function set_layers(id, list)
	if list == nil then
		V.stop("entity.layers was given nothing: give it a list of layer numbers, like `[1, 2]`.")
	end
	local bits = layer_bits(list, "entity.layers")
	if not engine.set_layers(id, bits) and engine.exists(id) then
		no_collider(id)
	end
end

-- A line trace from `from` to `to`, by entity `caster` (or nothing): the first collider along it
-- as a `Hit`, or nothing. `infinite` goes on past `to`, the same way. `tool` names the call in its problems.
local function cast(caster, from, to, layers, oneWay, infinite, tool: string)
	if from == nil or to == nil then
		V.stop(tool .. " was given nothing: give it two points in the world, like `entity.position` and `entity.position + [0, -2]`.")
	end
	local bits = if layers == nil then nil else layer_bits(layers, tool)
	local id, px, py, nx, ny, distance = engine.ray(
		caster,
		from.x,
		from.y,
		to.x,
		to.y,
		bits,
		if oneWay == nil then "FromAbove" else V.option_path(oneWay),
		infinite == true
	)
	if id == nil then
		return nil
	end
	return V.attach_with(
		"Hit",
		{ entity = E.entity(id) },
		{
			point = E.v2(px, py),
			normal = E.v2(nx, ny),
			distance = distance,
			material = E.option("Material", engine.material_at(id, px, py, nx, ny)),
		}
	)
end

return {
	get = {
		layers = layers,
		colliderSize = function(id)
			return box_part(id, "size", "entity.colliderSize")
		end,
		colliderOffset = function(id)
			return box_part(id, "offset", "entity.colliderOffset")
		end,
	},
	set = {
		layers = set_layers,
		colliderSize = function(id, value)
			set_box_part(id, "size", value, "entity.colliderSize")
		end,
		colliderOffset = function(id, value)
			set_box_part(id, "offset", value, "entity.colliderOffset")
		end,
	},
	entity = {
		move = move,
		isOnGround = toucher("ground"),
		hitWall = toucher("wall"),
		hitCeiling = toucher("ceiling"),
		-- `entity.dropDown()`: the one-way platforms it stands on stop holding it until it has
		-- fallen clear of them.
		dropDown = function(e)
			engine.drop_down(ids[e])
		end,
		-- `entity.lineTrace(from, to, layers, oneWay, infinite)`: as `Colliders.lineTrace`, but
		-- blind to the entity's own family (itself, its parents and children), and seeing its
		-- layers unless given others.
		lineTrace = function(e, from, to, layers, oneWay, infinite)
			return cast(ids[e], from, to, layers, oneWay, infinite, "entity.lineTrace( … )")
		end,
	},
	hosted = {
		Colliders = {
			-- `Colliders.lineTrace(from, to, layers, oneWay, infinite)`: the first collider along
			-- the line, on any layer unless given some, as a `Hit`; nothing if the way is clear.
			lineTrace = function(_, from, to, layers, oneWay, infinite)
				return cast(nil, from, to, layers, oneWay, infinite, "Colliders.lineTrace( … )")
			end,
			-- `Colliders.at(point)`: what blocks at a point in the world: `Collider.Solid` if
			-- anything solid is there, `Collider.OneWay` if only one-way colliders are, nothing if
			-- nothing is.
			at = function(_, point)
				if point == nil then
					V.stop("Colliders.at( … ) was given nothing: give it a point in the world, like `[3, 0]`.")
				end
				return option("Collider", engine.collider_at(point.x, point.y))
			end,
		},
	},
}
"#;

/// A line trace game code made, as the editor draws it while noting them:
/// from where to where, and where it hit and which way the surface there
/// faces, if it hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceSeen {
    /// Where it started, in the world.
    pub from: [f32; 2],
    /// Where it was asked to end.
    pub to: [f32; 2],
    /// Where it hit, and the surface's facing there.
    pub hit: Option<([f32; 2], [f32; 2])>,
}

/// The most line traces kept between the editor's looks: a game tracing
/// more each tick has the rest left out of the drawing, not its play.
pub(super) const MOST_TRACES_NOTED: usize = 4_096;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Colliders. A tile map's cells are measured at the game's pixels a
    // unit, as they're drawn.
    call!(lua, engine, "collider_at", |lua, (x, y): (f64, f64)| {
        let [x, y] = real("collider_at", [x, y])?;
        context(lua, |c| {
            let point = [x as f32, y as f32];
            // A line counts within touching distance of the point, as a
            // point on a slope is seldom exactly on it.
            let t = crate::moving::TOUCHING;
            let near = [[point[0] - t, point[1] - t], [point[0] + t, point[1] + t]];
            let found: Vec<_> = c
                .world
                .blocks_in(near, c.per_unit)
                .into_iter()
                .filter(|b| b.line.is_some() || c.world.block_holds(b, point))
                .collect();
            if found.iter().any(|b| !b.one_way) {
                Some("Solid")
            } else if found.is_empty() {
                None
            } else {
                Some("OneWay")
            }
        })
    });

    // Moving an entity by a world distance as far as colliders let it,
    // saying what it touched: on the ground, against a wall, under a
    // ceiling (nothing for an entity that isn't there).
    call!(
        lua,
        engine,
        "move_by",
        |lua, (id, x, y): (f64, f64, f64)| {
            let [x, y] = real("move_by", [x, y])?;
            context(lua, |c| {
                let id = from_number(&c.world, id)?;
                let touched = c.world.move_by(id, [x as f32, y as f32], c.per_unit)?;
                c.changed.insert(id);
                Some(touched)
            })
            .map(|touched| match touched {
                Some(t) => (Some(t.ground), Some(t.wall), Some(t.ceiling)),
                None => (None, None, None),
            })
        }
    );

    // Letting an entity drop down through the one-way platforms it
    // stands on, until it has fallen clear of them.
    call!(lua, engine, "drop_down", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id).is_some_and(|id| c.world.drop_down(id, c.per_unit))
        })
    });

    // A collider's layers, one bit each, layer 1 the lowest: nothing for
    // an entity with no collider. Setting them says whether it had one.
    call!(lua, engine, "layers", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| {
            let flat = e.collider.as_ref().map(|c| c.layers);
            let solid = || e.in3d.as_ref()?.layers();
            flat.or_else(solid).map(f64::from)
        })?
        .flatten())
    });
    call!(lua, engine, "set_layers", |lua, (id, bits): (f64, f64)| {
        if !(0.0..=f64::from(u16::MAX)).contains(&bits) || bits.fract() != 0.0 {
            return Err(mlua::Error::runtime(format!(
                "set_layers was given {bits}, which isn't a set of layers"
            )));
        }
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(collider) = &mut e.collider {
                collider.layers = bits as u16;
                had = true;
            }
            if let Some(is) = e.in3d.as_deref_mut() {
                had |= is.set_layers(bits as u16);
            }
        })?;
        Ok(had)
    });

    // A box collider's size and offset, or why there's none: "none" for no
    // collider, "shape" for another shape.
    call!(lua, engine, "collider_box", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| match &e.collider {
            None => (None, None, None, None, Some("none")),
            Some(collider) => match &collider.shape {
                crate::colliders::Shape::Box { size, offset } => (
                    Some(wide(size[0])),
                    Some(wide(size[1])),
                    Some(wide(offset[0])),
                    Some(wide(offset[1])),
                    None,
                ),
                _ => (None, None, None, None, Some("shape")),
            },
        })?
        .unwrap_or((None, None, None, None, None)))
    });
    call!(lua, engine, "set_collider_box", |lua,
                                            (id, w, h, x, y): (
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        let [w, h, x, y] = real("set_collider_box", [w, h, x, y])?;
        let biggest = f64::from(crate::colliders::BIGGEST);
        change_entity(lua, id, |e| {
            if let Some(collider) = &mut e.collider
                && let crate::colliders::Shape::Box { size, offset } = &mut collider.shape
            {
                *size = [w, h].map(|n| n.clamp(0.0, biggest) as f32);
                *offset = [x, y].map(|n| n.clamp(-biggest, biggest) as f32);
            }
        })
    });

    // The first collider along a line from one point to another: whose,
    // where, the surface's normal and how far, or nothing. `caster`, an
    // entity's number or nothing, is ignored with its family, its layers
    // seen unless `layers` (one bit each) says which; `one_way` is how
    // one-way platforms and lines are met; `infinite` goes on past `to`.
    call!(lua, engine, "ray", |lua,
                               (
        caster,
        fx,
        fy,
        tx,
        ty,
        layers,
        one_way,
        infinite,
    ): (
        Option<f64>,
        f64,
        f64,
        f64,
        f64,
        Option<f64>,
        String,
        bool
    )| {
        let [fx, fy, tx, ty] = real("ray", [fx, fy, tx, ty])?;
        context(lua, |c| {
            let caster = caster.and_then(|n| from_number(&c.world, n));
            let own = caster
                .and_then(|id| c.world.get(id)?.collider.as_ref().map(|k| k.layers))
                .unwrap_or(crate::colliders::FIRST_LAYER);
            let layers = match (layers, caster) {
                (Some(bits), _) => bits as u16,
                (None, Some(_)) => own,
                (None, None) => u16::MAX,
            };
            let one_way = match one_way.as_str() {
                "Always" => crate::rays::OneWay::Always,
                "Never" => crate::rays::OneWay::Never,
                _ => crate::rays::OneWay::FromAbove,
            };
            let ray = crate::rays::Ray {
                from: [fx as f32, fy as f32],
                to: [tx as f32, ty as f32],
                layers,
                one_way,
                caster,
                infinite,
            };
            let hit = c.world.ray(ray, c.per_unit);
            if let Some(traces) = &mut c.traces
                && traces.len() < MOST_TRACES_NOTED
            {
                traces.push(TraceSeen {
                    from: ray.from,
                    to: ray.to,
                    hit: hit.as_ref().map(|h| (h.point, h.normal)),
                });
            }
            hit.map(|hit| {
                (
                    to_number(hit.entity),
                    hit.point.map(wide),
                    hit.normal.map(wide),
                    wide(hit.distance),
                )
            })
        })
        .map(|hit| match hit {
            Some((id, p, n, d)) => (
                Some(id),
                Some(p[0]),
                Some(p[1]),
                Some(n[0]),
                Some(n[1]),
                Some(d),
            ),
            None => (None, None, None, None, None, None),
        })
    });
    Ok(())
}
