//! Never losing work by surprise. Closing a tab with changes not saved,
//! or leaving every tab (quitting by the menu or the window's close
//! button), first asks: **Save**,
//! **Don't save** or **Cancel**, a tab at a time, each brought to the
//! front as it's asked about. Save saves (asking where, for a document
//! never saved) and then goes on; Don't save goes on, losing the changes
//! (when leaving every tab, that tab closes); Cancel stays. A tab shows a
//! dot while it has changes. Opening a level or starting a new entity
//! never asks: it opens on a tab of its own (`documents.rs`).
//!
//! Every page saves the same way as a level: nothing is kept until Ctrl + S
//! (or the tab's Save). A page's tab shows the same dot, closing it asks
//! the same question, and leaving every tab asks about each page too.

use super::Editor;
use super::doc_tabs::{DocTab, Front};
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
    /// Close the page whose tab is asked about (`Unsaved::page`).
    ClosePage,
    /// Close Cascade.
    Quit,
    /// Open another project, leaving every tab.
    Project(PathBuf),
}

/// What the question remembers.
#[derive(Debug, Default)]
pub(super) struct Unsaved {
    /// Where the person is going, while the question is open.
    pub(super) asking: Option<Leaving>,
    /// Where they're going once the level is saved somewhere new, while
    /// the Save window is open.
    after_saving: Option<Leaving>,
    /// Whether closing has been agreed to, so the window may close.
    pub(super) quit_agreed: bool,
    /// The page asked about, while the question is about a page rather
    /// than the level in front.
    page: Option<DocTab>,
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
        self.unsaved.page = None;
        match then {
            Leaving::Level(_) | Leaving::NewEntity => self.go(then),
            Leaving::CloseTab if self.has_unsaved() => self.unsaved.asking = Some(then),
            Leaving::CloseTab | Leaving::ClosePage => self.go(then),
            Leaving::Quit | Leaving::Project(_) => {
                if let Some(tab) = self.first_unsaved() {
                    self.switch_to(tab);
                    self.unsaved.asking = Some(then);
                } else if let Some(tab) = self.first_unsaved_page() {
                    self.ask_about_page(tab, then);
                } else {
                    self.go(then);
                }
            }
        }
    }

    /// Closes the page on `tab`, asking first if it has changes not saved.
    pub(super) fn close_page_asking(&mut self, tab: DocTab) {
        if self.page_unsaved(tab) {
            self.ask_about_page(tab, Leaving::ClosePage);
        } else {
            self.doc_tab_close(tab);
        }
    }

    /// Brings the page on `tab` forward and asks about its changes, then
    /// goes on to `then`.
    fn ask_about_page(&mut self, tab: DocTab, then: Leaving) {
        self.doc_tab_forward(tab);
        // A screen or conversation behind comes forward onto the front tab.
        let tab = match tab {
            DocTab::ScreenBehind(_) => DocTab::Screen,
            DocTab::ConversationBehind(_) => DocTab::Conversation,
            other => other,
        };
        self.unsaved.page = Some(tab);
        self.unsaved.asking = Some(then);
    }

    /// Brings forward the page on `tab`, which has changes not saved,
    /// instead of opening `wanted` over it: says how to go on if `wanted`
    /// is another file.
    pub(super) fn keep_unsaved_page(&mut self, tab: DocTab, wanted: &str) {
        self.doc_tab_forward(tab);
        let showing = match tab {
            DocTab::Clips => self.clips_page.as_ref().map(|p| p.path.clone()),
            DocTab::Skeleton => self.skeleton_page.as_ref().map(|p| p.file().to_string()),
            DocTab::TileMap => self.tile_map_page.as_ref().map(|p| p.file().to_string()),
            DocTab::Sheet => self.sheet_page.as_ref().map(|p| p.file().to_string()),
            DocTab::Code => self.code_page.as_ref().map(|p| p.file.clone()),
            _ => None,
        };
        if showing.as_deref() != Some(wanted) {
            let name = self.doc_tab_look(tab, &[]).1;
            self.message = Some(format!(
                "{name} has changes not saved: press Ctrl + S to save them, or close its tab, then open {wanted}"
            ));
        }
    }

    /// Whether the page on `tab` (not a level's) has changes not saved.
    pub(super) fn page_unsaved(&self, tab: DocTab) -> bool {
        match tab {
            DocTab::Clips => self.clips_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::Screen => self.screen_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::ScreenBehind(at) => self.screens_behind.get(at).is_some_and(|p| p.unsaved),
            DocTab::Conversation => self.conversation_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::ConversationBehind(at) => {
                self.conversations_behind.get(at).is_some_and(|p| p.unsaved)
            }
            DocTab::Skeleton => self.skeleton_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::TileMap => self.tile_map_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::Sheet => self.sheet_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::Code => self.code_page.as_ref().is_some_and(|p| p.unsaved),
            DocTab::Table(at) => self.tables.get(at).is_some_and(|t| t.unsaved),
            DocTab::Effect(at) => self.effect_unsaved(at),
            DocTab::Sound(at) => self.sound_open(at).is_some_and(|(.., unsaved)| unsaved),
            DocTab::Moment(at) => self.moment_open(at).is_some_and(|(.., unsaved)| unsaved),
            DocTab::Material(at) => (self.material_page.files.tab(at)).is_some_and(|(.., is)| is),
            DocTab::States(at) => (self.states_page.files.tab(at)).is_some_and(|(.., is)| is),
            DocTab::Model(at) => (self.model_page.files.tab(at)).is_some_and(|(.., is)| is),
            DocTab::Flow(at) => self.flow_unsaved(at),
            DocTab::Level(_)
            | DocTab::Translations
            | DocTab::Game
            | DocTab::Settings
            | DocTab::Export
            | DocTab::Picture => false,
        }
    }

    /// The first page, in the tabs' order, with changes not saved.
    pub(super) fn first_unsaved_page(&self) -> Option<DocTab> {
        self.open_doc_tabs()
            .into_iter()
            .find(|t| self.page_unsaved(*t))
    }

    /// Saves the page in front, if a page's tab is: `None` if none is,
    /// otherwise whether it's saved.
    pub(super) fn save_front_page(&mut self) -> Option<bool> {
        Some(if self.tile_map_in_front() {
            self.save_tile_map()
        } else if self.sheet_in_front() {
            self.save_sheet()
        } else if self.front() == Front::Screen {
            self.save_screen()
        } else if self.front() == Front::Clips {
            self.save_clips()
        } else if self.front_table().is_some() {
            self.save_front_table()
        } else if self.front() == Front::Skeleton {
            self.save_skeleton()
        } else if self.front() == Front::Conversation {
            self.save_conversation()
        } else if self.front() == Front::Flow {
            self.save_flow()
        } else if self.effect_in_front() {
            self.save_effect()
        } else if self.front() == super::doc_tabs::Front::Sound {
            self.save_sound()
        } else if self.front() == Front::Moment {
            self.save_moment()
        } else if self.front() == Front::Material {
            self.save_material()
        } else if self.front() == Front::States {
            self.save_states()
        } else if self.front() == Front::Model {
            self.save_model()
        } else if self.front() == Front::Code {
            self.save_code()
        } else {
            return None;
        })
    }

    /// Saves every page with changes not saved, as Play starts, so the
    /// game plays what the pages show; their names.
    pub(super) fn save_pages_for_play(&mut self) -> Vec<String> {
        self.keep_project();
        let mut saved = Vec::new();
        let looks = self.tab_looks();
        let before = self
            .open_doc_tabs()
            .into_iter()
            .find(|t| self.doc_tab_look(*t, &looks).2)
            .map(|t| self.doc_tab_key(t));
        while let Some(tab) = self.first_unsaved_page() {
            let name = self.doc_tab_look(tab, &[]).1;
            self.doc_tab_forward(tab);
            if self.save_front_page() != Some(true) {
                break;
            }
            saved.push(name);
        }
        if let Some(key) = before
            && let Some(tab) = self
                .open_doc_tabs()
                .into_iter()
                .find(|t| self.doc_tab_key(*t) == key)
        {
            self.doc_tab_forward(tab);
        }
        saved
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
            Leaving::ClosePage => {
                if let Some(tab) = self.unsaved.page.take() {
                    let name = self.doc_tab_look(tab, &[]).1;
                    self.doc_tab_close(tab);
                    self.message = Some(format!("Closed {name}"));
                }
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
        let page = self.unsaved.page;
        let name = match page {
            Some(tab) => self.doc_tab_look(tab, &[]).1,
            None => self.level_name(),
        };
        let mut answer = None;
        let frame = widgets::dialog_frame();
        let waiting = match self.review.changes.len() {
            _ if page.is_some() => "If you don't save them, they're lost.".to_string(),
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
        if let Some(tab) = page {
            self.answer_about_page(tab, answer, then);
            return;
        }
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
                            self.entity_ending()
                        } else {
                            crate::level_file::EXTENSION
                        };
                        self.file_window.ask(Purpose::Save, &name, extension);
                    }
                }
            }
        }
    }

    /// Carries out the answer about the page on `tab`: Save saves it and
    /// goes on, Don't save closes it, losing its changes, and goes on.
    fn answer_about_page(&mut self, tab: DocTab, answer: Answer, then: Leaving) {
        match answer {
            Answer::Cancel => self.unsaved.page = None,
            Answer::Save => {
                if self.save_front_page() != Some(true) {
                    self.unsaved.page = None;
                    return;
                }
                match then {
                    Leaving::ClosePage => self.go(then),
                    _ => self.leave(then),
                }
            }
            Answer::DontSave => {
                self.unsaved.page = None;
                self.doc_tab_close(tab);
                if then != Leaving::ClosePage {
                    self.leave(then);
                }
            }
        }
    }
}
