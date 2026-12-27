//! Looking back at the last ten seconds of play, while the game is paused: a
//! bar over the view's tools with a slider through them, a tick back and on,
//! how much the physics was doing, and letting the physics alone go on from
//! there. The game itself doesn't go back: Back to now, Play or Step carries
//! it on from where it was paused.

use super::Editor;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, CornerRadius, Rect, vec2};
use game::recorder::Recorder;
use game::world::World;

/// How much of a game is kept, in seconds.
const KEPT: u32 = 10;
/// The bar's width, where there's room.
const BAR_W: f32 = 620.0;

/// The seconds kept, and the past being looked at.
#[derive(Debug)]
pub(super) struct LookingBack {
    recorder: Recorder,
    past: Option<Past>,
}

impl Default for LookingBack {
    fn default() -> Self {
        Self {
            recorder: Recorder::new(KEPT, 60),
            past: None,
        }
    }
}

/// A past tick shown in place of now.
#[derive(Debug)]
struct Past {
    tick: u64,
    /// The game as it is, waiting.
    now: World,
    now_clock: game::Clock,
    /// The physics goes on by itself from there: for this many ticks so far.
    alone: Option<u32>,
}

/// What a click on the bar asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asked {
    Tick(u64),
    Alone,
    Now,
}

impl Editor {
    /// Starts keeping a game's last seconds.
    pub(super) fn keep_seconds(&mut self) {
        self.looking_back = LookingBack {
            recorder: Recorder::new(KEPT, self.ticks_per_second),
            past: None,
        };
    }

    /// Notes the tick just run.
    pub(super) fn note_second(&mut self, tick: u64) {
        self.looking_back.recorder.note(&mut self.world, tick);
    }

    /// Whether a past tick is shown.
    pub(super) fn looks_back(&self) -> bool {
        self.looking_back.past.is_some()
    }

    /// Back to the game as it is, if a past tick was shown.
    pub(super) fn back_to_now(&mut self) {
        if let Some(past) = self.looking_back.past.take() {
            self.world = past.now;
            self.clock = past.now_clock;
            self.selection.keep_in(&self.world);
        }
    }

    /// Shows the world as it was after the tick `tick`.
    fn look_at(&mut self, tick: u64) {
        let kept = self.looking_back.recorder.kept();
        let Some((first, last)) = kept else {
            return;
        };
        let tick = tick.clamp(first, last);
        let past = self.looking_back.past.take();
        // Made again from the one shown, when that's before it.
        let shown = std::mem::take(&mut self.world);
        let (now, now_clock, from) = match past {
            Some(past) if past.alone.is_none() => {
                (past.now, past.now_clock, Some((past.tick, shown)))
            }
            Some(past) => (past.now, past.now_clock, None),
            None => (shown, self.clock.clone(), None),
        };
        match self.looking_back.recorder.at(tick, from) {
            Some(world) => {
                self.world = world;
                self.clock = now_clock.at(tick);
                self.looking_back.past = Some(Past {
                    tick,
                    now,
                    now_clock,
                    alone: None,
                });
                self.selection.keep_in(&self.world);
            }
            None => {
                self.world = now;
                self.clock = now_clock;
            }
        }
    }

    /// Lets the physics go on by itself from the past tick shown, a tick for
    /// each drawing.
    fn go_on_alone(&mut self) {
        let seconds = 1.0 / self.ticks_per_second.max(1) as f32;
        let (per_unit, time) = (self.pixels.per_unit, self.clock.time());
        let Some(past) = &mut self.looking_back.past else {
            return;
        };
        if let Some(ran) = &mut past.alone {
            *ran += 1;
            let files = &self.skeleton_files;
            let of = |file: &str| files.get(file)?.0.as_ref();
            self.world.step_alone(&of, time, seconds, per_unit);
        }
    }

    /// The bar, over the view's `area` with its bottom at `above`, while the
    /// game is paused and there's something to look back at.
    pub(super) fn looking_back_bar(&mut self, ui: &mut egui::Ui, area: Rect, above: f32) {
        if !self.running() || !self.clock.paused || self.stops.now.is_some() {
            return;
        }
        let Some((first, last)) = self.looking_back.recorder.kept() else {
            return;
        };
        if first == last {
            return;
        }
        let past = self.looking_back.past.as_ref();
        let (tick, alone) = past.map_or((last, None), |p| (p.tick, p.alone));
        let second = f64::from(self.ticks_per_second.max(1));
        let width = BAR_W.min(area.width() - 4.0 * size::GAP);
        let height = 2.0 * size::FIELD_H + 3.0 * size::GAP;
        let bar = Rect::from_min_size(
            egui::pos2(area.center().x - width / 2.0, above - size::GAP - height),
            vec2(width, height),
        );
        let round = CornerRadius::same(size::radius::CARD);
        ui.painter().rect_filled(bar, round, colour::PANEL);
        let edge = egui::Stroke::new(1.0, colour::LINE);
        ui.painter()
            .rect_stroke(bar, round, edge, egui::StrokeKind::Inside);
        // Presses on it are its own, not the view's under it.
        ui.interact(
            bar,
            ui.id().with("looking back"),
            egui::Sense::click_and_drag(),
        );
        let mut asked = None;
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink(size::GAP))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inside.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
        inside.horizontal(|ui| {
            if fields::icon_button(ui, Icon::StepBack, "A tick back").clicked() {
                asked = Some(Asked::Tick(tick.saturating_sub(1)));
            }
            if fields::icon_button(ui, Icon::Step, "A tick on").clicked() {
                asked = Some(Asked::Tick(tick + 1));
            }
            let ago = (last - tick) as f64 / second;
            let words = match (past.is_some(), alone) {
                (false, _) => "Now".to_string(),
                (_, Some(ran)) => {
                    format!("{ago:.2} s ago, and {:.2} s on", f64::from(ran) / second)
                }
                _ => format!("{ago:.2} s ago"),
            };
            let label = ui.allocate_ui_with_layout(
                vec2(size::FIELD_LABEL_W * 1.6, size::FIELD_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| widgets::label(ui, &words, text::row(), colour::TEXT_EMPHASIS),
            );
            label.response.on_hover_text(
                "The last ten seconds are kept while the game plays. Only what's seen goes back, not the game.",
            );
            let mut at = tick as f64;
            fields::slider(ui, "Looking back", &mut at, first as f64, last as f64);
            if at.round() as u64 != tick {
                asked = Some(Asked::Tick(at.round() as u64));
            }
        });
        inside.horizontal(|ui| {
            if past.is_some() {
                if widgets::plain(ui, "Back to now").clicked() {
                    asked = Some(Asked::Now);
                }
                let words = if alone.is_some() {
                    "Hold the physics"
                } else {
                    "Let the physics go on"
                };
                if widgets::plain(ui, words)
                    .on_hover_text("From here, by itself: game code doesn't run")
                    .clicked()
                {
                    asked = Some(Asked::Alone);
                }
            }
            let counts = self.world.body_counts();
            widgets::label(
                ui,
                &format!(
                    "{} bodies · {} awake · {} near each other",
                    counts.bodies, counts.awake, counts.near
                ),
                text::small(),
                colour::TEXT_META,
            );
        });
        match asked {
            Some(Asked::Tick(tick)) => self.look_at(tick),
            Some(Asked::Now) => self.back_to_now(),
            Some(Asked::Alone) => {
                // Held again, it's looked at as it was.
                if alone.is_some() {
                    self.look_at(tick);
                } else if let Some(past) = &mut self.looking_back.past {
                    past.alone = Some(0);
                }
            }
            None => {}
        }
        if self
            .looking_back
            .past
            .as_ref()
            .is_some_and(|p| p.alone.is_some())
        {
            self.go_on_alone();
            ui.ctx().request_repaint();
        }
    }
}

/// How long bodies are let fall as they settle, in seconds.
const SETTLES_IN: u32 = 20;

/// Whether `id` falls, in 2D or 3D.
fn falls(world: &World, id: game::world::EntityId) -> bool {
    use game::body::Moves;
    let entity = world.get(id);
    let flat = entity.and_then(|e| e.body.as_deref());
    let solid = entity.and_then(|e| e.in3d.as_deref()?.body.as_ref());
    flat.is_some_and(|b| b.on && b.moves == Moves::Falls)
        || solid.is_some_and(|b| !b.off && b.moves == Moves::Falls)
}

/// Whether `id` has come to rest.
fn rests(world: &World, id: game::world::EntityId) -> bool {
    let entity = world.get(id);
    let flat = entity.and_then(|e| e.body.as_deref());
    let solid = entity.and_then(|e| e.in3d.as_deref()?.body.as_ref());
    flat.is_none_or(|b| b.asleep) && solid.is_none_or(|b| b.going.is_some_and(|g| g.asleep))
}

/// Holds `id` where it is, or lets it fall.
fn hold(world: &mut World, id: game::world::EntityId, held: bool) {
    let Some(entity) = world.get_mut(id) else {
        return;
    };
    if let Some(body) = &mut entity.body {
        body.frozen = held;
    }
    let solid = entity.in3d.as_deref_mut().and_then(|is| is.body.as_mut());
    if let Some(body) = solid {
        body.going.get_or_insert_default().frozen = held;
    }
}

/// Puts `id` in the 3D level `world` where it is in `tried`: whether that's
/// further than something at rest settles.
fn put_as_in(world: &mut World, tried: &World, id: game::world::EntityId) -> bool {
    let Some((was, now)) = world.place3(id).zip(tried.place3(id)) else {
        return false;
    };
    let off = game::in3d::along(now.at, was.at, -1.0);
    let turned = (0..3).any(|n| game::in3d::dot(now.turn.0[n], was.turn.0[n]) < 0.999_99);
    let moved = game::in3d::length(off) > 0.005 || turned;
    if moved {
        world.put3(id, &now);
    }
    moved
}

/// Whether `now` is further from `was` than something at rest settles.
fn moved_far(was: &game::world::Transform, now: &game::world::Transform) -> bool {
    let by = [0, 1].map(|n| now.position[n] - was.position[n]);
    by[0].hypot(by[1]) > 0.005 || (now.rotation - was.rotation).abs() > 0.005
}

/// Lets the bodies `ids` of `world`, and those below them (all there are if
/// none is given), fall, tumble and come to rest, everything else as it is, and leaves them so: how many went
/// somewhere, and whether all came to rest.
pub(super) fn settle(
    world: &mut World,
    ids: &[game::world::EntityId],
    per_unit: f32,
) -> (usize, bool) {
    let mut tried = world.clone();
    let all: Vec<_> = world
        .iter()
        .map(|(id, _)| id)
        .filter(|id| falls(world, *id))
        .collect();
    // A cart settles with its wheels, and a bridge with its planks.
    let below = |id: &game::world::EntityId| {
        let mut at = Some(*id);
        while let Some(here) = at.filter(|here| !ids.contains(here)) {
            at = world.get(here).and_then(|e| e.parent());
        }
        at.is_some()
    };
    let mut picked: Vec<_> = all.iter().copied().filter(below).collect();
    if picked.is_empty() {
        picked.clone_from(&all);
    }
    for id in &all {
        hold(&mut tried, *id, !picked.contains(id));
    }
    let tick = 1.0 / 60.0;
    let mut rested = false;
    for _ in 0..SETTLES_IN * 60 {
        tried.step_bodies(tick, per_unit);
        rested = picked.iter().all(|id| rests(&tried, *id));
        if rested {
            break;
        }
    }
    let mut moved = 0;
    for id in &picked {
        if world.in3d(*id).is_some() {
            moved += usize::from(put_as_in(world, &tried, *id));
            continue;
        }
        if let (Some(now), Some(was)) = (tried.local(*id), world.local(*id))
            && moved_far(&was, &now)
            && let Some(place) = world.place_mut(*id)
        {
            *place = now;
            moved += 1;
        }
    }
    (moved, rested)
}

impl Editor {
    /// Lets what's picked (every body, if none of it is one) settle where it
    /// falls, as one undo step.
    pub(super) fn settle_bodies(&mut self) {
        if self.running() {
            return;
        }
        let ids = self.selection.ids().to_vec();
        self.world.set_gravity(self.rules.gravity);
        let materials = game::materials::Materials::new(self.project_materials());
        self.world.set_materials(materials);
        let (moved, rested) = settle(&mut self.world, &ids, self.pixels.per_unit);
        let said = match moved {
            0 => "Every body lies still as it is".to_string(),
            1 => "Settled 1 body".to_string(),
            n => format!("Settled {n} bodies"),
        };
        if moved > 0 {
            self.commit(&said);
        }
        self.message = Some(if rested {
            said
        } else {
            format!(
                "{said}, though some still move after {SETTLES_IN} seconds: is there ground under them?"
            )
        });
    }

    /// Who meets whom in the open level, on Project settings › Layers: each
    /// set of layers things there are on, and which others those block.
    pub(super) fn who_meets_whom(&self, ui: &mut egui::Ui, names: &[String]) {
        let groups = groups_of(&self.world);
        if groups.is_empty() {
            return;
        }
        fields::card(ui, "Who meets whom in this level", |ui| {
            for (n, group) in groups.iter().enumerate() {
                let words = super::viewport::layer_words(group.layers, names);
                widgets::label(
                    ui,
                    &format!("{words}: {}", group.said()),
                    text::row(),
                    colour::TEXT_EMPHASIS,
                );
                let meets: Vec<String> = groups
                    .iter()
                    .enumerate()
                    .filter(|(m, other)| {
                        other.layers & group.layers != 0 && (*m != n || other.names.len() > 1)
                    })
                    .map(|(_, other)| other.said())
                    .collect();
                let said = if meets.is_empty() {
                    "Meets nothing here".to_string()
                } else {
                    format!("Meets {}", meets.join(" · "))
                };
                widgets::sentence(ui, &said);
            }
        });
    }
}

/// Things in a level on just the same layers.
#[derive(Debug, PartialEq)]
struct Group {
    layers: u16,
    names: Vec<String>,
}

impl Group {
    /// Its first names, and how many more.
    fn said(&self) -> String {
        let mut shown: Vec<&str> = Vec::new();
        for name in &self.names {
            if !shown.contains(&name.as_str()) && shown.len() < 3 {
                shown.push(name);
            }
        }
        let rest = self.names.len() - shown.len().min(self.names.len());
        match rest {
            0 => shown.join(", "),
            n => format!("{} and {n} more", shown.join(", ")),
        }
    }
}

/// Everything in `world` with a collider, by the layers it's on.
fn groups_of(world: &World) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (_, entity) in world.iter() {
        let Some(collider) = entity.collider.as_ref().filter(|c| c.on) else {
            continue;
        };
        let name = entity.name.clone();
        match groups.iter_mut().find(|g| g.layers == collider.layers) {
            Some(group) => group.names.push(name),
            None => groups.push(Group {
                layers: collider.layers,
                names: vec![name],
            }),
        }
    }
    groups.sort_by_key(|g| g.layers);
    groups
}

#[cfg(test)]
#[path = "looking_back_tests.rs"]
mod tests;
