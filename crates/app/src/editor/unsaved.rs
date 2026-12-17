//! Never losing work by surprise. Closing a tab with changes not saved,
//! or leaving every tab (quitting by the menu or the window's close
//! button), first asks: **Save**,
//! **Don't save** or **Cancel**, a tab at a time, each brought to the
//! front as it's asked about. Save saves (asking where, for a document
//! never saved) and then goes on; Don't save goes on, losing the changes
//! (when leaving every tab, that tab closes); Cancel stays. A tab shows a
//! dot while it has changes. Opening a level or starting a new entity
//! never asks: it opens on a tab of its own (`documents.rs`).

use super::Editor;
use crate::level_file::Purpose;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use std::path::PathBuf;

/// What leaving the level would do, once its changes are dealt with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Leaving {
    /// Open the level or entity file at this file, on its own tab.
    Level(PathBuf),
    /// Close the tab in front.
    CloseTab,
    /// Start a new entity file, on its own tab.
    NewEntity,
    /// Close Cascade.
    Quit,
    /// Open another project, leaving every tab.
    Project(PathBuf),
}

/// What the question remembers.
#[derive(Debug, Default)]
pub(super) struct Unsaved {
    /// Where the person is going, while the question is open.
    asking: Option<Leaving>,
    /// Where they're going once the level is saved somewhere new, while
    /// the Save window is open.
    after_saving: Option<Leaving>,
    /// Whether closing has been agreed to, so the window may close.
    pub(super) quit_agreed: bool,
}

/// The pop-up's choices.
enum Answer {
    Save,
    DontSave,
    Cancel,
}

impl Editor {
    /// Whether the tab in front has changes not saved, or changes made while
    /// playing not yet kept or thrown away.
    pub(crate) fn has_unsaved(&self) -> bool {
        !self.history.is_saved() || !self.review.changes.is_empty()
    }

    /// Whether closing Cascade has been agreed to.
    pub(crate) fn quit_agreed(&self) -> bool {
        self.unsaved.quit_agreed
    }

    /// Leaves for `then`: a level or a new entity opens on its own tab at
    /// once; closing the tab in front asks first if it has changes not
    /// saved; leaving every tab asks about each tab with changes in turn.
    pub(crate) fn leave(&mut self, then: Leaving) {
        match then {
            Leaving::Level(_) | Leaving::NewEntity => self.go(then),
            Leaving::CloseTab if self.has_unsaved() => self.unsaved.asking = Some(then),
            Leaving::CloseTab => self.go(then),
            Leaving::Quit | Leaving::Project(_) => match self.first_unsaved() {
                Some(tab) => {
                    self.switch_to(tab);
                    self.unsaved.asking = Some(then);
                }
                None => self.go(then),
            },
        }
    }

    /// Goes where leaving was going.
    fn go(&mut self, then: Leaving) {
        match then {
            Leaving::Level(path) => self.open_in_tab(path),
            Leaving::CloseTab => {
                let name = self.level_name();
                self.close_front_tab();
                self.message = Some(format!("Closed {name}"));
            }
            Leaving::NewEntity => {
                self.add_tab();
                self.new_entity();
            }
            Leaving::Quit => {
                self.unsaved.quit_agreed = true;
                self.quit_now = true;
            }
            Leaving::Project(path) => {
                self.message = Some(match self.open_project(&path) {
                    Ok(name) => format!("Opened {name}"),
                    Err(why) => format!("That project can't be opened: {why}"),
                });
            }
        }
    }

    /// After the Save window chose where (or nothing): goes on if the
    /// level was saved there.
    pub(super) fn saved_as(&mut self, saved: bool) {
        if let Some(then) = self.unsaved.after_saving.take()
            && saved
        {
            self.leave(then);
        }
    }

    /// The question, while it's open.
    pub(super) fn unsaved_question(&mut self, ctx: &egui::Context) {
        let Some(then) = self.unsaved.asking.clone() else {
            return;
        };
        let name = self.level_name();
        let mut answer = None;
        let frame = widgets::dialog_frame();
        let waiting = match self.review.changes.len() {
            0 => "If you don't save them, they're lost.".to_string(),
            1 => "If you don't save them, they're lost, and so is the change made while playing that waits in Changes: Cancel to keep it first.".to_string(),
            n => format!("If you don't save them, they're lost, and so are the {n} changes made while playing that wait in Changes: Cancel to keep them first."),
        };
        let modal = egui::Modal::new(egui::Id::new("unsaved changes"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(size::NEW_PROJECT_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                widgets::label(
                    ui,
                    &format!("Save the changes to {name}?"),
                    text::card_name(),
                    colour::TEXT_EMPHASIS,
                );
                widgets::sentence(ui, &waiting);
                ui.add_space(size::GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                    if widgets::primary(ui, "Save").clicked() {
                        answer = Some(Answer::Save);
                    }
                    if widgets::plain(ui, "Don't save").clicked() {
                        answer = Some(Answer::DontSave);
                    }
                    if widgets::plain(ui, "Cancel").clicked() {
                        answer = Some(Answer::Cancel);
                    }
                });
            });
        if modal.should_close() && answer.is_none() {
            answer = Some(Answer::Cancel);
        }
        let Some(answer) = answer else {
            return;
        };
        self.unsaved.asking = None;
        match answer {
            Answer::Cancel => {}
            Answer::DontSave => match then {
                // Leaving every tab: this one closes, and the next with
                // changes is asked about.
                Leaving::Quit | Leaving::Project(_) => {
                    self.close_front_tab();
                    self.leave(then);
                }
                _ => self.go(then),
            },
            Answer::Save => {
                self.stop();
                match self.path.clone() {
                    Some(path) => {
                        if self.save(path) {
                            self.leave(then);
                        }
                    }
                    None => {
                        self.unsaved.after_saving = Some(then);
                        let name = if self.path.is_none() && self.project.is_none() {
                            "Level".to_string()
                        } else {
                            self.level_name()
                        };
                        let extension = if self.entity_file {
                            crate::level_file::ENTITY_EXTENSION
                        } else {
                            crate::level_file::EXTENSION
                        };
                        self.file_window.ask(Purpose::Save, &name, extension);
                    }
                }
            }
        }
    }
}
