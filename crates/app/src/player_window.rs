//! The window a game on its own is in. It draws with the first graphics
//! that work (`graphics.rs`), shows frames as the project asks, and when
//! the card stops half way it takes up another under the same game.
//!
//! Each frame first waits until the screen has room for it, and only then
//! hears the keys and plays the game on: a press is seen as soon as it can be.
//! In a window that can't be drawn in, put away or covered, it plays on unseen.

use crate::editor::pointer::{PointerPicture, drawn};
use crate::editor::{Editor, Going};
use crate::graphics::{self, Mode, Ready, Trouble};
use crate::loading_picture::LoadingPicture;
use crate::log;
use crate::one_copy::OneCopy;
use crate::player::{Asked, Opened};
use crate::project::ProjectFile;
use crate::shipped::Shipped;
use crate::ui::theme;
use crate::ui::window_painter::WindowPainter;
use crate::window_settings::{Place, Starts};
use eframe::egui_wgpu::{self, RenderState, ScreenDescriptor};
use eframe::{egui, wgpu};
use game::bridge::{Window as Choice, window_kept};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Modifiers, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{
    CursorGrabMode, CursorIcon, CustomCursor, Fullscreen, Icon, Window, WindowAttributes, WindowId,
};

/// What a game being tried says once it's been played, with how long each
/// frame took.
pub(crate) const TRIED: &str = "Tried:";
/// The most times a card may stop within [`SOON`]: past it, something's
/// wrong that taking it up again doesn't put right.
const MOST_LOST: usize = 4;
/// How close together lost cards count as the same trouble.
const SOON: Duration = Duration::from_secs(60);
/// How many frames shown make a mode one that works.
const WORKS_AFTER: u32 = 30;
/// How many of the pictures a game points with are kept ready.
const MOST_POINTERS: usize = 8;
/// How long until a window that can't be drawn in (put away, or covered) is
/// tried again, the game played on by as much: short enough that every tick
/// is run.
const REST: Duration = Duration::from_millis(16);

/// Plays the game `asked` for, its project's file `file`, until its window
/// closes.
pub(crate) fn play(
    asked: Asked,
    opened: Opened,
    memory: graphics::Memory,
    copy: Option<OneCopy>,
) -> Result<(), String> {
    let Opened {
        file,
        saves,
        shipped,
    } = opened;
    let chosen = if file.graphics.players_choose {
        window_kept(&saves)
    } else {
        Choice::default()
    };
    let modes = asked
        .graphics
        .map_or_else(|| file.graphics.modes_for(&chosen), |mode| vec![mode]);
    let checked = shipped
        .as_ref()
        .filter(|game| game.game.check_whole)
        .map(|game| {
            let (send, checked) = std::sync::mpsc::channel();
            let game = game.clone();
            std::thread::spawn(move || {
                let _ = send.send(game.damaged());
            });
            checked
        });
    let mut file = file;
    if asked.try_out.is_some() {
        // It's in nobody's way, and as fast as it can be, so how long a
        // frame takes is its own time.
        file.window.starts = Starts::Window;
        file.graphics.vsync = crate::graphics::Vsync::Off;
        file.graphics.most_frames = 0;
    }
    let is_tried = asked.try_out.is_some();
    let mut player = Player {
        settings: file.graphics.chosen_by(&chosen),
        full_screen: !is_tried && chosen.full_screen.unwrap_or(file.window.starts.fills()),
        place: file
            .window
            .remember_place
            .then(|| Place::kept(&saves))
            .flatten(),
        chosen,
        asked,
        file,
        saves,
        shipped,
        memory,
        modes,
        game: None,
        loading: None,
        drawn: None,
        copy,
        checked,
        played: 0,
        first: None,
        awake: Awake::default(),
        modifiers: Modifiers::default(),
        lost: Vec::new(),
        icon: None,
        ended: None,
    };
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.run_app(&mut player).map_err(|e| e.to_string())?;
    if let Some(place) = player.place.filter(|_| player.file.window.remember_place) {
        place.keep(&player.saves);
    }
    player.ended.unwrap_or(Ok(()))
}

/// The game, and the window it's in.
struct Player {
    asked: Asked,
    file: ProjectFile,
    saves: PathBuf,
    /// The finished game, unless it's a project.
    shipped: Option<Shipped>,
    /// What the player chose on the options screen, and the project's
    /// settings with it.
    chosen: Choice,
    settings: graphics::Settings,
    full_screen: bool,
    memory: graphics::Memory,
    /// The modes to try, but those whose window couldn't be drawn in.
    modes: Vec<Mode>,
    game: Option<Editor>,
    /// What's shown until the game is: none once it is.
    loading: Option<Loading>,
    drawn: Option<Drawn>,
    /// Where its window is when it's not over the whole screen.
    place: Option<Place>,
    /// It being the only copy, where the project wants one.
    copy: Option<OneCopy>,
    /// What came of looking through a finished game's files, once it has.
    checked: Option<std::sync::mpsc::Receiver<Option<String>>>,
    /// How many frames the game itself was shown for, and since when.
    played: u32,
    first: Option<Instant>,
    awake: Awake,
    modifiers: Modifiers,
    /// When cards were lost, lately.
    lost: Vec<Instant>,
    /// The project's icon, for every window it has.
    icon: Option<Icon>,
    /// How it ended, once it has.
    ended: Option<Result<(), String>>,
}

/// A game that's loading.
struct Loading {
    picture: LoadingPicture,
    /// Whether its code and first level are in, and it waits for the picture
    /// to have been seen.
    is_in: bool,
}

/// A window with a card drawing in it.
struct Drawn {
    /// The next frame's picture, once the screen has room for it. First, to
    /// be let go of before the surface it's from.
    next: Option<wgpu::SurfaceTexture>,
    window: Arc<Window>,
    input: egui_winit::State,
    mode: Mode,
    gpu: RenderState,
    /// What it's painted with, where the interface's own renderer isn't
    /// needed.
    painter: Option<WindowPainter>,
    trouble: Trouble,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Whether the window changed since the surface was set to it.
    stale: bool,
    /// Whether the window's surface was lost, and setting it again is being
    /// tried.
    unwell: bool,
    /// The picture it points with, and whether the mouse came in since it was
    /// given to it.
    pointer: Option<PointerPicture>,
    entered: bool,
    /// The pictures it has pointed with, ready to be pointed with again: none
    /// for one that can't be.
    pointers: Vec<(PointerPicture, Option<CustomCursor>)>,
    /// How the mouse is held in it.
    held: CursorGrabMode,
    /// Whether it moved or changed size since its place was noted.
    moved: bool,
    /// Whether the window is there to be seen: only once it has something in
    /// it, so it never opens empty.
    seen: bool,
    /// Whether it's to be maximised once it's seen: some desktops forget it
    /// of a window that isn't there yet.
    maximised: bool,
    /// How many frames were shown.
    frames: u32,
    /// When the last one was begun, for limiting how many there are.
    begun: Instant,
}

/// How a frame went.
enum Frame {
    /// The screen has room for it: it's laid out next.
    Ready,
    Shown,
    /// There's nothing to draw in for now.
    Rests,
    /// The card stopped.
    Lost,
}

impl Player {
    /// Ends the game, and says how.
    fn end(&mut self, events: &ActiveEventLoop, how: Result<(), String>) {
        self.memory.never_mind();
        self.ended.get_or_insert(how);
        events.exit();
    }

    /// Finds a card and draws in a window with it: `window`, when it was
    /// drawn in by the same mode.
    fn open(
        &mut self,
        events: &ActiveEventLoop,
        mut window: Option<(Mode, Arc<Window>)>,
    ) -> Result<Drawn, String> {
        let mut last = String::new();
        while !self.modes.is_empty() {
            let ready = graphics::find(&self.modes, self.file.graphics.card, &mut self.memory)?;
            log::say(
                "",
                &format!("Drawing with {} on {}", ready.mode.name(), ready.card),
            );
            // Another mode can't always draw in a window one has drawn in.
            let here = window.take().filter(|(mode, _)| *mode == ready.mode);
            let here = match here {
                Some((_, window)) => window,
                None => self.window(events)?,
            };
            let mode = ready.mode;
            match Drawn::new(here, ready, &self.settings) {
                Ok(drawn) => return Ok(drawn),
                Err(why) => {
                    self.memory.failed(mode);
                    self.modes.retain(|m| *m != mode);
                    last = why;
                }
            }
        }
        Err(format!("its window couldn't be drawn in ({last})"))
    }

    fn window(&self, events: &ActiveEventLoop) -> Result<Arc<Window>, String> {
        let ctx = egui::Context::default();
        let mut as_asked = egui_winit::create_winit_window_attributes(&ctx, viewport(&self.file));
        let screens: Vec<_> = events
            .available_monitors()
            .map(|s| corner_and_size(&s))
            .collect();
        let place = self.place.filter(|place| place.is_seen(&screens));
        if let Some(place) = &place {
            as_asked = put_at(as_asked, place, self.file.game.resizable);
        }
        if self.asked.try_out.is_some() {
            as_asked = as_asked.with_active(false);
        }
        let screen = events
            .primary_monitor()
            .or_else(|| events.available_monitors().next());
        if self.full_screen {
            as_asked = as_asked.with_fullscreen(Some(self.whole_screen(screen)));
        }
        let window = events.create_window(as_asked).map_err(|e| e.to_string())?;
        if !self.full_screen && place.is_none() && !window.is_maximized() {
            centre(&window);
        }
        Ok(Arc::new(window))
    }

    /// The whole of `screen`, as the project fills it.
    fn whole_screen(&self, screen: Option<MonitorHandle>) -> Fullscreen {
        let own = (self.file.window.starts == Starts::Exclusive)
            .then(|| screen.as_ref().and_then(best_mode))
            .flatten();
        own.map_or(Fullscreen::Borderless(screen), Fullscreen::Exclusive)
    }

    /// Fills the screen, or has a window again.
    fn show_whole(&self, window: &Window) {
        if self.full_screen != window.fullscreen().is_some() {
            let whole = self
                .full_screen
                .then(|| self.whole_screen(window.current_monitor()));
            window.set_fullscreen(whole);
        }
    }

    /// Takes up the game in a window just drawn in: opened, or gone on with.
    fn take_up(&mut self, drawn: &Drawn) -> Result<(), String> {
        match &mut self.game {
            Some(game) => game.draw_with(&drawn.gpu),
            None => {
                let level = self.asked.level.as_deref();
                let mut game = match &self.shipped {
                    Some(game) => {
                        Editor::alone_shipped(&drawn.gpu, game, level, self.saves.clone())?
                    }
                    None => {
                        let saves = Some(self.saves.clone());
                        Editor::alone(&drawn.gpu, &self.asked.project, level, saves)?
                    }
                };
                if self.asked.try_out.is_some() {
                    game.alone_is_tried();
                }
                let own = &self.file.window;
                self.icon = game.picture_file(&own.icon).and_then(icon);
                let picture = LoadingPicture::new(own, game.picture_file(&own.picture));
                self.loading = Some(Loading {
                    picture,
                    is_in: false,
                });
                self.game = Some(game);
                Ok(())
            }
        }
    }

    /// Opens, or opens again after the card stopped.
    fn start(&mut self, events: &ActiveEventLoop, window: Option<(Mode, Arc<Window>)>) {
        let started = self.open(events, window).and_then(|mut drawn| {
            self.take_up(&drawn)?;
            if self.icon.is_some() {
                drawn.window.set_window_icon(self.icon.clone());
            }
            if let Some(loading) = &mut self.loading {
                loading.picture.let_go();
            }
            self.show_whole(&drawn.window);
            let left = self.place.map(|place| place.maximised);
            drawn.maximised =
                !self.full_screen && left.unwrap_or(self.file.window.starts == Starts::Maximised);
            drawn.again(events);
            self.drawn = Some(drawn);
            Ok(())
        });
        if let Err(why) = started {
            self.end(events, Err(why));
        }
    }

    /// The card stopped: another, or the same one again, draws the game on.
    fn start_again(&mut self, events: &ActiveEventLoop) {
        self.lost.retain(|at| at.elapsed() < SOON);
        self.lost.push(Instant::now());
        let Some(drawn) = self.drawn.take() else {
            return;
        };
        if !self.file.graphics.recover || self.lost.len() > MOST_LOST {
            // Its mode counts as failed, if it was never seen to work.
            self.ended
                .get_or_insert(Err("the graphics card stopped".to_string()));
            return events.exit();
        }
        log::say("WARN", "The graphics card stopped: drawing again");
        let window = (drawn.mode, Arc::clone(&drawn.window));
        // Everything of the last card's goes before another draws there.
        drop(drawn);
        self.start(events, Some(window));
    }

    /// Shows the next frame, or waits for room for it.
    fn frame(&mut self, events: &ActiveEventLoop) {
        let (Some(drawn), Some(game)) = (&mut self.drawn, &mut self.game) else {
            return;
        };
        if let Some(why) = drawn.trouble.take() {
            log::say("WARN", &format!("Graphics: {why}"));
        }
        let mut going = Going::On;
        // A card can go at any moment, which stops the drawing library with a
        // panic: caught, as the game itself is as it was.
        let loading = &mut self.loading;
        let tried = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            drawn.show(|ui, gpu| match loading {
                Some(loading) => {
                    game.alone_loads(ui.ctx());
                    loading.picture.show(ui);
                }
                None => going = game.alone_frame(ui, gpu),
            })
        }));
        let shown = match tried {
            _ if drawn.trouble.is_lost() => Frame::Lost,
            Ok(shown) => shown,
            // Not the card's doing.
            Err(panic) => std::panic::resume_unwind(panic),
        };
        for (kind, words) in game.heard() {
            log::say(kind, &words);
        }
        match going {
            Going::On => {}
            Going::Quit => return self.end(events, Ok(())),
            Going::Closes => {
                let why = "something went wrong in it. What it was is in the game's log";
                return self.end(events, Err(why.to_string()));
            }
        }
        if let Some(damaged) = &self.checked
            && let Ok(Some(why)) = damaged.try_recv()
        {
            return self.end(events, Err(why));
        }
        if let Some(chosen) = game.window_chosen()
            && chosen != self.chosen
        {
            self.settings = self.file.graphics.chosen_by(&chosen);
            self.full_screen = chosen
                .full_screen
                .unwrap_or(self.file.window.starts.fills());
            self.chosen = chosen;
            drawn.show_as(&self.settings);
        }
        let in_front = drawn.window.has_focus();
        drawn.hold(match self.file.mouse.keep_inside && self.full_screen {
            _ if in_front && game.holds_mouse() => CursorGrabMode::Locked,
            true if in_front => CursorGrabMode::Confined,
            _ => CursorGrabMode::None,
        });
        let pointer = game.pointer_picture().cloned();
        if pointer != drawn.pointer || std::mem::take(&mut drawn.entered) {
            drawn.point_with(events, pointer, |id| game.picture_file(id));
        }
        let forward = self.copy.as_mut().is_some_and(OneCopy::asked_forward);
        let in_front = drawn.window.has_focus();
        self.awake
            .keep(self.file.window.stay_awake && in_front && !game.waits_for_its_window());
        self.note_place();
        if let Some(drawn) = &self.drawn {
            self.show_whole(&drawn.window);
            if forward {
                drawn.window.set_minimized(false);
                drawn.window.focus_window();
            }
        }
        // Counted whether or not it's still loading.
        if matches!(shown, Frame::Shown)
            && let Some(drawn) = &self.drawn
            && drawn.frames == WORKS_AFTER
        {
            self.memory.worked();
        }
        if matches!(shown, Frame::Shown | Frame::Rests) && self.loading.is_some() {
            return self.load(events);
        }
        let Some(drawn) = &mut self.drawn else {
            return;
        };
        match shown {
            Frame::Ready => drawn.again(events),
            Frame::Shown => {
                // Each frame's time is counted from the last one's, not from
                // now, so the limit is kept over a second too.
                let away = !in_front && self.asked.try_out.is_none();
                let now = Instant::now();
                match self.settings.shortest_frame(away) {
                    Some(lasts) if drawn.begun + lasts > now => {
                        drawn.begun += lasts;
                        events.set_control_flow(ControlFlow::WaitUntil(drawn.begun));
                    }
                    _ => {
                        drawn.begun = now;
                        drawn.again(events);
                    }
                }
                if self.loading.is_none() {
                    self.played += 1;
                    let since = *self.first.get_or_insert_with(Instant::now);
                    if self.asked.try_out == Some(self.played) {
                        let each = since.elapsed().as_secs_f64() * 1000.0 / f64::from(self.played);
                        log::say("", &format!("{TRIED} {each:.1} ms a frame"));
                        return self.end(events, Ok(()));
                    }
                }
                if self.asked.crash_at == Some(drawn.frames) {
                    crash();
                }
                if self.asked.lose_card_at == Some(drawn.frames) {
                    self.asked.lose_card_at = None;
                    drawn.gpu.device.destroy();
                }
            }
            Frame::Rests => {
                events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + REST));
            }
            Frame::Lost => self.start_again(events),
        }
    }

    /// Goes on with loading, its picture just shown: the game itself, and
    /// then the wait until the picture has been there for long enough.
    fn load(&mut self, events: &ActiveEventLoop) {
        let (Some(loading), Some(game)) = (&mut self.loading, &mut self.game) else {
            return;
        };
        if !loading.is_in {
            game.alone_starts();
            loading.is_in = true;
        }
        let now = Instant::now();
        // One that can't be seen isn't waited for.
        match loading.picture.until().filter(|until| *until > now) {
            Some(until) => {
                events.set_control_flow(ControlFlow::WaitUntil(until.min(now + REST)));
            }
            None => {
                self.loading = None;
                game.alone_is_seen();
                if let Some(drawn) = &mut self.drawn {
                    // Its first frame isn't as long as the loading was.
                    drawn.begun = now;
                    drawn.again(events);
                }
            }
        }
    }

    /// Notes where the window is, if it moved: not while it's over the whole
    /// screen, or put away.
    fn note_place(&mut self) {
        let Some(drawn) = self.drawn.as_mut().filter(|d| d.moved && d.seen) else {
            return;
        };
        drawn.moved = false;
        let window = &drawn.window;
        if window.fullscreen().is_some() || window.is_minimized() == Some(true) {
            return;
        }
        if window.is_maximized() {
            if let Some(place) = &mut self.place {
                place.maximised = true;
            }
            return;
        }
        // Some desktops never say where a window is.
        let Ok(at) = window.outer_position() else {
            return;
        };
        let size = window.inner_size();
        if size.width > 0 && size.height > 0 {
            self.place = Some(Place {
                at: [at.x, at.y],
                size: [size.width, size.height],
                maximised: false,
            });
        }
    }

    /// Goes to full screen, or back to a window: kept as what the player
    /// chose, where the project lets them.
    fn switch_full_screen(&mut self) {
        let on = !self.full_screen;
        let kept = self.game.as_mut().is_some_and(|g| g.choose_full_screen(on));
        if !kept {
            self.full_screen = on;
        }
    }

    /// Whether `event` is Alt and Enter, where the project has them switch
    /// between full screen and a window.
    fn is_switch(&self, event: &WindowEvent) -> bool {
        let WindowEvent::KeyboardInput { event, .. } = event else {
            return false;
        };
        self.file.window.alt_enter
            && self.modifiers.state().alt_key()
            && !self.modifiers.state().control_key()
            && event.state == ElementState::Pressed
            && event.logical_key == Key::Named(NamedKey::Enter)
    }
}

impl ApplicationHandler for Player {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.drawn.is_none() {
            self.start(events, None);
        }
    }

    fn new_events(&mut self, events: &ActiveEventLoop, cause: winit::event::StartCause) {
        // Not by asking for a redraw: a window that's put away never gets one.
        if let winit::event::StartCause::ResumeTimeReached { .. } = cause {
            self.frame(events);
        }
    }

    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        _: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if let winit::event::DeviceEvent::MouseMotion { delta } = event
            && let Some(drawn) = self.drawn.as_mut()
        {
            drawn.input.on_mouse_motion(delta);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let switch = self.is_switch(&event);
        let Some(drawn) = self.drawn.as_mut().filter(|d| d.window.id() == id) else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => return self.frame(events),
            WindowEvent::CloseRequested => return self.end(events, Ok(())),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                drawn.stale = true;
                drawn.moved = true;
            }
            WindowEvent::Moved(_) => drawn.moved = true,
            WindowEvent::CursorEntered { .. } => drawn.entered = true,
            WindowEvent::ModifiersChanged(now) => self.modifiers = now,
            // The game never hears it.
            WindowEvent::KeyboardInput { ref event, .. } if switch => {
                if !event.repeat {
                    self.switch_full_screen();
                }
                return;
            }
            _ => {}
        }
        let _ = drawn.input.on_window_event(&drawn.window, &event);
    }
}

impl Drawn {
    /// Draws in `window` with `ready`, or says why it can't.
    fn new(
        window: Arc<Window>,
        ready: Ready,
        settings: &graphics::Settings,
    ) -> Result<Self, String> {
        let mode = ready.mode;
        let (setup, trouble) = ready.take();
        let surface = setup
            .instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| e.to_string())?;
        let can = surface.get_capabilities(&setup.adapter);
        let format =
            egui_wgpu::preferred_framebuffer_format(&can.formats).map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: settings.vsync.of(&can.present_modes),
            desired_maximum_frame_latency: settings.frames_ahead.clamp(1, 3),
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            color_space: Default::default(),
            view_formats: Vec::new(),
        };
        let renderer = egui_wgpu::Renderer::new(&setup.device, format, Default::default());
        let gpu = RenderState {
            adapter: setup.adapter,
            available_adapters: Vec::new(),
            instance: setup.instance,
            device: setup.device,
            queue: setup.queue,
            target_format: format,
            renderer: Arc::new(egui::mutex::RwLock::new(renderer)),
            surface_config: egui_wgpu::SurfaceConfig::LOW_LATENCY,
        };
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        // Ctrl and + is the game's to use.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let most = gpu.device.limits().max_texture_dimension_2d as usize;
        let mut input = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(most),
        );
        // A window taken up again is already in front, and isn't told so.
        input.egui_input_mut().focused = window.has_focus();
        let painter = WindowPainter::new(
            &gpu.device,
            format,
            graphics::is_without_a_card(&gpu.adapter),
        );
        Ok(Self {
            painter,
            window,
            input,
            mode,
            gpu,
            trouble,
            surface,
            config,
            stale: true,
            unwell: false,
            pointer: None,
            entered: false,
            pointers: Vec::new(),
            held: CursorGrabMode::None,
            moved: true,
            seen: false,
            maximised: false,
            next: None,
            frames: 0,
            begun: Instant::now(),
        })
    }

    /// Has the next frame begun as soon as can be.
    fn again(&self, events: &ActiveEventLoop) {
        if self.seen {
            events.set_control_flow(ControlFlow::Wait);
            self.window.request_redraw();
        } else {
            // A window that isn't there yet is never asked to be drawn.
            events.set_control_flow(ControlFlow::WaitUntil(Instant::now()));
        }
    }

    /// Holds the mouse in place and out of sight, keeps it inside the window, or
    /// lets it out.
    fn hold(&mut self, how: CursorGrabMode) {
        if how == self.held {
            return;
        }
        self.held = how;
        self.window
            .set_cursor_visible(how != CursorGrabMode::Locked);
        // Where it can't be held in place it's kept inside, and a desktop that
        // can't do that either leaves it free.
        if self.window.set_cursor_grab(how).is_err() && how == CursorGrabMode::Locked {
            let _ = self.window.set_cursor_grab(CursorGrabMode::Confined);
        }
    }

    /// Points as `picture` says, its pixels from `read` the first time: with
    /// the computer's own pointer without one, or when it can't be.
    fn point_with(
        &mut self,
        events: &ActiveEventLoop,
        picture: Option<PointerPicture>,
        read: impl FnOnce(&str) -> Option<image::RgbaImage>,
    ) {
        let made = picture.as_ref().and_then(|picture| {
            if let Some((_, made)) = self.pointers.iter().find(|(p, _)| p == picture) {
                return made.clone();
            }
            let make = || {
                let (pixels, [w, h], [x, y]) = drawn(&read(&picture.id)?, picture)?;
                let source = CustomCursor::from_rgba(pixels, w, h, x, y).ok()?;
                Some(events.create_custom_cursor(source))
            };
            let made = make();
            if self.pointers.len() >= MOST_POINTERS {
                self.pointers.remove(0);
            }
            self.pointers.push((picture.clone(), made.clone()));
            made
        });
        match made {
            Some(pointer) => self.window.set_cursor(pointer),
            None => self.window.set_cursor(CursorIcon::Default),
        }
        self.pointer = picture;
    }

    /// Shows the window, which has something in it now.
    fn be_seen(&mut self) {
        if !self.seen {
            self.seen = true;
            self.window.set_visible(true);
            if self.maximised && !self.window.is_maximized() {
                self.window.set_maximized(true);
            }
        }
    }

    /// Shows frames as `settings` say from the next one.
    fn show_as(&mut self, settings: &graphics::Settings) {
        let can = self.surface.get_capabilities(&self.gpu.adapter);
        self.config.present_mode = settings.vsync.of(&can.present_modes);
        self.stale = true;
    }

    /// Waits for room for the next frame; or, once there is, has `play` lay
    /// it out and shows it. In a window that can't be drawn in, it's laid out
    /// all the same.
    fn show(&mut self, play: impl FnOnce(&mut egui::Ui, &RenderState)) -> Frame {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 || self.window.is_minimized() == Some(true) {
            self.next = None;
            return self.unseen(play);
        }
        if self.stale {
            self.next = None;
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.gpu.device, &self.config);
            self.stale = false;
        }
        let Some(next) = self.next.take() else {
            use wgpu::CurrentSurfaceTexture as Got;
            match self.surface.get_current_texture() {
                Got::Success(next) | Got::Suboptimal(next) => {
                    self.unwell = false;
                    self.next = Some(next);
                }
                // One that stays lost needs a new surface: all is opened
                // again.
                Got::Lost | Got::Validation if self.unwell => return Frame::Lost,
                Got::Lost => {
                    self.unwell = true;
                    self.stale = true;
                }
                Got::Outdated => self.stale = true,
                Got::Timeout | Got::Occluded | Got::Validation => return self.unseen(play),
            }
            return Frame::Ready;
        };
        let out = self.lay_out(play);
        self.paint(out, &next);
        self.window.pre_present_notify();
        self.gpu.queue.present(next);
        self.frames = self.frames.saturating_add(1);
        self.be_seen();
        Frame::Shown
    }

    /// Lays out a frame, as `play` has it, from the keys and the mouse.
    fn lay_out(&mut self, play: impl FnOnce(&mut egui::Ui, &RenderState)) -> egui::FullOutput {
        let ctx = self.input.egui_ctx().clone();
        let given = self.input.take_egui_input(&self.window);
        let gpu = &self.gpu;
        let mut play = Some(play);
        let mut out = ctx.run_ui(given, |ui| {
            // Laid out once: the game plays on by a frame each time.
            if let Some(play) = play.take() {
                play(ui, gpu);
            }
        });
        let asked = std::mem::take(&mut out.platform_output);
        self.input.handle_platform_output(&self.window, asked);
        out
    }

    /// Plays a frame there's nothing to draw in.
    fn unseen(&mut self, play: impl FnOnce(&mut egui::Ui, &RenderState)) -> Frame {
        let mut out = self.lay_out(play);
        // The pictures it changed are changed once, seen or not.
        self.take_textures(&mut out.textures_delta);
        self.let_textures_go(&mut out.textures_delta);
        self.be_seen();
        Frame::Rests
    }

    /// Puts the pictures `textures` has on the card.
    fn take_textures(&self, textures: &mut egui::TexturesDelta) {
        let mut renderer = self.gpu.renderer.write();
        for (id, changes) in std::mem::take(&mut textures.set) {
            for change in &changes {
                renderer.update_texture(&self.gpu.device, &self.gpu.queue, id, change);
            }
        }
    }

    /// Lets go of the pictures `textures` is done with.
    fn let_textures_go(&self, textures: &mut egui::TexturesDelta) {
        let mut renderer = self.gpu.renderer.write();
        for id in std::mem::take(&mut textures.free) {
            renderer.free_texture(&id);
        }
    }

    /// Paints `jobs` as the interface itself is, where a window's colours are
    /// kept in another way than the game's painter knows.
    fn paint_as_the_interface(
        &self,
        jobs: &[egui::ClippedPrimitive],
        view: &wgpu::TextureView,
        screen: &ScreenDescriptor,
    ) {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let mut renderer = self.gpu.renderer.write();
        let mut encoder = device.create_command_encoder(&Default::default());
        let before = renderer.update_buffers(device, queue, &mut encoder, jobs, screen);
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("the window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, jobs, screen);
        drop(pass);
        queue.submit(before.into_iter().chain([encoder.finish()]));
    }

    /// Draws what was laid out into `next`.
    fn paint(&mut self, mut out: egui::FullOutput, next: &wgpu::SurfaceTexture) {
        let (device, queue) = (&self.gpu.device.clone(), &self.gpu.queue.clone());
        let pixels_per_point = out.pixels_per_point;
        let ctx = self.input.egui_ctx();
        let jobs = ctx.tessellate(out.shapes, pixels_per_point);
        let screen = ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point,
        };
        self.take_textures(&mut out.textures_delta);
        let mut renderer = self.gpu.renderer.write();
        let view = next.texture.create_view(&Default::default());
        let Some(painter) = &mut self.painter else {
            drop(renderer);
            self.paint_as_the_interface(&jobs, &view, &screen);
            return self.let_textures_go(&mut out.textures_delta);
        };
        let done = painter.paint((device, queue), &mut renderer, &view, &jobs, &screen);
        queue.submit(done);
        drop(renderer);
        self.let_textures_go(&mut out.textures_delta);
    }
}

/// Crashes, as `--crash-at` asks.
#[allow(clippy::panic)]
fn crash() {
    panic!("asked to, by --crash-at");
}

/// Keeps the screen on while it's held.
#[derive(Default)]
struct Awake {
    #[cfg(windows)]
    held: Option<keepawake::KeepAwake>,
}

impl Awake {
    /// Keeps the screen `on`, or lets it go off by itself again.
    #[cfg(windows)]
    fn keep(&mut self, on: bool) {
        if on != self.held.is_some() {
            self.held = on
                .then(|| {
                    keepawake::Builder::default()
                        .display(true)
                        .idle(true)
                        .create()
                        .ok()
                })
                .flatten();
        }
    }

    /// Only Windows is asked.
    #[cfg(not(windows))]
    fn keep(&mut self, _on: bool) {}
}

/// Where `screen` is on the desktop, and its size.
fn corner_and_size(screen: &MonitorHandle) -> ([i32; 2], [u32; 2]) {
    let (at, size) = (screen.position(), screen.size());
    ([at.x, at.y], [size.width, size.height])
}

/// The best way `screen` shows its own size: the most colours, then the most
/// often.
fn best_mode(screen: &MonitorHandle) -> Option<winit::monitor::VideoModeHandle> {
    screen
        .video_modes()
        .filter(|mode| mode.size() == screen.size())
        .max_by_key(|mode| (mode.bit_depth(), mode.refresh_rate_millihertz()))
}

/// `picture` as a window's icon.
fn icon(picture: image::RgbaImage) -> Option<winit::window::Icon> {
    let (w, h) = picture.dimensions();
    winit::window::Icon::from_rgba(picture.into_raw(), w, h).ok()
}

/// A window put where it was left: its size too when it can be changed.
fn put_at(window: WindowAttributes, place: &Place, resizable: bool) -> WindowAttributes {
    let window = window.with_position(PhysicalPosition::new(place.at[0], place.at[1]));
    if !resizable {
        return window;
    }
    window
        .with_inner_size(PhysicalSize::new(place.size[0], place.size[1]))
        .with_maximized(place.maximised)
}

/// Puts `window` in the middle of its screen.
fn centre(window: &Window) {
    if let Some(screen) = window.current_monitor() {
        let (screen_at, screen, size) = (screen.position(), screen.size(), window.outer_size());
        let middle = |at: i32, room: u32, wide: u32| {
            at + i32::try_from(room.saturating_sub(wide) / 2).unwrap_or(0)
        };
        window.set_outer_position(PhysicalPosition::new(
            middle(screen_at.x, screen.width, size.width),
            middle(screen_at.y, screen.height, size.height),
        ));
    }
}

/// The game's window, as its project's settings say: not seen until there's
/// something in it.
fn viewport(file: &ProjectFile) -> egui::ViewportBuilder {
    let game = &file.game;
    let [wide, high] = file.window.smallest.map(|side| side as f32);
    let size = game
        .resolution
        .map(|side| (side * game.window_times.max(1)) as f32);
    let window = egui::ViewportBuilder::default()
        .with_title(file.name.as_str())
        .with_inner_size(size)
        .with_resizable(game.resizable)
        .with_maximized(file.window.starts == Starts::Maximised)
        .with_visible(false)
        .with_icon(crate::window_icon());
    if game.resizable {
        window
            .with_inner_size([size[0].max(wide), size[1].max(high)])
            .with_min_inner_size([wide, high])
    } else {
        window
    }
}

#[cfg(test)]
#[path = "player_window_tests.rs"]
mod tests;
