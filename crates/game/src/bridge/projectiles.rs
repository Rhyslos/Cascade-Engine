//! Projectiles in game code: once a tick, before game code, every projectile flies
//! (`crate::projectiles::fly`), and what each hit is told as events: the projectile's
//! `Hit`, carrying what it hit, then that thing's `HitBy`, carrying the
//! projectile. A projectile that stopped or went as far as it may is taken away once
//! the events are heard, the modules on it destroyed. `entity.hitsLayers` reads and
//! sets the layers it hits, so a side's bullets pass through their own side.

use super::context::{Carried, Context, Told, change_entity, on_entity};
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- The layers its projectile hits, as numbers from 1 to 16: every one as made.
        Array(int) hitsLayers: [1];
";

/// Its side of game code's library in Luau: `entity.hitsLayers`, a plain list of layer
/// numbers, and a plain mistake naming the entity for one that isn't a projectile.
pub(super) const LUAU: &str = r#"
local V, E = ...

local function not_one(id)
	local name = engine.name(id) or "This entity"
	V.stop(
		"entity.hitsLayers is for a projectile, and "
			.. name
			.. " isn't one: give it + Component › Projectile in Properties."
	)
end

return {
	get = {
		hitsLayers = function(id)
			local bits = engine.projectile_layers(id)
			if bits == nil then
				if engine.exists(id) then
					not_one(id)
				end
				return nil
			end
			return E.layer_list(bits)
		end,
	},
	set = {
		hitsLayers = function(id, list)
			if list == nil then
				V.stop("entity.hitsLayers was given nothing: give it a list of layer numbers, like `[2, 3]`.")
			end
			local bits = E.layer_bits(list, "entity.hitsLayers")
			if not engine.set_projectile_layers(id, bits) and engine.exists(id) then
				not_one(id)
			end
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "projectile_layers", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| {
            e.projectile.as_deref().map(|p| f64::from(p.layers))
        })?
        .flatten())
    });
    call!(lua, engine, "set_projectile_layers", |lua,
                                                 (id, bits): (
        f64,
        f64
    )| {
        if !(0.0..=f64::from(u16::MAX)).contains(&bits) || bits.fract() != 0.0 {
            return Err(mlua::Error::runtime(format!(
                "set_projectile_layers was given {bits}, which isn't a set of layers"
            )));
        }
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(projectile) = &mut e.projectile {
                projectile.layers = bits as u16;
                had = true;
            }
        })?;
        Ok(had)
    });
    Ok(())
}

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent by a projectile as it hits something.
    event Hit(Entity what);
    -- Sent by what a projectile hit.
    event HitBy(Entity projectile);
";

impl Context {
    /// Flies every projectile one tick, adding what they hit to the events told
    /// this tick, and noting the projectiles to take away.
    pub(super) fn fly(&mut self) {
        let seconds = self.delta() as f32;
        for (projectile, flight) in crate::projectiles::fly(&mut self.world, seconds, self.per_unit)
        {
            for hit in flight.hits {
                self.told.push((
                    projectile,
                    Told {
                        event: "Hit",
                        carries: Carried::Entity(hit),
                    },
                ));
                self.told.push((
                    hit,
                    Told {
                        event: "HitBy",
                        carries: Carried::Entity(projectile),
                    },
                ));
            }
            if flight.done {
                self.spent.push(projectile);
            }
            self.changed.insert(projectile);
        }
    }
}
