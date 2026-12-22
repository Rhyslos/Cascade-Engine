//! The Camera and Parallax cards.

use super::entity_picker::pick_from_world;
use super::properties::{Live, Pending};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::widgets;
use eframe::egui::{self};
use game::world::{EntityId, World};

/// The Camera card of the entity `id`, picked alone: Active (the camera
/// the game looks through; ticking it unticks the others, so a level has
/// one), what it Follows (none, or another entity), its Dead zone across
/// and up, its Smoothing in seconds, and a tile map it Stays inside (none,
/// or one of the level's); its ⋯ menu has Remove the camera. Added from
/// the + Component menu, active if the level has no active camera. Once a
/// field lets go, the name of the step its change makes, for the caller to
/// keep.
pub(super) fn camera_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    live: Option<&mut Live>,
) -> Option<String> {
    use game::cameras::{Camera, MOST_DEAD_ZONE, MOST_SMOOTHING};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.camera.as_deref().copied();
    let mut camera = before;
    // What it can follow (anything else) and stay inside (a tile map).
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut camera {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Camera",
                |ui| {
                    if widgets::menu_row(ui, "Remove the camera", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    let r = fields::checkbox_row(ui, "Active", &mut shown.active);
                    pending.note(&r, || format!("Make {name} the active camera"));
                    widgets::sentence(
                        ui,
                        if shown.active {
                            "The game looks through this camera: while playing, so does the view."
                        } else {
                            "Not looked through: tick Active to make this the game's camera."
                        },
                    );
                    if pick_from_world(ui, "Follows", &mut shown.follows, world, |o, _| o != id) {
                        pending.step = Some(whose("camera's target"));
                    }
                    fields::row(ui, "Dead zone", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in [
                            (0, Axis::W, "Dead zone across"),
                            (1, Axis::H, "Dead zone up"),
                        ] {
                            let number = Number {
                                range: 0.0..=f64::from(MOST_DEAD_ZONE),
                                ..Number::default()
                            }
                            .on(axis);
                            let r = fields::number_box(
                                ui,
                                field,
                                &mut shown.dead_zone[n],
                                &number,
                                width,
                            );
                            holding |= pending.note(&r, || whose("camera's dead zone"));
                        }
                    });
                    fields::row(ui, "Player at", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in [
                            (0, Axis::X, "Followed across from the middle"),
                            (1, Axis::Y, "Followed up from the middle"),
                        ] {
                            let number = Number {
                                range: -f64::from(MOST_DEAD_ZONE)..=f64::from(MOST_DEAD_ZONE),
                                ..Number::default()
                            }
                            .on(axis);
                            let r =
                                fields::number_box(ui, field, &mut shown.offset[n], &number, width);
                            holding |= pending.note(&r, || whose("camera's offset"));
                        }
                    });
                    fields::row(ui, "Smoothing", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(MOST_SMOOTHING),
                            ..Number::default()
                        };
                        let width = ui.available_width();
                        let r = fields::number_box(
                            ui,
                            "Smoothing",
                            &mut shown.smoothing,
                            &number,
                            width,
                        );
                        holding |= pending.note(&r, || whose("camera's smoothing"));
                    });
                    widgets::sentence(
                        ui,
                        "It moves once what it follows leaves the dead zone, catching up in about that many seconds (0 at once).",
                    );
                    if pick_from_world(ui, "Stays inside", &mut shown.stay_inside, world, |_, e| {
                        e.tiles.is_some()
                    }) {
                        pending.step = Some(whose("camera's edges"));
                    }
                    widgets::sentence(
                        ui,
                        "With a tile map chosen, it never shows past that map's edges.",
                    );
                    let r =
                        fields::checkbox_row(ui, "Stays inside its camera areas", &mut shown.areas);
                    pending.note(&r, || whose("camera areas"));
                    widgets::sentence(
                        ui,
                        "Ticked, it keeps to the camera area what it follows is in (+ Component › Camera area on an entity), moving to the next as it crosses.",
                    );
                    if let Some(live) = live {
                        try_shake_row(ui, live);
                    }
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s camera"));
            }
        }
        None => {
            if add {
                camera = Some(Camera {
                    active: world.active_camera().is_none(),
                    ..Camera::default()
                });
                pending.step = Some(format!("Give {name} a camera"));
            }
        }
    }
    if remove {
        camera = None;
    }
    if camera != before {
        // Made active, the others stop being.
        if camera.is_some_and(|c| c.active) && !before.is_some_and(|c| c.active) {
            let others: Vec<EntityId> = world
                .iter()
                .filter(|(other, e)| *other != id && e.camera.as_deref().is_some_and(|c| c.active))
                .map(|(other, _)| other)
                .collect();
            for other in others {
                if let Some(c) = world.get_mut(other).and_then(|e| e.camera.as_deref_mut()) {
                    c.active = false;
                }
            }
        }
        world.get_mut(id)?.camera = camera.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

/// The Parallax card of the entity `id`, picked alone: its Scroll across
/// and up (0 stays put on the screen, 1 moves with the world), Repeat
/// across and up, and In front; its ⋯ menu has Remove the parallax. Added
/// from the + Component menu to an entity with a look. Once a field lets
/// go, the name of the step its change makes, for the caller to keep.
pub(super) fn parallax_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    use game::parallax::{MOST_SCROLL, Parallax};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.parallax;
    let mut layer = before;
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut layer {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Parallax",
                |ui| {
                    if widgets::menu_row(ui, "Remove the parallax", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Scroll", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in
                            [(0, Axis::X, "Scroll across"), (1, Axis::Y, "Scroll up")]
                        {
                            let number = Number {
                                range: 0.0..=f64::from(MOST_SCROLL),
                                ..Number::default()
                            }
                            .on(axis);
                            let r =
                                fields::number_box(ui, field, &mut shown.scroll[n], &number, width);
                            holding |= pending.note(&r, || whose("scroll"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "How far it moves with the game's camera: 0 stays put on the screen, 0.5 half as far as the world, 1 with it, above 1 faster.",
                    );
                    for (n, label) in [(0, "Repeat across"), (1, "Repeat up")] {
                        let r = fields::checkbox_row(ui, label, &mut shown.repeat[n]);
                        pending.note(&r, || whose("parallax"));
                    }
                    let r = fields::checkbox_row(ui, "In front", &mut shown.in_front);
                    pending.note(&r, || whose("parallax"));
                    widgets::sentence(
                        ui,
                        if shown.in_front {
                            "Drawn over everything: give it a scroll above 1. A layer chosen in Draw order puts it there instead."
                        } else {
                            "Drawn behind everything, the slowest furthest back. A layer chosen in Draw order puts it there instead."
                        },
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s parallax"));
            }
        }
        None => {
            if add {
                layer = Some(Parallax::default());
                pending.step = Some(format!("Make {name} a parallax layer"));
            }
        }
    }
    if remove {
        layer = None;
    }
    if layer != before {
        world.get_mut(id)?.parallax = layer;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// The Camera card's Try a shake row, while playing: how strong and how
/// long, kept between frames, and Shake, which asks for it in `live`.
pub(super) fn try_shake_row(ui: &mut egui::Ui, live: &mut Live) {
    let key = ui.id().with("try a shake");
    let (mut strength, mut seconds) = ui
        .data(|d| d.get_temp::<(f32, f32)>(key))
        .unwrap_or((0.5, 0.3));
    fields::row(ui, "Try a shake", |ui| {
        let width = fields::share_of(ui, 3);
        let strong = Number {
            speed: 0.01,
            range: 0.0..=f64::from(game::cameras::MOST_DEAD_ZONE),
            decimals: 2,
            ..Number::default()
        };
        fields::number_box(ui, "Shake strength", &mut strength, &strong, width);
        let long = Number {
            speed: 0.01,
            range: 0.0..=10.0,
            decimals: 2,
            unit: " s",
            ..Number::default()
        };
        fields::number_box(ui, "Shake seconds", &mut seconds, &long, width);
        if widgets::plain(ui, "Shake").clicked() {
            live.shake = Some((strength, seconds));
        }
    });
    ui.data_mut(|d| d.insert_temp(key, (strength, seconds)));
    widgets::sentence(
        ui,
        "Feel a shake's numbers while playing: game code's Camera.shake(strength, seconds) does the same.",
    );
}
