//! A moment's page, as the mock-up the project lead approved: the project's
//! moments on the left with ready-made ones to start from, the moment
//! played over the level's own picture with its parts on a timeline under
//! it, and the picked part's settings in Properties. A change is felt in the
//! game from the moment's next play.

use super::Editor;
use super::commands::KeysOn;
use super::doc_tabs::Front;
use super::effects_tab::{FileAct, file_menu};
use super::new_files::NewFile;
use super::particles::Particles;
use super::steps::Steps;
use super::used_by::UsedBy;
use crate::library::{AssetId, Kind};
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use eframe::egui_wgpu;
use game::bridge::EffectAsk;
use game::moments::{self, Does, LONGEST, MOST_PARTS, Moment, Part, Ready};
use game::world::EntityId;

/// A part's row, and the room for its name.
const ROW_H: f32 = 28.0;
const NAME_W: f32 = 132.0;
/// The seconds written over the timeline.
const RULER_H: f32 = 18.0;
/// The shortest stretch the timeline shows, in seconds, and what it leaves
/// free after the last part.
const LEAST_SHOWN: f32 = 0.5;
const ROOM_AFTER: f32 = 1.2;
/// How far from a part's end the mouse takes it.
const REACH: f32 = 5.0;
/// The shortest a part is dragged to, and what it's dragged by, in seconds.
const LEAST_LASTS: f32 = 0.02;
const STEP: f32 = 0.01;
/// How fast Play slowly plays.
const SLOWLY: f32 = 0.2;
/// How long the preview stays after its last part, so what it leaves is
/// seen: sparks, and what was pushed.
const AFTER: f32 = 0.7;
/// The fewest rows of game pixels the preview keeps, whatever is under it.
const LEAST_PREVIEW: f32 = 120.0;
/// The most things in the level offered to show a moment on.
const MOST_SHOWN_ON: usize = 200;

/// The kinds of part, each as it starts.
fn kinds() -> [(&'static str, f32, Does); 12] {
    let shine = [1.0; 4];
    [
        ("Freeze", 0.06, Does::Freeze),
        ("Slow motion", 0.4, Does::Slow { speed: 0.3 }),
        ("Shake", 0.25, Does::Shake { strength: 0.2 }),
        ("Rumble", 0.2, Does::Rumble { strength: 0.6 }),
        (
            "Flash",
            0.1,
            Does::Flash {
                colour: shine,
                whole: false,
            },
        ),
        (
            "Effect",
            0.0,
            Does::Effect {
                effect: String::new(),
            },
        ),
        (
            "Sound",
            0.0,
            Does::Sound {
                sound: String::new(),
                volume: 1.0,
            },
        ),
        ("Zoom", 0.3, Does::Zoom { by: 0.05 }),
        ("Pan", 0.4, Does::Pan { by: 1.0 }),
        ("Push back", 0.15, Does::Push { by: 0.5 }),
        ("Squash", 0.2, Does::Squash { by: 0.25 }),
        (
            "Fade",
            0.5,
            Does::Fade {
                colour: [0.0, 0.0, 0.0, 1.0],
            },
        ),
    ]
}

/// What a part is called.
fn name_of(does: &Does) -> &'static str {
    let same = |other: &Does| std::mem::discriminant(other) == std::mem::discriminant(does);
    kinds()
        .iter()
        .find(|(_, _, d)| same(d))
        .map_or("", |(name, ..)| name)
}

/// A part's colour on the timeline.
fn colour_of(does: &Does) -> Color32 {
    match does {
        Does::Freeze => colour::KIND_SCREEN,
        Does::Slow { .. } => colour::KIND_TILE_MAP,
        Does::Shake { .. } => colour::KIND_SOUND,
        Does::Rumble { .. } => colour::KIND_MOMENT,
        Does::Flash { .. } => colour::TEXT_PRIMARY,
        Does::Effect { .. } => colour::KIND_EFFECT,
        Does::Sound { .. } => colour::KIND_FLOW,
        Does::Zoom { .. } => colour::KIND_CLIPS,
        Does::Pan { .. } => colour::TOOL_JOIN,
        Does::Push { .. } => colour::KIND_PICTURE,
        Does::Squash { .. } => colour::KIND_LEVEL,
        Does::Fade { .. } => colour::TEXT_LABEL,
    }
}

/// What a part says beside its bar; `named` finds a file's name.
fn says(does: &Does, named: impl Fn(&str) -> Option<String>) -> String {
    let file = |key: &str| named(key).unwrap_or_else(|| "Choose one".to_string());
    match does {
        Does::Freeze => String::new(),
        Does::Slow { speed } => format!("{:.0}% speed", speed * 100.0),
        Does::Shake { strength } => format!("{strength} units"),
        Does::Rumble { strength } => format!("{:.0}%", strength * 100.0),
        Does::Flash { whole: true, .. } => "the picture".to_string(),
        Does::Flash { .. } => "what it's on".to_string(),
        Does::Effect { effect } => file(effect),
        Does::Sound { sound, .. } => file(sound),
        Does::Zoom { by } => format!("{:.0}% closer", by * 100.0),
        Does::Pan { by } | Does::Push { by } => format!("{by} units"),
        Does::Squash { by } => format!("{:.0}%", by * 100.0),
        Does::Fade { .. } => "and back".to_string(),
    }
}

/// A play of the moment on the page.
struct Trying {
    gone: f32,
    pace: f32,
}

/// A moment open on its page.
struct OpenMoment {
    unsaved: bool,
    /// Its place in the project.
    path: String,
    name: String,
    moment: Moment,
    steps: Steps<Moment>,
    /// The part picked.
    picked: Option<usize>,
    trying: Option<Trying>,
    /// The time shown, if one is: as it plays, or where the mark was dragged.
    at: Option<f32>,
    used: UsedBy,
}

/// The moments open, and the one in front.
#[derive(Default)]
pub(super) struct MomentPage {
    open: Vec<OpenMoment>,
    front: Option<usize>,
    /// One renamed in the list: its place, what's typed so far, and whether
    /// it started this frame.
    renaming: Option<(String, String, bool)>,
    /// What the next new one starts from, if it was chosen.
    start: Option<Ready>,
    /// What in the level it's shown on.
    shown_on: Option<EntityId>,
    /// The effects of the moment being tried.
    pub(super) particles: Particles,
}

impl MomentPage {
    /// Follows a file's move from `from` to `to` (or its folder's).
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        for open in &mut self.open {
            if super::table_page::follow_path(&mut open.path, from, to) {
                open.name = stem_of(&open.path).to_string();
            }
        }
    }

    fn front_mut(&mut self) -> Option<&mut OpenMoment> {
        self.open.get_mut(self.front?)
    }

    /// Whether the moment in front has a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.front
            .and_then(|at| self.open.get(at))
            .is_some_and(|open| open.steps.can(back))
    }
}

/// A file's name without its folders and ending.
fn stem_of(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split('.').next().unwrap_or(file)
}

/// `value` on the timeline's nearest step, from 0.
fn stepped(value: f32) -> f32 {
    ((value / STEP).round() * STEP * 100.0).round().max(0.0) / 100.0
}

/// How many seconds the timeline shows for `moment`.
fn shown(moment: &Moment) -> f32 {
    let wanted = (moment.length() * ROOM_AFTER).max(LEAST_SHOWN);
    // In tenths, so it doesn't creep as a part is dragged.
    (wanted * 10.0).ceil() / 10.0
}

impl Editor {
    /// Opens the moment at `path` in the project on its tab, in front.
    pub(super) fn open_moment(&mut self, path: &str) {
        if let Some(at) = self.moment_page.open.iter().position(|o| o.path == path) {
            self.bring_moment_forward(at);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let read = crate::files::read_text(&library.full_path(entry), moments::MAX_BYTES)
            .and_then(|text| moments::read(&text));
        match read {
            Ok(moment) => {
                self.moment_page.open.push(OpenMoment {
                    unsaved: false,
                    path: path.to_string(),
                    name: entry.stem().to_string(),
                    picked: (!moment.parts.is_empty()).then_some(0),
                    moment,
                    steps: Steps::default(),
                    trying: None,
                    at: None,
                    used: UsedBy::default(),
                });
                self.bring_moment_forward(self.moment_page.open.len() - 1);
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new moment called `stem` in the folder asked for: the
    /// ready-made one chosen, or the one its name says, or a hit.
    pub(super) fn new_moment_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let named = || {
            let plain = stem.to_lowercase();
            let fits = |r: &Ready| plain.contains(&r.name().to_lowercase().replace(' ', ""));
            // The longest name first: a BigHit isn't only a Hit.
            let mut all = Ready::ALL;
            all.sort_by_key(|r| std::cmp::Reverse(r.name().len()));
            all.into_iter().find(fits)
        };
        let ready = self.moment_page.start.take().or_else(named);
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: moments are kept in it".to_string());
            return;
        };
        let name = format!("{stem}.{}", moments::EXTENSION);
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let text = moments::write(&ready.unwrap_or_default().moment());
        if let Err(why) = crate::files::write_whole(&library.root().join(&path), text) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        self.message = Some(format!("Made {name}"));
        self.open_moment(&path);
    }

    /// Undoes (`back`) or redoes a change to the moment in front; what the
    /// status bar says.
    pub(super) fn step_moment(&mut self, back: bool) -> String {
        let Some(open) = self.moment_page.front_mut() else {
            return String::new();
        };
        let done = open.steps.step(back, &mut open.moment);
        open.picked = open.picked.filter(|n| *n < open.moment.parts.len());
        open.unsaved |= done;
        let name = open.name.clone();
        if done {
            self.feel_change();
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the moment in front; whether it's saved.
    pub(super) fn save_moment(&mut self) -> bool {
        let Some(library) = &mut self.library else {
            return false;
        };
        let Some(open) = self.moment_page.front_mut() else {
            return false;
        };
        let full = library.root().join(&open.path);
        match crate::files::write_whole(&full, moments::write(&open.moment)) {
            Ok(()) => {
                open.unsaved = false;
                library.rescan();
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", open.name));
                false
            }
        }
    }

    /// Gives the game playing the moment in front as it is now.
    fn feel_change(&mut self) {
        let (Some(library), Some(open)) = (&self.library, self.moment_page.front_mut()) else {
            return;
        };
        let key = library.at(&open.path).and_then(|e| e.id);
        if let (Some(game), Some(key)) = (&mut self.game, key) {
            game.change_moment(key.as_str(), open.moment.clone());
        }
    }

    /// Notes a change to the moment in front as a step once it settles, and
    /// lets the game feel it.
    fn keep_moment(&mut self, ui: &Ui, before: Moment) {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let Some(open) = self.moment_page.front_mut() else {
            return;
        };
        let changed = open.moment != before;
        open.unsaved |= changed;
        open.steps.watch(before, &open.moment, settled);
        if changed {
            self.feel_change();
        }
    }

    /// How many moments are open, each on its tab.
    pub(super) fn moments_open(&self) -> usize {
        self.moment_page.open.len()
    }

    /// The moment open at `at`: its place, its name and whether it has
    /// changes not saved.
    pub(super) fn moment_open(&self, at: usize) -> Option<(&str, &str, bool)> {
        self.moment_page
            .open
            .get(at)
            .map(|o| (o.path.as_str(), o.name.as_str(), o.unsaved))
    }

    /// Which open moment is the one in front, when its tab is.
    pub(super) fn moment_front(&self) -> Option<usize> {
        self.moment_page
            .front
            .filter(|at| *at < self.moment_page.open.len())
    }

    /// Brings the open moment `at` to the front, on its tab.
    pub(super) fn bring_moment_forward(&mut self, at: usize) {
        self.moment_page.front = Some(at);
        self.in_front = Front::Moment;
    }

    /// Closes the moment open on `path`, if it is; the game playing goes
    /// back to the one its file has.
    pub(super) fn close_moment_at(&mut self, path: &str) {
        let page = &mut self.moment_page;
        let Some(at) = page.open.iter().position(|o| o.path == path) else {
            return;
        };
        let closed = page.open.remove(at);
        page.front = match page.front {
            _ if page.open.is_empty() => None,
            Some(front) if front > at => Some(front - 1),
            Some(front) => Some(front.min(page.open.len() - 1)),
            None => None,
        };
        if page.front.is_none() {
            self.put_behind(Front::Moment);
        }
        if closed.unsaved
            && let (Some(library), Some(game)) = (&self.library, &mut self.game)
            && let Some(entry) = library.at(path)
            && let Some(key) = entry.id
            && let Ok(text) = crate::files::read_text(&library.full_path(entry), moments::MAX_BYTES)
            && let Ok(moment) = moments::read(&text)
        {
            game.change_moment(key.as_str(), moment);
        }
    }

    /// The left column on a moment's page: the project's moments, the one
    /// in front lit, and ready-made ones to start from.
    pub(super) fn moments_list(&mut self, ui: &mut Ui, area: Rect) {
        let files: Vec<(String, String)> = self
            .library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == Kind::Moment)
            .map(|e| (e.path.clone(), e.stem().to_string()))
            .collect();
        let (head, add) =
            frame::column_head_add(ui, area, "Moments", &files.len().to_string(), "New moment");
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let front = self
            .moment_front()
            .and_then(|at| self.moment_open(at))
            .map(|(path, ..)| path.to_string());
        let mut opened = None;
        let mut act: Option<(String, FileAct)> = None;
        self.claim_keys(ui, area, KeysOn::Moments);
        if self.delete_key_on(ui, KeysOn::Moments)
            && let Some(front) = &front
        {
            act = Some((front.clone(), FileAct::Delete));
        }
        let mut renamed = None;
        let mut start = None;
        egui::ScrollArea::vertical()
            .id_salt("moments list")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                for (path, name) in &files {
                    let renaming = matches!(&self.moment_page.renaming, Some((p, ..)) if p == path);
                    let (row, response) = frame::list_row(
                        ui,
                        Some((Icon::Moment, colour::KIND_MOMENT)),
                        if renaming { "" } else { name },
                        "",
                        0,
                        front.as_ref() == Some(path),
                    );
                    if renaming && let Some((_, typed, first)) = &mut self.moment_page.renaming {
                        let left = row.left() + size::ROW_PAD + size::ICON_SMALL + size::GAP - 3.0;
                        let field = Rect::from_min_max(
                            pos2(left, row.top() + 1.0),
                            pos2(row.right() - size::GAP, row.bottom() - 1.0),
                        );
                        let id = egui::Id::new(("rename moment", path));
                        let answer = fields::rename_in(ui, field, id, name, typed, *first);
                        *first = false;
                        match answer {
                            fields::Renamed::Typing => {}
                            fields::Renamed::Leave => self.moment_page.renaming = None,
                            fields::Renamed::Keep(new) => {
                                self.moment_page.renaming = None;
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
                ui.add_space(size::CARD_GAP);
                widgets::sentence(ui, "Start a new one from");
                ui.add_space(size::GAP);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
                    for ready in Ready::ALL {
                        if widgets::plain(ui, ready.name()).clicked() {
                            start = Some(ready);
                        }
                    }
                });
            });
        if add || start.is_some() {
            self.moment_page.start = start;
            self.ask_name(NewFile::Moment);
        }
        if let Some(path) = opened {
            self.open_moment(&path);
        }
        if let Some((path, new)) = renamed {
            self.rename_file(&path, &format!("{new}.{}", moments::EXTENSION));
        }
        match act {
            Some((path, FileAct::Rename)) => {
                let stem = stem_of(&path).to_string();
                self.moment_page.renaming = Some((path, stem, true));
            }
            Some((path, FileAct::Duplicate)) => {
                if let Some(copy) = self.duplicate_file(&path) {
                    self.open_moment(&copy);
                }
            }
            Some((path, FileAct::ShowInLibrary)) => self.show_in_library(&path),
            Some((path, FileAct::Delete)) => {
                self.close_moment_at(&path);
                self.delete_file(&path);
            }
            None => {}
        }
    }

    /// The middle of a moment's page: Play, the level's picture with the
    /// moment played over it, and its timeline.
    pub(super) fn moment_centre(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        gpu: Option<&egui_wgpu::RenderState>,
    ) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(at) = self.moment_front() else {
            return;
        };
        let before = self.moment_page.open[at].moment.clone();
        let room = area.shrink2(vec2(size::CARD_PAD, size::CARD_GAP));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        inside.spacing_mut().item_spacing.y = size::CARD_GAP;
        self.moment_bar(&mut inside, at);
        let top = inside.min_rect().bottom() + size::CARD_GAP;
        let rows = self.moment_page.open[at].moment.parts.len() as f32;
        let adding = kinds()
            .iter()
            .map(|(name, ..)| widgets::width_of(ui, name, text::row()) + 3.0 * size::GAP)
            .sum::<f32>()
            + NAME_W / 2.0;
        let lines = (adding / room.width()).ceil().max(1.0);
        let under = RULER_H
            + rows * (ROW_H + size::LINE)
            + lines * (size::PAGE_BUTTON_H + size::GAP)
            + size::CARD_GAP;
        let bottom = (room.bottom() - under - size::CARD_GAP).max(top + LEAST_PREVIEW);
        let view = Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), bottom));
        self.try_moment(ui, at);
        self.moment_preview(ui, view, at, gpu);
        let lines = Rect::from_min_max(pos2(room.left(), bottom + size::CARD_GAP), room.max);
        let mut lines = ui.new_child(egui::UiBuilder::new().max_rect(lines));
        egui::ScrollArea::vertical()
            .id_salt("moment timeline")
            .auto_shrink([false, false])
            .show(&mut lines, |ui| self.timeline(ui, at));
        self.keep_moment(ui, before);
    }

    /// The row over the page: Play, what in the level it's shown on, and
    /// how game code plays it.
    fn moment_bar(&mut self, ui: &mut Ui, at: usize) {
        let choices: Vec<(EntityId, String)> = self
            .world
            .iter()
            .filter(|(id, e)| e.look.is_some() && e.parallax.is_none() && !self.world.hidden(*id))
            .map(|(id, e)| (id, e.name.clone()))
            .take(MOST_SHOWN_ON)
            .collect();
        let there = |id: &EntityId| choices.iter().any(|(c, _)| c == id);
        if !self.moment_page.shown_on.as_ref().is_some_and(there) {
            let picked = self.selection.ids().iter().copied().find(|id| there(id));
            self.moment_page.shown_on = picked.or(choices.first().map(|(id, _)| *id));
        }
        let page = &mut self.moment_page;
        let open = &mut page.open[at];
        let wanted = vec2(ui.available_width(), size::PAGE_BUTTON_H);
        let across = egui::Layout::left_to_right(egui::Align::Center);
        let mut play = None;
        ui.allocate_ui_with_layout(wanted, across, |ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            if widgets::primary(ui, "Play").clicked() {
                play = Some(1.0);
            }
            if widgets::plain(ui, "Play slowly")
                .on_hover_text("At a fifth of its speed, to see each part")
                .clicked()
            {
                play = Some(SLOWLY);
            }
            if !choices.is_empty() {
                widgets::label(ui, "Shown on", text::setting_hint(), colour::TEXT_LABEL);
                let names: Vec<&str> = choices.iter().map(|(_, n)| n.as_str()).collect();
                let mut chosen = choices
                    .iter()
                    .position(|(id, _)| Some(*id) == page.shown_on)
                    .unwrap_or(0);
                if fields::dropdown(
                    ui,
                    "Shown on",
                    &mut chosen,
                    &names,
                    size::FIELD_LABEL_W * 2.0,
                ) {
                    page.shown_on = Some(choices[chosen].0);
                }
            }
            let name = super::code_cards::game_name(&open.name).unwrap_or_default();
            let code = if open.moment.needs_someone() {
                format!("Moments.playOn(Moment.{name}, entity);")
            } else {
                format!("Moments.play(Moment.{name}, entity.position);")
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::clickable_words(ui, &code, colour::TEXT_BODY)
                    .on_hover_text("How game code plays it: a click copies it")
                    .clicked()
                {
                    ui.ctx().copy_text(code.clone());
                }
            });
        });
        if let Some(pace) = play {
            open.trying = Some(Trying { gone: 0.0, pace });
            open.at = Some(0.0);
            let effects = self
                .library
                .as_ref()
                .map(super::particles::project_effects)
                .unwrap_or_default();
            self.moment_page.particles.start(effects);
        }
    }

    /// Plays the moment being tried on by a frame: its sounds and effects
    /// start as it comes to them.
    fn try_moment(&mut self, ui: &Ui, at: usize) {
        let real = ui.input(|i| i.stable_dt).min(0.1);
        let place = self.shown_place().map_or([0.0; 2], |(_, p)| p);
        let page = &mut self.moment_page;
        let open = &mut page.open[at];
        let Some(trying) = &mut open.trying else {
            return;
        };
        let from = trying.gone;
        let passed = real * trying.pace;
        trying.gone += passed;
        let mut effects = Vec::new();
        let mut sounds = Vec::new();
        for part in open.moment.starting(from, trying.gone) {
            match &part.does {
                Does::Effect { effect } => effects.push(EffectAsk {
                    effect: effect.clone(),
                    at: place,
                }),
                Does::Sound { sound, volume } => sounds.push((sound.clone(), *volume)),
                _ => {}
            }
        }
        // Nothing moves in a freeze, sparks neither.
        let frozen = open
            .moment
            .parts
            .iter()
            .any(|p| p.does == Does::Freeze && (p.at..p.at + p.lasts).contains(&trying.gone));
        let mut nobody = game::world::World::default();
        page.particles.step(
            &mut nobody,
            16.0,
            effects,
            if frozen { 0.0 } else { passed },
        );
        open.at = Some(trying.gone);
        if trying.gone > open.moment.length() + AFTER {
            open.trying = None;
            open.at = None;
            page.particles.stop();
        }
        ui.ctx().request_repaint();
        for (sound, volume) in sounds {
            self.try_sound(&sound, volume);
        }
    }

    /// What the moment is shown on, and where that is.
    fn shown_place(&self) -> Option<(EntityId, [f32; 2])> {
        let id = self.moment_page.shown_on?;
        Some((id, self.world.world_transform(id)?.position))
    }

    /// The level's picture in `view`, as the moment has it now.
    fn moment_preview(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        at: usize,
        gpu: Option<&egui_wgpu::RenderState>,
    ) {
        ui.painter().rect_filled(view, 0.0, colour::APP);
        let Some((id, place)) = self.shown_place() else {
            let words = "Open a level with a picture in it to see the moment there.";
            frame::empty_note(ui, view, words);
            return;
        };
        let Some(gpu) = gpu else {
            return;
        };
        let open = &self.moment_page.open[at];
        let felt = |t| open.moment.feel(t, open.moment.strength);
        let feel = open.at.map(felt).unwrap_or_default();
        // What it's on is pushed the way it's hit from the left.
        let frame = (ui.input(|i| i.time) * 60.0) as u64;
        self.draw_moment(ui, gpu, view, id, place, &feel, frame);
    }

    /// The moment's parts on their timeline, and the kinds there are to add.
    fn timeline(&mut self, ui: &mut Ui, at: usize) {
        ui.spacing_mut().item_spacing.y = size::LINE;
        let library = self.library.as_ref();
        let named = |key: &str| {
            let entry = library?.get(&AssetId::parse(key)?)?;
            Some(entry.stem().to_string())
        };
        let open = &mut self.moment_page.open[at];
        let seconds = shown(&open.moment);
        let wide = ui.available_width();
        let (ruler, scrub) = ui.allocate_exact_size(vec2(wide, RULER_H), Sense::click_and_drag());
        let line = Rect::from_min_max(pos2(ruler.left() + NAME_W, ruler.top()), ruler.max);
        let x_of = |t: f32| line.left() + t / seconds * line.width();
        let t_of = |x: f32| (x - line.left()) / line.width() * seconds;
        let font = text::setting_hint();
        for n in 0..=5 {
            let t = seconds * n as f32 / 5.0;
            let (align, x) = match n {
                0 => (Align2::LEFT_CENTER, line.left()),
                5 => (Align2::RIGHT_CENTER, line.right()),
                _ => (Align2::CENTER_CENTER, x_of(t)),
            };
            let spot = Rect::from_center_size(pos2(x, ruler.center().y), vec2(0.0, RULER_H));
            let words = if n == 0 {
                "0 s".to_string()
            } else {
                format!("{t:.2}")
            };
            widgets::words(ui, spot, align, &words, font.clone(), colour::TEXT_LABEL);
        }
        #[cfg(test)]
        crate::ui::test_window::note(&scrub, "Moment's time");
        // A drag along the seconds shows the moment at that time.
        if let Some(to) = scrub.interact_pointer_pos() {
            open.trying = None;
            open.at = Some(t_of(to.x).clamp(0.0, seconds));
        }
        let mut act = None;
        for n in 0..open.moment.parts.len() {
            let part = &mut open.moment.parts[n];
            let (row, response) = ui.allocate_exact_size(vec2(wide, ROW_H), Sense::click());
            let lit = open.picked == Some(n);
            let ground = if lit {
                colour::SELECT_ROW
            } else {
                colour::CARD
            };
            ui.painter().rect_filled(row, 0.0, ground);
            let track = Rect::from_min_max(pos2(line.left(), row.top()), row.max);
            ui.painter().rect_filled(track, 0.0, colour::FIELD);
            let name = name_of(&part.does);
            let spot = Rect::from_min_max(row.min + vec2(size::ROW_PAD, 0.0), track.left_bottom());
            let ink = colour::TEXT_EMPHASIS;
            widgets::words_cut(ui, spot, Align2::LEFT_CENTER, name, text::row(), ink);
            let lasting = !matches!(part.does, Does::Effect { .. } | Does::Sound { .. });
            let end = if lasting {
                part.at + part.lasts
            } else {
                part.at
            };
            let bar = Rect::from_min_max(
                pos2(x_of(part.at), track.top() + 4.0),
                pos2(x_of(end).max(x_of(part.at) + 6.0), track.bottom() - 4.0),
            );
            let round = egui::CornerRadius::same(3);
            ui.painter().rect_filled(bar, round, colour_of(&part.does));
            let beside = Rect::from_min_max(pos2(bar.right() + 8.0, track.top()), track.max);
            let words = says(&part.does, named);
            let ink = colour::TEXT_LABEL;
            widgets::words_cut(ui, beside, Align2::LEFT_CENTER, &words, font.clone(), ink);
            let id = ui.id().with(("part", n));
            let whole = ui
                .interact(bar, id, Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::Grab);
            #[cfg(test)]
            crate::ui::test_window::note(&whole, &format!("{name} {n}"));
            if whole.dragged() {
                let by = whole.drag_delta().x / line.width() * seconds;
                // Kept apart from the steps it's shown in, so a slow drag
                // isn't lost to them.
                let kept = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(part.at) + by;
                ui.data_mut(|d| d.insert_temp(id, kept));
                part.at = stepped(kept).min(LONGEST);
            } else {
                ui.data_mut(|d| d.remove::<f32>(id));
            }
            if lasting {
                let grip = Rect::from_center_size(
                    pos2(bar.right(), bar.center().y),
                    vec2(REACH * 2.0, bar.height()),
                );
                let edge = ui
                    .interact(grip, id.with("end"), Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                #[cfg(test)]
                crate::ui::test_window::note(&edge, &format!("{name} {n}'s end"));
                if edge.dragged()
                    && let Some(to) = edge.interact_pointer_pos()
                {
                    let lasts = stepped(t_of(to.x) - part.at);
                    part.lasts = lasts.clamp(LEAST_LASTS, LONGEST);
                }
            }
            if response.clicked() || whole.clicked() || whole.drag_started() {
                open.picked = Some(n);
            }
            for click in [&response, &whole] {
                click.context_menu(|ui| {
                    ui.set_width(size::FILE_MENU_W);
                    open.picked = Some(n);
                    if widgets::menu_row(ui, "Duplicate", "").clicked() {
                        act = Some((n, true));
                        ui.close();
                    }
                    if widgets::menu_row(ui, "Delete", "").clicked() {
                        act = Some((n, false));
                        ui.close();
                    }
                });
            }
        }
        match act {
            Some((n, true)) if open.moment.parts.len() < MOST_PARTS => {
                let copy = open.moment.parts[n].clone();
                open.moment.parts.insert(n + 1, copy);
                open.picked = Some(n + 1);
            }
            Some((n, false)) => {
                open.moment.parts.remove(n);
                open.picked = None;
            }
            _ => {}
        }
        // The time shown, over every row.
        let foot = ui.min_rect().bottom();
        let x = x_of(open.at.unwrap_or(0.0).min(seconds));
        ui.painter().vline(
            x,
            egui::Rangef::new(ruler.bottom(), foot),
            egui::Stroke::new(2.0, colour::TEXT_EMPHASIS),
        );
        ui.add_space(size::GAP);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
            widgets::label(ui, "Add", font, colour::TEXT_LABEL);
            for (name, lasts, does) in kinds() {
                let add = widgets::dashed_button(ui, name);
                #[cfg(test)]
                crate::ui::test_window::note(&add, &format!("Add {name}"));
                if add.clicked() && open.moment.parts.len() < MOST_PARTS {
                    open.moment.parts.push(Part {
                        at: 0.0,
                        lasts,
                        does,
                    });
                    open.picked = Some(open.moment.parts.len() - 1);
                }
            }
        });
    }

    /// Properties on a moment's page: the picked part, all of it, and what
    /// uses it.
    pub(super) fn moment_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let head = frame::column_head(ui, area, "Properties", "Moment", "");
        let Some(at) = self.moment_front() else {
            return;
        };
        let effects = self.effect_choices();
        let sounds = self.sound_choices();
        let running = self.running();
        let open = &mut self.moment_page.open[at];
        if let Some(library) = &self.library {
            open.used.look(library, &open.path, &open.name, "Moment");
        }
        let before = open.moment.clone();
        let mut opened = None;
        let mut heard = None;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("moment settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let picked = open.picked.and_then(|n| open.moment.parts.get_mut(n));
                match picked {
                    Some(part) => heard = part_card(ui, part, &effects, &sounds),
                    None => widgets::sentence(ui, "Pick a part on the timeline, or add one."),
                }
                whole_card(ui, &mut open.moment);
                opened = open.used.card(ui);
                if running {
                    widgets::sentence(ui, "Changes are felt in the game from its next play.");
                }
            });
        self.keep_moment(ui, before);
        if let Some(sound) = heard {
            self.try_sound(&sound, 1.0);
        }
        if let Some(path) = opened {
            let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
            if let Some(entry) = entry {
                self.open_entry(&entry);
            }
        }
    }
}

/// A row with a number: `name`, up to `most` and in `unit`.
fn number(ui: &mut Ui, name: &str, value: &mut f32, least: f64, most: f64, unit: &'static str) {
    let kind = Number {
        range: least..=most,
        unit,
        speed: 0.01,
        ..Number::default()
    };
    fields::row(ui, name, |ui| {
        fields::number_box(ui, name, value, &kind, f32::INFINITY);
    });
}

/// A row with a share, shown as a percentage.
fn percent(ui: &mut Ui, name: &str, share: &mut f32, least: f64, most: f64) {
    let mut value = f64::from(*share) * 100.0;
    fields::row(ui, name, |ui| {
        let kind = Number::whole(least, most).unit("%");
        fields::number_box(ui, name, &mut value, &kind, f32::INFINITY);
    });
    *share = (value / 100.0) as f32;
}

/// A row to choose a file from `choices` (each its key and name).
pub(super) fn file(
    ui: &mut Ui,
    name: &str,
    key: &mut String,
    choices: &[(String, String)],
) -> bool {
    let mut words = vec!["Choose one"];
    words.extend(choices.iter().map(|(_, name)| name.as_str()));
    let mut chosen = choices
        .iter()
        .position(|(k, _)| k == key)
        .map_or(0, |n| n + 1);
    let mut picked = false;
    fields::row(ui, name, |ui| {
        if fields::dropdown(ui, name, &mut chosen, &words, f32::INFINITY) {
            *key = chosen
                .checked_sub(1)
                .map_or(String::new(), |n| choices[n].0.clone());
            picked = !key.is_empty();
        }
    });
    picked
}

/// The picked part's card. A sound just chosen, to hear.
fn part_card(
    ui: &mut Ui,
    part: &mut Part,
    effects: &[(String, String)],
    sounds: &[(String, String)],
) -> Option<String> {
    let longest = f64::from(LONGEST);
    let furthest = f64::from(moments::FURTHEST);
    let most_by = f64::from(moments::MOST_BY) * 100.0;
    let mut heard = None;
    fields::card(ui, name_of(&part.does), |ui| {
        number(ui, "Starts at", &mut part.at, 0.0, longest, " s");
        if !matches!(part.does, Does::Effect { .. } | Does::Sound { .. }) {
            number(ui, "Lasts", &mut part.lasts, 0.0, longest, " s");
        }
        let tip = match &mut part.does {
            Does::Freeze => {
                "Everything stops, so the hit is felt. More than 0.1 s starts to feel stuck."
            }
            Does::Slow { speed } => {
                percent(ui, "Speed", speed, 1.0, 100.0);
                "The whole game runs at this share of its speed."
            }
            Does::Shake { strength } => {
                number(ui, "Strength", strength, 0.0, furthest, " units");
                "Dies away by itself."
            }
            Does::Rumble { strength } => {
                percent(ui, "Strength", strength, 0.0, 100.0);
                "The gamepad rumbles, dying away. Players can turn it off."
            }
            Does::Flash { colour, whole } => {
                fields::row(ui, "Over", |ui| {
                    let choices = [(false, "What it's on"), (true, "The picture")];
                    widgets::segmented(ui, "Flash over", whole, &choices);
                });
                fields::row(ui, "Colour", |ui| {
                    fields::colour_box(ui, "Flash's colour", colour, false);
                });
                if *whole {
                    "Dies away. See-through is gentler on the eyes."
                } else {
                    "What the moment is played on turns this colour, and back at once."
                }
            }
            Does::Effect { effect } => {
                file(ui, "Effect", effect, effects);
                "Plays once, where the moment is."
            }
            Does::Sound { sound, volume } => {
                if file(ui, "Sound", sound, sounds) {
                    heard = Some(sound.clone());
                }
                percent(ui, "Volume", volume, 0.0, 200.0);
                "Quieter further away, as any sound is."
            }
            Does::Zoom { by } => {
                percent(ui, "Closer by", by, -most_by, most_by);
                "Comes closer, and goes back. Below 0 it pulls away."
            }
            Does::Pan { by } => {
                number(ui, "Up to", by, 0.0, furthest, " units");
                "The view leans towards where the moment is, and back."
            }
            Does::Push { by } => {
                number(ui, "By", by, 0.0, furthest, " units");
                "Away from where the hit came from, which game code says: Moments.playOn(…, entity, who.position). Walls stop it."
            }
            Does::Squash { by } => {
                percent(ui, "By", by, -most_by, most_by);
                "Wider and lower, and back. Below 0 it's stretched up."
            }
            Does::Fade { colour } => {
                fields::row(ui, "Colour", |ui| {
                    fields::colour_box(ui, "Fade's colour", colour, false);
                });
                "The whole picture goes to this colour and comes back, screens and all."
            }
        };
        fields::tip_line(ui, tip);
    });
    heard
}

/// The card for all of a moment.
fn whole_card(ui: &mut Ui, moment: &mut Moment) {
    fields::card(ui, "The whole moment", |ui| {
        let strongest = f64::from(moments::STRONGEST) * 100.0;
        percent(ui, "Strength", &mut moment.strength, 0.0, strongest);
        let furthest = f64::from(moments::FURTHEST);
        number(ui, "Felt within", &mut moment.far, 0.0, furthest, " units");
        fields::tip_line(
            ui,
            "From the middle of the view, weaker over the last half. 0 for anywhere. Code can turn a play up too: 2 for a critical hit.",
        );
    });
}

#[cfg(test)]
#[path = "moment_page_tests.rs"]
mod tests;
