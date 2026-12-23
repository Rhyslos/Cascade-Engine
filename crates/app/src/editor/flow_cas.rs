//! A flow shown as the Cas it becomes, and turned into a code file for good:
//! the way from nodes to code, which goes one way only.

use super::Editor;
use crate::ui::theme::{colour, size, text};
use crate::ui::{code_colours, widgets};
use eframe::egui;

/// The window showing a flow as Cas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ShownCas {
    /// The flow's place in the project.
    path: String,
    /// Its Cas.
    text: String,
    /// How many of its nodes are left out, for a mistake on them.
    left_out: usize,
    /// Whether turning it into a code file is being asked about.
    sure: bool,
}

impl Editor {
    /// Shows the flow in front as Cas, in a window over the editor.
    pub(super) fn show_flow_cas(&mut self) {
        let known = self.flow_known();
        let Some(page) = self.front_flow() else {
            return;
        };
        let made = game::flow::to_cas::to_cas(&page.flow, &page.name, &known, false);
        self.flow_cas = Some(ShownCas {
            path: page.path.clone(),
            text: made.text,
            left_out: made.mistakes.iter().filter(|m| !m.warning).count(),
            sure: false,
        });
    }

    /// Draws that window, while it's open.
    pub(super) fn flow_cas_window(&mut self, ctx: &egui::Context) {
        let Some(shown) = &mut self.flow_cas else {
            return;
        };
        let file = shown.path.rsplit('/').next().unwrap_or(&shown.path);
        let name = file.split('.').next().unwrap_or(file).to_string();
        let mut close = false;
        let mut turn = false;
        // Each of its two sides keeps its own size: the question is small.
        let modal = egui::Modal::new(egui::Id::new(("flow as cas", shown.sure)))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                let room = ctx.content_rect().size();
                ui.set_width((room.x * 0.7).clamp(320.0, 760.0));
                ui.spacing_mut().item_spacing.y = size::GAP;
                if shown.sure {
                    let title = format!("Turn {name} into a code file for good?");
                    widgets::label(ui, &title, text::card_name(), colour::TEXT_EMPHASIS);
                    widgets::sentence(
                        ui,
                        &format!(
                            "{name}.cas takes the flow's place: everything that uses {name} goes \
                             on using it. The flow goes to the Recycle Bin, and a code file can't \
                             be turned back into nodes."
                        ),
                    );
                    if shown.left_out > 0 {
                        let nodes = match shown.left_out {
                            1 => "1 node has a mistake and is".to_string(),
                            n => format!("{n} nodes have mistakes and are"),
                        };
                        crate::ui::fields::tip_line_in(
                            ui,
                            &format!("{nodes} left out of it."),
                            colour::WARNING,
                        );
                    }
                } else {
                    let title = format!("{name} as Cas");
                    widgets::label(ui, &title, text::card_name(), colour::TEXT_EMPHASIS);
                    egui::ScrollArea::vertical()
                        .max_height((room.y * 0.6).max(160.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let job =
                                code_colours::job(&shown.text, colour::TEXT_BODY, f32::INFINITY);
                            egui::ScrollArea::horizontal().show(ui, |ui| {
                                ui.add(egui::Label::new(job).selectable(true));
                            });
                        });
                }
                ui.add_space(size::GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                    if shown.sure {
                        if widgets::primary(ui, "Turn it into code").clicked() {
                            turn = true;
                        }
                        if widgets::plain(ui, "Cancel").clicked() {
                            shown.sure = false;
                        }
                        return;
                    }
                    if widgets::primary(ui, "Close").clicked() {
                        close = true;
                    }
                    if widgets::plain(ui, "Copy").clicked() {
                        ui.ctx().copy_text(shown.text.clone());
                    }
                    if widgets::plain(ui, "Make it a code file…").clicked() {
                        shown.sure = true;
                    }
                });
            });
        if turn {
            self.turn_flow_into_code();
        } else if close || modal.should_close() {
            self.flow_cas = None;
        }
    }

    /// Puts a code file where the flow shown as Cas is, for good: the flow
    /// goes to the Recycle Bin.
    pub(super) fn turn_flow_into_code(&mut self) {
        let Some(shown) = self.flow_cas.take() else {
            return;
        };
        let Some(library) = &mut self.library else {
            return;
        };
        let stem = shown.path.trim_end_matches(".cflow");
        let to = format!("{stem}.cas");
        let full = library.root().join(&to);
        if full.exists() {
            self.message = Some(format!("There's a {to} already: rename one of them first."));
            return;
        }
        // The flow goes first, so the two are never there at once.
        if let Err(why) = library.delete(&shown.path) {
            self.message = Some(format!("Couldn't move {} away: {why}", shown.path));
            return;
        }
        let written = crate::files::write_whole(&full, &shown.text);
        library.rescan();
        if let Some(at) = self.flows.iter().position(|f| f.path == shown.path) {
            self.close_flow(at);
        }
        self.message = Some(match written {
            Ok(()) => format!("{} is a code file now", shown.path),
            Err(why) => {
                format!("Couldn't write {to}: {why}. The flow is in the Recycle Bin, to put back.")
            }
        });
        self.open_code(&to);
    }
}
