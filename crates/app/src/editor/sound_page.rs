//! A sound's page, as the mock-up the project lead approved: the project's
//! sounds on the left, the sound's recordings (or what it's made from, or
//! its music's marks) in the middle, how it plays in Properties. Changes
//! are heard at once, in the game too while it plays. Recordings are never
//! changed: every trim and volume is kept in the sound's own file.

use super::Editor;
use super::commands::KeysOn;
use super::doc_tabs::Front;
use super::effects_tab::{FileAct, file_menu, fresh_seed};
use super::library_panel::Dragged;
use super::new_files::NewFile;
use super::sounds::Picture;
use super::steps::Steps;
use crate::library::{AssetId, Kind, Library};
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};
use sound::recipe::{self, CountsAs, Made, MadeKind, Picks, Recipe, Recording};
use sound::{Choice, Chooser, Samples};
use std::sync::mpsc::{Receiver, channel};

/// A recording's row, and the room for its name.
const ROW_H: f32 = 58.0;
const NAME_W: f32 = 150.0;
/// A made sound's picture, and music's.
const SHAPE_H: f32 = 170.0;
/// The band over music saying what plays once and what goes over and over.
const BAND_H: f32 = 22.0;
/// How far from a mark the mouse takes it.
const REACH: f32 = 6.0;
/// The least a recording may be trimmed to, or music go over, in seconds.
const LEAST: f64 = 0.02;
/// "Play 10 quickly": how many, and how far apart in seconds.
const BURST: (u32, f64) = (10, 0.09);
/// How much of music is heard before its join, in seconds.
const BEFORE_JOIN: f64 = 3.0;
/// Finding a clean join: how much is matched either side of it, and how far
/// its end may move, in seconds.
const JOIN: (f64, f64) = (0.02, 0.15);

/// What's being heard on the page once it's read.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hear {
    /// The next play, as the game would hear it.
    Next,
    /// One recording.
    Recording(usize),
    /// Music from just before its join.
    Join,
}

/// A sound open on its page.
pub(super) struct OpenSound {
    pub(super) unsaved: bool,
    /// Its place in the project.
    pub(super) path: String,
    name: String,
    pub(super) recipe: Recipe,
    steps: Steps<Recipe>,
    chooser: Chooser,
    /// What it was made from before its recordings were chosen instead.
    made_before: Option<Made>,
    /// What to play as soon as it's read.
    hear: Option<Hear>,
    /// Plays still to come of a quick run, and when the next is.
    burst: Option<(u32, f64)>,
    /// What the last tool did, under the page.
    said: String,
    /// Where it's used, once looked for: each file's name and place.
    used: Option<Vec<(String, String)>>,
    looking: Option<Receiver<Vec<(String, String)>>>,
    /// The Library's revision it was looked for at.
    looked_at: Option<u64>,
}

/// The sounds open, and the one in front.
#[derive(Default)]
pub(super) struct SoundPage {
    pub(super) open: Vec<OpenSound>,
    front: Option<usize>,
    /// A sound renamed in the list: its place, what's typed so far, and
    /// whether it started this frame.
    renaming: Option<(String, String, bool)>,
}

impl SoundPage {
    /// Follows a file's move from `from` to `to` (or its folder's).
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        for open in &mut self.open {
            if super::table_page::follow_path(&mut open.path, from, to) {
                open.name = stem_of(&open.path).to_string();
            }
        }
    }

    fn front_mut(&mut self) -> Option<&mut OpenSound> {
        self.open.get_mut(self.front?)
    }

    /// Whether the sound in front has a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.front
            .and_then(|at| self.open.get(at))
            .is_some_and(|open| open.steps.can(back))
    }
}

/// A row of buttons and words, all on one line's middle.
fn bar(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let wanted = vec2(ui.available_width(), size::PAGE_BUTTON_H);
    ui.allocate_ui_with_layout(
        wanted,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            add(ui);
        },
    );
}

/// A file's name without its folders and ending.
fn stem_of(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split('.').next().unwrap_or(file)
}

/// What a sound made from `stem` is called, and what the recordings that
/// belong with it start with: `step_01` is one of `Step`'s.
fn family(stem: &str) -> (String, String) {
    let start = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let start = if start.is_empty() { stem } else { start };
    let mut name = String::new();
    let mut up = true;
    for c in start.chars() {
        if c.is_alphanumeric() {
            if up {
                name.extend(c.to_uppercase());
            } else {
                name.push(c);
            }
            up = false;
        } else {
            up = true;
        }
    }
    if !name.starts_with(char::is_alphabetic) {
        name.insert_str(0, "Sound");
    }
    (name, start.to_string())
}

/// Seconds as music says them: `1:05.3`.
fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0);
    format!("{}:{:04.1}", (whole / 60.0) as u64, whole % 60.0)
}

/// The files of `library` using the sound called `name` in game code, whose
/// key is `key`: each one's name and place. Read on a worker.
fn users(files: &[(String, std::path::PathBuf)], name: &str, key: &str) -> Vec<(String, String)> {
    let code = format!("SoundFile.{name}");
    let quoted = format!("\"{name}\"");
    let named = |text: &str| {
        text.match_indices(&code).any(|(at, _)| {
            !text[at + code.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        }) || text
            .lines()
            .any(|l| l.contains(&quoted) && l.to_lowercase().contains("sound"))
            || (!key.is_empty() && text.contains(key))
    };
    files
        .iter()
        .filter(|(_, full)| {
            crate::files::read_text(full, game::level::MAX_BYTES).is_ok_and(|t| named(&t))
        })
        .map(|(path, _)| (stem_of(path).to_string(), path.clone()))
        .collect()
}

/// Draws a sound's shape in `room`, the part from `from` to `to` (shares of
/// its length) lit.
fn shape(ui: &Ui, room: Rect, picture: &sound::Overview, [from, to]: [f32; 2]) {
    let columns = (room.width() / 2.0).max(1.0) as usize;
    let painter = ui.painter();
    let (middle, half) = (room.center().y, room.height() / 2.0 - 2.0);
    for (n, (low, high)) in picture.columns(columns).into_iter().enumerate() {
        let share = (n as f32 + 0.5) / columns as f32;
        let x = room.left() + share * room.width();
        let ink = if (from..=to).contains(&share) {
            colour::KIND_SOUND
        } else {
            colour::TEXT_SEPARATOR
        };
        let (top, bottom) = (middle - high.min(1.0) * half, middle - low.max(-1.0) * half);
        painter.vline(
            x,
            egui::Rangef::new(top, bottom.max(top + 1.0)),
            egui::Stroke::new(1.2, ink),
        );
    }
}

/// A white mark across `room` at `at` (a share of its width), dragged along
/// it: where it's dragged to.
fn mark(ui: &Ui, room: Rect, at: f32, id: egui::Id, hint: &str) -> Option<f32> {
    let x = room.left() + at * room.width();
    let grip = Rect::from_center_size(pos2(x, room.center().y), vec2(REACH * 2.0, room.height()));
    let response = ui
        .interact(grip, id, Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let lit = response.hovered() || response.dragged();
    let ink = if lit {
        colour::TEXT_EMPHASIS
    } else {
        colour::TEXT_PRIMARY
    };
    ui.painter().vline(
        x,
        room.y_range(),
        egui::Stroke::new(if lit { 3.0 } else { 2.0 }, ink),
    );
    #[cfg(test)]
    crate::ui::test_window::note(&response, hint);
    let to = response
        .dragged()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .map(|p| ((p.x - room.left()) / room.width()).clamp(0.0, 1.0));
    response.on_hover_text(hint);
    to
}

impl Editor {
    /// The project's sounds made here, each by its path and name.
    fn made_sounds(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == Kind::MadeSound)
            .map(|e| (e.path.clone(), e.stem().to_string()))
            .collect()
    }

    /// Opens the sound at `path` in the project on its tab, in front.
    pub(super) fn open_sound(&mut self, path: &str) {
        if let Some(at) = self.sound_page.open.iter().position(|o| o.path == path) {
            self.bring_sound_forward(at);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let read = crate::files::read_text(&library.full_path(entry), recipe::MAX_BYTES)
            .and_then(|text| recipe::read(&text));
        match read {
            Ok(recipe) => {
                self.sound_page.open.push(OpenSound {
                    unsaved: false,
                    path: path.to_string(),
                    name: entry.stem().to_string(),
                    made_before: recipe.made,
                    recipe,
                    steps: Steps::default(),
                    chooser: Chooser::new(fresh_seed() as u32),
                    hear: None,
                    burst: None,
                    said: String::new(),
                    used: None,
                    looking: None,
                    looked_at: None,
                });
                self.bring_sound_forward(self.sound_page.open.len() - 1);
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a sound called `stem` in the folder asked for, playing
    /// `recipe`, and opens it.
    fn make_sound(&mut self, stem: &str, folder: &str, recipe: &Recipe) {
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: sounds are kept in it".to_string());
            return;
        };
        let name = format!("{stem}.{}", recipe::EXTENSION);
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        if let Err(why) =
            crate::files::write_whole(&library.root().join(&path), recipe::write(recipe))
        {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        self.message = Some(format!("Made {name}"));
        self.open_sound(&path);
    }

    /// Makes a new sound called `stem` in the folder asked for: a coin, to
    /// change or to fill with recordings.
    pub(super) fn new_sound_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let kind = MadeKind::ALL
            .into_iter()
            .find(|k| stem.to_lowercase().contains(&k.name().to_lowercase()))
            .unwrap_or_default();
        let recipe = Recipe {
            made: Some(Made::new(kind)),
            pitch_off: 0.0,
            volume_off: 0.0,
            climbs: kind == MadeKind::Coin,
            ..Recipe::default()
        };
        self.make_sound(stem, &folder, &recipe);
    }

    /// Makes a sound from the sound file at `path`, and from the others
    /// beside it numbered as it is (`step_01` to `step_05`).
    pub(super) fn sound_from(&mut self, path: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let (name, start) = family(entry.stem());
        let folder = entry.folder().to_string();
        let recordings: Vec<Recording> = library
            .entries()
            .iter()
            .filter(|e| e.kind == Kind::Sound && e.folder() == folder)
            .filter(|e| e.path == path || (family(e.stem()).1 == start && e.stem() != start))
            .filter_map(|e| Some(Recording::new(e.id?.as_str())))
            .take(recipe::MOST_RECORDINGS)
            .collect();
        let taken = |stem: &str| {
            let file = format!("{stem}.{}", recipe::EXTENSION);
            library
                .entries()
                .iter()
                .any(|e| e.kind == Kind::MadeSound && e.name().eq_ignore_ascii_case(&file))
        };
        let stem = std::iter::once(name.clone())
            .chain((2..1000).map(|n| format!("{name}{n}")))
            .find(|stem| !taken(stem))
            .unwrap_or(name);
        let one = recordings.len() == 1;
        let recipe = Recipe {
            pitch_off: if one { 0.0 } else { 0.05 },
            recordings,
            ..Recipe::default()
        };
        self.make_sound(&stem, &folder, &recipe);
    }

    /// Undoes (`back`) or redoes a change to the sound in front; what the
    /// status bar says.
    pub(super) fn step_sound(&mut self, back: bool) -> String {
        let Some(open) = self.sound_page.front_mut() else {
            return String::new();
        };
        let done = open.steps.step(back, &mut open.recipe);
        let name = open.name.clone();
        if done {
            open.unsaved = true;
            let (path, recipe) = (open.path.clone(), open.recipe.clone());
            if let Some(library) = &self.library {
                self.sounds.hear(&path, Some(&recipe), library);
            }
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the sound in front; whether it's saved.
    pub(super) fn save_sound(&mut self) -> bool {
        let Some(library) = &mut self.library else {
            return false;
        };
        let Some(open) = self.sound_page.front_mut() else {
            return false;
        };
        let full = library.root().join(&open.path);
        match crate::files::write_whole(&full, recipe::write(&open.recipe)) {
            Ok(()) => {
                open.unsaved = false;
                let path = open.path.clone();
                library.rescan();
                self.sounds.hear(&path, None, library);
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", open.name));
                false
            }
        }
    }

    /// Notes a change to the sound in front as a step once it settles, and
    /// lets the game hear it.
    fn keep_sound(&mut self, ui: &Ui, before: Recipe) {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let Some(open) = self.sound_page.front_mut() else {
            return;
        };
        if open.recipe != before {
            open.unsaved = true;
            if let Some(library) = &self.library {
                self.sounds.hear(&open.path, Some(&open.recipe), library);
            }
        }
        open.steps.watch(before, &open.recipe, settled);
    }

    /// How many sounds are open, each on its tab.
    pub(super) fn sounds_open(&self) -> usize {
        self.sound_page.open.len()
    }

    /// The sound open at `at`: its place, its name and whether it has
    /// changes not saved.
    pub(super) fn sound_open(&self, at: usize) -> Option<(&str, &str, bool)> {
        self.sound_page
            .open
            .get(at)
            .map(|o| (o.path.as_str(), o.name.as_str(), o.unsaved))
    }

    /// Which open sound is the one in front, when its tab is.
    pub(super) fn sound_front(&self) -> Option<usize> {
        self.sound_page
            .front
            .filter(|at| *at < self.sound_page.open.len())
    }

    /// Brings the open sound `at` to the front, on its tab.
    pub(super) fn bring_sound_forward(&mut self, at: usize) {
        self.sound_page.front = Some(at);
        self.in_front = Front::Sound;
    }

    /// Closes the sound open on `path`, if it is: what was changed and not
    /// saved is heard no more.
    pub(super) fn close_sound_at(&mut self, path: &str) {
        let page = &mut self.sound_page;
        let Some(at) = page.open.iter().position(|o| o.path == path) else {
            return;
        };
        page.open.remove(at);
        page.front = match page.front {
            _ if page.open.is_empty() => None,
            Some(front) if front > at => Some(front - 1),
            Some(front) => Some(front.min(page.open.len() - 1)),
            None => None,
        };
        if page.front.is_none() {
            self.put_behind(Front::Sound);
        }
        if let Some(device) = self.sounds.device.as_mut() {
            device.stop_preview();
        }
        if let Some(library) = &self.library {
            self.sounds.hear(path, None, library);
        }
    }

    /// The left column on a sound's page: the project's sounds, the one in
    /// front lit; a click opens one.
    pub(super) fn sounds_list(&mut self, ui: &mut Ui, area: Rect) {
        let files = self.made_sounds();
        let (head, add) =
            frame::column_head_add(ui, area, "Sounds", &files.len().to_string(), "New sound");
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let front = self
            .sound_front()
            .and_then(|at| self.sound_open(at))
            .map(|(path, ..)| path.to_string());
        let mut opened = None;
        let mut act: Option<(String, FileAct)> = None;
        self.claim_keys(ui, area, KeysOn::Sounds);
        if self.delete_key_on(ui, KeysOn::Sounds)
            && let Some(front) = &front
        {
            act = Some((front.clone(), FileAct::Delete));
        }
        let mut renamed = None;
        egui::ScrollArea::vertical()
            .id_salt("sounds list")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                for (path, name) in &files {
                    let renaming = matches!(&self.sound_page.renaming, Some((p, ..)) if p == path);
                    let (row, response) = frame::list_row(
                        ui,
                        Some((Icon::Sound, colour::KIND_SOUND)),
                        if renaming { "" } else { name },
                        "",
                        0,
                        front.as_ref() == Some(path),
                    );
                    if renaming && let Some((_, typed, first)) = &mut self.sound_page.renaming {
                        let left = row.left() + size::ROW_PAD + size::ICON_SMALL + size::GAP - 3.0;
                        let field = Rect::from_min_max(
                            pos2(left, row.top() + 1.0),
                            pos2(row.right() - size::GAP, row.bottom() - 1.0),
                        );
                        let id = egui::Id::new(("rename sound", path));
                        let answer = fields::rename_in(ui, field, id, name, typed, *first);
                        *first = false;
                        match answer {
                            fields::Renamed::Typing => {}
                            fields::Renamed::Leave => self.sound_page.renaming = None,
                            fields::Renamed::Keep(new) => {
                                self.sound_page.renaming = None;
                                renamed = Some((path.clone(), new));
                            }
                        }
                        continue;
                    }
                    if response.clicked() {
                        opened = Some(path.clone());
                    }
                    if response.double_clicked() {
                        act = Some((path.clone(), FileAct::Rename));
                    }
                    response.context_menu(|ui| {
                        if let Some(chosen) = file_menu(ui) {
                            act = Some((path.clone(), chosen));
                        }
                    });
                }
                if files.is_empty() {
                    widgets::sentence(ui, "No sounds yet: the + above makes one.");
                }
            });
        if add {
            self.ask_name(NewFile::Sound);
        }
        if let Some(path) = opened {
            self.open_sound(&path);
        }
        if let Some((path, new)) = renamed {
            self.rename_file(&path, &format!("{new}.{}", recipe::EXTENSION));
        }
        match act {
            Some((path, FileAct::Rename)) => {
                let stem = stem_of(&path).to_string();
                self.sound_page.renaming = Some((path, stem, true));
            }
            Some((path, FileAct::Duplicate)) => {
                if let Some(copy) = self.duplicate_file(&path) {
                    self.open_sound(&copy);
                }
            }
            Some((path, FileAct::ShowInLibrary)) => self.show_in_library(&path),
            Some((path, FileAct::Delete)) => {
                self.close_sound_at(&path);
                self.delete_file(&path);
            }
            None => {}
        }
    }

    /// The middle of a sound's page.
    pub(super) fn sound_centre(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(at) = self.sound_front() else {
            return;
        };
        self.drop_recordings(ui, area, at);
        let before = self.sound_page.open[at].recipe.clone();
        let mut inside = ui.new_child(
            egui::UiBuilder::new().max_rect(area.shrink2(vec2(size::CARD_PAD, size::CARD_GAP))),
        );
        inside.spacing_mut().item_spacing.y = size::CARD_GAP;
        self.sound_bar(&mut inside, at);
        let recipe = &self.sound_page.open[at].recipe;
        if recipe.made.is_some() {
            self.making(&mut inside, at);
        } else if recipe.counts_as == CountsAs::Music {
            self.music_marks(&mut inside, at);
            self.recordings(&mut inside, at);
        } else {
            self.recordings(&mut inside, at);
        }
        self.sound_foot(ui, area, at);
        self.keep_sound(ui, before);
        self.hear_sound(ui, at);
    }

    /// The row over the page: Play and what else there is to try, and
    /// whether it's recordings or made here.
    fn sound_bar(&mut self, ui: &mut Ui, at: usize) {
        let open = &mut self.sound_page.open[at];
        let music = open.recipe.counts_as == CountsAs::Music;
        let long = music || open.recipe.over;
        let trying = self.sounds.device.as_ref().is_some_and(|d| d.trying());
        let mut stop = false;
        bar(ui, |ui| {
            if long && trying {
                stop = widgets::primary(ui, "Stop").clicked();
            } else if widgets::primary(ui, "Play").clicked() {
                open.hear = Some(Hear::Next);
                stop = long;
            }
            if music {
                if widgets::plain(ui, "Hear the join")
                    .on_hover_text("Plays it from 3 seconds before it goes back round")
                    .clicked()
                {
                    open.hear = Some(Hear::Join);
                    stop = true;
                }
            } else if widgets::plain(ui, "Play 10 quickly")
                .on_hover_text("As a busy moment in the game would")
                .clicked()
            {
                open.burst = Some((BURST.0, 0.0));
            }
            let mut made = open.recipe.made.is_some();
            let was = made;
            widgets::segmented(
                ui,
                "What it plays",
                &mut made,
                &[(false, "Recordings"), (true, "Make one")],
            );
            if made != was {
                if made {
                    open.recipe.made = Some(open.made_before.unwrap_or_default());
                    open.recipe.counts_as = CountsAs::Sounds;
                } else {
                    open.made_before = open.recipe.made.take();
                }
                open.said.clear();
            }
            let how = if music { "playMusic" } else { "play" };
            let name = super::code_cards::game_name(&open.name).unwrap_or_default();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let code = format!("Sound.{how}(SoundFile.{name});");
                if widgets::clickable_words(ui, &code, colour::TEXT_BODY)
                    .on_hover_text("How game code plays it: a click copies it")
                    .clicked()
                {
                    ui.ctx().copy_text(code);
                }
            });
        });
        if stop && let Some(device) = self.sounds.device.as_mut() {
            device.stop_preview();
        }
    }

    /// The foot of the page: what the last tool did, and that the game hears
    /// changes.
    fn sound_foot(&mut self, ui: &Ui, area: Rect, at: usize) {
        let foot = Rect::from_min_max(
            pos2(area.left(), area.bottom() - size::COLUMN_HEADER_H),
            area.max,
        );
        ui.painter().rect_filled(foot, 0.0, colour::PANEL);
        let room = foot.shrink2(vec2(size::CARD_PAD, 0.0));
        let open = &self.sound_page.open[at];
        let said = match (open.said.as_str(), open.recipe.made.is_some()) {
            ("", true) => "Yours to use anywhere.",
            ("", false) => "Your files are never changed.",
            (said, _) => said,
        };
        let font = text::setting_hint();
        widgets::words(
            ui,
            room,
            Align2::LEFT_CENTER,
            said,
            font.clone(),
            colour::TEXT_LABEL,
        );
        if self.running() {
            widgets::words(
                ui,
                room,
                Align2::RIGHT_CENTER,
                "Changes are heard in the game as it plays",
                font,
                colour::SUCCESS_TEXT,
            );
        }
    }

    /// Takes sound files dragged from the Library onto the page as
    /// recordings.
    fn drop_recordings(&mut self, ui: &Ui, area: Rect, at: usize) {
        let Some(dragged) = egui::DragAndDrop::payload::<Dragged>(ui.ctx()) else {
            return;
        };
        let over = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| area.contains(p));
        if dragged.kind != Kind::Sound || !over {
            return;
        }
        ui.painter().rect_stroke(
            area.shrink(2.0),
            0.0,
            egui::Stroke::new(2.0, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
        if ui.input(|i| i.pointer.any_released())
            && let Some(id) = dragged.id
        {
            egui::DragAndDrop::clear_payload(ui.ctx());
            let before = self.sound_page.open[at].recipe.clone();
            add_recording(&mut self.sound_page.open[at], id);
            self.keep_sound(ui, before);
        }
    }

    /// The recordings, a row each, and the tools for all of them.
    fn recordings(&mut self, ui: &mut Ui, at: usize) {
        let Some(library) = &self.library else {
            return;
        };
        let open = &mut self.sound_page.open[at];
        let (mut silence, mut level) = (false, false);
        bar(ui, |ui| {
            widgets::label(
                ui,
                "Drag the white edges to trim. The ticked ones are played.",
                text::setting_hint(),
                colour::TEXT_LABEL,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                level = widgets::plain(ui, "Make equally loud").clicked();
                silence = widgets::plain(ui, "Trim the silence").clicked();
            });
        });
        let mut remove = None;
        let mut moved = None;
        let mut waiting = false;
        let room = ui.available_height() - size::COLUMN_HEADER_H;
        egui::ScrollArea::vertical()
            .id_salt("recordings")
            .max_height(room.max(ROW_H))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = size::GAP;
                let count = open.recipe.recordings.len();
                for n in 0..count {
                    let entry = AssetId::parse(&open.recipe.recordings[n].file)
                        .and_then(|id| library.get(&id));
                    let picture = entry.and_then(|e| self.sounds.picture(&e.path, library));
                    waiting |= entry.is_some() && picture.is_none();
                    let name = entry.map_or("Gone from the project", |e| e.name());
                    let answer =
                        recording_row(ui, n, name, picture, &mut open.recipe.recordings[n]);
                    match answer {
                        RowAnswer::Nothing => {}
                        RowAnswer::Hear => open.hear = Some(Hear::Recording(n)),
                        RowAnswer::Remove => remove = Some(n),
                        RowAnswer::Move(by) => {
                            let to = n as isize + by;
                            if (0..count as isize).contains(&to) {
                                moved = Some((n, to as usize));
                            }
                        }
                    }
                }
                let more = widgets::dashed_button(
                    ui,
                    "+ Recording, or drop sound files from the Library here",
                );
                egui::Popup::menu(&more).show(|ui| {
                    ui.set_width(size::FILE_MENU_W);
                    widgets::popup_list(size::SEARCH_LIST_H).show(ui, |ui| {
                        let mut any = false;
                        for entry in library.entries().iter().filter(|e| e.kind == Kind::Sound) {
                            any = true;
                            if widgets::menu_row(ui, entry.name(), "").clicked()
                                && let Some(id) = entry.id
                            {
                                add_recording(open, id);
                                ui.close();
                            }
                        }
                        if !any {
                            widgets::sentence(
                                ui,
                                "No sound files in the project yet: drop WAV or Ogg files on the Library, or Make one here.",
                            );
                        }
                    });
                });
            });
        if let Some(n) = remove {
            open.recipe.recordings.remove(n);
        }
        if let Some((from, to)) = moved {
            open.recipe.recordings.swap(from, to);
        }
        if silence || level {
            self.fix_recordings(at, silence);
        }
        if waiting {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Trims the silence off every recording (`silence`), or makes them
    /// equally loud. Long ones, played from their files, are left as they
    /// are.
    fn fix_recordings(&mut self, at: usize, silence: bool) {
        let Some(library) = &self.library else {
            return;
        };
        let open = &mut self.sound_page.open[at];
        let mut clips = Vec::new();
        for (n, one) in open.recipe.recordings.iter().enumerate() {
            let path = AssetId::parse(&one.file)
                .and_then(|id| library.get(&id))
                .map(|e| e.path.clone());
            if let Some(path) = path
                && let Some(Ok(clip)) = self.sounds.clip(&path, library)
                && let Samples::Memory(frames) = &clip.samples
            {
                clips.push((n, frames.clone(), clip.info));
            }
        }
        if clips.is_empty() {
            open.said = "Nothing to change: only recordings up to 10 seconds are.".to_string();
            return;
        }
        if silence {
            let mut trimmed = 0;
            for (n, frames, info) in &clips {
                let part = sound::heard(frames, info.sample_rate)
                    .filter(|[from, to]| *from > 0.0 || *to < info.seconds() - 1e-6);
                if let Some(part) = part {
                    open.recipe.recordings[*n].part = Some(part);
                    trimmed += 1;
                }
            }
            open.said = format!("Trimmed {trimmed} of {}.", clips.len());
            return;
        }
        let parts: Vec<(&[_], u32)> = clips
            .iter()
            .map(|(n, frames, info)| {
                let rate = f64::from(info.sample_rate);
                let part = open.recipe.recordings[*n].part;
                let [from, to] = part.unwrap_or([0.0, info.seconds()]);
                let to = ((to * rate) as usize).min(frames.len());
                (
                    &frames[((from * rate) as usize).min(to)..to],
                    info.sample_rate,
                )
            })
            .collect();
        let gains = sound::equal_gains(&parts);
        for ((n, ..), gain) in clips.iter().zip(gains) {
            open.recipe.recordings[*n].volume = (gain * 100.0).round() / 100.0;
        }
        open.said = "They sound equally loud now.".to_string();
    }

    /// A sound made here: its kinds, its shape and its sliders.
    fn making(&mut self, ui: &mut Ui, at: usize) {
        let Some(library) = &self.library else {
            return;
        };
        let open = &mut self.sound_page.open[at];
        let Some(mut made) = open.recipe.made else {
            return;
        };
        let before = made;
        let mut another = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
            for kind in MadeKind::ALL {
                let on = made.kind == kind;
                if widgets::hue_button(ui, kind.name(), "", colour::KIND_SOUND, on).clicked() {
                    made = Made::new(kind);
                }
            }
            another = widgets::plain(ui, "Another one")
                .on_hover_text("The same kind, a little different")
                .clicked();
        });
        if another {
            made = Made::another(made.kind, fresh_seed() as u32);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), SHAPE_H), Sense::hover());
        ui.painter()
            .rect_filled(rect, size::radius::CARD as f32, colour::FIELD);
        match self.sounds.made(&made, library) {
            Some(clip) => shape(ui, rect.shrink(size::GAP), &clip.overview, [0.0, 1.0]),
            None => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(10)),
        }
        let mut held = false;
        let names = [
            ("Pitch", "low", "high"),
            ("Slides", "down", "up"),
            ("Length", "short", "long"),
            ("Fades", "late", "at once"),
            ("Noise", "none", "all"),
            ("Wobble", "none", "a lot"),
        ];
        fields::card(ui, "Shape it", |ui| {
            for ((name, low, high), slider) in names.into_iter().zip(made.sliders()) {
                fields::row(ui, name, |ui| {
                    let mut value = f64::from(*slider);
                    let response = fields::slider(ui, name, &mut value, 0.0, 100.0);
                    held |= response.dragged();
                    *slider = value as f32;
                    response.on_hover_text(format!("From {low} to {high}"));
                });
            }
        });
        if made != before {
            open.recipe.made = Some(made);
        }
        // Heard as soon as a slider is let go, a kind chosen or another made.
        let changed = made != before;
        let was_held = ui.data_mut(|d| {
            let id = egui::Id::new("shaping a sound");
            let was = d.get_temp::<bool>(id).unwrap_or(false);
            d.insert_temp(id, held);
            was
        });
        if (changed && !held) || (was_held && !held) {
            open.hear = Some(Hear::Next);
        }
    }

    /// Music's marks: what plays once, what goes over and over and what
    /// isn't heard, over the shape of its first recording that's played.
    fn music_marks(&mut self, ui: &mut Ui, at: usize) {
        let Some(library) = &self.library else {
            return;
        };
        let open = &mut self.sound_page.open[at];
        let first = open.recipe.picked().next();
        let entry = first
            .and_then(|n| AssetId::parse(&open.recipe.recordings[n].file))
            .and_then(|id| library.get(&id));
        let Some(entry) = entry else {
            widgets::sentence(
                ui,
                "Drop a song here from the Library to mark where it goes over and over.",
            );
            return;
        };
        let picture = match self.sounds.picture(&entry.path, library) {
            Some(Ok(picture)) => picture,
            Some(Err(why)) => {
                widgets::sentence(ui, &format!("{} can't be read: {why}", entry.name()));
                return;
            }
            None => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(50));
                ui.allocate_space(vec2(ui.available_width(), BAND_H + SHAPE_H));
                return;
            }
        };
        let all = picture.info.seconds().max(LEAST);
        let mut marks = open.recipe.marks.unwrap_or([0.0, all]);
        marks[1] = marks[1].min(all);
        let share = |seconds: f64| (seconds / all) as f32;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), BAND_H + SHAPE_H), Sense::click());
        let band = Rect::from_min_size(rect.min, vec2(rect.width(), BAND_H));
        let wave = Rect::from_min_max(pos2(rect.left(), band.bottom()), rect.max);
        ui.painter().rect_filled(rect, 0.0, colour::FIELD);
        let x = |s: f64| rect.left() + share(s) * rect.width();
        for (from, to, words, fill) in [
            (0.0, marks[0], "Once", colour::HOVER),
            (marks[0], marks[1], "Over and over", colour::SELECT_ROW),
            (marks[1], all, "Not heard", colour::FIELD),
        ] {
            let part = Rect::from_x_y_ranges(x(from)..=x(to), band.y_range());
            ui.painter().rect_filled(part, 0.0, fill);
            if part.width() > size::FIELD_LABEL_W / 2.0 {
                widgets::words_cut(
                    ui,
                    part.shrink2(vec2(size::GAP, 0.0)),
                    Align2::LEFT_CENTER,
                    words,
                    text::setting_hint(),
                    colour::TEXT_BODY,
                );
            }
        }
        shape(ui, wave, &picture.shape, [0.0, share(marks[1])]);
        if let Some(position) = self.sounds.device.as_ref().and_then(|d| d.tried_position()) {
            ui.painter().vline(
                x(position.min(all)),
                wave.y_range(),
                egui::Stroke::new(size::LINE, colour::ACCENT),
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        let start = mark(
            ui,
            rect,
            share(marks[0]),
            response.id.with("from"),
            "Where it starts over",
        );
        let end = mark(
            ui,
            rect,
            share(marks[1]),
            response.id.with("to"),
            "Where it goes back",
        );
        if let Some(to) = start {
            marks[0] = (f64::from(to) * all).min(marks[1] - LEAST).max(0.0);
        }
        if let Some(to) = end {
            marks[1] = (f64::from(to) * all).max(marks[0] + LEAST).min(all);
        }
        let mut clean = false;
        bar(ui, |ui| {
            let number = Number {
                range: 0.0..=all,
                decimals: 3,
                unit: "s",
                speed: 0.01,
                ..Number::default()
            };
            for (n, (words, name)) in [("Starts over at", "Starts at"), ("Goes back at", "Ends at")]
                .into_iter()
                .enumerate()
            {
                widgets::label(ui, words, text::setting_hint(), colour::TEXT_LABEL);
                fields::number_box(ui, name, &mut marks[n], &number, size::FIELD_LABEL_W);
            }
            clean = widgets::plain(ui, "Find a clean join")
                .on_hover_text("Moves the end a little, to where it sounds most like the start")
                .clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::label(ui, &clock(all), text::setting_hint(), colour::TEXT_META);
            });
        });
        if marks[0] + LEAST > marks[1] {
            marks[0] = (marks[1] - LEAST).max(0.0);
        }
        let full = library.full_path(entry);
        if clean {
            match clean_end(&full, picture.info.sample_rate, marks, all) {
                Ok(end) => {
                    let by = ((end - marks[1]) * 1000.0).round();
                    marks[1] = end;
                    open.said = if by == 0.0 {
                        "The join was as clean as it gets.".to_string()
                    } else {
                        format!(
                            "The end moved {by} thousandths of a second: listen with Hear the join."
                        )
                    };
                }
                Err(why) => open.said = format!("Couldn't look for one: {why}"),
            }
        }
        open.recipe.marks = (marks != [0.0, all]).then_some(marks);
    }

    /// Plays what was asked for once it's read, and the rest of a quick run.
    fn hear_sound(&mut self, ui: &Ui, at: usize) {
        let now = self.sounds.now();
        let open = &mut self.sound_page.open[at];
        if let Some((left, next)) = open.burst {
            if now >= next {
                open.hear = Some(Hear::Next);
                open.burst = (left > 1).then_some((left - 1, now + BURST.1));
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(BURST.1 / 3.0));
        }
        let Some(hear) = open.hear else {
            return;
        };
        let Some(library) = &self.library else {
            return;
        };
        let recipe = open.recipe.clone();
        let music = recipe.counts_as == CountsAs::Music;
        let choice = match hear {
            Hear::Recording(n) => recipe.recordings.get(n).map(|r| Choice {
                recording: n,
                volume: recipe.volume * r.volume,
                rate: 1.0,
            }),
            Hear::Join => recipe.picked().next().map(|n| Choice {
                recording: n,
                volume: recipe.volume * recipe.recordings[n].volume,
                rate: 1.0,
            }),
            // Chosen for good only once it can be heard.
            Hear::Next => open.chooser.clone().next(&recipe, now),
        };
        let Some(choice) = choice else {
            open.hear = None;
            open.burst = None;
            open.said = "Nothing to play: add a recording, or Make one.".to_string();
            return;
        };
        let clip = match recipe.made {
            Some(made) => self.sounds.made(&made, library).map(Ok),
            None => {
                let path = AssetId::parse(&recipe.recordings[choice.recording].file)
                    .and_then(|id| library.get(&id))
                    .map(|e| e.path.clone());
                match path {
                    Some(path) => self.sounds.clip(&path, library).cloned(),
                    None => Some(Err("its file is gone from the project".to_string())),
                }
            }
        };
        let Some(clip) = clip else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(10));
            return;
        };
        open.hear = None;
        if hear == Hear::Next {
            let _ = open.chooser.next(&recipe, now);
        }
        let mut how = recipe.how(&choice, music && !matches!(hear, Hear::Recording(_)));
        if matches!(hear, Hear::Recording(_)) {
            how.over = None;
        }
        if hear == Hear::Join
            && let Ok(clip) = &clip
        {
            let end = recipe.marks.map_or(clip.info.seconds(), |m| m[1]);
            how.begins = Some((end - BEFORE_JOIN).max(0.0));
        }
        let said = match (clip, self.sounds.device.as_mut()) {
            (Err(why), _) => Some(format!("It can't be played: {why}")),
            (Ok(_), Some(device)) if device.is_silent() => {
                Some("It can't be heard: there's no sound card.".to_string())
            }
            (Ok(clip), Some(device)) => device.try_sound(&clip, &how).err(),
            (Ok(_), None) => None,
        };
        if let Some(said) = said {
            open.said = said;
        }
        // The Stop button comes back once it has ended.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// Properties on a sound's page: how it plays.
    pub(super) fn sound_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let head = frame::column_head(ui, area, "Properties", "Sound", "");
        let Some(at) = self.sound_front() else {
            return;
        };
        self.look_for_users(at);
        let open = &mut self.sound_page.open[at];
        let before = open.recipe.clone();
        let mut opened = None;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("sound settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                settings(ui, &mut open.recipe);
                fields::card(ui, "Used by", |ui| match &open.used {
                    None => widgets::sentence(ui, "Looking…"),
                    Some(used) if used.is_empty() => {
                        widgets::sentence(ui, "Nothing yet.");
                    }
                    Some(used) => {
                        for (name, path) in used {
                            if widgets::clickable_words(ui, name, colour::ACCENT)
                                .on_hover_text(path)
                                .clicked()
                            {
                                opened = Some(path.clone());
                            }
                        }
                    }
                });
            });
        self.keep_sound(ui, before);
        if let Some(path) = opened {
            let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
            if let Some(entry) = entry {
                self.open_entry(&entry);
            }
        }
    }

    /// Looks for what uses the sound open at `at`, on a worker, again only
    /// once the Library changed.
    fn look_for_users(&mut self, at: usize) {
        let Some(library) = &self.library else {
            return;
        };
        let open = &mut self.sound_page.open[at];
        if let Some(looking) = &open.looking
            && let Ok(found) = looking.try_recv()
        {
            open.used = Some(found);
            open.looking = None;
        }
        if open.looked_at == Some(library.revision()) || open.looking.is_some() {
            return;
        }
        open.looked_at = Some(library.revision());
        let name = super::code_cards::game_name(&open.name).unwrap_or_default();
        let key = library
            .at(&open.path)
            .and_then(|e| e.id)
            .map(|id| id.as_str().to_string())
            .unwrap_or_default();
        let files = text_files(library);
        let (send, looking) = channel();
        std::thread::spawn(move || {
            let _ = send.send(users(&files, &name, &key));
        });
        open.looking = Some(looking);
    }
}

/// The project's files that can use a sound, each its place and where it is.
fn text_files(library: &Library) -> Vec<(String, std::path::PathBuf)> {
    library
        .entries()
        .iter()
        .filter(|e| {
            e.kind.is_code()
                || e.kind.is_entity()
                || matches!(
                    e.kind,
                    Kind::Level | Kind::Screen | Kind::Clips | Kind::Conversation
                )
        })
        .map(|e| (e.path.clone(), library.full_path(e)))
        .collect()
}

/// Adds the sound file `id` to `open`'s recordings, playing them if it was
/// made here before.
fn add_recording(open: &mut OpenSound, id: AssetId) {
    if open.recipe.recordings.len() >= recipe::MOST_RECORDINGS {
        open.said = format!(
            "A sound has at most {} recordings.",
            recipe::MOST_RECORDINGS
        );
        return;
    }
    if open.recipe.made.is_some() {
        open.made_before = open.recipe.made.take();
    }
    open.recipe.recordings.push(Recording::new(id.as_str()));
}

/// Where music at `full` should go back, so it joins its start at
/// `marks[0]` cleanly: near `marks[1]`, of a song `all` seconds long.
fn clean_end(full: &std::path::Path, rate: u32, marks: [f64; 2], all: f64) -> Result<f64, String> {
    let rate = f64::from(rate);
    let (side, reach) = JOIN;
    // At the song's very start there's nothing before to match.
    let lead = marks[0].min(side);
    let read = |from: f64, seconds: f64| {
        sound::read_excerpt(
            full,
            (from.max(0.0) * rate) as u64,
            (seconds * rate) as usize,
        )
        .map_err(|why| why.to_string())
    };
    let start = read(marks[0] - lead, side + side)?;
    let from = (marks[1] - lead - reach).max(marks[0] + LEAST);
    let to = (marks[1] + reach + side + side - lead).min(all);
    let end = read(from, to - from)?;
    if end.len() <= start.len() {
        return Ok(marks[1]);
    }
    let at = sound::clean_join(&start, &end);
    Ok((from + at as f64 / rate + lead).clamp(marks[0] + LEAST, all))
}

/// What was done on a recording's row.
enum RowAnswer {
    Nothing,
    Hear,
    Remove,
    /// Moved this many places.
    Move(isize),
}

/// One recording: whether it's played, its name, its shape between the
/// edges it's trimmed to, and its volume.
fn recording_row(
    ui: &mut Ui,
    n: usize,
    name: &str,
    picture: Option<Result<Picture, String>>,
    one: &mut Recording,
) -> RowAnswer {
    let mut answer = RowAnswer::Nothing;
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let round = egui::CornerRadius::same(size::radius::CARD);
    ui.painter().rect_filled(row, round, colour::CARD);
    ui.painter().rect_stroke(
        row,
        round,
        egui::Stroke::new(size::LINE, colour::CARD_BORDER),
        egui::StrokeKind::Inside,
    );
    let inside = row.shrink2(vec2(size::ROW_PAD, size::GAP));
    let mut left = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("recording", n))
            .max_rect(Rect::from_min_size(
                inside.min,
                vec2(NAME_W, inside.height()),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    fields::checkbox(&mut left, &format!("Play {name}"), &mut one.on);
    if fields::icon_button(&mut left, Icon::Play, "Hear this one").clicked() {
        answer = RowAnswer::Hear;
    }
    widgets::shortened(&mut left, name, text::row(), colour::TEXT_PRIMARY).on_hover_text(name);
    let tools_w = size::FIELD_LABEL_W + size::ICON_BUTTON + size::GAP;
    let mut right = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("recording's volume", n))
            .max_rect(Rect::from_min_max(
                pos2(inside.right() - tools_w, inside.top()),
                inside.max,
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let mut volume = f64::from(one.volume) * 100.0;
    fields::number_box(
        &mut right,
        "Recording's volume",
        &mut volume,
        &Number::whole(0.0, 200.0).unit("%"),
        size::FIELD_LABEL_W,
    )
    .on_hover_text("How loud it is beside the others");
    one.volume = (volume / 100.0) as f32;
    if fields::icon_button(&mut right, Icon::Close, "Remove it from the sound").clicked() {
        answer = RowAnswer::Remove;
    }
    let wave = Rect::from_min_max(
        pos2(inside.left() + NAME_W + size::GAP, inside.top()),
        pos2(inside.right() - tools_w - size::ROW_PAD, inside.bottom()),
    );
    match picture {
        None => {}
        Some(Err(why)) => widgets::words_cut(
            ui,
            wave,
            Align2::LEFT_CENTER,
            &why,
            text::setting_hint(),
            colour::ERROR_TEXT,
        ),
        Some(Ok(picture)) => {
            let all = picture.info.seconds().max(LEAST);
            let mut part = one.part.unwrap_or([0.0, all]);
            part[1] = part[1].min(all);
            let shares = part.map(|s| (s / all) as f32);
            ui.painter().rect_filled(wave, 0.0, colour::FIELD);
            shape(ui, wave, &picture.shape, shares);
            let id = response.id;
            if let Some(to) = mark(ui, wave, shares[0], id.with("start"), "Trim its start") {
                part[0] = (f64::from(to) * all).min(part[1] - LEAST).max(0.0);
            }
            if let Some(to) = mark(ui, wave, shares[1], id.with("end"), "Trim its end") {
                part[1] = (f64::from(to) * all).max(part[0] + LEAST).min(all);
            }
            one.part = (part != [0.0, all]).then_some(part);
        }
    }
    response.context_menu(|ui| {
        ui.set_width(size::FILE_MENU_W);
        for (words, does) in [
            ("Hear this one", RowAnswer::Hear),
            ("Move up", RowAnswer::Move(-1)),
            ("Move down", RowAnswer::Move(1)),
            ("Remove it from the sound", RowAnswer::Remove),
        ] {
            if widgets::menu_row(ui, words, "").clicked() {
                answer = does;
                ui.close();
            }
        }
        if widgets::menu_row(ui, "Take its trim away", "").clicked() {
            one.part = None;
            ui.close();
        }
    });
    answer
}

/// A share shown as a percentage in a number box.
fn percent(ui: &mut Ui, name: &str, share: &mut f32, most: f64) {
    let mut value = f64::from(*share) * 100.0;
    fields::number_box(
        ui,
        name,
        &mut value,
        &Number::whole(0.0, most).unit("%"),
        f32::INFINITY,
    );
    *share = (value / 100.0) as f32;
}

/// The cards saying how a sound plays.
fn settings(ui: &mut Ui, recipe: &mut Recipe) {
    fields::card(ui, "Sound", |ui| {
        if recipe.made.is_none() {
            fields::row(ui, "Counts as", |ui| {
                widgets::segmented(
                    ui,
                    "Counts as",
                    &mut recipe.counts_as,
                    &[(CountsAs::Sounds, "Sounds"), (CountsAs::Music, "Music")],
                );
            });
        }
        fields::row(ui, "Volume", |ui| {
            percent(ui, "Volume", &mut recipe.volume, 200.0);
        });
    });
    if recipe.counts_as == CountsAs::Music && recipe.made.is_none() {
        fields::card(ui, "Goes round", |ui| {
            widgets::sentence(
                ui,
                "As music it goes over and over between the white marks. What's before them plays once, what's after isn't heard.",
            );
        });
        return;
    }
    let seconds = |most: f64| Number {
        range: 0.0..=most,
        unit: "s",
        speed: 0.01,
        ..Number::default()
    };
    fields::card(ui, "Each play", |ui| {
        if recipe.made.is_none() {
            fields::row(ui, "Picks", |ui| {
                widgets::segmented(
                    ui,
                    "Picks",
                    &mut recipe.picks,
                    &[(Picks::Shuffled, "Shuffled"), (Picks::Order, "In order")],
                );
            });
        }
        fields::row(ui, "Pitch off", |ui| {
            percent(
                ui,
                "Pitch off by up to",
                &mut recipe.pitch_off,
                f64::from(recipe::MOST_PITCH_OFF) * 100.0,
            );
        });
        fields::row(ui, "Quieter by", |ui| {
            percent(ui, "Quieter by up to", &mut recipe.volume_off, 100.0);
        });
        fields::row(ui, "In a row", |ui| {
            widgets::segmented(
                ui,
                "In a row",
                &mut recipe.climbs,
                &[(false, "Same"), (true, "Higher")],
            );
        });
        if recipe.climbs {
            fields::row(ui, "Starts over", |ui| {
                fields::number_box(
                    ui,
                    "Starts over after",
                    &mut recipe.starts_over,
                    &seconds(60.0),
                    f32::INFINITY,
                );
            });
            fields::tip_line(
                ui,
                "Played close together, it climbs a scale, a note each time. After this long with none it starts from the bottom.",
            );
        } else {
            fields::tip_line(
                ui,
                "Up to so much off each time, so it never sounds like a machine.",
            );
        }
    });
    fields::card(ui, "Over and over", |ui| {
        fields::checkbox_row(ui, "Goes on until it's stopped", &mut recipe.over);
    });
    fields::card(ui, "When it plays a lot", |ui| {
        fields::row(ui, "Most at once", |ui| {
            fields::number_box(
                ui,
                "Most at once",
                &mut recipe.at_once,
                &Number::whole(1.0, f64::from(recipe::MOST_AT_ONCE)),
                f32::INFINITY,
            );
        });
        fields::row(ui, "At least", |ui| {
            fields::number_box(
                ui,
                "At least apart",
                &mut recipe.gap,
                &Number {
                    unit: "s apart",
                    ..seconds(f64::from(recipe::LONGEST_GAP))
                },
                f32::INFINITY,
            );
        });
        fields::tip_line(ui, "Past that the quietest gives way.");
    });
}

#[cfg(test)]
#[path = "sound_page_tests.rs"]
mod tests;
