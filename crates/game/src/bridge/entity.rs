//! Entities and their transforms: the world's entities (all, found by
//! name, whether one exists, names, parents, children), and each one's
//! place, turn, size and mirroring, read and set, relative to its parent
//! for a child. In game code, `entity.position`, `turn`, `size` and
//! `mirrored`, and the entity's family: `entity.parent`, read and set,
//! and `entity.children()`.

use super::context::{context, from_number, move_entity, on_entity, on_place, real, to_number};
use cas::mlua::{self, Lua};

/// Its fields in game code's `Entity` (see `library.rs`).
pub(super) const ENTITY_FIELDS: &str =
    "        -- Where it is, in units; relative to its parent, if it has one.
        Vector2 position: [0, 0];
        -- How far it's turned, in degrees, anticlockwise.
        float turn: 0;
        -- How big it is: 1 as made.
        float size: 1;
        -- Whether it's flipped left to right.
        bool mirrored: false;
        -- The entity it's a child of, or nothing.
        Entity parent: nothing;
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str = "    -- Its children, in the order they were given to it.
    method Array(Entity) children() { return []; }
";

/// Its side of game code's library in Luau (see `host.rs`): an entity's
/// parts read from and written to the engine as they're used. Turns are
/// degrees in Cas and radians in the engine.
pub(super) const LUAU: &str = r#"
local V, E = ...

return {
	entity = {
		children = function(e)
			local found = {}
			for _, n in engine.children(E.ids[e]) do
				table.insert(found, E.entity(n))
			end
			return V.list(found, "Entity")
		end,
	},
	get = {
		parent = function(id)
			local parent = engine.parent(id)
			return if parent == nil then nil else E.entity(parent)
		end,
		position = function(id)
			local x, y = engine.position(id)
			if x == nil then
				return nil
			end
			return E.v2(x, y)
		end,
		turn = function(id)
			local turn = engine.rotation(id)
			return if turn == nil then nil else math.deg(turn)
		end,
		size = function(id)
			return engine.scale(id)
		end,
		mirrored = function(id)
			return engine.flipped(id)
		end,
	},
	set = {
		position = function(id, value)
			engine.set_position(id, value.x, value.y)
		end,
		turn = function(id, value)
			engine.set_rotation(id, math.rad(value))
		end,
		size = function(id, value)
			engine.set_scale(id, value)
		end,
		mirrored = function(id, value)
			engine.set_flipped(id, value)
		end,
		parent = function(id, value)
			local parent = if value == nil then nil else E.ids[value]
			local wrong = engine.set_parent(id, parent)
			if wrong == "loop" then
				local name = engine.name(id) or "This entity"
				V.stop(
					"entity.parent can't be "
						.. (engine.name(parent) or "that entity")
						.. ": it's "
						.. name
						.. " or one of its children, and "
						.. name
						.. " would hold itself. Give it an entity outside its own family, or `nothing`."
				)
			end
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Entities.
    call!(lua, engine, "entities", |lua, ()| {
        context(lua, |c| {
            c.world
                .iter()
                .map(|(id, _)| to_number(id))
                .collect::<Vec<_>>()
        })
    });
    call!(lua, engine, "find", |lua, name: String| {
        context(lua, |c| {
            c.world
                .iter()
                .find(|(_, e)| e.name == name)
                .map(|(id, _)| to_number(id))
        })
    });
    call!(lua, engine, "exists", |lua, id: f64| {
        context(lua, |c| from_number(&c.world, id).is_some())
    });
    call!(lua, engine, "name", |lua, id: f64| on_entity(
        lua,
        id,
        |e| e.name.clone()
    ));
    call!(lua, engine, "parent", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.parent().map(to_number))?.flatten())
    });
    call!(lua, engine, "children", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| {
            e.children()
                .iter()
                .map(|c| to_number(*c))
                .collect::<Vec<_>>()
        })?
        .unwrap_or_default())
    });

    // A parent set from game code: `"loop"` when the parent is the child or
    // one of its own, nothing otherwise (gone entities change nothing). The
    // child keeps its place relative to its parent.
    call!(lua, engine, "set_parent", |lua,
                                      (id, parent): (
        f64,
        Option<f64>
    )| {
        context(lua, |c| {
            let child = from_number(&c.world, id)?;
            let parent = match parent {
                None => None,
                Some(n) => Some(from_number(&c.world, n)?),
            };
            match c.world.set_parent(child, parent) {
                Err(crate::world::ParentError::Loop) => Some("loop"),
                Err(crate::world::ParentError::Missing) => None,
                Ok(()) => {
                    c.changed.insert(child);
                    None
                }
            }
        })
    });

    // Transforms.
    call!(lua, engine, "position", |lua, id: f64| {
        Ok(match on_place(lua, id, |p| p.position)? {
            Some([x, y]) => (Some(f64::from(x)), Some(f64::from(y))),
            None => (None, None),
        })
    });
    call!(lua, engine, "set_position", |lua,
                                        (id, x, y): (
        f64,
        f64,
        f64
    )| {
        let [x, y] = real("set_position", [x, y])?;
        move_entity(lua, id, |place| place.position = [x as f32, y as f32])
    });
    call!(lua, engine, "rotation", |lua, id: f64| {
        on_place(lua, id, |p| f64::from(p.rotation))
    });
    call!(
        lua,
        engine,
        "set_rotation",
        |lua, (id, turn): (f64, f64)| {
            let [turn] = real("set_rotation", [turn])?;
            move_entity(lua, id, |place| place.rotation = turn as f32)
        }
    );
    call!(lua, engine, "scale", |lua, id: f64| {
        on_place(lua, id, |p| f64::from(p.scale))
    });
    call!(lua, engine, "set_scale", |lua, (id, scale): (f64, f64)| {
        let [scale] = real("set_scale", [scale])?;
        move_entity(lua, id, |place| {
            place.scale = (scale as f32).clamp(0.01, 100.0)
        })
    });
    call!(lua, engine, "flipped", |lua, id: f64| on_place(
        lua,
        id,
        |p| p.flip_x
    ));
    call!(
        lua,
        engine,
        "set_flipped",
        |lua, (id, flipped): (f64, bool)| {
            // Changed in every way, not only moved: mirroring flips its
            // colliders and looks too.
            context(lua, |c| {
                if let Some(id) = from_number(&c.world, id)
                    && let Some((_, place)) = c.world.parts_mut(id)
                {
                    place.flip_x = flipped;
                    c.changed.insert(id);
                }
            })
        }
    );
    Ok(())
}
