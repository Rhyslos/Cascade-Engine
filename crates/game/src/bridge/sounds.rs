//! Sound in game code: the state `SoundFile` (the project's sound files, by
//! name) and the single module `Sound`, which asks for sounds and music.
//! The engine plays nothing itself: what game code asks for this tick is
//! taken by the editor ([`super::Bridge::take_sounds`]) and played there,
//! so a game runs the same with no sound card, or none at all.

use super::context::{change_entity, context, on_entity, real};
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
    /// Every one playing of a sound, by its name, fades out over so many
    /// seconds.
    Stop {
        /// The sound's name.
        sound: String,
        /// How long it takes.
        fade: f32,
    },
    /// Music, by its name, looping `volume` loud: what plays gives way over
    /// `fade` seconds.
    Music {
        /// The music's name.
        sound: String,
        /// How loud.
        volume: f32,
        /// How long the two take to change places.
        fade: f32,
    },
    /// The music's volume.
    MusicVolume(f32),
    /// The music fades out over so many seconds.
    StopMusic(f32),
}

/// Its field in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- Whether the sound placed on it plays.
        bool soundOn: true;
";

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
    -- Stops a sound wherever it's playing, over so many seconds: one that goes on until it's
    -- stopped, or a long one. Not one placed on an entity: that's its soundOn.
    method stopSound(SoundFile sound, float fade: 0) {{ }}
    -- Loops a sound as the game's music: the music before it fades out as it fades in,
    -- over so many seconds.
    method playMusic(SoundFile music, float volume: 1, float fade: 0.5) {{ }}
    -- Sets how loud the music is.
    method setMusicVolume(float volume) {{ }}
    -- Fades the music out, over so many seconds.
    method stopMusic(float fade: 0.5) {{ }}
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

local function fading(seconds, tool: string, made: number?)
	if seconds == nil then
		return made or 0.5
	end
	if seconds < 0 then
		V.stop(tool .. " was given a fade of " .. tostring(seconds) .. " seconds: 0 changes at once, 2 takes two seconds.")
	end
	return seconds
end

local function placed(id, had)
	if not had and engine.exists(id) then
		V.stop(
			"entity.soundOn is for an entity with a Sound, and "
				.. (engine.name(id) or "This entity")
				.. " has none: give it one in Properties, with + Component › Sound."
		)
	end
end

return {
	get = {
		soundOn = function(id)
			local on = engine.sound_on(id)
			placed(id, on ~= nil)
			return on == true
		end,
	},
	set = {
		soundOn = function(id, on)
			placed(id, engine.set_sound_on(id, on == true))
		end,
	},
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
			stopSound = function(_, sound, fade)
				local tool = "Sound.stopSound( … )"
				engine.stop_sound(named(sound, tool, SOUNDS), fading(fade, tool, 0))
			end,
			playMusic = function(_, music, volume, fade)
				local tool = "Sound.playMusic( … )"
				engine.play_music(named(music, tool, SOUNDS), loudness(volume, tool), fading(fade, tool))
			end,
			setMusicVolume = function(_, volume)
				engine.set_music_volume(loudness(volume, "Sound.setMusicVolume( … )"))
			end,
			stopMusic = function(_, fade)
				engine.stop_music(fading(fade, "Sound.stopMusic( … )"))
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "sound_on", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.sound.as_ref().map(|s| s.on))?.flatten())
    });
    call!(lua, engine, "set_sound_on", |lua, (id, on): (f64, bool)| {
        let mut had = false;
        change_entity(lua, id, |e| {
            if let Some(sound) = e.sound.as_deref_mut() {
                had = true;
                sound.on = on;
            }
        })?;
        Ok(had)
    });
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
                volume: volume as f32,
                at,
            });
        })
    });
    call!(
        lua,
        engine,
        "stop_sound",
        |lua, (sound, fade): (String, f64)| {
            let [fade] = real("Sound.stopSound", [fade])?;
            let fade = fade as f32;
            context(lua, |c| c.sounds.push(SoundAsk::Stop { sound, fade }))
        }
    );
    call!(lua, engine, "play_music", |lua,
                                      (sound, volume, fade): (
        String,
        f64,
        f64
    )| {
        let [volume, fade] = real("Sound.playMusic", [volume, fade])?;
        context(lua, |c| {
            c.sounds.push(SoundAsk::Music {
                sound,
                volume: volume as f32,
                fade: fade as f32,
            });
        })
    });
    call!(lua, engine, "set_music_volume", |lua, volume: f64| {
        let [volume] = real("Sound.setMusicVolume", [volume])?;
        context(lua, |c| {
            c.sounds.push(SoundAsk::MusicVolume(volume as f32));
        })
    });
    call!(lua, engine, "stop_music", |lua, fade: f64| {
        let [fade] = real("Sound.stopMusic", [fade])?;
        context(lua, |c| c.sounds.push(SoundAsk::StopMusic(fade as f32)))
    });
    Ok(())
}
