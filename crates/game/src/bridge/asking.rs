//! Asking the world in game code: everything along a line, what a circle, a
//! box or a whole entity meets as it's moved, what's in a shape or at a
//! point, the nearest place on a collider, somewhere with room, and the way
//! a throw goes. In game code, methods of `Colliders` and `Entity`, and
//! `World.throwPath`.

use super::context::{Context, context, from_number, real, to_number, wide};
use crate::asking::{Asked, Looking};
use crate::rays::{Hit, OneWay};
use cas::mlua::{self, Lua};

/// `Colliders`' methods in game code's library.
pub(super) const COLLIDERS_METHODS: &str = "    -- Everything on the line between two points, the nearest first.
    method Array(Hit) lineTraceAll(Vector2 from, Vector2 to, Array(int) onLayers: nothing, Array(Entity) but: nothing, bool zones: false) { return []; }
    -- The first thing a circle meets going from one place to another, or nothing.
    method Hit sweepCircle(Vector2 from, Vector2 to, float radius, Array(int) onLayers: nothing, Array(Entity) but: nothing, bool inside: false) { return nothing; }
    -- The first thing a box meets going from one place to another, or nothing.
    method Hit sweepBox(Vector2 from, Vector2 to, Vector2 size, float turn: 0, Array(int) onLayers: nothing, Array(Entity) but: nothing, bool inside: false) { return nothing; }
    -- Everything at this point.
    method Array(Entity) allAt(Vector2 point, Array(int) onLayers: nothing, Array(Entity) but: nothing, bool zones: false) { return []; }
    -- Everything that overlaps a circle.
    method Array(Entity) inCircle(Vector2 middle, float radius, Array(int) onLayers: nothing, Array(Entity) but: nothing, bool zones: false) { return []; }
    -- Everything that overlaps a box.
    method Array(Entity) inBox(Vector2 middle, Vector2 size, float turn: 0, Array(int) onLayers: nothing, Array(Entity) but: nothing, bool zones: false) { return []; }
    -- The nearest place on anything within a distance, or nothing.
    method Hit nearest(Vector2 point, float distance, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- The nearest place to this one, within a distance, where a box this size has room, or nothing.
    method Vector2 freePlace(Vector2 near, Vector2 size, float distance, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- Whether its Trace is on.
        bool traceOn: true;
        -- Where its Trace ends, from its own place.
        Vector2 traceTo: [3, 0];
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str = "    -- What its Trace meets first now, or nothing.
    method Hit trace() { return nothing; }
    -- The first thing it would meet going this far, or nothing.
    method Hit sweep(Vector2 distance, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return nothing; }
    -- How far its collider is from another's, in units: 0 when they touch.
    method float distanceTo(Entity other) { return 0; }
";

/// `World`'s methods in game code's library.
pub(super) const WORLD_METHODS: &str = "    -- The way something thrown from a place at a speed goes, until it meets something: a point a tick.
    method Array(Vector2) throwPath(Vector2 from, Vector2 speed, float seconds: 1, float gravityShare: 1, float radius: 0, Array(int) onLayers: nothing, Array(Entity) but: nothing) { return []; }
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids = E.ids

local function needs(value, tool: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it a place in the world, like `entity.position`.")
	end
end

-- What to look for, as the engine takes it: layers as bits, and the numbers of those left out.
local function looking(tool: string, layers, but)
	local bits = if layers == nil then nil else E.layer_bits(layers, tool)
	local left = {}
	if but ~= nil then
		for _, e in V.each(but) do
			if e ~= nil and ids[e] ~= nil then
				table.insert(left, ids[e])
			end
		end
	end
	return bits, left
end

-- A `Hit` from its numbers, or nothing.
local function hit(found)
	if found == nil then
		return nil
	end
	return V.attach_with(
		"Hit",
		{ entity = E.entity(found[1]) },
		{
			point = E.v2(found[2], found[3]),
			normal = E.v2(found[4], found[5]),
			distance = found[6],
			material = E.option("Material", engine.material_at(table.unpack(found, 1, 5))),
		}
	)
end

-- Its Trace, whether it's on and where it ends, or a plain problem without one.
local function trace_of(id)
	local on, x, y = engine.trace_of(id)
	if on == nil then
		V.stop(
			(engine.name(id) or "This entity")
				.. " has no Trace: give it one with + Component › Trace, in Properties."
		)
	end
	return on, x, y
end

local function entities(numbers)
	local found = {}
	for _, n in numbers do
		table.insert(found, E.entity(n))
	end
	return V.list(found, "Entity")
end

return {
	get = {
		traceOn = function(id)
			return trace_of(id)
		end,
		traceTo = function(id)
			local _, x, y = trace_of(id)
			return E.v2(x, y)
		end,
	},
	set = {
		traceOn = function(id, value)
			trace_of(id)
			engine.set_trace(id, value == true, nil, nil)
		end,
		traceTo = function(id, value)
			trace_of(id)
			if value == nil then
				V.stop("entity.traceTo was given nothing: give it a place beside the entity, like `[3, 0]`.")
			end
			engine.set_trace(id, nil, value.x, value.y)
		end,
	},
	entity = {
		trace = function(e)
			trace_of(ids[e])
			return hit(engine.traced(ids[e]))
		end,
		sweep = function(e, by, layers, but)
			needs(by, "entity.sweep( … )")
			local bits, left = looking("entity.sweep( … )", layers, but)
			return hit(engine.sweep_entity(ids[e], by.x, by.y, bits, left))
		end,
		distanceTo = function(e, other)
			if other == nil then
				V.stop("entity.distanceTo( … ) was given nothing: give it the other entity.")
			end
			local far = engine.distance_between(ids[e], ids[other])
			return if far == nil then (e.position - other.position).length() else far
		end,
	},
	hosted = {
		Colliders = {
			lineTraceAll = function(_, from, to, layers, but, zones)
				local tool = "Colliders.lineTraceAll( … )"
				needs(from, tool)
				needs(to, tool)
				local bits, left = looking(tool, layers, but)
				local found = {}
				for _, one in engine.trace_all(from.x, from.y, to.x, to.y, bits, left, zones == true) do
					table.insert(found, hit(one))
				end
				return V.list(found, "Hit")
			end,
			sweepCircle = function(_, from, to, radius, layers, but, inside)
				local tool = "Colliders.sweepCircle( … )"
				needs(from, tool)
				needs(to, tool)
				local bits, left = looking(tool, layers, but)
				return hit(engine.sweep_shape(from.x, from.y, to.x, to.y, radius or 0, nil, 0, bits, left, inside == true))
			end,
			sweepBox = function(_, from, to, size, turn, layers, but, inside)
				local tool = "Colliders.sweepBox( … )"
				needs(from, tool)
				needs(to, tool)
				needs(size, tool)
				local bits, left = looking(tool, layers, but)
				return hit(
					engine.sweep_shape(from.x, from.y, to.x, to.y, size.x, size.y, turn or 0, bits, left, inside == true)
				)
			end,
			allAt = function(_, point, layers, but, zones)
				local tool = "Colliders.allAt( … )"
				needs(point, tool)
				local bits, left = looking(tool, layers, but)
				return entities(engine.in_shape(point.x, point.y, nil, nil, 0, bits, left, zones == true))
			end,
			inCircle = function(_, middle, radius, layers, but, zones)
				local tool = "Colliders.inCircle( … )"
				needs(middle, tool)
				local bits, left = looking(tool, layers, but)
				return entities(engine.in_shape(middle.x, middle.y, radius or 0, nil, 0, bits, left, zones == true))
			end,
			inBox = function(_, middle, size, turn, layers, but, zones)
				local tool = "Colliders.inBox( … )"
				needs(middle, tool)
				needs(size, tool)
				local bits, left = looking(tool, layers, but)
				return entities(
					engine.in_shape(middle.x, middle.y, size.x, size.y, turn or 0, bits, left, zones == true)
				)
			end,
			nearest = function(_, point, distance, layers, but)
				local tool = "Colliders.nearest( … )"
				needs(point, tool)
				local bits, left = looking(tool, layers, but)
				return hit(engine.nearest_on(point.x, point.y, distance or 0, bits, left))
			end,
			freePlace = function(_, near, size, distance, layers, but)
				local tool = "Colliders.freePlace( … )"
				needs(near, tool)
				needs(size, tool)
				local bits, left = looking(tool, layers, but)
				local x, y = engine.free_place(near.x, near.y, size.x, size.y, distance or 0, bits, left)
				return if x == nil then nil else E.v2(x, y)
			end,
		},
		World = {
			throwPath = function(_, from, speed, seconds, gravity, radius, layers, but)
				local tool = "World.throwPath( … )"
				needs(from, tool)
				needs(speed, tool)
				local bits, left = looking(tool, layers, but)
				local numbers =
					engine.throw_path(from.x, from.y, speed.x, speed.y, seconds or 1, gravity or 1, radius or 0, bits, left)
				local points = {}
				for n = 1, #numbers, 2 do
					table.insert(points, E.v2(numbers[n], numbers[n + 1]))
				end
				return V.list(points, "Vector2")
			end,
		},
	},
}
"#;

/// What to look for, from the layers' bits (every layer if none) and the
/// numbers of those left out.
fn looking(c: &Context, layers: Option<f64>, but: &[f64]) -> Looking {
    Looking {
        layers: layers.map_or(u16::MAX, |bits| bits as u16),
        but: but
            .iter()
            .filter_map(|n| from_number(&c.world, *n))
            .collect(),
        ..Looking::default()
    }
}

/// A hit as numbers for game code: whose, where, which way it faces and how
/// far.
fn numbers(hit: &Hit) -> Vec<f64> {
    let [x, y] = hit.point;
    let [nx, ny] = hit.normal;
    let rest = [x, y, nx, ny, hit.distance].map(f64::from);
    [&[to_number(hit.entity)][..], &rest[..]].concat()
}

/// The shape game code asked with: a point with no size, a circle with one
/// number, a box with two.
fn asked(at: [f32; 2], w: Option<f64>, h: Option<f64>, turned: f64) -> Asked {
    match (w, h) {
        (Some(w), Some(h)) => Asked::Box(at, [w as f32, h as f32], (turned as f32).to_radians()),
        (Some(radius), None) => Asked::Circle(at, radius as f32),
        _ => Asked::Point(at),
    }
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    type Line = (f64, f64, f64, f64, Option<f64>, Vec<f64>, bool);
    call!(lua, engine, "trace_all", |lua,
                                     (
        x,
        y,
        tx,
        ty,
        layers,
        but,
        zones,
    ): Line| {
        let [x, y, tx, ty] = real("Colliders.lineTraceAll", [x, y, tx, ty])?.map(|v| v as f32);
        context(lua, |c| {
            let looking = Looking {
                zones,
                ..looking(c, layers, &but)
            };
            let per_unit = c.per_unit;
            let by = [tx - x, ty - y];
            let found = c
                .world
                .sweep_all(&Asked::Point([x, y]), by, &looking, per_unit);
            found.iter().map(numbers).collect::<Vec<_>>()
        })
    });
    type Swept = (
        (f64, f64, f64, f64),
        (f64, Option<f64>, f64),
        Option<f64>,
        Vec<f64>,
        bool,
    );
    let swept = |lua: &Lua, ((x, y, tx, ty), (w, h, turned), layers, but, inside): Swept| {
        let [x, y, tx, ty] = real("Colliders.sweepBox", [x, y, tx, ty])?.map(|v| v as f32);
        let [w, turned] = real("Colliders.sweepBox", [w, turned])?;
        context(lua, |c| {
            let looking = Looking {
                inside,
                ..looking(c, layers, &but)
            };
            let shape = asked([x, y], Some(w), h, turned);
            let per_unit = c.per_unit;
            let found = c
                .world
                .sweep_all(&shape, [tx - x, ty - y], &looking, per_unit);
            found.first().map(numbers)
        })
    };
    type Flat = (
        f64,
        f64,
        f64,
        f64,
        f64,
        Option<f64>,
        f64,
        Option<f64>,
        Vec<f64>,
        bool,
    );
    call!(lua, engine, "sweep_shape", move |lua,
                                            (
        x,
        y,
        tx,
        ty,
        w,
        h,
        turned,
        layers,
        but,
        inside,
    ): Flat| {
        swept(lua, ((x, y, tx, ty), (w, h, turned), layers, but, inside))
    });
    call!(lua, engine, "sweep_entity", |lua,
                                        (id, x, y, layers, but): (
        f64,
        f64,
        f64,
        Option<f64>,
        Vec<f64>
    )| {
        let [x, y] = real("entity.sweep", [x, y])?.map(|v| v as f32);
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let own = c
                .world
                .get(id)?
                .collider
                .as_ref()
                .map(|c| f64::from(c.layers));
            let looking = Looking {
                caster: Some(id),
                ..looking(c, layers.or(own), &but)
            };
            let per_unit = c.per_unit;
            let found = c.world.sweep_entity(id, [x, y], &looking, per_unit);
            found.first().map(numbers)
        })
    });
    // What's at a place something was hit is made of: just inside of where
    // its surface faces.
    call!(lua, engine, "material_at", |lua,
                                       (id, x, y, nx, ny): (
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let inside = [(x - nx * 0.01) as f32, (y - ny * 0.01) as f32];
            let material = c.world.material_there(id, inside, c.per_unit);
            Some(material).filter(|m| !m.is_empty())
        })
    });
    call!(lua, engine, "traced", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let per_unit = c.per_unit;
            c.world.traced(id, per_unit).as_ref().map(numbers)
        })
    });
    call!(lua, engine, "trace_of", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let trace = c.world.get(id)?.trace.as_deref()?;
            Some((!trace.off, wide(trace.to[0]), wide(trace.to[1])))
        })
        .map(|found| match found {
            Some((on, x, y)) => (Some(on), Some(x), Some(y)),
            None => (None, None, None),
        })
    });
    call!(lua, engine, "set_trace", |lua,
                                     (id, on, x, y): (
        f64,
        Option<bool>,
        Option<f64>,
        Option<f64>
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let trace = c.world.get_mut(id)?.trace.as_deref_mut()?;
            if let Some(on) = on {
                trace.off = !on;
            }
            let most = f64::from(crate::colliders::BIGGEST);
            if let (Some(x), Some(y)) = (x, y)
                && x.is_finite()
                && y.is_finite()
            {
                trace.to = [x, y].map(|v| v.clamp(-most, most) as f32);
            }
            Some(())
        })
        .map(|_| ())
    });
    type Within = (
        f64,
        f64,
        Option<f64>,
        Option<f64>,
        f64,
        Option<f64>,
        Vec<f64>,
        bool,
    );
    call!(lua, engine, "in_shape", |lua,
                                    (
        x,
        y,
        w,
        h,
        turned,
        layers,
        but,
        zones,
    ): Within| {
        let [x, y, turned] = real("Colliders.inBox", [x, y, turned])?;
        context(lua, |c| {
            let looking = Looking {
                zones,
                ..looking(c, layers, &but)
            };
            let shape = asked([x as f32, y as f32], w, h, turned);
            let per_unit = c.per_unit;
            let found = c.world.within_shape(&shape, &looking, per_unit);
            found.into_iter().map(to_number).collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "nearest_on", |lua,
                                      (x, y, far, layers, but): (
        f64,
        f64,
        f64,
        Option<f64>,
        Vec<f64>
    )| {
        let [x, y, far] = real("Colliders.nearest", [x, y, far])?.map(|v| v as f32);
        context(lua, |c| {
            let looking = looking(c, layers, &but);
            let per_unit = c.per_unit;
            let found = c.world.nearest_on([x, y], far, &looking, per_unit);
            found.as_ref().map(numbers)
        })
    });
    call!(lua, engine, "distance_between", |lua,
                                            (id, other): (
        f64,
        Option<f64>
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let other = from_number(&c.world, other?)?;
            let per_unit = c.per_unit;
            let (far, ..) = c.world.between(id, other, per_unit)?;
            Some(f64::from(far.max(0.0)))
        })
    });
    type Room = (f64, f64, f64, f64, f64, Option<f64>, Vec<f64>);
    call!(lua, engine, "free_place", |lua,
                                      (
        x,
        y,
        w,
        h,
        far,
        layers,
        but,
    ): Room| {
        let [x, y, w, h, far] = real("Colliders.freePlace", [x, y, w, h, far])?.map(|v| v as f32);
        context(lua, |c| {
            let looking = looking(c, layers, &but);
            let per_unit = c.per_unit;
            c.world.free_place([x, y], [w, h], far, &looking, per_unit)
        })
        .map(|place| match place {
            Some([x, y]) => (Some(f64::from(x)), Some(f64::from(y))),
            None => (None, None),
        })
    });
    type Throw = (f64, f64, f64, f64, f64, f64, f64, Option<f64>, Vec<f64>);
    call!(lua, engine, "throw_path", |lua,
                                      (
        x,
        y,
        sx,
        sy,
        seconds,
        share,
        radius,
        layers,
        but,
    ): Throw| {
        let given = [x, y, sx, sy, seconds, share, radius];
        let [x, y, sx, sy, seconds, share, radius] =
            real("World.throwPath", given)?.map(|v| v as f32);
        context(lua, |c| {
            let looking = Looking {
                one_way: OneWay::FromAbove,
                ..looking(c, layers, &but)
            };
            let per_unit = c.per_unit;
            let (points, _) = c.world.throw_way(
                [x, y],
                [sx, sy],
                (share, 0.0),
                radius,
                seconds,
                &looking,
                per_unit,
            );
            points
                .iter()
                .flatten()
                .map(|v| f64::from(*v))
                .collect::<Vec<f64>>()
        })
    });
    Ok(())
}
