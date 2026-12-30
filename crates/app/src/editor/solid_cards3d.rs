//! What makes something in a 3D level solid and what makes it fall: its
//! Collider and Body cards; and the Trace card, that says what's in its way.

use super::Editor;
use super::properties::{Pending, Picked};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui;
use game::body::{FASTEST, HEAVIEST, MOST_GRAVITY, MOST_SLOWING, Moves};
use game::in3d::{In3d, SIZES, Shape3};
use game::pointing3::Trace3;
use game::solid3::{Body3, Collider3, HEAVY, MOST_GRIP};
use game::world::World;

/// The lightest a weight typed on the card may be, in tonnes.
const LIGHTEST: f32 = 0.0001;
/// How hard what can be held up pushes as made, in tonnes held up.
const STRONG: f32 = 2.0;
/// How many pieces a model's first cut into, at most.
pub(super) const FEW: u8 = 16;
/// How long until the card looks again whether a model's cut.
pub(super) const STILL_CUTTING: std::time::Duration = std::time::Duration::from_millis(100);

/// What each way of moving means, under the switch.
fn about(moves: Moves) -> &'static str {
    match moves {
        Moves::Falls => "Falls and is pushed about by what it meets.",
        Moves::ByHand => "Moved by code: it pushes what's in its way, and nothing pushes it.",
        Moves::Still => "Never moves: others land on it and bump into it.",
    }
}

/// A weight in tonnes, in words: "250 kg", "1.2 t".
pub(super) fn weight_words(tonnes: f32) -> String {
    let (number, unit) = if tonnes < 1.0 {
        (tonnes * 1000.0, "kg")
    } else {
        (tonnes, "t")
    };
    let places = if number < 10.0 {
        2
    } else if number < 100.0 {
        1
    } else {
        0
    };
    let written = format!("{number:.places$}");
    let written = if written.contains('.') {
        written.trim_end_matches('0').trim_end_matches('.')
    } else {
        &written
    };
    format!("{written} {unit}")
}

/// Whether what's shown differs among those picked, told by `value`.
fn differs<T: PartialEq>(
    world: &World,
    picked: &Picked,
    value: impl Fn(&In3d) -> Option<T>,
) -> bool {
    let mut all = picked.ids.iter().filter_map(|id| value(world.in3d(*id)?));
    let first = all.next();
    all.any(|v| Some(v) != first)
}

/// A card's rows, and what's changed with them.
pub(super) struct Rows<'a> {
    pending: &'a mut Pending,
    picked: &'a Picked,
    holding: bool,
}

impl<'a> Rows<'a> {
    pub(super) fn new(pending: &'a mut Pending, picked: &'a Picked) -> Self {
        Self {
            pending,
            picked,
            holding: false,
        }
    }

    /// Notes whether a field made elsewhere is held.
    pub(super) fn hold(&mut self, held: bool) {
        self.holding |= held;
    }

    /// Whether a field's held.
    pub(super) fn holding(&self) -> bool {
        self.holding
    }

    /// Notes a change made with `r`, to `what`.
    pub(super) fn note(&mut self, r: &egui::Response, what: &str) {
        self.holding |= self.pending.note(r, || self.picked.change(what));
    }

    /// Notes a finished change to `what`.
    pub(super) fn step(&mut self, what: &str) {
        self.pending.step = Some(self.picked.change(what));
    }

    /// One number's row: its label, unit and what a change is called.
    pub(super) fn number(
        &mut self,
        ui: &mut egui::Ui,
        (label, unit, what): (&str, &'static str, &str),
        value: &mut f32,
        range: [f32; 2],
        mixed: bool,
    ) {
        fields::row(ui, label, |ui| {
            let number = Number {
                range: f64::from(range[0])..=f64::from(range[1]),
                speed: 0.02,
                ..Number::default()
            }
            .unit(unit)
            .mixed(mixed);
            let r = fields::number_box(ui, label, value, &number, f32::INFINITY);
            self.holding |= self.pending.note(&r, || self.picked.change(what));
        });
    }

    /// Three numbers' row, one along each axis.
    fn ways(
        &mut self,
        ui: &mut egui::Ui,
        (label, what): (&str, &str),
        value: &mut [f32; 3],
        most: f32,
    ) {
        fields::row(ui, label, |ui| {
            let width = fields::share_of(ui, 3);
            let ways = [(Axis::X, "across"), (Axis::Y, "up"), (Axis::Z, "forward")];
            for (n, (axis, way)) in ways.into_iter().enumerate() {
                let most = f64::from(most);
                let number = Number {
                    range: -most..=most,
                    speed: 0.1,
                    ..Number::default()
                }
                .on(axis);
                let name = format!("{label} {way}");
                let r = fields::number_box(ui, &name, &mut value[n], &number, width);
                self.holding |= self.pending.note(&r, || self.picked.change(what));
            }
        });
    }

    /// A tick box's row, with more about it under the mouse if there's any.
    fn tick(&mut self, ui: &mut egui::Ui, (words, more): (&str, &str), on: &mut bool, what: &str) {
        let r = fields::checkbox_row(ui, words, on);
        let r = if more.is_empty() {
            r
        } else {
            r.on_hover_text(more)
        };
        self.pending.note(&r, || self.picked.change(what));
    }

    fn axes(&mut self, ui: &mut egui::Ui, label: &str, locks: &mut [bool; 3], what: &str) {
        fields::row(ui, label, |ui| {
            for (n, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                let name = format!("{label} {axis}");
                let r = fields::checkbox_words(ui, &name, axis, &mut locks[n]);
                self.pending.note(&r, || self.picked.change(what));
            }
        });
    }
}

impl Editor {
    /// The Collider and Body cards of what's picked. Whether a field's held.
    pub(super) fn solid_cards3(
        &mut self,
        ui: &mut egui::Ui,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let running = self.game.is_some();
        let (layers, tags) = (self.layer_names(), self.project_tags());
        let materials = self.made_of_choices();
        let world = &self.world;
        let mut rows = Rows::new(&mut self.pending, picked);
        // Of what it's solid as: its shape, or its model's pieces.
        let falls = (picked.ids.first()).is_some_and(|id| world.collider_falls3(*id));
        let cut = now.collider.as_ref().zip(now.model.as_ref());
        let known = now.model.as_ref().and_then(|m| world.shells().get(&m.file));
        let on_page = known.and_then(|known| known.is.pieces);
        let cut = cut.and_then(|(collider, _)| {
            let most = collider.pieces.or(on_page).unwrap_or(0).max(1);
            Some(known?.shell.cut_soon(most))
        });
        if cut.as_ref().is_some_and(Option::is_none) {
            ui.ctx().request_repaint_after(STILL_CUTTING);
        }
        let cut = cut.flatten();
        let of_shape = now.shape.as_ref().map(Shape3::room);
        let of_model = || Some(cut.as_ref()?.room());
        let weighs = of_shape
            .or_else(of_model)
            .filter(|_| now.collider.is_some())
            .map(|room| room * now.size.powi(3));
        let is = match (&now.shape, &now.model) {
            (None, _) if now.ground.is_some() => SolidAs::Shape,
            (None, _) if now.line.as_ref().is_some_and(|line| !line.along.is_empty()) => {
                SolidAs::Shape
            }
            (Some(_), _) => SolidAs::Shape,
            (None, Some(_)) => SolidAs::Model {
                falls,
                on_page,
                cut: cut.as_ref().map(game::in3d::Pieces::count),
            },
            (None, None) => SolidAs::Nothing,
        };
        let worn = match (&now.shape, &now.model) {
            (Some(shape), _) => Some(shape.material.as_str()),
            (None, Some(model)) => {
                known.and_then(|known| model.wears(&known.is, known.shell.mostly()))
            }
            (None, None) => {
                let line = now.line.as_deref();
                line.and_then(|line| Some(line.along.first()?.material.as_str()))
            }
        };
        let worn = worn.unwrap_or_default();
        let made_of = (materials.as_slice(), worn);
        let names = (layers.as_slice(), tags.as_slice(), made_of);
        collider_card3(ui, world, &mut rows, &mut now.collider, is, names);
        let own = weighs
            .zip(now.collider.as_ref())
            .map(|(room, c)| room * world.materials().heavy3(c, worn));
        body_card3(ui, world, &mut rows, &mut now.body, own, running);
        trace_card3(ui, &mut rows, &mut now.trace, &layers);
        rows.holding
    }
}

/// What something's solid as.
#[derive(Clone, Copy, PartialEq)]
enum SolidAs {
    Nothing,
    Shape,
    /// Whether it falls, what the model's page says, and how many solids it's
    /// cut into once that's known.
    Model {
        falls: bool,
        on_page: Option<u8>,
        cut: Option<usize>,
    },
}

/// The rows that say what a model's solid as, and into how many pieces it's cut
/// at most: `cut` so many, once that's known. For one of it in the level, what
/// its page says is `on_page`; on the page itself none. Whether that changed.
pub(super) fn solid_rows(
    ui: &mut egui::Ui,
    pieces: &mut Option<u8>,
    on_page: Option<Option<u8>>,
    falls: bool,
    cut: Option<usize>,
) -> bool {
    let was = *pieces;
    let mut choices = match on_page {
        Some(_) => vec![(None, "As its page says"), (Some(0), "As it looks")],
        None => vec![(None, "As it looks")],
    };
    if falls {
        // What falls can't be as it looks.
        choices.retain(|(into, _)| *into != Some(0));
    }
    choices.extend([(Some(1), "Wrapped"), (Some(FEW), "Cut into pieces")]);
    let kind = pieces.map(|n| if n > 1 { FEW } else { n });
    let mut at = choices.iter().position(|(into, _)| *into == kind);
    let names: Vec<&str> = choices.iter().map(|(_, name)| *name).collect();
    let chosen = at.get_or_insert(usize::from(on_page.is_some()));
    fields::row(ui, "Solid", |ui| {
        if fields::dropdown(ui, "Solid", chosen, &names, f32::INFINITY) {
            *pieces = choices[*chosen].0;
        }
    });
    if let Some(most) = pieces.as_mut().filter(|n| **n > 1) {
        let choices = [8, 16, 32, 64].map(|n: u8| (n, n.to_string()));
        let choices = choices.each_ref().map(|(n, words)| (*n, words.as_str()));
        fields::row(ui, "At most", |ui| {
            widgets::segmented(ui, "Pieces at most", most, &choices);
        });
    }
    let into = pieces.or(on_page.flatten()).unwrap_or(0);
    let words = match (into, falls, cut) {
        (0, false, _) if on_page.is_none() => {
            "Every triangle counts. One that falls is solid as if wrapped.".to_string()
        }
        (0, false, _) => "Every triangle counts. What falls can't be solid so.".to_string(),
        (0 | 1, true, _) => "As if wrapped tightly round, with nothing in its hollows.".to_string(),
        (1, false, _) => "As if wrapped tightly round: things stand on it, not in it.".to_string(),
        (.., None) => "Being cut…".to_string(),
        (.., Some(1)) => "It's one piece: nothing in it bends inwards.".to_string(),
        (.., Some(count)) => {
            format!("Cut into {count}, so holes and hollows are kept. More follow it closer.")
        }
    };
    widgets::sentence(ui, &words);
    *pieces != was
}

/// What something can be made of, each what's kept and its name, and the
/// material its shape wears.
type MadeOf<'a> = (&'a [(String, String)], &'a str);

fn collider_card3(
    ui: &mut egui::Ui,
    world: &World,
    rows: &mut Rows<'_>,
    collider: &mut Option<Collider3>,
    is: SolidAs,
    (layers, tags, (materials, worn)): (&[String], &[String], MadeOf<'_>),
) {
    let picked = rows.picked;
    let Some(shown) = collider else {
        return;
    };
    let remove = std::cell::Cell::new(false);
    fields::card_folding(
        ui,
        "Collider",
        |ui| {
            if widgets::menu_row(ui, "Remove the collider", "").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| {
            if is == SolidAs::Nothing {
                widgets::sentence(ui, "It's solid once it has a shape: + Component adds one.");
                return;
            }
            if let SolidAs::Model {
                falls,
                on_page,
                cut,
            } = is
                && solid_rows(ui, &mut shown.pieces, Some(on_page), falls, cut)
            {
                rows.step("collider");
            }
            let mixed = |of: fn(&Collider3) -> f32| {
                differs(world, picked, |is| is.collider.as_ref().map(of))
            };
            let worn = materials.iter().find(|(kept, _)| kept == worn);
            let own = match worn {
                Some((_, name)) => format!("What it wears ({name})"),
                None => super::materials::NO_MATERIAL.to_string(),
            };
            if super::materials::made_of_row(ui, &mut shown.material, materials, &own) {
                rows.step("material");
            }
            let is_own = shown.material.is_empty() && worn.is_none();
            if is_own {
                let grip = mixed(|c| c.grip);
                let row = ("Grip", "", "grip");
                rows.number(ui, row, &mut shown.grip, [0.0, MOST_GRIP], grip);
                let row = ("Bounce", "", "bounce");
                rows.number(ui, row, &mut shown.bounce, [0.0, 1.0], mixed(|c| c.bounce));
                let row = ("Slows rolling", "", "rolling");
                rows.number(ui, row, &mut shown.rolls, [0.0, 1.0], mixed(|c| c.rolls));
                let row = ("Heavy", " t/m³", "weight");
                rows.number(ui, row, &mut shown.heavy, HEAVY, mixed(|c| c.heavy));
                widgets::sentence(ui, "Water is 1, wood 0.6, stone 2.5, iron 7.8.");
            } else {
                widgets::sentence(
                    ui,
                    "Its grip, bounce, weight and sounds are the material's: a double click on it in the Library opens it.",
                );
            }
            let mut on = !shown.off;
            rows.tick(
                ui,
                ("On", "Off, it's as if it weren't there"),
                &mut on,
                "collider",
            );
            shown.off = !on;
            rows.ways(ui, ("Carries along", "carrying"), &mut shown.along, FASTEST);
            let more = "Whatever it meets, as ice is slippery to rubber too";
            let row = ("Its own grip and bounce count", more);
            if is_own {
                rows.tick(ui, row, &mut shown.wins, "grip");
            }
            fields::row(ui, "Layers", |ui| {
                if fields::layers(ui, &mut shown.layers, layers) {
                    rows.step("layers");
                }
            });
            fields::row(ui, "Never meets", |ui| {
                let none = "No other tags in the project";
                let change = super::tags::names_row(ui, &shown.never, tags, "+ Tag", none, None);
                if let Some((tag, on)) = change {
                    shown.never.retain(|t| *t != tag);
                    if on {
                        shown.never.push(tag);
                    }
                    rows.step("collider's Never meets");
                }
            });
            widgets::sentence(ui, "Things meet only on a layer they share.");
        },
    );
    if remove.get() {
        *collider = None;
        rows.pending.step = Some(picked.change("collider"));
    }
}

fn body_card3(
    ui: &mut egui::Ui,
    world: &World,
    rows: &mut Rows<'_>,
    body: &mut Option<Body3>,
    own_weight: Option<f32>,
    running: bool,
) {
    let picked = rows.picked;
    let Some(shown) = body else {
        return;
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
            let choices = [
                (Moves::Falls, "Falls"),
                (Moves::ByHand, "By hand"),
                (Moves::Still, "Still"),
            ];
            fields::row(ui, "Moves", |ui| {
                if widgets::segmented(ui, "Body moves", &mut shown.moves, &choices) {
                    rows.pending.step = Some(picked.change("body"));
                }
            });
            widgets::sentence(ui, about(shown.moves));
            let mut on = !shown.off;
            let more = "Off, it's as if it had no body, nor any collider";
            rows.tick(ui, ("On", more), &mut on, "body");
            shown.off = !on;
            if running && let Some(going) = &shown.going {
                let long = |v: [f32; 3]| game::in3d::length(v);
                let words = if going.asleep {
                    "Asleep".to_string()
                } else {
                    format!(
                        "{:.1} m/s, spinning {:.0}°/s",
                        long(going.moving),
                        long(going.spinning).to_degrees()
                    )
                };
                fields::row(ui, "Now", |ui| {
                    widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
                });
            }
            if shown.moves == Moves::ByHand {
                strength_rows(ui, world, rows, shown);
            }
            if shown.moves != Moves::Falls {
                return;
            }
            falls_rows(ui, world, rows, shown, own_weight);
        },
    );
    if remove.get() {
        *body = None;
        rows.pending.step = Some(picked.change("body"));
    }
}

fn trace_card3(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    trace: &mut Option<Box<Trace3>>,
    layers: &[String],
) {
    let Some(shown) = trace.as_deref_mut() else {
        return;
    };
    let remove = std::cell::Cell::new(false);
    fields::card_folding(
        ui,
        "Trace",
        |ui| {
            if widgets::menu_row(ui, "Remove the Trace", "").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| {
            rows.ways(ui, ("From", "Trace"), &mut shown.from, SIZES[1]);
            rows.ways(ui, ("To", "Trace"), &mut shown.to, SIZES[1]);
            let row = ("Radius", " m", "Trace");
            rows.number(ui, row, &mut shown.reach, [0.0, SIZES[1]], false);
            fields::row(ui, "Layers", |ui| {
                if fields::layers(ui, &mut shown.layers, layers) {
                    rows.step("Trace");
                }
            });
            let mut on = !shown.off;
            rows.tick(ui, ("On", ""), &mut on, "Trace");
            shown.off = !on;
            widgets::sentence(
                ui,
                "A line that says what's first in its way: ground ahead, someone in sight. Game code asks it with entity.trace(). With a radius, it's as wide as a ball.",
            );
        },
    );
    if remove.get() {
        *trace = None;
        rows.step("Trace");
    }
}

/// What only something that falls has.
/// How hard what code moves pushes.
fn strength_rows(ui: &mut egui::Ui, world: &World, rows: &mut Rows<'_>, shown: &mut Body3) {
    let mut can = shown.strength.is_some();
    let more = "A door, a gate or a lift that stops at what it can't move, and goes on once it can";
    rows.tick(ui, ("Can be held up", more), &mut can, "strength");
    if can != shown.strength.is_some() {
        shown.strength = can.then_some(STRONG);
    }
    let Some(strength) = &mut shown.strength else {
        return;
    };
    let mixed = differs(world, rows.picked, |is| Some(is.body.as_ref()?.strength));
    let row = ("Pushes up to", " t", "strength");
    rows.number(ui, row, strength, [LIGHTEST, HEAVIEST], mixed);
    widgets::sentence(
        ui,
        "As hard as holding up that weight. A person weighs 0.08.",
    );
}

fn falls_rows(
    ui: &mut egui::Ui,
    world: &World,
    rows: &mut Rows<'_>,
    shown: &mut Body3,
    own_weight: Option<f32>,
) {
    let picked = rows.picked;
    let mixed = |of: fn(&Body3) -> f32| differs(world, picked, |is| is.body.as_ref().map(of));
    let mut from_size = shown.weight.is_none();
    let r = fields::checkbox_row(ui, "Weighs what its size makes it", &mut from_size);
    rows.pending.note(&r, || picked.change("weight"));
    if from_size != shown.weight.is_none() {
        shown.weight = (!from_size).then(|| own_weight.unwrap_or(1.0).max(LIGHTEST));
    }
    if let Some(weight) = &mut shown.weight {
        let row = ("Weight", " t", "weight");
        rows.number(ui, row, weight, [LIGHTEST, HEAVIEST], false);
    } else if let Some(weight) = own_weight.filter(|_| !picked.many()) {
        fields::row(ui, "Weight", |ui| {
            let words = weight_words(weight);
            widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
        });
    }
    let row = ("Gravity", " ×", "share of gravity");
    let range = [-MOST_GRAVITY, MOST_GRAVITY];
    rows.number(ui, row, &mut shown.gravity, range, mixed(|b| b.gravity));
    let slowing = [0.0, MOST_SLOWING];
    let row = ("Slows", "", "slowing");
    rows.number(ui, row, &mut shown.slows, slowing, mixed(|b| b.slows));
    let row = ("Spin slows", "", "slowing");
    rows.number(
        ui,
        row,
        &mut shown.spin_slows,
        slowing,
        mixed(|b| b.spin_slows),
    );
    let row = ("Sets off", "start");
    rows.ways(ui, row, &mut shown.sets_off, FASTEST);
    rows.axes(ui, "Never moves", &mut shown.locks, "locks");
    rows.axes(ui, "Never turns", &mut shown.turn_locks, "locks");
    fields::group_heading(ui, "Always pushed");
    rows.ways(ui, ("Push", "push"), &mut shown.push, HEAVIEST);
    rows.ways(ui, ("Twist", "push"), &mut shown.twist, HEAVIEST);
    fields::group_heading(ui, "Fine details");
    let more = "It never skips past other moving things, however fast it goes";
    rows.tick(ui, ("Fast", more), &mut shown.fast, "body");
    let mut sleeps = !shown.wakeful;
    rows.tick(ui, ("Sleeps while it's still", ""), &mut sleeps, "body");
    shown.wakeful = !sleeps;
    let mut own = shown.middle.is_none();
    let words = "Balances at the middle of its shapes";
    rows.tick(ui, (words, ""), &mut own, "balance");
    if own != shown.middle.is_none() {
        shown.middle = (!own).then_some([0.0; 3]);
    }
    if let Some(middle) = &mut shown.middle {
        rows.ways(ui, ("Balances at", "balance"), middle, SIZES[1]);
    }
}

#[cfg(test)]
#[path = "solid_cards3d_tests.rs"]
mod tests;
