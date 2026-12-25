//! The sound card: opened as a project asks, followed when it changes or goes,
//! and done without while there's none. With no card the sounds play on
//! unheard, so they end when they should and music is where it would be once
//! there's a card again.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, DeviceId, ErrorKind, Stream, StreamConfig, SupportedBufferSize};
use kira::backend::cpal::cpal;
use kira::backend::{Backend, Renderer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long sounds wait before they're heard: shorter answers sooner, and
/// longer never crackles on a slow computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wait {
    /// 5 thousandths of a second.
    Short,
    /// As the system has it.
    #[default]
    Normal,
    /// 50 thousandths of a second.
    Long,
}

/// How the sound card is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// Samples a second: none is the card's own.
    pub rate: Option<u32>,
    /// How long sounds wait.
    pub wait: Wait,
    /// Whether it goes on in what's left when the headphones are pulled out,
    /// and follows the player to another. If not, it's quiet until they're
    /// back.
    pub goes_on: bool,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            rate: None,
            wait: Wait::Normal,
            goes_on: true,
        }
    }
}

/// The rate sounds play on at while there's no card.
const UNHEARD_RATE: u32 = 48_000;
/// How often a card is looked after: whether it's still the one to use.
const LOOKS_EVERY: Duration = Duration::from_millis(500);
/// How often one is looked for when there's none.
const TRIES_EVERY: Duration = Duration::from_secs(1);
/// How often sounds are played on unheard.
const UNHEARD_EVERY: Duration = Duration::from_millis(10);

/// The sound card, for the mixer to be heard on.
#[derive(Debug)]
pub(crate) struct Card {
    asked: Arc<Asked>,
    keeper: Option<JoinHandle<()>>,
}

/// What's asked of the thread that keeps the card, and what it says.
#[derive(Debug)]
struct Asked {
    output: Mutex<Output>,
    closing: AtomicBool,
    /// Whether anything can be heard.
    heard: AtomicBool,
}

impl Asked {
    fn output(&self) -> Output {
        *self.output.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Card {
    /// Uses the card as `output` says from now on.
    pub(crate) fn set_output(&self, output: Output) {
        let mut now = self
            .asked
            .output
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *now != output {
            *now = output;
            if let Some(keeper) = &self.keeper {
                keeper.thread().unpark();
            }
        }
    }

    /// Tells whether it's heard, wherever the card itself is.
    pub(crate) fn heard(&self) -> Heard {
        Heard(Arc::clone(&self.asked))
    }
}

/// Tells whether a sound card is heard.
#[derive(Debug)]
pub(crate) struct Heard(Arc<Asked>);

impl Heard {
    /// Whether there's a card to be heard on for now.
    pub(crate) fn is_heard(&self) -> bool {
        self.0.heard.load(Ordering::Relaxed)
    }
}

impl Backend for Card {
    type Settings = Output;
    type Error = std::io::Error;

    fn setup(output: Output, _: usize) -> Result<(Self, u32), std::io::Error> {
        let asked = Asked {
            output: Mutex::new(output),
            closing: AtomicBool::new(false),
            heard: AtomicBool::new(false),
        };
        let card = Self {
            asked: Arc::new(asked),
            keeper: None,
        };
        Ok((card, UNHEARD_RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), std::io::Error> {
        let (opened, tried) = std::sync::mpsc::channel();
        let asked = Arc::clone(&self.asked);
        let keeper = std::thread::Builder::new()
            .name("sound card".into())
            .spawn(move || {
                let mut keeper = Keeper::new(renderer, &asked);
                keeper.look_after();
                // Said once it's known whether anything is heard.
                let _ = opened.send(());
                while !asked.closing.load(Ordering::Relaxed) {
                    std::thread::park_timeout(keeper.rests());
                    keeper.look_after();
                }
            })?;
        self.keeper = Some(keeper);
        let _ = tried.recv();
        Ok(())
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        self.asked.closing.store(true, Ordering::Relaxed);
        if let Some(keeper) = self.keeper.take() {
            keeper.thread().unpark();
        }
    }
}

/// Keeps a card playing: on a thread of its own, as a stream stays on the one
/// it was made on.
struct Keeper<'a> {
    asked: &'a Asked,
    /// The mixer. The card's own thread has it while there is one, so it
    /// never waits for it.
    mixer: Arc<Mutex<Renderer>>,
    output: Output,
    rate: u32,
    playing: Option<Playing>,
    /// The first card used, gone back to when it doesn't go on in another.
    first: Option<DeviceId>,
    looked: Option<Instant>,
    /// Since when nothing was heard, and the part of a sample left over.
    unheard: (Instant, f64),
    scratch: Vec<f32>,
}

/// A card playing.
struct Playing {
    /// Plays for as long as it's kept.
    _stream: Stream,
    id: Option<DeviceId>,
    /// The card's own rate when it was opened.
    own_rate: u32,
    lost: Arc<AtomicBool>,
}

impl<'a> Keeper<'a> {
    fn new(mixer: Renderer, asked: &'a Asked) -> Self {
        Self {
            asked,
            mixer: Arc::new(Mutex::new(mixer)),
            output: asked.output(),
            rate: UNHEARD_RATE,
            playing: None,
            first: None,
            looked: None,
            unheard: (Instant::now(), 0.0),
            scratch: Vec::new(),
        }
    }

    /// How long until it looks again.
    fn rests(&self) -> Duration {
        if self.playing.is_some() {
            LOOKS_EVERY
        } else {
            UNHEARD_EVERY
        }
    }

    /// Lets go of a card that's gone, or isn't the one to use any more, looks
    /// for one when there's none, and plays on unheard without.
    fn look_after(&mut self) {
        let output = self.asked.output();
        if output != self.output {
            self.output = output;
            self.stop();
            self.looked = None;
        }
        if self.playing.as_ref().is_some_and(|p| self.is_done(p)) {
            self.stop();
            self.looked = None;
        }
        if self.playing.is_none() {
            let due = self.looked.is_none_or(|at| at.elapsed() >= TRIES_EVERY);
            if due {
                self.looked = Some(Instant::now());
                self.playing = self.open();
            }
        }
        if self.playing.is_none() {
            self.play_unheard();
        }
        let heard = self.playing.is_some();
        self.asked.heard.store(heard, Ordering::Relaxed);
    }

    /// Whether the card playing is gone, or another is the one to use.
    fn is_done(&self, playing: &Playing) -> bool {
        if playing.lost.load(Ordering::Relaxed) {
            return true;
        }
        if !self.output.goes_on {
            return false;
        }
        // None for now, as while one is being changed: this one plays on.
        let Some(now) = cpal::default_host().default_output_device() else {
            return false;
        };
        let another = now.id().is_ok_and(|id| Some(id) != playing.id);
        let rate = now.default_output_config().map(|c| c.sample_rate());
        another || rate.is_ok_and(|rate| rate != playing.own_rate)
    }

    fn stop(&mut self) {
        self.playing = None;
        self.unheard = (Instant::now(), 0.0);
    }

    /// The card to use: the player's own, or the first one again when it
    /// doesn't go on in another.
    fn device(&self) -> Option<Device> {
        let host = cpal::default_host();
        match &self.first {
            Some(first) if !self.output.goes_on => host.device_by_id(first),
            _ => host.default_output_device(),
        }
    }

    /// Opens the card, as asked or, where it can't be, as it is by itself.
    fn open(&mut self) -> Option<Playing> {
        let device = self.device()?;
        let own = device.default_output_config().ok()?;
        let id = device.id().ok();
        for config in tries(self.output, own.config(), *own.buffer_size()) {
            if let Some((stream, lost)) = self.start(&device, config) {
                if self.first.is_none() || self.output.goes_on {
                    self.first.clone_from(&id);
                }
                return Some(Playing {
                    _stream: stream,
                    id,
                    own_rate: own.sample_rate(),
                    lost,
                });
            }
        }
        None
    }

    /// Starts `device` playing as `config` says, and a flag for when it's
    /// lost: none when it can't.
    fn start(
        &mut self,
        device: &Device,
        config: StreamConfig,
    ) -> Option<(Stream, Arc<AtomicBool>)> {
        self.set_rate(config.sample_rate);
        let mixer = Arc::clone(&self.mixer);
        let lost = Arc::new(AtomicBool::new(false));
        let gone = Arc::clone(&lost);
        let fill = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| match mixer.try_lock() {
            Ok(mut mixer) => {
                mixer.on_start_processing();
                mixer.process(out, config.channels);
            }
            Err(_) => out.fill(0.0),
        };
        let trouble = move |error: cpal::Error| {
            // A sample late now and then isn't a card that's gone.
            if matches!(
                error.kind(),
                ErrorKind::DeviceNotAvailable
                    | ErrorKind::StreamInvalidated
                    | ErrorKind::BackendError
            ) {
                gone.store(true, Ordering::Relaxed);
            }
        };
        let stream = device
            .build_output_stream(config, fill, trouble, None)
            .ok()?;
        stream.play().ok()?;
        Some((stream, lost))
    }

    /// The mixer makes `rate` samples a second from now on.
    fn set_rate(&mut self, rate: u32) {
        if rate != self.rate {
            self.rate = rate;
            self.mixer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .on_change_sample_rate(rate);
        }
    }

    /// Plays on by the time that's passed, to nobody.
    fn play_unheard(&mut self) {
        let (since, left) = self.unheard;
        let now = Instant::now();
        let passed = now.duration_since(since).min(TRIES_EVERY * 2);
        let samples = passed.as_secs_f64() * f64::from(self.rate) + left;
        self.unheard = (now, samples.fract());
        self.scratch.resize(samples as usize * 2, 0.0);
        if let Ok(mut mixer) = self.mixer.try_lock() {
            mixer.on_start_processing();
            mixer.process(&mut self.scratch, 2);
        }
    }
}

/// The ways to try a card that's `own` by itself, best first: as `output`
/// asks, then without its rate, then as the card is.
fn tries(output: Output, own: StreamConfig, sizes: SupportedBufferSize) -> Vec<StreamConfig> {
    let at = |rate: u32| {
        let thousandths = match output.wait {
            Wait::Short => 5,
            Wait::Normal => {
                return StreamConfig {
                    sample_rate: rate,
                    ..own
                };
            }
            Wait::Long => 50,
        };
        let samples = rate * thousandths / 1000;
        let samples = match sizes {
            SupportedBufferSize::Range { min, max } if min <= max => samples.clamp(min, max),
            _ => samples,
        };
        StreamConfig {
            sample_rate: rate,
            buffer_size: BufferSize::Fixed(samples),
            ..own
        }
    };
    let mut all = vec![
        at(output.rate.unwrap_or(own.sample_rate)),
        at(own.sample_rate),
        own,
    ];
    all.dedup();
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::sound::PlaybackState;
    use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};
    use kira::{AudioManager, AudioManagerSettings, Frame};

    const OWN: StreamConfig = StreamConfig {
        channels: 2,
        sample_rate: 44_100,
        buffer_size: BufferSize::Default,
    };

    #[test]
    fn a_card_is_tried_as_asked_first_and_as_it_is_last() {
        let any = SupportedBufferSize::Unknown;
        assert_eq!(tries(Output::default(), OWN, any), [OWN]);
        let asked = Output {
            rate: Some(48_000),
            wait: Wait::Long,
            ..Output::default()
        };
        let all = tries(asked, OWN, any);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].sample_rate, 48_000);
        assert_eq!(all[0].buffer_size, BufferSize::Fixed(2400));
        assert_eq!(all[1].sample_rate, 44_100);
        assert_eq!(all[1].buffer_size, BufferSize::Fixed(2205));
        assert_eq!(all[2], OWN);
        // No smaller or larger than the card can.
        let short = Output {
            wait: Wait::Short,
            ..Output::default()
        };
        let sizes = SupportedBufferSize::Range { min: 480, max: 960 };
        assert_eq!(
            tries(short, OWN, sizes)[0].buffer_size,
            BufferSize::Fixed(480)
        );
        let nonsense = SupportedBufferSize::Range { min: 9, max: 1 };
        assert_eq!(
            tries(short, OWN, nonsense)[0].buffer_size,
            BufferSize::Fixed(220)
        );
    }

    /// With a card or none, as on the machines the checks run on: a sound
    /// ends when it should, and the card used another way plays on.
    #[test]
    fn sounds_end_with_a_card_or_none() {
        let settings = AudioManagerSettings::<Card>::default();
        let mut manager = AudioManager::<Card>::new(settings).unwrap();
        let sound = StaticSoundData {
            sample_rate: 48_000,
            frames: vec![Frame::ZERO; 4_800].into(),
            settings: StaticSoundSettings::new(),
            slice: None,
        };
        for output in [
            Output::default(),
            Output {
                rate: Some(44_100),
                wait: Wait::Short,
                goes_on: false,
            },
        ] {
            manager.backend_mut().set_output(output);
            let playing = manager.play(sound.clone()).unwrap();
            let since = Instant::now();
            while playing.state() != PlaybackState::Stopped {
                assert!(since.elapsed() < Duration::from_secs(20), "it never ended");
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(since.elapsed() >= Duration::from_millis(60), "too soon");
        }
    }
}
