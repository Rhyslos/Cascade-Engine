//! Tile maps: a cell's tile, read and painted, and the cell a world point
//! is in, measured at the game's pixels a unit. In game code,
//! `entity.tileAt`, `setTile`, `cellAt` and `tileHasTag`, and the game's
//! tiles' names as the state `Tile`.

use super::context::{context, from_number, on_entity, real};
use super::library::options;
use cas::mlua::{self, Lua};

/// The cell `[x, y]` names, for the call `call`: the one the numbers fall
/// in, or a plain problem for numbers that aren't real.
fn cell(call: &str, [x, y]: [f64; 2]) -> mlua::Result<(i32, i32)> {
    let [x, y] = real(call, [x, y])?;
    let whole = |n: f64| n.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    Ok((whole(x), whole(y)))
}

/// The option standing in for the game's tiles when it has none Cas can
/// use.
const NO_TILES: &str = "NoTilesYet";

/// Its states in game code's library: the game's tiles by name, and the
/// values its tile maps' cells keep, by kind: yes or no (`CellFlag`),
/// numbers (`CellNumber`) and words (`CellWord`).
pub(super) fn library(tiles: &[String], values: &[(String, crate::tiles::ValueKind)]) -> String {
    use crate::tiles::ValueKind;
    let of = |kind: ValueKind| -> Vec<String> {
        values
            .iter()
            .filter(|(_, k)| *k == kind)
            .map(|(n, _)| n.clone())
            .collect()
    };
    format!(
        "-- The game's tiles, by name.
export state Tile = [{}];
-- The yes or no values the game's tile maps' cells keep.
export state CellFlag = [{}];
-- The numbers the game's tile maps' cells keep.
export state CellNumber = [{}];
-- The words the game's tile maps' cells keep.
export state CellWord = [{}];
",
        options(tiles, NO_TILES),
        options(&of(ValueKind::YesNo), "NoFlagsYet"),
        options(&of(ValueKind::Number), "NoNumbersYet"),
        options(&of(ValueKind::Words), "NoWordsYet"),
    )
}

/// Its methods in game code's `Entity`, stand-ins for the engine's own.
pub(super) const ENTITY_METHODS: &str = "    -- The tile a cell of its tile map shows, or nothing.
    method Tile tileAt(Vector2 cell) { return nothing; }
    -- Paints a cell with a tile, or empties it with nothing.
    method setTile(Vector2 cell, Tile tile) { }
    -- Paints every cell from one corner to the other with a tile, or empties them.
    method fillTiles(Vector2 from, Vector2 to, Tile tile) { }
    -- The cell a point in the world is in.
    method Vector2 cellAt(Vector2 point) { return [0, 0]; }
    -- The middle of a cell, in the world.
    method Vector2 cellMiddle(Vector2 cell) { return [0, 0]; }
    -- A cell's size, across and up, in units.
    method Vector2 cellSize() { return [0, 0]; }
    -- Every painted cell, row by row from the bottom.
    method Array(Vector2) paintedCells() { return []; }
    -- Whether the tile a cell shows has this tag.
    method bool tileHasTag(Vector2 cell, Tag tag) { return false; }
    -- A cell's yes or no value: false until set.
    method bool cellFlag(Vector2 cell, CellFlag flag) { return false; }
    -- Sets a cell's yes or no value.
    method setCellFlag(Vector2 cell, CellFlag flag, bool on) { }
    -- A cell's number: 0 until set.
    method float cellNumber(Vector2 cell, CellNumber number) { return 0; }
    -- Sets a cell's number.
    method setCellNumber(Vector2 cell, CellNumber number, float value) { }
    -- A cell's words: none until set.
    method string cellWord(Vector2 cell, CellWord word) { return \"\"; }
    -- Sets a cell's words.
    method setCellWord(Vector2 cell, CellWord word, string value) { }
";

/// The most cells `entity.paintedCells()` gives: more is a mistake that
/// says to ask by cell instead.
pub(super) const MOST_LISTED: usize = 100_000;

/// Its side of game code's library in Luau: the entity's tile map read and
/// painted by cell, with a plain mistake for `cellAt` without a map.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, option, named = E.ids, E.option, E.named

function E.cell_value(e, cell, value, call, unset)
	if cell == nil then
		V.stop("entity." .. call .. "( … ) was given nothing for its cell: give it one, like `[3, 0]`.")
	end
	local found = engine.cell_value(ids[e], cell.x, cell.y, named(value, "entity." .. call .. "( … )", "a cell value"))
	if found == nil then
		return unset
	end
	return found
end

function E.set_cell_value(e, cell, value, call, to)
	if cell == nil then
		V.stop("entity." .. call .. "( … ) was given nothing for its cell: give it one, like `[3, 0]`.")
	end
	engine.set_cell_value(ids[e], cell.x, cell.y, named(value, "entity." .. call .. "( … )", "a cell value"), to)
end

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
		-- `entity.fillTiles(from, to, tile)`: paints a whole rectangle of cells at once.
		fillTiles = function(e, from, to, tile)
			if from == nil or to == nil then
				V.stop("entity.fillTiles( … ) was given nothing for a corner: give it two cells, like `[0, 0], [20, 10]`.")
			end
			local many = (math.abs(to.x - from.x) + 1) * (math.abs(to.y - from.y) + 1)
			if many > 1000000 then
				V.stop("entity.fillTiles( … ) was given more than 1,000,000 cells, the most a tile map has.")
			end
			engine.fill_tiles(ids[e], from.x, from.y, to.x, to.y, if tile == nil then nil else V.option_path(tile))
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
		-- `entity.cellMiddle(cell)`: the middle of a cell, in the world.
		cellMiddle = function(e, cell)
			if cell == nil then
				V.stop("entity.cellMiddle( … ) was given nothing: give it a cell, like `[3, 0]`.")
			end
			local x, y = engine.cell_middle(ids[e], cell.x, cell.y)
			if x == nil then
				V.stop("entity.cellMiddle( … ) is for an entity with a tile map, and this one has none.")
			end
			return E.v2(x, y)
		end,
		-- `entity.cellSize()`: a cell's size, across and up, in units.
		cellSize = function(e)
			local x, y = engine.cell_size(ids[e])
			if x == nil then
				V.stop("entity.cellSize() is for an entity with a tile map, and this one has none.")
			end
			return E.v2(x, y)
		end,
		-- `entity.tileHasTag(cell, tag)`: whether the tile a cell shows has the tag its tile map's
		-- page gave it; false for an empty cell.
		tileHasTag = function(e, cell, tag)
			if cell == nil then
				V.stop("entity.tileHasTag( … ) was given nothing for its cell: give it one, like `[3, 0]`.")
			end
			return engine.tile_has_tag(ids[e], cell.x, cell.y, named(tag, "entity.tileHasTag( … )", "tags, like `Tag.Farmable`"))
		end,
		-- A cell's values: `cellFlag`, `cellNumber` and `cellWord` read one (no, 0 or no
		-- words until it's set), `setCellFlag`, `setCellNumber` and `setCellWord` set it.
		cellFlag = function(e, cell, flag)
			return E.cell_value(e, cell, flag, "cellFlag", false)
		end,
		cellNumber = function(e, cell, number)
			return E.cell_value(e, cell, number, "cellNumber", 0)
		end,
		cellWord = function(e, cell, word)
			return E.cell_value(e, cell, word, "cellWord", "")
		end,
		setCellFlag = function(e, cell, flag, on)
			E.set_cell_value(e, cell, flag, "setCellFlag", on == true)
		end,
		setCellNumber = function(e, cell, number, value)
			E.set_cell_value(e, cell, number, "setCellNumber", value or 0)
		end,
		setCellWord = function(e, cell, word, value)
			E.set_cell_value(e, cell, word, "setCellWord", value or "")
		end,
		-- `entity.paintedCells()`: every painted cell, row by row from the bottom.
		paintedCells = function(e)
			local xs, ys, problem = engine.painted_cells(ids[e])
			if problem ~= nil then
				V.stop(problem)
			end
			local cells = {}
			for n = 1, #xs do
				table.insert(cells, E.v2(xs[n], ys[n]))
			end
			return V.list(cells, "Vector2")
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
                .and_then(|m| m.shown_name(at))
                .map(str::to_string)
        })?
        .flatten())
    });
    call!(lua, engine, "tile_has_tag", |lua,
                                        (id, x, y, tag): (
        f64,
        f64,
        f64,
        String
    )| {
        let at = cell("tile_has_tag", [x, y])?;
        Ok(on_entity(lua, id, |e| {
            e.tiles.as_deref().is_some_and(|m| {
                m.get(at)
                    .and_then(|name| m.tile(name))
                    .is_some_and(|t| t.tag == tag)
            })
        })?
        .unwrap_or(false))
    });
    call!(lua, engine, "cell_value", |lua,
                                      (id, x, y, name): (
        f64,
        f64,
        f64,
        String
    )| {
        let at = cell("cell_value", [x, y])?;
        let found = on_entity(lua, id, |e| {
            e.tiles.as_deref().and_then(|m| m.value(at, &name).cloned())
        })?
        .flatten();
        Ok(match found {
            Some(crate::tiles::CellValue::Yes(on)) => mlua::Value::Boolean(on),
            Some(crate::tiles::CellValue::Number(n)) => mlua::Value::Number(n),
            Some(crate::tiles::CellValue::Words(w)) => mlua::Value::String(lua.create_string(&w)?),
            None => mlua::Value::Nil,
        })
    });
    call!(lua, engine, "set_cell_value", |lua,
                                          (id, x, y, name, to): (
        f64,
        f64,
        f64,
        String,
        mlua::Value
    )| {
        let at = cell("set_cell_value", [x, y])?;
        let value = match to {
            mlua::Value::Boolean(on) => crate::tiles::CellValue::Yes(on),
            mlua::Value::Number(n) => crate::tiles::CellValue::Number(n),
            mlua::Value::Integer(n) => crate::tiles::CellValue::Number(n as f64),
            mlua::Value::String(w) => crate::tiles::CellValue::Words(w.to_str()?.to_string()),
            _ => return Ok(()),
        };
        context(lua, |c| {
            if let Some(id) = from_number(&c.world, id)
                && let Some(map) = c.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
                && map.set_value(at, &name, Some(value))
            {
                c.changed.insert(id);
            }
        })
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
                && map.paint(at, tile.as_deref())
            {
                c.changed.insert(id);
            }
        })
    });
    call!(lua, engine, "fill_tiles", |lua,
                                      (id, x0, y0, x1, y1, tile): (
        f64,
        f64,
        f64,
        f64,
        f64,
        Option<String>
    )| {
        let (from, to) = (cell("fill_tiles", [x0, y0])?, cell("fill_tiles", [x1, y1])?);
        context(lua, |c| {
            if let Some(id) = from_number(&c.world, id)
                && let Some(map) = c.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut())
                && map.paint_area(from, to, tile.as_deref())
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
    call!(
        lua,
        engine,
        "cell_middle",
        |lua, (id, x, y): (f64, f64, f64)| {
            let at = cell("cell_middle", [x, y])?;
            context(lua, |c| {
                let id = from_number(&c.world, id)?;
                let map = c.world.get(id)?.tiles.as_deref()?;
                let seen = c.world.world_transform(id)?;
                let size = map.cell.map(|n| n as f32 / c.per_unit);
                let [mx, my] = crate::tiles::cell_middle(&seen, size, at);
                Some((f64::from(mx), f64::from(my)))
            })
            .map(|middle| match middle {
                Some((x, y)) => (Some(x), Some(y)),
                None => (None, None),
            })
        }
    );
    call!(lua, engine, "cell_size", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let map = c.world.get(id)?.tiles.as_deref()?;
            let [w, h] = map.cell.map(|n| f64::from(n as f32 / c.per_unit));
            Some((w, h))
        })
        .map(|size| match size {
            Some((w, h)) => (Some(w), Some(h)),
            None => (None, None),
        })
    });
    call!(lua, engine, "painted_cells", |lua, id: f64| {
        let found = context(lua, |c| {
            let id = from_number(&c.world, id)
                .ok_or_else(|| "That entity isn't there any more.".to_string())?;
            let entity = c
                .world
                .get(id)
                .ok_or_else(|| "That entity isn't there any more.".to_string())?;
            let map = entity.tiles.as_deref().ok_or_else(|| {
                format!(
                    "{} has no tile map, so entity.paintedCells() means nothing for it: tile maps are entities of their own, made by dragging one from the Library into the level.",
                    entity.name
                )
            })?;
            if map.len() > MOST_LISTED {
                return Err(format!(
                    "{} has {} painted cells, more than paintedCells() lists ({MOST_LISTED}): ask about cells one at a time with tileAt.",
                    entity.name,
                    map.len()
                ));
            }
            let mut cells: Vec<(i32, i32)> = map.cells().map(|(at, _)| at).collect();
            cells.sort_by_key(|(x, y)| (*y, *x));
            Ok(cells)
        })?;
        Ok(match found {
            Ok(cells) => (
                Some(cells.iter().map(|(x, _)| f64::from(*x)).collect::<Vec<_>>()),
                Some(cells.iter().map(|(_, y)| f64::from(*y)).collect::<Vec<_>>()),
                None,
            ),
            Err(why) => (None, None, Some(why)),
        })
    });
    Ok(())
}
