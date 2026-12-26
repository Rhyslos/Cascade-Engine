//! The Body card: what makes an entity fall, stack, roll and be knocked
//! about by the physics.

use super::collider_card::fitted_box;
use super::properties::Pending;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui;
use game::body::{HEAVIEST, MOST_GRAVITY, MOST_SLOWING, Moves};
use game::colliders::{Collider, Shape};
use game::world::{EntityId, World};

/// The lightest a weight typed on the card may be.
const LIGHTEST: f32 = 0.001;

/// What each way of moving means, under the switch.
fn about(moves: Moves) -> &'static str {
    match moves {
        Moves::Falls => "Falls and is pushed about by what it meets.",
        Moves::ByHand => {
            "Moved by code, a path or an animation: it pushes what's in its way, and nothing pushes it."
        }
        Moves::Still => "Never moves: others land on it and bump into it.",
    }
}

/// The Body card of the entity `id`, if it has one: how it moves, its weight,
/// its share of gravity, how it slows down, what holds it, and the settings
/// few need. `add`, asked by the component menu, gives it one, with a collider
/// round its picture (`fit`) when neither it nor what's in it has one. While
/// the game runs (`running`) it says how it's moving. Its ⋯ menu removes it.
/// Gives back an undo step's name when a change is to be kept.
pub(super) fn body_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    fit: Option<[f32; 2]>,
    running: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.body.clone();
    let mut body = before.clone();
    let mut holding = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    let Some(shown) = &mut body else {
        if !add {
            return None;
        }
        give_body(world, id, fit);
        pending.step = Some(format!("Give {name} a body"));
        return pending.take();
    };
    let remove = std::cell::Cell::new(false);
    fields::card_folding(
        ui,
        "Body",
        |ui| {
            if widgets::menu_row(ui, "Remove the body", "").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| {
            let mut number = |ui: &mut egui::Ui,
                              pending: &mut Pending,
                              label: &str,
                              value: &mut f32,
                              range: [f32; 2],
                              unit: &'static str,
                              what: &str| {
                fields::row(ui, label, |ui| {
                    let number = Number {
                        range: f64::from(range[0])..=f64::from(range[1]),
                        speed: 0.05,
                        ..Number::default()
                    }
                    .unit(unit);
                    let r = fields::number_box(ui, label, value, &number, f32::INFINITY);
                    holding |= pending.note(&r, || whose(what));
                });
            };
            let choices = [
                (Moves::Falls, "Falls"),
                (Moves::ByHand, "By hand"),
                (Moves::Still, "Still"),
            ];
            fields::row(ui, "Moves", |ui| {
                if widgets::segmented(ui, "Body moves", &mut shown.moves, &choices) {
                    pending.step = Some(whose("body"));
                }
            });
            widgets::sentence(ui, about(shown.moves));
            let r = fields::checkbox_row(ui, "On", &mut shown.on);
            pending.note(&r, || whose("body"));
            if running {
                let [x, y] = shown.moving;
                let words = if shown.asleep {
                    "Asleep".to_string()
                } else {
                    format!(
                        "{:.1} units/s, spinning {:.1}°/s",
                        x.hypot(y),
                        shown.spinning.to_degrees()
                    )
                };
                fields::row(ui, "Now", |ui| {
                    widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
                });
            }
            if shown.moves != Moves::Falls {
                return;
            }
            weight_rows(ui, pending, &mut shown.weight, &mut number, &whose);
            number(
                ui,
                pending,
                "Gravity",
                &mut shown.gravity,
                [-MOST_GRAVITY, MOST_GRAVITY],
                " ×",
                "share of gravity",
            );
            fields::group_heading(ui, "Slowing down");
            let slowing = [0.0, MOST_SLOWING];
            number(
                ui,
                pending,
                "Slows",
                &mut shown.slows,
                slowing,
                "",
                "slowing",
            );
            number(
                ui,
                pending,
                "Spin slows",
                &mut shown.spin_slows,
                slowing,
                "",
                "slowing",
            );
            number(
                ui,
                pending,
                "Drags",
                &mut shown.drag,
                slowing,
                "",
                "slowing",
            );
            widgets::sentence(
                ui,
                "Slows is thick air: 1 loses about two thirds of its speed a second. Drags is the floor of a game seen from above.",
            );
            fields::group_heading(ui, "Held");
            let [across, up] = &mut shown.lock;
            for (on, words) in [
                (&mut shown.upright, "Stands upright, never turned"),
                (across, "Never moves across"),
                (up, "Never moves up or down"),
            ] {
                let r = fields::checkbox_row(ui, words, on);
                pending.note(&r, || whose("body"));
            }
            fields::group_heading(ui, "Always pushed");
            fields::row(ui, "Push", |ui| {
                let width = fields::share_of(ui, 2);
                for (n, axis, field) in [(0, Axis::X, "Push across"), (1, Axis::Y, "Push up")] {
                    let number = Number {
                        range: -f64::from(HEAVIEST)..=f64::from(HEAVIEST),
                        ..Number::default()
                    }
                    .on(axis);
                    let r = fields::number_box(ui, field, &mut shown.push[n], &number, width);
                    holding |= pending.note(&r, || whose("push"));
                }
            });
            fields::group_heading(ui, "Fine details");
            for (on, words) in [
                (&mut shown.fast, "Fast: never skips past other bodies"),
                (&mut shown.sleeps, "Sleeps while it's still"),
            ] {
                let r = fields::checkbox_row(ui, words, on);
                pending.note(&r, || whose("body"));
            }
            middle_rows(ui, pending, &mut shown.middle, &mut holding, &whose);
        },
    );
    if remove.get() {
        body = None;
        pending.step = Some(format!("Remove {name}'s body"));
    }
    if body != before {
        world.get_mut(id)?.body = body;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A number row of the card: its label, value, least and most, unit, and what
/// it changes.
type NumberRow<'a> =
    dyn FnMut(&mut egui::Ui, &mut Pending, &str, &mut f32, [f32; 2], &'static str, &str) + 'a;

/// The rows of a body's weight: worked out from its size, or its own.
fn weight_rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    weight: &mut Option<f32>,
    number: &mut NumberRow<'_>,
    whose: &dyn Fn(&str) -> String,
) {
    let mut from_size = weight.is_none();
    let r = fields::checkbox_row(ui, "Weighs what its size makes it", &mut from_size);
    pending.note(&r, || whose("weight"));
    if from_size != weight.is_none() {
        *weight = (!from_size).then_some(1.0);
    }
    if let Some(weight) = weight {
        number(
            ui,
            pending,
            "Weight",
            weight,
            [LIGHTEST, HEAVIEST],
            "",
            "weight",
        );
    }
}

/// The rows of a body's middle: worked out from its shape, or its own.
fn middle_rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    middle: &mut Option<[f32; 2]>,
    holding: &mut bool,
    whose: &dyn Fn(&str) -> String,
) {
    let mut own = middle.is_none();
    let r = fields::checkbox_row(ui, "Balances at the middle of its shape", &mut own);
    pending.note(&r, || whose("balance"));
    if own != middle.is_none() {
        *middle = (!own).then_some([0.0, 0.0]);
    }
    let Some(middle) = middle else {
        return;
    };
    fields::row(ui, "Balances at", |ui| {
        let width = fields::share_of(ui, 2);
        for (n, axis, field) in [(0, Axis::X, "Balance across"), (1, Axis::Y, "Balance up")] {
            let number = Number::default().on(axis);
            let r = fields::number_box(ui, field, &mut middle[n], &number, width);
            *holding |= pending.note(&r, || whose("balance"));
        }
    });
}

/// Gives the entity `id` a body, its box turning with it, and a collider
/// round its picture (`fit`) if nothing would give the body a shape.
fn give_body(world: &mut World, id: EntityId, fit: Option<[f32; 2]>) {
    let shaped = has_shape(world, id);
    let Some(entity) = world.get_mut(id) else {
        return;
    };
    entity.body = Some(Box::default());
    if !shaped {
        let (size, offset) = fitted_box(fit, [1.0, 1.0]);
        entity.collider = Some(Collider::solid(Shape::Box { size, offset }));
    }
    if let Some(collider) = &mut entity.collider {
        collider.turns = true;
    }
}

/// Whether the entity `id`, or one in it without a body of its own, has a
/// collider to give a body its shape.
pub(crate) fn has_shape(world: &World, id: EntityId) -> bool {
    let Some(entity) = world.get(id) else {
        return false;
    };
    entity.collider.is_some()
        || entity.children().iter().any(|child| {
            world.get(*child).is_some_and(|e| e.body.is_none()) && has_shape(world, *child)
        })
}
