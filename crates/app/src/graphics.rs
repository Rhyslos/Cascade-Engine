//! The graphics a game's window draws with: which modes to try and in what
//! order, choosing a card, trying it out, and remembering on each computer
//! what didn't work, so the next start doesn't try it again.

use eframe::egui_wgpu;
use eframe::wgpu;
use game::bridge::Window;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A way of drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mode {
    /// Windows' own, and the quickest on most computers.
    #[serde(rename = "directx-12")]
    DirectX12,
    /// For cards whose DirectX 12 fails.
    Vulkan,
    /// For older cards.
    #[serde(rename = "opengl")]
    OpenGl,
    /// Drawn by the processor, with no graphics card: slower, the same look.
    Compatibility,
}

/// Whether `adapter` is no graphics card, but the processor drawing in its
/// place.
pub(crate) fn is_without_a_card(adapter: &wgpu::Adapter) -> bool {
    adapter.get_info().device_type == wgpu::DeviceType::Cpu
}

impl Mode {
    /// All of them, in the order that suits most computers.
    pub(crate) const ALL: [Self; 4] = [
        Self::DirectX12,
        Self::Vulkan,
        Self::OpenGl,
        Self::Compatibility,
    ];

    /// Its name, as people read it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::DirectX12 => "DirectX 12",
            Self::Vulkan => "Vulkan",
            Self::OpenGl => "OpenGL",
            Self::Compatibility => "Compatibility",
        }
    }

    /// Its name on the command line and in files.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::DirectX12 => "directx-12",
            Self::Vulkan => "vulkan",
            Self::OpenGl => "opengl",
            Self::Compatibility => "compatibility",
        }
    }

    /// The one `word` names.
    pub(crate) fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }

    /// The one a player chose, by its option's name in game code.
    pub(crate) fn chosen(option: &str) -> Option<Self> {
        match option {
            "DirectX12" => Some(Self::DirectX12),
            "Vulkan" => Some(Self::Vulkan),
            "OpenGL" => Some(Self::OpenGl),
            "Compatibility" => Some(Self::Compatibility),
            _ => None,
        }
    }

    /// Where the graphics library looks for its cards.
    fn backends(self) -> wgpu::Backends {
        match self {
            Self::DirectX12 => wgpu::Backends::DX12,
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::OpenGl => wgpu::Backends::GL,
            // Windows has one of its own; elsewhere, whichever is there.
            Self::Compatibility if cfg!(windows) => wgpu::Backends::DX12,
            Self::Compatibility => wgpu::Backends::VULKAN | wgpu::Backends::GL,
        }
    }
}

/// Which of a computer's cards to draw with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Card {
    /// The one the screen is on, as Windows lists it first.
    #[default]
    First,
    /// The one that uses the least power.
    Saving,
    /// The fastest.
    Fastest,
}

/// When a game may be drawn by the processor, with no graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NoCard {
    /// Never: it says it can't be played instead.
    Never,
    /// When nothing else draws.
    #[default]
    IfNeeded,
    /// Always, to see how it does.
    Always,
}

/// What a project says of the graphics its game draws with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// The modes to try, in order: none written means all but
    /// Compatibility, in the order that suits most computers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) order: Vec<Mode>,
    pub(crate) compatibility: NoCard,
    /// Whether a mode that failed on a computer is passed over there.
    pub(crate) remember: bool,
    pub(crate) card: Card,
    /// Whether the game draws again if its card stops, rather than closing.
    pub(crate) recover: bool,
    pub(crate) vsync: Vsync,
    /// The most frames a second: 0 for no limit.
    pub(crate) most_frames: u32,
    /// The most while another window is in front: 0 for no limit.
    pub(crate) most_away: u32,
    /// How many frames may wait to be shown, 1 to 3.
    pub(crate) frames_ahead: u32,
    /// Whether things are drawn on their way from one tick to the next.
    pub(crate) between_ticks: bool,
    /// The biggest sheet pictures share, in pixels a side.
    pub(crate) biggest_sheet: u32,
    /// How much of the card's memory pictures may take before those the level
    /// doesn't show are let go, in megabytes: 0 for no limit.
    pub(crate) pictures_kept: u32,
    /// Whether what a player chose on the options screen counts.
    pub(crate) players_choose: bool,
}

/// The sheets a project can choose between.
pub(crate) const SHEETS: [u32; 3] = [4096, 8192, 16384];
/// The most megabytes of pictures a project can say.
pub(crate) const MOST_KEPT: u32 = 16_384;

/// The most frames a second a limit can say.
pub(crate) const MOST_FRAMES: u32 = 1000;

impl Default for Settings {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            compatibility: NoCard::default(),
            remember: true,
            card: Card::default(),
            recover: true,
            vsync: Vsync::default(),
            most_frames: 0,
            most_away: 15,
            frames_ahead: 1,
            between_ticks: false,
            biggest_sheet: SHEETS[1],
            pictures_kept: 0,
            players_choose: true,
        }
    }
}

impl Settings {
    /// Whether everything is as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// These with what a player `chose` in place of the project's own, where
    /// they chose.
    pub(crate) fn chosen_by(&self, chose: &Window) -> Self {
        let mut now = self.clone();
        match chose.vertical_sync {
            Some(false) => now.vsync = Vsync::Off,
            Some(true) if now.vsync == Vsync::Off => now.vsync = Vsync::On,
            _ => {}
        }
        if let Some(most) = chose.most_frames {
            now.most_frames = most;
        }
        now
    }

    /// The modes to try for a player who `chose`: theirs first, and the
    /// others if it fails.
    pub(crate) fn modes_for(&self, chose: &Window) -> Vec<Mode> {
        let mut modes = self.modes();
        if let Some(mode) = Mode::chosen(&chose.graphics) {
            modes.retain(|m| *m != mode);
            modes.insert(0, mode);
        }
        modes
    }

    /// How long a frame lasts at least, `away` while another window is in
    /// front; none has no limit.
    pub(crate) fn shortest_frame(&self, away: bool) -> Option<Duration> {
        let within = |most: u32| (most > 0).then(|| most.min(MOST_FRAMES));
        let mut most = within(self.most_frames);
        if away && let Some(fewer) = within(self.most_away) {
            most = Some(most.map_or(fewer, |m| m.min(fewer)));
        }
        most.map(|most| Duration::from_secs_f64(1.0 / f64::from(most)))
    }

    /// The modes to try, in order.
    pub(crate) fn modes(&self) -> Vec<Mode> {
        let asked = if self.order.is_empty() {
            &Mode::ALL[..]
        } else {
            &self.order
        };
        let mut modes: Vec<Mode> = Vec::new();
        for mode in asked {
            if *mode != Mode::Compatibility && !modes.contains(mode) {
                modes.push(*mode);
            }
        }
        match self.compatibility {
            NoCard::Never => {}
            NoCard::IfNeeded => modes.push(Mode::Compatibility),
            NoCard::Always => modes = vec![Mode::Compatibility],
        }
        modes
    }
}

/// The place in `kinds` of the card to draw with in `mode`: a real one, but
/// in Compatibility, where it's the processor's own.
fn choose(kinds: &[wgpu::DeviceType], mode: Mode, card: Card) -> Option<usize> {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
    let rank = |kind: wgpu::DeviceType| match (card, kind) {
        (Card::Saving, IntegratedGpu) | (Card::Fastest, DiscreteGpu) => 0,
        (Card::First, _) => 0,
        (Card::Saving, DiscreteGpu) => 2,
        _ => 1,
    };
    let processor = mode == Mode::Compatibility;
    (0..kinds.len())
        .filter(|n| (kinds[*n] == Cpu) == processor)
        .min_by_key(|n| rank(kinds[*n]))
}

/// A card and its driver, in words: another driver is another card, as what
/// failed with the last one may work with it.
fn known_as(info: &wgpu::AdapterInfo) -> String {
    format!("{} | {} {}", info.name, info.driver, info.driver_info)
}

/// What this computer is known to do, kept beside the player's settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Remembered {
    /// The mode being tried: still written when the game starts again only
    /// if it crashed trying.
    trying: Option<Tried>,
    /// The modes that failed, each with its card.
    failed: Vec<Tried>,
}

/// A mode tried with a card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Tried {
    mode: Mode,
    /// The card and its driver; none when it failed before one was found.
    #[serde(default)]
    card: String,
}

/// The file what's remembered is kept in.
const FILE: &str = "graphics.toml";
/// The biggest file read.
const MAX_BYTES: usize = 64 * 1024;

/// What's remembered, and where.
#[derive(Debug, Clone, Default)]
pub(crate) struct Memory {
    /// The folder it's kept in: none remembers only while the game runs.
    folder: Option<PathBuf>,
    now: Remembered,
}

impl Memory {
    /// What's remembered in `folder`. A mode the game crashed in the last
    /// time it started counts as failed.
    pub(crate) fn open(folder: Option<&Path>) -> Self {
        let mut now: Remembered = folder
            .and_then(|f| crate::files::read_text(&f.join(FILE), MAX_BYTES).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        if let Some(crashed) = now.trying.take()
            && !now.failed.contains(&crashed)
        {
            now.failed.push(crashed);
        }
        Self {
            folder: folder.map(Path::to_path_buf),
            now,
        }
    }

    fn keep(&self) {
        // What can't be kept is only tried again next time.
        if let (Some(folder), Ok(text)) = (&self.folder, toml::to_string(&self.now)) {
            let _ = crate::files::write_whole(&folder.join(FILE), text);
        }
    }

    /// `mode` is about to be tried with `card`.
    fn trying(&mut self, mode: Mode, card: &str) {
        let card = card.to_string();
        self.now.trying = Some(Tried { mode, card });
        self.keep();
    }

    /// What was being tried drew as it should.
    pub(crate) fn worked(&mut self) {
        if let Some(tried) = self.now.trying.take() {
            self.now.failed.retain(|f| f.mode != tried.mode);
        }
        self.keep();
    }

    /// The game ended before what was being tried was seen to work, and not
    /// because of it: nothing is known of it.
    pub(crate) fn never_mind(&mut self) {
        if self.now.trying.take().is_some() {
            self.keep();
        }
    }

    /// `mode` didn't draw.
    pub(crate) fn failed(&mut self, mode: Mode) {
        let tried = self.now.trying.take().filter(|t| t.mode == mode);
        let tried = tried.unwrap_or(Tried {
            mode,
            card: String::new(),
        });
        self.now.failed.retain(|f| f.mode != mode);
        self.now.failed.push(tried);
        self.keep();
    }

    /// Whether `mode` failed with `card` before.
    fn has_failed(&self, mode: Mode, card: &str) -> bool {
        self.now
            .failed
            .iter()
            .any(|f| f.mode == mode && f.card == card)
    }
}

/// A card that draws, tried and ready for a window.
pub(crate) struct Ready {
    pub(crate) mode: Mode,
    /// The card's name.
    pub(crate) card: String,
    setup: egui_wgpu::WgpuSetupExisting,
    trouble: Trouble,
}

/// What goes wrong with a card while it draws.
#[derive(Debug, Clone)]
pub(crate) struct Trouble {
    device: wgpu::Device,
    lost: Arc<AtomicBool>,
    said: Arc<Mutex<Option<String>>>,
}

impl Trouble {
    /// Hears of everything that goes wrong with `device`, in place of
    /// stopping the program.
    fn heard_from(device: &wgpu::Device) -> Self {
        let trouble = Self {
            device: device.clone(),
            lost: Arc::default(),
            said: Arc::default(),
        };
        let (lost, said) = (trouble.lost.clone(), trouble.said.clone());
        device.set_device_lost_callback(move |_, why| {
            *said.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
            lost.store(true, Ordering::Release);
        });
        let said = trouble.said.clone();
        device.on_uncaptured_error(Arc::new(move |error| {
            *said.lock().unwrap_or_else(PoisonError::into_inner) = Some(error.to_string());
        }));
        trouble
    }

    /// Whether the card has gone: its driver stopped or was updated.
    pub(crate) fn is_lost(&self) -> bool {
        // A card that went only says so when it's asked for its news.
        let _ = self.device.poll(wgpu::PollType::Poll);
        self.lost.load(Ordering::Acquire)
    }

    /// What last went wrong, once.
    pub(crate) fn take(&self) -> Option<String> {
        self.said
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// How a window shows its frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Vsync {
    /// As soon as they're made: they can tear.
    Off,
    /// Each waits for the screen, so none tears.
    #[default]
    On,
    /// The newest made as the screen is ready: none tears and none waits,
    /// where the card can.
    Quick,
}

impl Vsync {
    /// The way of showing frames that does it, of those a window `can`.
    pub(crate) fn of(self, can: &[wgpu::PresentMode]) -> wgpu::PresentMode {
        match self {
            Self::Off => wgpu::PresentMode::AutoNoVsync,
            Self::Quick if can.contains(&wgpu::PresentMode::Mailbox) => wgpu::PresentMode::Mailbox,
            Self::On | Self::Quick => wgpu::PresentMode::AutoVsync,
        }
    }
}

impl Ready {
    /// What to draw with, and what goes wrong with it.
    pub(crate) fn take(self) -> (egui_wgpu::WgpuSetupExisting, Trouble) {
        (self.setup, self.trouble)
    }
}

/// The modes this computer has a card for, each with the card's name: asked,
/// not tried.
pub(crate) fn on_this_computer() -> Vec<(Mode, String)> {
    let mut found = Vec::new();
    for mode in Mode::ALL {
        // One without a driver may stop rather than answer.
        let cards = std::panic::catch_unwind(|| {
            let instance = instance(mode);
            let cards = pollster::block_on(instance.enumerate_adapters(mode.backends()));
            cards
                .iter()
                .map(wgpu::Adapter::get_info)
                .collect::<Vec<_>>()
        });
        let cards = cards.unwrap_or_default();
        let kinds: Vec<_> = cards.iter().map(|c| c.device_type).collect();
        if let Some(n) = choose(&kinds, mode, Card::First) {
            found.push((mode, cards[n].name.clone()));
        }
    }
    found
}

/// The name of a way of drawing the graphics library calls `backend`.
pub(crate) fn name_of(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Dx12 => Mode::DirectX12.name(),
        wgpu::Backend::Vulkan => Mode::Vulkan.name(),
        wgpu::Backend::Gl => Mode::OpenGl.name(),
        _ => "Another",
    }
}

fn instance(mode: Mode) -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: mode.backends(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// Finds a card to draw with: the first of `modes` that draws a small
/// picture right, those that failed before passed over. When all of them
/// did, each is tried again.
pub(crate) fn find(modes: &[Mode], card: Card, memory: &mut Memory) -> Result<Ready, String> {
    let mut why = Vec::new();
    for again in [false, true] {
        for mode in modes {
            match try_out(*mode, card, memory, again) {
                Ok(ready) => return Ok(ready),
                Err(words) if again => why.push(format!("{}: {words}", mode.name())),
                Err(_) => {}
            }
        }
    }
    Err(format!(
        "no graphics on this computer could draw it ({})",
        why.join("; ")
    ))
}

/// Tries `mode`: finds its card, and draws a small picture with it that's
/// read back. One that failed before isn't tried, unless `again`.
fn try_out(mode: Mode, card: Card, memory: &mut Memory, again: bool) -> Result<Ready, String> {
    // A driver can go wrong in ways the library stops the program for.
    let tried = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        open(mode, card, memory, again)
    }));
    match tried {
        Ok(Ok(ready)) => Ok(ready),
        Ok(Err(Unready::Passed)) => Err("it failed before".to_string()),
        Ok(Err(Unready::NoCard)) => Err("no card for it".to_string()),
        Ok(Err(Unready::Broke(why))) => {
            memory.failed(mode);
            Err(why)
        }
        Err(_) => {
            memory.failed(mode);
            Err("its driver stopped".to_string())
        }
    }
}

/// Why a mode can't be used.
enum Unready {
    /// It failed before.
    Passed,
    /// The computer has nothing for it.
    NoCard,
    /// It was tried, and didn't work.
    Broke(String),
}

fn open(mode: Mode, card: Card, memory: &mut Memory, again: bool) -> Result<Ready, Unready> {
    let instance = instance(mode);
    let cards = pollster::block_on(instance.enumerate_adapters(mode.backends()));
    let kinds: Vec<_> = cards.iter().map(|c| c.get_info().device_type).collect();
    let adapter = choose(&kinds, mode, card)
        .and_then(|n| cards.into_iter().nth(n))
        .ok_or(Unready::NoCard)?;
    let info = adapter.get_info();
    let known = known_as(&info);
    if !again && memory.has_failed(mode, &known) {
        return Err(Unready::Passed);
    }
    memory.trying(mode, &known);
    // Only what the smallest cards can do is asked for, with pictures as big
    // as this one can take.
    let can = adapter.limits();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("the game's card"),
        // Pictures kept smaller, where it reads them.
        required_features: adapter.features() & render::SMALLER,
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: can.max_texture_dimension_2d,
            max_buffer_size: can.max_buffer_size,
            ..wgpu::Limits::downlevel_webgl2_defaults()
        },
        // A game holds a few big sheets: little memory is asked for ahead.
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }))
    .map_err(|e| Unready::Broke(e.to_string()))?;
    let trouble = Trouble::heard_from(&device);
    if !render::draws(&device, &queue) || trouble.is_lost() {
        let why = trouble.take();
        return Err(Unready::Broke(
            why.unwrap_or_else(|| "it drew the wrong picture".to_string()),
        ));
    }
    Ok(Ready {
        mode,
        card: info.name,
        setup: egui_wgpu::WgpuSetupExisting {
            instance,
            adapter,
            device,
            queue,
        },
        trouble,
    })
}

#[cfg(test)]
#[path = "graphics_tests.rs"]
mod tests;
