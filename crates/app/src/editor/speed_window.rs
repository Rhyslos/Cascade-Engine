//! File › Speed test…: the engine timed on this computer, so a speed
//! change can be checked on the computer a game is made on. Two groups:
//! the engine's own work, a tick at a time (`game::speed_test`), and the
//! computer as a whole (drawing on the GPU, `render::time_drawing`). It
//! runs beside the editor, each time showing as it's done, and Copy
//! results puts them all on the clipboard to paste where they're wanted.

use super::Editor;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use eframe::{egui_wgpu, wgpu};
use game::speed_test::CASES;
use std::sync::{Arc, Mutex};

/// The second group: what times the computer as a whole, each with how
/// many sprites it draws.
const DRAWING: [(&str, usize); 2] = [
    ("Drawing 10,000 sprites, a frame", 10_000),
    ("Drawing 50,000 sprites, a frame", 50_000),
];

/// A row's time: still to come, timed, or not timed (with why).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Time {
    Waiting,
    Took(f64),
    Not(&'static str),
}

/// The speed test's window: whether it's open, each row's time, and the
/// GPU to draw on.
#[derive(Default)]
pub(super) struct SpeedTest {
    open: bool,
    times: Arc<Mutex<Vec<Time>>>,
    gpu: Option<(wgpu::Device, wgpu::Queue)>,
}

/// Every row's name, the engine's first, then the computer's.
fn names() -> impl Iterator<Item = &'static str> {
    CASES
        .iter()
        .copied()
        .chain(DRAWING.iter().map(|(name, _)| *name))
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
            for (k, (_, count)) in DRAWING.iter().enumerate() {
                let time = match &gpu {
                    Some((device, queue)) => render::time_drawing(device, queue, *count, 30)
                        .map_or(Time::Not("not timed: the GPU didn't answer"), Time::Took),
                    None => Time::Not("not timed: no GPU"),
                };
                set(CASES.len() + k, time);
            }
        });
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
        Time::Not(why) => why.to_string(),
    }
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
            self.speed.gpu = Some((gpu.device.clone(), gpu.queue.clone()));
        }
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
                                    Time::Took(_) => colour::TEXT_PRIMARY,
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
            words.contains("A Veer module on 1,000 units: 1.40 ms"),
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
        assert_eq!(words.lines().count(), names().count() + 1);
    }

    #[test]
    fn small_times_keep_enough_figures_to_compare() {
        assert_eq!(shown(0.0037), "0.0037 ms");
        assert_eq!(shown(0.045), "0.045 ms");
        assert_eq!(shown(1.401), "1.40 ms");
    }
}
