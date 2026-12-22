//! The Collider and Zone cards: the shapes that block, and those that notice.

use super::properties::{Live, Pending};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui::{self};
use game::world::{EntityId, World};

/// The Collider card of the entity `id`, picked alone: its shape (a box,
/// a line, or its tile map's cells, greyed without a tile map, on a switch
/// as the Zone card's), a
/// box's size and offset or a line's points (with Add a point and Remove
/// the last), whether it's one-way (not for a line, always stood on from
/// above), whether it carries what stands on it,
/// the layers it's on, and Remove the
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
    layer_names: &[String],
) -> Option<String> {
    use game::colliders::{BIGGEST, Collider, MOST_POINTS, Shape, new_line};
    let new_box = || {
        let (size, offset) = fitted_box(fit, [1.0, 1.0]);
        Shape::Box { size, offset }
    };
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let has_map = entity.tiles.is_some();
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
                    fields::row(ui, "Shape", |ui| {
                        let at = match shown.shape {
                            Shape::Box { .. } => 0,
                            Shape::Line { .. } => 1,
                            Shape::Tiles => 2,
                        };
                        // A switch as the Zone card's; Tiles greyed for
                        // an entity with no tile map.
                        let mut chosen = at;
                        let choices = [(0, "Box"), (1, "Line"), (2, "Tiles")];
                        if widgets::segmented_some(
                            ui,
                            "Collider shape",
                            &mut chosen,
                            &choices,
                            |n| n != 2 || has_map || at == 2,
                        ) && chosen != at
                        {
                            shown.shape = match chosen {
                                1 => new_line(),
                                2 => Shape::Tiles,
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
                    if let Shape::Line { points } = &mut shown.shape {
                        for (n, point) in points.iter_mut().enumerate() {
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
                                    holding |= pending.note(&r, || whose("collider's line"));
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
                                pending.step = Some(whose("collider's line"));
                            }
                            if ui
                                .add_enabled_ui(points.len() > 2, |ui| {
                                    widgets::plain(ui, "Remove the last")
                                })
                                .inner
                                .clicked()
                            {
                                points.pop();
                                pending.step = Some(whose("collider's line"));
                            }
                        });
                        widgets::sentence(
                            ui,
                            "Ground stood on from above: walked up and down slopes up to 50°, jumped up through from below.",
                        );
                    }
                    if let Shape::Box { size, offset } = &mut shown.shape {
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
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose("collider's layers"));
                        }
                    });
                    widgets::sentence(ui, "Things block each other only on a layer they share.");
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s collider"));
            }
        }
        None => {
            if add {
                collider = Some(Collider::solid(if has_map {
                    Shape::Tiles
                } else {
                    new_box()
                }));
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
