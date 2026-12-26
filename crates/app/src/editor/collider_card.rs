//! The Collider and Zone cards: the shapes that block, and those that notice.

use super::properties::{Live, Pending};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui::{self};
use game::world::{EntityId, World};

/// The project's names a collider's rows offer.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Named<'a> {
    /// The layers', layer 1 first.
    pub(super) layers: &'a [String],
    /// The tags.
    pub(super) tags: &'a [String],
    /// The materials.
    pub(super) materials: &'a [String],
    /// Told when a freeform shape is to be traced from its picture; none
    /// for one with no picture.
    pub(super) trace: Option<&'a std::cell::Cell<bool>>,
}

/// The Collider card of the entity `id`, picked alone: its shape (a box, a
/// circle, a pill, a freeform shape, a line, or its tile map's cells, greyed
/// without a tile map), its size and offset or its points (with Add a point
/// and Remove the last), how round a box's corners are, whether
/// it turns with its entity, whether it's on, whether it's one-way (not for a line, always stood on from
/// above), whether it carries what stands on it,
/// the layers it's on, what it's like to touch, and Remove the
/// collider; or Add a collider for an entity without one (its tiles for a
/// tile map, otherwise a box a unit square standing on its feet, on layer
/// 1). Once a field lets go, the
/// name of the step its change makes, for the caller to keep.
pub(super) fn collider_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    fit: Option<[f32; 2]>,
    names: Named<'_>,
) -> Option<String> {
    use game::colliders::{BIGGEST, Collider, MOST_POINTS, Shape, new_line};
    let new_box = || {
        let (size, offset) = fitted_box(fit, [1.0, 1.0]);
        Shape::Box { size, offset }
    };
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let has_map = entity.tiles.is_some();
    let has_body = entity.body.is_some();
    // The tiles painted, each once, for a collider of tiles' floor.
    let painted: Vec<String> = entity
        .tiles
        .as_deref()
        .map(|map| {
            map.cells()
                .map(|(_, tile)| tile.to_string())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    let before = entity.collider.clone();
    let mut collider = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut collider {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Collider",
                |ui| {
                    if widgets::menu_row(ui, "Remove the collider", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::tall_row(ui, "Shape", |ui| {
                        let at = match shown.shape {
                            Shape::Box { .. } => 0,
                            Shape::Circle { .. } => 1,
                            Shape::Pill { .. } => 2,
                            Shape::Outline { .. } => 3,
                            Shape::Line { .. } => 4,
                            Shape::Tiles => 5,
                        };
                        // Two rows of a switch as the Zone card's; Tiles
                        // greyed for an entity with no tile map.
                        let mut chosen = at;
                        let rows = [
                            [(0, "Box"), (1, "Circle"), (2, "Pill")],
                            [(3, "Freeform"), (4, "Line"), (5, "Tiles")],
                        ];
                        ui.vertical(|ui| {
                            for (n, choices) in rows.iter().enumerate() {
                                ui.push_id(n, |ui| {
                                    widgets::segmented_some(
                                        ui,
                                        "Collider shape",
                                        &mut chosen,
                                        choices,
                                        |n| n != 5 || has_map || at == 5,
                                    );
                                });
                            }
                        });
                        if chosen != at {
                            let (size, offset) = fitted_box(fit, [1.0, 1.0]);
                            shown.shape = match chosen {
                                1 => Shape::Circle {
                                    radius: size[0].min(size[1]) / 2.0,
                                    offset,
                                },
                                2 => Shape::Pill { size, offset },
                                3 => {
                                    let [w, h] = [size[0] / 2.0, size[1]];
                                    let points = vec![[-w, 0.0], [w, 0.0], [w, h], [-w, h]];
                                    Shape::Outline {
                                        points,
                                        holes: Vec::new(),
                                    }
                                }
                                4 => new_line(),
                                5 => Shape::Tiles,
                                _ => new_box(),
                            };
                            pending.step = Some(whose("collider's shape"));
                        }
                    });
                    if matches!(shown.shape, Shape::Tiles) {
                        widgets::label(
                            ui,
                            "Walked over (a floor)",
                            text::row(),
                            colour::TEXT_LABEL,
                        );
                        if let Some((tile, on)) = super::tags::names_row(
                            ui,
                            &shown.walked_over,
                            &painted,
                            "+ Floor tile",
                            "Every tile painted is walked over",
                            None,
                        ) {
                            if on {
                                shown.walked_over.push(tile);
                            } else {
                                shown.walked_over.retain(|t| *t != tile);
                            }
                            pending.step = Some(whose("floor tiles"));
                        }
                        widgets::sentence(
                            ui,
                            "Every other painted tile blocks, but those set as not Solid on the tile map's page: one tile map holds the floor and its walls.",
                        );
                    }
                    let closed = matches!(shown.shape, Shape::Outline { .. });
                    let least = if closed { 3 } else { 2 };
                    if let Shape::Line { points } | Shape::Outline { points, .. } = &mut shown.shape
                    {
                        // Many are dragged in the view, not typed.
                        let typed = if points.len() > MOST_TYPED {
                            let count = format!("{} points, dragged in the view", points.len());
                            widgets::label(ui, &count, text::row(), colour::TEXT_LABEL);
                            0
                        } else {
                            points.len()
                        };
                        for (n, point) in points.iter_mut().take(typed).enumerate() {
                            fields::row(ui, &format!("Point {}", n + 1), |ui| {
                                let width = fields::share_of(ui, 2);
                                for (i, axis, field) in [(0, Axis::X, "across"), (1, Axis::Y, "up")]
                                {
                                    let number = Number {
                                        range: -f64::from(BIGGEST)..=f64::from(BIGGEST),
                                        ..Number::default()
                                    }
                                    .on(axis);
                                    let r = fields::number_box(
                                        ui,
                                        &format!("Point {} {field}", n + 1),
                                        &mut point[i],
                                        &number,
                                        width,
                                    );
                                    holding |= pending.note(&r, || whose("collider's points"));
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            let more = points.len() < MOST_POINTS;
                            if ui
                                .add_enabled_ui(more, |ui| widgets::plain(ui, "Add a point"))
                                .inner
                                .clicked()
                            {
                                let last = points[points.len() - 1];
                                points.push([last[0] + 1.0, last[1]]);
                                pending.step = Some(whose("collider's points"));
                            }
                            if ui
                                .add_enabled_ui(points.len() > least, |ui| {
                                    widgets::plain(ui, "Remove the last")
                                })
                                .inner
                                .clicked()
                            {
                                points.pop();
                                pending.step = Some(whose("collider's points"));
                            }
                        });
                        widgets::sentence(
                            ui,
                            if closed {
                                "Solid inside its points, going round: drag them in the view, or the small + between two to add one."
                            } else {
                                "Ground stood on from above: walked up and down slopes up to 50°, jumped up through from below."
                            },
                        );
                    }
                    if let Shape::Circle { radius, .. } = &mut shown.shape {
                        fields::row(ui, "Radius", |ui| {
                            let number = Number {
                                range: 0.0..=f64::from(BIGGEST / 2.0),
                                ..Number::default()
                            };
                            let r = fields::number_box(
                                ui,
                                "Collider radius",
                                radius,
                                &number,
                                f32::INFINITY,
                            );
                            holding |= pending.note(&r, || whose("collider's size"));
                        });
                    }
                    if let Shape::Outline { points, holes } = &mut shown.shape
                        && let Some(step) = outline_buttons(ui, points, holes, names.trace)
                    {
                        pending.step = Some(whose(step));
                    }
                    if let Shape::Box { size, .. } | Shape::Pill { size, .. } = &mut shown.shape {
                        fields::row(ui, "Size", |ui| {
                            let width = fields::share_of(ui, 2);
                            for (n, axis, field) in [(0, Axis::W, "Width"), (1, Axis::H, "Height")]
                            {
                                let number = Number {
                                    range: 0.0..=f64::from(BIGGEST),
                                    ..Number::default()
                                }
                                .on(axis);
                                let r = fields::number_box(ui, field, &mut size[n], &number, width);
                                holding |= pending.note(&r, || whose("collider's size"));
                            }
                        });
                    }
                    if let Shape::Box { offset, .. }
                    | Shape::Pill { offset, .. }
                    | Shape::Circle { offset, .. } = &mut shown.shape
                    {
                        fields::row(ui, "Offset", |ui| {
                            let width = fields::share_of(ui, 2);
                            for (n, axis, field) in
                                [(0, Axis::X, "Offset across"), (1, Axis::Y, "Offset up")]
                            {
                                let number = Number::default().on(axis);
                                let r =
                                    fields::number_box(ui, field, &mut offset[n], &number, width);
                                holding |= pending.note(&r, || whose("collider's offset"));
                            }
                        });
                    }
                    if let Shape::Box { size, .. } = shown.shape {
                        fields::row(ui, "Round corners", |ui| {
                            let number = Number {
                                range: 0.0..=f64::from(size[0].min(size[1]) / 2.0),
                                speed: 0.01,
                                ..Number::default()
                            };
                            let r = fields::number_box(
                                ui,
                                "Round corners",
                                &mut shown.rounded,
                                &number,
                                f32::INFINITY,
                            );
                            holding |= pending.note(&r, || whose("collider's corners"));
                        });
                    }
                    if matches!(shown.shape, Shape::Box { .. }) && !has_body {
                        let r = fields::checkbox_row(ui, "Turns with its entity", &mut shown.turns);
                        pending.note(&r, || whose("collider"));
                    }
                    let r = fields::checkbox_row(ui, "On", &mut shown.on);
                    pending.note(&r, || whose("collider"));
                    let is_line = matches!(shown.shape, Shape::Line { .. });
                    if !is_line {
                        fields::row(ui, "One-way", |ui| {
                            let r = fields::checkbox_of(ui, "One-way", &mut shown.one_way, false);
                            pending.note(&r, || whose("collider"));
                        });
                    }
                    // Said whether ticked or not, so ticking it never moves
                    // the rows under it.
                    if !is_line {
                        widgets::sentence(
                            ui,
                            "One-way: solid only from above, so things land on it and jump up through it.",
                        );
                    }
                    let r =
                        fields::checkbox_row(ui, "Carries what stands on it", &mut shown.carries);
                    pending.note(&r, || whose("collider"));
                    widgets::sentence(
                        ui,
                        "Carrying: what stands on it moves with it, however it's moved, as on a moving platform.",
                    );
                    fields::row(ui, "Layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, names.layers) {
                            pending.step = Some(whose("collider's layers"));
                        }
                    });
                    fields::row(ui, "Never meets", |ui| {
                        let change = super::tags::names_row(
                            ui,
                            &shown.never,
                            names.tags,
                            "+ Tag",
                            "No other tags in the project",
                            None,
                        );
                        if let Some((tag, on)) = change {
                            shown.never.retain(|t| *t != tag);
                            if on {
                                shown.never.push(tag);
                            }
                            pending.step = Some(whose("collider's Never meets"));
                        }
                    });
                    widgets::sentence(ui, "Things block each other only on a layer they share.");
                    holding |= touch_rows(ui, pending, &mut shown.surface, names.materials, &whose);
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s collider"));
            }
        }
        None => {
            if add {
                let shape = if has_map { Shape::Tiles } else { new_box() };
                collider = Some(Collider {
                    turns: has_body,
                    ..Collider::solid(shape)
                });
                pending.step = Some(format!("Give {name} a collider"));
            }
        }
    }
    if remove {
        collider = None;
    }
    if collider != before {
        world.get_mut(id)?.collider = collider;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// The most points of a line or an outline the card has rows for.
const MOST_TYPED: usize = 12;
/// The most holes an outline has.
const MOST_HOLES: usize = 32;
/// How thick the walls of one hollowed out are, of its shorter side.
const WALL: f32 = 0.12;

/// A freeform shape's buttons: a hole, hollowing it out, and tracing its
/// picture. What was changed, if anything.
fn outline_buttons(
    ui: &mut egui::Ui,
    points: &[[f32; 2]],
    holes: &mut Vec<Vec<[f32; 2]>>,
    trace: Option<&std::cell::Cell<bool>>,
) -> Option<&'static str> {
    let mut changed = None;
    let sides = game::zones::bounds(points).map(|[low, high]| [high[0] - low[0], high[1] - low[1]]);
    let short = sides.map_or(0.0, |[w, h]| w.min(h));
    ui.horizontal_wrapped(|ui| {
        if let Some(asked) = trace
            && widgets::plain(ui, "Trace its picture")
                .on_hover_text("Goes round what's seen of its picture")
                .clicked()
        {
            asked.set(true);
        }
        let inner = game::shapes::inset(points, short * WALL).filter(|_| holes.is_empty());
        let hollow = ui.add_enabled_ui(inner.is_some(), |ui| {
            widgets::plain(ui, "Hollow it out")
                .on_hover_text("Leaves only its walls, for things to be inside it")
        });
        if hollow.inner.clicked()
            && let Some(inner) = inner
        {
            holes.push(inner);
            changed = Some("collider's hole");
        }
        if holes.len() < MOST_HOLES
            && widgets::plain(ui, "Add a hole")
                .on_hover_text("A small one in its middle, to drag where it goes")
                .clicked()
            && let Some(hole) = small_hole(points, holes)
        {
            holes.push(hole);
            changed = Some("collider's hole");
        }
        if !holes.is_empty() && widgets::plain(ui, "Fill the holes").clicked() {
            holes.clear();
            changed = Some("collider's holes");
        }
    });
    changed
}

/// A small square hole where there's room for one inside `points` and clear
/// of `holes`: the nearest its middle.
fn small_hole(points: &[[f32; 2]], holes: &[Vec<[f32; 2]>]) -> Option<Vec<[f32; 2]>> {
    let [low, high] = game::zones::bounds(points)?;
    let (w, h) = (high[0] - low[0], high[1] - low[1]);
    let middle = [low[0] + w / 2.0, low[1] + h / 2.0];
    let mut best: Option<(f32, Vec<[f32; 2]>)> = None;
    for part in [6.0, 12.0, 24.0] {
        let half = w.min(h) / part / 2.0;
        for n in 1..16 {
            for m in 1..16 {
                let at = [low[0] + w * n as f32 / 16.0, low[1] + h * m as f32 / 16.0];
                let hole = [[-half, -half], [half, -half], [half, half], [-half, half]]
                    .map(|c| [at[0] + c[0], at[1] + c[1]]);
                let around = [
                    [-1.5, -1.5],
                    [1.5, -1.5],
                    [1.5, 1.5],
                    [-1.5, 1.5],
                    [0.0, 0.0],
                ]
                .map(|c| [at[0] + c[0] * half, at[1] + c[1] * half]);
                let clear = around.iter().all(|p| {
                    game::zones::inside_outline(points, *p)
                        && !holes.iter().any(|h| game::zones::inside_outline(h, *p))
                });
                let far = (at[0] - middle[0]).hypot(at[1] - middle[1]);
                if clear && best.as_ref().is_none_or(|(b, _)| far < *b) {
                    best = Some((far, hole.to_vec()));
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, hole)| hole)
}

/// The Collider card's rows for what it's like to touch, for things with a
/// Body: whether a number is being held.
fn touch_rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    surface: &mut Option<Box<game::colliders::Surface>>,
    materials: &[String],
    whose: &dyn Fn(&str) -> String,
) -> bool {
    use game::colliders::{FASTEST_ALONG, HEAVIEST_UNIT, MOST_GRIP, Surface};
    fields::group_heading(ui, "Touched by bodies");
    let mut feel = surface.as_deref().cloned().unwrap_or_default();
    let mut holding = false;
    if super::materials::material_row(
        ui,
        &mut feel.material,
        materials,
        super::materials::NO_MATERIAL,
    ) {
        pending.step = Some(whose("collider's material"));
    }
    // A material's numbers are the material's: only a conveyor is its own.
    let is_made = !feel.material.is_empty();
    for (label, value, least, most) in [
        ("Grip", &mut feel.grip, 0.0, MOST_GRIP),
        ("Bounce", &mut feel.bounce, 0.0, 1.0),
        ("Slows rolling", &mut feel.rolls, 0.0, MOST_GRIP),
        (
            "Carries along",
            &mut feel.along,
            -FASTEST_ALONG,
            FASTEST_ALONG,
        ),
        ("Heaviness", &mut feel.heavy, 0.0, HEAVIEST_UNIT),
    ]
    .into_iter()
    .filter(|(label, ..)| !is_made || *label == "Carries along")
    {
        fields::row(ui, label, |ui| {
            let number = Number {
                range: f64::from(least)..=f64::from(most),
                speed: 0.01,
                ..Number::default()
            };
            let r = fields::number_box(ui, label, value, &number, f32::INFINITY);
            holding |= pending.note(&r, || whose("collider's touch"));
        });
    }
    if !is_made {
        let r = fields::checkbox_row(ui, "Its own grip and bounce always count", &mut feel.wins);
        pending.note(&r, || whose("collider's touch"));
    }
    widgets::sentence(
        ui,
        if is_made {
            "Its material says how it grips, bounces, weighs and sounds: File › Project settings › Materials. Carries along is a conveyor of its own, in units a second."
        } else {
            "Grip: 0 is ice, 1 rubber. Bounce: 1 comes back as high. Carries along is a conveyor, in units a second. Heaviness is what each square unit weighs."
        },
    );
    *surface = (feel != Surface::default()).then(|| Box::new(feel));
    holding
}

/// A new box's size and offset: `fit` (the picture the entity shows, in
/// units), or `otherwise` when it shows none, standing on the entity's
/// feet, as the picture does.
pub(super) fn fitted_box(fit: Option<[f32; 2]>, otherwise: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let size = fit
        .filter(|f| f.iter().all(|v| v.is_finite() && *v > 0.0))
        .map_or(otherwise, |f| f.map(|v| v.min(game::colliders::BIGGEST)));
    (size, [0.0, size[1] / 2.0])
}

/// The Zone card of the entity `id`, picked alone: its Shape (a box, a
/// circle, or a freeform outline, which starts with no shape, to be drawn
/// in the view), a box's Size and Offset, a circle's Radius and Offset, a
/// freeform outline's count of points (and how to draw one, while none), and the Layers it
/// notices; its ⋯ menu removes it. `add` (asked by + Component) gives it a
/// zone if it has none: 2 units square on its feet, on layer 1. Gives back
/// an undo step's name when a change is to be kept, as [`collider_card`]
/// does.
#[allow(clippy::too_many_arguments)]
pub(super) fn zone_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    fit: Option<[f32; 2]>,
    layer_names: &[String],
    live: Option<&mut Live>,
) -> Option<String> {
    use game::zones::{BIGGEST_ZONE, NEW_CIRCLE, Zone, ZoneShape};
    let new_box = || {
        let (size, offset) = fitted_box(fit, [2.0, 2.0]);
        ZoneShape::Box { size, offset }
    };
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.zone.clone();
    let mut zone = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut zone {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Zone",
                |ui| {
                    if widgets::menu_row(ui, "Remove the zone", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Shape", |ui| {
                        let at = match shown.shape {
                            ZoneShape::Box { .. } => 0,
                            ZoneShape::Circle { .. } => 1,
                            ZoneShape::Freeform { .. } => 2,
                        };
                        let mut chosen = at;
                        let choices = [(0, "Box"), (1, "Circle"), (2, "Freeform")];
                        if widgets::segmented(ui, "Zone shape", &mut chosen, &choices)
                            && chosen != at
                        {
                            // Freeform starts with no shape: it's drawn in
                            // the view (`zone_points.rs`).
                            shown.shape = match chosen {
                                1 => NEW_CIRCLE,
                                2 => ZoneShape::Freeform { points: Vec::new() },
                                _ => new_box(),
                            };
                            pending.step = Some(whose("zone's shape"));
                        }
                    });
                    match &mut shown.shape {
                        ZoneShape::Box { size, offset } => {
                            fields::row(ui, "Size", |ui| {
                                let width = fields::share_of(ui, 2);
                                for (n, axis, field) in
                                    [(0, Axis::W, "Zone width"), (1, Axis::H, "Zone height")]
                                {
                                    let number = Number {
                                        range: 0.0..=f64::from(BIGGEST_ZONE),
                                        ..Number::default()
                                    }
                                    .on(axis);
                                    let r =
                                        fields::number_box(ui, field, &mut size[n], &number, width);
                                    holding |= pending.note(&r, || whose("zone's size"));
                                }
                            });
                            holding |= zone_offset(ui, pending, offset, &whose);
                        }
                        ZoneShape::Circle { radius, offset } => {
                            fields::row(ui, "Radius", |ui| {
                                let number = Number {
                                    range: 0.0..=f64::from(BIGGEST_ZONE / 2.0),
                                    ..Number::default()
                                };
                                let width = ui.available_width();
                                let r =
                                    fields::number_box(ui, "Zone radius", radius, &number, width);
                                holding |= pending.note(&r, || whose("zone's radius"));
                            });
                            holding |= zone_offset(ui, pending, offset, &whose);
                        }
                        ZoneShape::Freeform { points } => {
                            let count = if points.is_empty() {
                                "None yet".to_string()
                            } else {
                                format!("{} points", points.len())
                            };
                            fields::row(ui, "Points", |ui| {
                                widgets::label(ui, &count, text::row(), colour::TEXT_BODY);
                            });
                            if points.is_empty() {
                                widgets::sentence(
                                    ui,
                                    "Click in the view to place its points; click the first point (or press Enter) to close the shape. Esc takes back the points placed.",
                                );
                            }
                        }
                    }
                    fields::row(ui, "Layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose("zone's layers"));
                        }
                    });
                    let r = fields::checkbox_row(ui, "Notices zones too", &mut shown.zones);
                    pending.note(&r, || whose("zone"));
                    widgets::sentence(
                        ui,
                        "Blocks nothing. Tells its code when a collider on these layers comes in (Entered) or goes out (Exited); what came in hears EnteredZone and LeftZone.",
                    );
                    if let Some(live) = &live {
                        fields::row(ui, "Inside now", |ui| {
                            if live.inside.is_empty() {
                                widgets::label(ui, "Nothing", text::row(), colour::TEXT_META);
                            }
                            for name in &live.inside {
                                widgets::tag_chip(ui, name, false);
                            }
                        });
                    }
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s zone"));
            }
        }
        None => {
            if add {
                zone = Some(Zone {
                    shape: new_box(),
                    ..Zone::default()
                });
                pending.step = Some(format!("Make {name} a zone"));
            }
        }
    }
    if remove {
        zone = None;
    }
    if zone != before {
        world.get_mut(id)?.zone = zone;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A box's or circle's Offset row on the Zone card: whether a number is
/// being held.
pub(super) fn zone_offset(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    offset: &mut [f32; 2],
    whose: &dyn Fn(&str) -> String,
) -> bool {
    let mut holding = false;
    fields::row(ui, "Offset", |ui| {
        let width = fields::share_of(ui, 2);
        for (n, axis, field) in [
            (0, Axis::X, "Zone offset across"),
            (1, Axis::Y, "Zone offset up"),
        ] {
            let number = Number::default().on(axis);
            let r = fields::number_box(ui, field, &mut offset[n], &number, width);
            holding |= pending.note(&r, || whose("zone's offset"));
        }
    });
    holding
}
