//! Input actions: held, pressed, released, an axis's two numbers, and a
//! direction from four actions (`Input.vector`). In
//! game code, `Input`, and the game's actions as the state `Action`; and the
//! mouse on game things: an entity's `PointerEntered`, `Clicked` and the
//! rest, told at the start of a tick after the zones' events.

use super::context::{Carried, Context, Told, context};
use super::library::options;
use cas::mlua::{self, Lua};

/// An option standing in for the game's actions when it has none Cas can
/// use, so `Action` and `Input` are always there to import.
const NO_ACTIONS: &str = "NoActionsYet";

/// Its state and module in game code's library.
pub(super) fn library(actions: &[String]) -> String {
    format!(
        "-- The game's actions, as named in the editor.
export state Action = [{}];

-- What the player presses, pushes and points at.
export single module Input {{
    -- Whether the action starts on this very tick: a jump.
    method bool isPressed(Action action) {{ return false; }}
    -- Whether the action is held down now.
    method bool isHeld(Action action) {{ return false; }}
    -- Whether the action is let go on this very tick.
    method bool isReleased(Action action) {{ return false; }}
    -- Which way the action is pushed, each part from -1 to 1.
    method Vector2 axis(Action action) {{ return [0, 0]; }}
    -- A direction from four actions, never longer than 1.
    method Vector2 vector(Action left, Action right, Action up, Action down) {{ return [0, 0]; }}
    -- Where the mouse points, in the world.
    method Vector2 pointer() {{ return [0, 0]; }}
}}
",
        options(actions, NO_ACTIONS)
    )
}

/// Its side of game code's library in Luau: `Input`'s methods reading the
/// game's actions.
pub(super) const LUAU: &str = r#"
local _, E = ...
local named = E.named
local LIKE = "actions, like `Action.Jump`"

return {
	hosted = {
		Input = {
			isPressed = function(_, action)
				return engine.pressed(named(action, "Input.isPressed( … )", LIKE))
			end,
			isHeld = function(_, action)
				return engine.held(named(action, "Input.isHeld( … )", LIKE))
			end,
			isReleased = function(_, action)
				return engine.released(named(action, "Input.isReleased( … )", LIKE))
			end,
			axis = function(_, action)
				local x, y = engine.axis(named(action, "Input.axis( … )", LIKE))
				return E.v2(x, y)
			end,
			vector = function(_, left, right, up, down)
				-- How far each action is pushed: an axis by its length,
				-- a button all the way while held.
				local function push(action)
					local name = named(action, "Input.vector( … )", LIKE)
					local x, y = engine.axis(name)
					local length = math.sqrt(x * x + y * y)
					if length > 0 then
						return math.min(length, 1)
					end
					return engine.held(name) and 1 or 0
				end
				local x = push(right) - push(left)
				local y = push(up) - push(down)
				-- Never faster on a slant; a stick's small tilt kept.
				local length = math.sqrt(x * x + y * y)
				if length > 1 then
					x, y = x / length, y / length
				end
				return E.v2(x, y)
			end,
			pointer = function(_)
				local x, y = engine.pointer()
				return E.v2(x, y)
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Input actions.
    call!(lua, engine, "held", |lua, action: String| {
        context(lua, |c| c.frame.get(&action).held)
    });
    call!(lua, engine, "pressed", |lua, action: String| {
        context(lua, |c| c.frame.get(&action).pressed)
    });
    call!(lua, engine, "released", |lua, action: String| {
        context(lua, |c| c.frame.get(&action).released)
    });
    call!(lua, engine, "pointer", |lua, (): ()| {
        context(lua, |c| {
            let [x, y] = c.frame.pointer.unwrap_or([0.0, 0.0]);
            (f64::from(x), f64::from(y))
        })
    });
    call!(lua, engine, "axis", |lua, action: String| {
        context(lua, |c| {
            let [x, y] = c.frame.get(&action).axis;
            (f64::from(x), f64::from(y))
        })
    });
    Ok(())
}

/// Its events in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent as the mouse comes onto it.
    event PointerEntered();
    -- Sent as the mouse goes off it.
    event PointerLeft();
    -- Sent as it's clicked.
    event Clicked();
    -- Sent as it starts being dragged with the mouse.
    event DragStarted();
    -- Sent as the mouse lets go of it after a drag.
    event DragEnded();
";

impl Context {
    /// What the mouse did to game things since the last tick, added to
    /// the events told this tick (after the zones'). The mouse on a
    /// screen's part points at nothing in the world.
    pub(super) fn point(&mut self) {
        let at = self.frame.pointer;
        let over = match at {
            Some(at) if !self.frame.on_screen => self.world.pointed_at(at, self.per_unit),
            _ => None,
        };
        let pixel = 1.0 / self.per_unit.max(1.0);
        let button = self.frame.button;
        for (id, event) in self.pointing.step(at, over, button, pixel) {
            if self.world.get(id).is_some() {
                self.told.push((
                    id,
                    Told {
                        event: event.name(),
                        carries: Carried::Nothing,
                    },
                ));
            }
        }
    }
}
