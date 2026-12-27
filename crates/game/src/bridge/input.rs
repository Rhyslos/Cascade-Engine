//! Input actions: held, pressed, released, an axis's two numbers, and a
//! direction from four actions (`Input.vector`). In
//! game code, `Input`, and the game's actions as the state `Action`; and the
//! mouse on game things: an entity's `PointerEntered`, `Clicked` and the
//! rest, told at the start of a tick after the zones' events.

use super::context::{Carried, Context, Told, context, real, wide};
use super::library::options;
use cas::mlua::{self, Lua};

/// An option standing in for the game's actions when it has none Cas can
/// use, so `Action` and `Input` are always there to import.
const NO_ACTIONS: &str = "NoActionsYet";

/// The longest a rumble game code asks for lasts, in seconds.
const LONGEST_RUMBLE: f64 = 60.0;
/// The most rumbles at once: past it, the oldest ends.
const MOST_RUMBLES: usize = 16;

/// The gamepad's rumbling, from game code and moments.
#[derive(Debug, Clone, Default)]
pub(super) struct Rumbles {
    /// Game code's: the tick each started on, how many it lasts, and how
    /// strong it is.
    asked: Vec<(u64, u64, f32)>,
    /// That of the moments playing, this tick.
    pub(super) of_moments: f32,
}

impl Rumbles {
    fn add(&mut self, strength: f32, ticks: u64, tick: u64) {
        self.asked.retain(|(from, ticks, _)| from + ticks > tick);
        if strength > 0.0 && ticks > 0 {
            if self.asked.len() >= MOST_RUMBLES {
                self.asked.remove(0);
            }
            self.asked.push((tick, ticks, strength.min(1.0)));
        }
    }

    /// How strong it all is on `tick`, 0 to 1.
    pub(super) fn now(&self, tick: u64) -> f32 {
        let asked = self.asked.iter().map(|(from, ticks, strength)| {
            let left = 1.0 - tick.saturating_sub(*from) as f32 / *ticks as f32;
            strength * left.max(0.0).powi(2)
        });
        (asked.sum::<f32>() + self.of_moments).clamp(0.0, 1.0)
    }
}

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
    -- Whether the mouse is on a screen's button, panel or pop-up, not on the world.
    method bool isOnScreen() {{ return false; }}
    -- Rumbles the gamepad, from 0 to 1, dying away over the seconds.
    method rumble(float strength, float seconds) {{ }}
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
			isOnScreen = function(_)
				return engine.on_screen()
			end,
			rumble = function(_, strength, seconds)
				engine.rumble(tonumber(strength) or 0, tonumber(seconds) or 0)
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
            (wide(x), wide(y))
        })
    });
    call!(lua, engine, "on_screen", |lua, (): ()| {
        context(lua, |c| c.frame.on_screen)
    });
    call!(
        lua,
        engine,
        "rumble",
        |lua, (strength, seconds): (f64, f64)| {
            let [strength, seconds] = real("rumble", [strength, seconds])?;
            context(lua, |c| {
                let ticks = seconds.clamp(0.0, LONGEST_RUMBLE) * f64::from(c.ticks_per_second);
                let tick = c.tick;
                c.rumbles.add(strength as f32, ticks.round() as u64, tick);
            })
        }
    );
    call!(lua, engine, "axis", |lua, action: String| {
        context(lua, |c| {
            let [x, y] = c.frame.get(&action).axis;
            (wide(x), wide(y))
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

/// A pixel of a 3D game's picture, half as high as 1: what it measures doesn't
/// change how far a drag is.
const PIXEL3: f32 = 1.0 / 270.0;

impl Context {
    /// What the mouse did to game things since the last tick, added to
    /// the events told this tick (after the zones'). The mouse on a
    /// screen's part points at nothing in the world.
    pub(super) fn point(&mut self) {
        let at = self.frame.pointer;
        let in_3d = self.world.camera3().is_some();
        let over = match at {
            Some(at) if !self.frame.on_screen && in_3d => self.world.pointed3(at).map(|hit| hit.id),
            Some(at) if !self.frame.on_screen => self.world.pointed_at(at, self.per_unit),
            _ => None,
        };
        let pixel = if in_3d {
            PIXEL3
        } else {
            1.0 / self.per_unit.max(1.0)
        };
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
