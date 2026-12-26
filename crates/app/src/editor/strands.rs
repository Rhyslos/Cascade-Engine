//! Strands and the surface of water drawn, over the level and in the game,
//! as short pieces of ribbon; and the Strands card, in Properties.

use super::between::Between;
use super::properties::Pending;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::widgets;
use eframe::egui;
use game::ripples::Ripples;
use game::strands::{LONGEST, MOST, Strand, Strands};
use game::world::{EntityId, World};
use render::{PictureId, Ribbon, Sprite};

/// What hangs, grows and ripples in the level, as it is now.
#[derive(Debug, Default)]
pub(super) struct Soft {
    strands: Strands,
    ripples: Ripples,
}

fn between_colours(from: [f32; 4], to: [f32; 4], share: f32) -> [f32; 4] {
    [0, 1, 2, 3].map(|n: usize| from[n] + (to[n] - from[n]) * share)
}

/// Each point of a strand with the way across it there, a unit long.
fn across(points: &[[f32; 2]]) -> Vec<([f32; 2], [f32; 2])> {
    let last = points.len() - 1;
    let side = |n: usize| {
        let (a, b) = (points[n.saturating_sub(1)], points[(n + 1).min(last)]);
        let by = [b[0] - a[0], b[1] - a[1]];
        let long = by[0].hypot(by[1]).max(1.0e-6);
        [-by[1] / long, by[0] / long]
    };
    (0..=last).map(|n| (points[n], side(n))).collect()
}

impl Soft {
    /// Lets it all go: the game stopped, or went to another level.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Moves it all on to `time` in what's `seen`; `still` while the game's
    /// stopped.
    pub(super) fn step(&mut self, world: &World, time: f64, seen: &[[f32; 2]; 2], still: bool) {
        self.strands.step(world, time, seen, still);
        self.ripples.step(world, time, seen, still);
    }

    /// The sprites showing it all, each on its entity's layer. `square` is one
    /// white pixel, and `time` the game's, for the water's own waves.
    pub(super) fn sprites(
        &self,
        world: &World,
        time: f64,
        between: &Between,
        square: PictureId,
    ) -> Vec<Sprite> {
        let mut sprites = Vec::new();
        for (id, strand, points) in self.strands.each() {
            let Some(place) = world.draw_place(id).filter(|_| !world.hidden(id)) else {
                continue;
            };
            let drawn = crate::level_sprites::drawn_at(world, &place, None);
            let by = between.shift(world, id);
            let scale = world.world_transform(id).map_or(1.0, |t| t.scale.abs());
            let last = (points.len() - 1).max(1) as f32;
            let edges: Vec<[[f32; 2]; 2]> = across(points)
                .into_iter()
                .enumerate()
                .map(|(n, (at, side))| {
                    let share = n as f32 / last;
                    let [from, to] = strand.thick;
                    let half = (from + (to - from) * share) * 0.5 * scale;
                    [-half, half].map(|far| [0, 1].map(|x: usize| at[x] + by[x] + side[x] * far))
                })
                .collect();
            for (n, two) in edges.windows(2).enumerate() {
                let share = (n as f32 + 0.5) / last;
                sprites.push(drawn.on(Sprite {
                    tint: between_colours(strand.colour, strand.tip, share),
                    ..piece(square, two[0], two[1])
                }));
            }
        }
        for (id, [low, high], heights) in self.ripples.each(world, time) {
            let look = world.get(id).and_then(|e| {
                let area = e.zone.as_ref()?.area.as_deref()?;
                area.drawn.clone()
            });
            let (Some(look), Some(place)) = (look, world.draw_place(id)) else {
                continue;
            };
            if world.hidden(id) {
                continue;
            }
            let drawn = crate::level_sprites::drawn_at(world, &place, None);
            let by = between.shift(world, id);
            let apart = (high[0] - low[0]) / (heights.len() - 1) as f32;
            let top = |n: usize| {
                let x = low[0] + apart * n as f32 + by[0];
                [x, (high[1] + heights[n]).max(low[1]) + by[1]]
            };
            for n in 1..heights.len() {
                let (a, b) = (top(n - 1), top(n));
                let down = |p: [f32; 2]| [p[0], low[1] + by[1]];
                sprites.push(drawn.on(Sprite {
                    tint: look.colour,
                    ..piece(square, [down(a), a], [down(b), b])
                }));
                if look.line > 0.0 {
                    let under = |p: [f32; 2]| [p[0], p[1] - look.line];
                    sprites.push(drawn.on(Sprite {
                        tint: look.top,
                        ..piece(square, [under(a), a], [under(b), b])
                    }));
                }
            }
        }
        sprites
    }
}

/// The piece between two edges, one after the other.
fn piece(square: PictureId, from: [[f32; 2]; 2], to: [[f32; 2]; 2]) -> Sprite {
    Sprite::ribbon(
        square,
        from[0],
        Ribbon {
            to: [from[1], to[0], to[1]],
            solid: [1.0, 1.0],
        },
    )
}

/// A row of one or two numbers, named by `names`: whether one's held.
fn numbers(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    label: &str,
    values: &mut [f32],
    (range, axes): ([f32; 2], Option<[Axis; 2]>),
    whose: &dyn Fn() -> String,
) -> bool {
    fields::row(ui, label, |ui| {
        let width = fields::share_of(ui, values.len());
        let mut holding = false;
        for (n, value) in values.iter_mut().enumerate() {
            let mut number = Number {
                range: f64::from(range[0])..=f64::from(range[1]),
                decimals: 2,
                speed: 0.02,
                ..Number::default()
            };
            if let Some(axis) = axes.and_then(|a| a.into_iter().nth(n)) {
                number = number.on(axis);
            }
            let r = fields::number_box(ui, &format!("Strand {label} {n}"), value, &number, width);
            holding |= pending.note(&r, whose);
        }
        holding
    })
}

/// The card's rows: whether a number's being held.
fn rows(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    shown: &mut Strand,
    whose: &dyn Fn() -> String,
) -> bool {
    let mut holding = false;
    fields::row(ui, "Make it", |ui| {
        let made = [
            ("Rope", Strand::default()),
            ("Grass", Strand::grass()),
            ("Cape", Strand::cloth()),
        ];
        for (name, made) in made {
            if widgets::plain(ui, name).clicked() {
                *shown = made;
                pending.step = Some(whose());
            }
        }
    });
    fields::row(ui, "It", |ui| {
        let words = [(false, "Hangs"), (true, "Grows up")];
        if widgets::segmented(ui, "Strands grow", &mut shown.grows, &words) {
            pending.step = Some(whose());
        }
    });
    let far = [-LONGEST, LONGEST];
    let both = Some([Axis::X, Axis::Y]);
    holding |= numbers(ui, pending, "Starts at", &mut shown.at, (far, both), whose);
    let mut held = shown.to.is_some();
    let r = fields::checkbox_row(ui, "Its other end is held", &mut held);
    pending.note(&r, whose);
    if held != shown.to.is_some() {
        shown.to = held.then(|| [shown.at[0] + shown.long * 0.8, shown.at[1]]);
    }
    if let Some(to) = &mut shown.to {
        holding |= numbers(ui, pending, "Held at", to, (far, both), whose);
    }
    let long = std::slice::from_mut(&mut shown.long);
    holding |= numbers(ui, pending, "Long", long, ([0.05, LONGEST], None), whose);
    let thick = &mut shown.thick;
    holding |= numbers(ui, pending, "Thick", thick, ([0.0, 20.0], None), whose);
    fields::row(ui, "How many", |ui| {
        let number = Number::whole(1.0, f64::from(MOST));
        let r = fields::number_box(
            ui,
            "How many strands",
            &mut shown.count,
            &number,
            f32::INFINITY,
        );
        holding |= pending.note(&r, whose);
    });
    if shown.count > 1 {
        let across = std::slice::from_mut(&mut shown.across);
        holding |= numbers(ui, pending, "Across", across, ([0.0, LONGEST], None), whose);
    }
    for (label, colour) in [
        ("Colour", &mut shown.colour),
        ("At its tip", &mut shown.tip),
    ] {
        fields::row(ui, label, |ui| {
            let (changed, held) = fields::colour_box(ui, label, colour, false);
            if changed {
                pending.step = Some(whose());
            }
            holding |= held;
        });
    }
    let share = [0.0, 1.0];
    for (label, value, most) in [
        ("Stiff", &mut shown.stiff, share),
        ("Catches wind", &mut shown.catches, [0.0, 100.0]),
        ("Sways", &mut shown.sways, share),
    ] {
        let value = std::slice::from_mut(value);
        holding |= numbers(ui, pending, label, value, (most, None), whose);
    }
    widgets::sentence(
        ui,
        "For looks alone: they bend in the wind and as things go past, and nothing in the game touches them. Their ends are dragged in the view.",
    );
    holding
}

/// The Strands card of the entity `id`, if it has them (or they're being
/// added). Gives back the step's name when something changed.
pub(super) fn strand_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    if add {
        world.get_mut(id)?.strand = Some(Box::default());
        return Some(format!("Give {name} strands"));
    }
    let before = entity.strand.as_deref().cloned()?;
    let mut shown = before.clone();
    let mut holding = false;
    let whose = || format!("Change {name}'s strands");
    let remove = std::cell::Cell::new(false);
    fields::card_folding(
        ui,
        "Strands",
        |ui| {
            if widgets::menu_row(ui, "Remove the strands", "").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| holding = rows(ui, pending, &mut shown, &whose),
    );
    if remove.get() {
        world.get_mut(id)?.strand = None;
        pending.step = Some(format!("Remove {name}'s strands"));
    } else if shown != before {
        world.get_mut(id)?.strand = Some(Box::new(shown));
    }
    if holding {
        return None;
    }
    pending.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::world::Transform;
    use std::time::Instant;

    #[test]
    #[ignore = "the scale check, run at a stage's end"]
    fn scale_200_tufts_and_20_pools_made_into_sprites() {
        let mut world = World::default();
        for n in 0..200 {
            let id = world.spawn("Grass", Transform::at([n as f32 * 0.4 - 40.0, 0.0]));
            world.get_mut(id).unwrap().strand = Some(Box::new(Strand::grass()));
        }
        for n in 0..20 {
            let id = world.spawn("Pool", Transform::at([n as f32 * 4.0 - 40.0, 0.0]));
            let water = game::areas::ZoneArea::new(game::areas::What::Water);
            world.get_mut(id).unwrap().zone = Some(game::zones::Zone {
                shape: game::zones::ZoneShape::Box {
                    size: [3.8, 3.0],
                    offset: [0.0, 0.0],
                },
                area: Some(Box::new(water)),
                ..Default::default()
            });
        }
        let mut soft = Soft::default();
        soft.step(&world, 0.0, &[[-50.0, -20.0], [50.0, 20.0]], false);
        let between = Between::default();
        let mut times: Vec<f64> = (0..61)
            .map(|n| {
                let start = Instant::now();
                let sprites = soft.sprites(&world, f64::from(n), &between, PictureId::nth(0));
                assert!(sprites.len() > 5_000);
                start.elapsed().as_secs_f64() * 1_000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let ms = times[30];
        println!("scale | 200 tufts and 20 pools made into sprites, a frame | {ms:.3} ms");
        assert!(ms < 2.0, "{ms}");
    }
}
