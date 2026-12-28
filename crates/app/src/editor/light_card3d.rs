//! The Light card of something in a 3D level, and how far it shines, drawn round it
//! while it's picked.

use super::Editor;
use super::properties::Picked;
use super::view3d::{View3, line3};
use crate::ui::fields::{self, Number};
use crate::ui::widgets;
use eframe::egui::{self, Color32};
use game::in3d::{In3d, Place3, along};
use game::lamps3::{BRIGHTEST, CONES, FURTHEST3, Light3};

/// `own` with what changed from `before` to `after`.
pub(super) fn carry(own: &mut Light3, before: &Light3, after: &Light3) {
    macro_rules! carry {
        ($($field:ident)+) => { $(
            if after.$field != before.$field {
                own.$field = after.$field;
            }
        )+ };
    }
    carry!(bright reach colour cone soft flickers no_shadow off);
}

impl Editor {
    /// The Light card: whether a field's held.
    pub(super) fn lamp_card3(
        &mut self,
        ui: &mut egui::Ui,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let pending = &mut self.pending;
        let Some(light) = &mut now.light else {
            return false;
        };
        let mut holding = false;
        let remove = std::cell::Cell::new(false);
        let step = || picked.change("light");
        fields::card_folding(
            ui,
            "Light",
            |ui| {
                if widgets::menu_row(ui, "Remove the light", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                fields::row(ui, "Shines", |ui| {
                    let mut chosen = usize::from(light.cone.is_some());
                    let words = ["All round", "In a cone"];
                    if fields::dropdown(ui, "Shines", &mut chosen, &words, f32::INFINITY) {
                        light.cone = (chosen == 1).then_some(50.0);
                        pending.step = Some(step());
                    }
                });
                let mut number = |ui: &mut egui::Ui, name: &str, value: &mut f32, is: Number| {
                    fields::row(ui, name, |ui| {
                        let label = format!("Light: {name}");
                        let r = fields::number_box(ui, &label, value, &is, f32::INFINITY);
                        holding |= pending.note(&r, step);
                    });
                };
                if let Some(cone) = &mut light.cone {
                    let wide = Number {
                        range: f64::from(CONES[0])..=f64::from(CONES[1]),
                        speed: 0.5,
                        decimals: 0,
                        ..Number::default()
                    };
                    number(ui, "Wide", cone, wide.unit("°"));
                    let soft = Number {
                        range: 0.0..=1.0,
                        speed: 0.01,
                        ..Number::default()
                    };
                    number(ui, "Soft edge", &mut light.soft, soft);
                }
                let bright = Number {
                    range: 0.0..=f64::from(BRIGHTEST),
                    speed: 0.02,
                    ..Number::default()
                };
                number(ui, "Brightness", &mut light.bright, bright);
                let reach = Number {
                    range: 0.0..=f64::from(FURTHEST3),
                    speed: 0.05,
                    ..Number::default()
                };
                number(ui, "Reaches", &mut light.reach, reach.unit(" m"));
                fields::row(ui, "Colour", |ui| {
                    let [r, g, b] = light.colour;
                    let mut rgba = [r, g, b, 1.0];
                    let (changed, held) =
                        fields::colour_box(ui, "Light's colour", &mut rgba, false);
                    if changed {
                        light.colour = [rgba[0], rgba[1], rgba[2]];
                        pending.step = Some(step());
                    }
                    holding |= held;
                });
                let mut throws = !light.no_shadow;
                let r = fields::checkbox_row(ui, "Throws shadows", &mut throws);
                light.no_shadow = !throws;
                pending.note(&r, step);
                let r = fields::checkbox_row(ui, "Flickers", &mut light.flickers);
                pending.note(&r, step);
                let mut lit = !light.off;
                let r = fields::checkbox_row(ui, "Lit as the level starts", &mut lit);
                light.off = !lit;
                pending.note(&r, step);
            },
        );
        if remove.get() {
            now.light = None;
            self.pending.step = Some(picked.change("parts"));
        }
        holding
    }
}

/// How many lines a ring is drawn in.
const ROUND: usize = 48;

/// How far `light`, standing at `place`, shines.
pub(super) fn draw(
    painter: &egui::Painter,
    view: &View3,
    place: &Place3,
    light: &Light3,
    ink: Color32,
) {
    let [right, up, ahead] = place.turn.0;
    let reach = light.reach * place.size;
    let ring = |middle, a, b, round: f32| {
        let at = |n: usize| {
            let (sin, cos) = (n as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
            along(along(middle, a, cos * round), b, sin * round)
        };
        for n in 0..ROUND {
            line3(painter, view, [at(n), at(n + 1)], ink);
        }
    };
    let Some(cone) = light.cone else {
        ring(place.at, right, up, reach);
        ring(place.at, right, ahead, reach);
        ring(place.at, up, ahead, reach);
        return;
    };
    let (sin, cos) = (cone.to_radians() / 2.0).sin_cos();
    let middle = along(place.at, ahead, reach * cos);
    ring(middle, right, up, reach * sin);
    for (way, by) in [(right, 1.0), (right, -1.0), (up, 1.0), (up, -1.0)] {
        let edge = along(middle, way, by * reach * sin);
        line3(painter, view, [place.at, edge], ink);
    }
}
