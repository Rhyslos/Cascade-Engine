//! A window with no screen, for tests: frames are run with made-up input
//! (clicks, keys, typing, drags), and what a part drew is found by its
//! rectangle. Used by the tests of the shared parts and the panels.

use eframe::egui::{
    self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, vec2,
};

/// A window with no screen: frames are run with made-up input, and what
/// a field drew is found by its rectangle.
pub(crate) struct Window {
    ctx: Context,
    time: f64,
    height: f32,
}

impl Window {
    pub(crate) fn new() -> Self {
        Self::high(400.0)
    }

    /// A window `height` points high, for cards further down.
    pub(crate) fn high(height: f32) -> Self {
        let ctx = Context::default();
        super::theme::apply(&ctx);
        let mut window = Self {
            ctx,
            time: 0.0,
            height,
        };
        // The fonts are taken in on the first frame.
        window.frame(vec![], |_| {});
        window
    }

    /// Its context, to make textures drawn in it.
    pub(crate) fn ctx(&self) -> &Context {
        &self.ctx
    }

    /// Runs one frame of `draw` with `events`.
    pub(crate) fn frame(&mut self, events: Vec<Event>, mut draw: impl FnMut(&mut Ui)) {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, self.height))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| draw(ui));
        output.textures_delta.clear();
    }
}

pub(crate) fn press(at: Pos2) -> Vec<Event> {
    vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]
}

pub(crate) fn release(at: Pos2) -> Vec<Event> {
    vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]
}

pub(crate) fn key(key: egui::Key) -> Vec<Event> {
    vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]
}

/// Clicks at `at`: a press, then a release, a frame each.
pub(crate) fn click(window: &mut Window, at: Pos2, draw: &mut impl FnMut(&mut Ui)) {
    window.frame(press(at), &mut *draw);
    window.frame(release(at), &mut *draw);
}

/// Notes where the field named `name` was drawn, for [`Window::find`].
pub(crate) fn note(response: &egui::Response, name: &str) {
    note_at(&response.ctx, name, response.rect);
}

/// Notes that something named `name` was drawn at `rect`.
pub(crate) fn note_at(ctx: &Context, name: &str, rect: Rect) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("field named", name)), rect));
}

impl Window {
    /// Where the field named `name` was last drawn.
    pub(crate) fn find(&self, name: &str) -> Rect {
        self.ctx
            .data(|d| d.get_temp(egui::Id::new(("field named", name))))
            .unwrap_or(Rect::NOTHING)
    }

    /// Whether a field named `name` was drawn.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.find(name) != Rect::NOTHING
    }
}
