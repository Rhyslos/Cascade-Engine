//! A model's limbs on its page, as the drawing the project lead approved
//! (`docs/design/limbs/`): what it goes limp in, listed and drawn over it, how far
//! each bends, dragged by its points, and letting it all fall.

use super::Editor;
use super::model_motion::BAR;
use super::stage3d::Sight;
use crate::ui::fields::{self, Number};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, vec2};
use game::in3d::{Is3, Known3, Place3, Turn3, V3, along, cross, dot, length};
use game::limbs3::{Bends, LimbIs, LimpIs, MOST_BENT, Part3};
use game::model_is::ModelIs;
use game::trying3::Trying3;
use models::Rows;

/// How many pieces a round is drawn in.
const PIECES: usize = 32;
/// How wide the spot a point's dragged by is.
const HOLD: f32 = 18.0;
/// How quickly what's looked at follows it as it falls, a second.
const FOLLOWS: f32 = 6.0;
/// How far out a limb's points are drawn, for how long it is.
const OUT: f32 = 1.15;
/// How a limb that was found to bend not that way does at first, in degrees.
const LEANS: f32 = 45.0;
const TWISTS: f32 = 20.0;
const FOLDS: [f32; 2] = [0.0, 120.0];

/// Something of a limb to take hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grip {
    /// On the edge of how far it leans, so far round.
    Edge(f32),
    /// The middle of that.
    Middle,
    /// How far it folds: back, or on.
    Fold(usize),
}

/// How a limb bends, to choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Any,
    Folds,
    Not,
}

/// It let fall, being so.
struct Fall {
    tried: Trying3,
    limp: LimpIs,
    /// A limb of it is held by the mouse.
    held: bool,
    /// How far from where it stood it's looked at.
    seen: [f32; 2],
}

/// The limbs of the model in front, as its page shows them.
#[derive(Default)]
pub(super) struct Limbs {
    /// They're shown.
    pub(super) shown: bool,
    /// The bone of the one picked.
    picked: Option<usize>,
    /// What the picked one's told, the one on its other side isn't.
    apart: bool,
    fall: Option<Fall>,
}

/// What a limb is now: as `is` says, or as it was found.
fn now(is: &LimpIs, name: &str, part: &Part3) -> (Bends, f32, f32) {
    let said = is.limbs.get(name);
    let bends = said.and_then(|limb| limb.bends).unwrap_or(part.bends);
    let thick = said.and_then(|limb| limb.thick);
    let long = said.and_then(|limb| limb.long);
    (
        bends,
        thick.unwrap_or(part.size[0].max(part.size[2])),
        long.unwrap_or(part.size[1]),
    )
}

/// How it bends, in a word or two.
fn in_words(bends: Bends) -> String {
    match bends {
        Bends::Any { leans, .. } => format!("leans {leans:.0}°"),
        Bends::Folds(_) => "folds".to_string(),
        Bends::Not => "doesn't bend".to_string(),
    }
}

/// `bends` changed to go `way`, as it was `found` if that goes so, `up` being the
/// way the limb's made.
fn turned_to(way: Way, found: Bends, up: V3) -> Bends {
    match (way, found) {
        (Way::Any, Bends::Any { .. }) | (Way::Folds, Bends::Folds(_)) => found,
        (Way::Any, _) => Bends::Any {
            leans: LEANS,
            twists: TWISTS,
            about: up,
        },
        (Way::Folds, _) => Bends::Folds(FOLDS),
        (Way::Not, _) => Bends::Not,
    }
}

/// Where a limb is that `bends` so, standing as `rest`, and how far out its points
/// are.
struct Reach {
    rest: Place3,
    bends: Bends,
    out: f32,
}

impl Reach {
    fn of(rest: &Place3, bends: Bends, long: f32) -> Self {
        let (rest, out) = (*rest, long * OUT);
        Self { rest, bends, out }
    }

    /// Two ways across `about`, each a quarter turn from the other.
    fn across(&self, about: V3) -> [V3; 2] {
        let [right, _, ahead] = self.rest.turn.0;
        let flat = |way: V3| along(way, about, -dot(way, about));
        let first = [flat(right), flat(ahead)];
        let first = first.into_iter().find(|way| length(*way) > 0.3);
        let first = first.unwrap_or([1.0, 0.0, 0.0]);
        let first = first.map(|v| v / length(first).max(1.0e-6));
        [first, cross(about, first)]
    }

    /// Where the edge of how far it leans is, `round` of the way round it.
    fn edge(&self, about: V3, leans: f32, round: f32) -> V3 {
        let [a, b] = self.across(about);
        let (sin, cos) = leans.to_radians().sin_cos();
        let (up, side) = (round * std::f32::consts::TAU).sin_cos();
        let way = along(about.map(|v| v * cos), a, sin * side);
        along(self.rest.at, along(way, b, sin * up), self.out)
    }

    /// Where its end is, folded by so many `degrees`.
    fn folded(&self, degrees: f32) -> V3 {
        let [_, up, on] = self.rest.turn.0;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let way = along(up.map(|v| v * cos), on, sin);
        along(self.rest.at, way, self.out)
    }

    /// Everything of it to take hold of, and where.
    fn grips(&self) -> Vec<(Grip, V3)> {
        match self.bends {
            Bends::Any { leans, about, .. } => {
                let edges = [0.0, 0.25, 0.5, 0.75].map(Grip::Edge);
                let mut all: Vec<(Grip, V3)> = Vec::new();
                for grip in edges {
                    if let Grip::Edge(round) = grip {
                        all.push((grip, self.edge(about, leans, round)));
                    }
                }
                all.push((Grip::Middle, along(self.rest.at, about, 0.8 * self.out)));
                all
            }
            Bends::Folds(ends) => {
                let ends = ends.into_iter().enumerate();
                ends.map(|(n, end)| (Grip::Fold(n), self.folded(end)))
                    .collect()
            }
            Bends::Not => Vec::new(),
        }
    }

    /// How it bends with `grip` dragged to `to`.
    fn dragged(&self, grip: Grip, to: V3) -> Bends {
        let off = along(to, self.rest.at, -1.0);
        let far = length(off);
        if far < 1.0e-6 {
            return self.bends;
        }
        let way = off.map(|v| v / far);
        let mut bends = self.bends;
        match (&mut bends, grip) {
            (Bends::Any { leans, about, .. }, Grip::Edge(_)) => {
                let far = dot(way, *about).clamp(-1.0, 1.0).acos().to_degrees();
                *leans = far.round().clamp(0.0, MOST_BENT);
            }
            (Bends::Any { about, .. }, Grip::Middle) => *about = way,
            (Bends::Folds(ends), Grip::Fold(n)) => {
                let [_, up, on] = self.rest.turn.0;
                let far = dot(way, on).atan2(dot(way, up)).to_degrees().round();
                ends[n] = if n == 0 {
                    far.clamp(-MOST_BENT, 0.0)
                } else {
                    // Past straight back it's as far as it goes, not all the way
                    // round.
                    let far = if far < -90.0 { MOST_BENT } else { far };
                    far.clamp(0.0, MOST_BENT)
                };
            }
            _ => {}
        }
        bends
    }

    /// The lines it's drawn in: round its edge, and out to its points.
    fn lines(&self) -> Vec<Vec<V3>> {
        let steps = |n: usize| n as f32 / PIECES as f32;
        let mut lines = Vec::new();
        match self.bends {
            Bends::Any { leans, about, .. } => {
                let edge = (0..=PIECES).map(|n| self.edge(about, leans, steps(n)));
                lines.push(edge.collect());
            }
            Bends::Folds([back, on]) => {
                let arc = (0..=PIECES).map(|n| self.folded(back + (on - back) * steps(n)));
                lines.push(arc.collect());
            }
            Bends::Not => {}
        }
        let is_out = |(grip, _): &(Grip, V3)| *grip != Grip::Middle;
        let ends = self.grips().into_iter().filter(is_out);
        lines.extend(ends.map(|(_, at)| vec![self.rest.at, at]));
        lines
    }
}

/// The lines what's solid of `part` is drawn in, standing at `place`.
fn solid_lines(part: &Part3, place: &Place3) -> Vec<Vec<V3>> {
    let [wide, high, deep] = part.size;
    let [x, y, z] = part.at;
    let point = |[a, b, c]: V3| place.point([x + a, y + b, z + c]);
    let (a, c) = (wide / 2.0, deep / 2.0);
    if part.is == Is3::Box {
        let corners = [[-a, -c], [a, -c], [a, c], [-a, c], [-a, -c]];
        let ring = |b: f32| corners.map(|[a, c]| point([a, b, c])).to_vec();
        let up = |[a, c]: [f32; 2]| vec![point([a, 0.0, c]), point([a, high, c])];
        let mut lines = vec![ring(0.0), ring(high)];
        lines.extend(corners[..4].iter().map(|at| up(*at)));
        return lines;
    }
    let round = a.min(c).min(high / 2.0);
    let turn = |n: usize| (n as f32 / PIECES as f32 * std::f32::consts::TAU).sin_cos();
    let ring = |b: f32| {
        let all = (0..=PIECES).map(turn);
        all.map(|(sin, cos)| point([a * cos, b, c * sin])).collect()
    };
    // Up one side, over its round end, and down the other.
    let over = |side: V3| {
        let all = (0..=PIECES).map(|n| {
            let (sin, cos) = turn(n);
            let middle = if sin >= 0.0 { high - round } else { round };
            point([side[0] * cos, middle + round * sin, side[2] * cos])
        });
        let mut all: Vec<V3> = all.collect();
        all.push(all[0]);
        all
    };
    vec![
        ring(round),
        ring(high - round),
        over([a, 0.0, 0.0]),
        over([0.0, 0.0, c]),
    ]
}

/// The outline round all of `points`, in turn.
fn round_all(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut outline: Vec<Pos2> = Vec::new();
    for back in [false, true] {
        let least = outline.len().max(1);
        let mut add = |at: Pos2| {
            while outline.len() > least {
                let [a, b] = [outline[outline.len() - 2], outline[outline.len() - 1]];
                let turn = (b - a).x * (at - a).y - (b - a).y * (at - a).x;
                if turn > 0.0 {
                    break;
                }
                outline.pop();
            }
            outline.push(at);
        };
        if back {
            points.iter().rev().skip(1).for_each(|at| add(*at));
        } else {
            points.iter().for_each(|at| add(*at));
        }
    }
    outline.pop();
    outline
}

/// Whether `at` is inside the outline `round`, whose corners go one way round.
fn is_inside(round: &[Pos2], at: Pos2) -> bool {
    let next = round.iter().cycle().skip(1);
    let mut turns = round.iter().zip(next).map(|(a, b)| {
        let turn = (*b - *a).x * (at - *a).y - (*b - *a).y * (at - *a).x;
        turn >= 0.0
    });
    let first = turns.next();
    round.len() > 2 && turns.all(|turn| Some(turn) == first)
}

/// Draws `lines` in `ink`, filled with `fill`: the outline round them all.
fn draw(
    painter: &egui::Painter,
    sight: &Sight,
    lines: &[Vec<V3>],
    (ink, fill): (Color32, Color32),
) -> Vec<Pos2> {
    let mut all = Vec::new();
    for line in lines {
        let line: Vec<Pos2> = line.iter().filter_map(|at| sight.spot(*at)).collect();
        all.extend(&line);
        painter.add(Shape::line(line, Stroke::new(1.0, ink)));
    }
    let round = round_all(all);
    if round.len() > 2 {
        let filled = Shape::convex_polygon(round.clone(), fill, Stroke::NONE);
        painter.add(filled);
    }
    round
}

impl Limbs {
    /// Whether it's let fall, and not stood up again.
    pub(super) fn falls(&self) -> bool {
        self.fall.is_some()
    }

    /// Whether a limb of it is held by the mouse.
    pub(super) fn holds(&self) -> bool {
        self.fall.as_ref().is_some_and(|fall| fall.held)
    }

    /// Nothing of them picked, and it stands.
    pub(super) fn put_away(&mut self) {
        *self = Self::default();
    }

    /// Picks the limb of the bone `picked`, or none.
    fn pick(&mut self, known: &Known3, picked: Option<usize>) {
        self.picked = picked;
        let parts = known.parts();
        let at = parts.iter().position(|part| Some(part.bone) == picked);
        let other = at.and_then(|n| known.other_side(n));
        let said = |n: usize| {
            let limbs = &known.is.limp.limbs;
            limbs.get(name(known, &parts[n])).cloned()
        };
        // Two that are different already stay so.
        self.apart = at.zip(other).is_some_and(|(n, other)| {
            said(n).unwrap_or_default().mirrored() != said(other).unwrap_or_default()
        });
    }

    /// The picked one: which, of `known`'s parts.
    fn at(&self, known: &Known3) -> Option<usize> {
        let bone = self.picked?;
        known.parts().iter().position(|part| part.bone == bone)
    }

    /// The name of the bone of the one picked.
    pub(super) fn picked_name<'a>(&self, known: &'a Known3) -> Option<&'a str> {
        Some(name(known, &known.parts()[self.at(known)?]))
    }

    /// How its bones stand as it falls, and where it is, `seconds` on.
    pub(super) fn go_on(&mut self, known: &Known3, seconds: f32) -> Option<Vec<Rows>> {
        let is_same = |fall: &Fall| fall.limp == known.is.limp;
        self.fall = self.fall.take().filter(is_same);
        let fall = self.fall.as_mut()?;
        fall.tried.go_on(seconds, None);
        let (pose, place) = fall.tried.stands();
        let skeleton = &known.moves.as_deref()?.skeleton;
        let places = skeleton.places(&pose?).into_iter();
        let places: Vec<Rows> = places.map(|own| models::after(&place, &own)).collect();
        // Not while a limb's pulled, or the mouse would run ahead of itself.
        if let Some(first) = known.parts().first().filter(|_| !fall.held) {
            let from = first.rest.at;
            let by = (seconds * FOLLOWS).min(1.0);
            for (seen, way) in fall.seen.iter_mut().zip([0, 2]) {
                *seen += (places[first.bone][way][3] - from[way] - *seen) * by;
            }
        }
        Some(places)
    }

    /// How far from where it stood it's looked at, to its right and ahead.
    pub(super) fn seen(&self) -> [f32; 2] {
        self.fall.as_ref().map_or([0.0; 2], |fall| fall.seen)
    }

    /// Whether what the picked one has points for is folding: none for one with no
    /// points to drag.
    pub(super) fn folds(&self, known: &Known3) -> Option<bool> {
        let part = &known.parts()[self.at(known)?];
        let has = self.fall.is_none() && part.on.is_some() && part.bends != Bends::Not;
        has.then_some(matches!(part.bends, Bends::Folds(_)))
    }

    /// Whether it's still moving.
    pub(super) fn is_moving(&self) -> bool {
        self.fall.as_ref().is_some_and(|fall| !fall.tried.rests())
    }

    /// The mouse on the stage while it lies there: takes hold of a limb, and pulls
    /// it.
    pub(super) fn pull(&mut self, ui: &Ui, response: &egui::Response, sight: &Sight) {
        let Some(fall) = &mut self.fall else {
            return;
        };
        let (at, pressed, down) = ui.input(|i| {
            let pointer = &i.pointer;
            let down = pointer.primary_down();
            (pointer.latest_pos(), pointer.primary_pressed(), down)
        });
        if !down {
            if std::mem::take(&mut fall.held) {
                fall.tried.let_go();
            }
            return;
        }
        let Some(at) = at else {
            return;
        };
        if pressed && response.is_pointer_button_down_on() {
            let (from, way) = sight.line(at);
            fall.held = fall.tried.hold(from, way);
        }
        if fall.held {
            if let Some(held) = fall.tried.held() {
                fall.tried.pull(sight.dragged(held, at));
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }

    /// A row for each limb, on the one it's on; a click picks it. What was asked of
    /// one: to be as it's found, or to go with what it's on.
    pub(super) fn rows(&mut self, ui: &mut Ui, known: &Known3) -> Option<(String, bool)> {
        let parts = known.parts();
        let mut asked = None;
        let mut depths: Vec<usize> = Vec::with_capacity(parts.len());
        for part in parts {
            let depth = part.on.map_or(0, |on| depths[on] + 1);
            depths.push(depth);
            let name = name(known, part);
            let (bends, ..) = now(&known.is.limp, name, part);
            let quiet = match part.on {
                None => "the first".to_string(),
                Some(_) => in_words(bends),
            };
            let icon = Some((Icon::Cube, colour::COLLIDER));
            let is_picked = self.picked == Some(part.bone);
            let (_, response) = frame::list_row(ui, icon, name, &quiet, depth, is_picked);
            if response.clicked() {
                self.pick(known, (!is_picked).then_some(part.bone));
            }
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                let is_told = known.is.limp.limbs.contains_key(name);
                let found = |ui: &mut Ui| widgets::menu_row(ui, "As it's found", "");
                if ui.add_enabled_ui(is_told, found).inner.clicked() {
                    asked = Some((name.to_string(), true));
                    ui.close();
                }
                let on = |ui: &mut Ui| widgets::menu_row(ui, "Goes with what it's on", "");
                if ui.add_enabled_ui(part.on.is_some(), on).inner.clicked() {
                    asked = Some((name.to_string(), false));
                    ui.close();
                }
            });
        }
        let words = if parts.is_empty() {
            "Its bones are too short to go limp."
        } else {
            "Found by itself, from its skin and its bones' names. A bone that isn't here goes with the limb it's on: to have it go by itself, pick it under Bones."
        };
        egui::Frame::new()
            .inner_margin(egui::Margin::same(size::GAP as i8))
            .show(ui, |ui| fields::tip_line_in(ui, words, colour::TEXT_META));
        asked
    }

    /// Draws what's solid of each limb, whose bones are at `places`, and how far the
    /// picked one bends: the limb under the mouse, and what's dragged of the picked
    /// one's bending.
    fn draw(
        &self,
        ui: &Ui,
        (painter, sight): (&egui::Painter, &Sight),
        (known, is): (&Known3, &LimpIs),
        places: &[Rows],
    ) -> (Option<usize>, Option<Bends>) {
        let Some(moves) = known.moves.as_deref() else {
            return (None, None);
        };
        let still = Place3 {
            at: [0.0; 3],
            turn: Turn3::NONE,
            size: 1.0,
        };
        let mouse = ui.input(|i| i.pointer.latest_pos());
        let mut under: Option<(f32, usize)> = None;
        for part in known.parts() {
            let place = game::limp3::stands(moves, part, places, &still);
            let is_picked = self.picked == Some(part.bone);
            let ink = if is_picked {
                colour::ACCENT
            } else {
                colour::COLLIDER
            };
            let fill = ink.gamma_multiply(if is_picked { 0.25 } else { 0.1 });
            let inks = (ink.gamma_multiply(0.55), fill);
            let round = draw(painter, sight, &solid_lines(part, &place), inks);
            if let Some(mouse) = mouse.filter(|at| is_inside(&round, *at)) {
                let (from, way) = sight.line(mouse);
                let middle = along(part.at, [0.0, part.size[1], 0.0], 0.5);
                let far = dot(along(place.point(middle), from, -1.0), way);
                if under.is_none_or(|(nearest, _)| far < nearest) {
                    under = Some((far, part.bone));
                }
            }
        }
        let under = under.map(|(_, bone)| bone);
        let picked = self.at(known).map(|n| &known.parts()[n]);
        let Some(part) = picked.filter(|part| part.on.is_some() && self.fall.is_none()) else {
            return (under, None);
        };
        let (bends, _, long) = now(is, name(known, part), part);
        let place = game::limp3::stands(moves, part, places, &still);
        let reach = Reach::of(&place, bends, long);
        let inks = (
            colour::ACCENT.gamma_multiply(0.8),
            colour::ACCENT.gamma_multiply(0.12),
        );
        draw(painter, sight, &reach.lines(), inks);
        let mut dragged = None;
        for (n, (grip, at)) in reach.grips().into_iter().enumerate() {
            let Some(spot) = sight.spot(at) else {
                continue;
            };
            let (ink, wide) = if grip == Grip::Middle {
                if let Some(joint) = sight.spot(place.at) {
                    painter.line_segment([joint, spot], Stroke::new(1.0, colour::JOINT));
                }
                (colour::JOINT, 6.0)
            } else {
                (colour::TEXT_PRIMARY, 5.0)
            };
            painter.circle_filled(spot, wide, ink);
            let hold = Rect::from_center_size(spot, vec2(HOLD, HOLD));
            let says = match grip {
                Grip::Edge(_) => "Drag to how far it leans",
                Grip::Middle => "Drag to turn all of it",
                Grip::Fold(0) => "Drag to how far it folds back",
                Grip::Fold(_) => "Drag to how far it folds",
            };
            let response = ui
                .interact(hold, ui.id().with(("limb's point", n)), Sense::drag())
                .on_hover_cursor(egui::CursorIcon::Move)
                .on_hover_text(says);
            #[cfg(test)]
            crate::ui::test_window::note(&response, says);
            if response.dragged()
                && let Some(mouse) = response.interact_pointer_pos()
            {
                dragged = Some(reach.dragged(grip, sight.dragged(at, mouse)));
            }
        }
        (under, dragged)
    }
}

/// The name of the bone `part` is called by.
fn name<'a>(known: &'a Known3, part: &Part3) -> &'a str {
    let bones = known
        .moves
        .as_deref()
        .map(|moves| &moves.skeleton.bones[..]);
    bones.map_or("", |bones| bones[part.bone].name.as_str())
}

/// Has the limb called `name` be `limb`, and its `other` one the same the other
/// way round.
fn tell(is: &mut ModelIs, name: &str, limb: &LimbIs, other: Option<&str>) {
    let limbs = &mut is.limp.limbs;
    if let Some(other) = other {
        limbs.insert(other.to_string(), limb.mirrored());
    }
    limbs.insert(name.to_string(), limb.clone());
    is.limp.tidy();
}

impl Editor {
    /// Draws the limbs of the model in front over its stage, and has the picked one
    /// bend as its points are dragged: the limb under the mouse.
    pub(super) fn limbs_over(
        &mut self,
        ui: &Ui,
        (painter, sight): (&egui::Painter, &Sight),
        known: &Known3,
        places: &[Rows],
    ) -> Option<usize> {
        let page = &mut self.model_page;
        let open = page.files.front_mut()?;
        let over = (painter, sight);
        let limbs = &page.limbs;
        let (under, dragged) = limbs.draw(ui, over, (known, &open.file.limp), places);
        let before = open.file.clone();
        if let Some((bends, n)) = dragged.zip(limbs.at(known)) {
            let part = &known.parts()[n];
            let name = name(known, part);
            let other = known.other_side(n).filter(|_| !limbs.apart);
            let other = other.map(|n| self::name(known, &known.parts()[n]));
            let mut limb = open.file.limp.limbs.get(name).cloned().unwrap_or_default();
            limb.bends = Some(bends);
            tell(&mut open.file, name, &limb, other);
        }
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
        under
    }

    /// Picks the limb of the bone `bone` of the model in front, or lets go of it.
    pub(super) fn pick_limb(&mut self, known: &Known3, bone: Option<usize>) {
        let limbs = &mut self.model_page.limbs;
        let bone = bone.filter(|bone| limbs.picked != Some(*bone));
        limbs.pick(known, bone);
    }

    /// Has the limb called `name` of the model in front be as it's `found`, or go
    /// with what it's on: one step.
    pub(super) fn change_limb(&mut self, name: &str, found: bool) {
        let Some(open) = self.model_page.files.front_mut() else {
            return;
        };
        let was = open.file.clone();
        let limbs = &mut open.file.limp.limbs;
        if found {
            limbs.remove(name);
        } else {
            let own = LimbIs {
                own: Some(false),
                ..LimbIs::default()
            };
            limbs.insert(name.to_string(), own);
        }
        if open.file != was {
            open.steps.note(was);
            open.unsaved = true;
        }
        self.see_model();
    }

    /// The bar under the stage while limbs are shown, at the foot of `area`: what's
    /// left above it.
    pub(super) fn limbs_foot(&mut self, ui: &mut Ui, area: Rect, floor: f32) -> Rect {
        let (above, foot) = area.split_top_bottom_at_y(area.bottom() - BAR);
        ui.painter().rect_filled(foot, 0.0, colour::PANEL);
        let room = foot.shrink2(vec2(size::GAP, 0.5 * (BAR - size::PAGE_BUTTON_H)));
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(room)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let falls = widgets::primary(&mut at, "Let it fall").clicked();
        let is_down = self.model_page.limbs.falls();
        let stands = |ui: &mut Ui| widgets::plain(ui, "Stand it up");
        if at.add_enabled_ui(is_down, stands).inner.clicked() {
            self.model_page.limbs.fall = None;
        }
        at.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let words = "Then pull a limb with the mouse, to see how it hangs";
            widgets::shortened(ui, words, text::small(), colour::TEXT_META);
        });
        if falls && let Some(id) = self.model_page.seen() {
            let mut tried = Trying3::new(self.models.shells(), id.as_str(), floor);
            let known = self.models.known3(id);
            match tried.fall() {
                Ok(()) => {
                    self.model_page.limbs.fall = known.map(|known| Fall {
                        tried,
                        limp: known.is.limp.clone(),
                        held: false,
                        seen: [0.0; 2],
                    });
                }
                Err(why) => self.message = Some(why),
            }
        }
        above
    }

    /// The right column on a model's page while its limbs are shown.
    pub(super) fn limb_properties(&mut self, ui: &mut Ui, area: Rect, known: &Known3) {
        let page = &mut self.model_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        let before = open.file.clone();
        let limbs = &mut page.limbs;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("limb settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                if let Some(n) = limbs.at(known) {
                    let part = &known.parts()[n];
                    let name = name(known, part);
                    let is = &mut open.file;
                    let was = is.limp.limbs.get(name).cloned().unwrap_or_default();
                    let mut limb = was.clone();
                    fields::card(ui, "Limb", |ui| {
                        bend_rows(ui, &mut limb, known, part, &is.limp);
                    });
                    ui.add_space(size::CARD_GAP);
                    fields::card(ui, "How big", |ui| {
                        size_rows(ui, &mut limb, now(&is.limp, name, part));
                    });
                    ui.add_space(size::CARD_GAP);
                    let other = known.other_side(n);
                    let other = other.map(|n| self::name(known, &known.parts()[n]));
                    let mut joins = false;
                    if let Some(other) = other {
                        fields::card(ui, "Both sides", |ui| {
                            let mut alike = !limbs.apart;
                            let words = format!("{other} the same");
                            fields::checkbox_line(ui, &words, &mut alike);
                            joins = alike && limbs.apart;
                            limbs.apart = !alike;
                            let words =
                                "What one side is told, the other is too, the other way round.";
                            fields::tip_line_in(ui, words, colour::TEXT_META);
                        });
                        ui.add_space(size::CARD_GAP);
                    }
                    if limb != was || joins {
                        tell(is, name, &limb, other.filter(|_| !limbs.apart));
                    }
                } else if !known.parts().is_empty() {
                    fields::card(ui, "Limb", |ui| {
                        let words = "Pick one in the list or on the stage to say how it bends.";
                        fields::tip_line_in(ui, words, colour::TEXT_META);
                    });
                    ui.add_space(size::CARD_GAP);
                }
                fields::card(ui, "All of it", |ui| {
                    fields::row(ui, "Weighs", |ui| {
                        let words = "As its character does";
                        widgets::label(ui, words, text::row(), colour::TEXT_LABEL);
                    });
                    fields::row(ui, "Loose", |ui| {
                        let stiff = &mut open.file.limp.stiff;
                        let mut wide = f64::from(*stiff);
                        let room = vec2(ui.available_width() - STIFF_W, size::FIELD_H);
                        ui.allocate_ui(room, |ui| {
                            if fields::slider(ui, "Loose to stiff", &mut wide, 0.0, 1.0).changed() {
                                *stiff = ((wide * 100.0).round() / 100.0) as f32;
                            }
                        });
                        widgets::label(ui, "Stiff", text::row(), colour::TEXT_META);
                    });
                    let words = "How hard its joints are to turn, so it comes to rest.";
                    fields::tip_line(ui, words);
                    fields::tip_line(ui, "In code: entity.goLimp();");
                });
            });
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
    }
}

/// How much room the word after the slider has.
const STIFF_W: f32 = 40.0;

/// How the limb `part` bends, and whether that's as it's found.
fn bend_rows(ui: &mut Ui, limb: &mut LimbIs, known: &Known3, part: &Part3, is: &LimpIs) {
    if part.on.is_none() {
        let words = "The first of them: all the others are on it.";
        fields::tip_line_in(ui, words, colour::TEXT_META);
        return;
    }
    let mut found = limb.bends.is_none();
    fields::checkbox_line(ui, "Found by itself", &mut found);
    if found != limb.bends.is_none() {
        limb.bends = if found { None } else { Some(part.bends) };
    }
    let (was, ..) = now(is, name(known, part), part);
    let mut bends = was;
    let mut way = match bends {
        Bends::Any { .. } => Way::Any,
        Bends::Folds(_) => Way::Folds,
        Bends::Not => Way::Not,
    };
    fields::row(ui, "Bends", |ui| {
        let ways = [
            (Way::Any, "Any way"),
            (Way::Folds, "Folds"),
            (Way::Not, "Not at all"),
        ];
        if widgets::segmented(ui, "Bends", &mut way, &ways) {
            let found = known.found(part.bone).map_or(part.bends, |own| own.bends);
            bends = turned_to(way, found, part.rest.turn.0[1]);
        }
    });
    let angle = |range: std::ops::RangeInclusive<f64>| Number {
        range,
        speed: 0.5,
        decimals: 0,
        unit: "°",
        ..Number::default()
    };
    let most = f64::from(MOST_BENT);
    let mut row = |label: &str, value: &mut f32, range, after: &str| {
        fields::row(ui, label, |ui| {
            let half = fields::share_of(ui, 2);
            fields::number_box(ui, label, value, &angle(range), half);
            widgets::label(ui, after, text::row(), colour::TEXT_META);
        });
    };
    let words = match &mut bends {
        Bends::Any { leans, twists, .. } => {
            row("Leans", leans, 0.0..=most, "every way");
            row("Twists", twists, 0.0..=most, "either way");
            "Drag the white points on the stage, or the gold one to turn all of it."
        }
        Bends::Folds([back, on]) => {
            row("Folds back", back, -most..=0.0, "from as it's made");
            row("Folds on", on, 0.0..=most, "from as it's made");
            "As a knee or an elbow does: one way, from so far to so far. Drag the white points on the stage."
        }
        Bends::Not => "It stays as it's made on what it's on.",
    };
    fields::tip_line_in(ui, words, colour::TEXT_META);
    if bends != was {
        limb.bends = Some(bends);
    }
}

/// How thick and how long a limb is, that's so `now`.
fn size_rows(ui: &mut Ui, limb: &mut LimbIs, now: (Bends, f32, f32)) {
    let (_, thick, long) = now;
    let mut row = |label: &str, own: &mut Option<f32>, now: f32| {
        fields::row(ui, label, |ui| {
            let number = Number {
                range: 0.001..=100.0,
                speed: f64::from(now).clamp(0.01, 10.0) * 0.01,
                decimals: if now < 0.1 { 3 } else { 2 },
                unit: " m",
                ..Number::default()
            };
            let mut value = now;
            fields::number_box(ui, label, &mut value, &number, f32::INFINITY);
            if value != now {
                *own = Some(value);
            }
        });
    };
    row("Thick", &mut limb.thick, thick);
    row("Long", &mut limb.long, long);
    let words = if limb.thick.is_none() && limb.long.is_none() {
        "From its skin. A limb is solid only while it's limp."
    } else {
        "A limb is solid only while it's limp."
    };
    fields::tip_line_in(ui, words, colour::TEXT_META);
    if limb.thick.is_some() || limb.long.is_some() {
        let again = widgets::clickable_words(ui, "From its skin again", colour::ACCENT);
        if again.clicked() {
            (limb.thick, limb.long) = (None, None);
        }
    }
}

/// What the points on the stage are, in a line at the foot of `area`.
pub(super) fn legend(ui: &Ui, area: Rect, folds: bool) {
    let all = [
        (colour::TEXT_PRIMARY, "how far it bends"),
        (colour::JOINT, "the middle of that"),
    ];
    let all = if folds { &all[..1] } else { &all[..] };
    let (dot, font) = (4.0, text::small());
    let wide = |words: &str| widgets::width_of(ui, words, font.clone());
    let each = |words: &str| 2.0 * dot + size::GAP + wide(words);
    let room: f32 = all.iter().map(|(_, words)| each(words)).sum();
    let room = vec2(room + 2.0 * all.len() as f32 * size::GAP, size::FIELD_H);
    let middle = area.center_bottom() - vec2(0.0, size::GAP + room.y / 2.0);
    let back = Rect::from_center_size(middle, room);
    ui.painter()
        .rect_filled(back, size::radius::SMALL, colour::PANEL);
    let mut left = back.left() + size::GAP;
    for (ink, words) in all.iter().copied() {
        let at = egui::pos2(left + dot, back.center().y);
        ui.painter().circle_filled(at, dot, ink);
        let after = at + vec2(dot + size::GAP, 0.0);
        let ink = colour::TEXT_PRIMARY;
        ui.painter()
            .text(after, Align2::LEFT_CENTER, words, font.clone(), ink);
        left += each(words) + 2.0 * size::GAP;
    }
}

#[cfg(test)]
#[path = "model_limbs_tests.rs"]
mod tests;
