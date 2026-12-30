//! The mixes of a model's animations on its page: listed, tried on a line or a
//! square under the stage, and their cards in Properties. As the drawing the
//! project lead approved (`docs/design/animations/`).

use super::Editor;
use super::model_motion::{BAR, Motion};
use crate::ui::fields::{self, Number as Typed};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use game::animation_is::Own;
use game::code::Type;
use game::in3d::Known3;
use game::mixes::{FURTHEST, InMix, MOST_IN, Mix, Number, Plays, shares};
use game::model_is::ModelIs;
use models::Pose;

/// How high the part under the stage is, with its bar.
const HIGH: f32 = 196.0;
/// How big the dots are that animations are at, and the one that's tried.
const DOT: f32 = 5.0;
const TRIED: f32 = 8.0;
/// Room past the last of them, a share of how far they reach.
const PAST: f32 = 0.35;
/// What each of those seen is coloured by.
const INKS: [Color32; 5] = [
    colour::KIND_MODEL,
    colour::KIND_EFFECT,
    colour::KIND_FLOW,
    colour::KIND_CLIPS,
    colour::KIND_SCREEN,
];

/// The mix a model's page shows, and how it's tried.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tried {
    /// Which, by its name.
    pub(super) name: String,
    /// The numbers it's tried at.
    now: [f32; 2],
    /// How far it's played.
    at: f32,
}

impl Tried {
    pub(super) fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            now: [0.0; 2],
            at: 0.0,
        }
    }

    /// It as it's played now.
    fn plays<'a>(&self, known: &'a Known3) -> Option<Plays<'a>> {
        let mix = known.is.mixes.get(&self.name)?;
        Some(Plays::Mix(known.mixed(mix, self.now)))
    }

    /// How fast someone would go for the numbers it's tried at.
    fn speed(&self, mix: &Mix) -> f32 {
        let numbers = mix.numbers().zip(self.now);
        let moving = numbers.filter(|(number, _)| !matches!(number, Number::Own(_) | Number::Up));
        moving.map(|(_, now)| now * now).sum::<f32>().sqrt()
    }

    /// Goes on by `seconds`: whether it's there to.
    pub(super) fn go_on(&mut self, known: &Known3, seconds: f32) -> bool {
        let Some((plays, mix)) = self.plays(known).zip(known.is.mixes.get(&self.name)) else {
            return false;
        };
        self.at = (self.at + seconds * plays.pace(self.speed(mix))).rem_euclid(plays.long());
        true
    }

    /// How the model stands in it.
    pub(super) fn pose(&self, known: &Known3) -> Option<Pose> {
        let skeleton = &known.moves.as_deref()?.skeleton;
        Some(self.plays(known)?.pose(skeleton, self.at))
    }
}

/// What a mix is being renamed by, apart from the animations' own.
fn renaming(name: &str) -> String {
    format!("mix {name}")
}

/// What was asked of a mix in the list.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Asked {
    Adds,
    Called(String, String),
    Copies(String),
    Deletes(String),
}

/// Which way an animation goes, for a number of a mix.
fn goes(own: &Own<'_>, number: &Number) -> f32 {
    let [side, ahead] = own.facts.goes;
    let goes = match number {
        Number::Speed => own.goes(),
        Number::Side => side,
        Number::Ahead => ahead,
        Number::Up | Number::Own(_) => 0.0,
    };
    // Adding nothing takes the minus from none.
    (goes * 20.0).round() / 20.0 + 0.0
}

/// Has every animation of `mix` be where its feet say.
fn put_where_they_go(known: &Known3, mix: &mut Mix) {
    let (by, and) = (mix.by.clone(), mix.and.clone());
    for one in &mut mix.all {
        if let Some(own) = known.kept_by(&one.animation) {
            one.at = [goes(&own, &by), and.as_ref().map_or(0.0, |n| goes(&own, n))];
        }
    }
}

/// A new mix of `known`'s animations: by how fast it goes, of those called what
/// goes so.
fn new_mix(known: &Known3) -> Mix {
    let words = ["idle", "stand", "walk", "jog", "run", "sprint"];
    let is_one = |own: &Own<'_>| {
        let name = own.name.to_ascii_lowercase();
        let [side, ahead] = own.facts.goes;
        let is_ahead = ahead >= -0.1 && side.abs() <= 0.3 * ahead.abs().max(0.3);
        own.round() && is_ahead && words.iter().any(|word| name.starts_with(word))
    };
    let mut all: Vec<InMix> = known
        .owns()
        .filter(is_one)
        .map(|own| InMix {
            animation: own.key.to_string(),
            at: [goes(&own, &Number::Speed), 0.0],
        })
        .collect();
    // Something to do while it stands.
    if !all.iter().any(|one| one.at[0] < 0.1)
        && let Some(own) = known.owns().find(|own| own.round() && own.goes() < 0.1)
    {
        all.push(InMix {
            animation: own.key.to_string(),
            at: [0.0; 2],
        });
    }
    all.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    all.dedup_by(|a, b| a.at == b.at);
    all.truncate(MOST_IN);
    Mix {
        all,
        ..Mix::default()
    }
}

/// Does what was `asked` in the list of mixes: why it can't be, if it can't.
fn change(
    is: &mut ModelIs,
    motion: &mut Motion,
    known: &Known3,
    asked: Asked,
) -> Result<(), String> {
    let taken = |name: &str| known.all_names().any(|own| own == name);
    match asked {
        Asked::Adds => {
            let name = game::names::free("Moving", taken);
            is.mixes.insert(name.clone(), new_mix(known));
            motion.show_mix(&name);
        }
        Asked::Called(was, name) => {
            if !super::piece_names::usable(&name) {
                return Err(format!(
                    "Game code can't use {name}: use letters and digits, starting with a letter, like Moving2"
                ));
            }
            if taken(&name) {
                return Err(format!("Something else it plays is called {name} already"));
            }
            if let Some(mix) = is.mixes.remove(&was) {
                is.mixes.insert(name.clone(), mix);
                motion.show_mix(&name);
            }
        }
        Asked::Copies(was) => {
            if let Some(mix) = is.mixes.get(&was).cloned() {
                let name = game::names::free(game::names::stem(&was), taken);
                is.mixes.insert(name.clone(), mix);
                motion.show_mix(&name);
            }
        }
        Asked::Deletes(was) => {
            is.mixes.remove(&was);
            motion.tried = None;
        }
    }
    Ok(())
}

/// What each mix a model `was` kept with is called now that it `is` so, for those
/// called something else on the way: `called` says each time one was, in order.
pub(super) fn renamed<'a>(
    called: impl Iterator<Item = (&'a str, &'a str)> + Clone,
    was: &ModelIs,
    is: &ModelIs,
) -> Vec<(String, String)> {
    let gone = was
        .mixes
        .keys()
        .filter(|name| !is.mixes.contains_key(*name));
    gone.filter_map(|name| {
        let mut now = name.as_str();
        for (from, to) in called.clone() {
            if from == now {
                now = to;
            }
        }
        let is_there = now != name && is.mixes.contains_key(now);
        is_there.then(|| (name.clone(), now.to_string()))
    })
    .collect()
}

impl Motion {
    /// Shows the mix called `name`, playing.
    pub(super) fn show_mix(&mut self, name: &str) {
        self.stand();
        self.tried = Some(Tried::new(name));
        self.going = true;
    }

    /// A row for each mix; a click tries it, and another lets the model stand
    /// again. What was asked of one.
    pub(super) fn mix_rows(&mut self, ui: &mut Ui, known: &Known3) -> Option<Asked> {
        let mut asked = None;
        for (name, mix) in &known.is.mixes {
            let is_shown = self.tried.as_ref().is_some_and(|tried| tried.name == *name);
            let is_renamed = self.renames(&renaming(name));
            let quiet = match (&mix.by, &mix.and) {
                _ if is_renamed => "",
                (_, Some(_)) => "by two",
                (Number::Own(own), _) => own,
                _ => "by speed",
            };
            let icon = Some((Icon::Sliders, colour::KIND_SKELETON));
            let words = if is_renamed { "" } else { name };
            let (row, response) = frame::list_row(ui, icon, words, quiet, 0, is_shown);
            if is_renamed && let Some(now) = self.rename_row(ui, row, name) {
                asked = Some(Asked::Called(name.clone(), now));
            }
            if response.double_clicked() {
                self.rename(&renaming(name), name);
            } else if response.clicked() {
                if is_shown {
                    self.tried = None;
                } else {
                    self.show_mix(name);
                }
            }
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Rename", "").clicked() {
                    self.rename(&renaming(name), name);
                    ui.close();
                }
                if widgets::menu_row(ui, "Duplicate", "").clicked() {
                    asked = Some(Asked::Copies(name.clone()));
                    ui.close();
                }
                widgets::menu_line(ui);
                if widgets::menu_row(ui, "Delete", "").clicked() {
                    asked = Some(Asked::Deletes(name.clone()));
                    ui.close();
                }
            });
        }
        asked
    }
}

/// Where a mix's numbers are on its line or its square.
struct Board {
    /// The room for them.
    room: Rect,
    /// The least and the most of each number.
    ends: [[f32; 2]; 2],
    /// By two: up the square too.
    two: bool,
}

impl Board {
    fn of(mix: &Mix, room: Rect) -> Self {
        let ends = [0, 1].map(|n| {
            let all = mix.all.iter().map(|one| one.at[n]);
            let (low, high) = all.fold((0.0f32, 0.0f32), |(l, h), v| (l.min(v), h.max(v)));
            let reach = (high - low).max(1.0);
            if mix.and.is_some() {
                // A square has its middle in the middle.
                let most = high.max(-low).max(0.5) * (1.0 + PAST);
                [-most, most]
            } else {
                let under = if low < 0.0 { reach * PAST } else { 0.0 };
                [low - under, high + reach * PAST]
            }
        });
        Self {
            room,
            ends,
            two: mix.and.is_some(),
        }
    }

    fn spot(&self, at: [f32; 2]) -> Pos2 {
        let share = |n: usize| (at[n] - self.ends[n][0]) / (self.ends[n][1] - self.ends[n][0]);
        let y = if self.two { 1.0 - share(1) } else { 0.5 };
        self.room.min + vec2(share(0) * self.room.width(), y * self.room.height())
    }

    /// The numbers at `spot`, to a twentieth.
    fn at(&self, spot: Pos2) -> [f32; 2] {
        let by = (spot - self.room.min) / self.room.size();
        let shares = [by.x, 1.0 - by.y];
        [0, 1].map(|n| {
            if n == 1 && !self.two {
                return 0.0;
            }
            let [low, high] = self.ends[n];
            let at = low + shares[n].clamp(0.0, 1.0) * (high - low);
            (at * 20.0).round() / 20.0
        })
    }
}

/// What was done on a mix's line or square.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Did {
    /// It's tried at other numbers.
    Tries([f32; 2]),
    /// One of its animations is somewhere else.
    Moves(usize, [f32; 2]),
}

/// Draws the line or the square of `mix` over `room`, tried at `now`: what was
/// done there.
fn board(
    ui: &mut Ui,
    room: Rect,
    mix: &Mix,
    named: &dyn Fn(&str) -> String,
    now: [f32; 2],
) -> Option<Did> {
    let board = Board::of(mix, room);
    let painter = ui.painter().clone();
    let quiet = Stroke::new(size::LINE, colour::STRONG_LINE);
    let whole = ui.interact(
        room.expand(10.0),
        ui.id().with("mix"),
        Sense::click_and_drag(),
    );
    #[cfg(test)]
    crate::ui::test_window::note(&whole, "Mix");
    if board.two {
        painter.rect_filled(room, size::radius::SMALL, colour::FIELD);
        let middle = board.spot([0.0; 2]);
        painter.hline(room.x_range(), middle.y, quiet);
        painter.vline(middle.x, room.y_range(), quiet);
    } else {
        let y = room.center().y;
        painter.hline(room.x_range(), y, Stroke::new(3.0, colour::KIND_MODEL));
        let most = mix.all.iter().map(|one| one.at[0]).fold(0.0, f32::max);
        let last = board.spot([most, 0.0]).x;
        let past = if mix.faster {
            colour::KIND_EFFECT
        } else {
            colour::STRONG_LINE
        };
        painter.hline(last..=room.right(), y, Stroke::new(3.0, past));
        let [low, high] = board.ends[0];
        let step = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 50.0, 100.0, 1_000.0]
            .into_iter()
            .find(|step| (high - low) / step <= 12.0)
            .unwrap_or(FURTHEST);
        let mut n = (low / step).ceil();
        while n * step <= high {
            let at = pos2(board.spot([n * step, 0.0]).x, y + 16.0);
            let words = super::cards3d::short(n * step);
            let (font, ink) = (text::small(), colour::TEXT_META);
            painter.text(at, Align2::CENTER_CENTER, words, font, ink);
            n += 1.0;
        }
    }
    let mut did = None;
    for (n, one) in mix.all.iter().enumerate() {
        let spot = board.spot(one.at);
        painter.circle_filled(spot, DOT, colour::TEXT_PRIMARY);
        let name = named(&one.animation);
        let (at, side) = if board.two {
            (spot + vec2(10.0, 0.0), Align2::LEFT_CENTER)
        } else {
            painter.vline(spot.x, spot.y - 22.0..=spot.y - DOT, quiet);
            (spot - vec2(0.0, 30.0), Align2::CENTER_CENTER)
        };
        let ink = colour::TEXT_BODY;
        painter.text(at, side, &name, text::small(), ink);
        let hold = Rect::from_center_size(spot, vec2(16.0, 16.0));
        let response = ui
            .interact(hold, ui.id().with(("in mix", n)), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(format!("{name}: drag it to its number"));
        #[cfg(test)]
        crate::ui::test_window::note(&response, &format!("{name} in the mix"));
        if response.dragged()
            && let Some(to) = response.interact_pointer_pos()
        {
            did = Some(Did::Moves(n, board.at(to)));
        }
    }
    if whole.is_pointer_button_down_on()
        && let Some(to) = whole.interact_pointer_pos()
    {
        did = Some(Did::Tries(board.at(to)));
    }
    let spot = board.spot(now).clamp(room.min, room.max);
    painter.circle_filled(spot, TRIED + 2.0, colour::SELECT_ROW);
    painter.circle_filled(spot, TRIED, colour::ACCENT);
    did
}

/// A bar of how much is seen of each, over `room`, and in words.
fn seen_bar(ui: &Ui, room: Rect, seen: &[(String, f32)]) {
    let bar = Rect::from_min_size(room.min, vec2(room.width(), 10.0));
    let mut left = bar.left();
    for ((_, share), ink) in seen.iter().zip(INKS.iter().cycle()) {
        let right = left + share * bar.width();
        let part = Rect::from_x_y_ranges(left..=right, bar.y_range());
        ui.painter().rect_filled(part, 1.0, *ink);
        left = right;
    }
    let words: Vec<String> = seen
        .iter()
        .map(|(name, share)| format!("{name} {:.0}%", share * 100.0))
        .collect();
    let under = Rect::from_min_max(pos2(room.left(), bar.bottom() + 4.0), room.max);
    let (font, ink) = (text::small(), colour::TEXT_META);
    let words = words.join(" · ");
    widgets::words_cut(ui, under, Align2::LEFT_TOP, &words, font, ink);
}

impl Editor {
    /// Does what was `asked` in the list of mixes of the model in front: one
    /// step.
    pub(super) fn change_mixes(&mut self, known: &Known3, asked: Asked) {
        let page = &mut self.model_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        let was = open.file.clone();
        let called = match &asked {
            Asked::Called(was, now) => open.id.map(|id| (id, was.clone(), now.clone())),
            _ => None,
        };
        let done = change(&mut open.file, &mut page.motion, known, asked);
        page.mixes_called.extend(called.filter(|_| done.is_ok()));
        if open.file != was {
            open.steps.note(was);
            open.unsaved = true;
        }
        if let Err(why) = done {
            self.message = Some(why);
        }
        self.see_model();
    }

    /// The mix that's tried on the model's page, at `area`'s foot. What of `area`
    /// is over it.
    pub(super) fn mix_foot(&mut self, ui: &mut Ui, area: Rect, known: &Known3) -> Rect {
        let page = &mut self.model_page;
        let (Some(open), Some(tried)) = (page.files.front_mut(), &mut page.motion.tried) else {
            return area;
        };
        let before = open.file.clone();
        let Some(mix) = open.file.mixes.get_mut(&tried.name) else {
            page.motion.tried = None;
            return area;
        };
        let (above, foot) = area.split_top_bottom_at_y(area.bottom() - HIGH);
        ui.painter().rect_filled(foot, 0.0, colour::PANEL);
        let bar = Rect::from_min_max(foot.min, pos2(foot.right(), foot.top() + BAR));
        let room = bar.shrink2(vec2(size::GAP, 0.5 * (BAR - size::FIELD_H)));
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(room)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let (icon, name) = if page.motion.going {
            (Icon::Pause, "Pause the mix")
        } else {
            (Icon::Play, "Play the mix")
        };
        if fields::icon_button(&mut at, icon, name).clicked() {
            page.motion.going = !page.motion.going;
        }
        let mut two = mix.and.is_some();
        at.allocate_ui(vec2(190.0, size::FIELD_H), |ui| {
            let ways = [(false, "By one number"), (true, "By two")];
            if widgets::segmented(ui, "Mixed", &mut two, &ways) {
                if two {
                    (mix.by, mix.and) = (Number::Side, Some(Number::Ahead));
                } else {
                    (mix.by, mix.and) = (Number::Speed, None);
                }
                tried.now = [0.0; 2];
                put_where_they_go(known, mix);
            }
        });
        at.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (tip, ink) = ("Drag the blue one to try it.", colour::TEXT_META);
            widgets::shortened(ui, tip, text::small(), ink);
        });
        let under = Rect::from_min_max(pos2(foot.left(), bar.bottom()), foot.max);
        let under = under.shrink2(vec2(CLEAR, size::GAP));
        let named = |key: &str| {
            let own = known.kept_by(key);
            own.map_or(format!("{key} is gone"), |own| own.name.to_string())
        };
        let (room, beside) = if mix.and.is_some() {
            let side = under.height();
            let square = Rect::from_min_size(under.min, vec2(1.5 * side, side));
            let beside = pos2(square.right() + CLEAR, under.top() + 0.3 * side);
            (square, Rect::from_min_max(beside, under.max))
        } else {
            let line = Rect::from_min_size(under.min, vec2(under.width(), 0.72 * under.height()));
            let beside = pos2(under.left(), line.bottom());
            (line, Rect::from_min_max(beside, under.max))
        };
        match board(ui, room, mix, &named, tried.now) {
            Some(Did::Tries(now)) => tried.now = now,
            Some(Did::Moves(n, at)) => {
                mix.all[n].at = at;
                tried.now = at;
            }
            None => {}
        }
        if mix.all.is_empty() {
            let words = "Nothing's in it yet: add animations in Properties.";
            let (font, ink) = (text::row(), colour::TEXT_META);
            widgets::words(ui, beside, Align2::LEFT_TOP, words, font, ink);
        }
        let at: Vec<[f32; 2]> = mix.all.iter().map(|one| one.at).collect();
        let shares = shares(&at, tried.now);
        let seen = mix.all.iter().zip(shares);
        let seen: Vec<(String, f32)> = seen
            .filter(|(_, share)| *share > 0.004)
            .map(|(one, share)| (named(&one.animation), share))
            .collect();
        seen_bar(ui, beside, &seen);
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
        above
    }

    /// The fields of the game's own components that are numbers or switches,
    /// `Hero.aims`, each with whether it's a switch.
    pub(super) fn own_fields(&self) -> Vec<(String, bool)> {
        let checked = self.code.last.as_ref();
        let modules = checked.into_iter().flat_map(|checked| &checked.modules);
        modules
            .flat_map(|module| {
                let fields = module.fields.iter();
                let fields =
                    fields.filter(|f| matches!(f.ty, Type::Int | Type::Float | Type::Bool));
                fields.map(|f| (format!("{}.{}", module.name, f.name), f.ty == Type::Bool))
            })
            .collect()
    }

    /// The right column on a model's page while a mix of it is shown.
    pub(super) fn mix_properties(&mut self, ui: &mut Ui, area: Rect, known: &Known3) {
        let fields = self.own_fields();
        let numbers: Vec<String> = fields.into_iter().map(|(name, _)| name).collect();
        let page = &mut self.model_page;
        let (Some(open), Some(tried)) = (page.files.front_mut(), page.motion.tried.clone()) else {
            return;
        };
        let before = open.file.clone();
        let Some(mix) = open.file.mixes.get_mut(&tried.name) else {
            return;
        };
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::CARD_GAP)));
        let called = egui::ScrollArea::vertical()
            .id_salt("mix settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                mix_cards(ui, mix, &tried.name, known, &numbers)
            })
            .inner;
        if !ui.ctx().text_edit_focused() {
            open.file.tidy();
        }
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
        if let Some(name) = called {
            self.change_mixes(known, Asked::Called(tried.name, name));
        }
    }
}

/// How wide the box of an animation's number is.
const NUMBER_W: f32 = 56.0;
/// Room round what's under the stage.
const CLEAR: f32 = 24.0;

/// The cards of `mix`, called `name`: another name for it, if one's typed.
fn mix_cards(
    ui: &mut Ui,
    mix: &mut Mix,
    name: &str,
    known: &Known3,
    numbers: &[String],
) -> Option<String> {
    let mut called = None;
    fields::card(ui, "Mix", |ui| {
        called = super::model_animation::kept_name_row(ui, name, name);
        let two = mix.and.is_some();
        let first = if two { "Across" } else { "By" };
        let mut changed = number_row(ui, first, &mut mix.by, numbers);
        if let Some(and) = &mut mix.and {
            changed |= number_row(ui, "Up", and, numbers);
        }
        if changed {
            put_where_they_go(known, mix);
        }
        let is_own = mix.numbers().any(|number| matches!(number, Number::Own(_)));
        let tip = if is_own {
            "Code sets it, as any of its fields. It's looked for on the model's entity, then on what that's on."
        } else {
            "Its character or its body says it by itself."
        };
        fields::tip_line(ui, tip);
        super::model_animation::code_line(ui, &format!("entity.animation: Animation.{name};"));
    });
    ui.add_space(size::CARD_GAP);
    fields::card(ui, "Animations in it", |ui| {
        let choices: Vec<(String, String)> = known
            .owns()
            .map(|own| (own.key.to_string(), own.name.to_string()))
            .collect();
        let mut gone = None;
        for n in 0..mix.all.len() {
            let count = 1 + usize::from(mix.and.is_some());
            let one = &mut mix.all[n];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP;
                let taken = count as f32 * (NUMBER_W + size::GAP) + size::ICON_BUTTON + size::GAP;
                let mut words: Vec<&str> = choices.iter().map(|(_, name)| name.as_str()).collect();
                let there = choices.iter().position(|(key, _)| *key == one.animation);
                if there.is_none() {
                    words.push("One that's gone");
                }
                let mut chosen = there.unwrap_or(choices.len());
                let wide = ui.available_width() - taken;
                let label = format!("Animation {}", n + 1);
                if fields::dropdown(ui, &label, &mut chosen, &words, wide)
                    && let Some((key, _)) = choices.get(chosen)
                {
                    one.animation.clone_from(key);
                }
                for at in one.at.iter_mut().take(count) {
                    let number = Typed {
                        range: -f64::from(FURTHEST)..=f64::from(FURTHEST),
                        speed: 0.02,
                        ..Typed::default()
                    };
                    fields::number_box(ui, "Its number", at, &number, NUMBER_W);
                }
                let name = format!("Take animation {} out", n + 1);
                if fields::icon_button(ui, Icon::Close, &name).clicked() {
                    gone = Some(n);
                }
            });
        }
        if let Some(n) = gone {
            mix.all.remove(n);
        }
        if mix.all.len() < MOST_IN && widgets::dashed_button(ui, "Another animation").clicked() {
            let is_in = |own: &Own<'_>| mix.all.iter().any(|one| one.animation == own.key);
            if let Some(own) = known.owns().find(|own| !is_in(own)).or(known.owns().next()) {
                let and = mix.and.as_ref().map_or(0.0, |number| goes(&own, number));
                mix.all.push(InMix {
                    animation: own.key.to_string(),
                    at: [goes(&own, &mix.by), and],
                });
            }
        }
        let tip = "Each is all that's seen at its own number. A new one goes where its feet say.";
        fields::tip_line(ui, tip);
    });
    ui.add_space(size::CARD_GAP);
    fields::card(ui, "Together", |ui| {
        fields::checkbox_row(ui, "In step", &mut mix.in_step);
        let tip = "The left foot of one comes down with the left foot of the other.";
        fields::tip_line(ui, tip);
        fields::checkbox_row(ui, "Faster past the last", &mut mix.faster);
        fields::tip_line(ui, "So its feet don't slide there either.");
    });
    called
}

/// A row that chooses what a mix goes by: whether another was chosen.
fn number_row(ui: &mut Ui, label: &str, number: &mut Number, own: &[String]) -> bool {
    let mut words: Vec<String> = [
        "How fast it goes",
        "How fast ahead",
        "How fast sideways",
        "How fast up",
    ]
    .map(String::from)
    .to_vec();
    let made = [Number::Speed, Number::Ahead, Number::Side, Number::Up];
    words.extend(own.iter().cloned());
    let there = match &*number {
        Number::Own(name) => own
            .iter()
            .position(|own| own == name)
            .map(|n| n + made.len()),
        number => made.iter().position(|own| own == number),
    };
    if let (Number::Own(name), None) = (&*number, there) {
        words.push(format!("{name}, which is gone"));
    }
    let was = there.unwrap_or(words.len() - 1);
    let mut chosen = was;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    fields::row(ui, label, |ui| {
        fields::dropdown(ui, label, &mut chosen, &words, f32::INFINITY);
    });
    if chosen == was {
        return false;
    }
    *number = match made.get(chosen) {
        Some(number) => number.clone(),
        None => own
            .get(chosen - made.len())
            .map_or(Number::Speed, |name| Number::Own(name.clone())),
    };
    true
}

#[cfg(test)]
#[path = "model_mix_tests.rs"]
mod tests;
