//! Holding the game still (Milestone 3.5): game code's `World.hold(why)`,
//! `World.release(why)` and `World.isHeld()`, and an entity's
//! `keepsRunning`. While anything holds the game, what doesn't keep running
//! stands where it is: its modules (held through Cas's `Hosted::hold`, so
//! their `update`, timers, waits and tweens stand still), its clips and
//! skeleton's clip (their frames stay), and its moves, paths and flights.
//! Code for the whole game, screens and what keeps running go on. Each hold
//! has a reason, so a conversation and a menu each hold and let go without
//! undoing the other's.

use super::context::{Context, context};
use cas::mlua::{self, Lua};

/// Its field in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- Whether it goes on while the game is held still.
        bool keepsRunning: false;
";

/// The longest reason for a hold, in characters.
const LONGEST_WHY: usize = 200;
/// The most reasons the game can be held for at once.
const MOST_HOLDS: usize = 64;

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
return {
	get = {
		keepsRunning = function(id)
			return engine.keeps_running(id)
		end,
	},
	set = {
		keepsRunning = function(id, value)
			engine.set_keeps_running(id, value == true)
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "hold", |lua, why: String| {
        let why: String = why.chars().take(LONGEST_WHY).collect();
        context(lua, |c| {
            if c.holds.len() < MOST_HOLDS {
                c.holds.insert(why);
            }
            c.world.held = !c.holds.is_empty();
        })
    });
    call!(lua, engine, "release", |lua, why: String| {
        let why: String = why.chars().take(LONGEST_WHY).collect();
        context(lua, |c| {
            c.holds.remove(&why);
            c.world.held = !c.holds.is_empty();
        })
    });
    call!(lua, engine, "is_held", |lua, (): ()| {
        context(lua, |c| !c.holds.is_empty())
    });
    call!(lua, engine, "keeps_running", |lua, id: f64| {
        super::context::on_entity(lua, id, |e| e.keeps_running)
    });
    call!(
        lua,
        engine,
        "set_keeps_running",
        |lua, (id, on): (f64, bool)| {
            super::context::change_entity(lua, id, |e| e.keeps_running = on)
        }
    );
    Ok(())
}

impl Context {
    /// While the game is held, its clips and skeletons' clips that don't
    /// keep running start a tick later each tick, so their frames stand
    /// where they are, and carry on from there once it's let go.
    pub(super) fn hold_still(&mut self) {
        self.world.held = !self.holds.is_empty();
        if !self.world.held {
            return;
        }
        let delta = self.delta();
        let held: Vec<crate::world::EntityId> = self
            .world
            .iter()
            .filter(|(_, e)| {
                e.look.as_ref().is_some_and(|l| l.clips.is_some()) || e.skeleton.is_some()
            })
            .map(|(id, _)| id)
            .filter(|id| !self.world.runs(*id))
            .collect();
        for id in held {
            if let Some(entity) = self.world.state_mut(id) {
                if let Some(playing) = entity.look.as_mut().and_then(|l| l.clips.as_mut()) {
                    playing.started += delta;
                }
                if let Some(skeleton) = entity.skeleton.as_deref_mut() {
                    skeleton.started += delta;
                }
            }
        }
    }
}
