//! Other entities: making them from the project's saved
//! entity files, removing them, and reading the components on them. In
//! game code, the state `EntityFile` (the project's saved entity files),
//! `World.make(file, at)`, `entity.remove()`, `entity.get(Health)`,
//! `has` and `all`, `World.having(Health)`, `World.changeLevel`, and
//! `World.saveGame`, `loadGame`, `hasSave` and the saved games' list; and
//! `World`'s questions by tag (`tags.rs`'s calls).
//!
//! A made entity is a copy of its file, its children too, at the place
//! given, its components put on at once with the values chosen in the
//! editor, their `init` run, so code can read and set them straight away.
//! A removed entity goes with its children, and the modules on them are
//! destroyed as Cas's `destroy` does (Cas's `V.destroy`).

use super::context::{context, from_number, real, to_number};
use super::library::options;
use crate::code::{Saved, Type};
use crate::world::{EntityId, World};
use cas::mlua::{self, Lua};
use std::collections::BTreeMap;

/// An option standing in for the game's entity files when it has none
/// Cas can use, so `EntityFile` is always there to import.
const NO_THINGS: &str = "NoEntityFilesYet";

/// An option standing in for the game's levels when it has none Cas can
/// use, so `LevelFile` is always there to import.
const NO_LEVELS: &str = "NoLevelFilesYet";

/// The most entities one `World.make` makes, children included.
pub const MOST_MADE: usize = 10_000;

/// The values chosen in the editor for a component's fields: each field's
/// name and type, and the value.
pub type Values = Vec<(String, Type, Saved)>;

/// A component to put on an entity: the entity, the module's name and the
/// values chosen.
pub type Part = (EntityId, String, Values);

/// One of the project's saved entity files, ready to be made in the game:
/// its world, the entity at its top, and the components on each of its
/// entities with the values chosen for their fields, each with its type.
#[derive(Debug, Clone, Default)]
pub struct Thing {
    /// The file's entities.
    pub world: World,
    /// The one at its top, if it has one.
    pub top: Option<EntityId>,
    /// The components to put on each of its entities (by its own ids):
    /// the module's name and the values chosen, each with its field's
    /// name and type.
    pub parts: Vec<Part>,
}

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str =
    "    -- Its component of this module, or nothing: entity.get(Health).
    method K get(Blueprint K) { return nothing; }
    -- Whether it has a component of this module.
    method bool has(Blueprint K) { return false; }
    -- All its components of this module.
    method Array(K) all(Blueprint K) { return []; }
    -- Takes it out of the game, with its children.
    method remove() { }
";

/// Its state and module in game code's library.
pub(super) fn library(things: &[String], levels: &[String]) -> String {
    format!(
        "-- The game's saved entities, as named in the Library.
export state EntityFile = [{}];

-- The game's levels, as named in the Library.
export state LevelFile = [{}];

-- The game's entities: made, found by tag and place, and by what's on them.
export single module World {{
    -- Makes a saved entity at a place in the world, and gives it.
    method Entity make(EntityFile file, Vector2 at) {{ return nothing; }}
    -- Goes to another level, started afresh. Levels kept by `visit` are forgotten.
    -- With seconds to fade, the picture goes black for that long first, then comes back.
    method changeLevel(LevelFile level, float fade: 0) {{ }}
    -- Takes an entity to another level, keeping this one as it is to come back to. It
    -- stands where it last stood there, or on the entity with a tag. Fresh, the level
    -- starts over: the same one again too, for the next floor of a mine.
    method visit(LevelFile level, Entity who, Tag at: nothing, bool fresh: false) {{ }}
    -- Saves the game under a name: the level, its entities and their code's values,
    -- and the single modules, but for those left out in Project settings. About is
    -- what `savedAbout` says of it, for a list of saves.
    method saveGame(string name, string about: \"\") {{ }}
    -- Loads the game saved under a name.
    method loadGame(string name) {{ }}
    -- Whether there's a game saved under this name.
    method bool hasSave(string name) {{ return false; }}
    -- The names of the games saved, the latest first.
    method Array(string) savedGames() {{ return []; }}
    -- When the game under this name was saved, like 2026-05-31 14:05: empty if there's none.
    method string savedOn(string name) {{ return \"\"; }}
    -- What the game under this name was saved with to say what's in it, read without
    -- loading it: empty if nothing was, or there's none.
    method string savedAbout(string name) {{ return \"\"; }}
    -- Deletes the game saved under a name.
    method deleteSave(string name) {{ }}
    -- Every entity with a component of this module.
    method Array(Entity) having(Blueprint K) {{ return []; }}
    -- Every entity with this tag.
    method Array(Entity) tagged(Tag tag) {{ return []; }}
    -- The entities with this tag within a distance of a place, nearest first.
    method Array(Entity) within(Vector2 at, float distance, Tag tag) {{ return []; }}
    -- The nearest entity with this tag, or nothing.
    method Entity nearest(Vector2 at, Tag tag) {{ return nothing; }}
    -- The level's first tile map, or nothing.
    method Entity tileMap() {{ return nothing; }}
    -- Tints the whole picture with a colour: the light of the day. White is daylight.
    method setLight(Colour colour) {{ }}
    -- The colour the whole picture is tinted with.
    method Colour light() {{ return [1, 1, 1]; }}
    -- Shows everything whose sprite sheet or animations have a look by this name in it: a
    -- season's. Nothing for each one's own picture.
    method setLook(Look shown) {{ }}
    -- The look everything is shown in, or nothing.
    method Look look() {{ return nothing; }}
    -- Holds the game still, for a reason named here.
    method hold(string why) {{ }}
    -- Lets go of the hold with this reason.
    method release(string why) {{ }}
    -- Whether anything holds the game still.
    method bool isHeld() {{ return false; }}
    -- Runs the game at a share of its speed, for so many of the player's seconds: 0.3 is slow motion.
    method slow(float speed, float seconds) {{ }}
    -- Stops everything for so many of the player's seconds, for a hit that's felt: 0.06 is plenty.
    method freeze(float seconds) {{ }}
{}{}{}}}

-- Sent on coming back to a level that `World.visit` kept, before anything else happens
-- there, with how many seconds it was left: for catching up on what it missed.
export event CameBack(LevelFile level, float seconds);
",
        options(things, NO_THINGS),
        options(levels, NO_LEVELS),
        super::bodies::WORLD_METHODS,
        super::areas::WORLD_METHODS,
        super::asking::WORLD_METHODS,
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, named, parts = E.ids, E.named, E.parts
local TAGS = "tags, like `Tag.Enemy`"
local THINGS = "the game's saved entity files, like `EntityFile.Bullet`"
local LEVELS = "the game's levels, like `LevelFile.Forest`"

local function entities(numbers)
	local found = {}
	for _, n in numbers do
		table.insert(found, E.entity(n))
	end
	return V.list(found, "Entity")
end

local function place(at, tool: string)
	if at == nil then
		V.stop(tool .. " was given nothing: give it a place, like `entity.position`.")
	end
	return at.x, at.y
end

local function kind(blueprint, tool: string)
	if blueprint == nil then
		V.stop(tool .. " was given nothing: give it a module's name, like `Health`.")
	end
	return blueprint
end

-- A value chosen in the editor, as the engine gives it, as Cas's own.
local function value(v)
	local k = v[2]
	if k == "o" then
		return V.option(v[3], v[4])
	elseif k == "v" then
		return V.vector2(v[3], v[4])
	elseif k == "c" then
		return V.colour(v[3], v[4], v[5], v[6])
	end
	return v[3]
end

local function modules_of(id)
	if not engine.exists(id) then
		return {}
	end
	return parts[id] or {}
end

return {
	entity = {
		get = function(e, blueprint)
			kind(blueprint, "entity.get( … )")
			for _, m in modules_of(ids[e]) do
				if V.like(m, blueprint) then
					return m
				end
			end
			return nil
		end,
		has = function(e, blueprint)
			kind(blueprint, "entity.has( … )")
			for _, m in modules_of(ids[e]) do
				if V.like(m, blueprint) then
					return true
				end
			end
			return false
		end,
		all = function(e, blueprint)
			kind(blueprint, "entity.all( … )")
			local found = {}
			for _, m in modules_of(ids[e]) do
				if V.like(m, blueprint) then
					table.insert(found, m)
				end
			end
			return V.list(found, blueprint.__shown)
		end,
		remove = function(e)
			E.take_away(ids[e])
		end,
	},
	hosted = {
		World = {
			hold = function(_, why)
				engine.hold(tostring(why or ""))
			end,
			release = function(_, why)
				engine.release(tostring(why or ""))
			end,
			isHeld = function(_)
				return engine.is_held()
			end,
			make = function(_, file, at)
				local x, y = place(at, "World.make( … )")
				local made = engine.make(named(file, "World.make( … )", THINGS), x, y)
				if made == nil then
					return nil
				end
				if E.in_3d then
					engine.put3(made.top, at.x, at.y, at.z)
				end
				for _, part in made.parts do
					local values = {}
					for _, v in part.values do
						values[v[1]] = value(v)
					end
					local m = V.attach_with(part.module, { entity = E.entity(part.id) }, values)
					E.own(part.id, m)
				end
				return E.entity(made.top)
			end,
			changeLevel = function(_, level, fade)
				engine.change_level(named(level, "World.changeLevel( … )", LEVELS), fade or 0)
			end,
			slow = function(_, speed, seconds)
				if speed == nil or seconds == nil then
					V.stop("World.slow( … ) was given nothing: give it a share of the game's speed and for how long, like `World.slow(0.3, 0.5)`.")
				end
				engine.slow(speed, seconds)
			end,
			freeze = function(_, seconds)
				if seconds == nil then
					V.stop("World.freeze( … ) was given nothing: give it seconds, like `World.freeze(0.06)`.")
				end
				engine.slow(0, seconds)
			end,
			visit = function(_, level, who, at, fresh)
				if who == nil then
					V.stop("World.visit( … ) was given nothing for who goes: give it an entity, like `World.visit(LevelFile.House, entity)`.")
				end
				local place = if at == nil then nil else named(at, "World.visit( … )", "tags, like `Tag.FrontDoor`")
				engine.visit(named(level, "World.visit( … )", LEVELS), E.ids[who], place, fresh == true)
			end,
			tileMap = function(_)
				local found = engine.tile_map()
				if found == nil then
					return nil
				end
				return E.entity(found)
			end,
			setLight = function(_, light)
				if light == nil then
					V.stop("World.setLight( … ) was given nothing: give it a colour, like `World.setLight([0.4, 0.4, 0.7])`, or white for daylight.")
				end
				engine.set_light(light.r, light.g, light.b)
			end,
			light = function(_)
				local r, g, b = engine.light()
				return V.colour(r, g, b, 1)
			end,
			setLook = function(_, look)
				engine.set_world_look(if look == nil then nil else named(look, "World.setLook( … )", "looks, like `Look.Winter`"))
			end,
			look = function(_)
				return E.option("Look", engine.world_look())
			end,
			saveGame = function(_, name, about)
				engine.save_game(name, about or "")
			end,
			loadGame = function(_, name)
				engine.load_game(name)
			end,
			savedGames = function(_)
				return V.list(engine.saved_games(), "string")
			end,
			savedOn = function(_, name)
				return engine.saved_on(name)
			end,
			savedAbout = function(_, name)
				return engine.saved_about(name)
			end,
			deleteSave = function(_, name)
				engine.delete_save(name)
			end,
			hasSave = function(_, name)
				return engine.has_save(name)
			end,
			having = function(_, blueprint)
				kind(blueprint, "World.having( … )")
				local found = {}
				for id, on in parts do
					if engine.exists(id) then
						for _, m in on do
							if V.like(m, blueprint) then
								table.insert(found, id)
								break
							end
						end
					end
				end
				-- In the level's order: by slot, the low bits of an entity's number.
				table.sort(found, function(a, b)
					return a % 16777216 < b % 16777216
				end)
				return entities(found)
			end,
			tagged = function(_, tag)
				return entities(engine.tagged(named(tag, "World.tagged( … )", TAGS)))
			end,
			within = function(_, at, distance, tag)
				local x, y = place(at, "World.within( … )")
				local name = named(tag, "World.within( … )", TAGS)
				return entities(engine.within(x, y, distance, name))
			end,
			nearest = function(_, at, tag)
				local x, y = place(at, "World.nearest( … )")
				local found = engine.nearest(x, y, named(tag, "World.nearest( … )", TAGS))
				if found == nil then
					return nil
				end
				return E.entity(found)
			end,
		},
	},
}
"#;

/// Makes a copy of `thing` in `world` with its top at `at`: its top, and
/// the components to put on each of its entities. Nothing for a thing with
/// no top, or too many entities.
pub(super) fn make(
    world: &mut World,
    thing: &Thing,
    at: [f32; 2],
    now: f64,
) -> Option<(EntityId, Vec<Part>)> {
    let top = thing.top?;
    let first = thing.world.get(top)?;
    if thing.world.len() > MOST_MADE {
        return None;
    }
    let mut local = thing.world.local(top)?;
    local.position = at;
    let made = world.spawn(&first.name, local);
    if let Some(copy) = world.get_mut(made) {
        copy.tags.clone_from(&first.tags);
        // Turned and as big as it's kept, as one put in a level by hand is.
        copy.in3d.clone_from(&first.in3d);
    }
    let mut copies = world.graft(&thing.world, top, made);
    // Grafted children are the file's, marked as such for the editor; a
    // made thing is the game's own, all of it.
    for (from, to) in &copies {
        if let (Some(file), Some(copy)) = (thing.world.get(*from), world.get_mut(*to)) {
            copy.in_copy = false;
            copy.tags.clone_from(&file.tags);
            copy.code.clone_from(&file.code);
            copy.link = None;
        }
    }
    copies.insert(top, made);
    // Made now: its clips start now, so one played once is seen and heard
    // to its end.
    crate::clips::start_clips_now(world, copies.values().copied(), now);
    let parts = thing
        .parts
        .iter()
        .filter_map(|(from, module, values)| {
            Some((*copies.get(from)?, module.clone(), values.clone()))
        })
        .collect();
    Some((made, parts))
}

/// A save's name game code gave, or a plain problem saying how to name one.
fn usable_save(name: Option<String>, call: &str) -> mlua::Result<String> {
    match name {
        Some(name) if crate::saves::usable_name(&name) => Ok(name),
        _ => Err(mlua::Error::runtime(format!(
            "{call}( … ) was given a name that won't do for a save: use letters, digits, spaces, `_` and `-`, at most {} of them, like \"Slot 1\".",
            crate::saves::LONGEST_NAME
        ))),
    }
}

/// Every entity under `id` and `id` itself, children after their parent.
pub(super) fn family(world: &World, id: EntityId) -> Vec<EntityId> {
    let mut all = vec![id];
    let mut at = 0;
    while at < all.len() {
        if let Some(entity) = world.get(all[at]) {
            all.extend(entity.children().iter().copied());
        }
        at += 1;
    }
    all
}

/// A chosen value as the Luau above reads it: its field's name, a letter
/// for its kind, then its parts.
fn plain(lua: &Lua, name: &str, ty: &Type, saved: &Saved) -> mlua::Result<Option<mlua::Table>> {
    if !ty.fits(saved) {
        return Ok(None);
    }
    let t = lua.create_table()?;
    t.raw_push(name)?;
    match (ty, saved) {
        (Type::Int, Saved::Int(n)) => {
            t.raw_push("n")?;
            t.raw_push(*n as f64)?;
        }
        (Type::Float, Saved::Int(n)) => {
            t.raw_push("n")?;
            t.raw_push(*n as f64)?;
        }
        (Type::Float, Saved::Float(x)) => {
            t.raw_push("n")?;
            t.raw_push(*x)?;
        }
        (Type::Bool, Saved::Bool(b)) => {
            t.raw_push("b")?;
            t.raw_push(*b)?;
        }
        (Type::Text, Saved::Text(words)) => {
            t.raw_push("t")?;
            t.raw_push(words.as_str())?;
        }
        (Type::Option { state, .. }, Saved::Text(path)) => {
            t.raw_push("o")?;
            t.raw_push(state.as_str())?;
            t.raw_push(path.as_str())?;
        }
        (Type::Vector2, Saved::Numbers(n)) => {
            t.raw_push("v")?;
            t.raw_push(n[0])?;
            t.raw_push(n[1])?;
        }
        (Type::Colour, Saved::Numbers(n)) => {
            t.raw_push("c")?;
            for v in &n[..4] {
                t.raw_push(*v)?;
            }
        }
        _ => return Ok(None),
    }
    Ok(Some(t))
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(
        lua,
        engine,
        "make",
        |lua, (name, x, y): (String, f64, f64)| {
            let [x, y] = real("World.make", [x, y])?;
            let made = context(lua, |c| {
                let thing = c.things.get(&name)?;
                let now = c.time();
                let (top, parts) = make(&mut c.world, thing, [x as f32, y as f32], now)?;
                let parts: Vec<(f64, String, Values)> = parts
                    .into_iter()
                    .map(|(id, module, values)| (to_number(id), module, values))
                    .collect();
                for id in family(&c.world, top) {
                    c.changed.insert(id);
                    let links = c.world.get(id).map(|e| e.links.clone());
                    let links = links.unwrap_or_default().into_iter();
                    c.made_links.extend(links.map(|link| (id, link)));
                }
                Some((to_number(top), parts))
            })?;
            let Some((top, parts)) = made else {
                return Ok(None);
            };
            let made = lua.create_table()?;
            made.set("top", top)?;
            let list = lua.create_table()?;
            for (id, module, values) in parts {
                let part = lua.create_table()?;
                part.set("id", id)?;
                part.set("module", module)?;
                let given = lua.create_table()?;
                for (name, ty, saved) in &values {
                    if let Some(v) = plain(lua, name, ty, saved)? {
                        given.raw_push(v)?;
                    }
                }
                part.set("values", given)?;
                list.raw_push(part)?;
            }
            made.set("parts", list)?;
            Ok(Some(made))
        }
    );
    // The level the game goes to once this tick's code has run.
    call!(lua, engine, "change_level", |lua,
                                        (name, fade): (
        String,
        f64
    )| {
        let [fade] = real("World.changeLevel", [fade])?;
        context(lua, |c| c.change_level(name, fade.clamp(0.0, 60.0) as f32))
    });
    // The visit made once this tick's code has run.
    call!(lua, engine, "visit", |lua,
                                 (level, who, at, fresh): (
        String,
        f64,
        Option<String>,
        bool
    )| {
        context(lua, |c| {
            let Some(who) = from_number(&c.world, who) else {
                return Err(mlua::Error::runtime(
                    "World.visit( … ) was given an entity that isn't there any more.",
                ));
            };
            c.visit_wanted = Some(super::Visit {
                level,
                who,
                at,
                fresh,
            });
            Ok(())
        })?
    });
    // The first entity with a tile map.
    call!(lua, engine, "tile_map", |lua, (): ()| {
        context(lua, |c| {
            c.world
                .iter()
                .find(|(_, e)| e.tiles.is_some())
                .map(|(id, _)| to_number(id))
        })
    });
    // The light of the day, which the view tints the whole picture with.
    call!(
        lua,
        engine,
        "set_light",
        |lua, (r, g, b): (f64, f64, f64)| {
            let [r, g, b] = super::context::real("World.setLight", [r, g, b])?;
            context(lua, |c| {
                c.light = [r, g, b].map(|v| v.clamp(0.0, 1.0) as f32)
            })
        }
    );
    call!(lua, engine, "light", |lua, (): ()| {
        context(lua, |c| c.light.map(super::context::wide)).map(|[r, g, b]: [f64; 3]| (r, g, b))
    });
    call!(
        lua,
        engine,
        "set_world_look",
        |lua, look: Option<String>| { context(lua, |c| c.look = look) }
    );
    call!(lua, engine, "world_look", |lua, (): ()| {
        context(lua, |c| c.look.clone())
    });
    // Saved games, made and loaded once the tick's code has run.
    call!(lua, engine, "save_game", |lua,
                                     (name, about): (
        Option<String>,
        String
    )| {
        let name = usable_save(name, "World.saveGame")?;
        let letters = about.chars().count();
        if letters > crate::saves::LONGEST_ABOUT {
            return Err(mlua::Error::runtime(format!(
                "World.saveGame( … ) was given {letters} letters about the game: at most {} fit, as it's a line for a list of saves, like \"Spring 5, year 1\".",
                crate::saves::LONGEST_ABOUT
            )));
        }
        context(lua, |c| c.save_wanted = Some(SaveWanted { name, about }))
    });
    call!(lua, engine, "load_game", |lua, name: Option<String>| {
        let name = usable_save(name, "World.loadGame")?;
        context(lua, |c| c.load_wanted = Some(name))
    });
    call!(lua, engine, "has_save", |lua, name: Option<String>| {
        let name = usable_save(name, "World.hasSave")?;
        context(lua, |c| {
            c.saves
                .as_ref()
                .is_some_and(|folder| crate::saves::file(folder, &name).is_file())
        })
    });
    call!(lua, engine, "saved_games", |lua, (): ()| {
        context(lua, |c| {
            c.saves
                .as_ref()
                .map(|folder| crate::saves::saved_in(folder))
                .unwrap_or_default()
        })
    });
    call!(lua, engine, "saved_on", |lua, name: Option<String>| {
        let name = usable_save(name, "World.savedOn")?;
        context(lua, |c| {
            c.saves
                .as_ref()
                .and_then(|folder| crate::saves::saved_on(folder, &name))
                .unwrap_or_default()
        })
    });
    call!(lua, engine, "saved_about", |lua, name: Option<String>| {
        let name = usable_save(name, "World.savedAbout")?;
        context(lua, |c| {
            c.saves
                .as_ref()
                .and_then(|folder| crate::saves::saved_about(folder, &name))
                .unwrap_or_default()
        })
    });
    call!(lua, engine, "delete_save", |lua, name: Option<String>| {
        let name = usable_save(name, "World.deleteSave")?;
        context(lua, |c| {
            // One asked for earlier this tick isn't made after all.
            c.save_wanted.take_if(|wanted| wanted.name == name);
            let Some(folder) = &c.saves else {
                return Ok(());
            };
            crate::saves::delete(folder, &name).map_err(|why| {
                mlua::Error::runtime(format!(
                    "World.deleteSave( … ) couldn't delete \"{name}\": {why}. Another program may have the file open: close it and try again."
                ))
            })
        })?
    });
    call!(lua, engine, "family", |lua, id: f64| {
        context(lua, |c| {
            let entity = from_number(&c.world, id);
            let all = entity.map_or(Vec::new(), |entity| family(&c.world, entity));
            all.into_iter().map(to_number).collect::<Vec<f64>>()
        })
    });
    call!(lua, engine, "remove", |lua, id: f64| {
        context(lua, |c| {
            let Some(entity) = from_number(&c.world, id) else {
                return Vec::new();
            };
            let gone = family(&c.world, entity);
            c.world.despawn(entity);
            for one in &gone {
                c.changed.insert(*one);
            }
            gone.into_iter().map(to_number).collect::<Vec<f64>>()
        })
    });
    Ok(())
}

/// A saved game game code asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveWanted {
    /// Its name.
    pub name: String,
    /// What it says is in it, for a list of saves.
    pub about: String,
}

/// The project's saved entities, by name, as given to the bridge.
pub type Things = BTreeMap<String, Thing>;

/// A value chosen in the editor for a field of type `ty`, as Cas holds
/// it, or `None` for a type the editor doesn't set or a value that doesn't
/// fit it ([`Type::fits`] is asked first).
pub(super) fn given(ty: &Type, saved: Saved) -> Option<cas::host::Value> {
    use cas::host::Value;
    if !ty.fits(&saved) {
        return None;
    }
    Some(match (ty, saved) {
        (Type::Int, Saved::Int(n)) => Value::Int(n),
        (Type::Float, Saved::Int(n)) => Value::Float(n as f64),
        (Type::Float, Saved::Float(x)) => Value::Float(x),
        (Type::Bool, Saved::Bool(b)) => Value::Bool(b),
        (Type::Text, Saved::Text(t)) => Value::Text(t),
        (Type::Vector2, Saved::Numbers(n)) => Value::Vector2([n[0], n[1]]),
        (Type::Colour, Saved::Numbers(n)) => Value::Colour([n[0], n[1], n[2], n[3]]),
        (Type::Option { state, .. }, Saved::Text(path)) => Value::Option {
            state: state.clone(),
            option: path,
        },
        _ => return None,
    })
}
