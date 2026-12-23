//! The player's settings, kept between runs (Milestone 3.11): their
//! language, how fast words type out, and how loud the game is. Kept in
//! `settings.toml` in the game's saves folder (in memory when it has
//! none), read as the game starts and written whenever one changes.
//!
//! Game code reads and sets them through `Settings` (`volume`,
//! `setVolume`, `textSpeed`, `setTextSpeed`); the language is
//! `Language.use`'s, kept here too.

use super::context::context;
use super::sounds::SoundAsk;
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            text_speed: 1.0,
            volume: 1.0,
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
        read.volume = if read.volume.is_finite() {
            read.volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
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

impl super::context::Context {
    /// Notes the settings changed: they're written as the tick ends, once
    /// however many times they changed (a volume slider dragged).
    pub(super) fn keep_settings(&mut self) {
        self.settings_changed = true;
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
    call!(lua, engine, "set_volume", |lua, volume: f64| {
        context(lua, |c| {
            let volume = if volume.is_finite() {
                volume.clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            if volume != c.settings.volume {
                c.settings.volume = volume;
                // The music playing follows at once.
                c.sounds
                    .push(SoundAsk::MusicVolume(c.music_volume * volume));
                c.keep_settings();
            }
        })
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
