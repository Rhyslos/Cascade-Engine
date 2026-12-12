//! File › Speed test…: the engine's own work timed on this computer, a
//! tick at a time (`game::speed_test`), so a speed change can be checked
//! on the computer a game is made on. It runs beside the editor, each
//! case's time showing as it's done, and Copy results puts them all on the
//! clipboard to paste where they're wanted.

use super::Editor;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use game::speed_test::CASES;
use std::sync::{Arc, Mutex};

/// The speed test's window: whether it's open, and each case's time once
/// it's been timed.
#[derive(Default)]
pub(super) struct SpeedTest {
    open: bool,
    times: Arc<Mutex<Vec<Option<f64>>>>,
}

impl SpeedTest {
    /// Times every case again, on a thread of its own, from the first.
    fn run(&mut self, ctx: &egui::Context) {
        if self.running() {
            return;
        }
        let times = Arc::new(Mutex::new(vec![None; CASES.len()]));
        self.times = Arc::clone(&times);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for n in 0..CASES.len() {
                let ms = game::speed_test::time_case(n);
                if let Ok(mut times) = times.lock() {
                    times[n] = Some(ms);
                }
                ctx.request_repaint();
            }
        });
    }

    /// Each case's time so far.
    fn times(&self) -> Vec<Option<f64>> {
        self.times.lock().map(|t| t.clone()).unwrap_or_default()
    }

    /// Whether a run has started and isn't finished.
    fn running(&self) -> bool {
        let times = self.times();
        !times.is_empty() && times.iter().any(Option::is_none)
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

/// The results as words, one case a line, to paste.
fn as_words(times: &[Option<f64>]) -> String {
    let mut words = format!(
        "Speed test, {} {}\n",
        crate::branding::NAME,
        env!("CARGO_PKG_VERSION")
    );
    for (name, ms) in CASES.iter().zip(times) {
        let ms = ms.map_or_else(|| "not timed".to_string(), shown);
        words.push_str(&format!("{name}: {ms}\n"));
    }
    words
}

impl Editor {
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
                    "Times the engine's own work on this computer, a tick at a time. \
                     Takes a few seconds; each time shows as it's done.",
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
                egui::Grid::new("speed test times")
                    .num_columns(2)
                    .spacing([4.0 * size::GAP, size::GAP])
                    .show(ui, |ui| {
                        widgets::label(ui, "What's timed", text::setting_hint(), colour::TEXT_META);
                        widgets::label(
                            ui,
                            "This computer",
                            text::setting_hint(),
                            colour::TEXT_META,
                        );
                        ui.end_row();
                        for (name, ms) in CASES.iter().zip(&times) {
                            widgets::label(ui, name, text::regular(13.0), colour::TEXT_BODY);
                            let (words, ink) = match ms {
                                Some(ms) => (shown(*ms), colour::TEXT_PRIMARY),
                                None => ("…".to_string(), colour::TEXT_FAINT),
                            };
                            widgets::label(ui, &words, text::setting_name(), ink);
                            ui.end_row();
                        }
                    });
                ui.add_space(size::GAP);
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
        let mut times = vec![Some(0.0245); CASES.len()];
        times[4] = Some(1.4);
        times[5] = None;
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
        assert_eq!(words.lines().count(), CASES.len() + 1);
    }

    #[test]
    fn small_times_keep_enough_figures_to_compare() {
        assert_eq!(shown(0.0037), "0.0037 ms");
        assert_eq!(shown(0.045), "0.045 ms");
        assert_eq!(shown(1.401), "1.40 ms");
    }
}
