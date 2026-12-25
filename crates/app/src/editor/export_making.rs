//! Making the project's exports, one after another, each on a thread; and
//! what's done with each once it's made.

use super::Editor;
use crate::export::{self, Ready, Settings};
use crate::player;
use crate::project::Project;
use crate::ui::fields;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// An export made, or not: why.
pub(super) struct Made {
    pub(super) result: Result<export::Done, String>,
    pub(super) took: std::time::Duration,
}

/// An export being made.
pub(super) struct Going {
    pub(super) settings: Settings,
    /// What it's doing, and how much of that is done.
    doing: Arc<Mutex<(String, f32)>>,
    stop: Arc<AtomicBool>,
    done: Receiver<Result<export::Done, String>>,
    since: Instant,
    /// Whether it's made with others, or by itself.
    is_one: bool,
}

impl Editor {
    /// The one being made: what it's doing, and stopping it.
    pub(super) fn export_going(&mut self, ui: &mut Ui) {
        let waiting = self.export_page.waiting.len();
        let Some(going) = &self.export_page.going else {
            return;
        };
        let (doing, share) = going.doing.lock().map(|d| d.clone()).unwrap_or_default();
        let is_stopping = going.stop.load(Ordering::Relaxed);
        let mut stop = false;
        fields::card(ui, &format!("Exporting {}", going.settings.name), |ui| {
            let words = if is_stopping { "Stopping…" } else { &doing };
            fields::tip_line_in(ui, words, colour::TEXT_BODY);
            let (bar, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), size::GAP / 2.0),
                egui::Sense::hover(),
            );
            widgets::progress_bar(ui, bar, share, colour::ACCENT);
            if waiting > 0 {
                let after = format!("Then {}.", export::count(waiting, "more export"));
                fields::tip_line_in(ui, &after, colour::TEXT_META);
            }
            ui.add_space(size::GAP);
            stop = widgets::plain(ui, "Stop").clicked();
        });
        if stop {
            going.stop.store(true, Ordering::Relaxed);
            self.export_page.waiting.clear();
        }
        // Its trying takes time with nothing told.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    /// Makes the exports `make`, one after another, asking for the
    /// certificate's password first where one's signed.
    pub(super) fn make_exports(&mut self, make: Vec<Settings>) {
        if self.export_page.going.is_some() {
            self.message = Some("An export is being made already".into());
            return;
        }
        let is_signed = make.iter().any(|export| !export.certificate.is_empty());
        if is_signed && self.export_page.password.is_empty() {
            self.export_page.asks_password = Some(make);
            return;
        }
        let saved = self.save_pages_for_play();
        if !saved.is_empty() {
            self.message = Some(format!("Saved {}, and exporting", saved.join(", ")));
        }
        self.keep_save_folder();
        let is_one = make.len() == 1;
        self.export_page.waiting = make;
        self.next_export(is_one);
    }

    /// Keeps the game's name as its saves' folder at the first export, so
    /// players' saves are still found once it's renamed.
    fn keep_save_folder(&mut self) {
        if let Some(project) = &mut self.project
            && project.file.about.save_folder.is_empty()
        {
            project.file.about.save_folder = project.file.name.clone();
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the save folder's name: {why}"));
            }
        }
    }

    /// Starts on the next export waiting.
    fn next_export(&mut self, is_one: bool) {
        if self.export_page.waiting.is_empty() {
            return;
        }
        let settings = self.export_page.waiting.remove(0);
        let Some(project) = self.project.clone() else {
            return;
        };
        let input = self.code_input();
        let doing = Arc::new(Mutex::new(("Looking through the game".to_string(), 0.0)));
        let stop = Arc::new(AtomicBool::new(false));
        let (send, done) = channel();
        let password = self.export_page.password.clone();
        self.export_page.going = Some(Going {
            settings: settings.clone(),
            doing: doing.clone(),
            stop: stop.clone(),
            done,
            since: Instant::now(),
            is_one,
        });
        std::thread::spawn(move || {
            let _ = send.send(make(project, input, &settings, &password, &doing, &stop));
        });
    }

    /// Takes in the export being made once it's done, whichever page is in
    /// front, and starts the next.
    pub(super) fn keep_exporting(&mut self, ctx: &egui::Context) {
        let Some(going) = &self.export_page.going else {
            return;
        };
        let result = match going.done.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                Err("something in Cascade went wrong as it was made".to_string())
            }
        };
        let Some(going) = self.export_page.going.take() else {
            return;
        };
        let name = going.settings.name.clone();
        self.message = Some(match &result {
            Ok(_) => format!("Exported {name} to {}", going.settings.place()),
            Err(why) => format!("{name} couldn't be exported: {why}"),
        });
        let is_well = result.as_ref().is_ok_and(export::Done::works);
        if self.export_shown().name == name {
            self.export_page.shows_made = true;
        }
        if result.as_ref().is_err_and(|why| why.contains("password")) {
            self.export_page.password.clear();
        }
        if let Ok(done) = &result
            && going.is_one
            && is_well
        {
            match going.settings.then {
                export::Then::Nothing => {}
                export::Then::OpenFolder => self.open_export_folder(&done.folder.clone()),
                export::Then::PlayIt => self.play_export(&done.clone()),
            }
        }
        self.export_page.made.insert(
            name,
            Made {
                took: going.since.elapsed(),
                result,
            },
        );
        self.next_export(going.is_one);
    }

    pub(super) fn open_export_folder(&mut self, folder: &std::path::Path) {
        if let Err(why) = crate::code::open_outside(folder) {
            self.message = Some(format!("Its folder couldn't be opened: {why}"));
        }
    }

    /// Starts the finished game `done`, as a player would.
    pub(super) fn play_export(&mut self, done: &export::Done) {
        let Some(program) = &done.program else {
            self.open_export_folder(&done.folder);
            return;
        };
        let started = std::process::Command::new(program)
            .current_dir(&done.folder)
            .spawn();
        if let Err(why) = started {
            self.message = Some(format!("The game couldn't be started: {why}"));
        }
    }

    /// The window asking for the certificate's password, while it's needed.
    pub(super) fn password_dialog(&mut self, ctx: &egui::Context) {
        let page = &mut self.export_page;
        if page.asks_password.is_none() {
            return;
        }
        let mut answer = widgets::NameAnswer::Typing;
        let modal = egui::Modal::new(egui::Id::new("certificate password"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(size::NEW_PROJECT_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                let title = "The certificate's password";
                widgets::label(ui, title, text::card_name(), colour::TEXT_EMPHASIS);
                let field = fields::password_box(ui, title, &mut page.password);
                if !ui.ctx().text_edit_focused() {
                    field.request_focus();
                }
                fields::tip_line_in(
                    ui,
                    "To sign the game with. It's kept only until Cascade closes, and never written down.",
                    colour::TEXT_META,
                );
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    answer = widgets::NameAnswer::Make;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                    if widgets::primary(ui, "Export").clicked() {
                        answer = widgets::NameAnswer::Make;
                    }
                    if widgets::plain(ui, "Cancel").clicked() {
                        answer = widgets::NameAnswer::Cancel;
                    }
                });
            });
        if modal.should_close() && answer == widgets::NameAnswer::Typing {
            answer = widgets::NameAnswer::Cancel;
        }
        match answer {
            widgets::NameAnswer::Typing => {}
            widgets::NameAnswer::Cancel => {
                page.password.clear();
                page.asks_password = None;
            }
            widgets::NameAnswer::Make if page.password.is_empty() => {}
            widgets::NameAnswer::Make => {
                let make = page.asks_password.take().unwrap_or_default();
                self.make_exports(make);
            }
        }
    }
}

/// Makes the export `settings` of `project`: a thread's work.
fn make(
    project: Project,
    input: crate::code::Input,
    settings: &Settings,
    password: &str,
    doing: &Mutex<(String, f32)>,
    stop: &AtomicBool,
) -> Result<export::Done, String> {
    let player = player::program()?;
    let ready = Ready::new(project, input);
    let with = export::With {
        player: &player,
        password,
    };
    let watch = export::Watch {
        doing: &|words, share| {
            if let Ok(mut doing) = doing.lock() {
                *doing = (words.to_string(), share);
            }
        },
        stop,
    };
    export::make(&ready, settings, &with, &watch)
}
