//! Areas in game code: a zone's wind, water or pull switched on and off and
//! turned up and down, the gravity something feels, how far under water it
//! is, and blasts.

use super::context::{Context, context, from_number, real, to_number, wide};
use crate::areas::{ZoneArea, area_problem};
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- Whether its area moves what's in it: a fan, a magnet, a pool.
        bool areaOn: true;
        -- How strong its area is: 1 as it's made, 2 twice, 0 nothing.
        float areaStrength: 1;
        -- Its area's wind, current or gravity, across and up.
        Vector2 areaWay: [0, 0];
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str =
    "    -- The gravity it feels: the world's, or that of the areas it's in.
    method Vector2 feltGravity() { return [0, -50]; }
    -- How much of it is under water, from 0 to 1.
    method float underwater() { return 0; }
";

/// `World`'s method, in game code's library.
pub(super) const WORLD_METHODS: &str =
    "    -- Pushes everything out from a place at once, hardest at its middle; walls shelter what's behind them. What it pushed.
    method Array(Entity) blast(Vector2 at, float radius, float strength, bool sheltered: true) { return []; }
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

local function read(id, name: string)
	local x, y, problem = engine.area_number(id, name)
	check(problem)
	return x, y
end

return {
	get = {
		areaOn = function(id)
			return read(id, "on") ~= 0
		end,
		areaStrength = function(id)
			local x = read(id, "share")
			return x
		end,
		areaWay = function(id)
			return E.v2(read(id, "way"))
		end,
	},
	set = {
		areaOn = function(id, value)
			check(engine.set_area(id, "on", if value then 1 else 0, 0))
		end,
		areaStrength = function(id, value)
			check(engine.set_area(id, "share", value or 0, 0))
		end,
		areaWay = function(id, value)
			if value == nil then
				V.stop("entity.areaWay was given nothing: give it a way across and up, like `[10, 0]`.")
			end
			check(engine.set_area(id, "way", value.x, value.y))
		end,
	},
	entity = {
		feltGravity = function(e)
			local x, y = engine.felt_there(ids[e])
			return E.v2(x, y)
		end,
		underwater = function(e)
			local _, _, under = engine.felt_there(ids[e])
			return under
		end,
	},
	hosted = {
		World = {
			blast = function(_, at, radius, strength, sheltered)
				if at == nil then
					V.stop("World.blast( … ) was given no place: give it one, like `entity.position`.")
				end
				local found = {}
				for _, id in engine.blast(at.x, at.y, radius or 0, strength or 0, sheltered ~= false) do
					table.insert(found, E.entity(id))
				end
				return V.list(found, "Entity")
			end,
		},
	},
}
"#;

/// Reads or changes the area of the entity numbered `id`, or says why it
/// can't.
fn with_area<R>(
    c: &mut Context,
    id: f64,
    work: impl FnOnce(&mut ZoneArea) -> R,
) -> Result<R, String> {
    let gone = || "That entity isn't there any more.".to_string();
    let id = from_number(&c.world, id).ok_or_else(gone)?;
    let entity = c.world.get(id).ok_or_else(gone)?;
    let Some(mut area) = entity.zone.as_ref().and_then(|z| z.area.clone()) else {
        return Err(format!(
            "{} has no area: give it one with + Component › Area.",
            entity.name
        ));
    };
    let before = area.clone();
    let done = work(&mut area);
    if let Some(why) = area_problem(&area) {
        return Err(format!("Its area can't be so: {why}."));
    }
    if area != before
        && let Some(zone) = c.world.get_mut(id).and_then(|e| e.zone.as_mut())
    {
        zone.area = Some(area);
    }
    Ok(done)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(
        lua,
        engine,
        "area_number",
        |lua, (id, name): (f64, String)| {
            context(lua, |c| {
                let read = with_area(c, id, |area| match name.as_str() {
                    "on" => [f32::from(u8::from(!area.off)), 0.0],
                    "share" => [area.share, 0.0],
                    _ => area.way,
                });
                match read {
                    Ok([x, y]) => (Some(wide(x)), Some(wide(y)), None),
                    Err(why) => (None, None, Some(why)),
                }
            })
        }
    );
    call!(lua, engine, "set_area", |lua,
                                    (id, name, x, y): (
        f64,
        String,
        f64,
        f64
    )| {
        context(lua, |c| {
            let (x, y) = (x as f32, y as f32);
            let set = with_area(c, id, |area| match name.as_str() {
                "on" => area.off = x == 0.0,
                "share" => area.share = x,
                _ => area.way = [x, y],
            });
            set.err()
        })
    });
    call!(lua, engine, "felt_there", |lua, id: f64| {
        context(lua, |c| {
            let per_unit = c.per_unit;
            let (gravity, under) = match from_number(&c.world, id) {
                Some(id) => c.world.felt_there(id, per_unit),
                None => (c.world.gravity(), 0.0),
            };
            (wide(gravity[0]), wide(gravity[1]), wide(under))
        })
    });
    call!(lua, engine, "blast", |lua,
                                 (
        x,
        y,
        radius,
        strength,
        sheltered,
    ): (f64, f64, f64, f64, bool)| {
        let [x, y, radius, strength] = real("World.blast", [x, y, radius, strength])?;
        context(lua, |c| {
            let per_unit = c.per_unit;
            let at = [x as f32, y as f32];
            let radius = (radius as f32).clamp(0.0, crate::zones::BIGGEST_ZONE);
            let pushed = c
                .world
                .blast(at, radius, strength as f32, sheltered, per_unit);
            pushed.into_iter().map(to_number).collect::<Vec<f64>>()
        })
    });
    Ok(())
}
