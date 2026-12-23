//! Tags: labels on entities, from the project's list, that game code asks
//! about. In game code, the state `Tag`, `entity.hasTag`, `addTag` and
//! `removeTag`, and `World` (its Luau in `things.rs`): the entities with a tag (`tagged`), those
//! within a distance of a place (`within`), and the nearest (`nearest`).
//! Places are where entities are in the world, their parents' moves
//! included; distances are in world units.

use super::context::{change_entity, context, on_entity, real, to_number};
use super::library::options;
use crate::world::{EntityId, World};
use cas::mlua::{self, Lua};

/// An option standing in for the game's tags when it has none Cas can
/// use, so `Tag` is always there to import.
const NO_TAGS: &str = "NoTagsYet";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str = "    -- Whether it has this tag.
    method bool hasTag(Tag tag) { return false; }
    -- Gives it a tag.
    method addTag(Tag tag) { }
    -- Takes a tag off it.
    method removeTag(Tag tag) { }
";

/// Its state and module in game code's library.
pub(super) fn library(tags: &[String]) -> String {
    format!(
        "-- The game's tags, as named in Project settings › Tags.
export state Tag = [{}];
",
        options(tags, NO_TAGS)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, named = E.ids, E.named
local LIKE = "tags, like `Tag.Enemy`"

return {
	entity = {
		hasTag = function(e, tag)
			return engine.has_tag(ids[e], named(tag, "entity.hasTag( … )", LIKE))
		end,
		addTag = function(e, tag)
			engine.add_tag(ids[e], named(tag, "entity.addTag( … )", LIKE))
		end,
		removeTag = function(e, tag)
			engine.remove_tag(ids[e], named(tag, "entity.removeTag( … )", LIKE))
		end,
	},
}
"#;

/// The entities with `tag` in `world`, by their numbers' order, with how
/// far each is from `at` (where it is in the world).
fn tagged_at(world: &World, tag: &str, at: [f32; 2]) -> Vec<(EntityId, f32)> {
    world
        .tagged(tag)
        .into_iter()
        .filter_map(|id| {
            let place = world.world_transform(id)?.position;
            Some((id, (place[0] - at[0]).hypot(place[1] - at[1])))
        })
        .collect()
}

/// The entities with `tag` within `distance` of `at`, nearest first (by
/// their numbers where two are as near).
pub fn within(world: &World, tag: &str, at: [f32; 2], distance: f32) -> Vec<EntityId> {
    let mut found: Vec<(EntityId, f32)> = tagged_at(world, tag, at)
        .into_iter()
        .filter(|(_, d)| *d <= distance)
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.into_iter().map(|(id, _)| id).collect()
}

/// The entity with `tag` nearest `at`, if any has it.
pub fn nearest(world: &World, tag: &str, at: [f32; 2]) -> Option<EntityId> {
    tagged_at(world, tag, at)
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "has_tag", |lua, (id, tag): (f64, String)| {
        Ok(on_entity(lua, id, |e| e.tags.contains(&tag))?.unwrap_or(false))
    });
    call!(lua, engine, "add_tag", |lua, (id, tag): (f64, String)| {
        change_entity(lua, id, |e| {
            if !e.tags.contains(&tag) && e.tags.len() < crate::world::MOST_TAGS {
                e.tags.push(tag);
            }
        })
    });
    call!(
        lua,
        engine,
        "remove_tag",
        |lua, (id, tag): (f64, String)| {
            change_entity(lua, id, |e| e.tags.retain(|t| *t != tag))
        }
    );
    call!(lua, engine, "tagged", |lua, tag: String| {
        context(lua, |c| {
            c.world
                .tagged(&tag)
                .into_iter()
                .map(to_number)
                .collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "within", |lua,
                                  (x, y, distance, tag): (
        f64,
        f64,
        f64,
        String
    )| {
        let [x, y, distance] = real("World.within", [x, y, distance])?;
        context(lua, |c| {
            within(&c.world, &tag, [x as f32, y as f32], distance as f32)
                .into_iter()
                .map(to_number)
                .collect::<Vec<f64>>()
        })
    });
    call!(
        lua,
        engine,
        "nearest",
        |lua, (x, y, tag): (f64, f64, String)| {
            let [x, y] = real("World.nearest", [x, y])?;
            context(lua, |c| {
                nearest(&c.world, &tag, [x as f32, y as f32]).map(to_number)
            })
        }
    );
    Ok(())
}
