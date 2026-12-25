//! The player's settings, kept between runs (Milestone 3.11): their
//! language, how fast words type out, and how loud the game is. Kept in
//! `settings.toml` in the game's saves folder (in memory when it has
//! none), read as the game starts and written whenever one changes.
//!
//! Game code reads and sets them through `Settings` (`volume`,
//! `setVolume`, `setMusicVolume`, `textSpeed` and the rest); the language is
//! `Language.use`'s, kept here too.

use super::context::context;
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            text_speed: 1.0,
            volume: 1.0,
            music_volume: 1.0,
            sounds_volume: 1.0,
            shaking: true,
            flashes: true,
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
        for volume in [
            &mut read.volume,
            &mut read.music_volume,
            &mut read.sounds_volume,
        ] {
            *volume = loudness(f64::from(*volume));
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
pub(super) const LIBRARY: &str = "-- The player's settings, kept between runs.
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
    -- How fast words type out: 1 as made.
    method float textSpeed() { return 1; }
    -- Sets how fast words type out: 1 as made.
    method setTextSpeed(float speed) { }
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
			textSpeed = function(_)
				return engine.text_speed()
			end,
			setTextSpeed = function(_, speed)
				engine.set_text_speed(tonumber(speed) or 1)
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
    Ok(())
}
