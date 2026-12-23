//! Lights in game code: `entity.lightOn`, `lightReach` and `lightColour`,
//! read and set, on an entity with a Light component, and a plain mistake
//! naming the entity for one without.

use super::context::{change_entity, on_entity, real, wide};
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- Whether its light is lit.
        bool lightOn: true;
        -- How far its light reaches, in units.
        float lightReach: 5;
        -- Its light's colour.
        Colour lightColour: [1, 1, 1];
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...

local function check(id, had, tool: string)
	if not had and engine.exists(id) then
		V.stop(
			tool
				.. " is for an entity with a Light, and "
				.. (engine.name(id) or "This entity")
				.. " has none: give it one in Properties, with + Component › Light."
		)
	end
end

-- Sets what's given of `id`'s light, keeping the rest.
local function set(id, tool: string, on, reach, r, g, b)
	check(id, engine.set_light_of(id, on, reach, r, g, b), tool)
end

return {
	get = {
		lightOn = function(id)
			local on = engine.light_of(id)
			check(id, on ~= nil, "entity.lightOn")
			return on == true
		end,
		lightReach = function(id)
			local on, reach = engine.light_of(id)
			check(id, on ~= nil, "entity.lightReach")
			return reach or 0
		end,
		lightColour = function(id)
			local on, _, r, g, b = engine.light_of(id)
			check(id, on ~= nil, "entity.lightColour")
			return if on == nil then nil else V.colour(r, g, b, 1)
		end,
	},
	set = {
		lightOn = function(id, on)
			set(id, "entity.lightOn", on == true)
		end,
		lightReach = function(id, reach)
			if reach == nil then
				V.stop("entity.lightReach was given nothing: give it how far, in units, like `5`.")
			end
			set(id, "entity.lightReach", nil, reach)
		end,
		lightColour = function(id, colour)
			if colour == nil then
				V.stop("entity.lightColour was given nothing: give it a colour, like `[1, 0.8, 0.5]`.")
			end
			set(id, "entity.lightColour", nil, nil, colour.r, colour.g, colour.b)
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "light_of", |lua, id: f64| {
        let light = on_entity(lua, id, |e| e.light.as_deref().copied())?.flatten();
        Ok(match light {
            Some(l) => {
                let [r, g, b] = l.colour.map(|c| Some(wide(c)));
                (Some(l.on), Some(wide(l.reach)), r, g, b)
            }
            None => (None, None, None, None, None),
        })
    });
    type Set = (
        f64,
        Option<bool>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
    );
    call!(
        lua,
        engine,
        "set_light_of",
        |lua, (id, on, reach, r, g, b): Set| {
            let [far, r, g, b] = real(
                "entity.lightReach",
                [reach, r, g, b].map(|v| v.unwrap_or(-1.0)),
            )?;
            let mut had = false;
            change_entity(lua, id, |e| {
                if let Some(light) = e.light.as_deref_mut() {
                    had = true;
                    light.on = on.unwrap_or(light.on);
                    if reach.is_some() {
                        light.reach = (far as f32).clamp(0.0, crate::lights::FURTHEST);
                    }
                    if r >= 0.0 {
                        light.colour = [r, g, b].map(|c| (c as f32).clamp(0.0, 1.0));
                    }
                }
            })?;
            Ok(had)
        }
    );
    Ok(())
}
