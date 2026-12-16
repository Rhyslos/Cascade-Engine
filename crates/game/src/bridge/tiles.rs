//! Tile maps: a cell's tile, read and painted, and the cell a world point
//! is in, measured at the game's pixels a unit. In game code,
//! `entity.tileAt`, `setTile` and `cellAt`, and the game's tiles' names as
//! the state `Tile`.

use super::context::{context, from_number, on_entity, real};
use super::library::options;
use veer::mlua::{self, Lua};

/// The cell `[x, y]` names, for the call `call`: the one the numbers fall
/// in, or a plain problem for numbers that aren't real.
fn cell(call: &str, [x, y]: [f64; 2]) -> mlua::Result<(i32, i32)> {
    let [x, y] = real(call, [x, y])?;
    let whole = |n: f64| n.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    Ok((whole(x), whole(y)))
}

/// The option standing in for the game's tiles when it has none Veer can
/// use.
const NO_TILES: &str = "NoTilesYet";

/// Its state in game code's library: the game's tiles, the pieces of its
/// tile maps' pictures, by name.
pub(super) fn library(tiles: &[String]) -> String {
    format!(
        "-- The game's tiles: the pieces of its tile maps' pictures, by name.
export state Tile = [{}];
",
        options(tiles, NO_TILES)
    )
}

/// Its methods in game code's `Entity`, stand-ins for the engine's own.
pub(super) const ENTITY_METHODS: &str = "    method Tile tileAt(Vector2 cell) { return nothing; }
    method setTile(Vector2 cell, Tile tile) { }
    method Vector2 cellAt(Vector2 point) { return [0, 0]; }
";

/// Its side of game code's library in Luau: the entity's tile map read and
/// painted by cell, with a plain mistake for `cellAt` without a map.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, option = E.ids, E.option

return {
	entity = {
		-- `entity.tileAt(cell)`: the tile its tile map shows at a cell, or nothing for an empty
		-- cell or an entity with no tile map.
		tileAt = function(e, cell)
			if cell == nil then
				V.stop("entity.tileAt( … ) was given nothing: give it a cell, like `[3, 0]`.")
			end
			return option("Tile", engine.tile(ids[e], cell.x, cell.y))
		end,
		-- `entity.setTile(cell, tile)`: paints a cell of its tile map, or empties it with nothing.
		setTile = function(e, cell, tile)
			if cell == nil then
				V.stop("entity.setTile( … ) was given nothing for its cell: give it one, like `[3, 0]`.")
			end
			engine.set_tile(ids[e], cell.x, cell.y, if tile == nil then nil else V.option_path(tile))
		end,
		-- `entity.cellAt(point)`: the cell of its tile map a point in the world is in.
		cellAt = function(e, point)
			if point == nil then
				V.stop("entity.cellAt( … ) was given nothing: give it a point in the world.")
			end
			local x, y = engine.cell_at(ids[e], point.x, point.y)
			if x == nil then
				V.stop("entity.cellAt( … ) is for an entity with a tile map, and this one has none.")
			end
			return E.v2(x, y)
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Tile maps. Cells are whole numbers across and up from the map's
    // place; a cell given in fractions is the one they fall in.
    call!(lua, engine, "tile", |lua, (id, x, y): (f64, f64, f64)| {
        let at = cell("tile", [x, y])?;
        Ok(on_entity(lua, id, |e| {
            e.tiles
                .as_deref()
                .and_then(|m| m.get(at))
                .map(str::to_string)
        })?
        .flatten())
    });
    call!(lua, engine, "set_tile", |lua,
                                    (id, x, y, tile): (
        f64,
        f64,
        f64,
        Option<String>
    )| {
        let at = cell("set_tile", [x, y])?;
        context(lua, |c| {
            // A cell painted as it already is changes nothing, so the
            // entity isn't marked for the grids of what's where again.
            if let Some(id) = from_number(&c.world, id)
                && c.world
                    .get(id)
                    .and_then(|e| e.tiles.as_deref())
                    .is_some_and(|m| m.get(at) != tile.as_deref())
                && let Some(map) = c.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
                && map.set(at, tile.as_deref())
            {
                c.changed.insert(id);
            }
        })
    });
    call!(
        lua,
        engine,
        "cell_at",
        |lua, (id, x, y): (f64, f64, f64)| {
            let [x, y] = real("cell_at", [x, y])?;
            context(lua, |c| {
                let id = from_number(&c.world, id)?;
                let map = c.world.get(id)?.tiles.as_deref()?;
                let seen = c.world.world_transform(id)?;
                let size = map.cell.map(|n| n as f32 / c.per_unit);
                let (cx, cy) = crate::tiles::cell_at(&seen, size, [x as f32, y as f32]);
                Some((f64::from(cx), f64::from(cy)))
            })
            .map(|cell| match cell {
                Some((x, y)) => (Some(x), Some(y)),
                None => (None, None),
            })
        }
    );
    Ok(())
}
