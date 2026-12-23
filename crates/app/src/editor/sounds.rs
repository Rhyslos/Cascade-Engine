//! Sound in the editor: the sound card, opened on a worker as the editor
//! starts (opening one can take a moment), and sound files read on workers
//! too, then kept, so the frame never waits. A double-click on a sound in
//! the Library plays it ([`Editor::play_sound_file`]). With no sound card
//! the editor carries on silent.

use super::Editor;
use sound::{Clip, SoundDevice};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The sound card and the sound files read so far.
#[derive(Default)]
pub(super) struct Sounds {
    /// The device, once it's open: silent when there's no sound card, and
    /// none at all in an editor with no window.
    pub(super) device: Option<SoundDevice>,
    /// The device being opened.
    opening: Option<Receiver<SoundDevice>>,
    /// Sound files read, by their place in the project, each kept with
    /// when it last changed: read again once it changes.
    read: HashMap<String, (Option<std::time::SystemTime>, Result<Clip, String>)>,
    /// Sound files being read, by their place.
    reading: HashMap<String, Receiver<Result<Clip, String>>>,
    /// The sound to preview once it's read, by its place.
    waiting: Option<String>,
    /// What game code asked for whose files aren't read yet, with when it
    /// asked: played once they are, or dropped after [`WAIT_FOR_FILES`].
    asked: Vec<(game::bridge::SoundAsk, std::time::Instant)>,
}

/// How long game code's sounds wait for their files to be read before
/// they're dropped: a sound that late would be out of step with the game.
const WAIT_FOR_FILES: std::time::Duration = std::time::Duration::from_millis(500);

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

    /// The clip at `path` (its place in the project, `full` on disk), if
    /// it's read and unchanged; otherwise starts reading it, and none.
    pub(super) fn clip(&mut self, path: &str, full: PathBuf) -> Option<&Result<Clip, String>> {
        let changed = std::fs::metadata(&full).and_then(|m| m.modified()).ok();
        let fresh = self
            .read
            .get(path)
            .is_some_and(|(when, _)| *when == changed);
        if !fresh {
            self.read.remove(path);
            if !self.reading.contains_key(path) {
                let (send, read) = channel();
                std::thread::spawn(move || {
                    let _ = send.send(sound::read_file(&full).map_err(|why| why.to_string()));
                });
                self.reading.insert(path.to_string(), read);
            }
            return None;
        }
        self.read.get(path).map(|(_, clip)| clip)
    }

    /// Takes in what the workers finished: the device, and files read. Any
    /// words to show (a preview's file that can't be read).
    pub(super) fn take_in(&mut self, root: Option<&std::path::Path>) -> Option<String> {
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
        let done: Vec<String> = self
            .reading
            .iter()
            .filter_map(|(path, read)| match read.try_recv() {
                Ok(clip) => {
                    let full = root.map(|r| r.join(path));
                    let changed =
                        full.and_then(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
                    self.read.insert(path.clone(), (changed, clip));
                    Some(path.clone())
                }
                Err(TryRecvError::Disconnected) => Some(path.clone()),
                Err(TryRecvError::Empty) => None,
            })
            .collect();
        for path in &done {
            self.reading.remove(path);
        }
        let waiting = self.waiting.clone()?;
        let (_, clip) = self.read.get(&waiting)?;
        self.waiting = None;
        let device = self.device.as_mut()?;
        let name = waiting.rsplit('/').next().unwrap_or(&waiting);
        match clip {
            Ok(clip) => device
                .preview(clip)
                .err()
                .map(|why| format!("Couldn't play {name}: {why}")),
            Err(why) => Some(format!("Couldn't play {name}: {why}")),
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
        let root = library.root().to_path_buf();
        for (_, path) in super::code_cards::sound_files(library) {
            let _ = self.sounds.clip(&path, root.join(&path));
        }
    }

    /// Plays what game code asked of sound since the last tick: sounds
    /// heard everywhere, sounds placed in the world (heard from the middle
    /// of the game's view, fading to nothing a view's width away), and
    /// music. A sound whose file isn't read yet waits a moment for it.
    pub(super) fn play_game_sounds(&mut self) {
        let now = std::time::Instant::now();
        if let Some(bridge) = &mut self.game {
            let asked = bridge.take_sounds();
            self.sounds
                .asked
                .extend(asked.into_iter().map(|a| (a, now)));
        }
        if self.sounds.asked.is_empty() {
            return;
        }
        let Some(library) = &self.library else {
            self.sounds.asked.clear();
            return;
        };
        let root = library.root().to_path_buf();
        let files: std::collections::HashMap<String, String> =
            super::code_cards::sound_files(library)
                .into_iter()
                .collect();
        let per_unit = self.pixels.per_unit.max(1.0);
        let reach = self.pixels.resolution[0] as f32 / per_unit;
        let listener = self.world.looking_at(0).unwrap_or(self.game_camera.centre);
        let asked = std::mem::take(&mut self.sounds.asked);
        let mut problems = Vec::new();
        for (ask, when) in asked {
            use game::bridge::SoundAsk;
            let name = match &ask {
                SoundAsk::Play { sound, .. } | SoundAsk::Music { sound, .. } => Some(sound.clone()),
                SoundAsk::MusicVolume(_) | SoundAsk::StopMusic(_) => None,
            };
            let clip = match &name {
                None => None,
                Some(name) => {
                    let Some(path) = files.get(name) else {
                        continue;
                    };
                    match self.sounds.clip(path, root.join(path)) {
                        None => {
                            if now.duration_since(when) < WAIT_FOR_FILES {
                                self.sounds.asked.push((ask, when));
                            }
                            continue;
                        }
                        Some(Err(why)) => {
                            problems.push(format!("SoundFile.{name} can't be played: {why}"));
                            continue;
                        }
                        Some(Ok(clip)) => Some((path.clone(), clip.clone())),
                    }
                }
            };
            let Some(device) = self.sounds.device.as_mut() else {
                continue;
            };
            let played = match (ask, clip) {
                (SoundAsk::Play { volume, at, .. }, Some((_, clip))) => match at {
                    None => device.play_sound(&clip, volume, 0.0),
                    Some(at) => match sound::game::placed(at, listener, reach) {
                        Some((near, pan)) => device.play_sound(&clip, volume * near, pan),
                        None => Ok(()),
                    },
                },
                (SoundAsk::Music { volume, fade, .. }, Some((path, clip))) => {
                    device.play_music(&path, &clip, volume, fade)
                }
                (SoundAsk::MusicVolume(volume), _) => {
                    device.set_music_volume(volume);
                    Ok(())
                }
                (SoundAsk::StopMusic(fade), _) => {
                    device.stop_music(fade);
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(why) = played {
                problems.push(format!("A sound couldn't be played: {why}"));
            }
        }
        if let Some(device) = self.sounds.device.as_mut() {
            problems.extend(device.take_game_sound_failures());
        }
        for words in problems {
            self.console.add(super::console::Level::Warning, &words);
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
        let Some(root) = self.library.as_ref().map(|l| l.root().to_path_buf()) else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        self.sounds.waiting = Some(path.to_string());
        let _ = self.sounds.clip(path, root.join(path));
        self.message = Some(match &self.sounds.device {
            Some(device) if device.is_silent() => {
                format!("{name} can't be heard: there's no sound card")
            }
            _ => format!("Playing {name}"),
        });
        if let Some(said) = self.sounds.take_in(Some(&root)) {
            self.message = Some(said);
        }
    }

    /// Takes in what the sound workers finished, once a frame.
    pub(super) fn keep_sounds(&mut self) {
        let root = self.library.as_ref().map(|l| l.root().to_path_buf());
        if let Some(said) = self.sounds.take_in(root.as_deref()) {
            self.message = Some(said);
        }
    }
}
