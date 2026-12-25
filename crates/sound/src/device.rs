//! The sound device: Kira's audio manager on the sound card (or a test
//! device, or none), and the editor's preview of sound files.
//!
//! Previews play on an **Editor** track of their own, never touched by
//! the game's sounds, so stopping the game never
//! silences a preview in the Library.
//!
//! Opening the sound card can take a moment, so the app opens it on a
//! worker ([`SoundDevice::open`] returns a value that can be sent between
//! threads). No sound card is not an error: [`SoundDevice::silent`] is a
//! device that plays nothing, and the app tries the card again later.

use crate::card::{Card, Heard, Output};
use crate::read::{Clip, ClipInfo, Decoder, ReadError, Samples};
use kira::backend::mock::{MockBackend, MockBackendSettings};
use kira::sound::PlaybackState;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, Easing, Frame, Panning, Tween};
use pack::Reading;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a stopped preview takes to fade out.
const STOP_FADE: Duration = Duration::from_millis(30);

/// Which audio manager the device has.
pub(crate) enum Manager {
    /// The sound card.
    Card(Box<AudioManager<Card>>),
    /// A test device, which plays to nowhere (CI has no sound card).
    Test(Box<AudioManager<MockBackend>>),
}

/// A preview that's playing.
pub(crate) enum Preview {
    /// From memory.
    Memory(StaticSoundHandle),
    /// Streamed from its file.
    Stream(StreamingSoundHandle<ReadError>),
}

impl Preview {
    pub(crate) fn state(&self) -> PlaybackState {
        match self {
            Self::Memory(h) => h.state(),
            Self::Stream(h) => h.state(),
        }
    }

    fn position(&self) -> f64 {
        match self {
            Self::Memory(h) => h.position(),
            Self::Stream(h) => h.position(),
        }
    }

    pub(crate) fn stop(&mut self) {
        self.stop_over(STOP_FADE);
    }

    /// Why it couldn't be played, once: a streamed sound's file is opened
    /// as it starts playing ([`LaterStream`]).
    pub(crate) fn pop_error(&mut self) -> Option<ReadError> {
        match self {
            Self::Memory(_) => None,
            Self::Stream(h) => h.pop_error(),
        }
    }

    /// Makes it this loud, over `fade`.
    pub(crate) fn set_volume(&mut self, volume: Decibels, fade: Duration) {
        let fade = Tween {
            duration: fade,
            ..Tween::default()
        };
        match self {
            Self::Memory(h) => h.set_volume(volume, fade),
            Self::Stream(h) => h.set_volume(volume, fade),
        }
    }

    /// Moves it this far to the left (-1) or right (1), over `fade`.
    pub(crate) fn set_pan(&mut self, pan: f32, fade: Duration) {
        let fade = Tween {
            duration: fade,
            ..Tween::default()
        };
        match self {
            Self::Memory(h) => h.set_panning(Panning(pan), fade),
            Self::Stream(h) => h.set_panning(Panning(pan), fade),
        }
    }

    /// Fades it in from silence, evenly to the ear: with another fading
    /// out as long ([`Self::fade_out`]), the two together stay as loud.
    pub(crate) fn fade_in(&mut self, volume: Decibels, fade: Duration) {
        let fade = Tween {
            duration: fade,
            easing: Easing::OutPowi(4),
            ..Tween::default()
        };
        match self {
            Self::Memory(h) => h.set_volume(volume, fade),
            Self::Stream(h) => h.set_volume(volume, fade),
        }
    }

    /// Fades it out as another fades in, and stops it.
    pub(crate) fn fade_out(&mut self, fade: Duration) {
        let fade = Tween {
            duration: fade,
            easing: Easing::InPowi(4),
            ..Tween::default()
        };
        match self {
            Self::Memory(h) => h.stop(fade),
            Self::Stream(h) => h.stop(fade),
        }
    }

    /// Stops it with a fade this long.
    pub(crate) fn stop_over(&mut self, fade: Duration) {
        let fade = Tween {
            duration: fade,
            ..Tween::default()
        };
        match self {
            Self::Memory(h) => h.stop(fade),
            Self::Stream(h) => h.stop(fade),
        }
    }
}

/// The sound device, and what the editor is previewing on it.
pub struct SoundDevice {
    /// The audio manager, if there's a device.
    manager: Option<Manager>,
    /// Whether the sound card is heard, if that's what it plays on.
    heard: Option<Heard>,
    /// The Editor track previews play on.
    editor: Option<TrackHandle>,
    /// The preview playing, if any.
    preview: Option<Preview>,
    /// Sounds being tried on their page, several at once.
    tries: Vec<Preview>,
    /// The game's sounds: its tracks, the listener and what's playing.
    pub(crate) game: Option<crate::game::GameTracks>,
}

impl std::fmt::Debug for SoundDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let device = match self.manager {
            Some(Manager::Card(_)) => "sound card",
            Some(Manager::Test(_)) => "test device",
            None => "silent",
        };
        f.debug_struct("SoundDevice")
            .field("device", &device)
            .field("previewing", &self.previewing())
            .finish()
    }
}

impl SoundDevice {
    /// Opens the sound card, or waits for there to be one. Fails (with a
    /// plain reason) only when it can't even wait: the caller then uses
    /// [`SoundDevice::silent`].
    pub fn open() -> Result<Self, String> {
        let manager = AudioManager::<Card>::new(AudioManagerSettings::default())
            .map_err(|e| format!("couldn't open the sound card ({e})"))?;
        Ok(Self::with(Manager::Card(Box::new(manager))))
    }

    /// A test device: everything works, and nothing is heard.
    pub fn for_tests() -> Self {
        let settings = AudioManagerSettings {
            backend_settings: MockBackendSettings {
                sample_rate: 48_000,
            },
            ..AudioManagerSettings::default()
        };
        // The test device can't fail to open; if it ever did, a silent
        // device is the safe stand-in.
        AudioManager::<MockBackend>::new(settings).map_or_else(
            |()| Self::silent(),
            |m| Self::with(Manager::Test(Box::new(m))),
        )
    }

    /// Has the test device play on by a moment.
    #[cfg(test)]
    pub(crate) fn process_for_tests(&mut self) {
        if let Some(Manager::Test(manager)) = &mut self.manager {
            manager.backend_mut().on_start_processing();
            manager.backend_mut().process();
        }
    }

    /// A device that plays nothing: when there's no sound card.
    pub fn silent() -> Self {
        Self {
            manager: None,
            heard: None,
            editor: None,
            preview: None,
            tries: Vec::new(),
            game: None,
        }
    }

    fn with(mut manager: Manager) -> Self {
        let editor = match &mut manager {
            Manager::Card(m) => m.add_sub_track(TrackBuilder::new()).ok(),
            Manager::Test(m) => m.add_sub_track(TrackBuilder::new()).ok(),
        };
        let game = crate::game::GameTracks::new(&mut manager);
        let heard = match &mut manager {
            Manager::Card(m) => Some(m.backend_mut().heard()),
            Manager::Test(_) => None,
        };
        Self {
            manager: Some(manager),
            heard,
            editor,
            preview: None,
            tries: Vec::new(),
            game,
        }
    }

    /// Whether nothing is heard for now: there's no sound card.
    pub fn is_silent(&self) -> bool {
        match &self.heard {
            Some(card) => !card.is_heard(),
            None => self.manager.is_none(),
        }
    }

    /// Uses the sound card as `output` says from now on.
    pub fn set_output(&mut self, output: Output) {
        if let Some(Manager::Card(manager)) = &mut self.manager {
            manager.backend_mut().set_output(output);
        }
    }

    /// Previews a clip on the Editor track, stopping any preview first.
    /// Silent devices do nothing. A long sound's file is opened as it
    /// starts playing, away from the frame: one that can't be is said by
    /// [`SoundDevice::preview_failure`].
    pub fn preview(&mut self, clip: &Clip) -> Result<(), String> {
        self.stop_preview();
        let Some(track) = self.editor.as_mut() else {
            return Ok(());
        };
        let preview = match &clip.samples {
            Samples::Memory(frames) => Preview::Memory(
                track
                    .play(memory_sound(clip.info, frames.clone()))
                    .map_err(|e| format!("couldn't play it ({e})"))?,
            ),
            Samples::Streamed(path) => Preview::Stream(
                track
                    .play(StreamingSoundData::from_decoder(LaterStream::new(
                        path,
                        clip.info,
                        (0, clip.info.frames),
                    )))
                    .map_err(|e| format!("couldn't play it ({e})"))?,
            ),
        };
        self.preview = Some(preview);
        Ok(())
    }

    /// Plays `clip` as `how` says on the Editor track, over what else is
    /// being tried there: a sound's page trying it.
    pub fn try_sound(&mut self, clip: &Clip, how: &crate::game::How) -> Result<(), String> {
        self.tries.retain(|t| t.state() != PlaybackState::Stopped);
        if let Some(track) = self.editor.as_mut()
            && self.tries.len() < crate::game::MAX_PLAYING
        {
            self.tries.push(crate::game::start(track, clip, how)?);
        }
        Ok(())
    }

    /// Whether something is being tried.
    pub fn trying(&self) -> bool {
        self.tries
            .iter()
            .any(|t| t.state() != PlaybackState::Stopped)
    }

    /// How far the last thing tried has played, in seconds from the first
    /// of its part that plays.
    pub fn tried_position(&self) -> Option<f64> {
        self.tries
            .last()
            .filter(|t| t.state() != PlaybackState::Stopped)
            .map(Preview::position)
    }

    /// Stops the preview, and what's being tried, with a short fade so
    /// they don't click.
    pub fn stop_preview(&mut self) {
        for mut one in self.tries.drain(..) {
            one.stop();
        }
        if let Some(mut preview) = self.preview.take() {
            preview.stop();
        }
    }

    /// Why the preview couldn't be played, if it couldn't, once: a long
    /// sound's file is opened as it starts playing, away from the frame.
    pub fn preview_failure(&mut self) -> Option<String> {
        self.preview
            .as_mut()
            .and_then(Preview::pop_error)
            .map(|why| why.to_string())
    }

    /// Whether a preview is playing.
    pub fn previewing(&self) -> bool {
        self.preview
            .as_ref()
            .is_some_and(|p| p.state() != PlaybackState::Stopped)
    }

    /// How far the preview has played, in seconds, while it plays.
    pub fn preview_position(&self) -> Option<f64> {
        self.preview
            .as_ref()
            .filter(|p| p.state() != PlaybackState::Stopped)
            .map(Preview::position)
    }
}

/// A clip in memory, as Kira's sound data.
pub(crate) fn memory_sound(info: ClipInfo, frames: std::sync::Arc<[Frame]>) -> StaticSoundData {
    StaticSoundData {
        sample_rate: info.sample_rate,
        frames,
        settings: StaticSoundSettings::default(),
        slice: None,
    }
}

/// A long sound, read from its file as it plays.
pub(crate) struct FileStream {
    decoder: Decoder<BufReader<Reading>>,
    info: ClipInfo,
    /// The frame it has reached.
    at: u64,
}

impl FileStream {
    /// Opens the file measured as `info`, as carefully as when it was
    /// measured (`read::open`). A file changed since (another rate or
    /// channels) is refused: Kira would play it as measured.
    pub(crate) fn open(path: &Path, info: ClipInfo) -> Result<Self, ReadError> {
        let decoder = Decoder::new(crate::read::open(path)?)?;
        let now = decoder.info_with(info.frames);
        if (now.sample_rate, now.channels) != (info.sample_rate, info.channels) {
            return Err(ReadError::Damaged(
                "it changed since it was read: look at it in the Library again".into(),
            ));
        }
        Ok(Self {
            decoder,
            info,
            at: 0,
        })
    }
}

impl kira::sound::streaming::Decoder for FileStream {
    type Error = ReadError;

    fn sample_rate(&self) -> u32 {
        self.info.sample_rate
    }

    fn num_frames(&self) -> usize {
        usize::try_from(self.info.frames).unwrap_or(usize::MAX)
    }

    fn decode(&mut self) -> Result<Vec<Frame>, Self::Error> {
        let mut out = Vec::new();
        self.decoder.next_chunk(&mut out)?;
        // Shorter than when it was measured (the file changed): silence up
        // to the measured length, as Kira keeps asking until then and
        // would never stop.
        if out.is_empty() && self.at < self.info.frames {
            let left = (self.info.frames - self.at).min(4096);
            out.resize(usize::try_from(left).unwrap_or(4096), Frame::ZERO);
        }
        self.at += out.len() as u64;
        Ok(out)
    }

    fn seek(&mut self, index: usize) -> Result<usize, Self::Error> {
        let at = self.decoder.seek(index as u64)?;
        self.at = at;
        Ok(usize::try_from(at).unwrap_or(index))
    }
}

/// A long sound, read from its file as it plays: opened when Kira first
/// asks it for frames, on Kira's own decoding thread, not where the sound
/// is started. Opening checks the file as carefully as when it was
/// measured, which for an Ogg file walks every page of it
/// ([`crate::vorbis_check`]): far too slow for the frame.
/// A file that can't be opened says why once (Kira hands it to
/// the sound's handle, and stops the sound) and is silence after.
pub(crate) struct LaterStream {
    path: PathBuf,
    info: ClipInfo,
    /// The part of it that plays: its first frame, and the one after its
    /// last. Kira counts its frames from that first one.
    part: (u64, u64),
    state: Opening,
}

/// Where a [`LaterStream`] is.
enum Opening {
    /// Not opened yet: it will start at this frame.
    Waiting(u64),
    Open(FileStream),
    /// It couldn't be opened: silence, from this frame to the end.
    Failed(u64),
}

impl LaterStream {
    /// The file at `path`, measured as `info`, to open when it plays: only
    /// the frames of `part`.
    pub(crate) fn new(path: &Path, info: ClipInfo, part: (u64, u64)) -> Self {
        let to = part.1.min(info.frames);
        Self {
            path: path.to_path_buf(),
            info,
            part: (part.0.min(to), to),
            state: Opening::Waiting(0),
        }
    }

    /// Opens the file at the frame it was asked to start at.
    fn open(&self, from: u64) -> Result<FileStream, ReadError> {
        use kira::sound::streaming::Decoder as _;
        let mut stream = FileStream::open(&self.path, self.info)?;
        let from = self.part.0 + from;
        if from > 0 {
            stream.seek(usize::try_from(from).unwrap_or(usize::MAX))?;
        }
        Ok(stream)
    }

    /// How many frames of it play.
    fn length(&self) -> u64 {
        self.part.1 - self.part.0
    }
}

impl kira::sound::streaming::Decoder for LaterStream {
    type Error = ReadError;

    fn sample_rate(&self) -> u32 {
        self.info.sample_rate
    }

    fn num_frames(&self) -> usize {
        usize::try_from(self.length()).unwrap_or(usize::MAX)
    }

    fn decode(&mut self) -> Result<Vec<Frame>, Self::Error> {
        if let Opening::Waiting(from) = self.state {
            match self.open(from) {
                Ok(stream) => self.state = Opening::Open(stream),
                Err(why) => {
                    self.state = Opening::Failed(from);
                    return Err(why);
                }
            }
        }
        match &mut self.state {
            Opening::Open(stream) => stream.decode(),
            // Up to the measured length, as Kira asks until then.
            Opening::Waiting(at) | Opening::Failed(at) => {
                let left = (self.part.1 - self.part.0).saturating_sub(*at).min(4096);
                *at += left;
                Ok(vec![Frame::ZERO; usize::try_from(left).unwrap_or(4096)])
            }
        }
    }

    fn seek(&mut self, index: usize) -> Result<usize, Self::Error> {
        match &mut self.state {
            Opening::Open(stream) => {
                let first = usize::try_from(self.part.0).unwrap_or(usize::MAX);
                let at = stream.seek(index.saturating_add(first))?;
                Ok(at.saturating_sub(first))
            }
            // Kira takes this as where the frames it's handed next start.
            Opening::Waiting(at) | Opening::Failed(at) => {
                *at = (index as u64).min(self.part.1 - self.part.0);
                Ok(usize::try_from(*at).unwrap_or(index))
            }
        }
    }
}

/// The device is opened on a worker and handed to the app, so it must be
/// able to move between threads.
const _: fn() = || {
    fn sendable<T: Send>() {}
    sendable::<SoundDevice>();
};

/// The speed test's sound (the editor's File › Speed test…): `sounds`
/// two-second tones playing at once on a device that plays to nowhere,
/// mixed for one second of sound in the blocks a sound card asks for, as
/// fast as the computer can: the mixing's time for one game frame of
/// sound (a sixtieth of a second), in milliseconds. None if the sounds
/// couldn't start.
pub fn time_mixing(sounds: usize) -> Option<f64> {
    let rate = 48_000u32;
    let tone: Vec<kira::Frame> = (0..2 * rate)
        .map(|n| {
            let v = 0.2 * (n as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin();
            kira::Frame { left: v, right: v }
        })
        .collect();
    let clip = crate::Clip {
        info: crate::ClipInfo {
            format: crate::Format::Wav,
            sample_rate: rate,
            channels: 1,
            frames: tone.len() as u64,
        },
        overview: std::sync::Arc::default(),
        samples: crate::Samples::Memory(tone.into()),
    };
    let mut device = SoundDevice::for_tests();
    for n in 0..sounds {
        let how = crate::game::How {
            volume: 0.5,
            pan: (n % 5) as f32 * 0.5 - 1.0,
            ..crate::game::How::default()
        };
        device.play_sound(&clip, &how).ok()?;
    }
    let Some(Manager::Test(manager)) = &mut device.manager else {
        return None;
    };
    let backend = manager.backend_mut();
    // The sounds start at the first block.
    backend.on_start_processing();
    backend.process();
    // A block is 128 frames: a second of sound is 375 of them.
    let start = std::time::Instant::now();
    for _ in 0..375 {
        backend.on_start_processing();
        backend.process();
    }
    Some(start.elapsed().as_secs_f64() * 1000.0 / 60.0)
}
