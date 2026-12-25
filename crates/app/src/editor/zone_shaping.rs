//! Editing a freeform zone's shape in the view, once it's
//! drawn, while its entity is picked alone and the game is stopped:
//! - **a point:** a click picks it, a drag moves it at once; `Delete`
//!   takes the picked one away (never below three);
//! - **an edge:** a click adds a point there (a drag adds one and moves it);
//! - **inside the shape:** a click picks the whole shape, shown with a box
//!   round it and a handle at each corner; a drag moves the shape, a
//!   corner's handle scales it, and `Delete` takes the shape away, leaving
//!   the zone with none, to draw a new one (`zone_points.rs`).
//!
//! Another entity standing inside the shape is still picked by a click on
//! it. `Esc` picks nothing in the shape. Each change is one undo step. A move
//! that would make the outline cross itself isn't made: the last good
//! shape stays while dragging. Points land on the snapping step while
//! snapping is on. The transform tools' handles keep their drags, and a
//! click anywhere else picks as ever.

use super::Editor;
use super::selection::Quad;
use super::viewport::View;
use crate::ui::theme::colour;
use eframe::egui;
use game::world::{EntityId, Transform};
use game::zones::{Placed, ZoneShape, bounds, outline_problem};

/// How near the pointer must be to a point, in screen points, to take it.
pub(super) const POINT_REACH: f32 = 7.0;

/// How near the pointer must be to an edge, in screen points, to add a
/// point to it.
pub(super) const EDGE_REACH: f32 = 6.0;

/// How near the pointer must be to a corner's handle, in screen points.
pub(super) const HANDLE_REACH: f32 = 7.0;

/// The least share a scale may shrink a shape to, each way, so it never
/// turns inside out.
const LEAST_SCALE: f32 = 0.05;

/// How an undo step is named, given the entity's name.
type StepName = fn(&str) -> String;

/// What's picked in a zone's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Picked {
    #[default]
    Nothing,
    /// One point, by its place in the outline.
    Point(usize),
    /// The whole shape.
    Whole,
}

/// A drag going on in a zone's shape, with its points as the drag began.
#[derive(Debug, Clone, PartialEq)]
enum ShapeDrag {
    /// A point moving; `added` when the drag added it to an edge.
    Point {
        index: usize,
        added: bool,
        before: Vec<[f32; 2]>,
    },
    /// The whole shape moving, from where the drag began, from its entity.
    Whole {
        from: [f32; 2],
        before: Vec<[f32; 2]>,
    },
    /// The whole shape scaling: a corner of the box round it dragged, the
    /// opposite corner staying, both from its entity.
    Scale {
        corner: [f32; 2],
        opposite: [f32; 2],
        before: Vec<[f32; 2]>,
    },
}

/// What editing a zone's shape remembers between frames.
#[derive(Debug, Default)]
pub(super) struct Shaping {
    zone: Option<EntityId>,
    pub(super) picked: Picked,
    drag: Option<ShapeDrag>,
}

impl Shaping {
    /// Lets go of a drag going on: an undo or redo in the middle of one
    /// isn't written over as it goes on.
    pub(super) fn let_go(&mut self) {
        self.drag = None;
    }
}

impl Editor {
    /// The zone whose shape can be edited: the one entity picked, while
    /// stopped, if its zone is Freeform with a shape.
    fn zone_to_shape(&self) -> Option<EntityId> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let zone = self.world.get(*id)?.zone.as_ref()?;
        matches!(&zone.shape, ZoneShape::Freeform { points } if !points.is_empty()).then_some(*id)
    }

    /// The zone being edited, its entity's place and its points, from its
    /// entity; forgetting what was picked in one no longer edited.
    fn shaped(&mut self) -> Option<(EntityId, Transform, Vec<[f32; 2]>)> {
        let id = self.zone_to_shape();
        if self.shaping.zone != id {
            self.shaping = Shaping {
                zone: id,
                ..Shaping::default()
            };
        }
        let id = id?;
        let placed = self.world.world_transform(id)?;
        let points = match &self.world.get(id)?.zone.as_ref()?.shape {
            ZoneShape::Freeform { points } => points.clone(),
            _ => return None,
        };
        Some((id, placed, points))
    }

    /// Sets the edited zone's points.
    fn set_points(&mut self, id: EntityId, points: Vec<[f32; 2]>) {
        if let Some(zone) = self.world.get_mut(id).and_then(|e| e.zone.as_mut()) {
            zone.shape = ZoneShape::Freeform { points };
        }
    }

    /// Keeps a change to the edited zone's shape as an undo step named
    /// `what` of its entity's zone ("Move a point of", "Scale").
    fn keep_shape(&mut self, id: EntityId, step: impl FnOnce(&str) -> String) {
        let name = self
            .world
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let step = step(&name);
        self.commit(&step);
        self.message = Some(step);
    }

    /// Takes the view's clicks and drags on the edited zone's shape: its
    /// points, edges, inside and, with the whole shape picked, its corners'
    /// handles. Whether it took them, so they don't pick or move things
    /// too.
    pub(super) fn shape_zone_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
    ) -> bool {
        let Some((id, placed, points)) = self.shaped() else {
            return false;
        };
        let step = self.snapping.step(self.pixels.per_unit);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let local_at = |at: egui::Pos2| placed.into_local(snapped(view.world_at(at), step));
        if let Some(drag) = self.shaping.drag.clone() {
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(now) = pointer
            {
                let to = local_at(now);
                let candidate = match &drag {
                    ShapeDrag::Point { index, before, .. } => {
                        let mut moved = before.clone();
                        moved[*index] = to;
                        moved
                    }
                    ShapeDrag::Whole { from, before } => {
                        let by = [to[0] - from[0], to[1] - from[1]];
                        before
                            .iter()
                            .map(|p| [p[0] + by[0], p[1] + by[1]])
                            .collect()
                    }
                    ShapeDrag::Scale {
                        corner,
                        opposite,
                        before,
                    } => scaled(before, *corner, *opposite, to),
                };
                if outline_problem(&candidate).is_none() {
                    self.set_points(id, candidate);
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.shaping.drag = None;
                let (before, step): (&Vec<[f32; 2]>, StepName) = match &drag {
                    ShapeDrag::Point {
                        added: true,
                        before,
                        ..
                    } => (before, |n| format!("Add a point to {n}'s zone")),
                    ShapeDrag::Point { before, .. } => {
                        (before, |n| format!("Move a point of {n}'s zone"))
                    }
                    ShapeDrag::Whole { before, .. } => {
                        (before, |n| format!("Move {n}'s zone's shape"))
                    }
                    ShapeDrag::Scale { before, .. } => {
                        (before, |n| format!("Scale {n}'s zone's shape"))
                    }
                };
                let now = self.shaped().map(|(_, _, p)| p);
                if now.as_ref() != Some(before) {
                    self.keep_shape(id, step);
                }
            }
            return true;
        }
        let started = response.drag_started_by(egui::PointerButton::Primary);
        let at = if started {
            ui.input(|i| i.pointer.press_origin())
        } else if response.clicked_by(egui::PointerButton::Primary) {
            response.interact_pointer_pos()
        } else {
            None
        };
        let Some(at) = at.filter(|at| view.picture.contains(*at)) else {
            return false;
        };
        if started && self.on_handle(view, shapes, at) {
            return false;
        }
        let screen: Vec<egui::Pos2> = points
            .iter()
            .map(|p| view.screen_of(placed.then(&Transform::at(*p)).position))
            .collect();
        // A corner's handle, with the whole shape picked.
        if started
            && self.shaping.picked == Picked::Whole
            && let Some((corner, opposite)) = corners(&points).into_iter().find(|(c, _)| {
                view.screen_of(placed.then(&Transform::at(*c)).position)
                    .distance(at)
                    <= HANDLE_REACH
            })
        {
            self.shaping.drag = Some(ShapeDrag::Scale {
                corner,
                opposite,
                before: points,
            });
            return true;
        }
        if let Some(index) = nearest_point(&screen, at, POINT_REACH) {
            self.shaping.picked = Picked::Point(index);
            if started {
                self.shaping.drag = Some(ShapeDrag::Point {
                    index,
                    added: false,
                    before: points,
                });
            }
            return true;
        }
        if let Some(edge) = nearest_edge(&screen, at, EDGE_REACH) {
            let mut added = points.clone();
            added.insert(edge + 1, local_at(at));
            if outline_problem(&added).is_some() {
                self.message = Some("Can't add a point there: the shape would cross itself".into());
                return true;
            }
            self.shaping.picked = Picked::Point(edge + 1);
            if started {
                self.set_points(id, added);
                self.shaping.drag = Some(ShapeDrag::Point {
                    index: edge + 1,
                    added: true,
                    before: points,
                });
            } else {
                self.set_points(id, added);
                self.keep_shape(id, |n| format!("Add a point to {n}'s zone"));
            }
            return true;
        }
        let outline: Vec<[f32; 2]> = points
            .iter()
            .map(|p| placed.then(&Transform::at(*p)).position)
            .collect();
        // Inside, unless another entity is under the pointer: a click there
        // picks it, as ever.
        let other = super::selection::pick(shapes, view.world_at(at)).is_some_and(|hit| hit != id);
        if !other && Placed::Outline(outline).contains(view.world_at(at)) {
            self.shaping.picked = Picked::Whole;
            if started {
                self.shaping.drag = Some(ShapeDrag::Whole {
                    from: local_at(at),
                    before: points,
                });
            }
            return true;
        }
        self.shaping.picked = Picked::Nothing;
        false
    }

    /// The keys while a zone's shape is edited with something in it
    /// picked: `Delete` takes the picked point away (never below three),
    /// or the whole shape, leaving the zone to draw a new one; `Esc` picks
    /// nothing in it. Whether one was used.
    pub(super) fn shape_keys(&mut self, input: &egui::InputState) -> bool {
        if self.shaping.picked == Picked::Nothing || !input.modifiers.is_none() {
            return false;
        }
        let Some((id, _, points)) = self.shaped() else {
            return false;
        };
        if input.key_pressed(egui::Key::Escape) {
            self.shaping.picked = Picked::Nothing;
            return true;
        }
        if !input.key_pressed(egui::Key::Delete) {
            return false;
        }
        match self.shaping.picked {
            Picked::Point(index) => match without_point(&points, index) {
                Ok(fewer) => {
                    self.set_points(id, fewer);
                    self.shaping.picked = Picked::Nothing;
                    self.keep_shape(id, |n| format!("Delete a point of {n}'s zone"));
                }
                Err(why) => self.message = Some(why),
            },
            Picked::Whole => {
                self.set_points(id, Vec::new());
                self.shaping.picked = Picked::Nothing;
                self.keep_shape(id, |n| format!("Delete {n}'s zone's shape"));
            }
            Picked::Nothing => {}
        }
        true
    }

    /// The edited zone's points over its outline: each a ring, the picked
    /// one filled; a hollow point on an edge where a click would add one;
    /// and, with the whole shape picked, the box round it with a handle at
    /// each corner.
    pub(super) fn zone_shaping(&self, ui: &egui::Ui, view: &View) {
        let Some(id) = self.zone_to_shape() else {
            return;
        };
        if self.shaping.zone != Some(id) {
            return;
        }
        let (Some(placed), Some(zone)) = (
            self.world.world_transform(id),
            self.world.get(id).and_then(|e| e.zone.as_ref()),
        ) else {
            return;
        };
        let ZoneShape::Freeform { points } = &zone.shape else {
            return;
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        let on_screen = |p: [f32; 2]| view.screen_of(placed.then(&Transform::at(p)).position);
        let screen: Vec<egui::Pos2> = points.iter().map(|p| on_screen(*p)).collect();
        let ring = egui::Stroke::new(1.5, colour::ZONE);
        for (n, at) in screen.iter().enumerate() {
            if self.shaping.picked == Picked::Point(n) {
                painter.circle(
                    *at,
                    5.0,
                    colour::ZONE,
                    egui::Stroke::new(1.5, colour::TEXT_EMPHASIS),
                );
            } else {
                painter.circle(*at, 3.5, colour::VIEWPORT, ring);
            }
        }
        let pointer = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| view.picture.contains(*p));
        if self.shaping.drag.is_none()
            && let Some(at) = pointer
            && nearest_point(&screen, at, POINT_REACH).is_none()
            && let Some(edge) = nearest_edge(&screen, at, EDGE_REACH)
        {
            let (a, b) = (screen[edge], screen[(edge + 1) % screen.len()]);
            let ghost = a + (b - a) * along(a, b, at);
            painter.circle_stroke(ghost, 3.5, egui::Stroke::new(1.0, colour::ZONE));
        }
        if self.shaping.picked == Picked::Whole
            && let Some([[x0, y0], [x1, y1]]) = bounds(points)
        {
            let box_corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]].map(on_screen);
            painter.extend(egui::Shape::dashed_line(
                &box_corners,
                egui::Stroke::new(1.0, colour::ACCENT),
                4.0,
                3.0,
            ));
            for at in &box_corners[..4] {
                let handle = egui::Rect::from_center_size(*at, egui::vec2(7.0, 7.0));
                painter.rect(
                    handle,
                    1.0,
                    colour::TEXT_EMPHASIS,
                    egui::Stroke::new(1.0, colour::ACCENT),
                    egui::StrokeKind::Middle,
                );
            }
        }
    }
}

/// `at` on the snapping `step` of the world, while snapping is on.
fn snapped(at: [f32; 2], step: Option<f32>) -> [f32; 2] {
    match step.filter(|s| *s > 0.0) {
        Some(step) => at.map(|v| (v / step).round() * step),
        None => at,
    }
}

/// The point of `screen` nearest `at`, within `reach`, by its place.
pub(super) fn nearest_point(screen: &[egui::Pos2], at: egui::Pos2, reach: f32) -> Option<usize> {
    screen
        .iter()
        .enumerate()
        .map(|(n, p)| (n, p.distance(at)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, _)| n)
}

/// How far along the edge from `a` to `b` the point nearest `at` is, from
/// 0 at `a` to 1 at `b`.
fn along(a: egui::Pos2, b: egui::Pos2, at: egui::Pos2) -> f32 {
    let d = b - a;
    let length = d.length_sq();
    if length <= f32::EPSILON {
        0.0
    } else {
        ((at - a).dot(d) / length).clamp(0.0, 1.0)
    }
}

/// The edge of the closed outline `screen` nearest `at`, within `reach`, by
/// the place of the point it starts at.
pub(super) fn nearest_edge(screen: &[egui::Pos2], at: egui::Pos2, reach: f32) -> Option<usize> {
    let n = screen.len();
    if n < 2 {
        return None;
    }
    (0..n)
        .map(|i| {
            let (a, b) = (screen[i], screen[(i + 1) % n]);
            (i, (a + (b - a) * along(a, b, at)).distance(at))
        })
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The corners of the box round `points`, each with the corner opposite.
pub(super) fn corners(points: &[[f32; 2]]) -> Vec<([f32; 2], [f32; 2])> {
    let Some([[x0, y0], [x1, y1]]) = bounds(points) else {
        return Vec::new();
    };
    vec![
        ([x0, y0], [x1, y1]),
        ([x1, y0], [x0, y1]),
        ([x1, y1], [x0, y0]),
        ([x0, y1], [x1, y0]),
    ]
}

/// `points` scaled as their box's `corner` is dragged to `to`, `opposite`
/// staying where it is: each way by how far the corner went from it,
/// never below [`LEAST_SCALE`] (a box with no width or height one way
/// isn't scaled that way).
pub(super) fn scaled(
    points: &[[f32; 2]],
    corner: [f32; 2],
    opposite: [f32; 2],
    to: [f32; 2],
) -> Vec<[f32; 2]> {
    let share = |axis: usize| {
        let was = corner[axis] - opposite[axis];
        if was.abs() <= f32::EPSILON {
            1.0
        } else {
            ((to[axis] - opposite[axis]) / was).max(LEAST_SCALE)
        }
    };
    let s = [share(0), share(1)];
    points
        .iter()
        .map(|p| {
            [
                opposite[0] + (p[0] - opposite[0]) * s[0],
                opposite[1] + (p[1] - opposite[1]) * s[1],
            ]
        })
        .collect()
}

/// `points` without the one at `index`, or why it can't go: a shape keeps
/// at least three, and must not cross itself without it.
pub(super) fn without_point(points: &[[f32; 2]], index: usize) -> Result<Vec<[f32; 2]>, String> {
    if points.len() <= 3 {
        return Err(
            "A shape keeps at least 3 points: pick inside it and press Delete to take the whole shape away"
                .to_string(),
        );
    }
    let mut fewer = points.to_vec();
    if index < fewer.len() {
        fewer.remove(index);
    }
    match outline_problem(&fewer) {
        Some(problem) => Err(format!("Can't delete that point: {problem}")),
        None => Ok(fewer),
    }
}

#[cfg(test)]
#[path = "zone_shaping_tests.rs"]
mod tests;
