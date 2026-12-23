//! Effects in game code: `entity.effectOn`, the state `EffectFile` (the project's effects, by
//! name) and the single module `Effects`, whose `play` asks for an effect
//! at a place in the world, played once. The engine draws no particles
//! itself: what game code asks for this tick is taken by the editor
//! ([`super::Bridge::take_effects`]) and played there. Effects are
//! decoration, so a game runs the same without them.

use super::context::{change_entity, context, on_entity, real};
use super::library::options;
use cas::mlua::{self, Lua};

/// An effect game code asked for: by its name in `EffectFile`, at a place
/// in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectAsk {
    /// The effect's name.
    pub effect: String,
    /// Where in the world, in units.
    pub at: [f32; 2],
}

/// The option standing in when the game has no effects.
const NO_EFFECTS: &str = "NoEffectsYet";

/// Its field in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- Whether its effect plays. Off, none start, and those out live out their lives.
        bool effectOn: true;
";

/// Its state and module in game code's library: `effects` are the
/// project's effects' names.
pub(super) fn library(effects: &[String]) -> String {
    format!(
        "-- The game's effects, as named in the Library.
export state EffectFile = [{}];

-- Effects: particles played once at a place, as made on the Effects tab.
export single module Effects {{
    -- Plays an effect once at a place in the world.
    method play(EffectFile effect, Vector2 at) {{ }}
}}
",
        options(effects, NO_EFFECTS)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local EFFECTS = "effects, like `EffectFile.Sparks`"

local function check(id, had)
	if not had and engine.exists(id) then
		V.stop(
			"entity.effectOn is for an entity with an Effect, and "
				.. (engine.name(id) or "This entity")
				.. " has none: give it one in Properties, with + Component › Effect."
		)
	end
end

return {
	get = {
		effectOn = function(id)
			local on = engine.effect_on(id)
			check(id, on ~= nil)
			return on == true
		end,
	},
	set = {
		effectOn = function(id, on)
			check(id, engine.set_effect_on(id, on == true))
		end,
	},
	hosted = {
		Effects = {
			play = function(_, effect, at)
				local tool = "Effects.play( … )"
				if at == nil then
					V.stop(tool .. " was given nothing for where: give it a place, like `entity.position`.")
				end
				engine.play_effect(named(effect, tool, EFFECTS), at.x, at.y)
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "effect_on", |lua, id: f64| {
        let on = on_entity(lua, id, |e| e.effect.as_ref().map(|_| !e.effect_off))?;
        Ok(on.flatten())
    });
    call!(
        lua,
        engine,
        "set_effect_on",
        |lua, (id, on): (f64, bool)| {
            let mut had = false;
            change_entity(lua, id, |e| {
                had = e.effect.is_some();
                e.effect_off = had && !on;
            })?;
            Ok(had)
        }
    );
    call!(lua, engine, "play_effect", |lua,
                                       (effect, x, y): (
        String,
        f64,
        f64
    )| {
        let [x, y] = real("Effects.play", [x, y])?;
        context(lua, |c| {
            c.effects.push(EffectAsk {
                effect,
                at: [x as f32, y as f32],
            });
        })
    });
    Ok(())
}
