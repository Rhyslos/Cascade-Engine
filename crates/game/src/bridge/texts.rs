//! Text in the world in game code: `entity.text`, `textSize` and
//! `textColour`, read and set, on an entity with a Text component, and a
//! plain mistake naming the entity for one without.

use super::context::{change_entity, on_entity, real, wide};
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- The words it shows.
        string text: \"\";
        -- How tall its letters are, in the game's pixels.
        float textSize: 10;
        -- Its words' colour.
        Colour textColour: [1, 1, 1];
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...

local function none(id, tool: string)
	local name = engine.name(id) or "This entity"
	V.stop(
		tool
			.. " is for an entity with a Text component, and "
			.. name
			.. " has none: give it one in Properties, with + Component › Text."
	)
end

-- What the engine gave, or a plain mistake when the entity has no text.
local function read(id, tool: string, ...)
	if select(1, ...) == nil and engine.exists(id) then
		none(id, tool)
	end
	return ...
end

local function write(id, tool: string, done: boolean)
	if not done and engine.exists(id) then
		none(id, tool)
	end
end

return {
	get = {
		text = function(id)
			return read(id, "entity.text", engine.text_words(id))
		end,
		textSize = function(id)
			return read(id, "entity.textSize", engine.text_size(id))
		end,
		textColour = function(id)
			local r, g, b, a = read(id, "entity.textColour", engine.text_colour(id))
			return if r == nil then nil else V.colour(r, g, b, a)
		end,
	},
	set = {
		text = function(id, words)
			write(id, "entity.text", engine.set_text_words(id, if words == nil then "" else tostring(words)))
		end,
		textSize = function(id, size)
			if size == nil then
				V.stop("entity.textSize was given nothing: give it a height in the game's pixels, like `10`.")
			end
			write(id, "entity.textSize", engine.set_text_size(id, size))
		end,
		textColour = function(id, colour)
			if colour == nil then
				V.stop("entity.textColour was given nothing: give it a colour, like `[1, 0.85, 0.3]`.")
			end
			write(id, "entity.textColour", engine.set_text_colour(id, colour.r, colour.g, colour.b, colour.a))
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "text_words", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.text.as_deref().map(|t| t.words.clone()))?.flatten())
    });
    call!(lua, engine, "text_size", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.text.as_deref().map(|t| wide(t.size)))?.flatten())
    });
    call!(lua, engine, "text_colour", |lua, id: f64| {
        let colour = on_entity(lua, id, |e| e.text.as_deref().map(|t| t.colour))?.flatten();
        Ok(match colour {
            Some(c) => {
                let [r, g, b, a] = c.map(|n| Some(wide(n)));
                (r, g, b, a)
            }
            None => (None, None, None, None),
        })
    });
    call!(lua, engine, "set_text_words", |lua,
                                          (id, words): (
        f64,
        String
    )| {
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(text) = &mut e.text {
                text.set_words(&words);
                had = true;
            }
        })?;
        Ok(had)
    });
    call!(
        lua,
        engine,
        "set_text_size",
        |lua, (id, size): (f64, f64)| {
            let [size] = real("entity.textSize", [size])?;
            let mut had = false;
            change_entity(lua, id, |e| {
                if let Some(text) = &mut e.text {
                    text.set_size(size as f32);
                    had = true;
                }
            })?;
            Ok(had)
        }
    );
    call!(lua, engine, "set_text_colour", |lua,
                                           (id, r, g, b, a): (
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        let [r, g, b, a] = real("entity.textColour", [r, g, b, a])?;
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(text) = &mut e.text {
                text.colour = [r, g, b, a].map(|n| (n as f32).clamp(0.0, 1.0));
                had = true;
            }
        })?;
        Ok(had)
    });
    Ok(())
}
