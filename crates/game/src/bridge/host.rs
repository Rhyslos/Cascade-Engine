//! The engine's side of game code's library put together: the `engine`
//! table of calls, made by each area, and the Luau that gives Cas code its
//! `entity` and the library's modules (`V.hosted`), made from each area's
//! Luau part. Cas's language stays apart from the engine (its rulebook's
//! section 18): the engine gives it a library, `game.cas` (`library.rs`),
//! whose stand-in methods are replaced here by the engine's own.

use super::{
    areas, asking, bodies, bones, build, camera, character, clock, colliders, dialogue, drawing,
    entity, flows, holding, input, joints, language, lights, looks, moments, particles, paths,
    projectiles, routes, screens, settings, sounds, space3, tags, texts, things, tiles, trails,
    zones,
};
use cas::mlua::{self, Function, Lua};

/// Each area's Luau part, in the order they're put together.
const PARTS: &[&str] = &[
    entity::LUAU,
    looks::LUAU,
    tiles::LUAU,
    colliders::LUAU,
    bodies::LUAU,
    asking::LUAU,
    joints::LUAU,
    areas::LUAU,
    zones::LUAU,
    tags::LUAU,
    bones::LUAU,
    projectiles::LUAU,
    texts::LUAU,
    sounds::LUAU,
    particles::LUAU,
    moments::LUAU,
    paths::LUAU,
    lights::LUAU,
    trails::LUAU,
    routes::LUAU,
    character::LUAU,
    things::LUAU,
    screens::LUAU,
    holding::LUAU,
    drawing::LUAU,
    language::LUAU,
    dialogue::LUAU,
    settings::LUAU,
    build::LUAU,
    flows::LUAU,
    camera::LUAU,
    input::LUAU,
];

/// The `engine` table: each of [`super::CALLS`], made by its area.
pub(super) fn engine_table(lua: &Lua) -> mlua::Result<mlua::Table> {
    let engine = lua.create_table()?;
    entity::calls(lua, &engine)?;
    looks::calls(lua, &engine)?;
    tiles::calls(lua, &engine)?;
    colliders::calls(lua, &engine)?;
    bodies::calls(lua, &engine)?;
    asking::calls(lua, &engine)?;
    joints::calls(lua, &engine)?;
    areas::calls(lua, &engine)?;
    zones::calls(lua, &engine)?;
    tags::calls(lua, &engine)?;
    bones::calls(lua, &engine)?;
    projectiles::calls(lua, &engine)?;
    texts::calls(lua, &engine)?;
    sounds::calls(lua, &engine)?;
    particles::calls(lua, &engine)?;
    moments::calls(lua, &engine)?;
    paths::calls(lua, &engine)?;
    lights::calls(lua, &engine)?;
    trails::calls(lua, &engine)?;
    routes::calls(lua, &engine)?;
    character::calls(lua, &engine)?;
    things::calls(lua, &engine)?;
    screens::calls(lua, &engine)?;
    camera::calls(lua, &engine)?;
    input::calls(lua, &engine)?;
    clock::calls(lua, &engine)?;
    space3::calls(lua, &engine)?;
    holding::calls(lua, &engine)?;
    drawing::calls(lua, &engine)?;
    language::calls(lua, &engine)?;
    dialogue::calls(lua, &engine)?;
    settings::calls(lua, &engine)?;
    build::calls(lua, &engine)?;
    flows::calls(lua, &engine)?;
    Ok(engine)
}

/// The Luau the engine calls: see [`load`].
pub(super) struct Calls {
    pub(super) entity: Function,
    pub(super) tell: Function,
    pub(super) own: Function,
    pub(super) finish: Function,
    pub(super) forget: Function,
    pub(super) take_away: Function,
    pub(super) owned: Function,
    pub(super) tell_wide: Function,
    pub(super) tell_game: Function,
    pub(super) everyone: Function,
}

/// Loads the engine's side of game code's library into `lua`, given Cas's
/// helpers (`V`), once Cas's runtime is loaded and before the program
/// runs. Gives back `entity(id)`, the entity Cas code sees for an
/// entity's number, which a module put on it is given as `entity`, and
/// `tell(id, event, state, name, other)`, which sends the engine's events
/// on an entity (`Frame`, with a `FrameEvent`; `Entered`, with an entity),
/// and `own(id, module)`, which notes a module put on an entity, for
/// `entity.get` and its kin to find, `finish(id, quiet)`, which destroys the
/// modules on an entity about to go, while it's still there (`quiet`, their
/// `exit` doesn't run), `forget(id)`, which lets go of one that's gone, `take_away(id)`,
/// which does both round taking it out of the world with its children, and `owned(id)`, the modules on an
/// entity, in order.
/// In a 3D game what's 3D's is put over what's flat, and nothing's given that
/// its library hasn't.
pub(super) fn load(lua: &Lua, helpers: mlua::Table, in_3d: bool) -> mlua::Result<Calls> {
    let parts = lua.create_table()?;
    let own = in_3d.then_some(&space3::LUAU);
    // The same whatever a game's names are.
    let library = in_3d.then(|| {
        let names = super::Names {
            in_3d: true,
            ..super::Names::default()
        };
        super::library_tagged(&[], &super::ClipNames::default(), &[], &names)
    });
    for part in PARTS.iter().chain(own) {
        parts.push(lua.load(*part).set_name("=engine").into_function()?)?;
    }
    let kept = library.as_deref().map(|text| -> mlua::Result<_> {
        let kept = lua.create_table()?;
        for (module, names) in space3::members(text) {
            let has = lua.create_table()?;
            for name in names {
                has.set(name, true)?;
            }
            kept.set(module, has)?;
        }
        Ok(kept)
    });
    let kept = kept.transpose()?;
    lua.load(HOST)
        .set_name("=engine")
        .call::<(
            Function,
            Function,
            Function,
            Function,
            Function,
            Function,
            Function,
            Function,
            Function,
            Function,
        )>((helpers, parts, kept))
        .map(
            |(
                entity,
                tell,
                own,
                finish,
                forget,
                take_away,
                owned,
                tell_wide,
                tell_game,
                everyone,
            )| Calls {
                entity,
                tell,
                own,
                finish,
                take_away,
                forget,
                owned,
                tell_wide,
                tell_game,
                everyone,
            },
        )
}

/// The core, in Luau. Run given Cas's helpers (`V`) and each area's part,
/// a function given `V` and `E` (the shared helpers below) that gives back
/// what it adds: `get` and `set` (an entity's fields, by name, each given
/// the entity's number), `entity` (its methods, each given the entity), and
/// `hosted` (the library's other modules, each a table of methods).
///
/// Only Cas's documented host tools are used (its docs/host-api.md): an
/// entity is Cas's stand-in (`V.stand_in`), its fields given to Cas as
/// `Entity`'s under `fields`; values are made with `V.vector2` and
/// `V.option`, an option given is read with `V.option_path`, and events
/// are sent with `V.send_from`.
const HOST: &str = r#"
-- `kept` is what a 3D game's library has, by its modules' names: none for a flat one.
local V, parts, kept = ...

-- Cas's own values, made with Cas's stable helpers for hosts (its docs/host-api.md).

-- A `Vector2`.
local v2 = V.vector2

-- The option of the library's state `state` (`Animation`, `Look`, `Facing`) named `name`, or
-- nothing when there's no name, or it's one Cas can't use (left out of the state).
local function option(state: string, name)
	if name == nil then
		return nil
	end
	local ok, found = pcall(V.option, state, name)
	return if ok then found else nil
end

-- A state's option given to the engine, or a plain problem when it's nothing.
local function named(value, tool: string, like: string)
	if value == nil then
		V.stop(tool .. " was given nothing: give it one of the game's " .. like .. ".")
	end
	return V.option_path(value)
end

-- An entity, as Cas code sees it: Cas's stand-in for one of the host's things
-- (`V.stand_in`), its fields and methods the engine's, given in `V.hosted` below. The same
-- entity is always the same stand-in, so `==` works; a removed one counts as `nothing`.
local ids = setmetatable({}, { __mode = "k" })
local made = {}
local function gone(e)
	return not engine.exists(ids[e])
end
local function entity(id: number)
	local e = made[id]
	if e == nil then
		-- Its number is its handle, handed back with a field holding it, so
		-- the editor can name it.
		e = V.stand_in("Entity", gone, id)
		ids[e] = id
		made[id] = e
	end
	return e
end

-- The engine's events, sent on an entity as if the entity had sent them itself, with Cas's
-- own `V.send_from`: from inside running Cas code (`entity.move`), heard when that code ends,
-- as Cas's own `send` is; between ticks, heard at once.
local function send(e, event: string, ...)
	V.send_from(e, event, ...)
end

-- The modules on each entity, by its number, in the order they were put on.
local owned = {}
local function own(id: number, m)
	local on = owned[id]
	if on == nil then
		on = {}
		owned[id] = on
	end
	table.insert(on, m)
end

-- Has a module, and the modules in its fields, end without its `exit`: what it's in goes
-- on elsewhere, as it is.
local function hush(m)
	rawset(m, "__path", nil)
	for _, part in rawget(m, "__parts") or {} do
		hush(part)
	end
end

-- Destroys the modules on an entity about to go, as Cas's `destroy` does: their `exit` runs
-- while it's still there, unless it's `quiet`. One that goes wrong never keeps the rest:
-- the first mistake is told once they've all ended.
local function finish(id: number, quiet: boolean?)
	local on = owned[id]
	if on == nil then
		return
	end
	local fine, first = true, nil
	for _, m in table.clone(on) do
		if quiet then
			hush(m)
		end
		local ended, why = pcall(V.destroy, m)
		if fine and not ended then
			fine, first = false, why
		end
	end
	owned[id] = nil
	if not fine then
		error(first, 0)
	end
end

-- Lets go of an entity that's gone, its modules destroyed.
local function forget(id: number)
	local fine, why = pcall(finish, id)
	-- Its stand-in is let go, and stays `nothing` for code still holding it:
	-- another level gives its number to something else.
	local e = made[id]
	if e ~= nil then
		ids[e] = -1
		made[id] = nil
	end
	if not fine then
		error(why, 0)
	end
end

-- Takes an entity out of the world with its children, their modules destroyed first, while
-- they're all still there.
local function take_away(id: number)
	local fine, first = true, nil
	local function each(all, what)
		for _, n in all do
			local done, why = pcall(what, n)
			if fine and not done then
				fine, first = false, why
			end
		end
	end
	each(engine.family(id), finish)
	each(engine.remove(id), forget)
	if not fine then
		error(first, 0)
	end
end

-- Layers, as game code writes them: a plain list of their numbers, from 1 to 16, lowest
-- first; the engine keeps them as one bit each.
local LAYERS = 16
local function layer_list(bits: number)
	local numbers = {}
	for n = 1, LAYERS do
		if bit32.btest(bits, bit32.lshift(1, n - 1)) then
			table.insert(numbers, n)
		end
	end
	return V.list(numbers, "int")
end

-- A list of layer numbers as one bit each, or a plain problem naming `tool` for a number
-- that isn't a layer.
local function layer_bits(list, tool: string)
	local bits = 0
	for _, n in V.each(list) do
		if type(n) ~= "number" or n ~= math.floor(n) or n < 1 or n > LAYERS then
			V.stop(tool .. " takes layer numbers from 1 to 16, and was given " .. tostring(n) .. ".")
		end
		bits = bit32.bor(bits, bit32.lshift(1, n - 1))
	end
	return bits
end

local E = {
	ids = ids,
	layer_list = layer_list,
	layer_bits = layer_bits,
	entity = entity,
	v2 = v2,
	in_3d = kept ~= nil,
	option = option,
	named = named,
	send = send,
	parts = owned,
	own = own,
	take_away = take_away,
}

-- Each area's part, put together: an entity's fields (each given the entity's number) as
-- `Entity`'s fields, read and set; its methods; and the library's other modules.
local getters, setters = {}, {}
local hosted = { Entity = { fields = {} } }
for _, part in parts do
	local adds = part(V, E)
	for name, f in adds.get or {} do
		getters[name] = f
	end
	for name, f in adds.set or {} do
		setters[name] = f
	end
	for name, f in adds.entity or {} do
		hosted.Entity[name] = f
	end
	-- A module two areas add methods to has both's.
	for name, module in adds.hosted or {} do
		local whole = hosted[name]
		if whole == nil then
			hosted[name] = module
		else
			for method, f in module do
				whole[method] = f
			end
		end
	end
end
if kept ~= nil then
	for name, module in hosted do
		local has = kept[name]
		if has == nil then
			hosted[name] = nil
		else
			for method in module do
				if method ~= "fields" and not has[method] then
					module[method] = nil
				end
			end
		end
	end
	for name in getters do
		if not kept.Entity[name] then
			getters[name] = nil
		end
	end
end
for name, read in getters do
	local write = setters[name]
	hosted.Entity.fields[name] = {
		get = function(e)
			return read(ids[e])
		end,
		set = if write == nil
			then nil
			else function(e, value)
				write(ids[e], value)
			end,
	}
end

-- The library's modules, with the engine's methods in place of its stand-ins.
V.hosted = hosted

-- Whether anything's linked to the event `event` of the entity `e`: most of what bodies tell is
-- told to nobody, and then nothing's made for it. (Cas keeps a thing's links in its `__events`.)
local function heard(e, event: string): boolean
	local links = rawget(e, "__events")
	local list = links and links[event]
	return list ~= nil and #list > 0
end

-- From the engine, between ticks (a clip's events, a zone's): `event` is the event's name
-- (`Frame`), with what it carries: one of a library state's options (`FrameEvent`, `Step`), or
-- an entity (`other`, its number), or with it how the two came together (`bump`). Each is heard by what's linked to it at once, as an event
-- sent at the top of a file is. Nothing is sent for an entity no Cas code has, nor for a name
-- the state leaves out.
local function tell(id: number, event: string, state, name, other, bump, madeOf)
	local e = made[id]
	-- Gone already (removed by code that heard an earlier event this tick):
	-- what it was to send is dropped.
	if e == nil or not heard(e, event) or not engine.exists(id) then
		return
	end
	if other ~= nil then
		if bump ~= nil then
			local in3d = #bump == 8
			local n = if in3d then 3 else 2
			local point = if in3d then V.vector3 else v2
			local how = {
				point = point(table.unpack(bump, 1, n)),
				normal = point(table.unpack(bump, n + 1, 2 * n)),
				speed = bump[2 * n + 1],
				strength = bump[2 * n + 2],
				material = option("Material", madeOf),
			}
			send(e, event, entity(other), V.attach_with("Bump", {}, how))
		elseif state ~= nil then
			send(e, event, entity(other), option(state, name))
		else
			send(e, event, entity(other))
		end
		return
	end
	if state == nil then
		send(e, event)
		return
	end
	local value = option(state, name)
	if value ~= nil then
		send(e, event, value)
	end
end

-- The entity Cas code sees for the engine's entity numbered `id`, for the engine to put
-- modules on it with `entity` filled in; `tell`, sending the engine's events; and `own`,
-- noting a module the engine put on an entity.
-- The modules on an entity, in the order they were put on, for saving.
local function owned_of(id: number)
	return owned[id] or {}
end

-- Every entity with modules on it, as its number and those modules.
local function everyone()
	local all = {}
	for id, on in owned do
		table.insert(all, { id, on })
	end
	return all
end

-- A game-wide event from the engine, heard by every link to it at once, as one sent at the top
-- of a file is: a screen's button pressed (its item and words), or with `part`, a screen's part
-- (`TypingFinished`, carrying the part as a `ScreenPart`).
local function tell_wide(event: string, item: number, words: string, part)
	V.begin(function()
		if part ~= nil then
			local option = E.option("ScreenPart", part)
			if option ~= nil then
				V.send(nil, event, option)
			end
		else
			V.send(nil, event, item, words)
		end
	end)
end

-- A game-wide event from the engine carrying, in order, one of a state's options (when `state`
-- is given; one the game doesn't have is left out) and words or a number (when given).
local function tell_game(event: string, state, name, words)
	V.begin(function()
		local carried = {}
		if state ~= nil then
			carried[#carried + 1] = E.option(state, name)
		end
		if words ~= nil then
			carried[#carried + 1] = words
		end
		V.send(nil, event, table.unpack(carried, 1, if state ~= nil and words ~= nil then 2 elseif state ~= nil or words ~= nil then 1 else 0))
	end)
end

return entity, tell, own, finish, forget, take_away, owned_of, tell_wide, tell_game, everyone
"#;
