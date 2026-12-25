//! The Trail card, in Properties: what an entity leaves behind it as it goes,
//! and a line in the view between a ribbon's two ends.

use super::Editor;
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use game::trails::{FURTHEST, Kind, LONGEST, MOST_COPIES, Trail};
use game::world::{EntityId, Transform, World};

/// The Trail card of the entity `id`, if it has a trail (or one is being
/// added): copies or a ribbon, how long it lasts, its colour, and whether
/// it's on from the start. A new ribbon goes from its feet up its look, `tall`
/// units. Gives back the step's name when something changed.
pub(super) fn trail_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    tall: f32,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.trail.as_deref().cloned();
    let mut trail = before.clone();
    let mut holding = false;
    let whose = || format!("Change {name}'s trail");
    match &mut trail {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Trail",
                |ui| {
                    if widgets::menu_row(ui, "Remove the trail", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    let mut choose = |ui: &mut egui::Ui, row: &str, on: &mut bool, words| {
                        fields::row(ui, row, |ui| {
                            if widgets::segmented(ui, row, on, words) {
                                pending.step = Some(whose());
                            }
                        });
                    };
                    let mut ribbon = matches!(shown.kind, Kind::Ribbon { .. });
                    let was = ribbon;
                    choose(
                        ui,
                        "Kind",
                        &mut ribbon,
                        &[(false, "Copies"), (true, "Ribbon")],
                    );
                    if ribbon != was {
                        let on = shown.on;
                        *shown = match ribbon {
                            true => Trail::ribbon([[0.0, 0.0], [0.0, tall]]),
                            false => Trail::copies(),
                        };
                        shown.on = on;
                    }
                    choose(ui, "Starts", &mut shown.on, &[(false, "Off"), (true, "On")]);
                    let plain_words = &[(true, "One colour"), (false, "Its own")];
                    if let Kind::Copies { plain, .. } = &mut shown.kind {
                        choose(ui, "Coloured", plain, plain_words);
                    }
                    choose(
                        ui,
                        "Blend",
                        &mut shown.adds,
                        &[(false, "Normal"), (true, "Adds light")],
                    );
                    fields::row(ui, "Lasts", |ui| {
                        let number = Number {
                            range: 0.02..=f64::from(LONGEST),
                            decimals: 2,
                            speed: 0.01,
                            ..Number::default()
                        }
                        .unit(" s");
                        let r = fields::number_box(
                            ui,
                            "Trail lasts",
                            &mut shown.lasts,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, whose);
                    });
                    match &mut shown.kind {
                        Kind::Copies { count, .. } => {
                            fields::row(ui, "Copies", |ui| {
                                let number = Number::whole(1.0, f64::from(MOST_COPIES));
                                let r =
                                    fields::number_box(ui, "Copies", count, &number, f32::INFINITY);
                                holding |= pending.note(&r, whose);
                            });
                        }
                        Kind::Ribbon { ends } => {
                            for (row, end) in ["From", "To"].into_iter().zip(ends) {
                                fields::row(ui, row, |ui| {
                                    let width = fields::share_of(ui, 2);
                                    let axes = [(Axis::X, "across"), (Axis::Y, "up")];
                                    for ((axis, way), value) in axes.into_iter().zip(end) {
                                        let far = f64::from(FURTHEST);
                                        let number = Number {
                                            range: -far..=far,
                                            ..Number::default()
                                        }
                                        .on(axis);
                                        let label = format!("Ribbon {row} {way}");
                                        let r =
                                            fields::number_box(ui, &label, value, &number, width);
                                        holding |= pending.note(&r, whose);
                                    }
                                });
                            }
                        }
                    }
                    fields::row(ui, "Colour", |ui| {
                        let (changed, held) =
                            fields::colour_box(ui, "Trail's colour", &mut shown.colour, false);
                        if changed {
                            pending.step = Some(whose());
                        }
                        holding |= held;
                    });
                    widgets::sentence(
                        ui,
                        match shown.kind {
                            Kind::Copies { .. } => {
                                "Fading copies of how it looked, for a dash. Game code turns it on and off with entity.trailOn; an animation does on the frames ticked for it."
                            }
                            Kind::Ribbon { .. } => {
                                "A ribbon behind two points on it, for a sword or an arrow. Game code turns it on and off with entity.trailOn; an animation does on the frames ticked for it, its own or its parent's."
                            }
                        },
                    );
                },
            );
            if remove_asked.get() {
                trail = None;
                pending.step = Some(format!("Remove {name}'s trail"));
            }
        }
        None if add => {
            trail = Some(Trail::copies());
            pending.step = Some(format!("Give {name} a trail"));
        }
        None => {}
    }
    if trail != before {
        world.get_mut(id)?.trail = trail.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

impl Editor {
    /// Whether `id`'s animation shows a frame at `time` that turns trails on.
    pub(super) fn trail_frame(&self, id: EntityId, time: f64) -> bool {
        let playing = self
            .world
            .get(id)
            .and_then(|e| e.look.as_ref()?.clips.as_ref());
        let Some(playing) = playing else {
            return false;
        };
        let clip = self
            .clips_of(&playing.file)
            .and_then(|c| c.clip(&playing.clip));
        clip.filter(|clip| !clip.trail.is_empty())
            .is_some_and(|clip| {
                let count = clip.frames(playing.facing).len();
                let frame = clip.frame_at(time - playing.started, count);
                clip.trail.contains(&(frame as u32 + 1))
            })
    }

    /// Draws a line between the two ends of the picked entity's ribbon.
    pub(super) fn ribbon_line(&self, ui: &egui::Ui, view: &View) {
        let id = self.selection.ids().first().filter(|_| !self.running());
        let Some((id, entity)) = id.and_then(|id| Some((*id, self.world.get(*id)?))) else {
            return;
        };
        let kind = entity.trail.as_deref().map(|t| t.kind);
        let (Some(Kind::Ribbon { ends }), Some(placed)) = (kind, self.world.world_transform(id))
        else {
            return;
        };
        let ends = ends.map(|e| view.screen_of(placed.then(&Transform::at(e)).position));
        let painter = ui.painter().with_clip_rect(view.picture);
        painter.line_segment(ends, Stroke::new(3.0, colour::APP.gamma_multiply(0.5)));
        painter.line_segment(ends, Stroke::new(1.5, colour::ACCENT));
        for end in ends {
            painter.circle(end, 3.5, colour::ACCENT, Stroke::new(1.5, colour::APP));
        }
    }
}
