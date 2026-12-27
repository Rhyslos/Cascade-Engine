//! The Joint card, in Properties: what an entity's body is joined to and
//! how, drawn in the view with its limits.

use super::Editor;
use super::properties::Pending;
use super::view3d::{View3, line3};
use super::viewport::View;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use game::colliders::BIGGEST;
use game::in3d::{SIZES, V3, along, cross, dot, length};
use game::joints::{HARDEST, Is, Joint, STIFFEST};
use game::joints3::{About, GIVES};
use game::world::{EntityId, World};

/// What each kind of joint is for, on the card.
fn about(is: Is) -> &'static str {
    match is {
        Is::Pin => "Turns about one point: a door's hinge, a seesaw, a chain's link.",
        Is::Rod => "Stays as far apart as it is.",
        Is::Rope => "Goes no farther apart than it's long, and no harm nearer.",
        Is::Elastic => "A spring: goes back to how long it is.",
        Is::Slider => "Slides along a line, not turning: a lift, a piston, a drawer.",
        Is::Weld => "Stays as it is, as one thing. With a spring, it gives a little.",
        Is::Wheel => "A wheel: turns freely, and gives along a line as a car's does.",
        Is::Pull => "Is pulled to its place, no harder than so much: something carried.",
        Is::Ball => "Turns any way about one point: a shoulder, a chain's link.",
    }
}

/// A row that's off until ticked, with its two numbers once it is.
struct Pair {
    label: &'static str,
    /// The first is never more than the second.
    in_order: bool,
    names: [&'static str; 2],
    ranges: [[f64; 2]; 2],
    units: [&'static str; 2],
    made: [f32; 2],
}

impl Pair {
    /// Whether a number's being dragged or typed in; a change is noted in
    /// `pending`.
    fn show(
        &self,
        ui: &mut egui::Ui,
        pending: &mut Pending,
        value: &mut Option<[f32; 2]>,
        always: bool,
        whose: &dyn Fn() -> String,
    ) -> bool {
        let mut holding = false;
        fields::row(ui, self.label, |ui| {
            if !always {
                let mut on = value.is_some();
                let r = fields::checkbox_of(ui, self.label, &mut on, false);
                pending.note(&r, whose);
                if on != value.is_some() {
                    *value = on.then_some(self.made);
                }
            }
            if always && value.is_none() {
                *value = Some(self.made);
            }
            if let Some(pair) = value {
                let width = fields::share_of(ui, 2);
                let [mut least, mut most] = self.ranges;
                if self.in_order {
                    // Never past the other, as when they're dragged.
                    (least[1], most[0]) = (f64::from(pair[1]), f64::from(pair[0]));
                }
                for (n, one) in pair.iter_mut().enumerate() {
                    let [low, high] = [least, most][n];
                    let number = Number {
                        range: low..=high,
                        speed: 0.05,
                        ..Number::default()
                    }
                    .unit(self.units[n]);
                    let r = fields::number_box(ui, self.names[n], one, &number, width);
                    holding |= pending.note(&r, whose);
                }
            }
        });
        holding
    }
}

/// The Joint card of the entity `id`, if it has a joint (or one is being
/// added). Gives back the step's name when something changed.
pub(super) fn joint_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.joint.as_deref().cloned();
    let found = found_there(world, id).unwrap_or_default();
    let in_3d = world.in3d(id).is_some();
    let found3 = found_there3(world, id).unwrap_or_default();
    let kinds: &[Is] = if in_3d { &Is::IN_3D } else { &Is::ALL };
    let mut joint = before.clone();
    let mut holding = false;
    let whose = || format!("Change {name}'s joint");
    match &mut joint {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Joint",
                |ui| {
                    if widgets::menu_row(ui, "Remove the joint", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    let names: Vec<&str> = kinds.iter().map(|is| is.name()).collect();
                    let at = kinds.iter().position(|is| *is == shown.is).unwrap_or(0);
                    let mut chosen = at;
                    fields::row(ui, "Kind", |ui| {
                        fields::dropdown(ui, "Joint kind", &mut chosen, &names, f32::INFINITY);
                    });
                    if chosen != at {
                        let made = Joint::new(kinds[chosen]);
                        *shown = Joint {
                            to: shown.to,
                            at: shown.at,
                            there: shown.there,
                            meet: shown.meet,
                            breaks: shown.breaks,
                            solid: shown.solid.clone(),
                            ..made
                        };
                        pending.step = Some(whose());
                    }
                    widgets::sentence(ui, about(shown.is));
                    let joinable = |other: EntityId, _: &game::world::Entity| {
                        other != id && !is_above(world, id, other)
                    };
                    if super::entity_picker::pick_from_world(
                        ui,
                        "Joined to",
                        &mut shown.to,
                        world,
                        joinable,
                    ) {
                        shown.forget_there();
                        pending.step = Some(whose());
                    }
                    if shown.to.is_none() {
                        widgets::sentence(
                            ui,
                            "Joined to nothing, it's held by a place in the world.",
                        );
                    }
                    holding |= if in_3d {
                        solid_rows(ui, pending, shown, found3, &whose)
                    } else {
                        ends(ui, pending, shown, found, &whose)
                    };
                    let is = shown.is;
                    let far = f64::from(BIGGEST);
                    let turns = is.turns();
                    if !in_3d && matches!(is, Is::Slider | Is::Wheel) {
                        fields::row(ui, "Its way", |ui| {
                            let number = Number {
                                range: -360.0..=360.0,
                                speed: 1.0,
                                ..Number::default()
                            }
                            .unit("°");
                            let label = "Joint's way";
                            let way = &mut shown.way;
                            let r = fields::number_box(ui, label, way, &number, f32::INFINITY);
                            holding |= pending.note(&r, whose);
                        });
                    }
                    let metres = if in_3d { " m" } else { "" };
                    let is_limited = matches!(is, Is::Pin | Is::Slider | Is::Rope | Is::Elastic);
                    if is_limited || in_3d && matches!(is, Is::Ball | Is::Wheel) {
                        let (range, unit, made) = match is {
                            Is::Pin => ([-36_000.0, 36_000.0], "°", [-45.0, 45.0]),
                            Is::Ball => ([-180.0, 180.0], "°", [-45.0, 45.0]),
                            Is::Slider => ([-far, far], metres, [0.0, 3.0]),
                            Is::Wheel => ([-far, far], metres, GIVES.into()),
                            _ => ([0.0, far], metres, [0.0, 4.0]),
                        };
                        let pair = Pair {
                            label: match is {
                                Is::Ball => "Twists",
                                Is::Wheel => "Gives",
                                _ => "Limits",
                            },
                            in_order: true,
                            names: ["Joint's least", "Joint's most"],
                            ranges: [range, range],
                            units: [unit, unit],
                            made,
                        };
                        holding |= pair.show(ui, pending, &mut shown.limits, false, &whose);
                    }
                    if matches!(is, Is::Pin | Is::Slider | Is::Wheel) {
                        let pair = Pair {
                            label: "Motor",
                            in_order: false,
                            names: ["Motor's speed", "Motor's strength"],
                            ranges: [[-1.0e5, 1.0e5], [0.0, f64::from(HARDEST)]],
                            units: [
                                match (turns, in_3d) {
                                    (true, _) => "°/s",
                                    (_, true) => " m/s",
                                    _ => " units/s",
                                },
                                " strong",
                            ],
                            made: [
                                if turns { 180.0 } else { 2.0 },
                                if in_3d { 20.0 } else { 200.0 },
                            ],
                        };
                        holding |= pair.show(ui, pending, &mut shown.motor, false, &whose);
                    }
                    if !matches!(is, Is::Rod | Is::Rope | Is::Ball) {
                        let pair = Pair {
                            label: "Springs",
                            in_order: false,
                            names: ["Joint springs", "Joint stops springing"],
                            ranges: [[0.01, f64::from(STIFFEST)], [0.0, 10.0]],
                            units: [" a second", " stops"],
                            made: Joint::new(is).springs.unwrap_or([2.0, 0.3]),
                        };
                        let always = matches!(is, Is::Elastic | Is::Wheel | Is::Pull);
                        holding |= pair.show(ui, pending, &mut shown.springs, always, &whose);
                    }
                    if is == Is::Pin && shown.springs.is_some() {
                        fields::row(ui, "Springs to", |ui| {
                            let number = Number {
                                range: -36_000.0..=36_000.0,
                                speed: 1.0,
                                ..Number::default()
                            }
                            .unit("°");
                            let rest = &mut shown.rest;
                            let r =
                                fields::number_box(ui, "Springs to", rest, &number, f32::INFINITY);
                            holding |= pending.note(&r, whose);
                        });
                    }
                    if is == Is::Pull {
                        fields::row(ui, "Strength", |ui| {
                            let number = Number {
                                range: 0.0..=f64::from(HARDEST),
                                ..Number::default()
                            };
                            let hard = &mut shown.strength;
                            let r = fields::number_box(
                                ui,
                                "Pull strength",
                                hard,
                                &number,
                                f32::INFINITY,
                            );
                            holding |= pending.note(&r, whose);
                        });
                    }
                    fields::row(ui, "Breaks", |ui| {
                        let mut breaks = shown.breaks.is_some();
                        let r = fields::checkbox_of(ui, "Breaks", &mut breaks, false);
                        pending.note(&r, whose);
                        if breaks != shown.breaks.is_some() {
                            shown.breaks = breaks.then_some(if in_3d { 100.0 } else { 1_000.0 });
                        }
                        if let Some(at) = &mut shown.breaks {
                            let number = Number {
                                range: 0.0..=f64::from(HARDEST),
                                speed: 5.0,
                                ..Number::default()
                            }
                            .unit(" pull");
                            let label = "Breaks at";
                            let r = fields::number_box(ui, label, at, &number, f32::INFINITY);
                            holding |= pending.note(&r, whose);
                        }
                    });
                    let r =
                        fields::checkbox_row(ui, "The two still block each other", &mut shown.meet);
                    pending.note(&r, whose);
                    let mut on = !shown.off;
                    let r = fields::checkbox_row(ui, "On", &mut on);
                    pending.note(&r, whose);
                    shown.off = !on;
                    widgets::sentence(
                        ui,
                        if in_3d {
                            "Limits are from how it stands as the game starts. A tonne pulls with 20, gravity's strength. For more joints on one body, give it children, each with a joint."
                        } else {
                            "Limits are from how it stands as the game starts. A weight of 1 pulls with 50, gravity's strength. For more joints on one body, give it children, each with a joint."
                        },
                    );
                },
            );
            if remove_asked.get() {
                joint = None;
                pending.step = Some(format!("Remove {name}'s joint"));
            }
        }
        None if add => {
            joint = Some(Joint::default());
            pending.step = Some(format!("Give {name} a joint"));
        }
        None => {}
    }
    if joint != before {
        world.get_mut(id)?.joint = joint.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

/// Whether `other` is one of `id`'s parents, all the way up, with no body
/// between: the same body, which can't be joined to itself.
fn is_above(world: &World, id: EntityId, other: EntityId) -> bool {
    let mut at = Some(id);
    while let Some(here) = at {
        let entity = world.get(here);
        let has_body = |e: &game::world::Entity| {
            e.body.is_some() || e.in3d.as_ref().is_some_and(|is| is.body.is_some())
        };
        if entity.is_some_and(has_body) {
            return false;
        }
        at = entity.and_then(|e| e.parent());
        if at == Some(other) {
            return true;
        }
    }
    false
}

/// Where the other end of the joint of `id` is found, from what it's joined
/// to, or in the world.
fn found_there(world: &World, id: EntityId) -> Option<[f32; 2]> {
    let [there, _] = world.joint_ends(id)?;
    let to = world.get(id)?.joint.as_deref()?.to;
    let placed = to.and_then(|to| world.world_transform(to));
    Some(placed.map_or(there, |placed| placed.into_local(there)))
}

/// The same in a 3D level.
fn found_there3(world: &World, id: EntityId) -> Option<V3> {
    let ([there, _], _) = world.joint_ends3(id)?;
    let to = world.get(id)?.joint.as_deref()?.to;
    let placed = to.and_then(|to| world.place3(to));
    Some(placed.map_or(there, |placed| placed.into_own(there)))
}

/// What a joint in a 3D level has of its own: where its two ends are, its
/// other's `found` there until it's set, and what it turns about.
fn solid_rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut Joint,
    found: V3,
    whose: &dyn Fn() -> String,
) -> bool {
    let mut solid = shown.solid.as_deref().cloned().unwrap_or_default();
    let before = solid.clone();
    let mut holding = false;
    let far = f64::from(SIZES[1]);
    let mut place = |ui: &mut egui::Ui, pending: &mut Pending, row: &str, at: &mut V3| {
        let width = fields::share_of(ui, 3);
        let ways = [(Axis::X, "across"), (Axis::Y, "up"), (Axis::Z, "forward")];
        for ((axis, way), value) in ways.into_iter().zip(at) {
            let number = Number {
                range: -far..=far,
                speed: 0.02,
                ..Number::default()
            }
            .on(axis);
            let label = format!("Joint {row} {way}");
            let r = fields::number_box(ui, &label, value, &number, width);
            holding |= pending.note(&r, whose);
        }
    };
    fields::row(ui, "On it", |ui| {
        place(ui, pending, "on it", &mut solid.at);
    });
    let mut set = solid.there.is_some();
    fields::row(ui, "Other end", |ui| {
        let choices = [(false, "Found as it starts"), (true, "Set")];
        if widgets::segmented(ui, "Other end", &mut set, &choices) {
            solid.there = set.then_some(found);
            pending.step = Some(whose());
        }
    });
    if let Some(there) = &mut solid.there {
        fields::row(ui, "", |ui| place(ui, pending, "other end", there));
    }
    let label = match shown.is {
        Is::Pin => Some("Turns about"),
        Is::Slider => Some("Slides along"),
        Is::Wheel => Some("Axle"),
        Is::Ball => Some("Leans from"),
        _ => None,
    };
    if let Some(label) = label {
        fields::row(ui, label, |ui| {
            let ways = [
                (About::X, "Its X"),
                (About::Y, "Its Y"),
                (About::Z, "Its Z"),
            ];
            if widgets::segmented(ui, label, &mut solid.about, &ways) {
                pending.step = Some(whose());
            }
        });
    }
    let degrees = |range: std::ops::RangeInclusive<f64>| {
        Number {
            range,
            speed: 1.0,
            ..Number::default()
        }
        .unit("°")
    };
    if shown.is == Is::Ball {
        fields::row(ui, "Leans", |ui| {
            let mut on = solid.swings.is_some();
            let r = fields::checkbox_of(ui, "Leans", &mut on, false);
            pending.note(&r, whose);
            if on != solid.swings.is_some() {
                solid.swings = on.then_some(45.0);
            }
            if let Some(most) = &mut solid.swings {
                let number = degrees(0.0..=180.0);
                let r = fields::number_box(ui, "Leans at most", most, &number, f32::INFINITY);
                holding |= pending.note(&r, whose);
            }
        });
        fields::row(ui, "Stiff", |ui| {
            let number = Number {
                range: 0.0..=f64::from(HARDEST),
                speed: 0.02,
                ..Number::default()
            };
            let stiff = &mut solid.stiff;
            let r = fields::number_box(ui, "Joint's stiffness", stiff, &number, f32::INFINITY);
            holding |= pending.note(&r, whose);
        });
    }
    if shown.is == Is::Wheel {
        fields::row(ui, "Steered", |ui| {
            let number = degrees(-90.0..=90.0);
            let steers = &mut solid.steers;
            let r = fields::number_box(ui, "Wheel's steering", steers, &number, f32::INFINITY);
            holding |= pending.note(&r, whose);
        });
    }
    if solid != before {
        shown.solid = Some(Box::new(solid));
    }
    holding
}

/// Draws the joint of `id` over a 3D level's view: a line between its two
/// ends, a ring on what holds it, and for one that's `picked` what it turns
/// about and how far it goes.
pub(super) fn draw3(
    painter: &egui::Painter,
    view: &View3,
    world: &World,
    id: EntityId,
    picked: bool,
) {
    let joint = world.get(id).and_then(|e| e.joint.as_deref());
    let Some((joint, ([there, at], way))) = joint.zip(world.joint_ends3(id)) else {
        return;
    };
    let ink = colour::JOINT.gamma_multiply(match (joint.off, picked) {
        (true, _) => 0.25,
        (_, true) => 1.0,
        _ => 0.6,
    });
    line3(painter, view, [there, at], ink);
    let line = Stroke::new(if picked { 2.0 } else { 1.5 }, ink);
    if let Some((spot, _)) = view.screen_of(there) {
        painter.circle_stroke(spot, 5.0, line);
    }
    if let Some((spot, _)) = view.screen_of(at) {
        painter.circle_filled(spot, 2.5, ink);
    }
    if !picked || joint.is.has_length() || matches!(joint.is, Is::Weld | Is::Pull) {
        return;
    }
    let thin = ink.gamma_multiply(0.7);
    let far = arc3(world, id);
    let solid = joint.solid.as_deref().cloned().unwrap_or_default();
    if joint.is == Is::Slider {
        let [low, high] = joint.limits.unwrap_or([-1.0, 1.0]);
        line3(
            painter,
            view,
            [low, high].map(|far| along(there, way, far)),
            ink,
        );
        return;
    }
    line3(
        painter,
        view,
        [-far, far].map(|to| along(there, way, to)),
        thin,
    );
    // Two ways across the one it turns about: towards its middle, if that's
    // off it, and the other.
    let middle = world.place3(id).map_or(at, |place| place.point([0.0; 3]));
    let [ahead, side] = across(way, along(middle, there, -1.0));
    // Its limits are from how it stood.
    let since = world.joint_now(id).map_or(0.0, |now| now.angle);
    let round = |from: V3, to_ahead: f32, turned: f32| {
        let turned = turned - since;
        let (sin, cos) = turned.to_radians().sin_cos();
        along(along(from, ahead, to_ahead * cos), side, to_ahead * sin)
    };
    let arc = |from: V3, wide: f32, [low, high]: [f32; 2]| {
        let step = (high - low) / 24.0;
        for n in 0..24 {
            let [a, b] = [n, n + 1].map(|n| round(from, wide, low + step * n as f32));
            line3(painter, view, [a, b], thin);
        }
    };
    match (joint.is, joint.limits, solid.swings) {
        (Is::Ball, _, Some(most)) => {
            let (sin, cos) = most.to_radians().sin_cos();
            let rim = along(there, way, far * cos);
            arc(rim, far * sin, [0.0, 360.0]);
            for turned in [0.0, 90.0, 180.0, 270.0] {
                line3(painter, view, [there, round(rim, far * sin, turned)], thin);
            }
        }
        (Is::Pin, Some(limits), _) => {
            arc(there, far, limits);
            for end in limits {
                line3(painter, view, [there, round(there, far, end)], thin);
            }
        }
        (Is::Pin | Is::Wheel, ..) => arc(there, 0.5 * far, [0.0, 360.0]),
        _ => {}
    }
}

/// How far from its middle a turning joint of something is drawn in
/// 3D, in metres: as suits how big it is.
fn arc3(world: &World, id: EntityId) -> f32 {
    let shape = world.in3d(id).and_then(|is| is.shape.as_ref());
    let biggest = shape.map_or(1.0, |shape| shape.size.into_iter().fold(0.0, f32::max));
    let size = world.place3(id).map_or(1.0, |place| place.size);
    (0.5 * biggest * size).clamp(0.1, 1.0)
}

/// Two ways across `way`, each a quarter turn from the other about it: the
/// first towards `to`, if that's any way across it.
fn across(way: V3, to: V3) -> [V3; 2] {
    let off = |to: V3| {
        let flat = along(to, way, -dot(to, way));
        let far = length(flat);
        (far > 0.02).then(|| flat.map(|v| v / far))
    };
    let ways = [to, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let ahead = ways.into_iter().find_map(off).unwrap_or([0.0, 1.0, 0.0]);
    [ahead, cross(way, ahead)]
}

/// The rows for where a joint's two ends are, its other's `found` there until
/// it's set.
fn ends(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut Joint,
    found: [f32; 2],
    whose: &dyn Fn() -> String,
) -> bool {
    let mut holding = false;
    let far = f64::from(BIGGEST);
    let mut place = |ui: &mut egui::Ui, pending: &mut Pending, row: &str, at: &mut [f32; 2]| {
        let width = fields::share_of(ui, 2);
        for ((axis, way), value) in [(Axis::X, "across"), (Axis::Y, "up")].into_iter().zip(at) {
            let number = Number {
                range: -far..=far,
                ..Number::default()
            }
            .on(axis);
            let label = format!("Joint {row} {way}");
            let r = fields::number_box(ui, &label, value, &number, width);
            holding |= pending.note(&r, whose);
        }
    };
    fields::row(ui, "On it", |ui| place(ui, pending, "on it", &mut shown.at));
    let mut set = shown.there.is_some();
    fields::row(ui, "Other end", |ui| {
        let choices = [(false, "Found as it starts"), (true, "Set")];
        if widgets::segmented(ui, "Other end", &mut set, &choices) {
            shown.there = set.then_some(found);
            pending.step = Some(whose());
        }
    });
    if let Some(there) = &mut shown.there {
        fields::row(ui, "", |ui| place(ui, pending, "other end", there));
    }
    holding
}

impl Editor {
    /// The joints of the entities `seen`, over the view: a line between its
    /// two ends, a ring on what holds it, and for one that's picked how far
    /// it goes.
    pub(super) fn joint_marks(&self, ui: &egui::Ui, view: &View, seen: &[EntityId]) {
        let painter = ui.painter().with_clip_rect(view.picture);
        for id in seen {
            let Some(joint) = self.world.get(*id).and_then(|e| e.joint.as_deref()) else {
                continue;
            };
            let Some([there, at]) = self.world.joint_ends(*id) else {
                continue;
            };
            let picked = self.selection.has(*id);
            let ink = colour::JOINT.gamma_multiply(match (joint.off, picked) {
                (true, _) => 0.25,
                (_, true) => 1.0,
                _ => 0.6,
            });
            let [from, to] = [there, at].map(|p| view.screen_of(p));
            let line = Stroke::new(if picked { 2.0 } else { 1.5 }, ink);
            match joint.is {
                Is::Elastic => {
                    painter.add(egui::Shape::line(zigzag(from, to), line));
                }
                Is::Rope => painter.extend(egui::Shape::dashed_line(&[from, to], line, 5.0, 3.0)),
                _ => {
                    painter.line_segment([from, to], line);
                }
            }
            painter.circle_stroke(from, 5.0, line);
            painter.circle_filled(to, 2.5, ink);
            if picked {
                self.joint_reach(&painter, view, *id, joint, from, line);
            }
        }
    }

    /// How far the picked `joint` of `id` goes: an arc for one that turns, a
    /// line for one that slides, a ring for a rope.
    fn joint_reach(
        &self,
        painter: &egui::Painter,
        view: &View,
        id: EntityId,
        joint: &Joint,
        from: egui::Pos2,
        line: Stroke,
    ) {
        let thin = Stroke::new(1.0, line.color.gamma_multiply(0.7));
        let Some(reach) = Reach::of(&self.world, id) else {
            return;
        };
        let at = |amount: f32| view.screen_of(reach.place(amount));
        match (joint.is, joint.limits) {
            (Is::Pin, Some([low, high])) => {
                let steps = 24;
                let arc = (0..=steps).map(|n| at(low + (high - low) * n as f32 / steps as f32));
                painter.add(egui::Shape::line(arc.collect(), thin));
                for end in [low, high] {
                    painter.line_segment([from, at(end)], thin);
                }
            }
            (Is::Slider | Is::Wheel, limits) => {
                let [low, high] = limits.unwrap_or([-1.0, 1.0]);
                let shape = egui::Shape::dashed_line(&[at(low), at(high)], thin, 4.0, 3.0);
                painter.extend(shape);
            }
            (Is::Rope | Is::Elastic, Some([_, most])) => {
                let far = from.distance(at(most));
                painter.circle_stroke(from, far, thin);
            }
            _ => {}
        }
    }
}

/// How a joint's limits lie in the world.
struct Reach {
    /// Where it's held.
    from: [f32; 2],
    /// Which way nought is, in degrees.
    own: f32,
    /// It turns, rather than goes along.
    turns: bool,
}

/// How far from its pin a turning joint's limits are drawn, in units.
const ARC: f32 = 1.5;

impl Reach {
    fn of(world: &World, id: EntityId) -> Option<Self> {
        let joint = world.get(id)?.joint.as_deref()?;
        let [there, at] = world.joint_ends(id)?;
        let placed = world.world_transform(id)?;
        let way_of = |by: [f32; 2]| by[1].atan2(by[0]).to_degrees();
        let own = match joint.is {
            Is::Pin => {
                // Where its middle is from the pin, or, pinned in its middle,
                // its right side; as it stood when it was joined.
                let since = joint.held.map_or(0.0, |held| held.turned.to_degrees());
                let by = [0, 1].map(|n| placed.position[n] - at[n]);
                let now = match by[0].hypot(by[1]) > 0.05 {
                    true => way_of(by),
                    false => placed.rotation.to_degrees(),
                };
                now - since
            }
            Is::Slider | Is::Wheel => {
                let to = joint.to.and_then(|to| world.world_transform(to));
                to.map_or(0.0, |t| t.rotation.to_degrees()) + joint.way
            }
            _ => match [0, 1].map(|n| at[n] - there[n]) {
                [0.0, 0.0] => -90.0,
                by => way_of(by),
            },
        };
        Some(Self {
            from: there,
            own,
            turns: joint.is == Is::Pin,
        })
    }

    /// Where the limit `amount` is shown.
    fn place(&self, amount: f32) -> [f32; 2] {
        let (way, far) = match self.turns {
            true => (self.own + amount, ARC),
            false => (self.own, amount),
        };
        let (sin, cos) = way.to_radians().sin_cos();
        [self.from[0] + cos * far, self.from[1] + sin * far]
    }

    /// The limit shown nearest `place`: of the turns it could be, the one
    /// nearest `was`.
    fn amount(&self, place: [f32; 2], was: f32) -> f32 {
        let by = [0, 1].map(|n| place[n] - self.from[n]);
        if self.turns {
            let now = by[1].atan2(by[0]).to_degrees() - self.own;
            return (now + ((was - now) / 360.0).round() * 360.0).round();
        }
        let (sin, cos) = self.own.to_radians().sin_cos();
        by[0] * cos + by[1] * sin
    }
}

/// Where the limits of the joint of `id` are in the view, the less first:
/// none for one without, and for what's always so for its kind.
pub(super) fn limits_shown(world: &World, id: EntityId) -> [Option<[f32; 2]>; 2] {
    let joint = world.get(id).and_then(|e| e.joint.as_deref());
    let Some((joint, [low, high])) = joint.and_then(|j| Some((j, j.limits?))) else {
        return [None, None];
    };
    let Some(reach) = Reach::of(world, id) else {
        return [None, None];
    };
    match joint.is {
        Is::Pin | Is::Slider | Is::Elastic => [Some(reach.place(low)), Some(reach.place(high))],
        Is::Rope => [None, Some(reach.place(high))],
        _ => [None, None],
    }
}

/// Has the limit `which` of the joint of `id` be where `place` is, never past
/// the other.
pub(super) fn set_limit(world: &mut World, id: EntityId, which: usize, place: [f32; 2]) {
    let Some(reach) = Reach::of(world, id) else {
        return;
    };
    let Some(joint) = world.get_mut(id).and_then(|e| e.joint.as_mut()) else {
        return;
    };
    let least = if joint.is.has_length() { 0.0 } else { f32::MIN };
    if let Some([low, high]) = &mut joint.limits {
        match which {
            0 => *low = reach.amount(place, *low).max(least).min(*high),
            _ => *high = reach.amount(place, *high).max(*low),
        }
    }
}

/// A spring drawn from `from` to `to`.
fn zigzag(from: egui::Pos2, to: egui::Pos2) -> Vec<egui::Pos2> {
    let by = to - from;
    let side = by.rot90().normalized() * 4.0;
    let turns = 10;
    let point = |n: usize| {
        let part = n as f32 / turns as f32;
        let out = match n {
            0 => 0.0,
            n if n == turns => 0.0,
            n if n % 2 == 0 => 1.0,
            _ => -1.0,
        };
        from + by * part + side * out
    };
    (0..=turns).map(point).collect()
}

#[cfg(test)]
#[path = "joint_card_tests.rs"]
mod tests;
