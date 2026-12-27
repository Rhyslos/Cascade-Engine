//! The Area card, in Properties: what a zone does to what's in it, wind,
//! gravity, a pull, thick air or water; and how areas show in the view.

use super::Editor;
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use game::areas::{HARDEST, MOST, What, ZoneArea};
use game::world::{EntityId, World};
use game::zones::Zone;

/// What each kind of area does, on the card.
fn about(does: What) -> &'static str {
    match does {
        What::Notices | What::Opening => "Only notices what comes in and goes out.",
        What::Wind => {
            "Blows bodies along by the side they turn to it, and characters too. It never blows anything faster than itself."
        }
        What::Gravity => {
            "Things in it fall this way instead. [0, 0] is weightless, and the world's own is [0, -50] unless it's set."
        }
        What::Pull => "Pulls to its point as gravity does, or pushes away with a strength under 0.",
        What::Slow => "Slows whatever goes through it, as mud or thick air does.",
        What::Water => {
            "Floats what weighs less than it does: half as heavy floats half under. A character swims in it, a jump being a stroke."
        }
    }
}

/// The names a card needs from the project.
pub(super) struct Names<'n> {
    pub(super) tags: &'n [String],
    pub(super) materials: &'n [String],
    pub(super) moments: &'n [(String, String)],
}

/// The Area card of the entity `id`, if its zone is one (or one is being
/// added). Gives back the step's name when something changed.
pub(super) fn area_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    names: &Names,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    if add {
        let zone = &mut world.get_mut(id)?.zone;
        let zone = zone.get_or_insert_with(|| Zone {
            shape: game::zones::ZoneShape::Box {
                size: [6.0, 4.0],
                offset: [0.0, 2.0],
            },
            ..Zone::default()
        });
        zone.area.get_or_insert_with(Box::default);
        return Some(format!("Make {name} an area"));
    }
    let before = entity.zone.as_ref()?.area.as_deref().cloned()?;
    let mut shown = before.clone();
    let mut holding = false;
    let whose = || format!("Change {name}'s area");
    let remove = std::cell::Cell::new(false);
    fields::card_folding(
        ui,
        "Area",
        |ui| {
            if widgets::menu_row(ui, "Remove the area", "").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| holding = rows(ui, pending, &mut shown, names, &whose),
    );
    if remove.get() {
        world.get_mut(id)?.zone.as_mut()?.area = None;
        pending.step = Some(format!("Remove {name}'s area"));
    } else if shown != before {
        world.get_mut(id)?.zone.as_mut()?.area = Some(Box::new(shown));
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A row with one number in it: whether it's being held.
fn number(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    label: &str,
    value: &mut f32,
    (range, unit): ([f32; 2], &'static str),
    whose: &dyn Fn() -> String,
) -> bool {
    fields::row(ui, label, |ui| {
        let number = Number {
            range: f64::from(range[0])..=f64::from(range[1]),
            speed: 0.05,
            ..Number::default()
        }
        .unit(unit);
        let r = fields::number_box(ui, &format!("Area {label}"), value, &number, f32::INFINITY);
        pending.note(&r, whose)
    })
}

/// A row with a way across and up: whether it's being held.
fn way(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    label: &str,
    value: &mut [f32; 2],
    whose: &dyn Fn() -> String,
) -> bool {
    fields::row(ui, label, |ui| {
        let width = fields::share_of(ui, 2);
        let mut holding = false;
        for ((axis, side), v) in [(Axis::X, "across"), (Axis::Y, "up")]
            .into_iter()
            .zip(value)
        {
            let number = Number {
                range: -f64::from(HARDEST)..=f64::from(HARDEST),
                ..Number::default()
            }
            .on(axis);
            let r = fields::number_box(ui, &format!("Area {label} {side}"), v, &number, width);
            holding |= pending.note(&r, whose);
        }
        holding
    })
}

/// The card's rows: whether a number's being held.
fn rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut ZoneArea,
    names: &Names,
    whose: &dyn Fn() -> String,
) -> bool {
    let mut holding = false;
    let kinds = What::ALL.map(What::name);
    let at = What::ALL.iter().position(|w| *w == shown.does).unwrap_or(0);
    let mut chosen = at;
    fields::row(ui, "Does", |ui| {
        fields::dropdown(ui, "Area does", &mut chosen, &kinds, f32::INFINITY);
    });
    if chosen != at {
        *shown = ZoneArea {
            tags: std::mem::take(&mut shown.tags),
            material: std::mem::take(&mut shown.material),
            not_characters: shown.not_characters,
            off: shown.off,
            ..ZoneArea::new(What::ALL[chosen])
        };
        pending.step = Some(whose());
    }
    widgets::sentence(ui, about(shown.does));
    let far = game::zones::BIGGEST_ZONE;
    match shown.does {
        What::Notices | What::Opening => {}
        What::Wind => {
            holding |= way(ui, pending, "Speed", &mut shown.way, whose);
            let strong = ([0.0, MOST], " × air");
            holding |= number(ui, pending, "Strength", &mut shown.strength, strong, whose);
        }
        What::Gravity => {
            holding |= way(ui, pending, "Pulls", &mut shown.way, whose);
            let r = fields::checkbox_row(ui, "On top of what's there", &mut shown.adds);
            pending.note(&r, whose);
            if !shown.adds {
                fields::row(ui, "Goes first", |ui| {
                    let number = Number::whole(-100.0, 100.0);
                    let first = &mut shown.first;
                    let r = fields::number_box(ui, "Goes first", first, &number, f32::INFINITY);
                    holding |= pending.note(&r, whose);
                });
                widgets::sentence(
                    ui,
                    "Where two of these lie over each other, the higher is felt.",
                );
            }
        }
        What::Pull => {
            let hard = ([-HARDEST, HARDEST], "");
            holding |= number(ui, pending, "Strength", &mut shown.strength, hard, whose);
            holding |= number(ui, pending, "Round it", &mut shown.round, hard, whose);
            holding |= way(ui, pending, "To", &mut shown.at, whose);
            let reach = ([0.0, far], " units");
            holding |= number(ui, pending, "Fades by", &mut shown.reach, reach, whose);
            widgets::sentence(ui, "0 never fades. Its point is dragged in the view.");
        }
        What::Slow => {
            let slows = ([0.0, MOST], " a second");
            holding |= number(ui, pending, "Slows", &mut shown.strength, slows, whose);
        }
        What::Water => {
            let heavy = ([0.0, MOST], " a square");
            holding |= number(ui, pending, "Weighs", &mut shown.heavy, heavy, whose);
            holding |= way(ui, pending, "Current", &mut shown.way, whose);
            let thick = ([0.0, MOST], " a second");
            holding |= number(ui, pending, "Thick", &mut shown.strength, thick, whose);
            let was = shown.splash.clone();
            super::materials::file_row(ui, "Splash", &mut shown.splash, names.moments);
            if shown.splash != was {
                pending.step = Some(whose());
            }
            holding |= water_look(ui, pending, shown, whose);
        }
    }
    if shown.does != What::Water {
        fields::group_heading(ui, "Comes and goes");
        let varies = ([0.0, 1.0], "");
        holding |= number(ui, pending, "Varies", &mut shown.varies, varies, whose);
        if shown.varies > 0.0 {
            let gusts = ([0.05, 600.0], " s");
            holding |= number(ui, pending, "A gust takes", &mut shown.gusts, gusts, whose);
        }
    }
    fields::group_heading(ui, "What it moves");
    let mut also = !shown.not_characters;
    let r = fields::checkbox_row(ui, "Characters too", &mut also);
    pending.note(&r, whose);
    shown.not_characters = !also;
    fields::row(ui, "Only tagged", |ui| {
        let none = "No other tags in the project";
        let change = super::tags::names_row(ui, &shown.tags, names.tags, "+ Tag", none, None);
        if let Some((tag, on)) = change {
            shown.tags.retain(|t| *t != tag);
            if on {
                shown.tags.push(tag);
            }
            pending.step = Some(whose());
        }
    });
    let any = "Anything";
    if super::materials::material_row(ui, &mut shown.material, names.materials, any) {
        pending.step = Some(whose());
    }
    let mut on = !shown.off;
    let r = fields::checkbox_row(ui, "On", &mut on);
    pending.note(&r, whose);
    shown.off = !on;
    holding
}

/// How water's drawn: whether a number's being held.
fn water_look(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut ZoneArea,
    whose: &dyn Fn() -> String,
) -> bool {
    let mut holding = false;
    let mut seen = shown.drawn.is_some();
    let r = fields::checkbox_row(ui, "Drawn, with ripples", &mut seen);
    pending.note(&r, whose);
    if seen != shown.drawn.is_some() {
        shown.drawn = seen.then(game::ripples::Drawn::default);
    }
    let Some(drawn) = &mut shown.drawn else {
        return holding;
    };
    for (label, colour) in [("Colour", &mut drawn.colour), ("Its top", &mut drawn.top)] {
        fields::row(ui, label, |ui| {
            let (changed, held) = fields::colour_box(ui, label, colour, false);
            if changed {
                pending.step = Some(whose());
            }
            holding |= held;
        });
    }
    let small = ([0.0, 10.0], " units");
    holding |= number(ui, pending, "Top's line", &mut drawn.line, small, whose);
    holding |= number(ui, pending, "Waves", &mut drawn.waves, small, whose);
    holding
}

/// The point the pull of `id` goes to, from its entity's place, if it has
/// one.
pub(super) fn pulls_to(world: &World, id: EntityId) -> Option<[f32; 2]> {
    let area = world.get(id)?.zone.as_ref()?.area.as_deref()?;
    (area.does == What::Pull).then_some(area.at)
}

impl Editor {
    /// What the areas among the entities `seen` do, over the view: arrows the
    /// way things go, waves at the top of water, rings round a pull's point.
    pub(super) fn area_marks(&self, ui: &egui::Ui, view: &View, seen: &[EntityId]) {
        let painter = ui.painter().with_clip_rect(view.picture);
        for id in seen {
            let Some(zone) = self.world.get(*id).and_then(|e| e.zone.as_ref()) else {
                continue;
            };
            let Some(area) = zone.area.as_deref() else {
                continue;
            };
            let Some(placed) = self.world.world_transform(*id) else {
                continue;
            };
            let Some([low, high]) = zone.area(&placed) else {
                continue;
            };
            let seen_as = zone.placed(&placed);
            let ink = colour::ZONE.gamma_multiply(match (area.off, self.selection.has(*id)) {
                (true, _) => 0.2,
                (_, true) => 0.9,
                _ => 0.45,
            });
            let line = Stroke::new(1.25, ink);
            let turned = |way: [f32; 2]| {
                let (sin, cos) = placed.rotation.sin_cos();
                egui::vec2(cos * way[0] - sin * way[1], -(sin * way[0] + cos * way[1]))
            };
            // As many arrows as fit without crowding.
            let size = [high[0] - low[0], high[1] - low[1]];
            let on_screen = [0, 1].map(|n| {
                let end = [
                    low[0] + if n == 0 { size[0] } else { 0.0 },
                    low[1] + if n == 1 { size[1] } else { 0.0 },
                ];
                view.screen_of(low).distance(view.screen_of(end))
            });
            let count = on_screen.map(|long| ((long / 40.0) as usize).clamp(1, 12));
            let places = (0..count[0]).flat_map(|x| (0..count[1]).map(move |y| [x, y]));
            let places = places
                .map(|at| [0, 1].map(|n| low[n] + size[n] * (at[n] as f32 + 0.5) / count[n] as f32))
                .filter(|p| seen_as.contains(*p));
            let point = placed.then(&game::world::Transform::at(area.at)).position;
            match area.does {
                What::Notices | What::Opening => {}
                What::Wind | What::Gravity => {
                    for p in places {
                        arrow(&painter, view.screen_of(p), turned(area.way), line);
                    }
                }
                What::Pull => {
                    let middle = view.screen_of(point);
                    for p in places {
                        let from = view.screen_of(p);
                        let to = (middle - from) * area.strength.signum();
                        arrow(&painter, from, to, line);
                    }
                    painter.circle_stroke(middle, 5.0, line);
                    if area.reach > 0.0 {
                        let edge = view.screen_of([point[0] + area.reach, point[1]]);
                        painter.circle_stroke(middle, middle.distance(edge), Stroke::new(1.0, ink));
                    }
                }
                What::Slow => {
                    for p in places {
                        painter.circle_filled(view.screen_of(p), 1.5, ink);
                    }
                }
                What::Water => {
                    let [from, to] = [[low[0], high[1]], high].map(|p| view.screen_of(p));
                    let steps = ((to.x - from.x) / 4.0).clamp(2.0, 400.0) as usize;
                    let wave = (0..=steps).map(|n| {
                        let x = from.x + (to.x - from.x) * n as f32 / steps as f32;
                        egui::pos2(x, from.y + (n as f32 * 0.8).sin() * 2.0)
                    });
                    painter.add(egui::Shape::line(wave.collect(), line));
                    if area.way != [0.0, 0.0] {
                        for p in places {
                            arrow(&painter, view.screen_of(p), turned(area.way), line);
                        }
                    }
                }
            }
        }
    }
}

/// A small arrow with its middle at `at`, pointing `way`; a dot for no way.
fn arrow(painter: &egui::Painter, at: egui::Pos2, way: egui::Vec2, line: Stroke) {
    if way.length() < 0.01 {
        painter.circle_filled(at, 1.5, line.color);
        return;
    }
    let way = way.normalized();
    let tip = at + way * 8.0;
    painter.line_segment([at - way * 8.0, tip], line);
    for side in [way.rot90(), -way.rot90()] {
        painter.line_segment([tip, tip - way * 4.0 + side * 3.0], line);
    }
}

#[cfg(test)]
#[path = "area_card_tests.rs"]
mod tests;
