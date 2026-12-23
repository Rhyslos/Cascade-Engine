//! Sound in game code: the state `SoundFile` (the project's sound files, by
//! name) and the single module `Sound`, which asks for sounds and music.
//! The engine plays nothing itself: what game code asks for this tick is
//! taken by the editor ([`super::Bridge::take_sounds`]) and played there,
//! so a game runs the same with no sound card, or none at all.

use super::context::{context, real};
use super::library::options;
use cas::mlua::{self, Lua};

/// What game code asked of sound, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundAsk {
    /// A sound, by its name in `SoundFile`, played once `volume` loud (1 as
    /// the file is), placed in the world at `at` or heard the same
    /// everywhere.
    Play {
        /// The sound's name.
        sound: String,
        /// How loud.
        volume: f32,
        /// Where in the world, if placed.
        at: Option<[f32; 2]>,
    },
    /// Music, by its name, looping `volume` loud: what plays gives way.
    Music {
        /// The music's name.
        sound: String,
        /// How loud.
        volume: f32,
    },
    /// The music's volume.
    MusicVolume(f32),
    /// The music stops.
    StopMusic,
}

/// The option standing in when the game has no sounds.
const NO_SOUNDS: &str = "NoSoundsYet";

/// Its state and module in game code's library: `sounds` are the
/// project's sound files' names.
pub(super) fn library(sounds: &[String]) -> String {
    format!(
        "-- The game's sounds, as named in the Library.
export state SoundFile = [{}];

-- Sounds and music: played once, placed in the world, or looping as music.
export single module Sound {{
    -- Plays a sound once, the same everywhere. Volume 1 as the file is, up to 2.
    method play(SoundFile sound, float volume: 1) {{ }}
    -- Plays a sound once at a place in the world.
    method playAt(SoundFile sound, Vector2 at, float volume: 1) {{ }}
    -- Loops a sound as the game's music, fading in.
    method playMusic(SoundFile music, float volume: 1) {{ }}
    -- Sets how loud the music is.
    method setMusicVolume(float volume) {{ }}
    -- Ends the music.
    method stopMusic() {{ }}
}}
",
        options(sounds, NO_SOUNDS)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local SOUNDS = "sounds, like `SoundFile.Shot`"

local function loudness(volume, tool: string)
	if volume == nil then
		return 1
	end
	if volume < 0 then
		V.stop(tool .. " was given a volume of " .. tostring(volume) .. ": 0 is silent, 1 as the file is, 2 twice as loud.")
	end
	return volume
end

return {
	hosted = {
		Sound = {
			play = function(_, sound, volume)
				engine.play_sound(named(sound, "Sound.play( … )", SOUNDS), loudness(volume, "Sound.play( … )"))
			end,
			playAt = function(_, sound, at, volume)
				local tool = "Sound.playAt( … )"
				if at == nil then
					V.stop(tool .. " was given nothing for where: give it a place, like `entity.position`.")
				end
				engine.play_sound(named(sound, tool, SOUNDS), loudness(volume, tool), at.x, at.y)
			end,
			playMusic = function(_, music, volume)
				engine.play_music(named(music, "Sound.playMusic( … )", SOUNDS), loudness(volume, "Sound.playMusic( … )"))
			end,
			setMusicVolume = function(_, volume)
				engine.set_music_volume(loudness(volume, "Sound.setMusicVolume( … )"))
			end,
			stopMusic = function(_)
				engine.stop_music()
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "play_sound", |lua,
                                      (sound, volume, x, y): (
        String,
        f64,
        Option<f64>,
        Option<f64>
    )| {
        let [volume] = real("Sound.play", [volume])?;
        let at = match (x, y) {
            (Some(x), Some(y)) => {
                let [x, y] = real("Sound.playAt", [x, y])?;
                Some([x as f32, y as f32])
            }
            _ => None,
        };
        context(lua, |c| {
            c.sounds.push(SoundAsk::Play {
                sound,
                volume: volume as f32 * c.settings.volume,
                at,
            });
        })
    });
    call!(lua, engine, "play_music", |lua,
                                      (sound, volume): (
        String,
        f64
    )| {
        let [volume] = real("Sound.playMusic", [volume])?;
        context(lua, |c| {
            c.music_volume = volume as f32;
            c.sounds.push(SoundAsk::Music {
                sound,
                volume: volume as f32 * c.settings.volume,
            });
        })
    });
    call!(lua, engine, "set_music_volume", |lua, volume: f64| {
        let [volume] = real("Sound.setMusicVolume", [volume])?;
        context(lua, |c| {
            c.music_volume = volume as f32;
            c.sounds
                .push(SoundAsk::MusicVolume(volume as f32 * c.settings.volume));
        })
    });
    call!(lua, engine, "stop_music", |lua, (): ()| {
        context(lua, |c| c.sounds.push(SoundAsk::StopMusic))
    });
    Ok(())
}
