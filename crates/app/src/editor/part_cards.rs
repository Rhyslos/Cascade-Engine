//! The Skeleton, Effect, Text and Projectile cards.

use super::properties::Pending;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::size;
use crate::ui::widgets;
use eframe::egui::{self};
use game::world::{EntityId, World};

/// The Projectile card of the entity `id`, picked alone: its Speed, how far it
/// Goes at most (0 for no limit), and whether walls and things it hits
/// Stop it; its ⋯ menu removes it. `add` (asked by + Component) makes it a
/// projectile: 12 units a second, 20 units at most, stopped by both. Gives back
/// an undo step's name when a change is to be kept, as [`zone_card`]
/// does.
/// The Skeleton card of the entity `id`, if it has a skeleton (or one is
/// being added): which skeleton file, from `files` (their IDs and names),
/// and which of its `clips` it plays as the game starts. A new one takes
/// the first file there is. Gives back the step's name when something
/// changed.
pub(super) fn skeleton_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    files: &[(String, String)],
    clips: &[String],
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.skeleton.clone();
    let mut skeleton = before.clone();
    let mut remove = false;
    match &mut skeleton {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Skeleton",
                |ui| {
                    if widgets::menu_row(ui, "Remove the skeleton", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "File", |ui| {
                        let mut names: Vec<&str> = vec!["None"];
                        names.extend(files.iter().map(|(_, n)| n.as_str()));
                        let at = files
                            .iter()
                            .position(|(key, _)| *key == shown.file)
                            .map_or(0, |at| at + 1);
                        let mut chosen = at;
                        if fields::dropdown(ui, "Skeleton file", &mut chosen, &names, f32::INFINITY)
                            && chosen != at
                        {
                            shown.file = chosen
                                .checked_sub(1)
                                .and_then(|at| files.get(at))
                                .map(|(key, _)| key.clone())
                                .unwrap_or_default();
                            // Another skeleton's clips aren't this one's.
                            shown.clip = None;
                            pending.step = Some(format!("Change {name}'s skeleton"));
                        }
                    });
                    fields::row(ui, "Animation", |ui| {
                        let mut names: Vec<&str> = vec!["None"];
                        names.extend(clips.iter().map(String::as_str));
                        let at = shown
                            .clip
                            .as_ref()
                            .and_then(|c| clips.iter().position(|n| n == c))
                            .map_or(0, |at| at + 1);
                        let mut chosen = at;
                        if fields::dropdown(
                            ui,
                            "Bone animation",
                            &mut chosen,
                            &names,
                            f32::INFINITY,
                        ) && chosen != at
                        {
                            shown.clip = chosen.checked_sub(1).map(|c| clips[c].clone());
                            pending.step = Some(format!("Change {name}'s bone animation"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Its bones' pictures are drawn on it, turned as the skeleton file says, or moving with its animation as the game plays. Library › New skeleton makes one; animations are made under its Skeleton page.",
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s skeleton"));
            }
        }
        None => {
            if add {
                skeleton = Some(Box::new(game::skeletons::OnEntity {
                    file: files
                        .first()
                        .map(|(key, _)| key.clone())
                        .unwrap_or_default(),
                    ..game::skeletons::OnEntity::default()
                }));
                pending.step = Some(format!("Give {name} a skeleton"));
            }
        }
    }
    if remove {
        skeleton = None;
    }
    if skeleton != before {
        world.get_mut(id)?.skeleton = skeleton;
    }
    pending.take()
}

/// The Effect card of the entity `id`, if it has an effect (or one is
/// being added): which effect, from `files` (their IDs and names). A new
/// one takes the first there is. Gives back the step's name when
/// something changed.
pub(super) fn effect_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    files: &[(String, String)],
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.effect.clone();
    let mut effect = before.clone();
    let waits = entity.effect_off;
    let mut plays = !waits;
    match &mut effect {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Effect",
                |ui| {
                    if widgets::menu_row(ui, "Remove the effect", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "File", |ui| {
                        let mut names: Vec<&str> = vec!["None"];
                        names.extend(files.iter().map(|(_, n)| n.as_str()));
                        let at = files
                            .iter()
                            .position(|(key, _)| key == shown)
                            .map_or(0, |at| at + 1);
                        let mut chosen = at;
                        if fields::dropdown(ui, "Effect file", &mut chosen, &names, f32::INFINITY)
                            && chosen != at
                        {
                            *shown = chosen
                                .checked_sub(1)
                                .and_then(|at| files.get(at))
                                .map(|(key, _)| key.clone())
                                .unwrap_or_default();
                            pending.step = Some(format!("Change {name}'s effect"));
                        }
                    });
                    if fields::checkbox_row(ui, "Plays from the start", &mut plays).changed() {
                        pending.step = Some(format!("Change {name}'s effect"));
                    }
                    widgets::sentence(
                        ui,
                        "It plays where the entity stands while the game runs, starting again as each round ends: a torch, smoke from a chimney. Game code turns it on and off with entity.effectOn. Effects are made on the Effects tab; game code plays one once with Effects.play.",
                    );
                },
            );
            if remove_asked.get() {
                effect = None;
                plays = true;
                pending.step = Some(format!("Remove {name}'s effect"));
            }
        }
        None => {
            if add {
                effect = Some(
                    files
                        .first()
                        .map(|(key, _)| key.clone())
                        .unwrap_or_default(),
                );
                pending.step = Some(format!("Give {name} an effect"));
            }
        }
    }
    if plays == waits {
        world.get_mut(id)?.effect_off = !plays;
    }
    if effect != before {
        world.get_mut(id)?.effect = effect;
    }
    pending.take()
}

/// The Text card of the entity `id`, if it has text in the world (or text
/// is being added): its words, size and colour, as a screen's text has
/// them. Gives back the step's name when something changed, and none while
/// a field is still held.
pub(super) fn text_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    use game::texts::{BIGGEST, Text};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.text.clone();
    let mut text = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut text {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Text",
                |ui| {
                    if widgets::menu_row(ui, "Remove the text", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Words", |ui| {
                        let mut words = shown.words.clone();
                        let r = fields::text_box(ui, "Words", &mut words, "12", f32::INFINITY);
                        if words != shown.words {
                            shown.set_words(&words);
                        }
                        holding |= pending.note(&r, || whose("words"));
                    });
                    fields::row(ui, "Text size", |ui| {
                        let number = Number::whole(1.0, f64::from(BIGGEST)).unit(" px");
                        let r = fields::number_box(
                            ui,
                            "Text size",
                            &mut shown.size,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("text size"));
                    });
                    fields::row(ui, "Colour", |ui| {
                        let (changed, open) =
                            fields::colour_box(ui, "Text colour", &mut shown.colour, false);
                        if changed {
                            pending.step = Some(whose("text colour"));
                        }
                        holding |= open;
                    });
                    fields::row(ui, "Offset", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in [
                            (0, Axis::X, "Text offset across"),
                            (1, Axis::Y, "Text offset up"),
                        ] {
                            let number = Number::default().on(axis);
                            let r =
                                fields::number_box(ui, field, &mut shown.offset[n], &number, width);
                            holding |= pending.note(&r, || whose("text's offset"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Drawn centred on the entity's place moved by its offset (over a head, say), in the font screens use. It moves, turns, grows, tints and hides with the entity. Game code sets entity.text.",
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s text"));
            }
        }
        None => {
            if add {
                text = Some(Box::new(Text::default()));
                pending.step = Some(format!("Give {name} text"));
            }
        }
    }
    if remove {
        text = None;
    }
    if text != before {
        world.get_mut(id)?.text = text;
    }
    if holding {
        return None;
    }
    pending.take()
}

pub(super) fn projectile_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    layer_names: &[String],
) -> Option<String> {
    use game::projectiles::{FASTEST, FURTHEST, Projectile};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.projectile.clone();
    let mut projectile = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut projectile {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Projectile",
                |ui| {
                    if widgets::menu_row(ui, "Remove the projectile", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Speed", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(FASTEST),
                            decimals: 1,
                            speed: 0.1,
                            ..Number::default()
                        }
                        .unit(" a second");
                        let r = fields::number_box(
                            ui,
                            "Projectile speed",
                            &mut shown.speed,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("projectile's speed"));
                    });
                    fields::row(ui, "Goes at most", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(FURTHEST),
                            decimals: 1,
                            speed: 0.1,
                            ..Number::default()
                        }
                        .unit(" units");
                        let r = fields::number_box(
                            ui,
                            "How far the projectile goes",
                            &mut shown.range,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("projectile's range"));
                    });
                    fields::row(ui, "Stops on", |ui| {
                        ui.horizontal(|ui| {
                            for (on, label, what) in [
                                (&mut shown.stops_on_walls, "walls", "projectile's walls"),
                                (
                                    &mut shown.stops_on_things,
                                    "what it hits",
                                    "projectile's hits",
                                ),
                            ] {
                                if fields::checkbox_words(ui, label, label, on).changed() {
                                    pending.step = Some(whose(what));
                                }
                                ui.add_space(size::GAP);
                            }
                        });
                    });
                    fields::row(ui, "Hits layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose("projectile's layers"));
                        }
                    });
                    fields::row(ui, "One-way", |ui| {
                        use game::rays::OneWay;
                        let ways = [OneWay::Always, OneWay::FromAbove, OneWay::Never];
                        let names = ["Stop it", "Only from above", "Let it through"];
                        let now = ways.iter().position(|w| *w == shown.one_way).unwrap_or(0);
                        let mut chosen = now;
                        if fields::dropdown(
                            ui,
                            "One-way platforms",
                            &mut chosen,
                            &names,
                            f32::INFINITY,
                        ) && chosen != now
                        {
                            shown.one_way = ways[chosen];
                            pending.step = Some(whose("projectile's one-way platforms"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Flies the way it faces (its turn, mirrored for the other way). Its code hears Hit with what it hit, and that hears HitBy. 0 goes on for ever; walls are tile maps and lines of ground. It meets only what's on the layers it hits, so a side's bullets can pass through their own side (game code sets entity.hitsLayers); one-way platforms stop it, stop it only coming down, or let it through.",
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s projectile"));
            }
        }
        None => {
            if add {
                projectile = Some(Box::new(Projectile::default()));
                pending.step = Some(format!("Make {name} a projectile"));
            }
        }
    }
    if remove {
        projectile = None;
    }
    if projectile != before {
        world.get_mut(id)?.projectile = projectile;
    }
    if holding {
        return None;
    }
    pending.take()
}
