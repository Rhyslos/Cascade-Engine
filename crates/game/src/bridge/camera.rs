//! Cameras: shaking, panning and zooming what's seen, flashing it, fading
//! it out and in, slowing the game for a moment, and hearing a camera come
//! into another camera area. In game code, the module `Camera`,
//! `World.slow`, `World.freeze` and a level change that fades, and the
//! camera's event `CameraAreaChanged(Entity area)`.

use super::context::{Carried, Context, Told, context, from_number, real, wide};
use cas::mlua::{self, Lua};

/// The longest a pan, zoom, fade, flash or slow moment may take, in seconds.
const LONGEST: f64 = 600.0;

/// Why the game is held while a level change fades.
const FADING: &str = "Going to another level";

/// What's laid over the game's picture, and how fast the game runs.
#[derive(Debug, Clone, Default)]
pub(super) struct Laid {
    fade: Option<Fade>,
    flash: Option<Flash>,
    pub(super) slow: Option<Slow>,
    /// How much longer nothing moves, in the player's seconds: slow motion
    /// waits behind it.
    frozen: f64,
    /// The moments' own flash, over the level, and fade, over everything.
    pub(super) of_moments: [Option<[f32; 4]>; 2],
    /// The level to go to once it's faded out, and over how many seconds
    /// the next one fades in.
    then_level: Option<(String, f32)>,
}

/// The picture fading to a colour, or back from it: `from` and `to` are how
/// much of it is covered.
#[derive(Debug, Clone, Copy)]
struct Fade {
    colour: [f32; 3],
    from: f32,
    to: f32,
    gone: f32,
    seconds: f32,
}

impl Fade {
    fn covers(&self) -> f32 {
        if self.gone >= self.seconds {
            return self.to;
        }
        self.from + (self.to - self.from) * self.gone / self.seconds
    }
}

/// A colour over the picture, dying away.
#[derive(Debug, Clone, Copy)]
struct Flash {
    colour: [f32; 4],
    gone: f32,
    seconds: f32,
}

/// The game running at a share of its speed for some of the player's
/// seconds.
#[derive(Debug, Clone, Copy)]
pub(super) struct Slow {
    speed: f64,
    left: f64,
}

impl Slow {
    /// At `speed` of the game's own for `seconds` of the player's.
    pub(super) fn new(speed: f32, seconds: f32) -> Self {
        Self {
            speed: f64::from(speed),
            left: f64::from(seconds),
        }
    }
}

impl Laid {
    /// How much of the picture a fade covers now.
    fn covered(&self) -> f32 {
        self.fade.map_or(0.0, |f| f.covers())
    }

    /// Fades the picture to `colour`, or back from it, from how covered it
    /// is now.
    pub(super) fn fade(&mut self, to: f32, seconds: f32, colour: Option<[f32; 3]>) {
        let was = self.fade.map_or([0.0; 3], |f| f.colour);
        self.fade = Some(Fade {
            colour: colour.unwrap_or(was),
            from: self.covered(),
            to,
            gone: 0.0,
            seconds,
        });
    }

    /// The colour over the level, under its screens, and how solid.
    pub(super) fn flashing(&self) -> Option<[f32; 4]> {
        let Some(flash) = self.flash else {
            return self.of_moments[0];
        };
        let [r, g, b, a] = flash.colour;
        Some([r, g, b, a * (1.0 - flash.gone / flash.seconds)])
    }

    /// The colour over everything, screens and all, and how solid.
    pub(super) fn faded(&self) -> Option<[f32; 4]> {
        let Some(fade) = self.fade else {
            return self.of_moments[1];
        };
        let [r, g, b] = fade.colour;
        Some([r, g, b, fade.covers()])
    }

    /// Whether a level change is fading out.
    pub(super) fn leaving(&self) -> bool {
        self.then_level.is_some()
    }

    /// How fast the game runs now: 1 as usual, 0 frozen.
    pub(super) fn speed(&self) -> f64 {
        if self.frozen > 0.0 {
            return 0.0;
        }
        self.slow.map_or(1.0, |s| s.speed)
    }

    /// Holds everything still for `seconds` of the player's.
    pub(super) fn freeze(&mut self, seconds: f64) {
        self.frozen = self.frozen.max(seconds);
    }

    /// `seconds` of the player's time have gone by.
    pub(super) fn time_passed(&mut self, seconds: f64) {
        let still = self.frozen.min(seconds);
        self.frozen -= still;
        let seconds = seconds - still;
        if let Some(slow) = &mut self.slow {
            slow.left -= seconds;
            if slow.left <= 0.0 {
                self.slow = None;
            }
        }
    }
}

/// Its module in game code's library.
pub(super) const LIBRARY: &str = "-- The game's camera: what it looks through.
export single module Camera {
    -- Shakes the camera by up to this many units, dying away over the seconds.
    method shake(float intensity, float seconds, Entity camera: nothing) { }
    -- Slides what's seen to a place over the seconds, and stays there.
    method pan(Vector2 to, float seconds) { }
    -- Slides back to what the camera follows.
    method panBack(float seconds) { }
    -- Zooms over the seconds, and stays there: 2 is twice as close, 1 as made.
    method zoom(float times, float seconds) { }
    -- Whether a pan or a zoom is still on its way.
    method bool isMoving() { return false; }
    -- The middle of what's seen.
    method Vector2 position() { return [0, 0]; }
    -- Lays a colour over the level, dying away over the seconds: white, unless told.
    method flash(float seconds, Colour colour: nothing) { }
    -- Fades everything to a colour, and stays there: black, unless told.
    method fadeOut(float seconds, Colour colour: nothing) { }
    -- Fades back in.
    method fadeIn(float seconds) { }
}
";

/// Its side of game code's library in Luau: `Camera.shake(intensity,
/// seconds, camera)` shakes the active camera, or the one given, by up to
/// `intensity` units, dying away over `seconds`.
pub(super) const LUAU: &str = r#"
local V, E = ...

local NONE = "found no camera: make one with Create › Camera and tick Active on its card."

-- How long, as given: 0 or more.
local function long(seconds, tool: string, example: string)
	if seconds == nil then
		V.stop(`{tool} was given nothing for how long: give it seconds, like \`{example}\`.`)
	end
	return seconds
end

return {
	hosted = {
		Camera = {
			pan = function(_, to, seconds)
				local example = "Camera.pan(entity.position, 1)"
				if to == nil then
					V.stop("Camera.pan( … ) was given nothing for where: give it a place, like `" .. example .. "`.")
				end
				if not engine.pan(to.x, to.y, long(seconds, "Camera.pan( … )", example)) then
					V.stop("Camera.pan( … ) " .. NONE)
				end
			end,
			panBack = function(_, seconds)
				if not engine.pan_back(long(seconds, "Camera.panBack( … )", "Camera.panBack(1)")) then
					V.stop("Camera.panBack( … ) " .. NONE)
				end
			end,
			zoom = function(_, times, seconds)
				local example = "Camera.zoom(2, 0.5)"
				if times == nil or times <= 0 then
					V.stop("Camera.zoom( … ) needs how many times as close, above 0: 2 is twice as close, 0.5 shows twice as much, like `" .. example .. "`.")
				end
				engine.zoom(times, long(seconds, "Camera.zoom( … )", example))
			end,
			isMoving = function(_)
				return engine.camera_moving()
			end,
			position = function(_)
				local x, y = engine.camera_at()
				if x == nil then
					V.stop("Camera.position() " .. NONE)
				end
				return V.vector2(x, y)
			end,
			flash = function(_, seconds, colour)
				long(seconds, "Camera.flash( … )", "Camera.flash(0.2)")
				if colour == nil then
					engine.flash_view(seconds, 1, 1, 1, 1)
				else
					engine.flash_view(seconds, colour.r, colour.g, colour.b, colour.a)
				end
			end,
			fadeOut = function(_, seconds, colour)
				long(seconds, "Camera.fadeOut( … )", "Camera.fadeOut(0.5)")
				if colour == nil then
					engine.fade_out(seconds, 0, 0, 0)
				else
					engine.fade_out(seconds, colour.r, colour.g, colour.b)
				end
			end,
			fadeIn = function(_, seconds)
				engine.fade_in(long(seconds, "Camera.fadeIn( … )", "Camera.fadeIn(0.5)"))
			end,
			shake = function(_, intensity, seconds, camera)
				if intensity == nil or seconds == nil then
					V.stop("Camera.shake( … ) was given nothing: give it how strong and for how long, like `Camera.shake(0.3, 0.5)`.")
				end
				if not engine.shake(intensity, seconds, if camera == nil then nil else E.ids[camera]) then
					V.stop(
						"Camera.shake( … ) found no camera to shake: make one with Create › Camera and tick Active on its card, or give it a camera entity."
					)
				end
			end,
		},
	},
}
"#;

/// Its events in game code's `Entity`, sent by a camera.
pub(super) const ENTITY_EVENTS: &str =
    "    -- Sent by a camera as it comes into another camera area.
    event CameraAreaChanged(Entity area);
";

impl Context {
    /// Moves what's laid over the picture on by a tick, and goes to the
    /// level waiting for it once it's faded out.
    pub(super) fn lay_over(&mut self) {
        let delta = self.delta() as f32;
        if let Some(flash) = &mut self.laid.flash {
            flash.gone += delta;
            if flash.gone >= flash.seconds {
                self.laid.flash = None;
            }
        }
        if let Some(fade) = &mut self.laid.fade {
            fade.gone += delta;
            if fade.gone < fade.seconds {
                return;
            }
            if fade.to <= 0.0 {
                self.laid.fade = None;
            }
        }
        if let Some((level, seconds)) = self.laid.then_level.take() {
            self.level_wanted = Some(level);
            self.holds.remove(FADING);
            self.laid.fade(0.0, seconds, None);
        }
    }

    /// Goes to `level`: at once, or fading out and in over `seconds` each,
    /// the game held still as it fades out.
    pub(super) fn change_level(&mut self, level: String, seconds: f32) {
        if seconds > 0.0 {
            // Asked again while it fades: only the level changes.
            if self.laid.then_level.is_none() {
                self.laid.fade(1.0, seconds, Some([0.0; 3]));
            }
            self.laid.then_level = Some((level, seconds));
            self.holds.insert(FADING.to_string());
            self.world.held = true;
        } else {
            self.level_wanted = Some(level);
        }
    }

    /// Forgets a level change still fading out: another level or a saved
    /// game came first.
    pub(super) fn forget_level_change(&mut self) {
        if self.laid.then_level.take().is_some() {
            self.holds.remove(FADING);
            self.laid.fade = None;
        }
    }
    /// Tells each camera that came into another camera area since the last
    /// tick (cameras move after game code), carrying the area.
    pub(super) fn rooms(&mut self) {
        for (camera, area) in self.world.take_area_changes() {
            self.told.push((
                camera,
                Told {
                    event: "CameraAreaChanged",
                    carries: Carried::Entity(area),
                },
            ));
        }
    }
}

/// How long something takes, in seconds: a real number from 0 to
/// [`LONGEST`].
fn length(call: &str, seconds: f64) -> mlua::Result<f32> {
    let [seconds] = real(call, [seconds])?;
    Ok(seconds.clamp(0.0, LONGEST) as f32)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Shakes a camera (the active one, for nothing) by up to `intensity`
    // units, dying away over `seconds`: whether there was one to shake.
    call!(lua, engine, "shake", |lua,
                                 (intensity, seconds, camera): (
        f64,
        f64,
        Option<f64>
    )| {
        let [intensity, seconds] = real("shake", [intensity, seconds])?;
        context(lua, |c| {
            let camera = camera.and_then(|n| from_number(&c.world, n));
            let ticks = (seconds.max(0.0) * f64::from(c.ticks_per_second)).round() as u64;
            let tick = c.tick;
            // Asked all the same, so one with no camera is still said.
            let intensity = if c.settings.shaking { intensity } else { 0.0 };
            c.world.shake(camera, intensity as f32, ticks, tick)
        })
    });
    // Pans what's seen to a place, or back: whether there was a camera.
    call!(
        lua,
        engine,
        "pan",
        |lua, (x, y, seconds): (f64, f64, f64)| {
            let [x, y] = real("Camera.pan", [x, y])?;
            let seconds = length("Camera.pan", seconds)?;
            context(lua, |c| c.world.pan(Some([x as f32, y as f32]), seconds))
        }
    );
    call!(lua, engine, "pan_back", |lua, seconds: f64| {
        let seconds = length("Camera.panBack", seconds)?;
        context(lua, |c| c.world.pan(None, seconds))
    });
    call!(lua, engine, "zoom", |lua, (times, seconds): (f64, f64)| {
        let [times] = real("Camera.zoom", [times])?;
        let seconds = length("Camera.zoom", seconds)?;
        context(lua, |c| c.world.zoom_to(times as f32, seconds))
    });
    call!(lua, engine, "camera_moving", |lua, (): ()| {
        context(lua, |c| c.world.camera_sliding())
    });
    call!(lua, engine, "camera_at", |lua, (): ()| {
        context(lua, |c| match c.world.panned() {
            Some([x, y]) => (Some(wide(x)), Some(wide(y))),
            None => (None, None),
        })
    });
    call!(lua, engine, "flash_view", |lua,
                                      (seconds, r, g, b, a): (
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        let colour = real("Camera.flash", [r, g, b, a])?.map(|v| v.clamp(0.0, 1.0) as f32);
        let seconds = length("Camera.flash", seconds)?;
        context(lua, |c| {
            let shown = seconds > 0.0 && c.settings.flashes;
            c.laid.flash = shown.then_some(Flash {
                colour,
                gone: 0.0,
                seconds,
            });
        })
    });
    call!(lua, engine, "fade_out", |lua,
                                    (seconds, r, g, b): (
        f64,
        f64,
        f64,
        f64
    )| {
        let colour = real("Camera.fadeOut", [r, g, b])?.map(|v| v.clamp(0.0, 1.0) as f32);
        let seconds = length("Camera.fadeOut", seconds)?;
        context(lua, |c| c.laid.fade(1.0, seconds, Some(colour)))
    });
    call!(lua, engine, "fade_in", |lua, seconds: f64| {
        let seconds = length("Camera.fadeIn", seconds)?;
        context(lua, |c| c.laid.fade(0.0, seconds, None))
    });
    call!(lua, engine, "slow", |lua, (speed, seconds): (f64, f64)| {
        let [speed] = real("World.slow", [speed])?;
        let left = f64::from(length("World.slow", seconds)?);
        context(lua, |c| {
            if speed <= 0.0 && left > 0.0 {
                c.laid.freeze(left);
                return;
            }
            c.laid.frozen = 0.0;
            c.laid.slow = (left > 0.0).then_some(Slow {
                speed: speed.clamp(0.0, 1.0),
                left,
            });
        })
    });
    Ok(())
}
