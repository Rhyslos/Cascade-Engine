//! Sound in the editor: the sound card, opened on a worker as the editor
//! starts (opening one can take a moment), and sound files read on workers
//! too, then kept, so the frame never waits. A double-click on a sound file
//! in the Library plays it ([`Editor::play_sound_file`]). With no sound card
//! the editor carries on silent.
//!
//! What a game can play is worked out when Play is pressed, or when a file
//! changes, never as it plays: each sound by its name, its recipe and the
//! files it needs.

use super::Editor;
use crate::library::{AssetId, Kind, Library};
use crate::project::{GameSound, MusicDoes};
use game::bridge::SoundAsk;
use sound::game::{How, LeftOut, Limit, Started, Volumes};
use sound::recipe::{self, Made, Recipe};
use sound::{Chooser, Clip, ClipInfo, Overview, SoundDevice};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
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

/// Why nothing is heard without a sound card.
const NO_CARD: &str = "there's no sound card";

/// How loud the music is while it's quieter for something else.
const QUIETER: f32 = 0.35;

/// Something to be read or made away from the frame.
#[derive(Debug, Clone)]
enum Job {
    /// Reading the sound file here.
    Read(PathBuf),
    /// Making a sound from its numbers.
    Make(Made),
    /// Reading a long sound file through, for its picture.
    Measure(PathBuf),
}

/// What came of a [`Job`].
enum Done {
    Clip(Result<Clip, String>),
    Picture(Result<Picture, String>),
}

/// A sound file's length and shape, for drawing it.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    pub(super) info: ClipInfo,
    pub(super) shape: Arc<Overview>,
}

/// Something read: when its file last changed (none for a made sound), and
/// what it held or why it can't be read.
struct Read<T> {
    changed: Option<SystemTime>,
    got: Result<T, String>,
}

/// Something being read.
struct Reading {
    changed: Option<SystemTime>,
    done: Receiver<Done>,
}

/// Where a recording's samples come from.
#[derive(Debug, Clone, PartialEq)]
enum Source {
    /// The sound file at this place in the project.
    File(String),
    Made(Made),
}

impl Source {
    /// What it's kept by.
    fn key(&self) -> String {
        match self {
            Self::File(path) => path.clone(),
            Self::Made(made) => format!("{MADE}{made:?}"),
        }
    }
}

/// How long sounds left going take to fade as their level is left, in
/// seconds.
const LEFT_LEVEL: f32 = 0.3;
/// What the key of a sound made here begins with.
const MADE: &str = "made ";

/// A sound the game can play, worked out ahead.
struct Known {
    /// Its file's place in the project.
    path: String,
    recipe: Arc<Recipe>,
    /// What each of its recordings plays, and what it's kept by: none for
    /// one whose file is gone.
    sources: Vec<Option<(String, Source)>>,
    chooser: Chooser,
    /// Its number, for its own limit.
    number: u64,
}

/// Whether a sound's files are read.
enum Ready {
    Yes,
    Waiting,
}

/// The sound card and the sound files read so far.
#[derive(Default)]
pub(super) struct Sounds {
    /// The device, once it's open: silent when there's no sound card, and
    /// none at all in an editor with no window.
    pub(super) device: Option<SoundDevice>,
    /// The device being opened.
    opening: Option<Receiver<SoundDevice>>,
    /// Sounds read and made, by their [`Source::key`].
    read: HashMap<String, Read<Clip>>,
    /// Sound files' pictures, by their place in the project.
    pictures: HashMap<String, Read<Picture>>,
    /// What's being read.
    reading: HashMap<String, Reading>,
    /// What to read next.
    queue: VecDeque<(String, Option<SystemTime>, Job)>,
    /// The project's sounds by their names in game code, as the Library had
    /// them at `seen`.
    known: HashMap<String, Known>,
    /// Those names by their files' keys, which levels and animations point
    /// at them by.
    named: HashMap<String, String>,
    /// Made sounds' files as last read, by their place.
    recipes: HashMap<String, (Option<SystemTime>, Arc<Recipe>)>,
    /// Sounds changed on their page and not saved: heard as they are there.
    edited: HashMap<String, Arc<Recipe>>,
    /// The Library's revision when `known` was made.
    seen: Option<u64>,
    /// The sound to preview once it's read, by its place.
    waiting: Option<String>,
    /// What game code asked for whose files aren't read yet, with when it
    /// asked: played once they are, or dropped after [`WAIT_FOR_FILES`].
    asked: Vec<(SoundAsk, Instant)>,
    /// How loud the music playing is by its own file, under what game code
    /// asks.
    music_loud: f32,
    /// Whether it was said that the sounds take too much memory.
    said_too_much: bool,
    /// Sounds whose trouble was said since Play was pressed.
    said: HashSet<String>,
    /// When the editor started, which sounds count their time from.
    since: Option<Instant>,
}

/// What a play of a sound came to.
enum Went {
    Played,
    /// It wasn't started, and why.
    LeftOut(&'static str),
    /// Its files aren't read yet.
    Waiting,
    /// It can't be played, and why.
    Trouble(String),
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

    /// Forgets all that was the project's, another being opened: only the
    /// sound card stays.
    pub(super) fn leave_project(&mut self) {
        let before = std::mem::take(self);
        self.device = before.device;
        self.opening = before.opening;
        self.since = before.since;
    }

    /// Follows a file's move from `from` to `to` (or its folder's), so one
    /// changed and not saved is still heard as it is on its page.
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        for (mut path, recipe) in std::mem::take(&mut self.edited) {
            super::table_page::follow_path(&mut path, from, to);
            self.edited.insert(path, recipe);
        }
        self.seen = None;
    }

    /// Lets go of the sounds made on the way to this one, as a slider's
    /// dragged: those no sound of the project is now.
    fn forget_passed(&mut self) {
        let known: HashSet<&str> = self
            .known
            .values()
            .flat_map(|k| k.sources.iter().flatten())
            .map(|(key, _)| key.as_str())
            .collect();
        self.queue
            .retain(|(key, _, job)| !matches!(job, Job::Make(_)) || known.contains(&**key));
        self.read
            .retain(|key, _| !key.starts_with(MADE) || known.contains(&**key));
    }

    /// Seconds since the editor's sound began.
    pub(super) fn now(&mut self) -> f64 {
        self.since
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f64()
    }

    /// Follows the project's sounds as `library` has them: looked at only
    /// when something in it changed. Files changed or gone are forgotten,
    /// to be read again when they're next played.
    pub(super) fn follow(&mut self, library: &Library) {
        if self.seen == Some(library.revision()) {
            return;
        }
        self.seen = Some(library.revision());
        self.named.clear();
        let mut before = std::mem::take(&mut self.known);
        let mut recipes = std::mem::take(&mut self.recipes);
        let mut all = super::code_cards::sound_files(library);
        let coded: HashSet<String> = all.iter().map(|(_, path)| path.clone()).collect();
        // One whose name game code can't use still plays in a level or on a
        // frame: known by its place.
        all.extend(
            library
                .entries()
                .iter()
                .filter(|e| matches!(e.kind, Kind::MadeSound | Kind::Sound))
                .filter(|e| !coded.contains(&e.path))
                .map(|e| (e.path.clone(), e.path.clone())),
        );
        let entries = library.entries().iter();
        let entries: HashMap<&str, _> = entries.map(|e| (e.path.as_str(), e)).collect();
        let mut numbers = before.values().map(|k| k.number + 1).max().unwrap_or(0);
        for (n, (name, path)) in all.into_iter().enumerate() {
            let Some(entry) = entries.get(path.as_str()).copied() else {
                continue;
            };
            let recipe = if entry.kind == Kind::MadeSound {
                let kept = recipes
                    .remove(&path)
                    .filter(|(changed, _)| *changed == entry.modified);
                // One that can't be read is a problem of its own; here it
                // plays nothing.
                let kept = kept.unwrap_or_else(|| {
                    let read =
                        crate::files::read_text(&library.full_path(entry), recipe::MAX_BYTES)
                            .and_then(|text| recipe::read(&text));
                    (entry.modified, Arc::new(read.unwrap_or_default()))
                });
                let recipe = self
                    .edited
                    .get(&path)
                    .cloned()
                    .unwrap_or_else(|| kept.1.clone());
                self.recipes.insert(path.clone(), kept);
                recipe
            } else {
                let key = entry.id.map(|id| id.as_str().to_string());
                Arc::new(Recipe::plain(key.unwrap_or_default()))
            };
            // Its number stays, for those playing.
            let (chooser, number) = before.remove(&name).filter(|k| k.path == path).map_or_else(
                || {
                    numbers += 1;
                    (Chooser::new(n as u32 * 2_654 + 1), numbers - 1)
                },
                |k| (k.chooser, k.number),
            );
            let sources = sources_of(&recipe, library);
            if let Some(id) = entry.id {
                self.named.insert(id.as_str().to_string(), name.clone());
            }
            self.known.insert(
                name,
                Known {
                    path,
                    recipe,
                    sources,
                    chooser,
                    number,
                },
            );
        }
        let now: HashMap<&str, Option<SystemTime>> = library
            .entries()
            .iter()
            .filter(|e| e.kind == Kind::Sound)
            .map(|e| (e.path.as_str(), e.modified))
            .collect();
        let made: HashSet<&str> = self
            .known
            .values()
            .flat_map(|k| k.sources.iter().flatten())
            .filter(|(_, source)| matches!(source, Source::Made(_)))
            .map(|(key, _)| key.as_str())
            .collect();
        self.read.retain(|key, read| {
            made.contains(key.as_str()) || now.get(key.as_str()) == Some(&read.changed)
        });
        self.pictures
            .retain(|path, read| now.get(path.as_str()) == Some(&read.changed));
    }

    /// Hears the sound at `path` as `recipe` from now on, though its file
    /// says otherwise: changed on its page and not saved. None goes back to
    /// the file.
    pub(super) fn hear(&mut self, path: &str, recipe: Option<&Recipe>, library: &Library) {
        match recipe {
            Some(recipe) => {
                let recipe = Arc::new(recipe.clone());
                self.edited.insert(path.to_string(), recipe.clone());
                if let Some(known) = self.known.values_mut().find(|k| k.path == path) {
                    known.sources = sources_of(&recipe, library);
                    known.recipe = recipe;
                }
            }
            None => {
                if self.edited.remove(path).is_some() {
                    self.seen = None;
                }
            }
        }
    }

    /// Asks for `source` to be read or made, `first` before what else is
    /// waiting to be.
    fn ask_for(&mut self, key: &str, source: &Source, library: &Library, first: bool) {
        if self.read.contains_key(key) || self.reading.contains_key(key) {
            return;
        }
        if let Some(at) = self.queue.iter().position(|(k, ..)| k == key) {
            if first && let Some(one) = self.queue.remove(at) {
                self.queue.push_front(one);
            }
            return;
        }
        let one = match source {
            Source::File(path) => (
                key.to_string(),
                library.at(path).and_then(|e| e.modified),
                Job::Read(library.root().join(path)),
            ),
            Source::Made(made) => (key.to_string(), None, Job::Make(*made)),
        };
        if first {
            self.queue.push_front(one);
        } else {
            self.queue.push_back(one);
        }
    }

    /// Starts the next jobs, up to [`READ_AT_ONCE`] at a time.
    fn read_next(&mut self) {
        while self.reading.len() < READ_AT_ONCE
            && let Some((key, changed, job)) = self.queue.pop_front()
        {
            let (send, done) = channel();
            std::thread::spawn(move || {
                let _ = send.send(match job {
                    Job::Read(full) => {
                        Done::Clip(sound::read_file(&full).map_err(|why| why.to_string()))
                    }
                    Job::Make(made) => Done::Clip(Ok(made.sound())),
                    Job::Measure(full) => Done::Picture(
                        sound::measure_file(&full)
                            .map(|(info, shape)| Picture {
                                info,
                                shape: Arc::new(shape),
                            })
                            .map_err(|why| why.to_string()),
                    ),
                });
            });
            self.reading.insert(key, Reading { changed, done });
        }
    }

    /// The sound of `source`, if it's read; otherwise it's read next, and
    /// none.
    fn source(&mut self, source: &Source, library: &Library) -> Option<&Result<Clip, String>> {
        let key = source.key();
        if !self.read.contains_key(&key) {
            self.ask_for(&key, source, library, true);
            self.read_next();
            return None;
        }
        self.read.get(&key).map(|r| &r.got)
    }

    /// The sound file at `path` (its place in the project), if it's read;
    /// otherwise it's read next, and none.
    pub(super) fn clip(&mut self, path: &str, library: &Library) -> Option<&Result<Clip, String>> {
        self.source(&Source::File(path.to_string()), library)
    }

    /// The sound made from `made`, once it is.
    pub(super) fn made(&mut self, made: &Made, library: &Library) -> Option<Clip> {
        let source = Source::Made(*made);
        if !self.read.contains_key(&source.key()) {
            self.forget_passed();
        }
        self.source(&source, library)?.clone().ok()
    }

    /// The length and shape of the sound file at `path`, once it's known.
    pub(super) fn picture(
        &mut self,
        path: &str,
        library: &Library,
    ) -> Option<Result<Picture, String>> {
        if let Some(read) = self.pictures.get(path) {
            return Some(read.got.clone());
        }
        match self.clip(path, library)? {
            Err(why) => return Some(Err(why.clone())),
            Ok(clip) if !clip.is_streamed() => {
                return Some(Ok(Picture {
                    info: clip.info,
                    shape: clip.overview.clone(),
                }));
            }
            Ok(_) => {}
        }
        let key = format!("picture {path}");
        if !self.reading.contains_key(&key) && !self.queue.iter().any(|(k, ..)| *k == key) {
            let changed = library.at(path).and_then(|e| e.modified);
            let job = Job::Measure(library.root().join(path));
            self.queue.push_back((key, changed, job));
            self.read_next();
        }
        None
    }

    /// How the sound called `name` plays now.
    #[cfg(test)]
    pub(super) fn recipe_of(&self, name: &str) -> Option<&Recipe> {
        self.known.get(name).map(|k| &*k.recipe)
    }

    /// Whether anything is being read.
    #[cfg(test)]
    pub(super) fn busy(&self) -> bool {
        !self.reading.is_empty() || !self.queue.is_empty()
    }

    /// How much memory the sounds read take, in bytes.
    pub(super) fn held(&self) -> usize {
        self.read
            .values()
            .filter_map(|r| r.got.as_ref().ok())
            .map(Clip::held)
            .sum()
    }

    /// Takes in what the workers finished: the device, and files read. Any
    /// words to show (a preview's file that can't be read).
    pub(super) fn take_in(&mut self) -> Option<String> {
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
            let (read, pictures) = (&mut self.read, &mut self.pictures);
            self.reading
                .retain(|key, reading| match reading.done.try_recv() {
                    Ok(done) => {
                        let changed = reading.changed;
                        match done {
                            Done::Clip(got) => {
                                read.insert(key.clone(), Read { changed, got });
                            }
                            Done::Picture(got) => {
                                let path = key.trim_start_matches("picture ").to_string();
                                pictures.insert(path, Read { changed, got });
                            }
                        }
                        false
                    }
                    Err(TryRecvError::Disconnected) => false,
                    Err(TryRecvError::Empty) => true,
                });
        }
        if !self.queue.is_empty() {
            self.read_next();
        }
        let waiting = self.waiting.clone()?;
        let read = self.read.get(&waiting)?;
        self.waiting = None;
        let device = self.device.as_mut()?;
        let name = waiting.rsplit('/').next().unwrap_or(&waiting);
        match &read.got {
            Ok(clip) => device
                .preview(clip)
                .err()
                .map(|why| format!("Couldn't play {name}: {why}")),
            Err(why) => Some(format!("Couldn't play {name}: {why}")),
        }
    }

    /// The name in game code of `sound`: its file's key, or its name already.
    fn name_of<'a>(&'a self, sound: &'a str) -> &'a str {
        self.named.get(sound).map_or(sound, String::as_str)
    }

    /// Plays the sound with the key `key`, `volume` loud, on a page in the
    /// editor. One not read yet isn't heard this time.
    fn try_named(&mut self, key: &str, volume: f32, library: &Library) {
        self.follow(library);
        let name = self.name_of(key).to_string();
        let Ok((clip, how, _)) = self.next_play(&name, false, library) else {
            return;
        };
        if let Some(device) = self.device.as_mut() {
            let how = How {
                volume: how.volume * volume,
                over: None,
                ..how
            };
            let _ = device.try_sound(&clip, &how);
        }
    }

    /// How loud the sound with the key `key` is made, the recording of it
    /// last chosen with it.
    fn volume_of(&self, key: &str) -> f32 {
        self.known.get(self.name_of(key)).map_or(1.0, |k| {
            let recording = k.chooser.last().and_then(|n| k.recipe.recordings.get(n));
            let own = recording.filter(|_| k.recipe.made.is_none());
            k.recipe.volume * own.map_or(1.0, |r| r.volume)
        })
    }

    /// Plays the sound with the key `key`, placed in the level, `volume`
    /// loud from the side `pan`: over and over from as far through as
    /// `since` seconds take it, or once for none; and how loud it is by
    /// itself. Nothing while its files are being read, or it can't be played.
    pub(super) fn play_placed(
        &mut self,
        key: &str,
        volume: f32,
        pan: f32,
        since: Option<f64>,
        library: &Library,
    ) -> Option<(Started, f32)> {
        if self.device.as_ref().is_none_or(SoundDevice::is_silent) {
            return None;
        }
        let name = self.name_of(key).to_string();
        let always = since.is_some();
        // One always playing leaves when the sound last played as it was, so
        // it never makes a play elsewhere too soon.
        let before = self
            .known
            .get(&name)
            .filter(|_| always)
            .map(|k| k.chooser.clone());
        let next = self.next_play(&name, always, library).ok();
        let own = self.volume_of(key);
        if let (Some(before), Some(known)) = (before, self.known.get_mut(&name)) {
            known.chooser = before;
        }
        let (clip, mut how, _) = next?;
        how.pan = pan;
        if let Some(since) = since {
            how.volume = volume * own;
            how.rate = 1.0;
            how.limit = None;
            let recipe = self.known.get(&name).map(|k| k.recipe.clone());
            how.music = recipe
                .as_ref()
                .is_some_and(|r| r.counts_as == recipe::CountsAs::Music);
            let (first, end) = how.part.unwrap_or((0.0, clip.info.seconds()));
            let marks = recipe.filter(|_| how.music).and_then(|r| r.marks);
            let (part, over, begins) = gone_on((first, end), marks, since);
            how.part = Some(part);
            how.over = Some(over);
            how.begins = Some(begins);
        } else {
            how.volume *= volume;
            how.over = None;
        }
        let started = self.device.as_mut()?.play_sound(&clip, &how).ok()?;
        Some((started, own))
    }

    /// Whether every recording the sound called `name` may pick is read:
    /// those that aren't are read next.
    fn ready(&mut self, name: &str, library: &Library) -> Ready {
        let Some(known) = self.known.get(name) else {
            return Ready::Yes;
        };
        let missing: Vec<(String, Source)> = known
            .sources
            .iter()
            .enumerate()
            .filter(|(n, _)| {
                known.recipe.made.is_some() || known.recipe.recordings.get(*n).is_none_or(|r| r.on)
            })
            .filter_map(|(_, s)| s.as_ref())
            .filter(|(key, _)| !self.read.contains_key(key))
            .cloned()
            .collect();
        if missing.is_empty() {
            return Ready::Yes;
        }
        for (key, source) in &missing {
            self.ask_for(key, source, library, true);
        }
        self.read_next();
        Ready::Waiting
    }

    /// Chooses the next play of the sound called `name` and how it goes:
    /// its sound, how it's played, and its place. `music` for one that goes
    /// over and over as the game's music.
    fn next_play(
        &mut self,
        name: &str,
        music: bool,
        library: &Library,
    ) -> Result<(Clip, How, String), Went> {
        let now = self.now();
        if !self.known.contains_key(name) {
            return Err(Went::Trouble(format!("the project has no sound {name}")));
        }
        if let Ready::Waiting = self.ready(name, library) {
            return Err(Went::Waiting);
        }
        let Some(known) = self.known.get_mut(name) else {
            return Err(Went::Waiting);
        };
        if !music && known.chooser.too_soon(&known.recipe, now) {
            return Err(Went::LeftOut("it started a moment before"));
        }
        let Some(choice) = known.chooser.next(&known.recipe, now) else {
            return Err(Went::Trouble(format!(
                "SoundFile.{name} has no recording to play: open it and add one."
            )));
        };
        let Some(Some((key, _))) = known.sources.get(choice.recording) else {
            return Err(Went::Trouble(format!(
                "A recording of SoundFile.{name} is gone from the project: open it and remove it."
            )));
        };
        let mut how = known.recipe.how(&choice, music);
        if music {
            // Music is the same each time: a little off is for sounds.
            let own = known.recipe.recordings.get(choice.recording);
            let own = own.filter(|_| known.recipe.made.is_none());
            how.volume = known.recipe.volume * own.map_or(1.0, |r| r.volume);
            how.rate = 1.0;
        }
        how.limit = Some(Limit {
            of: known.number,
            most: known.recipe.at_once as usize,
        });
        match self.read.get(key).map(|r| &r.got) {
            Some(Ok(clip)) => Ok((clip.clone(), how, known.path.clone())),
            Some(Err(why)) => Err(Went::Trouble(format!(
                "SoundFile.{name} can't be played: {why}"
            ))),
            None => Err(Went::Waiting),
        }
    }

    /// Plays the sound called `name` for the game, `volume` loud and heard
    /// from the side `pan`.
    fn play_named(&mut self, name: &str, volume: f32, pan: f32, library: &Library) -> Went {
        let (clip, how, _) = match self.next_play(name, false, library) {
            Ok(next) => next,
            Err(went) => return went,
        };
        let Some(device) = self.device.as_mut() else {
            return Went::LeftOut(NO_CARD);
        };
        let how = How {
            volume: how.volume * volume,
            pan,
            ..how
        };
        match device.play_sound(&clip, &how) {
            Ok(_) => Went::Played,
            Err(LeftOut::Trouble(why)) => {
                Went::Trouble(format!("SoundFile.{name} couldn't be played: {why}"))
            }
            Err(LeftOut::Quiet) => Went::LeftOut("too quiet to hear"),
            Err(LeftOut::TooMany) => Went::LeftOut("as many as may were playing"),
            Err(LeftOut::TooSoon) => Went::LeftOut("it started a moment before"),
            Err(LeftOut::Silent) => Went::LeftOut(NO_CARD),
        }
    }

    /// Fades out every one playing of `sound`, by its name or its file's key.
    fn stop_named(&mut self, sound: &str, fade: f32) {
        let number = self.known.get(self.name_of(sound)).map(|k| k.number);
        if let (Some(number), Some(device)) = (number, self.device.as_mut()) {
            device.stop_every(number, fade);
        }
    }

    /// Fades out the sounds game code left going, as the game goes to another
    /// level: nothing there may know to stop them. Music goes on.
    pub(super) fn leave_level(&mut self) {
        if let Some(device) = self.device.as_mut() {
            device.stop_those_going_on(LEFT_LEVEL);
        }
    }

    /// Which recording the sound called `name` last played, as the Console
    /// says it: nothing for a made one, or one with only one.
    fn played_last(&self, name: &str) -> String {
        let Some(known) = self.known.get(name) else {
            return String::new();
        };
        let last = known.chooser.last().filter(|_| known.sources.len() > 1);
        match last.and_then(|n| known.sources.get(n)) {
            Some(Some((_, Source::File(path)))) => {
                format!(": {}", path.rsplit('/').next().unwrap_or(path))
            }
            _ => String::new(),
        }
    }

    /// Plays the sound called `name` as the game's music.
    fn play_music(&mut self, name: &str, volume: f32, fade: f32, library: &Library) -> Went {
        // The sound card is still being opened: it's played once it is.
        if self.opening.is_some() {
            return Went::Waiting;
        }
        let same = self
            .known
            .get(name)
            .is_some_and(|k| self.device.as_ref().and_then(|d| d.music()) == Some(k.path.as_str()));
        if same {
            if let Some(device) = self.device.as_mut() {
                device.set_music_volume(volume * self.music_loud);
            }
            return Went::Played;
        }
        let (clip, how, path) = match self.next_play(name, true, library) {
            Ok(next) => next,
            Err(went) => return went,
        };
        self.music_loud = how.volume;
        let Some(device) = self.device.as_mut() else {
            return Went::LeftOut(NO_CARD);
        };
        let how = How {
            volume: how.volume * volume,
            ..how
        };
        match device.play_music(&path, &clip, &how, fade) {
            Ok(()) => Went::Played,
            Err(why) => Went::Trouble(format!("SoundFile.{name} couldn't be played: {why}")),
        }
    }

    /// Adds what game code just asked for to what's still waiting. Music
    /// still waiting for its file gives way to what's asked of music after.
    pub(super) fn ask(&mut self, new: Vec<SoundAsk>, now: Instant) {
        for ask in new {
            let waiting_music = self
                .asked
                .iter()
                .position(|(a, _)| matches!(a, SoundAsk::Music { .. }));
            // One stopped before its file was read never starts.
            if let SoundAsk::Stop { sound, .. } = &ask {
                let its = self.name_of(sound).to_string();
                let named = &self.named;
                self.asked.retain(|(a, _)| match a {
                    SoundAsk::Play { sound, .. } => {
                        named.get(sound).map_or(sound.as_str(), String::as_str) != its
                    }
                    _ => true,
                });
            }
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

/// A stretch of a sound, from and to these seconds.
type Stretch = (f64, f64);

/// How a sound that has gone on for `since` seconds plays, its `part` heard:
/// what of it plays, what goes over and over (music's `marks`, after its
/// beginning, or all of it) and where it begins.
fn gone_on((first, end): Stretch, marks: Option<[f64; 2]>, since: f64) -> (Stretch, Stretch, f64) {
    let marks = marks.map(|m| m.map(|at| at.clamp(first, end)));
    let (from, to) = marks
        .filter(|[from, to]| to > from)
        .map_or((first, end), |[from, to]| (from, to));
    let at = first + since.max(0.0);
    let begins = if at < to {
        at
    } else {
        from + (at - from) % (to - from).max(0.001)
    };
    ((first, to), (from, to), begins)
}

/// What each recording of `recipe` plays, in the project `library` is of.
fn sources_of(recipe: &Recipe, library: &Library) -> Vec<Option<(String, Source)>> {
    let source = match recipe.made {
        Some(made) => return vec![Some(Source::Made(made)).map(|s| (s.key(), s))],
        None => |file: &str| {
            let entry = library.get(&AssetId::parse(file)?)?;
            (entry.kind == Kind::Sound).then(|| Source::File(entry.path.clone()))
        },
    };
    recipe
        .recordings
        .iter()
        .map(|r| source(&r.file).map(|s| (s.key(), s)))
        .collect()
}

impl Editor {
    /// How the project has the whole game sound.
    pub(super) fn game_sound(&self) -> GameSound {
        self.project
            .as_ref()
            .map_or_else(GameSound::default, |p| p.file.sound.tidy())
    }

    /// Plays the sound with the key `key` once on a page here, `volume` loud.
    pub(super) fn try_sound(&mut self, key: &str, volume: f32) {
        if let Some(library) = &self.library {
            self.sounds.try_named(key, volume, library);
        }
    }

    /// Starts reading every sound game code can play, as Play is pressed,
    /// so they're ready when it asks.
    pub(super) fn read_game_sounds(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        self.sounds.follow(library);
        self.sounds.said_too_much = false;
        self.sounds.said.clear();
        let mut all: Vec<(String, Source)> = self
            .sounds
            .known
            .values()
            .flat_map(|k| k.sources.iter().flatten().cloned())
            .collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, source) in &all {
            self.sounds.ask_for(key, source, library, false);
        }
        self.sounds.read_next();
    }

    /// Plays what game code asked of sound since the last tick: sounds
    /// heard everywhere, sounds placed in the world (heard from the middle
    /// of the game's view, fading to nothing a view's width away), and
    /// music. A sound whose file isn't read yet waits a moment for it.
    pub(super) fn play_game_sounds(&mut self) {
        let now = Instant::now();
        let made = self.game_sound();
        let away = self.when_away();
        let is_tried = self.is_only_tried();
        if let Some(bridge) = &mut self.game {
            let [everything, music, sounds] = bridge.volumes();
            let does = if bridge.is_talking() {
                made.talking
            } else if bridge.is_held() {
                made.held
            } else {
                MusicDoes::GoesOn
            };
            if let Some(device) = self.sounds.device.as_mut() {
                // Away, a game that goes quiet plays on unheard.
                let quiet = self.is_away && away == crate::window_settings::Away::GoesQuiet;
                let heard = if quiet || is_tried { 0.0 } else { 1.0 };
                device.set_volumes(Volumes {
                    everything: everything * made.everything * heard,
                    music: music * made.music,
                    sounds: sounds * made.sounds,
                    music_now: match does {
                        MusicDoes::Quieter => QUIETER,
                        MusicDoes::GoesOn | MusicDoes::Stops => 1.0,
                    },
                });
                device.hold_music(does == MusicDoes::Stops);
                device.set_mono(made.mono);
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
        self.follow_placed_sounds();
        if let Some(device) = self.sounds.device.as_mut() {
            problems.extend(device.take_game_sound_failures());
        }
        for words in problems {
            self.console.add(super::console::Level::Warning, &words);
        }
    }

    /// Plays what's been asked for and has its files read, noting what went
    /// wrong in `problems`: once a play for each sound.
    fn play_asked(&mut self, now: Instant, problems: &mut Vec<String>) {
        let Some(library) = &self.library else {
            self.sounds.asked.clear();
            return;
        };
        let per_unit = self.pixels.per_unit.max(1.0);
        let reach = self.pixels.resolution[0] as f32 / per_unit * self.game_sound().heard;
        let listener = self.world.looking_at(0).unwrap_or(self.game_camera.centre);
        let listed = self.console.lists_sounds();
        for (ask, when) in std::mem::take(&mut self.sounds.asked) {
            let (went, name, music) = match &ask {
                SoundAsk::Play { sound, volume, at } => {
                    let sound = &self.sounds.name_of(sound).to_string();
                    let heard = match at {
                        None => Some((1.0, 0.0)),
                        Some(at) => sound::game::placed(*at, listener, reach),
                    };
                    // Too far to hear: nothing of it is looked at.
                    let Some((near, pan)) = heard else {
                        if listed {
                            self.console
                                .add_sound(&format!("left out  {sound}: too far away"));
                        }
                        continue;
                    };
                    let went = self.sounds.play_named(sound, volume * near, pan, library);
                    (went, sound.clone(), false)
                }
                SoundAsk::Music {
                    sound,
                    volume,
                    fade,
                } => {
                    let went = self.sounds.play_music(sound, *volume, *fade, library);
                    (went, sound.clone(), true)
                }
                SoundAsk::Stop { sound, fade } => {
                    self.sounds.stop_named(sound, *fade);
                    continue;
                }
                SoundAsk::MusicVolume(volume) => {
                    let loud = volume * self.sounds.music_loud;
                    if let Some(device) = self.sounds.device.as_mut() {
                        device.set_music_volume(loud);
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
            match went {
                Went::Played => {
                    if listed {
                        let which = self.sounds.played_last(&name);
                        self.console.add_sound(&format!("played    {name}{which}"));
                    }
                }
                Went::LeftOut(why) => {
                    if listed {
                        self.console.add_sound(&format!("left out  {name}: {why}"));
                    }
                }
                Went::Waiting => {
                    if music || now.duration_since(when) < WAIT_FOR_FILES {
                        self.sounds.asked.push((ask, when));
                    }
                }
                Went::Trouble(why) => {
                    if self.sounds.said.insert(name.clone()) {
                        problems.push(why);
                    }
                }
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
        self.placed_sounds.leave(&mut self.sounds);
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
        if let Some(said) = self.sounds.take_in() {
            self.message = Some(said);
        }
    }

    /// Takes in what the sound workers finished, once a frame.
    pub(super) fn keep_sounds(&mut self) {
        let output = self.game_sound().output();
        if let Some(device) = &mut self.sounds.device {
            device.set_output(output);
        }
        if let Some(said) = self.sounds.take_in() {
            self.message = Some(said);
        }
    }
}

#[cfg(test)]
#[path = "sounds_tests.rs"]
pub(super) mod tests;
