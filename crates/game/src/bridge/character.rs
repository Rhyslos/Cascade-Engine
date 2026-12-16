//! The ready-made character in game code: each tick, before game code,
//! every character runs itself ([`crate::world::World::run_characters`]),
//! telling game code `Jumped()`, `Landed()` and `HitWall()`. `entity.characterOn`
//! turns it off (it stays still for code to move) and on again, and
//! `isOnGround`, `hitWall` and `hitCeiling` read what its own moves
//! touched, as for an entity code moves.

use super::context::{Carried, Context, Told, context, from_number};
use crate::character::Did;
use crate::world::EntityId;
use veer::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        bool characterOn: true;
";

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    event Jumped();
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
		characterOn = function(id)
			local on, problem = engine.character_on(id)
			check(problem)
			return on
		end,
	},
	set = {
		characterOn = function(id, value)
			check(engine.set_character_on(id, value == true))
		end,
	},
}
"#;

/// Why `id`'s character can't be used, if it can't: gone, or it has none.
fn no_character(c: &Context, id: f64) -> Result<EntityId, String> {
    let gone = || "That entity isn't there any more.".to_string();
    let id = from_number(&c.world, id).ok_or_else(gone)?;
    let entity = c.world.get(id).ok_or_else(gone)?;
    if entity.character.is_none() {
        return Err(format!(
            "{} has no character, so entity.characterOn means nothing for it: give it one with + Component › Character.",
            entity.name
        ));
    }
    Ok(id)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Whether its character is on, or why it can't be asked.
    call!(lua, engine, "character_on", |lua, id: f64| {
        context(lua, |c| match no_character(c, id) {
            Ok(id) => (
                c.world
                    .get(id)
                    .and_then(|e| e.character.as_deref())
                    .map(|ch| ch.on),
                None,
            ),
            Err(problem) => (None, Some(problem)),
        })
    });
    // Turns its character on or off, or says why it can't. Turned off, it
    // stops where it is, for code to move.
    call!(
        lua,
        engine,
        "set_character_on",
        |lua, (id, on): (f64, bool)| {
            context(lua, |c| {
                let id = match no_character(c, id) {
                    Ok(id) => id,
                    Err(problem) => return Some(problem),
                };
                if let Some(character) =
                    c.world.get_mut(id).and_then(|e| e.character.as_deref_mut())
                {
                    character.on = on;
                    if !on {
                        character.moving = [0.0, 0.0];
                        character.rising = false;
                        // Turned on again, it finds where it stands afresh,
                        // so it can't jump from the air.
                        character.touched = None;
                        character.since_ground = f32::INFINITY;
                    }
                }
                None
            })
        }
    );
    // What its character's last move touched, if it has a character
    // that's on and has moved: ground, wall, ceiling.
    call!(lua, engine, "character_touched", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let character = c.world.get(id)?.character.as_deref().filter(|ch| ch.on)?;
            let t = character.touched?;
            Some((t.ground, t.wall, t.ceiling))
        })
        .map(|t| match t {
            Some((g, w, c)) => (Some(g), Some(w), Some(c)),
            None => (None, None, None),
        })
    });
    Ok(())
}

impl Context {
    /// Runs every character for this tick, before game code, telling it
    /// who jumped and who landed.
    pub(super) fn walk(&mut self) {
        let seconds = self.delta() as f32;
        let frame = self.frame.clone();
        let (moved, did) = self.world.run_characters(&frame, seconds, self.per_unit);
        self.changed.extend(moved);
        for (id, what) in did {
            self.told.push((
                id,
                Told {
                    event: match what {
                        Did::Jumped => "Jumped",
                        Did::Landed => "Landed",
                        Did::HitWall => "HitWall",
                    },
                    carries: Carried::Nothing,
                },
            ));
        }
    }
}
