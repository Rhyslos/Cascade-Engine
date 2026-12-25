//! Paths in game code: `entity.follow(path)` (following another entity's
//! path, as + Component › Follows a path does: an entity made by code),
//! `entity.pathPaused` (stopping and starting a follower where it is),
//! `entity.pathAt` (how far along, 0 to 1 of the way, to read or to jump
//! to), `entity.pathSpeed` (units a second), `entity.pathLength` (the
//! path's length, in units), and the event `entity.PathEnded()`, sent
//! once by a follower going once as it comes to the end. Followers move
//! each tick before game code ([`crate::world::World::travel`]).

use super::context::{Carried, Context, Told, context, from_number};
use crate::world::EntityId;
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- Whether it's stopped on the path it follows.
        bool pathPaused: false;
        -- How far along its path it is, from 0 (the start) to 1 (the end).
        float pathAt: 0;
        -- How fast it goes along its path, in units a second.
        float pathSpeed: 0;
        -- How long its path is, in units.
        lock float pathLength: 0;
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str =
    "    -- Gives it a path to follow: the entity the path is on.
    method follow(Entity path) { }
";

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str =
    "    -- Sent as it comes to the end of a path it goes along once.
    event PathEnded();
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
	entity = {
		-- `entity.follow(path)`: follows `path`'s path from its start.
		follow = function(e, path)
			if path == nil then
				V.stop("entity.follow takes the entity whose path to follow, like `entity.follow(World.tagged(Tag.Route)[0]);`.")
			end
			check(engine.follow_path(E.ids[e], E.ids[path]))
		end,
	},
	get = {
		pathSpeed = function(id)
			local speed, problem = engine.path_speed(id)
			check(problem)
			return speed
		end,
		pathLength = function(id)
			local length, problem = engine.path_length(id)
			check(problem)
			return length
		end,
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
		pathSpeed = function(id, value)
			if type(value) ~= "number" then
				V.stop("entity.pathSpeed takes units a second, like `entity.pathSpeed: 4;`.")
			end
			check(engine.set_path_speed(id, value))
		end,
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

/// The most units a second a follower can be given.
pub(super) const FASTEST: f32 = 1000.0;

/// Why `follower` can't follow the path on `path`, if it can't: either
/// gone, no path there, or the path on itself or one of its children
/// (it would carry its own path away).
fn cannot_follow(
    c: &Context,
    follower: Option<EntityId>,
    path: Option<EntityId>,
) -> Result<(EntityId, EntityId), String> {
    let gone = || "That entity isn't there any more.".to_string();
    let follower = follower.ok_or_else(gone)?;
    let path = path.ok_or_else(gone)?;
    let name = |id| c.world.get(id).map_or(String::new(), |e| e.name.clone());
    if c.world.get(path).and_then(|e| e.path.as_ref()).is_none() {
        return Err(format!(
            "{} has no path for {} to follow: give it one with + Component › Path, or Create › Path.",
            name(path),
            name(follower)
        ));
    }
    let mut up = Some(path);
    while let Some(at) = up {
        if at == follower {
            return Err(format!(
                "{} can't follow its own path, or one of its children's: the path would move with it and carry it away. Put the path on another entity.",
                name(follower)
            ));
        }
        up = c.world.get(at).and_then(|e| e.parent());
    }
    Ok((follower, path))
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "follow_path", |lua, (id, path): (f64, f64)| {
        context(lua, |c| {
            let follower = from_number(&c.world, id);
            let path = from_number(&c.world, path);
            let (follower, path) = match cannot_follow(c, follower, path) {
                Ok(both) => both,
                Err(why) => return Some(why),
            };
            if let Some(entity) = c.world.get_mut(follower) {
                // A follower already keeps how it goes and its speed.
                let old = entity.follows.take().map(|f| *f).unwrap_or_default();
                let follows = crate::paths::Follows {
                    path: Some(path),
                    speed: old.speed,
                    goes: old.goes,
                    wait: old.wait,
                    ..crate::paths::Follows::default()
                };
                entity.follows = Some(Box::new(follows));
            }
            None
        })
    });
    call!(lua, engine, "path_speed", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            match not_following(c, id, "entity.pathSpeed") {
                Ok(id) => (
                    f64::from(
                        c.world
                            .get(id)
                            .and_then(|e| e.follows.as_deref())
                            .map_or(0.0, |f| f.speed),
                    ),
                    None,
                ),
                Err(why) => (0.0, Some(why)),
            }
        })
    });
    call!(
        lua,
        engine,
        "set_path_speed",
        |lua, (id, speed): (f64, f64)| {
            context(lua, |c| {
                let id = from_number(&c.world, id);
                let id = match not_following(c, id, "entity.pathSpeed") {
                    Ok(id) => id,
                    Err(why) => return Some(why),
                };
                if !speed.is_finite() || !(0.0..=f64::from(FASTEST)).contains(&speed) {
                    return Some(format!(
                        "entity.pathSpeed takes units a second, 0 to {FASTEST}, and was given {speed}."
                    ));
                }
                if let Some(f) = c.world.get_mut(id).and_then(|e| e.follows.as_deref_mut()) {
                    f.speed = speed as f32;
                }
                None
            })
        }
    );
    call!(lua, engine, "path_length", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id);
            match not_following(c, id, "entity.pathLength") {
                Ok(id) => (f64::from(length(c, id).unwrap_or(0.0)), None),
                Err(why) => (0.0, Some(why)),
            }
        })
    });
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
