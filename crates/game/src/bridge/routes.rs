//! Walking to a place in game code: `entity.walkTo(to, speed)` finds a way
//! round what blocks and walks it ([`crate::routes`]), `stopWalking()` ends
//! it, `isWalking()` asks, and `entity.Arrived()` is sent at its end.

use super::context::{Carried, Context, Told, context, from_number, real};
use cas::mlua::{self, Lua};

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str =
    "    -- Walks to a place, round what blocks, on the tile map it stands on: whether there's
    -- a way. At its character's run speed unless given one, in units a second.
    method bool walkTo(Vector2 to, float speed: 0) { return false; }
    -- Stops it walking where it was sent.
    method stopWalking() { }
    -- Whether it's walking somewhere it was sent.
    method bool isWalking() { return false; }
";

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent as it comes to where `walkTo` sent it.
    event Arrived();
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...

return {
	entity = {
		-- `entity.walkTo(to, speed)`: sets off for a place, if there's a way.
		walkTo = function(e, to, speed)
			if to == nil then
				V.stop("entity.walkTo( … ) was given nothing: give it a place in the world, like `door.position`.")
			end
			return engine.walk_to(E.ids[e], to.x, to.y, speed or 0)
		end,
		stopWalking = function(e)
			engine.stop_walking(E.ids[e])
		end,
		isWalking = function(e)
			return engine.is_walking(E.ids[e])
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "walk_to", |lua,
                                   (id, x, y, speed): (
        f64,
        f64,
        f64,
        f64
    )| {
        let [x, y, speed] = real("entity.walkTo", [x, y, speed])?;
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return false;
            };
            let to = [x as f32, y as f32];
            let Some(mut ahead) = c.world.find_way(id, to, c.per_unit) else {
                return false;
            };
            ahead.reverse();
            let Some(entity) = c.world.get_mut(id) else {
                return false;
            };
            let own = entity.character.as_deref().map(|c| c.run_speed);
            let speed = match speed as f32 {
                s if s > 0.0 => s.min(crate::paths::FASTEST),
                _ => own.unwrap_or(crate::routes::SPEED),
            };
            entity.walk = Some(Box::new(crate::routes::Walk {
                ahead,
                speed,
                stuck: 0.0,
            }));
            true
        })
    });
    call!(lua, engine, "stop_walking", |lua, id: f64| {
        context(lua, |c| {
            let now = c.time();
            if let Some(id) = from_number(&c.world, id)
                && c.world.stop_way(id, now)
            {
                c.changed.insert(id);
            }
        })
    });
    call!(lua, engine, "is_walking", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id)
                .and_then(|id| c.world.get(id))
                .is_some_and(|e| e.walk.is_some())
        })
    });
    Ok(())
}

impl Context {
    /// Moves everyone walking where they were sent one tick, telling game
    /// code who arrived.
    pub(super) fn walk_ways(&mut self) {
        let (seconds, now) = (self.delta() as f32, self.time());
        let (moved, arrived) = self.world.walk_ways(seconds, now, self.per_unit);
        self.changed.extend(moved);
        for id in arrived {
            self.told.push((
                id,
                Told {
                    event: "Arrived",
                    carries: Carried::Nothing,
                },
            ));
        }
    }
}
