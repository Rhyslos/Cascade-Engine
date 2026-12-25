//! The player's settings, kept between runs: their
//! language, how fast words type out, and how loud the game is. Kept in
//! `settings.toml` in the game's saves folder (in memory when it has
//! none), read as the game starts and written whenever one changes.
//!
//! Game code reads and sets them through `Settings` (`volume`,
//! `setVolume`, `setMusicVolume`, `textSpeed` and the rest); the language is
//! `Language.use`'s, kept here too.

use super::context::context;
use crate::screens::SIZES;
use cas::mlua::{self, Lua};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The file the settings are kept in, in the saves folder.
pub(super) const FILE: &str = "settings.toml";
/// The biggest file read.
const MAX_BYTES: u64 = 64 * 1024;
/// How fast words can type out, as a share of their own speed.
pub(super) const TEXT_SPEED: (f32, f32) = (0.25, 10.0);

/// The player's settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    /// Their language, by its code: empty for the game's main one.
    pub(super) language: String,
    /// How fast words type out: 1 as made, 2 twice as fast.
    pub(super) text_speed: f32,
    /// How big words on screens are: 1 as made.
    pub(super) text_size: f32,
    /// How big whole screens are: 1 as made.
    pub(super) screen_size: f32,
    /// How loud everything is, 0 to 1.
    pub(super) volume: f32,
    /// How loud its music is under that, 0 to 1.
    pub(super) music_volume: f32,
    /// How loud its sounds are under that, 0 to 1.
    pub(super) sounds_volume: f32,
    /// Whether the picture shakes.
    pub(super) shaking: bool,
    /// Whether the whole picture flashes.
    pub(super) flashes: bool,
    /// Whether the gamepad rumbles.
    pub(super) rumble: bool,
    /// How they want the game's window and graphics.
    pub(super) window: Window,
}

/// How a player wants the game's window and graphics: what they haven't
/// chosen is the game's own.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    /// Whether it fills the screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_screen: Option<bool>,
    /// Whether frames wait for the screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertical_sync: Option<bool>,
    /// The most frames a second: 0 for no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most_frames: Option<u32>,
    /// What draws it, by its option's name ([`MODES`]): empty for whatever
    /// works best.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub graphics: String,
}

/// The options of `GraphicsMode`: the first is whatever works best.
pub const MODES: [&str; 5] = [
    "Automatic",
    "DirectX12",
    "Vulkan",
    "OpenGL",
    "Compatibility",
];

/// How the player of the game whose saves folder is `folder` wants its
/// window, before the game is there to ask.
pub fn window_kept(folder: &Path) -> Window {
    Settings::load(folder).window
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            text_speed: 1.0,
            text_size: 1.0,
            screen_size: 1.0,
            volume: 1.0,
            music_volume: 1.0,
            sounds_volume: 1.0,
            shaking: true,
            flashes: true,
            rumble: true,
            window: Window::default(),
        }
    }
}

impl Settings {
    /// Read from `text`, numbers out of range brought in; the settings as
    /// made when it can't be read.
    pub(super) fn read(text: &str) -> Self {
        let mut read: Self = toml::from_str(text).unwrap_or_default();
        read.text_speed = if read.text_speed.is_finite() {
            read.text_speed.clamp(TEXT_SPEED.0, TEXT_SPEED.1)
        } else {
            1.0
        };
        for wanted in [&mut read.text_size, &mut read.screen_size] {
            *wanted = size(f64::from(*wanted));
        }
        for volume in [
            &mut read.volume,
            &mut read.music_volume,
            &mut read.sounds_volume,
        ] {
            *volume = loudness(f64::from(*volume));
        }
        if !MODES.contains(&read.window.graphics.as_str()) {
            read.window.graphics.clear();
        }
        read.language = read.language.chars().take(35).collect();
        read
    }

    /// Read from the saves folder `folder`: as made when it isn't there.
    pub(super) fn load(folder: &Path) -> Self {
        let path = folder.join(FILE);
        match std::fs::metadata(&path) {
            Ok(meta) if meta.len() <= MAX_BYTES => std::fs::read_to_string(&path)
                .map(|t| Self::read(&t))
                .unwrap_or_default(),
            _ => Self::default(),
        }
    }

    /// Written to the saves folder `folder`, made if it isn't there.
    pub(super) fn save(&self, folder: &Path) -> std::io::Result<()> {
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        crate::files::write_whole(&folder.join(FILE), text)
    }
}

/// A volume brought within 0 to 1: nonsense is as loud as it's made.
fn loudness(volume: f64) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0) as f32
    } else {
        1.0
    }
}

/// A size brought within [`SIZES`]: nonsense is as made.
fn size(size: f64) -> f32 {
    if size.is_finite() {
        (size as f32).clamp(SIZES.0, SIZES.1)
    } else {
        1.0
    }
}

impl super::context::Context {
    /// Notes the settings changed: they're written as the tick ends, once
    /// however many times they changed (a volume slider dragged).
    pub(super) fn keep_settings(&mut self) {
        self.settings_changed = true;
    }

    /// Sets one of the volumes, `which`.
    fn keep_volume(&mut self, which: fn(&mut Settings) -> &mut f32, volume: f64) {
        let kept = which(&mut self.settings);
        let volume = loudness(volume);
        if *kept != volume {
            *kept = volume;
            self.keep_settings();
        }
    }

    /// Sets one of the sizes, `which`.
    fn keep_size(&mut self, which: fn(&mut Settings) -> &mut f32, wanted: f64) {
        let kept = which(&mut self.settings);
        let wanted = size(wanted);
        if *kept != wanted {
            *kept = wanted;
            self.keep_settings();
        }
    }

    /// Changes how the player wants the window.
    pub(super) fn keep_window(&mut self, change: impl FnOnce(&mut Window)) {
        let was = self.settings.window.clone();
        change(&mut self.settings.window);
        if self.settings.window != was {
            self.keep_settings();
        }
    }

    /// Turns one of the switches, `which`, on or off.
    fn keep_switch(&mut self, which: fn(&mut Settings) -> &mut bool, on: bool) {
        let kept = which(&mut self.settings);
        if *kept != on {
            *kept = on;
            self.keep_settings();
        }
    }

    /// Writes the settings to the saves folder, when the game has one.
    pub(super) fn write_settings(&self) {
        if let Some(folder) = &self.saves {
            // A setting that can't be kept is still used for this run.
            let _ = self.settings.save(folder);
        }
    }
}

/// Its module in game code's library.
pub(super) const LIBRARY: &str = "-- What a game can draw with. Automatic finds what works best.
export state GraphicsMode = [Automatic, DirectX12, Vulkan, OpenGL, Compatibility];

-- The player's settings, kept between runs.
export single module Settings {
    -- How loud the game is, from 0 to 1.
    method float volume() { return 1; }
    -- Sets how loud the game is, from 0 to 1.
    method setVolume(float loudness) { }
    -- How loud its music is, from 0 to 1.
    method float musicVolume() { return 1; }
    -- Sets how loud its music is, from 0 to 1.
    method setMusicVolume(float loudness) { }
    -- How loud its sounds are, from 0 to 1.
    method float soundsVolume() { return 1; }
    -- Sets how loud its sounds are, from 0 to 1.
    method setSoundsVolume(float loudness) { }
    -- Whether the picture shakes: some people can't play with it.
    method bool shaking() { return true; }
    -- Sets whether the picture shakes, for the whole game.
    method setShaking(bool on) { }
    -- Whether the whole picture flashes: some people can't play with it.
    method bool flashes() { return true; }
    -- Sets whether the whole picture flashes, for the whole game.
    method setFlashes(bool on) { }
    -- Whether the gamepad rumbles.
    method bool rumble() { return true; }
    -- Sets whether the gamepad rumbles, for the whole game.
    method setRumble(bool on) { }
    -- How fast words type out: 1 as made.
    method float textSpeed() { return 1; }
    -- Sets how fast words type out: 1 as made.
    method setTextSpeed(float speed) { }
    -- How big words on screens are: 1 as made.
    method float textSize() { return 1; }
    -- Sets how big words on screens are: 1 as made. Each screen says how
    -- small and big its own can be.
    method setTextSize(float size) { }
    -- How big whole screens are: 1 as made.
    method float screenSize() { return 1; }
    -- Sets how big whole screens are: 1 as made. Each screen says how small
    -- and big it can be.
    method setScreenSize(float size) { }
    -- Whether the game fills the screen.
    method bool fullScreen() { return false; }
    -- Sets whether the game fills the screen, when it's in a window of its own.
    method setFullScreen(bool on) { }
    -- Whether frames wait for the screen, so they never tear.
    method bool verticalSync() { return true; }
    -- Sets whether frames wait for the screen.
    method setVerticalSync(bool on) { }
    -- The most frames a second: 0 for no limit.
    method int mostFrames() { return 0; }
    -- Sets the most frames a second: 0 for no limit.
    method setMostFrames(int frames) { }
    -- What the player chose for the game to draw with.
    method GraphicsMode graphicsMode() { return GraphicsMode.Automatic; }
    -- Sets what the game draws with, from the next time it starts.
    method setGraphicsMode(GraphicsMode mode) { }
}
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...

return {
	hosted = {
		Settings = {
			volume = function(_)
				return engine.volume()
			end,
			setVolume = function(_, volume)
				engine.set_volume(tonumber(volume) or 1)
			end,
			musicVolume = function(_)
				return engine.music_volume()
			end,
			setMusicVolume = function(_, volume)
				engine.set_the_music_volume(tonumber(volume) or 1)
			end,
			soundsVolume = function(_)
				return engine.sounds_volume()
			end,
			setSoundsVolume = function(_, volume)
				engine.set_sounds_volume(tonumber(volume) or 1)
			end,
			shaking = function(_)
				return engine.shaking()
			end,
			setShaking = function(_, on)
				engine.set_shaking(on == true)
			end,
			flashes = function(_)
				return engine.flashes()
			end,
			setFlashes = function(_, on)
				engine.set_flashes(on == true)
			end,
			rumble = function(_)
				return engine.rumbles()
			end,
			setRumble = function(_, on)
				engine.set_rumbles(on == true)
			end,
			textSpeed = function(_)
				return engine.text_speed()
			end,
			setTextSpeed = function(_, speed)
				engine.set_text_speed(tonumber(speed) or 1)
			end,
			textSize = function(_)
				return engine.words_size()
			end,
			setTextSize = function(_, size)
				engine.set_words_size(tonumber(size) or 1)
			end,
			screenSize = function(_)
				return engine.screen_size()
			end,
			setScreenSize = function(_, size)
				engine.set_screen_size(tonumber(size) or 1)
			end,
			fullScreen = function(_)
				return engine.full_screen()
			end,
			setFullScreen = function(_, on)
				engine.set_full_screen(on == true)
			end,
			verticalSync = function(_)
				return engine.vertical_sync()
			end,
			setVerticalSync = function(_, on)
				engine.set_vertical_sync(on == true)
			end,
			mostFrames = function(_)
				return engine.most_frames()
			end,
			setMostFrames = function(_, frames)
				engine.set_most_frames(tonumber(frames) or 0)
			end,
			graphicsMode = function(_)
				return E.option("GraphicsMode", engine.graphics_mode())
			end,
			setGraphicsMode = function(_, mode)
				engine.set_graphics_mode(E.named(mode, "Settings.setGraphicsMode( … )", "ways to draw, like `GraphicsMode.Vulkan`"))
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "volume", |lua, (): ()| {
        context(lua, |c| f64::from(c.settings.volume))
    });
    call!(lua, engine, "music_volume", |lua, (): ()| {
        context(lua, |c| f64::from(c.settings.music_volume))
    });
    call!(lua, engine, "sounds_volume", |lua, (): ()| {
        context(lua, |c| f64::from(c.settings.sounds_volume))
    });
    call!(lua, engine, "set_volume", |lua, volume: f64| {
        context(lua, |c| c.keep_volume(|s| &mut s.volume, volume))
    });
    call!(lua, engine, "set_the_music_volume", |lua, volume: f64| {
        context(lua, |c| c.keep_volume(|s| &mut s.music_volume, volume))
    });
    call!(lua, engine, "set_sounds_volume", |lua, volume: f64| {
        context(lua, |c| c.keep_volume(|s| &mut s.sounds_volume, volume))
    });
    call!(lua, engine, "shaking", |lua, (): ()| {
        context(lua, |c| c.settings.shaking)
    });
    call!(lua, engine, "flashes", |lua, (): ()| {
        context(lua, |c| c.settings.flashes)
    });
    call!(lua, engine, "rumbles", |lua, (): ()| {
        context(lua, |c| c.settings.rumble)
    });
    call!(lua, engine, "set_rumbles", |lua, on: bool| {
        context(lua, |c| c.keep_switch(|s| &mut s.rumble, on))
    });
    call!(lua, engine, "set_shaking", |lua, on: bool| {
        context(lua, |c| c.keep_switch(|s| &mut s.shaking, on))
    });
    call!(lua, engine, "set_flashes", |lua, on: bool| {
        context(lua, |c| c.keep_switch(|s| &mut s.flashes, on))
    });
    call!(lua, engine, "text_speed", |lua, (): ()| {
        context(lua, |c| f64::from(c.settings.text_speed))
    });
    call!(lua, engine, "set_text_speed", |lua, speed: f64| {
        context(lua, |c| {
            let speed = if speed.is_finite() {
                (speed as f32).clamp(TEXT_SPEED.0, TEXT_SPEED.1)
            } else {
                1.0
            };
            if speed != c.settings.text_speed {
                c.settings.text_speed = speed;
                c.keep_settings();
            }
        })
    });
    call!(lua, engine, "words_size", |lua, (): ()| {
        context(lua, |c| f64::from(c.settings.text_size))
    });
    call!(lua, engine, "set_words_size", |lua, size: f64| {
        context(lua, |c| c.keep_size(|s| &mut s.text_size, size))
    });
    call!(lua, engine, "screen_size", |lua, (): ()| {
        context(lua, |c| f64::from(c.settings.screen_size))
    });
    call!(lua, engine, "set_screen_size", |lua, size: f64| {
        context(lua, |c| c.keep_size(|s| &mut s.screen_size, size))
    });
    call!(lua, engine, "full_screen", |lua, (): ()| {
        context(lua, |c| {
            let own = c.window_own.full_screen;
            c.settings.window.full_screen.or(own).unwrap_or(false)
        })
    });
    call!(lua, engine, "set_full_screen", |lua, on: bool| {
        context(lua, |c| c.keep_window(|w| w.full_screen = Some(on)))
    });
    call!(lua, engine, "vertical_sync", |lua, (): ()| {
        context(lua, |c| {
            let own = c.window_own.vertical_sync;
            c.settings.window.vertical_sync.or(own).unwrap_or(true)
        })
    });
    call!(lua, engine, "set_vertical_sync", |lua, on: bool| {
        context(lua, |c| c.keep_window(|w| w.vertical_sync = Some(on)))
    });
    call!(lua, engine, "most_frames", |lua, (): ()| {
        context(lua, |c| {
            let own = c.window_own.most_frames;
            c.settings.window.most_frames.or(own).unwrap_or(0)
        })
    });
    call!(lua, engine, "set_most_frames", |lua, frames: f64| {
        let frames = if frames.is_finite() {
            frames.clamp(0.0, 1000.0) as u32
        } else {
            0
        };
        context(lua, |c| c.keep_window(|w| w.most_frames = Some(frames)))
    });
    call!(lua, engine, "graphics_mode", |lua, (): ()| {
        context(lua, |c| match c.settings.window.graphics.as_str() {
            "" => MODES[0].to_string(),
            mode => mode.to_string(),
        })
    });
    call!(lua, engine, "set_graphics_mode", |lua, mode: String| {
        let mode = if mode == MODES[0] {
            String::new()
        } else {
            mode
        };
        context(lua, |c| c.keep_window(|w| w.graphics = mode))
    });
    Ok(())
}
