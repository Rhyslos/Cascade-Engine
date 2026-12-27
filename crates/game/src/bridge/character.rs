//! The ready-made character in game code: each tick, before game code,
//! every character runs itself ([`crate::world::World::run_characters`]),
//! telling game code `Jumped()`, `Landed()` and `HitWall()`. `entity.characterOn`
//! turns it off (it stays still for code to move) and on again, and
//! `isOnGround`, `hitWall` and `hitCeiling` read what its own moves
//! touched, as for an entity code moves.

use super::context::{Carried, Context, Told, context, from_number};
use crate::character::Did;
use crate::world::EntityId;
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- Whether its ready-made character is on. Off, it stops where it is.
        bool characterOn: true;
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str =
    "    -- Pushes it, in units a second, as a hit knocks it back: its ready-made character, or its body.
    method push(Vector2 speed) { }
";

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent as its ready-made character jumps.
    event Jumped();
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
		-- `entity.push(speed)`: knock-back, units a second across and up.
		push = function(e, speed)
			check(engine.push_character(E.ids[e], speed.x, speed.y))
		end,
	},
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
    no_character_for(c, id, "entity.characterOn")
}

/// As [`no_character`], for `tool`.
fn no_character_for(c: &Context, id: f64, tool: &str) -> Result<EntityId, String> {
    let gone = || "That entity isn't there any more.".to_string();
    let id = from_number(&c.world, id).ok_or_else(gone)?;
    let entity = c.world.get(id).ok_or_else(gone)?;
    if entity.character.is_none() {
        return Err(format!(
            "{} has no character, so {tool} means nothing for it: give it one with + Component › Character.",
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
                if !on {
                    let now = c.time();
                    if c.world.stop_walking(id, now) {
                        c.changed.insert(id);
                    }
                }
                None
            })
        }
    );
    // Knock-back: pushes its character, or says why it can't.
    call!(lua, engine, "push_character", |lua,
                                          (id, x, y): (
        f64,
        f64,
        f64
    )| {
        context(lua, |c| {
            if let Some(id) = super::bodies::loose(c, id) {
                super::bodies::push(c, id, [x, y]);
                return None;
            }
            let id = match no_character_for(c, id, "entity.push") {
                Ok(id) => id,
                Err(problem) => return Some(problem),
            };
            let per_unit = c.per_unit;
            let pushed = c.world.push_character(id, [x as f32, y as f32], per_unit);
            (!pushed).then(|| {
                    format!(
                        "entity.push takes units a second, up to {} either way, and was given [{x}, {y}].",
                        crate::character::HARDEST_PUSH
                    )
                })
        })
    });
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
        let (moved, did) = self
            .world
            .run_characters(&frame, seconds, self.per_unit, self.time());
        self.changed.extend(moved);
        self.world.look_round3(&frame, seconds);
        let (moved, more) = self.world.run_characters3(&frame, seconds);
        self.changed.extend(moved);
        for (id, what) in did.into_iter().chain(more) {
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
