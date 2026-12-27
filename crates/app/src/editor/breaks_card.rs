//! The What breaks card, in Properties: how hard a hit breaks an entity, into
//! how many bits, and how long they lie about.

use super::properties::Pending;
use crate::ui::fields::{self, Number};
use crate::ui::widgets;
use eframe::egui;
use game::body::HEAVIEST;
use game::breaking::{Breaks, LONGEST, MOST_BITS};
use game::world::{EntityId, World};

/// The What breaks card of the entity `id`, if it breaks (or is made to).
/// `moments` are the project's, by their keys. Gives back the step's name when
/// something changed.
pub(super) fn breaks_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    moments: &[(String, String)],
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let in_3d = entity.in3d.is_some();
    if add {
        // What hits in 3D weighs tonnes, a crate well under one.
        let hard = if in_3d { 4.0 } else { Breaks::default().hard };
        let breaks = Breaks {
            hard,
            ..Breaks::default()
        };
        world.get_mut(id)?.breaks = Some(Box::new(breaks));
        return Some(format!("Have {name} break"));
    }
    let has_shape = match &entity.in3d {
        Some(is) => is.collider.is_some() || !entity.children().is_empty(),
        None => entity.collider.is_some(),
    };
    let before = entity.breaks.as_deref().cloned()?;
    let mut shown = before.clone();
    let mut holding = false;
    let whose = || format!("Change how {name} breaks");
    let remove = std::cell::Cell::new(false);
    fields::card_folding(
        ui,
        "What breaks",
        |ui| {
            if widgets::menu_row(ui, "Never breaks", "").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| {
            fields::row(ui, "Bits", |ui| {
                let number = Number::whole(2.0, f64::from(MOST_BITS));
                let r = fields::number_box(ui, "Bits", &mut shown.bits, &number, f32::INFINITY);
                holding |= pending.note(&r, whose);
            });
            let mut hit = shown.hard > 0.0;
            let r = fields::checkbox_row(ui, "Broken by a hit", &mut hit);
            pending.note(&r, whose);
            if hit != (shown.hard > 0.0) {
                shown.hard = if hit { Breaks::default().hard } else { 0.0 };
            }
            let mut rows = vec![
                ("Flies apart", &mut shown.flies, 100.0, ""),
                ("Lies for", &mut shown.lasts, LONGEST, " s"),
            ];
            if in_3d {
                rows.insert(1, ("Only near", &mut shown.near, 1_000.0, " m"));
            }
            if hit {
                rows.insert(0, ("As hard as", &mut shown.hard, HEAVIEST, " strong"));
            }
            for (label, value, most, unit) in rows {
                fields::row(ui, label, |ui| {
                    let number = Number {
                        range: 0.0..=f64::from(most),
                        speed: 0.1,
                        ..Number::default()
                    }
                    .unit(unit);
                    let r = fields::number_box(ui, label, value, &number, f32::INFINITY);
                    holding |= pending.note(&r, whose);
                });
            }
            let r = fields::checkbox_row(ui, "Its bits break too", &mut shown.again);
            pending.note(&r, whose);
            if in_3d {
                let mut own = shown.inside.is_some();
                let r = fields::checkbox_row(ui, "Another colour inside", &mut own);
                pending.note(&r, whose);
                if own != shown.inside.is_some() {
                    shown.inside = own.then_some([0.5; 3]);
                }
                if let Some(inside) = &mut shown.inside {
                    fields::row(ui, "Inside", |ui| {
                        let mut step = false;
                        let changed = || step = true;
                        holding |= super::cards3d::colour_field(
                            ui,
                            "Colour inside",
                            inside,
                            false,
                            changed,
                        );
                        if step {
                            pending.step = Some(whose());
                        }
                    });
                }
            }
            let was = shown.moment.clone();
            super::materials::file_row(ui, "Moment", &mut shown.moment, moments);
            if shown.moment != was {
                pending.step = Some(whose());
            }
            widgets::sentence(
                ui,
                if in_3d && has_shape {
                    "How hard is its weight in tonnes times how fast it stops: a crate of half a tonne falling 3 m is 5. Only near leaves the rest standing while something holds it; at 0 m all of it breaks up."
                } else if has_shape {
                    "How hard is its weight times how fast it stops: 1 falling 4 units is 20. Its bits lie for good at 0 seconds. Game code breaks it with entity.breakApart() and hears Broken."
                } else {
                    "It needs a collider: that's the shape that breaks. Give it one with + Component › Collider."
                },
            );
        },
    );
    if remove.get() {
        world.get_mut(id)?.breaks = None;
        pending.step = Some(format!("Have {name} never break"));
    } else if shown != before {
        world.get_mut(id)?.breaks = Some(Box::new(shown));
    }
    if holding {
        return None;
    }
    pending.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click};
    use game::world::Transform;

    #[test]
    fn something_made_to_break_can_be_left_to_game_code() {
        let mut world = World::default();
        let id = world.spawn("Vase", Transform::default());
        let mut pending = Pending::default();
        let mut window = Window::new();
        let (mut add, mut steps) = (true, Vec::new());
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            let add = std::mem::take(&mut add);
            steps.extend(breaks_card(ui, &mut world, &mut pending, id, add, &[]));
        };
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        let hit = window.find("Broken by a hit").center();
        click(&mut window, hit, &mut draw);
        window.frame(vec![], &mut draw);
        assert_eq!(world.get(id).unwrap().breaks.as_ref().unwrap().hard, 0.0);
        assert_eq!(steps, ["Have Vase break", "Change how Vase breaks"]);
    }
}
