//! Paths' cards in Properties (Alpha 1): the Path card, on an entity
//! that is a path, and the Follows a path card, on one that follows a
//! path, with the Path card of the path it follows under it. A path's
//! points are drawn and moved in the view (`path_points.rs`).

use super::properties::Pending;
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui;
use game::paths::{FASTEST, Follows, Goes, LONGEST_WAIT, Path};
use game::world::{EntityId, World};

/// How a follower goes, in the dropdown's order, with their names.
const GOES: [(Goes, &str); 3] = [
    (Goes::BackAndForth, "Back and forth"),
    (Goes::Round, "Round"),
    (Goes::Once, "Once"),
];

/// The Path card of the entity `id`, if it's a path (or one is `add`ed,
/// asked by + Component): how many Points it has, its Shape (open, or
/// going round from the last point to the first), and Draw it again in
/// the view (taking its points away to click new ones); its ⋯ menu
/// removes it. Shown for the path a follower follows, `on` names it
/// instead of the menu. Gives back an undo step's name when a change is
/// to be kept.
pub(super) fn path_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    on: Option<&str>,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.path.clone();
    let mut path = before.clone();
    match &mut path {
        Some(shown) => match on {
            Some(on) => {
                fields::card_with_note(ui, "Path", &format!("on “{on}”"), |ui| {
                    path_rows(ui, pending, shown, &name, true);
                });
            }
            None => {
                let remove_asked = std::cell::Cell::new(false);
                fields::card_with_menu(
                    ui,
                    "Path",
                    |ui| {
                        if widgets::menu_row(ui, "Remove the path", "").clicked() {
                            remove_asked.set(true);
                            ui.close();
                        }
                    },
                    |ui| path_rows(ui, pending, shown, &name, false),
                );
                if remove_asked.get() {
                    path = None;
                    pending.step = Some(format!("Remove {name}'s path"));
                }
            }
        },
        None => {
            if add {
                path = Some(Path::default());
                pending.step = Some(format!("Make {name} a path"));
            }
        }
    }
    if path != before {
        world.get_mut(id)?.path = path;
    }
    pending.take()
}

/// The Path card's rows. `elsewhere` when it's shown for a follower: its
/// words then say to pick the path to move its points.
fn path_rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut Path,
    name: &str,
    elsewhere: bool,
) {
    fields::row(ui, "Points", |ui| {
        let count = if shown.points.is_empty() {
            "none yet: click in the view".to_string()
        } else {
            shown.points.len().to_string()
        };
        widgets::label(ui, &count, text::row(), colour::TEXT_PRIMARY);
    });
    fields::row(ui, "Shape", |ui| {
        let names = ["Open", "Round"];
        let now = usize::from(shown.closed);
        let mut chosen = now;
        if fields::dropdown(ui, "Path shape", &mut chosen, &names, f32::INFINITY) && chosen != now {
            shown.closed = chosen == 1;
            pending.step = Some(format!("Change {name}'s shape"));
        }
    });
    if elsewhere {
        widgets::sentence(
            ui,
            "Its points move with the path picked: click its line in the view.",
        );
        return;
    }
    if !shown.points.is_empty() {
        fields::row(ui, "", |ui| {
            if widgets::plain(ui, "Draw it again in the view").clicked() {
                shown.points.clear();
                pending.step = Some(format!("Draw {name} again"));
            }
        });
    }
    widgets::sentence(
        ui,
        if shown.points.is_empty() {
            "Click in the view to place its points. Enter ends it; clicking the first point ends it going round. Esc takes the points back."
        } else {
            "Drag a point to move it, click + between two to add one, and Delete takes the picked one away. Something follows it with + Component › Follows a path."
        },
    );
}

/// Whether the entity `id` can follow `other`'s path: any path but its
/// own and its children's (those move with it, and would carry it away).
pub(super) fn can_follow(world: &World, other: EntityId, id: EntityId) -> bool {
    world.get(other).is_some_and(|e| e.path.is_some()) && !within(world, other, id)
}

/// Whether `id` is `top` or one of its children, grandchildren and so on.
fn within(world: &World, id: EntityId, top: EntityId) -> bool {
    let mut up = Some(id);
    while let Some(at) = up {
        if at == top {
            return true;
        }
        up = world.get(at).and_then(|e| e.parent());
    }
    false
}

/// The Follows a path card of the entity `id`, if it follows one (or it's
/// `add`ed, asked by + Component, following the first path it can): its
/// Path, Speed, how it Goes, where it Starts at, how long it Waits at each
/// point, and, when it has a collider, whether it Carries what stands on
/// it; its ⋯ menu stops it following. Under it, the Path card of the path
/// it follows. Gives back an undo step's name when a change is to be kept.
pub(super) fn follows_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.follows.clone();
    let carried_before = entity.collider.as_ref().map(|c| c.carries);
    let mut follows = before.clone();
    let mut carries = carried_before;
    // Whether there's a path to follow, and the first, found without
    // listing them all.
    let first_path = world
        .iter()
        .map(|(other, _)| other)
        .find(|other| can_follow(world, *other, id));
    let mut holding = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut follows {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_with_menu(
                ui,
                "Follows a path",
                |ui| {
                    if widgets::menu_row(ui, "Stop following the path", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    if super::properties::pick_from_world(
                        ui,
                        "Path",
                        &mut shown.path,
                        world,
                        |other, _| can_follow(world, other, id),
                    ) {
                        pending.step = Some(whose("path"));
                    }
                    fields::row(ui, "Speed", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(FASTEST),
                            decimals: 1,
                            speed: 0.1,
                            ..Number::default()
                        }
                        .unit(" units/s");
                        let r = fields::number_box(
                            ui,
                            "Following speed",
                            &mut shown.speed,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("speed along its path"));
                    });
                    fields::row(ui, "Goes", |ui| {
                        let names = GOES.map(|(_, n)| n);
                        let now = GOES.iter().position(|(g, _)| *g == shown.goes).unwrap_or(0);
                        let mut chosen = now;
                        if fields::dropdown(ui, "How it goes", &mut chosen, &names, f32::INFINITY)
                            && chosen != now
                        {
                            shown.goes = GOES[chosen].0;
                            pending.step = Some(whose("way along its path"));
                        }
                    });
                    fields::row(ui, "Starts at", |ui| {
                        let mut share = shown.start * 100.0;
                        let number = Number {
                            range: 0.0..=100.0,
                            decimals: 0,
                            speed: 0.5,
                            ..Number::default()
                        }
                        .unit("%");
                        let r = fields::number_box(
                            ui,
                            "Where it starts",
                            &mut share,
                            &number,
                            f32::INFINITY,
                        );
                        if r.changed() {
                            shown.start = (share / 100.0).clamp(0.0, 1.0);
                        }
                        holding |= pending.note(&r, || whose("start along its path"));
                    });
                    fields::row(ui, "Waits", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(LONGEST_WAIT),
                            decimals: 1,
                            speed: 0.05,
                            ..Number::default()
                        }
                        .unit(" s at each point");
                        let r = fields::number_box(
                            ui,
                            "Wait at each point",
                            &mut shown.wait,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("wait at each point"));
                    });
                    if let Some(on) = carries.as_mut() {
                        let r = fields::checkbox_row(ui, "Carries what stands on it", on);
                        pending.note(&r, || whose("carrying"));
                    }
                    widgets::sentence(
                        ui,
                        if first_path.is_none() {
                            "There's no path to follow yet: make one with Create › Path."
                        } else {
                            "Back and forth, round (from the last point to the first), or once. It moves along while playing, from where it starts. Game code: entity.pathPaused, pathAt, and PathEnded."
                        },
                    );
                },
            );
            if remove_asked.get() {
                follows = None;
                pending.step = Some(format!("Stop {name} following a path"));
            }
        }
        None => {
            if add {
                follows = Some(Box::new(Follows {
                    path: first_path,
                    ..Follows::default()
                }));
                pending.step = Some(format!("Make {name} follow a path"));
            }
        }
    }
    if follows != before {
        world.get_mut(id)?.follows = follows.clone();
    }
    if carries != carried_before
        && let Some(on) = carries
        && let Some(collider) = world.get_mut(id).and_then(|e| e.collider.as_mut())
    {
        collider.carries = on;
    }
    let kept = pending.take();
    // The path it follows, under its card.
    if let Some(path) = follows.and_then(|f| f.path).filter(|p| *p != id) {
        let on = world.get(path).map(|e| e.name.clone()).unwrap_or_default();
        // A path from a copy's file is the file's: shown, not changed here.
        let from_file = world.get(path).is_some_and(|e| e.in_copy);
        let step = ui
            .add_enabled_ui(!from_file, |ui| {
                path_card(ui, world, pending, path, false, Some(&on))
            })
            .inner;
        if step.is_some() {
            return step;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::world::Transform;

    #[test]
    fn a_follower_can_follow_any_path_but_its_own_and_its_children_s() {
        let mut world = World::default();
        let lift = world.spawn("Lift", Transform::default());
        let own = world.spawn_child(lift, "Own track", Transform::default());
        let deeper = world.spawn_child(own, "Deeper", Transform::default());
        let track = world.spawn("Track", Transform::default());
        let crate_ = world.spawn("Crate", Transform::default());
        for id in [lift, own, deeper, track] {
            world.get_mut(id).unwrap().path = Some(Path::default());
        }
        let _ = crate_;
        let names = |follower| -> Vec<String> {
            world
                .iter()
                .filter(|(other, _)| can_follow(&world, *other, follower))
                .map(|(_, e)| e.name.clone())
                .collect()
        };
        assert_eq!(names(lift), ["Track"]);
        // A brother or sister's is fine.
        assert_eq!(names(own), ["Lift", "Track"]);
    }
}
