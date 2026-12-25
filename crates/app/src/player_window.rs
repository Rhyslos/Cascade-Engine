//! The window a game on its own is in. It draws with the first graphics
//! that work (`graphics.rs`), shows frames as the project asks, and when
//! the card stops half way it takes up another under the same game.
//!
//! Each frame first waits until the screen has room for it, and only then
//! hears the keys and plays the game on: a press is seen as soon as it can be.

use crate::editor::{Editor, Going};
use crate::graphics::{self, Mode, Ready, Trouble};
use crate::player::Asked;
use crate::project::ProjectFile;
use crate::ui::theme;
use eframe::egui_wgpu::{self, RenderState, ScreenDescriptor};
use eframe::{egui, wgpu};
use game::bridge::{Window as Choice, window_kept};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// The most times a card may stop within [`SOON`]: past it, something's
/// wrong that taking it up again doesn't put right.
const MOST_LOST: usize = 4;
/// How close together lost cards count as the same trouble.
const SOON: Duration = Duration::from_secs(60);
/// How many frames shown make a mode one that works.
const WORKS_AFTER: u32 = 30;
/// How long until a window that can't be drawn in (put away, or covered) is
/// tried again.
const REST: Duration = Duration::from_millis(50);

/// Plays the game `asked` for, its project's file `file`, until its window
/// closes.
pub(crate) fn play(
    asked: Asked,
    file: ProjectFile,
    memory: graphics::Memory,
) -> Result<(), String> {
    let chosen = if file.graphics.players_choose {
        window_kept(&asked.project_saves())
    } else {
        Choice::default()
    };
    let modes = asked
        .graphics
        .map_or_else(|| file.graphics.modes_for(&chosen), |mode| vec![mode]);
    let mut player = Player {
        settings: file.graphics.chosen_by(&chosen),
        full_screen: chosen.full_screen.unwrap_or(file.game.full_screen),
        chosen,
        asked,
        file,
        memory,
        modes,
        game: None,
        drawn: None,
        lost: Vec::new(),
        ended: None,
    };
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.run_app(&mut player).map_err(|e| e.to_string())?;
    player.ended.unwrap_or(Ok(()))
}

/// The game, and the window it's in.
struct Player {
    asked: Asked,
    file: ProjectFile,
    /// What the player chose on the options screen, and the project's
    /// settings with it.
    chosen: Choice,
    settings: graphics::Settings,
    full_screen: bool,
    memory: graphics::Memory,
    /// The modes to try, but those whose window couldn't be drawn in.
    modes: Vec<Mode>,
    game: Option<Editor>,
    drawn: Option<Drawn>,
    /// When cards were lost, lately.
    lost: Vec<Instant>,
    /// How it ended, once it has.
    ended: Option<Result<(), String>>,
}

/// A window with a card drawing in it.
struct Drawn {
    window: Arc<Window>,
    input: egui_winit::State,
    mode: Mode,
    gpu: RenderState,
    trouble: Trouble,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Whether the window changed since the surface was set to it.
    stale: bool,
    /// The next frame's picture, once the screen has room for it.
    next: Option<wgpu::SurfaceTexture>,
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
            println!("drawing with {} on {}", ready.mode.name(), ready.card);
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
        let as_asked = egui_winit::create_winit_window_attributes(
            &ctx,
            viewport(&self.file, self.full_screen),
        );
        let window = events.create_window(as_asked).map_err(|e| e.to_string())?;
        if !self.full_screen {
            centre(&window);
        }
        Ok(Arc::new(window))
    }

    /// Takes up the game in a window just drawn in: opened, or gone on with.
    fn take_up(&mut self, drawn: &Drawn) -> Result<(), String> {
        match &mut self.game {
            Some(game) => game.draw_with(&drawn.gpu),
            None => {
                let level = self.asked.level.as_deref();
                let game = Editor::alone(&drawn.gpu, &self.asked.project, level, None)?;
                self.game = Some(game);
                Ok(())
            }
        }
    }

    /// Opens, or opens again after the card stopped.
    fn start(&mut self, events: &ActiveEventLoop, window: Option<(Mode, Arc<Window>)>) {
        let started = self.open(events, window).and_then(|drawn| {
            self.take_up(&drawn)?;
            drawn.window.request_redraw();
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
            return self.end(events, Err("the graphics card stopped".to_string()));
        }
        println!("the graphics card stopped: drawing again");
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
            eprintln!("graphics: {why}");
        }
        let mut going = Going::On;
        // A card can go at any moment, which stops the drawing library with a
        // panic: caught, as the game itself is as it was.
        let tried = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            drawn.show(|ui, gpu| going = game.alone_frame(ui, gpu))
        }));
        let shown = match tried {
            _ if drawn.trouble.is_lost() => Frame::Lost,
            Ok(shown) => shown,
            // Not the card's doing.
            Err(panic) => std::panic::resume_unwind(panic),
        };
        for (kind, words) in game.heard() {
            println!("{kind}  {words}");
        }
        if going == Going::Quit {
            return self.end(events, Ok(()));
        }
        let chosen = game.window_chosen();
        if chosen != self.chosen {
            self.settings = self.file.graphics.chosen_by(&chosen);
            self.full_screen = chosen.full_screen.unwrap_or(self.file.game.full_screen);
            self.chosen = chosen;
            drawn.show_as(&self.settings, self.full_screen);
        }
        match shown {
            Frame::Ready => drawn.window.request_redraw(),
            Frame::Shown => {
                // Each frame's time is counted from the last one's, not from
                // now, so the limit is kept over a second too.
                let away = !drawn.window.has_focus();
                let now = Instant::now();
                match self.settings.shortest_frame(away) {
                    Some(lasts) if drawn.begun + lasts > now => {
                        drawn.begun += lasts;
                        events.set_control_flow(ControlFlow::WaitUntil(drawn.begun));
                    }
                    _ => {
                        drawn.begun = now;
                        events.set_control_flow(ControlFlow::Wait);
                        drawn.window.request_redraw();
                    }
                }
                if drawn.frames == WORKS_AFTER {
                    self.memory.worked();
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
}

impl ApplicationHandler for Player {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.drawn.is_none() {
            self.start(events, None);
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let (winit::event::StartCause::ResumeTimeReached { .. }, Some(drawn)) =
            (cause, &self.drawn)
        {
            drawn.window.request_redraw();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(drawn) = self.drawn.as_mut().filter(|d| d.window.id() == id) else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => return self.frame(events),
            WindowEvent::CloseRequested => return self.end(events, Ok(())),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => drawn.stale = true,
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
        Ok(Self {
            window,
            input,
            mode,
            gpu,
            trouble,
            surface,
            config,
            stale: true,
            next: None,
            frames: 0,
            begun: Instant::now(),
        })
    }

    /// Shows frames as `settings` say from the next one, filling the screen
    /// or not.
    fn show_as(&mut self, settings: &graphics::Settings, full_screen: bool) {
        let can = self.surface.get_capabilities(&self.gpu.adapter);
        self.config.present_mode = settings.vsync.of(&can.present_modes);
        self.stale = true;
        if full_screen != self.window.fullscreen().is_some() {
            let whole = winit::window::Fullscreen::Borderless(None);
            self.window.set_fullscreen(full_screen.then_some(whole));
        }
    }

    /// Waits for room for the next frame; or, once there is, has `play` lay
    /// it out and shows it.
    fn show(&mut self, play: impl FnOnce(&mut egui::Ui, &RenderState)) -> Frame {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 || self.window.is_minimized() == Some(true) {
            self.next = None;
            return Frame::Rests;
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
                Got::Success(next) | Got::Suboptimal(next) => self.next = Some(next),
                Got::Outdated | Got::Lost => self.stale = true,
                Got::Timeout | Got::Occluded | Got::Validation => return Frame::Rests,
            }
            return Frame::Ready;
        };
        let ctx = self.input.egui_ctx().clone();
        let given = self.input.take_egui_input(&self.window);
        let gpu = &self.gpu;
        let mut play = Some(play);
        let out = ctx.run_ui(given, |ui| {
            // Laid out once: the game plays on by a frame each time.
            if let Some(play) = play.take() {
                play(ui, gpu);
            }
        });
        self.input
            .handle_platform_output(&self.window, out.platform_output);
        self.paint(
            &ctx,
            out.shapes,
            out.pixels_per_point,
            out.textures_delta,
            &next,
        );
        self.window.pre_present_notify();
        self.gpu.queue.present(next);
        self.frames = self.frames.saturating_add(1);
        Frame::Shown
    }

    /// Draws what was laid out into `next`.
    fn paint(
        &self,
        ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        pixels_per_point: f32,
        textures: egui::TexturesDelta,
        next: &wgpu::SurfaceTexture,
    ) {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let jobs = ctx.tessellate(shapes, pixels_per_point);
        let screen = ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point,
        };
        let mut renderer = self.gpu.renderer.write();
        for (id, changes) in &textures.set {
            for change in changes {
                renderer.update_texture(device, queue, *id, change);
            }
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        let before = renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
        let view = next.texture.create_view(&Default::default());
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("the window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
        renderer.render(&mut pass, &jobs, &screen);
        drop(pass);
        queue.submit(before.into_iter().chain([encoder.finish()]));
        for id in &textures.free {
            renderer.free_texture(id);
        }
    }
}

/// Puts `window` in the middle of its screen.
fn centre(window: &Window) {
    if let Some(screen) = window.current_monitor() {
        let (screen_at, screen, size) = (screen.position(), screen.size(), window.outer_size());
        let middle = |at: i32, room: u32, wide: u32| {
            at + i32::try_from(room.saturating_sub(wide) / 2).unwrap_or(0)
        };
        window.set_outer_position(winit::dpi::PhysicalPosition::new(
            middle(screen_at.x, screen.width, size.width),
            middle(screen_at.y, screen.height, size.height),
        ));
    }
}

/// The game's window, as its project's settings say.
fn viewport(file: &ProjectFile, full_screen: bool) -> egui::ViewportBuilder {
    let game = &file.game;
    let size = game
        .resolution
        .map(|side| (side * game.window_times.max(1)) as f32);
    egui::ViewportBuilder::default()
        .with_title(file.name.as_str())
        .with_inner_size(size)
        .with_resizable(game.resizable)
        .with_fullscreen(full_screen)
        .with_icon(crate::window_icon())
}

#[cfg(test)]
#[path = "player_window_tests.rs"]
mod tests;
