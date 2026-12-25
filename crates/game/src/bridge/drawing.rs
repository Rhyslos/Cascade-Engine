//! Draw order in game code: the state `DrawLayer` (the project's draw
//! layers, as named in Project settings › Draw layers), and an entity's
//! `drawLayer` (`nothing` for its parent's, or the default), `drawOrder`
//! (a higher one in front on its layer) and `sortPoint` (how far above its
//! feet it's sorted by, on a layer sorted by where things stand). See
//! `crate::drawing`.

use super::context::{change_entity, on_entity, real, wide};
use super::library::options;
use crate::drawing::{Draw, MOST_SORT_POINT, ORDERS};
use cas::mlua::{self, Lua};

/// An option standing in when the game has no draw layer Cas can use.
const NO_LAYERS: &str = "NoDrawLayersYet";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- Its draw layer, or nothing for its parent's.
        DrawLayer drawLayer: nothing;
        -- Its order in its draw layer: higher is in front.
        int drawOrder: 0;
        -- Where it's sorted from, up or down from its place, in units.
        float sortPoint: 0;
";

/// Its state in game code's library.
pub(super) fn library(layers: &[String]) -> String {
    format!(
        "-- The game's draw layers, back to front, as named in Project settings › Draw layers.
export state DrawLayer = [{}];
",
        options(layers, NO_LAYERS)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local option = E.option

return {
	get = {
		drawLayer = function(id)
			return option("DrawLayer", engine.draw_layer(id))
		end,
		drawOrder = function(id)
			return engine.draw_order(id)
		end,
		sortPoint = function(id)
			return engine.sort_point(id)
		end,
	},
	set = {
		-- `nothing` is its parent's layer, or the default.
		drawLayer = function(id, value)
			engine.set_draw_layer(id, if value == nil then nil else V.option_path(value))
		end,
		drawOrder = function(id, value)
			engine.set_draw_order(id, value or 0)
		end,
		sortPoint = function(id, value)
			engine.set_sort_point(id, value or 0)
		end,
	},
}
"#;

/// Changes `entity`'s draw settings with `with`, keeping none when they're
/// all as an entity without any has them.
fn change_draw(entity: &mut crate::world::Entity, with: impl FnOnce(&mut Draw)) {
    let mut draw = entity.draw.as_deref().cloned().unwrap_or_default();
    with(&mut draw);
    entity.draw = (!draw.is_plain()).then(|| Box::new(draw));
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "draw_layer", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.draw.as_deref().and_then(|d| d.layer.clone()))?.flatten())
    });
    call!(lua, engine, "set_draw_layer", |lua,
                                          (id, layer): (
        f64,
        Option<String>
    )| {
        // A layer only Cas's own option path names: the last word.
        let layer = layer.map(|path| path.rsplit('.').next().unwrap_or(&path).to_string());
        change_entity(lua, id, |e| change_draw(e, |d| d.layer = layer))
    });
    call!(lua, engine, "draw_order", |lua, id: f64| {
        on_entity(lua, id, |e| e.draw.as_deref().map_or(0, |d| d.order))
    });
    call!(
        lua,
        engine,
        "set_draw_order",
        |lua, (id, order): (f64, f64)| {
            let [order] = real("entity.drawOrder", [order])?;
            let order = order
                .round()
                .clamp(f64::from(*ORDERS.start()), f64::from(*ORDERS.end()))
                as i32;
            change_entity(lua, id, |e| change_draw(e, |d| d.order = order))
        }
    );
    call!(lua, engine, "sort_point", |lua, id: f64| {
        on_entity(lua, id, |e| {
            e.draw.as_deref().map_or(0.0, |d| wide(d.sort_point))
        })
    });
    call!(
        lua,
        engine,
        "set_sort_point",
        |lua, (id, point): (f64, f64)| {
            let [point] = real("entity.sortPoint", [point])?;
            let point = (point as f32).clamp(-MOST_SORT_POINT, MOST_SORT_POINT);
            change_entity(lua, id, |e| change_draw(e, |d| d.sort_point = point))
        }
    );
    Ok(())
}
