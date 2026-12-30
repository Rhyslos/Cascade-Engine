//! The Area card in a 3D level, adding one, and how its room shows in the view.

use super::Editor;
use super::cards3d::colour_field;
use super::properties::{Pending, Picked};
use super::view3d::{View3, line3};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::widgets;
use eframe::egui::{self, Color32};
use game::areas::{HARDEST, MOST, What};
use game::areas3::{Area3, CLEARS, HIGHEST_WAVES, LONGS};
use game::in3d::{In3d, Place3, SIZES, along};
use game::world::World;

/// What an area may do, the one asked for most first.
pub(super) const ALL: [What; 7] = [
    What::Water,
    What::Wind,
    What::Gravity,
    What::Pull,
    What::Slow,
    What::Opening,
    What::Notices,
];

/// What each does, on the card.
fn about(does: What) -> &'static str {
    match does {
        What::Water => {
            "Floats what weighs less than it does: half as heavy floats half under. Its top is the surface."
        }
        What::Wind => "Blows bodies along by the side they turn to it, the light ones most.",
        What::Gravity => {
            "Bodies in it fall this way instead. 0, 0, 0 is weightless, and the world's own is 0, -20, 0."
        }
        What::Pull => "Pulls to its middle, or pushes away with a strength under 0.",
        What::Slow => "Slows whatever goes through it.",
        What::Opening => {
            "A hole or a door water runs through, from what's behind it to what's ahead: tanks, a ship's hold, the sea or the air."
        }
        What::Notices => {
            "Does nothing by itself: code hears what comes in and goes out, as of every area."
        }
    }
}

/// `own` with what changed from `before` to `after`: sizes `dragged` change as
/// much.
pub(super) fn carry(own: &mut Area3, before: &Area3, after: &Area3, dragged: bool) {
    if after.does != before.does {
        *own = Area3 {
            size: own.size,
            ..after.clone()
        };
        return;
    }
    for n in 0..3 {
        if after.size[n] != before.size[n] {
            own.size[n] = if dragged {
                (own.size[n] + after.size[n] - before.size[n]).clamp(SIZES[0], SIZES[1])
            } else {
                after.size[n]
            };
        }
        if after.way[n] != before.way[n] {
            own.way[n] = after.way[n];
        }
    }
    macro_rules! carry {
        ($($field:ident)+) => { $(
            if after.$field != before.$field {
                own.$field = after.$field;
            }
        )+ };
    }
    carry!(strength round reach adds heavy waves long heading full lid colour clear foam ripples layers ball off);
    if after.splash != before.splash {
        own.splash.clone_from(&after.splash);
    }
}

/// Draws the room of `area`, standing at `place`, and which way it goes.
pub(super) fn draw(
    painter: &egui::Painter,
    view: &View3,
    place: &Place3,
    area: &Area3,
    ink: Color32,
) {
    let [w, mut h, d] = area.size;
    if area.is_ball() {
        h = w;
        draw_ball(painter, view, place, 0.5 * w, ink);
    }
    let corner = |n: usize| {
        let share = |bit: usize| (n >> bit & 1) as f32;
        place.point([(share(0) - 0.5) * w, share(1) * h, (share(2) - 0.5) * d])
    };
    for n in 0..8 {
        for bit in 0..3 {
            if n >> bit & 1 == 0 && !area.is_ball() {
                line3(painter, view, [corner(n), corner(n | 1 << bit)], ink);
            }
        }
    }
    let long = game::in3d::length(area.way);
    if long > 0.0 && matches!(area.does, What::Wind | What::Water | What::Gravity) {
        let from = place.point([0.0, h * 0.5, 0.0]);
        let way = place.turn.turn(area.way.map(|v| v / long));
        let far = 0.4 * w.min(d) * place.size;
        let to = along(from, way, far);
        line3(painter, view, [from, to], ink);
        let side = view.eye.ways[2];
        let across = game::in3d::cross(way, side);
        for turn in [1.0, -1.0] {
            let back = along(along(to, way, -0.2 * far), across, 0.12 * far * turn);
            line3(painter, view, [to, back], ink);
        }
    }
}

/// Draws three rings round a ball `round` big, standing at `place`.
fn draw_ball(painter: &egui::Painter, view: &View3, place: &Place3, round: f32, ink: Color32) {
    const SIDES: u32 = 48;
    let way = |n: u32| {
        let turn = game::in3d::Turn3::from_degrees([0.0, 360.0 * n as f32 / SIDES as f32, 0.0]);
        [turn.0[2][0] * round, turn.0[2][2] * round]
    };
    for n in 0..SIDES {
        let ([a, b], [c, d]) = (way(n), way(n + 1));
        for ends in [
            [[a, 0.0, b], [c, 0.0, d]],
            [[a, b, 0.0], [c, d, 0.0]],
            [[0.0, a, b], [0.0, c, d]],
        ] {
            let ends = ends.map(|p| place.point(along(p, [0.0, round, 0.0], 1.0)));
            line3(painter, view, ends, ink);
        }
    }
}

/// The card's numbers, each a row.
struct Rows<'a> {
    pending: &'a mut Pending,
    picked: &'a Picked,
    holding: bool,
}

impl Rows<'_> {
    fn number(
        &mut self,
        ui: &mut egui::Ui,
        (label, unit): (&str, &'static str),
        value: &mut f32,
        range: [f32; 2],
    ) {
        fields::row(ui, label, |ui| {
            let number = Number {
                range: f64::from(range[0])..=f64::from(range[1]),
                speed: 0.05,
                ..Number::default()
            }
            .unit(unit);
            let r = fields::number_box(ui, &format!("Area {label}"), value, &number, f32::INFINITY);
            self.holding |= self.pending.note(&r, || self.picked.change("area"));
        });
    }

    fn three(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        axes: [(Axis, &str); 3],
        value: &mut [f32; 3],
        range: [f32; 2],
    ) {
        fields::row(ui, label, |ui| {
            let width = fields::share_of(ui, 3);
            for (n, (axis, way)) in axes.into_iter().enumerate() {
                let number = Number {
                    range: f64::from(range[0])..=f64::from(range[1]),
                    speed: 0.05,
                    ..Number::default()
                }
                .on(axis);
                let name = format!("Area {label} {way}");
                let r = fields::number_box(ui, &name, &mut value[n], &number, width);
                self.holding |= self.pending.note(&r, || self.picked.change("area"));
            }
        });
    }
}

impl Editor {
    /// The Area card of what's picked. Whether a field's held.
    pub(super) fn area_card3(
        &mut self,
        ui: &mut egui::Ui,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let (layers, moments) = (self.layer_names(), self.moment_choices());
        let joins = joins(&self.world, picked);
        let Some(area) = now.area.as_deref_mut() else {
            return false;
        };
        let mut rows = Rows {
            pending: &mut self.pending,
            picked,
            holding: false,
        };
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
            |ui| area_rows(ui, &mut rows, area, (&layers, &moments, &joins)),
        );
        let holding = rows.holding;
        if remove.get() {
            now.area = None;
            self.pending.step = Some(picked.change("area"));
        }
        holding
    }

    /// Adds an area that does `does`, standing where the view looks.
    pub(super) fn add_area3(&mut self, does: What) {
        let made = In3d {
            area: Some(Box::new(Area3::new(does))),
            ..In3d::at(self.new_place3())
        };
        let name = match does {
            What::Slow => "ThickAir",
            What::Notices => "Zone",
            What::Opening => "Hole",
            other => other.name(),
        };
        self.add3(name, "Add an area", made);
    }
}

/// What the opening that's picked is between, in words.
fn joins(world: &World, picked: &Picked) -> String {
    let [id] = picked.ids.as_slice() else {
        return String::new();
    };
    let Some(sides) = world.joins3(*id) else {
        return String::new();
    };
    let [behind, ahead] = sides.map(|id| {
        let whose = id.and_then(|id| world.get(id));
        whose.map_or("the air", |e| e.name.as_str())
    });
    if sides[0] == sides[1] {
        return format!("Nothing runs through it: it has {behind} on both sides.");
    }
    format!("Behind it is {behind}, and ahead of it {ahead}.")
}

fn area_rows(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    area: &mut Area3,
    (layers, moments, joins): (&[String], &[(String, String)], &str),
) {
    fields::row(ui, "Does", |ui| {
        let mut at = ALL.iter().position(|d| *d == area.does).unwrap_or(0);
        let names = ALL.map(What::name);
        if fields::dropdown(ui, "Area does", &mut at, &names, f32::INFINITY) {
            *area = Area3 {
                size: area.size,
                ..Area3::new(ALL[at])
            };
            rows.pending.step = Some(rows.picked.change("area"));
        }
    });
    widgets::sentence(ui, about(area.does));
    if area.is_ball() {
        rows.number(ui, ("Room", " m across"), &mut area.size[0], SIZES);
    } else {
        let sides = [(Axis::W, "wide"), (Axis::H, "high"), (Axis::D, "deep")];
        rows.three(ui, "Room", sides, &mut area.size, SIZES);
    }
    if !matches!(area.does, What::Water | What::Opening) {
        let r = fields::checkbox_row(ui, "A ball", &mut area.ball);
        rows.pending.note(&r, || rows.picked.change("area"));
    }
    let ways = [(Axis::X, "across"), (Axis::Y, "up"), (Axis::Z, "forward")];
    let any = [-HARDEST, HARDEST];
    match area.does {
        What::Water => {
            rows.number(ui, ("Heavy", " t/m³"), &mut area.heavy, [0.0, MOST]);
            rows.three(ui, "Flows", ways, &mut area.way, any);
            rows.number(ui, ("Thick", ""), &mut area.strength, [0.0, MOST]);
            let mut is_tank = area.full.is_some();
            let r = fields::checkbox_row(ui, "Only so much", &mut is_tank);
            if r.changed() {
                area.full = is_tank.then_some(0.5);
            }
            rows.pending.note(&r, || rows.picked.change("area"));
            if let Some(full) = &mut area.full {
                let mut share = *full * 100.0;
                rows.number(ui, ("Full", "%"), &mut share, [0.0, 100.0]);
                if share != *full * 100.0 {
                    *full = share / 100.0;
                }
                fields::row(ui, "Lid", |ui| {
                    let label = "Nothing gets over its rim";
                    let r = fields::checkbox_words(ui, "Area has a lid", label, &mut area.lid);
                    rows.pending.note(&r, || rows.picked.change("area"));
                });
                widgets::sentence(
                    ui,
                    "Other water stays out of it: in something with a Body, it's a hold that floats it by its air.",
                );
            } else {
                rows.number(
                    ui,
                    ("Waves", " m high"),
                    &mut area.waves,
                    [0.0, HIGHEST_WAVES],
                );
            }
            if area.waves > 0.0 && area.full.is_none() {
                rows.number(ui, ("Long", " m"), &mut area.long, LONGS);
                rows.number(ui, ("Head", "°"), &mut area.heading, [-360.0, 360.0]);
                let most = area.highest_waves();
                if area.waves > most + 0.005 {
                    let words = format!(
                        "Waves this long break when they're higher than {:.2} m, so that's how high they get.",
                        most
                    );
                    widgets::sentence(ui, &words);
                }
            }
            let was = area.splash.clone();
            super::materials::file_row(ui, "Splash", &mut area.splash, moments);
            if area.splash != was {
                rows.pending.step = Some(rows.picked.change("area"));
            }
            fields::row(ui, "Colour", |ui| {
                let changed = || {
                    rows.pending.step = Some(rows.picked.change("area"));
                };
                rows.holding |=
                    colour_field(ui, "Water's colour", &mut area.colour, false, changed);
            });
            rows.number(ui, ("Clear to", " m"), &mut area.clear, CLEARS);
            for (label, value) in [("Foam", &mut area.foam), ("Ripples", &mut area.ripples)] {
                let r = super::material_page::slid(ui, label, value, 1.0);
                rows.holding |= rows.pending.note(&r, || rows.picked.change("area"));
            }
        }
        What::Wind => {
            rows.three(ui, "Goes", ways, &mut area.way, any);
            rows.number(ui, ("Strong", ""), &mut area.strength, [0.0, HARDEST]);
        }
        What::Gravity => {
            rows.three(ui, "Falls", ways, &mut area.way, any);
            fields::row(ui, "On top", |ui| {
                let label = "Of the world's gravity";
                let r = fields::checkbox_words(ui, "Area on top", label, &mut area.adds);
                rows.pending.note(&r, || rows.picked.change("area"));
            });
        }
        What::Pull => {
            rows.number(ui, ("Pulls", ""), &mut area.strength, any);
            rows.number(ui, ("Takes round", ""), &mut area.round, any);
            rows.number(ui, ("Fades by", " m"), &mut area.reach, [0.0, SIZES[1]]);
        }
        What::Slow => rows.number(ui, ("Slows", ""), &mut area.strength, [0.0, HARDEST]),
        What::Opening => widgets::sentence(ui, joins),
        What::Notices => {}
    }
    fields::row(ui, "Layers", |ui| {
        if fields::layers(ui, &mut area.layers, layers) {
            rows.pending.step = Some(rows.picked.change("area's layers"));
        }
    });
    fields::row(ui, "On", |ui| {
        let mut on = !area.off;
        let r = fields::checkbox_words(ui, "Area is on", "Does it now", &mut on);
        area.off = !on;
        rows.pending.note(&r, || rows.picked.change("area"));
    });
}

#[cfg(test)]
#[path = "area_card3d_tests.rs"]
mod tests;
