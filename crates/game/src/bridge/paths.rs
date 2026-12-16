//! Paths in game code: `entity.pathPaused` (stopping and starting a
//! follower where it is), `entity.pathAt` (how far along, 0 to 1 of the
//! way, to read or to jump to), and the event `entity.PathEnded()`, sent
//! once by a follower going once as it comes to the end. Followers move
//! each tick before game code ([`crate::world::World::travel`]).

use super::context::{Carried, Context, Told, context, from_number};
use crate::world::EntityId;
use veer::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        bool pathPaused: false;
        float pathAt: 0;
";

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    event PathEnded();
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...

local function check(problem)
	if problem ~= nil then
		V.stop(problem)
	end
end

return {
	get = {
		pathPaused = function(id)
			local paused, problem = engine.path_paused(id)
			check(problem)
			return paused
		end,
		pathAt = function(id)
			local at, problem = engine.path_at(id)
			check(problem)
			return at
		end,
	},
	set = {
		pathPaused = function(id, value)
			check(engine.set_path_paused(id, value == true))
		end,
		pathAt = function(id, value)
			if type(value) ~= "number" then
				V.stop("entity.pathAt takes how far along, 0 to 1 of the way, like `entity.pathAt: 0.5;`.")
			end
			check(engine.set_path_at(id, value))
		end,
	},
}
"#;

/// Why `id` can't be asked about its path, if it can't: gone, or not
/// following one.
fn not_following(c: &Context, id: Option<EntityId>, tool: &str) -> Result<EntityId, String> {
    let id = id.ok_or_else(|| "That entity isn't there any more.".to_string())?;
    let entity = c
        .world
        .get(id)
        .ok_or_else(|| "That entity isn't there any more.".to_string())?;
    if entity.follows.is_none() {
        return Err(format!(
            "{} follows no path, so {tool} means nothing for it: give it one with + Component › Follows a path.",
            entity.name
        ));
    }
    Ok(id)
}

/// The length of the path `id` follows, as it goes.
fn length(c: &Context, id: EntityId) -> Option<f32> {
    let follows = c.world.get(id)?.follows.as_deref()?;
    let path_id = follows.path?;
    let path = c.world.get(path_id)?.path.as_ref()?;
    let placed = c.world.world_transform(path_id)?;
    let points =
        crate::paths::world_points(path, &placed, follows.goes == crate::paths::Goes::Round);
    let mut total = 0.0;
    for pair in points.windows(2) {
        total += (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    }
    Some(total)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "path_paused", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            match not_following(c, id, "entity.pathPaused") {
                Ok(id) => (
                    c.world
                        .get(id)
                        .and_then(|e| e.follows.as_deref())
                        .is_some_and(|f| f.paused),
                    None,
                ),
                Err(why) => (false, Some(why)),
            }
        })
    });
    call!(lua, engine, "set_path_paused", |lua,
                                           (id, paused): (
        f64,
        bool
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            let id = match not_following(c, id, "entity.pathPaused") {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            if let Some(f) = c.world.get_mut(id).and_then(|e| e.follows.as_deref_mut()) {
                f.paused = paused;
            }
            None
        })
    });
    call!(lua, engine, "path_at", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            match not_following(c, id, "entity.pathAt") {
                Ok(id) => {
                    let total = length(c, id).unwrap_or(0.0);
                    let follows = c.world.get(id).and_then(|e| e.follows.as_deref());
                    let along = follows
                        .map(|f| f.along.unwrap_or(f64::from(f.start * total)) as f32)
                        .unwrap_or(0.0);
                    let at = if total > f32::EPSILON {
                        along / total
                    } else {
                        0.0
                    };
                    (f64::from(at.clamp(0.0, 1.0)), None)
                }
                Err(why) => (0.0, Some(why)),
            }
        })
    });
    call!(lua, engine, "set_path_at", |lua, (id, at): (f64, f64)| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            let id = match not_following(c, id, "entity.pathAt") {
                Ok(id) => id,
                Err(why) => return Some(why),
            };
            if !at.is_finite() || !(0.0..=1.0).contains(&at) {
                return Some(format!(
                    "entity.pathAt takes how far along, 0 to 1 of the way, and was given {at}."
                ));
            }
            let total = length(c, id).unwrap_or(0.0);
            if let Some(f) = c.world.get_mut(id).and_then(|e| e.follows.as_deref_mut()) {
                f.along = Some(at * f64::from(total));
                f.waiting = 0.0;
                // Jumped back from the end, it can go again.
                f.ended = false;
                f.last_point = None;
            }
            None
        })
    });
    Ok(())
}

impl Context {
    /// Moves every path follower one tick, telling game code which came
    /// to the end of a path they go along once.
    pub(super) fn travel(&mut self) {
        let seconds = self.delta() as f32;
        let (moved, ended) = self.world.travel(seconds);
        self.changed.extend(moved);
        for id in ended {
            self.told.push((
                id,
                Told {
                    event: "PathEnded",
                    carries: Carried::Nothing,
                },
            ));
        }
    }
}
