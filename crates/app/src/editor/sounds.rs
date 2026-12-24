//! Sound in the editor: the sound card, opened on a worker as the editor
//! starts (opening one can take a moment), and sound files read on workers
//! too, then kept, so the frame never waits. A double-click on a sound in
//! the Library plays it ([`Editor::play_sound_file`]). With no sound card
//! the editor carries on silent.

use super::Editor;
use crate::library::{Kind, Library};
use game::bridge::SoundAsk;
use sound::game::{How, LeftOut, Volumes};
use sound::{Clip, SoundDevice};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

/// How long game code's sounds wait for their files to be read before
/// they're dropped: a sound that late would be out of step with the game.
/// Music waits as long as it takes.
const WAIT_FOR_FILES: Duration = Duration::from_millis(500);
/// How many sound files are read at a time.
const READ_AT_ONCE: usize = 2;
/// The most memory a game's sounds should take, in bytes.
const MEMORY: usize = 64 << 20;

/// A sound file read: as it was when it last changed, and its sound or why
/// it can't be played.
struct Read {
    changed: Option<SystemTime>,
    clip: Result<Clip, String>,
}

/// A sound file being read: when it last changed, and what's read of it.
struct Reading {
    changed: Option<SystemTime>,
    done: Receiver<Result<Clip, String>>,
}

/// The sound card and the sound files read so far.
#[derive(Default)]
pub(super) struct Sounds {
    /// The device, once it's open: silent when there's no sound card, and
    /// none at all in an editor with no window.
    pub(super) device: Option<SoundDevice>,
    /// The device being opened.
    opening: Option<Receiver<SoundDevice>>,
    /// Sound files read, by their place in the project.
    read: HashMap<String, Read>,
    /// Sound files being read, by their place.
    reading: HashMap<String, Reading>,
    /// Sound files to read next, by their place.
    queue: VecDeque<(String, PathBuf)>,
    /// The project's sound files' places by their names in game code, as the
    /// Library had them at `seen`.
    known: HashMap<String, String>,
    /// The Library's revision when `known` was made.
    seen: Option<u64>,
    /// The sound to preview once it's read, by its place.
    waiting: Option<String>,
    /// What game code asked for whose files aren't read yet, with when it
    /// asked: played once they are, or dropped after [`WAIT_FOR_FILES`].
    asked: Vec<(SoundAsk, Instant)>,
    /// Whether it was said that the sounds take too much memory.
    said_too_much: bool,
}

impl Sounds {
    /// Starts opening the sound card on a worker. A card that can't be
    /// opened gives a silent device.
    pub(super) fn open() -> Self {
        let (send, opened) = channel();
        std::thread::spawn(move || {
            let device = SoundDevice::open().unwrap_or_else(|_| SoundDevice::silent());
            let _ = send.send(device);
        });
        Self {
            opening: Some(opened),
            ..Self::default()
        }
    }

    /// Follows the project's sound files as `library` has them: looked at
    /// only when something in it changed. Files changed or gone are
    /// forgotten, to be read again when they're next played.
    fn follow(&mut self, library: &Library) {
        if self.seen == Some(library.revision()) {
            return;
        }
        self.seen = Some(library.revision());
        self.known = super::code_cards::sound_files(library)
            .into_iter()
            .collect();
        let now: HashMap<&str, Option<SystemTime>> = library
            .entries()
            .iter()
            .filter(|e| e.kind == Kind::Sound)
            .map(|e| (e.path.as_str(), e.modified))
            .collect();
        self.read
            .retain(|path, read| now.get(path.as_str()) == Some(&read.changed));
    }

    /// The clip at `path` (its place in the project), if it's read;
    /// otherwise it's read next, and none.
    pub(super) fn clip(&mut self, path: &str, library: &Library) -> Option<&Result<Clip, String>> {
        if !self.read.contains_key(path) {
            self.queue.retain(|(p, _)| p != path);
            self.ask_for(path, library, true);
            self.read_next(library);
            return None;
        }
        self.read.get(path).map(|r| &r.clip)
    }

    /// Notes the sound file at `path` to be read, `first` before the others.
    fn ask_for(&mut self, path: &str, library: &Library, first: bool) {
        if self.read.contains_key(path)
            || self.reading.contains_key(path)
            || self.queue.iter().any(|(p, _)| p == path)
        {
            return;
        }
        let one = (path.to_string(), library.root().join(path));
        if first {
            self.queue.push_front(one);
        } else {
            self.queue.push_back(one);
        }
    }

    /// Starts reading the next files, up to [`READ_AT_ONCE`] at a time.
    fn read_next(&mut self, library: &Library) {
        while self.reading.len() < READ_AT_ONCE
            && let Some((path, full)) = self.queue.pop_front()
        {
            let changed = library.at(&path).and_then(|e| e.modified);
            let (send, read) = channel();
            std::thread::spawn(move || {
                let _ = send.send(sound::read_file(&full).map_err(|why| why.to_string()));
            });
            self.reading.insert(
                path,
                Reading {
                    changed,
                    done: read,
                },
            );
        }
    }

    /// How much memory the sounds read take, in bytes.
    fn held(&self) -> usize {
        self.read
            .values()
            .filter_map(|r| r.clip.as_ref().ok())
            .map(Clip::held)
            .sum()
    }

    /// Takes in what the workers finished: the device, and files read. Any
    /// words to show (a preview's file that can't be read).
    pub(super) fn take_in(&mut self, library: Option<&Library>) -> Option<String> {
        if let Some(opening) = &self.opening {
            match opening.try_recv() {
                Ok(device) => {
                    self.device = Some(device);
                    self.opening = None;
                }
                Err(TryRecvError::Disconnected) => self.opening = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if !self.reading.is_empty() {
            let read = &mut self.read;
            self.reading
                .retain(|path, reading| match reading.done.try_recv() {
                    Ok(clip) => {
                        let changed = reading.changed;
                        read.insert(path.clone(), Read { changed, clip });
                        false
                    }
                    Err(TryRecvError::Disconnected) => false,
                    Err(TryRecvError::Empty) => true,
                });
        }
        if let Some(library) = library
            && !self.queue.is_empty()
        {
            self.read_next(library);
        }
        let waiting = self.waiting.clone()?;
        let read = self.read.get(&waiting)?;
        self.waiting = None;
        let device = self.device.as_mut()?;
        let name = waiting.rsplit('/').next().unwrap_or(&waiting);
        match &read.clip {
            Ok(clip) => device
                .preview(clip)
                .err()
                .map(|why| format!("Couldn't play {name}: {why}")),
            Err(why) => Some(format!("Couldn't play {name}: {why}")),
        }
    }

    /// Adds what game code just asked for to what's still waiting. Music
    /// still waiting for its file gives way to what's asked of music after.
    fn ask(&mut self, new: Vec<SoundAsk>, now: Instant) {
        for ask in new {
            let waiting_music = self
                .asked
                .iter()
                .position(|(a, _)| matches!(a, SoundAsk::Music { .. }));
            match (&ask, waiting_music) {
                (SoundAsk::Music { .. } | SoundAsk::StopMusic(_), Some(at)) => {
                    self.asked.remove(at);
                }
                (SoundAsk::MusicVolume(new), Some(at)) => {
                    if let (SoundAsk::Music { volume, .. }, _) = &mut self.asked[at] {
                        *volume = *new;
                    }
                }
                _ => {}
            }
            self.asked.push((ask, now));
        }
    }
}

impl Editor {
    /// Starts reading every sound game code can play, as Play is pressed,
    /// so they're ready when it asks.
    pub(super) fn read_game_sounds(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        self.sounds.follow(library);
        self.sounds.said_too_much = false;
        let mut paths: Vec<String> = self.sounds.known.values().cloned().collect();
        paths.sort();
        for path in paths {
            self.sounds.ask_for(&path, library, false);
        }
        self.sounds.read_next(library);
    }

    /// Plays what game code asked of sound since the last tick: sounds
    /// heard everywhere, sounds placed in the world (heard from the middle
    /// of the game's view, fading to nothing a view's width away), and
    /// music. A sound whose file isn't read yet waits a moment for it.
    pub(super) fn play_game_sounds(&mut self) {
        let now = Instant::now();
        if let Some(bridge) = &mut self.game {
            let [everything, music, sounds] = bridge.volumes();
            if let Some(device) = self.sounds.device.as_mut() {
                device.set_volumes(Volumes {
                    everything,
                    music,
                    sounds,
                });
            }
            self.sounds.ask(bridge.take_sounds(), now);
        }
        let mut problems = Vec::new();
        if let Some(library) = &self.library {
            self.sounds.follow(library);
        }
        if !self.sounds.said_too_much
            && self.sounds.queue.is_empty()
            && self.sounds.reading.is_empty()
        {
            self.sounds.said_too_much = true;
            let held = self.sounds.held();
            if held > MEMORY {
                problems.push(format!(
                    "This game's sounds take {} MB of memory, more than {} MB: save the biggest ones shorter or at a lower rate. Sounds past 10 seconds are read as they play, and take none.",
                    held >> 20,
                    MEMORY >> 20
                ));
            }
        }
        if !self.sounds.asked.is_empty() {
            self.play_asked(now, &mut problems);
        }
        if let Some(device) = self.sounds.device.as_mut() {
            problems.extend(device.take_game_sound_failures());
        }
        for words in problems {
            self.console.add(super::console::Level::Warning, &words);
        }
    }

    /// Plays what's been asked for and has its file read, noting what went
    /// wrong in `problems`.
    fn play_asked(&mut self, now: Instant, problems: &mut Vec<String>) {
        let Some(library) = &self.library else {
            self.sounds.asked.clear();
            return;
        };
        let per_unit = self.pixels.per_unit.max(1.0);
        let reach = self.pixels.resolution[0] as f32 / per_unit;
        let listener = self.world.looking_at(0).unwrap_or(self.game_camera.centre);
        for (ask, when) in std::mem::take(&mut self.sounds.asked) {
            let (name, music) = match &ask {
                SoundAsk::Play { sound, .. } => (sound, false),
                SoundAsk::Music { sound, .. } => (sound, true),
                SoundAsk::MusicVolume(volume) => {
                    if let Some(device) = self.sounds.device.as_mut() {
                        device.set_music_volume(*volume);
                    }
                    continue;
                }
                SoundAsk::StopMusic(fade) => {
                    if let Some(device) = self.sounds.device.as_mut() {
                        device.stop_music(*fade);
                    }
                    continue;
                }
            };
            let Some(path) = self.sounds.known.get(name).cloned() else {
                continue;
            };
            let clip = match self.sounds.clip(&path, library) {
                None => {
                    if music || now.duration_since(when) < WAIT_FOR_FILES {
                        self.sounds.asked.push((ask, when));
                    }
                    continue;
                }
                Some(Err(why)) => {
                    problems.push(format!("SoundFile.{name} can't be played: {why}"));
                    continue;
                }
                Some(Ok(clip)) => clip.clone(),
            };
            let Some(device) = self.sounds.device.as_mut() else {
                continue;
            };
            let trouble = match ask {
                SoundAsk::Play { volume, at, .. } => {
                    let heard = match at {
                        None => Some((1.0, 0.0)),
                        Some(at) => sound::game::placed(at, listener, reach),
                    };
                    heard.and_then(|(near, pan)| {
                        let how = How {
                            volume: volume * near,
                            pan,
                            ..How::default()
                        };
                        match device.play_sound(&clip, &how) {
                            Err(LeftOut::Trouble(why)) => Some(why),
                            _ => None,
                        }
                    })
                }
                SoundAsk::Music { volume, fade, .. } => {
                    let how = How {
                        volume,
                        ..How::over_and_over(&clip)
                    };
                    device.play_music(&path, &clip, &how, fade).err()
                }
                SoundAsk::MusicVolume(_) | SoundAsk::StopMusic(_) => None,
            };
            if let Some(why) = trouble {
                problems.push(format!("A sound couldn't be played: {why}"));
            }
        }
    }

    /// Pauses the game's sounds and music with the game, or carries them
    /// on.
    pub(super) fn pause_game_sounds(&mut self, paused: bool) {
        if let Some(device) = self.sounds.device.as_mut() {
            device.pause_game_sounds(paused);
        }
    }

    /// Fades the game's sounds and music out as it stops.
    pub(super) fn stop_game_sounds(&mut self) {
        self.sounds.asked.clear();
        if let Some(device) = self.sounds.device.as_mut() {
            device.stop_game_sounds();
        }
    }

    /// Plays the sound file at `path` (its place in the project) once,
    /// over whatever preview was playing, as soon as it's read.
    pub(super) fn play_sound_file(&mut self, path: &str) {
        let Some(library) = &self.library else {
            return;
        };
        self.sounds.follow(library);
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        self.sounds.waiting = Some(path.to_string());
        let _ = self.sounds.clip(path, library);
        self.message = Some(match &self.sounds.device {
            Some(device) if device.is_silent() => {
                format!("{name} can't be heard: there's no sound card")
            }
            _ => format!("Playing {name}"),
        });
        if let Some(said) = self.sounds.take_in(self.library.as_ref()) {
            self.message = Some(said);
        }
    }

    /// Takes in what the sound workers finished, once a frame.
    pub(super) fn keep_sounds(&mut self) {
        if let Some(said) = self.sounds.take_in(self.library.as_ref()) {
            self.message = Some(said);
        }
    }
}

#[cfg(test)]
#[path = "sounds_tests.rs"]
mod tests;
