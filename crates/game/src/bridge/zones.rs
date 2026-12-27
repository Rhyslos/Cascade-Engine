//! Trigger zones: what came into and went out of each zone since the last
//! tick, told as events at the start of a tick (`Context::notice`), and
//! what's inside one now. In game code, `entity.Entered`, `Exited`,
//! `EnteredZone` and `LeftZone`, and `entity.inside()`.

use super::context::{Carried, Context, Told, context, from_number, to_number};
use cas::mlua::{self, Lua};

/// Its events in game code's `Entity`: a zone's `Entered` and `Exited`,
/// carrying what came in or went out, and `EnteredZone` and `LeftZone`,
/// sent by what came in or went out, carrying the zone.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent by a zone as something comes into it.
    event Entered(Entity who);
    -- Sent by a zone as something goes out of it.
    event Exited(Entity who);
    -- Sent as it comes into a zone.
    event EnteredZone(Entity zone);
    -- Sent as it goes out of a zone.
    event LeftZone(Entity zone);
";

/// Its methods in game code's `Entity`, stand-ins for the engine's own.
pub(super) const ENTITY_METHODS: &str = "    -- What's inside its zone.
    method Array(Entity) inside() { return []; }
";

/// Its side of game code's library in Luau: `entity.inside()`, what's
/// inside a zone as this tick began, as a list of entities in the order of
/// their numbers; a plain mistake naming the entity for one with no zone.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids = E.ids

return {
	entity = {
		inside = function(e)
			local id = ids[e]
			local numbers = engine.inside(id)
			if numbers == nil then
				if engine.exists(id) then
					V.stop(
						"entity.inside() is for an entity with a zone, and "
							.. (engine.name(id) or "this one")
							.. " has none: give it one in Properties, with + Component › Zone, or Area in a 3D game."
					)
				end
				numbers = {}
			end
			local found = {}
			for _, n in numbers do
				table.insert(found, E.entity(n))
			end
			return V.list(found, "Entity")
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // What's inside zone `number` as this tick began, as entity numbers in
    // order; nil for an entity with no zone, or none.
    call!(lua, engine, "inside", |lua, number: f64| {
        context(lua, |c| {
            let zone = from_number(&c.world, number)?;
            is_one(c.world.get(zone)?).then_some(())?;
            Some(
                c.inside
                    .range((zone, crate::world::EntityId::from_bits(0))..)
                    .take_while(|(z, _)| *z == zone)
                    .map(|(_, who)| to_number(*who))
                    .collect::<Vec<f64>>(),
            )
        })
    });
    Ok(())
}

/// Whether things can be inside `entity`: it has a zone, or in 3D an area.
fn is_one(entity: &crate::world::Entity) -> bool {
    entity.zone.is_some() || entity.in3d.as_ref().is_some_and(|is| is.area.is_some())
}

impl Context {
    /// What came into and went out of each zone since the last tick, added
    /// to the events told this tick (after the clips'): for each change, by
    /// the zone's number then what's inside's, the zone's `Entered` or
    /// `Exited`, then the one that came in or went out's `EnteredZone` or
    /// `LeftZone`. What's inside as the game starts has just come in. What
    /// left because it, or the zone, is gone says nothing.
    pub(super) fn notice(&mut self) {
        let now = self.world.inside(self.per_unit);
        let before = std::mem::take(&mut self.inside);
        let mut changes: Vec<(crate::world::EntityId, crate::world::EntityId, bool)> = now
            .difference(&before)
            .map(|&(zone, who)| (zone, who, true))
            .chain(
                before
                    .difference(&now)
                    .filter(|(zone, who)| {
                        self.world.get(*who).is_some() && self.world.get(*zone).is_some_and(is_one)
                    })
                    .map(|&(zone, who)| (zone, who, false)),
            )
            .collect();
        changes.sort();
        for (zone, who, came) in changes {
            let (theirs, mine) = if came {
                ("Entered", "EnteredZone")
            } else {
                ("Exited", "LeftZone")
            };
            self.told.push((
                zone,
                Told {
                    event: theirs,
                    carries: Carried::Entity(who),
                },
            ));
            self.told.push((
                who,
                Told {
                    event: mine,
                    carries: Carried::Entity(zone),
                },
            ));
        }
        self.inside = now;
    }
}
