//! The Trace card, in Properties: a line from an entity that says what's
//! first in its way, drawn in the view with where it stops.

use super::Editor;
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use game::colliders::BIGGEST;
use game::traces::Trace;
use game::world::{EntityId, World};

/// The Trace card of the entity `id`, if it has a Trace (or one is being
/// added): where it goes from and to, how wide it is, its layers and
/// whether it's on. Gives back the step's name when something changed.
pub(super) fn trace_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    layer_names: &[String],
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.trace.as_deref().cloned();
    let mut trace = before.clone();
    let mut holding = false;
    let whose = || format!("Change {name}'s Trace");
    match &mut trace {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Trace",
                |ui| {
                    if widgets::menu_row(ui, "Remove the Trace", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    let far = f64::from(BIGGEST);
                    for (row, end) in [("From", &mut shown.from), ("To", &mut shown.to)] {
                        fields::row(ui, row, |ui| {
                            let width = fields::share_of(ui, 2);
                            let axes = [(Axis::X, "across"), (Axis::Y, "up")];
                            for ((axis, way), value) in axes.into_iter().zip(end) {
                                let number = Number {
                                    range: -far..=far,
                                    ..Number::default()
                                }
                                .on(axis);
                                let label = format!("Trace {row} {way}");
                                let r = fields::number_box(ui, &label, value, &number, width);
                                holding |= pending.note(&r, whose);
                            }
                        });
                    }
                    fields::row(ui, "Radius", |ui| {
                        let number = Number {
                            range: 0.0..=far,
                            ..Number::default()
                        };
                        let r = fields::number_box(
                            ui,
                            "Trace radius",
                            &mut shown.reach,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, whose);
                    });
                    fields::row(ui, "Layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose());
                        }
                    });
                    let r = fields::checkbox_row(ui, "Meets zones too", &mut shown.zones);
                    pending.note(&r, whose);
                    let mut on = !shown.off;
                    let r = fields::checkbox_row(ui, "On", &mut on);
                    pending.note(&r, whose);
                    shown.off = !on;
                    widgets::sentence(
                        ui,
                        "A line that says what's first in its way: ground ahead, someone in sight. Game code asks it with entity.trace(). With a radius, it's as wide as a ball.",
                    );
                },
            );
            if remove_asked.get() {
                trace = None;
                pending.step = Some(format!("Remove {name}'s Trace"));
            }
        }
        None if add => {
            trace = Some(Trace::default());
            pending.step = Some(format!("Give {name} a Trace"));
        }
        None => {}
    }
    if trace != before {
        world.get_mut(id)?.trace = trace.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

impl Editor {
    /// The Traces of the entities `seen`, over the view: red up to what's
    /// met, with a dot there, green to the end when nothing is; fainter when
    /// not picked.
    pub(super) fn trace_marks(&mut self, ui: &egui::Ui, view: &View, seen: &[EntityId]) {
        let painter = ui.painter().with_clip_rect(view.picture);
        let per_unit = self.pixels.per_unit;
        for id in seen {
            let trace = self.world.get(*id).and_then(|e| e.trace.as_deref());
            let Some(trace) = trace.cloned() else {
                continue;
            };
            let Some(placed) = self.world.world_transform(*id) else {
                continue;
            };
            let (from, to, reach) = trace.placed(&placed);
            let hit = self.world.traced(*id, per_unit);
            let faint = if self.selection.has(*id) { 1.0 } else { 0.5 };
            let shade = |c: egui::Color32| c.gamma_multiply(if trace.off { 0.25 } else { faint });
            let long = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
            let part = hit.map_or(1.0, |h| h.distance / long.max(f32::EPSILON));
            let stop = [0, 1].map(|n| from[n] + (to[n] - from[n]) * part);
            let line = Stroke::new(
                1.5,
                shade(if hit.is_some() {
                    colour::ERROR
                } else {
                    colour::SUCCESS
                }),
            );
            let ends = [from, stop].map(|p| view.screen_of(p));
            painter.line_segment(ends, line);
            if let Some(hit) = hit {
                painter.circle_filled(view.screen_of(hit.point), 3.0, line.color);
                let rest = [view.screen_of(stop), view.screen_of(to)];
                let quiet = Stroke::new(1.0, shade(colour::TEXT_META));
                painter.extend(egui::Shape::dashed_line(&rest, quiet, 4.0, 4.0));
            }
            if reach > 0.0 {
                let side = view.screen_of([from[0] + reach, from[1]]);
                let wide = (side - ends[0]).length();
                for end in ends {
                    painter.circle_stroke(end, wide, line);
                }
            }
        }
    }
}
