//! The game's sounds on the device: sounds played once or over and over,
//! sounds placed in the world (quieter the further they are from the
//! listener, and to the left or right), and one piece of music. They play
//! in two groups, **Sounds** and **Music**, each as loud as the player has
//! it, on a track of the game's own, paused with the game and faded out on
//! Stop; the Library's preview never touches it.
//!
//! At most [`MAX_PLAYING`] sounds play at once: a louder one takes the
//! place of the quietest.

use crate::SoundDevice;
use crate::device::{LaterStream, Manager, Preview, memory_sound};
use crate::read::{Clip, Samples};
use kira::effect::compressor::CompressorBuilder;
use kira::effect::{Effect, EffectBuilder};
use kira::sound::streaming::StreamingSoundData;
use kira::sound::{PlaybackPosition, Region};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{Decibels, Panning, PlaybackRate, Tween};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The most game sounds playing at once: past it, a new one takes the place
/// of the quietest, so a game making a sound every tick can't pile up
/// thousands.
pub const MAX_PLAYING: usize = 64;

/// The loudest a sound may be made: twice as loud as its file.
pub const LOUDEST: f32 = 2.0;

/// The quietest a sound is started at: under it, nobody would hear it.
pub const QUIETEST: f32 = 0.004;

/// How long pausing and carrying on take, so they never click.
const PAUSE_FADE: Duration = Duration::from_millis(30);
/// How long Stop takes to fade the game's sounds out.
const STOP_FADE: Duration = Duration::from_millis(60);
/// How long a sound that gives way takes to fade out.
const GIVE_WAY_FADE: Duration = Duration::from_millis(20);
/// How long changing the volume of the music playing takes.
const VOLUME_FADE: Duration = Duration::from_millis(500);
/// How long a sound takes to follow a change to where it's heard from.
const FOLLOW_FADE: Duration = Duration::from_millis(50);
/// The longest one piece of music takes to give way to the next, in seconds.
pub const LONGEST_FADE: f32 = 60.0;
/// Room on a group's track: its sounds, and those still fading out.
const ROOM: usize = MAX_PLAYING * 4;
/// How loud all sounds together may get before they're held back, in
/// decibels, and how firmly: a crowd of them never crackles.
const HELD_BACK: (f64, f64) = (-3.0, 6.0);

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

/// How a sound is played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct How {
    /// How loud: 1 as the file is.
    pub volume: f32,
    /// To the left (-1) or right (1).
    pub pan: f32,
    /// How fast, and so how high: 1 as the file is, 2 an octave up.
    pub rate: f64,
    /// The part of the file that plays, in seconds: all of it for none.
    pub part: Option<(f64, f64)>,
    /// Where it goes over and over, in seconds of the file, once it gets
    /// there: none for once through.
    pub over: Option<(f64, f64)>,
    /// How many of the same sound may play at once: none for no limit of
    /// its own.
    pub limit: Option<Limit>,
    /// Where in the file it begins, in seconds: none for the start of the
    /// part that plays.
    pub begins: Option<f64>,
    /// Whether it follows the player's Music volume, not Sounds.
    pub music: bool,
}

/// How many of one sound play at once: past it, its quietest gives way, the
/// oldest first among those as loud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// Which sound it is.
    pub of: u64,
    /// The most of it at once.
    pub most: usize,
}

impl Default for How {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            rate: 1.0,
            part: None,
            over: None,
            limit: None,
            begins: None,
            music: false,
        }
    }
}

impl How {
    /// The whole of `clip`, over and over.
    pub fn over_and_over(clip: &Clip) -> Self {
        Self {
            over: Some((0.0, clip.info.seconds())),
            ..Self::default()
        }
    }

    /// The frames of `clip` that play, those that go over and over and the
    /// one it begins at, the last two counted from the first that plays.
    fn frames(&self, clip: &Clip) -> ((u64, u64), Option<(usize, usize)>, usize) {
        let rate = f64::from(clip.info.sample_rate);
        let all = clip.info.frames;
        // Nonsense counts as nought.
        let frame = |seconds: f64| ((seconds * rate).round().max(0.0) as u64).min(all);
        let part = self
            .part
            .map(|(from, to)| (frame(from), frame(to)))
            .filter(|(from, to)| to > from)
            .unwrap_or((0, all));
        let over = self.over.and_then(|(from, to)| {
            let from = frame(from).clamp(part.0, part.1) - part.0;
            let to = frame(to).clamp(part.0, part.1) - part.0;
            (to > from).then_some((from as usize, to as usize))
        });
        let begins = self
            .begins
            .map_or(0, |at| frame(at).clamp(part.0, part.1 - 1) - part.0);
        (part, over, begins as usize)
    }
}

/// A sound that was started, to change or stop it later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Started(u64);

/// Why a sound wasn't started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOut {
    /// It's too quiet to be heard.
    Quiet,
    /// [`MAX_PLAYING`] louder sounds were playing, or the most of this one.
    TooMany,
    /// The same sound started a moment ago.
    TooSoon,
    /// There's no sound card.
    Silent,
    /// It couldn't be played, and why.
    Trouble(String),
}

/// The volumes the player sets, each 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volumes {
    /// Everything the game plays.
    pub everything: f32,
    /// Its music.
    pub music: f32,
    /// Its sounds.
    pub sounds: f32,
    /// How loud the music is for now under all that: quieter while someone
    /// talks.
    pub music_now: f32,
}

impl Default for Volumes {
    fn default() -> Self {
        Self {
            everything: 1.0,
            music: 1.0,
            sounds: 1.0,
            music_now: 1.0,
        }
    }
}

/// Plays both sides the same while its switch is on.
struct Mono(Arc<AtomicBool>);

impl EffectBuilder for Mono {
    type Handle = ();

    fn build(self) -> (Box<dyn Effect>, ()) {
        (Box::new(self), ())
    }
}

impl Effect for Mono {
    fn process(&mut self, input: &mut [kira::Frame], _: f64, _: &kira::info::Info<'_>) {
        if self.0.load(Ordering::Relaxed) {
            for frame in input {
                *frame = kira::Frame::from_mono((frame.left + frame.right) * 0.5);
            }
        }
    }
}

/// A sound playing.
struct Voice {
    id: Started,
    sound: Preview,
    /// How loud it's heard, to find the quietest.
    loud: f32,
    pan: f32,
    /// Which sound it is, for its own limit.
    of: Option<u64>,
    /// Whether it goes over and over.
    goes_on: bool,
}

/// The game's track and what's playing on it.
pub(crate) struct GameTracks {
    track: TrackHandle,
    sounds: TrackHandle,
    songs: TrackHandle,
    playing: Vec<Voice>,
    last_id: u64,
    /// The music playing, by its file's key, with its sound.
    music: Option<(String, Preview)>,
    /// How loud it was last asked to be: asked the same again, its fade goes
    /// on.
    music_loud: f32,
    /// Why sounds streamed from their files couldn't be played, since the
    /// app last asked.
    failed: Vec<String>,
    volumes: Volumes,
    /// Whether both sides play the same, read as each block is mixed.
    mono: Arc<AtomicBool>,
    paused: bool,
    /// Whether the music waits, the sounds going on.
    music_waits: bool,
}

/// Starts `clip` on `track` as `how` says.
pub(crate) fn start(track: &mut TrackHandle, clip: &Clip, how: &How) -> Result<Preview, String> {
    let volume = decibels(how.volume);
    let pan = Panning(if how.pan.is_finite() {
        how.pan.clamp(-1.0, 1.0)
    } else {
        0.0
    });
    let rate = PlaybackRate(if how.rate.is_finite() {
        how.rate.clamp(0.1, 8.0)
    } else {
        1.0
    });
    let (part, over, begins) = how.frames(clip);
    let begins = PlaybackPosition::Samples(begins);
    let over = over.map(|(from, to)| Region {
        start: PlaybackPosition::Samples(from),
        end: kira::sound::EndPosition::Custom(PlaybackPosition::Samples(to)),
    });
    let trouble = |e: &dyn std::fmt::Display| format!("couldn't play it ({e})");
    Ok(match &clip.samples {
        Samples::Memory(frames) => {
            let mut data = memory_sound(clip.info, frames.clone())
                .volume(volume)
                .panning(pan)
                .playback_rate(rate)
                .start_position(begins)
                .loop_region(over);
            data.slice = Some((part.0 as usize, part.1 as usize));
            Preview::Memory(track.play(data).map_err(|e| trouble(&e))?)
        }
        Samples::Streamed(path) => {
            let data = StreamingSoundData::from_decoder(LaterStream::new(path, clip.info, part))
                .volume(volume)
                .panning(pan)
                .playback_rate(rate)
                .start_position(begins)
                .loop_region(over);
            Preview::Stream(track.play(data).map_err(|e| trouble(&e))?)
        }
    })
}

impl GameTracks {
    /// The game's tracks on a new manager, or none if Kira has no room (it
    /// always does on a fresh one).
    pub(crate) fn new(manager: &mut Manager) -> Option<Self> {
        let mono = Arc::new(AtomicBool::new(false));
        let whole = TrackBuilder::new().with_effect(Mono(mono.clone()));
        let mut track = match manager {
            Manager::Card(m) => m.add_sub_track(whole).ok()?,
            Manager::Test(m) => m.add_sub_track(whole).ok()?,
        };
        let held_back = CompressorBuilder::new()
            .threshold(HELD_BACK.0)
            .ratio(HELD_BACK.1)
            .attack_duration(Duration::from_millis(2))
            .release_duration(Duration::from_millis(120));
        let sounds = track
            .add_sub_track(
                TrackBuilder::new()
                    .sound_capacity(ROOM)
                    .with_effect(held_back),
            )
            .ok()?;
        let songs = track
            .add_sub_track(TrackBuilder::new().sound_capacity(ROOM))
            .ok()?;
        Some(Self {
            track,
            sounds,
            songs,
            playing: Vec::with_capacity(MAX_PLAYING),
            last_id: 0,
            music: None,
            music_loud: 0.0,
            failed: Vec::new(),
            volumes: Volumes::default(),
            mono,
            paused: false,
            music_waits: false,
        })
    }

    fn tidy(&mut self) {
        let failed = &mut self.failed;
        self.playing.retain_mut(|voice| {
            if let Some(why) = voice.sound.pop_error() {
                failed.push(why.to_string());
            }
            voice.sound.state() != kira::sound::PlaybackState::Stopped
        });
        if let Some(why) = self.music.as_mut().and_then(|(_, m)| m.pop_error()) {
            failed.push(why.to_string());
        }
    }

    /// Makes room for a sound played as `how`: true once there is, the
    /// quietest having given way if it had to.
    fn make_room(&mut self, how: &How) -> bool {
        let loud = how.volume;
        if let Some(limit) = how.limit
            && self
                .playing
                .iter()
                .filter(|v| v.of == Some(limit.of))
                .count()
                >= limit.most.max(1)
        {
            self.tidy();
            let mut own = self
                .playing
                .iter()
                .enumerate()
                .filter(|(_, v)| v.of == Some(limit.of));
            if own.clone().count() >= limit.most.max(1) {
                // The first of the quietest is the oldest of them.
                let first = own.next();
                let quietest = first.map(|first| {
                    own.fold(first, |least, one| {
                        let quieter = one.1.loud < least.1.loud
                            || (one.1.loud == least.1.loud && one.1.id.0 < least.1.id.0);
                        if quieter { one } else { least }
                    })
                });
                match quietest.map(|(at, v)| (at, v.loud)) {
                    Some((at, quiet)) if quiet <= loud => self.give_way(at),
                    _ => return false,
                }
            }
        }
        if self.playing.len() < MAX_PLAYING {
            return true;
        }
        self.tidy();
        if self.playing.len() < MAX_PLAYING {
            return true;
        }
        let quietest = self
            .playing
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.loud.total_cmp(&b.loud))
            .map(|(at, voice)| (at, voice.loud));
        match quietest {
            Some((at, quiet)) if quiet < loud => {
                self.give_way(at);
                true
            }
            _ => false,
        }
    }

    /// Fades the voice at `at` out quickly, for another.
    fn give_way(&mut self, at: usize) {
        let mut voice = self.playing.swap_remove(at);
        voice.sound.stop_over(GIVE_WAY_FADE);
    }
}

impl SoundDevice {
    /// Plays `clip` for the game as `how` says, giving back what to change
    /// or stop it by, or why it was left out. A long sound's file is opened
    /// as it starts, away from the frame: one that can't be is said by
    /// [`Self::take_game_sound_failures`].
    pub fn play_sound(&mut self, clip: &Clip, how: &How) -> Result<Started, LeftOut> {
        let Some(game) = self.game.as_mut() else {
            return Err(LeftOut::Silent);
        };
        if how.volume < QUIETEST {
            return Err(LeftOut::Quiet);
        }
        if !game.make_room(how) {
            return Err(LeftOut::TooMany);
        }
        let track = if how.music {
            &mut game.songs
        } else {
            &mut game.sounds
        };
        let sound = start(track, clip, how).map_err(LeftOut::Trouble)?;
        game.last_id += 1;
        let id = Started(game.last_id);
        game.playing.push(Voice {
            id,
            sound,
            loud: how.volume,
            pan: how.pan,
            of: how.limit.map(|l| l.of),
            goes_on: how.over.is_some(),
        });
        Ok(id)
    }

    /// Makes a sound that's playing this loud, from this side: false once it
    /// has ended. A change too small to hear isn't sent.
    pub fn change_sound(&mut self, id: Started, volume: f32, pan: f32) -> bool {
        let Some(voice) = self
            .game
            .as_mut()
            .and_then(|g| g.playing.iter_mut().find(|v| v.id == id))
        else {
            return false;
        };
        if voice.sound.state() == kira::sound::PlaybackState::Stopped {
            return false;
        }
        if (voice.loud - volume).abs() > 0.01 || (volume <= 0.0 && voice.loud > 0.0) {
            voice.loud = volume;
            voice.sound.set_volume(decibels(volume), FOLLOW_FADE);
        }
        if (voice.pan - pan).abs() > 0.02 && pan.is_finite() {
            voice.pan = pan;
            voice.sound.set_pan(pan.clamp(-1.0, 1.0), FOLLOW_FADE);
        }
        true
    }

    /// Fades a sound out over `seconds`, if it's still playing.
    pub fn stop_sound(&mut self, id: Started, seconds: f32) {
        if let Some(game) = self.game.as_mut()
            && let Some(at) = game.playing.iter().position(|v| v.id == id)
        {
            let mut voice = game.playing.swap_remove(at);
            voice.sound.stop_over(fade_of(seconds));
        }
    }

    /// Fades out over `seconds` every one playing of the sound numbered `of`
    /// (its [`Limit`]'s).
    pub fn stop_every(&mut self, of: u64, seconds: f32) {
        self.stop_those(seconds, |voice| voice.of == Some(of));
    }

    /// Fades out over `seconds` the sounds that go over and over but for
    /// those with no [`Limit`], which whoever started them stops: the game
    /// goes to another level.
    pub fn stop_those_going_on(&mut self, seconds: f32) {
        self.stop_those(seconds, |voice| voice.goes_on && voice.of.is_some());
    }

    fn stop_those(&mut self, seconds: f32, is_one: impl Fn(&Voice) -> bool) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        game.playing.retain_mut(|voice| {
            let stops = is_one(voice);
            if stops {
                voice.sound.stop_over(fade_of(seconds));
            }
            !stops
        });
    }

    /// Whether a sound is still playing.
    pub fn is_playing(&self, id: Started) -> bool {
        self.game.as_ref().is_some_and(|g| {
            g.playing
                .iter()
                .any(|v| v.id == id && v.sound.state() != kira::sound::PlaybackState::Stopped)
        })
    }

    /// Plays `clip` (its file's key `key`) as the game's music, as `how`
    /// says: the music playing fades out as it fades in, over `seconds`.
    /// The same music again carries on, at the new volume.
    pub fn play_music(
        &mut self,
        key: &str,
        clip: &Clip,
        how: &How,
        seconds: f32,
    ) -> Result<(), String> {
        let Some(game) = self.game.as_mut() else {
            return Ok(());
        };
        if let Some((now, sound)) = game.music.as_mut()
            && now == key
            && sound.state() != kira::sound::PlaybackState::Stopped
        {
            if game.music_loud != how.volume {
                game.music_loud = how.volume;
                sound.set_volume(decibels(how.volume), VOLUME_FADE);
            }
            return Ok(());
        }
        let silent = How {
            volume: 0.0,
            ..*how
        };
        let mut sound = start(&mut game.songs, clip, &silent)?;
        sound.fade_in(decibels(how.volume), fade_of(seconds));
        game.music_loud = how.volume;
        if let Some((_, mut old)) = game.music.replace((key.to_string(), sound)) {
            old.fade_out(fade_of(seconds));
        }
        Ok(())
    }

    /// Makes the music `volume` loud, if any plays.
    pub fn set_music_volume(&mut self, volume: f32) {
        if let Some(game) = self.game.as_mut()
            && game.music_loud != volume
            && let Some((_, sound)) = game.music.as_mut()
        {
            game.music_loud = volume;
            sound.set_volume(decibels(volume), PAUSE_FADE);
        }
    }

    /// Fades the music out over `seconds`.
    pub fn stop_music(&mut self, seconds: f32) {
        if let Some((_, mut sound)) = self.game.as_mut().and_then(|g| g.music.take()) {
            sound.fade_out(fade_of(seconds));
        }
    }

    /// The music playing, by its file's key: none once it has ended by
    /// itself.
    pub fn music(&self) -> Option<&str> {
        self.game
            .as_ref()?
            .music
            .as_ref()
            .filter(|(_, sound)| sound.state() != kira::sound::PlaybackState::Stopped)
            .map(|(key, _)| key.as_str())
    }

    /// Makes the game as loud as the player has it, what plays now too.
    pub fn set_volumes(&mut self, volumes: Volumes) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if game.volumes == volumes {
            return;
        }
        let before = game.volumes.music_now;
        game.volumes = volumes;
        let fade = Tween {
            duration: PAUSE_FADE,
            ..Tween::default()
        };
        // Squared, as ears hear it: half way along a slider sounds half as
        // loud.
        game.track
            .set_volume(decibels(volumes.everything.powi(2)), fade);
        let gently = Tween {
            duration: VOLUME_FADE,
            ..Tween::default()
        };
        let gently = if volumes.music_now == before {
            fade
        } else {
            gently
        };
        game.songs
            .set_volume(decibels(volumes.music.powi(2) * volumes.music_now), gently);
        game.sounds
            .set_volume(decibels(volumes.sounds.powi(2)), fade);
    }

    /// Whether both sides play the same, for one speaker or one ear.
    pub fn set_mono(&mut self, mono: bool) {
        if let Some(game) = &self.game {
            game.mono.store(mono, Ordering::Relaxed);
        }
    }

    /// Makes the music wait where it is, or go on, whatever the sounds do.
    pub fn hold_music(&mut self, waits: bool) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if game.music_waits == waits {
            return;
        }
        game.music_waits = waits;
        let fade = Tween {
            duration: VOLUME_FADE,
            ..Tween::default()
        };
        if waits {
            game.songs.pause(fade);
        } else {
            game.songs.resume(fade);
        }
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
            .map(|v| &mut v.sound)
            .chain(game.music.as_mut().map(|(_, m)| m))
        {
            sound.stop_over(STOP_FADE);
        }
        game.playing.clear();
        game.music = None;
        if game.music_waits {
            game.music_waits = false;
            game.songs.resume(Tween::default());
        }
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
