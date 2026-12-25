//! File › Speed test…: the engine timed on this computer, so a speed
//! change can be checked on the computer a game is made on. Two groups:
//! the engine's own work, a tick at a time (`game::speed_test`), and the
//! computer as a whole (drawing on the GPU, `render::time_drawing`; a
//! hidden editor with a big level; the memory a big level takes; mixing
//! many sounds at once, `sound::time_mixing`). It
//! runs beside the editor, each time showing as it's done, and Copy
//! results puts them all on the clipboard to paste where they're wanted.

use super::Editor;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use eframe::egui_wgpu;
use game::speed_test::CASES;
use game::world::{Look, Transform, World};
use std::hint::black_box;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The second group: what times the computer as a whole, each with how
/// many sprites it draws.
const DRAWING: [(&str, usize); 2] = [
    ("Drawing 10,000 sprites, a frame", 10_000),
    ("Drawing 50,000 sprites, a frame", 50_000),
];

/// The rows after the drawing: the hidden editor's, the memory's, then
/// the sound's.
const EDITOR_ROW: &str = "The editor with 5,000 entities, a frame";
const MEMORY_ROW: &str = "Memory for 100,000 entities";
const SOUND_ROW: &str = "50 sounds playing at once, a frame";

/// Last, why drawing takes what it takes: for the 50,000 sprites, how long
/// getting them ready takes before the GPU, how many draw commands they
/// make, and the same drawn with one picture (one command for them all).
const WHY_ROWS: [&str; 3] = [
    "50,000 sprites: getting them ready",
    "50,000 sprites: draw commands",
    "Drawing 50,000 sprites of one picture, a frame",
];

/// How many entities the hidden editor's level has.
const EDITOR_ENTITIES: u32 = 5_000;

/// A row's result: still to come, a time, an amount of memory, or not
/// timed (with why).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Time {
    Waiting,
    Took(f64),
    Megabytes(f64),
    Count(usize),
    Not(&'static str),
}

/// The speed test's window: whether it's open, each row's time, and the
/// GPU to draw on.
#[derive(Default)]
pub(super) struct SpeedTest {
    open: bool,
    times: Arc<Mutex<Vec<Time>>>,
    gpu: Option<egui_wgpu::RenderState>,
}

/// Every row's name, the engine's first, then the computer's.
fn names() -> impl Iterator<Item = &'static str> {
    CASES
        .iter()
        .copied()
        .chain(DRAWING.iter().map(|(name, _)| *name))
        .chain([EDITOR_ROW, MEMORY_ROW, SOUND_ROW])
        .chain(WHY_ROWS)
}

/// Where the editor's row is among them.
fn editor_row() -> usize {
    CASES.len() + DRAWING.len()
}

impl SpeedTest {
    /// Times every case again, on a thread of its own, from the first.
    fn run(&mut self, ctx: &egui::Context) {
        if self.running() {
            return;
        }
        let times = Arc::new(Mutex::new(vec![Time::Waiting; names().count()]));
        self.times = Arc::clone(&times);
        let ctx = ctx.clone();
        let gpu = self.gpu.clone();
        std::thread::spawn(move || {
            let set = |n: usize, time: Time| {
                if let Ok(mut times) = times.lock() {
                    times[n] = time;
                }
                ctx.request_repaint();
            };
            for n in 0..CASES.len() {
                set(n, Time::Took(game::speed_test::time_case(n)));
            }
            let draw = |count: usize, pictures: u8| match &gpu {
                Some(gpu) => render::time_drawing(&gpu.device, &gpu.queue, count, pictures, 30)
                    .ok_or("not timed: the GPU didn't answer"),
                None => Err("not timed: no GPU"),
            };
            let mut biggest = Err("not timed: no GPU");
            for (k, (_, count)) in DRAWING.iter().enumerate() {
                let drawn = draw(*count, 4);
                set(
                    CASES.len() + k,
                    drawn.map_or_else(Time::Not, |d| Time::Took(d.frame_ms)),
                );
                biggest = drawn;
            }
            set(editor_row() + 1, memory_for_entities(100_000));
            let mixing = sound::time_mixing(50)
                .map_or(Time::Not("not timed: the sounds didn't start"), Time::Took);
            set(editor_row() + 2, mixing);
            let why = editor_row() + 3;
            set(
                why,
                biggest.map_or_else(Time::Not, |d| Time::Took(d.ready_ms)),
            );
            set(
                why + 1,
                biggest.map_or_else(Time::Not, |d| Time::Count(d.commands)),
            );
            let one = draw(DRAWING[DRAWING.len() - 1].1, 1);
            set(
                why + 2,
                one.map_or_else(Time::Not, |d| Time::Took(d.frame_ms)),
            );
        });
    }

    /// Whether the editor's row is next: everything before it done. (It's
    /// timed on the window's own thread, which an editor never leaves.)
    fn editor_next(&self) -> bool {
        let times = self.times();
        times.get(editor_row()) == Some(&Time::Waiting)
            && times[..editor_row()].iter().all(|t| *t != Time::Waiting)
    }

    fn set(&self, n: usize, time: Time) {
        if let Ok(mut times) = self.times.lock() {
            times[n] = time;
        }
    }

    /// Each row's time so far.
    fn times(&self) -> Vec<Time> {
        self.times.lock().map(|t| t.clone()).unwrap_or_default()
    }

    /// Whether a run has started and isn't finished.
    fn running(&self) -> bool {
        self.times().contains(&Time::Waiting)
    }
}

/// A time as the window shows it: enough figures to compare.
fn shown(ms: f64) -> String {
    if ms < 0.01 {
        format!("{ms:.4} ms")
    } else if ms < 1.0 {
        format!("{ms:.3} ms")
    } else {
        format!("{ms:.2} ms")
    }
}

/// A row's time as words.
fn time_words(time: Time) -> String {
    match time {
        Time::Waiting => "not timed".to_string(),
        Time::Took(ms) => shown(ms),
        Time::Megabytes(mb) => format!("{mb:.0} MB"),
        Time::Count(n) => n.to_string(),
        Time::Not(why) => why.to_string(),
    }
}

/// How much more memory the program holds once a level of `count`
/// entities (each with a look) is made, in megabytes.
fn memory_for_entities(count: u32) -> Time {
    let used = || memory_stats::memory_stats().map(|m| m.physical_mem as f64);
    let Some(before) = used() else {
        return Time::Not("not measured: the computer didn't say");
    };
    let mut world = World::default();
    for n in 0..count {
        let id = world.spawn("Thing", Transform::at([(n % 300) as f32, (n / 300) as f32]));
        if let Some(entity) = world.get_mut(id) {
            entity.look = Some(Look::new("slime"));
        }
    }
    let after = used().unwrap_or(before);
    black_box(&world);
    Time::Megabytes(((after - before) / 1_000_000.0).max(0.0))
}

/// The middle of `took`.
fn middle(mut took: Vec<f64>) -> f64 {
    took.sort_by(f64::total_cmp);
    took.get(took.len() / 2).copied().unwrap_or(0.0)
}

/// A hidden editor on a level of [`EDITOR_ENTITIES`] seen entities, one
/// picked so Properties shows it, drawn frame after frame into a context
/// with no window (as big as a usual window): the middle frame's time,
/// laid out and cut into triangles, the level's view drawn on the GPU.
fn time_editor(gpu: &egui_wgpu::RenderState) -> Time {
    let Ok(mut editor) = Editor::new(gpu) else {
        return Time::Not("not timed: the editor couldn't be made");
    };
    let mut first = None;
    for n in 0..EDITOR_ENTITIES {
        let place = [(n % 100) as f32 * 1.5, (n / 100) as f32 * 1.5];
        let id = editor
            .world
            .spawn(&format!("Thing {n}"), Transform::at(place));
        if let Some(entity) = editor.world.get_mut(id) {
            entity.look = Some(Look::new("slime"));
        }
        first.get_or_insert(id);
    }
    if let Some(id) = first {
        editor.selection.only(id);
    }
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1400.0, 860.0),
        )),
        ..Default::default()
    };
    let mut took = Vec::new();
    for n in 0..23 {
        let start = Instant::now();
        let out = ctx.run_ui(input(), |ui| editor.ui(ui, gpu));
        black_box(ctx.tessellate(out.shapes, out.pixels_per_point));
        // The first frames take in the fonts and lay out for the first time.
        if n >= 3 {
            took.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    // The hidden editor's view picture was handed to the window's own
    // drawing: taken back, so a run leaves nothing behind.
    if let Some(shown) = editor.shown.take() {
        gpu.renderer.write().free_texture(&shown.texture);
    }
    Time::Took(middle(took))
}

/// The results as words, one row a line, to paste.
fn as_words(times: &[Time]) -> String {
    let mut words = format!(
        "Speed test, {} {}\n",
        crate::branding::NAME,
        env!("CARGO_PKG_VERSION")
    );
    for (name, time) in names().zip(times) {
        words.push_str(&format!("{name}: {}\n", time_words(*time)));
    }
    words
}

impl Editor {
    /// Keeps the GPU the editor draws with, for the drawing tests.
    pub(super) fn know_gpu(&mut self, gpu: &egui_wgpu::RenderState) {
        if self.speed.gpu.is_none() {
            self.speed.gpu = Some(gpu.clone());
        }
    }

    /// The card the editor draws with, and how.
    pub(super) fn card(&self) -> Option<(String, String)> {
        let info = self.speed.gpu.as_ref()?.adapter.get_info();
        Some((
            info.name,
            crate::graphics::name_of(info.backend).to_string(),
        ))
    }

    /// File › Speed test…: opens the window and starts timing.
    pub(super) fn open_speed_test(&mut self, ctx: &egui::Context) {
        self.speed.open = true;
        self.speed.run(ctx);
    }

    /// The speed test's window, while it's open.
    pub(super) fn speed_window(&mut self, ctx: &egui::Context) {
        if !self.speed.open {
            return;
        }
        if self.speed.editor_next() {
            let time = match &self.speed.gpu {
                Some(gpu) => time_editor(gpu),
                None => Time::Not("not timed: no GPU"),
            };
            self.speed.set(editor_row(), time);
        }
        let times = self.speed.times();
        let running = self.speed.running();
        let mut again = false;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("speed test"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(size::NEW_PROJECT_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                widgets::label(ui, "Speed test", text::card_name(), colour::TEXT_EMPHASIS);
                widgets::sentence(
                    ui,
                    "Times the engine on this computer. Takes about 10 seconds; each time \
                     shows as it's done. The drawing tests use a hidden view, so nothing \
                     flickers.",
                );
                ui.add_space(size::GAP);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                    let run = if running { "Timing…" } else { "Run again" };
                    if widgets::primary(ui, run).clicked() && !running {
                        again = true;
                    }
                    if widgets::plain(ui, "Copy results").clicked() {
                        ui.ctx().copy_text(as_words(&times));
                    }
                });
                ui.add_space(size::GAP);
                let engine = CASES.len();
                let groups = [
                    ("The engine's own work, a tick", 0..engine),
                    ("Your computer as a whole", engine..times.len()),
                ];
                for (group, rows) in groups {
                    widgets::label(ui, group, text::setting_hint(), colour::TEXT_META);
                    egui::Grid::new(group)
                        .num_columns(2)
                        .min_col_width(0.6 * size::NEW_PROJECT_W)
                        .spacing([4.0 * size::GAP, size::GAP])
                        .show(ui, |ui| {
                            let shown_rows = names().zip(&times).skip(rows.start).take(rows.len());
                            for (name, time) in shown_rows {
                                widgets::label(ui, name, text::regular(13.0), colour::TEXT_BODY);
                                let ink = match time {
                                    Time::Took(_) | Time::Megabytes(_) | Time::Count(_) => {
                                        colour::TEXT_PRIMARY
                                    }
                                    _ => colour::TEXT_FAINT,
                                };
                                let words = match time {
                                    Time::Waiting => "…".to_string(),
                                    time => time_words(*time),
                                };
                                widgets::label(ui, &words, text::setting_name(), ink);
                                ui.end_row();
                            }
                        });
                    ui.add_space(size::GAP);
                }
                widgets::label(
                    ui,
                    &format!(
                        "{} {} · a frame has 16.7 ms",
                        crate::branding::NAME,
                        env!("CARGO_PKG_VERSION")
                    ),
                    text::setting_hint(),
                    colour::TEXT_FAINT,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::plain(ui, "Close").clicked() {
                        close = true;
                    }
                });
            });
        if again {
            self.speed.run(ctx);
        }
        if close || modal.should_close() {
            self.speed.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_as_words_name_every_case_and_what_is_missing() {
        let mut times = vec![Time::Took(0.0245); names().count()];
        times[4] = Time::Took(1.4);
        times[5] = Time::Waiting;
        times[CASES.len()] = Time::Not("not timed: no GPU");
        let words = as_words(&times);
        assert!(words.starts_with("Speed test, "), "{words}");
        assert!(words.contains("1,000 units moving: 0.025 ms"), "{words}");
        assert!(
            words.contains("A Cas module on 1,000 units: 1.40 ms"),
            "{words}"
        );
        assert!(
            words.contains(&format!("{}: not timed", CASES[5])),
            "{words}"
        );
        assert!(
            words.contains("Drawing 10,000 sprites, a frame: not timed: no GPU"),
            "{words}"
        );
        assert!(
            words.contains("Drawing 50,000 sprites, a frame: 0.025 ms"),
            "{words}"
        );
        let memory = names().position(|n| n == MEMORY_ROW).unwrap();
        times[memory] = Time::Megabytes(117.6);
        assert!(as_words(&times).contains("Memory for 100,000 entities: 118 MB"));
        assert!(as_words(&times).contains("50 sounds playing at once, a frame: 0.025 ms"));
        let commands = names().position(|n| n == WHY_ROWS[1]).unwrap();
        times[commands] = Time::Count(44_918);
        assert!(as_words(&times).contains("50,000 sprites: draw commands: 44918"));
        assert_eq!(words.lines().count(), names().count() + 1);
    }

    #[test]
    fn the_memory_a_big_level_takes_is_measured() {
        // Some memory, and not absurdly much: a record is about 1,100 bytes.
        match memory_for_entities(20_000) {
            Time::Megabytes(mb) => assert!(mb < 500.0, "{mb}"),
            Time::Not(why) => eprintln!("{why}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn small_times_keep_enough_figures_to_compare() {
        assert_eq!(shown(0.0037), "0.0037 ms");
        assert_eq!(shown(0.045), "0.045 ms");
        assert_eq!(shown(1.401), "1.40 ms");
    }
}
