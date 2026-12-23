//! The scatter brush: dragging across the level drops copies of what's
//! picked, each turned, sized and mirrored a little at random. Taken up from
//! an entity's menu; its settings are a card on top of Properties.

use super::viewport::View;
use super::{Editor, selection};
use crate::ui::fields::{self, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, vec2};
use game::random::Random;
use game::world::EntityId;

/// The most copies one stroke drops.
const MOST_DROPPED: usize = 1000;

/// How the copies differ, kept from one use of the brush to the next.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Scatter {
    /// The least room between two copies, in units.
    apart: f32,
    /// The furthest one is turned either way, in degrees.
    turn: f32,
    /// The smallest and biggest they're sized, times what's copied.
    sizes: [f32; 2],
    /// Whether about half are mirrored.
    mirror: bool,
}

impl Default for Scatter {
    fn default() -> Self {
        Self {
            apart: 1.0,
            turn: 5.0,
            sizes: [0.9, 1.1],
            mirror: true,
        }
    }
}

/// The brush, while it's in hand.
#[derive(Debug)]
struct Brush {
    /// What's copied, one of them at random each time. Picking anything
    /// else puts the brush down.
    sources: Vec<EntityId>,
    random: Random,
    /// Where this stroke's pointer was last looked at.
    last: Option<[f32; 2]>,
    /// The copies dropped since the brush was taken up, and where, so going
    /// over a place again doesn't pile more on it.
    taken: Vec<(EntityId, [f32; 2])>,
    /// This stroke's copies: one undo step.
    dropped: Vec<EntityId>,
}

/// The scatter brush: its settings, and the brush if it's in hand.
#[derive(Debug, Default)]
pub(crate) struct Scattering {
    how: Scatter,
    brush: Option<Brush>,
}

impl Scattering {
    pub(super) fn put_down(&mut self) {
        self.brush = None;
    }
}

/// The places from `from` to `to`, `step` apart, `to` among them.
fn along(from: [f32; 2], to: [f32; 2], step: f32) -> Vec<[f32; 2]> {
    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    let steps = (dx.hypot(dy) / step.max(f32::EPSILON)).ceil();
    let steps = if steps.is_finite() {
        steps.clamp(1.0, MOST_DROPPED as f32) as usize
    } else {
        1
    };
    (1..=steps)
        .map(|n| {
            let t = n as f32 / steps as f32;
            [from[0] + dx * t, from[1] + dy * t]
        })
        .collect()
}

impl Editor {
    /// Takes up the brush with what's picked, its copies as far apart as the
    /// widest is wide.
    pub(super) fn take_up_scatter(&mut self) {
        let sources: Vec<EntityId> = selection::tops(&self.world, self.selection.ids())
            .into_iter()
            .filter(|id| !self.world.get(*id).is_some_and(|e| e.in_copy))
            .collect();
        if sources.is_empty() || self.running() {
            self.message = Some("Pick what to scatter in the level first".to_string());
            return;
        }
        self.selection.set(sources.clone());
        let widest = sources
            .iter()
            .map(|id| 2.0 * self.half_width(*id))
            .fold(0.0, f32::max);
        self.scattering.how.apart = if widest > 0.0 { widest } else { 1.0 };
        self.painting.tool = None;
        self.scattering.brush = Some(Brush {
            sources,
            random: Random::new(super::effects_tab::fresh_seed()),
            last: None,
            taken: Vec::new(),
            dropped: Vec::new(),
        });
        self.message = Some("Drag across the level to scatter copies; Esc stops".to_string());
    }

    /// `Esc` puts the brush down. Whether it was in hand.
    pub(super) fn scatter_keys(&mut self, input: &egui::InputState) -> bool {
        let done = self.scattering.brush.is_some() && input.key_pressed(egui::Key::Escape);
        if done {
            self.end_scatter_stroke();
            self.scattering.put_down();
        }
        done
    }

    /// Whether the brush is in hand, put down if something else is picked
    /// or painted with, or the game runs.
    fn scatter_in_hand(&mut self) -> bool {
        let Some(brush) = &self.scattering.brush else {
            return false;
        };
        let still = brush.sources == self.selection.ids()
            && self.painting.tool.is_none()
            && !self.running();
        if !still {
            self.end_scatter_stroke();
            self.scattering.put_down();
        }
        still
    }

    /// Drops copies where the view is pressed or dragged across. Whether the
    /// brush is in hand, so a click doesn't pick.
    pub(super) fn scatter_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
    ) -> bool {
        if !self.scatter_in_hand() {
            return false;
        }
        let (down, pointer) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
        let at = pointer.filter(|p| view.picture.contains(*p));
        if down && response.is_pointer_button_down_on() {
            if let Some(at) = at {
                self.scatter_to(view.world_at(at));
            }
        } else {
            self.end_scatter_stroke();
        }
        if let Some(at) = at.filter(|_| response.hovered()) {
            let edge =
                view.screen_of([view.world_at(at)[0] + self.scattering.how.apart / 2.0, 0.0]);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            self.scatter_ring = Some((at, (edge.x - at.x).abs()));
        }
        true
    }

    /// The ring round the pointer showing how far apart copies are dropped.
    pub(super) fn draw_scatter_ring(&mut self, ui: &egui::Ui, view: &View) {
        if let Some((at, reach)) = self.scatter_ring.take() {
            ui.painter().with_clip_rect(view.picture).circle_stroke(
                at,
                reach.max(2.0),
                egui::Stroke::new(1.0, colour::ACCENT),
            );
        }
    }

    /// Goes on with the stroke to `to`, dropping a copy wherever there's
    /// room on the way.
    fn scatter_to(&mut self, to: [f32; 2]) {
        let how = self.scattering.how.clone();
        let step = self.snapping.step(self.pixels.per_unit);
        let Some(brush) = &mut self.scattering.brush else {
            return;
        };
        if brush.last.is_none() {
            // An undone stroke's places are free again.
            let world = &self.world;
            brush.taken.retain(|(id, _)| world.get(*id).is_some());
        }
        let places = match brush.last.replace(to) {
            Some(from) => along(from, to, how.apart / 4.0),
            None => vec![to],
        };
        for place in places {
            let place = step.map_or(place, |step| selection::snapped(place, step, 0.0));
            // A hair less than apart, so copies on the grid's steps fit.
            let room = brush
                .taken
                .iter()
                .all(|(_, [x, y])| (x - place[0]).hypot(y - place[1]) >= how.apart * 0.999);
            if !room || brush.dropped.len() >= MOST_DROPPED {
                continue;
            }
            let random = &mut brush.random;
            let source = brush.sources[random.int(0, brush.sources.len() as i64 - 1) as usize];
            let mut between = |low: f32, high: f32| low + (high - low) * random.float() as f32;
            let turn = between(-how.turn, how.turn).to_radians();
            let sized = between(how.sizes[0], how.sizes[1]);
            let mirrored = how.mirror && between(0.0, 1.0) < 0.5;
            let Some(copy) = selection::copy_beside(&mut self.world, source) else {
                continue;
            };
            let place_in = self
                .world
                .get(copy)
                .and_then(|e| e.parent())
                .and_then(|p| self.world.world_transform(p))
                .map_or(place, |parent| parent.into_local(place));
            if let Some(at) = self.world.place_mut(copy) {
                at.position = place_in;
                at.rotation += turn;
                at.scale = (at.scale * sized).clamp(0.01, 100.0);
                at.flip_x ^= mirrored;
            }
            brush.taken.push((copy, place));
            brush.dropped.push(copy);
        }
    }

    /// Ends the stroke going on, if one is: what it dropped is one undo step.
    fn end_scatter_stroke(&mut self) {
        let Some(brush) = &mut self.scattering.brush else {
            return;
        };
        brush.last = None;
        let dropped = std::mem::take(&mut brush.dropped);
        if dropped.is_empty() {
            return;
        }
        let step = selection::step_name(&self.world, "Scatter", &dropped);
        self.commit(&step);
        self.message = Some(step);
    }

    /// The brush's card, on top of Properties while it's in hand.
    pub(super) fn scatter_card(&mut self, ui: &mut egui::Ui) {
        if !self.scatter_in_hand() {
            return;
        }
        let how = &mut self.scattering.how;
        let mut done = false;
        fields::card(ui, "Scatter brush", |ui| {
            widgets::sentence(
                ui,
                "Drag across the level to drop copies of what's picked. Going over a place again fills only the gaps.",
            );
            fields::row(ui, "Apart", |ui| {
                let apart = Number {
                    speed: 0.05,
                    range: 0.05..=100.0,
                    ..Number::default()
                }
                .unit(" units");
                fields::number_box(ui, "Apart", &mut how.apart, &apart, f32::INFINITY);
            });
            fields::row(ui, "Turned", |ui| {
                let turn = Number {
                    speed: 1.0,
                    decimals: 0,
                    range: 0.0..=180.0,
                    ..Number::default()
                }
                .unit("° either way");
                fields::number_box(ui, "Turned", &mut how.turn, &turn, f32::INFINITY);
            });
            fields::row(ui, "Sized", |ui| {
                let width = fields::share_of(ui, 2);
                let sized = |unit| {
                    Number {
                        speed: 0.01,
                        range: 0.1..=10.0,
                        ..Number::default()
                    }
                    .unit(unit)
                };
                let [least, most] = &mut how.sizes;
                fields::number_box(ui, "Smallest", least, &sized("× least"), width);
                fields::number_box(ui, "Biggest", most, &sized("× most"), width);
            });
            fields::row(ui, "Mirrored", |ui| {
                fields::checkbox_words(ui, "Mirror some", "About half", &mut how.mirror);
            });
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 0.0),
                egui::Layout::right_to_left(egui::Align::Min),
                |ui| done = widgets::plain(ui, "Done").clicked(),
            );
        });
        if done {
            self.scattering.put_down();
        }
    }
}

#[cfg(test)]
#[path = "scattering_tests.rs"]
mod tests;
