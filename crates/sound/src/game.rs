//! The game's sounds on the device: one-shots, sounds placed in the world
//! (quieter the further they are from the listener, and to the left or
//! right), and one music track that loops. They play on a track of their
//! own, paused with the game and faded out on Stop; the Library's preview
//! never touches it.

use crate::SoundDevice;
use crate::device::{LaterStream, Manager, Preview, memory_sound};
use crate::read::{Clip, Samples};
use kira::sound::streaming::StreamingSoundData;
use kira::track::{TrackBuilder, TrackHandle};
use kira::{Decibels, Panning, Tween};
use std::time::Duration;

/// The most game sounds playing at once: past it, a new one isn't
/// started, so a game making a sound every tick can't pile up thousands.
pub const MAX_PLAYING: usize = 64;

/// The loudest a sound may be made: twice as loud as its file.
pub const LOUDEST: f32 = 2.0;

/// How long pausing and carrying on take, so they never click.
const PAUSE_FADE: Duration = Duration::from_millis(30);
/// How long Stop takes to fade the game's sounds out.
const STOP_FADE: Duration = Duration::from_millis(60);
/// How long changing the volume of the music playing takes.
const VOLUME_FADE: Duration = Duration::from_millis(500);
/// The longest one piece of music takes to give way to the next, in seconds.
pub const LONGEST_FADE: f32 = 60.0;

/// A fade of `seconds`, brought within reason.
fn fade_of(seconds: f32) -> Duration {
    // Never quite at once, so it never clicks.
    let seconds = if seconds.is_finite() { seconds } else { 0.5 };
    Duration::from_secs_f32(seconds.clamp(PAUSE_FADE.as_secs_f32(), LONGEST_FADE))
}

/// A volume as game code gives it (1 as the file is, 0 silent, up to
/// [`LOUDEST`]) in decibels. Nonsense is as the file is.
pub fn decibels(volume: f32) -> Decibels {
    if !volume.is_finite() {
        return Decibels::IDENTITY;
    }
    let volume = volume.clamp(0.0, LOUDEST);
    if volume <= 0.001 {
        return Decibels::SILENCE;
    }
    Decibels(20.0 * volume.log10())
}

/// How a sound placed at `at` is heard from `listener`, both in the
/// world: its volume (1 at the listener, fading evenly to nothing at
/// `reach` units away) and how far to the left (-1) or right (1). None
/// past its reach: too far to hear, so it isn't started.
pub fn placed(at: [f32; 2], listener: [f32; 2], reach: f32) -> Option<(f32, f32)> {
    if !reach.is_finite() || reach <= 0.0 || !at.iter().chain(&listener).all(|v| v.is_finite()) {
        return None;
    }
    let [dx, dy] = [at[0] - listener[0], at[1] - listener[1]];
    let distance = (dx * dx + dy * dy).sqrt();
    if distance >= reach {
        return None;
    }
    let volume = 1.0 - distance / reach;
    // Fully to one side only at half its reach, so a sound just off
    // centre is still heard from both.
    let pan = (dx / (reach / 2.0)).clamp(-1.0, 1.0);
    Some((volume, pan))
}

/// The game's track and what's playing on it.
pub(crate) struct GameTracks {
    track: TrackHandle,
    playing: Vec<Preview>,
    /// The music playing, by its file's key, with its sound.
    music: Option<(String, Preview)>,
    /// Why sounds streamed from their files couldn't be played, since the
    /// app last asked.
    failed: Vec<String>,
    paused: bool,
}

impl GameTracks {
    /// The game's track on a new manager, or none if Kira has no room (it
    /// always does on a fresh one).
    pub(crate) fn new(manager: &mut Manager) -> Option<Self> {
        let track = match manager {
            Manager::Card(m) => m.add_sub_track(TrackBuilder::new()).ok()?,
            Manager::Test(m) => m.add_sub_track(TrackBuilder::new()).ok()?,
        };
        Some(Self {
            track,
            playing: Vec::new(),
            music: None,
            failed: Vec::new(),
            paused: false,
        })
    }

    fn tidy(&mut self) {
        for playing in self
            .playing
            .iter_mut()
            .chain(self.music.as_mut().map(|(_, m)| m))
        {
            if let Some(why) = playing.pop_error() {
                self.failed.push(why.to_string());
            }
        }
        self.playing
            .retain(|p| p.state() != kira::sound::PlaybackState::Stopped);
    }

    /// Starts `clip` on the game's track, `volume` loud, at `pan`, looping
    /// or not.
    fn start(
        &mut self,
        clip: &Clip,
        volume: f32,
        pan: f32,
        looping: bool,
    ) -> Result<Preview, String> {
        let volume = decibels(volume);
        let pan = Panning(if pan.is_finite() {
            pan.clamp(-1.0, 1.0)
        } else {
            0.0
        });
        Ok(match &clip.samples {
            Samples::Memory(frames) => {
                let mut data = memory_sound(clip.info, frames.clone())
                    .volume(volume)
                    .panning(pan);
                if looping {
                    data = data.loop_region(..);
                }
                Preview::Memory(
                    self.track
                        .play(data)
                        .map_err(|e| format!("couldn't play it ({e})"))?,
                )
            }
            Samples::Streamed(path) => {
                let mut data = StreamingSoundData::from_decoder(LaterStream::new(path, clip.info))
                    .volume(volume)
                    .panning(pan);
                if looping {
                    data = data.loop_region(..);
                }
                Preview::Stream(
                    self.track
                        .play(data)
                        .map_err(|e| format!("couldn't play it ({e})"))?,
                )
            }
        })
    }
}

impl SoundDevice {
    /// Plays `clip` once for the game, `volume` loud (1 as the file is)
    /// and `pan` to the left (-1) or right (1). Silent devices do nothing;
    /// past [`MAX_PLAYING`] sounds at once, a plain reason. A long sound's
    /// file is opened as it starts, away from the frame: one that can't be
    /// is said by [`Self::take_game_sound_failures`].
    pub fn play_sound(&mut self, clip: &Clip, volume: f32, pan: f32) -> Result<(), String> {
        let Some(game) = self.game.as_mut() else {
            return Ok(());
        };
        game.tidy();
        if game.playing.len() >= MAX_PLAYING {
            return Err(format!("more than {MAX_PLAYING} sounds at once"));
        }
        let sound = game.start(clip, volume, pan, false)?;
        game.playing.push(sound);
        Ok(())
    }

    /// Plays `clip` (its file's key `key`) as the game's music, looping,
    /// `volume` loud: the music playing fades out as it fades in, over
    /// `seconds`. The same music again carries on, at the new volume.
    pub fn play_music(
        &mut self,
        key: &str,
        clip: &Clip,
        volume: f32,
        seconds: f32,
    ) -> Result<(), String> {
        let Some(game) = self.game.as_mut() else {
            return Ok(());
        };
        if let Some((now, sound)) = game.music.as_mut()
            && now == key
        {
            sound.set_volume(decibels(volume), VOLUME_FADE);
            return Ok(());
        }
        let mut sound = game.start(clip, 0.0, 0.0, true)?;
        sound.fade_in(decibels(volume), fade_of(seconds));
        if let Some((_, mut old)) = game.music.replace((key.to_string(), sound)) {
            old.fade_out(fade_of(seconds));
        }
        Ok(())
    }

    /// Makes the music `volume` loud, if any plays.
    pub fn set_music_volume(&mut self, volume: f32) {
        if let Some((_, sound)) = self.game.as_mut().and_then(|g| g.music.as_mut()) {
            sound.set_volume(decibels(volume), PAUSE_FADE);
        }
    }

    /// Fades the music out over `seconds`.
    pub fn stop_music(&mut self, seconds: f32) {
        if let Some((_, mut sound)) = self.game.as_mut().and_then(|g| g.music.take()) {
            sound.fade_out(fade_of(seconds));
        }
    }

    /// The music playing, by its file's key.
    pub fn music(&self) -> Option<&str> {
        self.game
            .as_ref()?
            .music
            .as_ref()
            .map(|(key, _)| key.as_str())
    }

    /// Pauses the game's sounds and music (the game paused), or carries
    /// them on.
    pub fn pause_game_sounds(&mut self, paused: bool) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if game.paused == paused {
            return;
        }
        game.paused = paused;
        let fade = Tween {
            duration: PAUSE_FADE,
            ..Tween::default()
        };
        if paused {
            game.track.pause(fade);
        } else {
            game.track.resume(fade);
        }
    }

    /// Fades every game sound and the music out (Stop), and carries on
    /// unpaused for the next play.
    pub fn stop_game_sounds(&mut self) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        for sound in game
            .playing
            .iter_mut()
            .chain(game.music.as_mut().map(|(_, m)| m))
        {
            sound.stop_over(STOP_FADE);
        }
        game.playing.clear();
        game.music = None;
        if game.paused {
            game.paused = false;
            game.track.resume(Tween::default());
        }
    }

    /// Why game sounds streamed from their files couldn't be played, since
    /// last asked.
    pub fn take_game_sound_failures(&mut self) -> Vec<String> {
        self.game.as_mut().map_or_else(Vec::new, |g| {
            g.tidy();
            std::mem::take(&mut g.failed)
        })
    }

    /// How many one-shot game sounds are playing (tests).
    pub fn game_sounds_playing(&mut self) -> usize {
        self.game.as_mut().map_or(0, |g| {
            g.tidy();
            g.playing.len()
        })
    }
}
