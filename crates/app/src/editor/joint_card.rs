//! The Joint card, in Properties: what an entity's body is joined to and
//! how, drawn in the view with its limits.

use super::Editor;
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use game::colliders::BIGGEST;
use game::joints::{HARDEST, Is, Joint, STIFFEST};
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
    }
}

/// A row that's off until ticked, with its two numbers once it is.
struct Pair {
    label: &'static str,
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
                for (n, one) in pair.iter_mut().enumerate() {
                    let number = Number {
                        range: self.ranges[n][0]..=self.ranges[n][1],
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
                    let names = Is::ALL.map(Is::name);
                    let at = Is::ALL.iter().position(|is| *is == shown.is).unwrap_or(0);
                    let mut chosen = at;
                    fields::row(ui, "Kind", |ui| {
                        fields::dropdown(ui, "Joint kind", &mut chosen, &names, f32::INFINITY);
                    });
                    if chosen != at {
                        let made = Joint::new(Is::ALL[chosen]);
                        *shown = Joint {
                            to: shown.to,
                            at: shown.at,
                            there: shown.there,
                            meet: shown.meet,
                            breaks: shown.breaks,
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
                        shown.there = None;
                        pending.step = Some(whose());
                    }
                    if shown.to.is_none() {
                        widgets::sentence(
                            ui,
                            "Joined to nothing, it's held by a place in the world.",
                        );
                    }
                    holding |= ends(ui, pending, shown, &whose);
                    let is = shown.is;
                    let far = f64::from(BIGGEST);
                    let turns = is.turns();
                    if matches!(is, Is::Slider | Is::Wheel) {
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
                    if matches!(is, Is::Pin | Is::Slider | Is::Rope | Is::Elastic) {
                        let (range, unit, made) = match is {
                            Is::Pin => ([-36_000.0, 36_000.0], "°", [-45.0, 45.0]),
                            Is::Slider => ([-far, far], "", [0.0, 3.0]),
                            _ => ([0.0, far], "", [0.0, 4.0]),
                        };
                        let pair = Pair {
                            label: "Limits",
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
                            names: ["Motor's speed", "Motor's strength"],
                            ranges: [[-1.0e5, 1.0e5], [0.0, f64::from(HARDEST)]],
                            units: [if turns { "°/s" } else { " units/s" }, " strong"],
                            made: [if turns { 180.0 } else { 2.0 }, 200.0],
                        };
                        holding |= pair.show(ui, pending, &mut shown.motor, false, &whose);
                    }
                    if !matches!(is, Is::Rod | Is::Rope) {
                        let pair = Pair {
                            label: "Springs",
                            names: ["Joint springs", "Joint stops springing"],
                            ranges: [[0.01, f64::from(STIFFEST)], [0.0, 10.0]],
                            units: [" a second", " stops"],
                            made: Joint::new(is).springs.unwrap_or([2.0, 0.3]),
                        };
                        let always = matches!(is, Is::Elastic | Is::Wheel | Is::Pull);
                        holding |= pair.show(ui, pending, &mut shown.springs, always, &whose);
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
                            shown.breaks = breaks.then_some(1_000.0);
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
                        "Limits are from how it stands as the game starts. A weight of 1 pulls with 50, gravity's strength. For more joints on one body, give it children, each with a joint.",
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
        if entity.is_some_and(|e| e.body.is_some()) {
            return false;
        }
        at = entity.and_then(|e| e.parent());
        if at == Some(other) {
            return true;
        }
    }
    false
}

/// The rows for where a joint's two ends are.
fn ends(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut Joint,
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
            shown.there = set.then_some([0.0, 0.0]);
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
    /// line for one that slides.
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
        let toward = |degrees: f32, far: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            from + egui::vec2(cos, -sin) * far
        };
        let turned = |id: EntityId| {
            let placed = self.world.world_transform(id);
            placed.map_or(0.0, |t| t.rotation.to_degrees())
        };
        let base = joint.to.map_or(0.0, turned);
        match (joint.is, joint.limits) {
            (Is::Pin, Some([low, high])) => {
                // Seen where its middle is from the pin, or, pinned in its
                // middle, its right side; as it stood when it was joined.
                let since = joint.held.map_or(0.0, |held| held.turned.to_degrees());
                let ends = self.world.joint_ends(id).unwrap_or_default();
                let middle = self.world.world_transform(id).map(|t| t.position);
                let by = middle.map_or([0.0; 2], |m| [m[0] - ends[1][0], m[1] - ends[1][1]]);
                let own = match by[0].hypot(by[1]) > 0.05 {
                    true => by[1].atan2(by[0]).to_degrees(),
                    false => turned(id),
                } - since;
                let far = 26.0;
                let steps = 24;
                let arc = (0..=steps).map(|n| {
                    let part = n as f32 / steps as f32;
                    toward(own + low + (high - low) * part, far)
                });
                painter.add(egui::Shape::line(arc.collect(), thin));
                for end in [low, high] {
                    painter.line_segment([from, toward(own + end, far)], thin);
                }
            }
            (Is::Slider | Is::Wheel, limits) => {
                let way = (base + joint.way).to_radians();
                let [low, high] = limits.unwrap_or([-1.0, 1.0]);
                let ends = self.world.joint_ends(id).unwrap_or_default();
                let at = |far: f32| {
                    let [x, y] = ends[0];
                    view.screen_of([x + way.cos() * far, y + way.sin() * far])
                };
                let shape = egui::Shape::dashed_line(&[at(low), at(high)], thin, 4.0, 3.0);
                painter.extend(shape);
                if limits.is_some() {
                    for end in [low, high] {
                        painter.circle_stroke(at(end), 3.0, thin);
                    }
                }
            }
            _ => {}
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
