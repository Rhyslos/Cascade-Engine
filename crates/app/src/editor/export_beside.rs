//! Beside the Export page's settings: the buttons that make the game, what's
//! good to know first, and about how big it'll be, worked out on a thread as
//! the settings change.

use super::Editor;
use crate::export::{self, Good, Guess, Ready, Settings, Sizes};
use crate::player;
use crate::project::ProjectFile;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Ui};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The most of the files left out that are listed.
const LISTED: usize = 200;

/// What the guess of an export depends on.
#[derive(Clone, PartialEq)]
pub(super) struct Looked {
    /// The Library, as it's changed, and the project but for its exports.
    revision: u64,
    file: ProjectFile,
    features: Vec<String>,
    settings: Settings,
}

impl Looked {
    /// Whether the project itself is as it was for `other`.
    fn is_same_project(&self, other: &Self) -> bool {
        (self.revision, &self.file, &self.features)
            == (other.revision, &other.file, &other.features)
    }
}

/// What a look at an export finds.
pub(super) type Found = (Arc<Ready>, Guess);

/// The project, read and checked as an export would, and what's guessed of
/// the one shown: worked out on a thread, again when something changes.
#[derive(Default)]
pub(super) struct Looking {
    ready: Option<Arc<Ready>>,
    sizes: Arc<Sizes>,
    pub(super) guess: Guess,
    /// What `guess` is of.
    of: Option<Looked>,
    pub(super) working: Option<(Looked, Receiver<Found>)>,
}

/// `bytes`, in the words people know.
pub(super) fn megabytes(bytes: u64) -> String {
    let mega = bytes as f64 / 1_000_000.0;
    match mega {
        _ if bytes < 1000 => format!("{bytes} bytes"),
        m if m < 1.0 => format!("{:.0} KB", bytes as f64 / 1000.0),
        m if m < 100.0 => format!("{m:.1} MB"),
        m if m < 1000.0 => format!("{m:.0} MB"),
        m => format!("{:.2} GB", m / 1000.0),
    }
}

/// A mark before a line, saying how a thing went.
pub(super) fn mark(ui: &mut Ui, good: Good) {
    let (icon, ink) = match good {
        Good::Yes => (Icon::Check, colour::SUCCESS_TEXT),
        Good::Note => (Icon::Info, colour::TEXT_META),
        Good::Hint => (Icon::WarningOutline, colour::WARNING),
        Good::No => (Icon::WarningOutline, colour::ERROR),
    };
    let side = size::ICON_SMALL;
    let (spot, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    crate::ui::icons::icon(ui.painter(), spot, icon, ink);
}

/// Words after their mark, wrapped, and `link` at their end when there's one:
/// whether that was clicked.
pub(super) fn marked_line(ui: &mut Ui, good: Good, words: &str, link: &str) -> bool {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        mark(ui, good);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            fields::tip_line_in(ui, words, colour::TEXT_BODY);
            !link.is_empty() && widgets::clickable_words(ui, link, colour::ACCENT).clicked()
        })
        .inner
    })
    .inner
}

/// What takes room, as a bar and a line for each.
pub(super) fn room_card(ui: &mut Ui, title: &str, room: &[(&'static str, u64)], under: &str) {
    let ink_of = |name: &str| match name {
        "Pictures" => colour::ACCENT,
        "Sounds and music" => colour::KIND_SOUND,
        "The engine itself" => colour::KIND_TILE_MAP,
        _ => colour::TEXT_META,
    };
    let whole: u64 = room.iter().map(|(_, bytes)| bytes).sum();
    fields::card(ui, title, |ui| {
        let (bar, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), size::GAP),
            egui::Sense::hover(),
        );
        let mut left = bar.left();
        for (name, bytes) in room.iter().filter(|(_, bytes)| *bytes > 0) {
            let share = *bytes as f32 / whole.max(1) as f32;
            let part = Rect::from_min_size(
                egui::pos2(left, bar.top()),
                egui::vec2(bar.width() * share, bar.height()),
            );
            ui.painter().rect_filled(part, 0.0, ink_of(name));
            left = part.right();
        }
        ui.add_space(size::ROW_GAP);
        for (name, bytes) in room {
            line_with_size(ui, name, *bytes);
        }
        line_with_size(ui, "All of it", whole);
        if !under.is_empty() {
            fields::tip_line_in(ui, under, colour::TEXT_META);
        }
    });
}

/// A name, and how many bytes it takes at the right.
pub(super) fn line_with_size(ui: &mut Ui, name: &str, bytes: u64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        let size = megabytes(bytes);
        let wide = widgets::width_of(ui, &size, text::row()) + 2.0 * size::GAP;
        let room = egui::vec2(ui.available_width() - wide, size::ICON_SMALL);
        ui.allocate_ui_with_layout(
            room,
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(room.x);
                widgets::shortened(ui, name, text::row(), colour::TEXT_META).on_hover_text(name);
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::label(ui, &size, text::row(), colour::TEXT_BODY);
        });
    });
}

impl Editor {
    /// The right side while the page is in front: making the game, and what's
    /// good to know first.
    pub(super) fn exports_beside(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area.shrink(size::CARD_GAP))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let shown = self.export_shown();
        egui::ScrollArea::vertical()
            .id_salt("beside the exports")
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                ui.spacing_mut().item_spacing.y = size::CARD_GAP;
                if self.export_page.going.is_some() {
                    self.export_going(ui);
                } else if self.export_page.shows_made
                    && self.export_page.made.contains_key(&shown.name)
                {
                    self.beside_made(ui, &shown);
                    return;
                } else {
                    self.export_buttons(ui, &shown);
                }
                self.before_exporting(ui, &shown);
                let looking = &self.export_page.looking;
                let under = if looking.working.is_some() {
                    "Being worked out…"
                } else {
                    "Worked out from your files as you change settings."
                };
                room_card(ui, "About how big", &looking.guess.room, under);
                fields::card(ui, "Without the window", |ui| {
                    fields::tip_line_in(
                        ui,
                        "The same export from a script or a build machine:",
                        colour::TEXT_META,
                    );
                    let project = self.project.as_ref().map(|p| p.root.display().to_string());
                    let line = format!(
                        "{} --export \"{}\" \"{}\"",
                        crate::branding::APP_ID,
                        project.unwrap_or_default(),
                        shown.name
                    );
                    fields::tip_line_in(ui, &line, colour::TEXT_BODY);
                    if widgets::clickable_words(ui, "Copy it", colour::ACCENT).clicked() {
                        ui.ctx().copy_text(line);
                    }
                });
            });
    }

    fn export_buttons(&mut self, ui: &mut Ui, shown: &Settings) {
        let exports = self.exports();
        let mut make = None;
        ui.horizontal_wrapped(|ui| {
            if widgets::primary(ui, &format!("Export {}", shown.name)).clicked() {
                make = Some(vec![shown.clone()]);
            }
            let all = match exports.len() {
                1 => return,
                2 => "Export both".to_string(),
                n => format!("Export all {n}"),
            };
            if widgets::plain(ui, &all).clicked() {
                make = Some(exports);
            }
        });
        if self.export_page.made.contains_key(&shown.name)
            && widgets::clickable_words(ui, "What came of the last one", colour::ACCENT).clicked()
        {
            self.export_page.shows_made = true;
        }
        if let Some(make) = make {
            self.make_exports(make);
        }
    }

    /// What's good to know before exporting, each with a way to mend it.
    fn before_exporting(&mut self, ui: &mut Ui, shown: &Settings) {
        let guess = &self.export_page.looking.guess;
        let is_known = self.export_page.looking.of.is_some();
        let (unused, trouble) = (guess.unused.clone(), guess.trouble.clone());
        let problems = self.problems.len();
        let is_unsaved = self.first_unsaved().is_some();
        let missing = self.missing_from(shown);
        let mut keep = None;
        let (mut lists, mut sees_problems) = (self.export_page.lists_unused, false);
        fields::card(ui, "Before you export", |ui| {
            match &trouble {
                Some(why) => {
                    let words = format!("It can't be exported: {}", why.trim_end_matches('.'));
                    marked_line(ui, Good::No, &words, "");
                }
                None if !is_known => {
                    marked_line(ui, Good::Note, "Looking through the game…", "");
                }
                None => {
                    marked_line(ui, Good::Yes, "The game checks out: no mistakes", "");
                }
            }
            if problems > 0 {
                let words = format!("{} in Problems", export::count(problems, "thing"));
                sees_problems = marked_line(ui, Good::Hint, &words, "See them");
            }
            if is_unsaved {
                let words = "A level isn't saved: the game has it as it was last saved";
                marked_line(ui, Good::Hint, words, "");
            }
            if missing.is_empty() {
                marked_line(ui, Good::Yes, "It has a name, a version and an icon", "");
            } else {
                let words = format!(
                    "It has no {}: set in Project settings, or in The program here",
                    missing.join(", and no ")
                );
                marked_line(ui, Good::Hint, &words, "");
            }
            if shown.certificate.is_empty() {
                let words = "Not signed: Windows may warn players the first time";
                marked_line(ui, Good::Hint, words, "");
            }
            if !export::has_notices() {
                let words = "This engine was built from its code, and has no list of its libraries' licences to put with the game: export from the installed one before sharing it";
                marked_line(ui, Good::Hint, words, "");
            }
            if !unused.is_empty() {
                let words = match unused.len() {
                    1 => "1 file nothing uses is left out".to_string(),
                    n => format!("{n} files nothing uses are left out"),
                };
                let link = if lists { "Hide them" } else { "See them" };
                if marked_line(ui, Good::Note, &words, link) {
                    lists = !lists;
                }
            }
            if lists && !unused.is_empty() {
                keep = left_out(ui, &unused);
            }
        });
        self.export_page.lists_unused = lists;
        if sees_problems {
            self.drawer_open = true;
            self.bottom_tab = super::BottomTab::Problems;
        }
        if let Some(path) = keep {
            self.change_shown(|export| export.always.push(path));
        }
    }

    /// Which of a version and an icon the export `shown` hasn't.
    pub(super) fn missing_from(&self, shown: &Settings) -> Vec<&'static str> {
        let Some(file) = self.project.as_ref().map(|p| &p.file) else {
            return Vec::new();
        };
        let own = shown.own_about.as_ref();
        let version = own.map_or(&file.version, |own| &own.version);
        let mut missing = Vec::new();
        if version.trim().is_empty() {
            missing.push("version");
        }
        if shown.icon.is_empty() && file.window.icon.is_empty() {
            missing.push("icon");
        }
        missing
    }

    /// Has the export shown looked at again, on a thread, when it or the
    /// project isn't as it was when that was last done.
    pub(super) fn look_at_export(&mut self, ctx: &egui::Context) {
        let looking = &mut self.export_page.looking;
        if let Some((_, waiting)) = &looking.working {
            match waiting.try_recv() {
                Ok((ready, guess)) => {
                    looking.ready = Some(ready);
                    looking.guess = guess;
                    looking.of = looking.working.take().map(|(of, _)| of);
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => looking.working = None,
            }
        }
        // Making one uses all the computer has.
        if self.export_page.going.is_some() {
            return;
        }
        let settings = self.export_shown();
        let (Some(project), Some(library)) = (self.project.clone(), &self.library) else {
            return;
        };
        let looked = Looked {
            revision: library.revision(),
            features: project.file.features(),
            file: ProjectFile {
                exports: Vec::new(),
                ..project.file.clone()
            },
            settings,
        };
        let looking = &self.export_page.looking;
        if looking.of.as_ref() == Some(&looked) {
            return;
        }
        let is_same = looking
            .of
            .as_ref()
            .is_some_and(|of| of.is_same_project(&looked));
        let ready = looking.ready.clone().filter(|_| is_same);
        let sizes = looking.sizes.clone();
        let input = ready.is_none().then(|| self.code_input());
        let (send, waiting) = channel();
        let (ctx, settings) = (ctx.clone(), looked.settings.clone());
        std::thread::spawn(move || {
            let ready = match (ready, input) {
                (Some(ready), _) => ready,
                (None, Some(input)) => Arc::new(Ready::new(project, input)),
                (None, None) => return,
            };
            let engine = player::program()
                .and_then(|program| std::fs::metadata(program).map_err(|e| e.to_string()));
            let engine = engine.map_or(0, |about| about.len());
            let guess = ready.guess(&settings, &sizes, engine);
            let _ = send.send((ready, guess));
            ctx.request_repaint();
        });
        self.export_page.looking.working = Some((looked, waiting));
    }
}

/// The files `unused`, each with a way to keep it: the one to keep.
fn left_out(ui: &mut Ui, unused: &[String]) -> Option<String> {
    let mut keep = None;
    widgets::popup_list(size::PAGE_BUTTON_H * 8.0).show(ui, |ui| {
        for path in unused.iter().take(LISTED) {
            ui.horizontal(|ui| {
                let wide = widgets::width_of(ui, "Keep it", text::row()) + 2.0 * size::GAP;
                let room = ui.available_width() - wide;
                ui.allocate_ui(egui::vec2(room, size::FIELD_H), |ui| {
                    ui.set_width(room);
                    widgets::shortened(ui, path, text::row(), colour::TEXT_BODY)
                        .on_hover_text(path);
                });
                ui.push_id(path, |ui| {
                    if widgets::clickable_words(ui, "Keep it", colour::ACCENT).clicked() {
                        keep = Some(path.clone());
                    }
                });
            });
        }
        if unused.len() > LISTED {
            let more = format!("and {} more", unused.len() - LISTED);
            widgets::label(ui, &more, text::small(), colour::TEXT_META);
        }
    });
    keep
}
