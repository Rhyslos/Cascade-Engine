//! Trails in game code: `entity.trailOn`, read and set, on an entity with a
//! Trail component, and a plain mistake naming the entity for one without.

use super::context::{change_entity, on_entity};
use cas::mlua::{self, Lua};

/// Its field in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- Whether it leaves its trail. Off, what's there fades away.
        bool trailOn: true;
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...

local function check(id, had)
	if not had and engine.exists(id) then
		V.stop(
			"entity.trailOn is for an entity with a Trail, and "
				.. (engine.name(id) or "This entity")
				.. " has none: give it one in Properties, with + Component › Trail."
		)
	end
end

return {
	get = {
		trailOn = function(id)
			local on = engine.trail_on(id)
			check(id, on ~= nil)
			return on == true
		end,
	},
	set = {
		trailOn = function(id, on)
			check(id, engine.set_trail_on(id, on == true))
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "trail_on", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.trail.as_deref().map(|t| t.on))?.flatten())
    });
    call!(lua, engine, "set_trail_on", |lua, (id, on): (f64, bool)| {
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(trail) = e.trail.as_deref_mut() {
                had = true;
                trail.on = on;
            }
        })?;
        Ok(had)
    });
    Ok(())
}
