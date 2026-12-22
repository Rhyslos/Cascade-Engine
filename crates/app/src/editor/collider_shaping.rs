//! Shaping a collider in the view, while its entity is picked alone and
//! the game is stopped, instead of typing its numbers on the Collider card:
//! - **a line (hills and slopes):** each point has a round handle; a drag
//!   moves it, a click picks it, and `Delete` takes the picked one away
//!   (never below two). A small + between two points adds one there, a
//!   drag moving it on.
//! - **a box:** a square handle in the middle of each edge; a drag moves
//!   that edge, the opposite one staying, changing the box's size and
//!   offset together.
//!
//! Each change is one undo step. Points and edges land on the snapping step
//! while snapping is on. The transform tools' handles keep their drags, and
//! a press anywhere else picks and moves as ever.

use super::Editor;
use super::selection::Quad;
use super::viewport::View;
use crate::ui::theme::colour;
use eframe::egui;
use game::colliders::{BIGGEST, MOST_POINTS, Shape, box_area};
use game::world::{EntityId, Transform};

/// How near the pointer must be to a handle, in screen points, to take it.
pub(super) const HANDLE_REACH: f32 = 7.0;

/// A drag going on, with the collider's shape as it began.
#[derive(Debug, Clone, PartialEq)]
enum ColliderDrag {
    /// A line's point moving; `added` when the drag added it.
    Point {
        index: usize,
        added: bool,
        before: Vec<[f32; 2]>,
    },
    /// One of a box's edges moving.
    Edge {
        edge: Edge,
        before: ([f32; 2], [f32; 2]),
    },
}

/// One of a box's four edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Left,
    Right,
    Bottom,
    Top,
}

/// What shaping a collider remembers between frames.
#[derive(Debug, Default)]
pub(super) struct ColliderShaping {
    entity: Option<EntityId>,
    /// The line's point picked, by its place, for `Delete`.
    picked: Option<usize>,
    drag: Option<ColliderDrag>,
}

impl ColliderShaping {
    /// Lets go of a drag going on: an undo or redo in the middle of one
    /// isn't written over as it goes on.
    pub(super) fn let_go(&mut self) {
        self.drag = None;
    }
}

impl Editor {
    /// The entity whose collider can be shaped in the view: the one picked,
    /// while stopped, if its collider is a line or a box (and its zone isn't
    /// being shaped instead).
    fn collider_to_shape(&self) -> Option<EntityId> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let entity = self.world.get(*id)?;
        if entity.in_copy {
            return None;
        }
        let freeform_zone = entity.zone.as_ref().is_some_and(
            |z| matches!(&z.shape, game::zones::ZoneShape::Freeform { points } if !points.is_empty()),
        );
        if freeform_zone {
            return None;
        }
        matches!(
            entity.collider.as_ref()?.shape,
            Shape::Line { .. } | Shape::Box { .. }
        )
        .then_some(*id)
    }

    /// The collider being shaped, its entity's place and its shape,
    /// forgetting what was picked on one no longer shaped.
    fn collider_shaped(&mut self) -> Option<(EntityId, Transform, Shape)> {
        let id = self.collider_to_shape();
        if self.collider_shaping.entity != id {
            self.collider_shaping = ColliderShaping {
                entity: id,
                ..ColliderShaping::default()
            };
        }
        let id = id?;
        let placed = self.world.world_transform(id)?;
        let shape = self.world.get(id)?.collider.as_ref()?.shape.clone();
        Some((id, placed, shape))
    }

    /// Sets the shaped collider's shape.
    fn set_collider_shape(&mut self, id: EntityId, shape: Shape) {
        if let Some(collider) = self.world.get_mut(id).and_then(|e| e.collider.as_mut()) {
            collider.shape = shape;
        }
    }

    /// Keeps a change to the collider as an undo step named by `step` from
    /// its entity's name.
    fn keep_collider(&mut self, id: EntityId, step: impl FnOnce(&str) -> String) {
        let name = self
            .world
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let step = step(&name);
        self.commit(&step);
        self.message = Some(step);
    }

    /// Takes the view's presses and drags on the shaped collider's handles.
    /// Whether it took them, so they don't pick or move things too.
    pub(super) fn shape_collider_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
    ) -> bool {
        let Some((id, placed, shape)) = self.collider_shaped() else {
            return false;
        };
        let step = self.snapping.step(self.pixels.per_unit);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let world_at = |at: egui::Pos2| snapped(view.world_at(at), step);
        if let Some(drag) = self.collider_shaping.drag.clone() {
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(now) = pointer
            {
                let to = world_at(now);
                let moved = match &drag {
                    ColliderDrag::Point { index, before, .. } => {
                        let mut points = before.clone();
                        points[*index] = placed.into_local(to);
                        Shape::Line { points }
                    }
                    ColliderDrag::Edge { edge, before } => {
                        let (size, offset) = edge_moved(&placed, *before, *edge, to);
                        Shape::Box { size, offset }
                    }
                };
                self.set_collider_shape(id, moved);
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.collider_shaping.drag = None;
                let now = self.collider_shaped().map(|(_, _, s)| s);
                let (changed, step): (bool, fn(&str) -> String) = match &drag {
                    ColliderDrag::Point { added: true, .. } => {
                        (true, |n| format!("Add a point to {n}'s collider"))
                    }
                    ColliderDrag::Point { before, .. } => (
                        now != Some(Shape::Line {
                            points: before.clone(),
                        }),
                        |n| format!("Move a point of {n}'s collider"),
                    ),
                    ColliderDrag::Edge { before, .. } => (
                        now != Some(Shape::Box {
                            size: before.0,
                            offset: before.1,
                        }),
                        |n| format!("Resize {n}'s collider"),
                    ),
                };
                if changed {
                    self.keep_collider(id, step);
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
        match shape {
            Shape::Line { points } => {
                let screen = line_on_screen(view, &placed, &points);
                if let Some(index) = super::zone_shaping::nearest_point(&screen, at, HANDLE_REACH) {
                    self.collider_shaping.picked = Some(index);
                    if started {
                        self.collider_shaping.drag = Some(ColliderDrag::Point {
                            index,
                            added: false,
                            before: points,
                        });
                    }
                    return true;
                }
                let middles = middles(&screen);
                if let Some(edge) = super::zone_shaping::nearest_point(&middles, at, HANDLE_REACH) {
                    if points.len() >= MOST_POINTS {
                        self.message = Some(format!(
                            "A line has at most {MOST_POINTS} points: delete one to add another"
                        ));
                        return true;
                    }
                    let mut added = points.clone();
                    added.insert(edge + 1, placed.into_local(world_at(middles[edge])));
                    self.set_collider_shape(id, Shape::Line { points: added });
                    self.collider_shaping.picked = Some(edge + 1);
                    if started {
                        self.collider_shaping.drag = Some(ColliderDrag::Point {
                            index: edge + 1,
                            added: true,
                            before: points,
                        });
                    } else {
                        self.keep_collider(id, |n| format!("Add a point to {n}'s collider"));
                    }
                    return true;
                }
                self.collider_shaping.picked = None;
                false
            }
            Shape::Box { size, offset } => {
                let Some(edge) = box_handles(view, &placed, size, offset)
                    .into_iter()
                    .find(|(_, spot)| spot.distance(at) <= HANDLE_REACH)
                    .map(|(edge, _)| edge)
                else {
                    return false;
                };
                if started {
                    self.collider_shaping.drag = Some(ColliderDrag::Edge {
                        edge,
                        before: (size, offset),
                    });
                }
                true
            }
            Shape::Tiles => false,
        }
    }

    /// The keys while a line's point is picked: `Delete` takes it away
    /// (never below two), `Esc` picks none. Whether one was used.
    pub(super) fn collider_keys(&mut self, input: &egui::InputState) -> bool {
        if self.collider_shaping.picked.is_none() || !input.modifiers.is_none() {
            return false;
        }
        let Some((id, _, Shape::Line { points })) = self.collider_shaped() else {
            return false;
        };
        if input.key_pressed(egui::Key::Escape) {
            self.collider_shaping.picked = None;
            return true;
        }
        if !input.key_pressed(egui::Key::Delete) {
            return false;
        }
        let Some(index) = self.collider_shaping.picked else {
            return false;
        };
        if points.len() <= 2 {
            self.message = Some(
                "A line keeps at least 2 points: remove the collider from its card's ⋯ menu instead"
                    .into(),
            );
            return true;
        }
        let mut fewer = points;
        if index < fewer.len() {
            fewer.remove(index);
        }
        self.set_collider_shape(id, Shape::Line { points: fewer });
        self.collider_shaping.picked = None;
        self.keep_collider(id, |n| format!("Delete a point of {n}'s collider"));
        true
    }

    /// The shaped collider's handles over its outline: a ring on each of a
    /// line's points (the picked one filled) and a small + between each
    /// two; a square in the middle of each of a box's edges.
    pub(super) fn collider_handles(&self, ui: &egui::Ui, view: &View) {
        let Some(id) = self.collider_to_shape() else {
            return;
        };
        let (Some(placed), Some(collider)) = (
            self.world.world_transform(id),
            self.world.get(id).and_then(|e| e.collider.as_ref()),
        ) else {
            return;
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        let ring = egui::Stroke::new(1.5, colour::COLLIDER);
        match &collider.shape {
            Shape::Line { points } => {
                let screen = line_on_screen(view, &placed, points);
                for at in middles(&screen) {
                    painter.circle(
                        at,
                        4.0,
                        colour::VIEWPORT,
                        egui::Stroke::new(1.0, colour::COLLIDER),
                    );
                    let plus = 2.0;
                    let thin = egui::Stroke::new(1.0, colour::COLLIDER);
                    painter.line_segment(
                        [at - egui::vec2(plus, 0.0), at + egui::vec2(plus, 0.0)],
                        thin,
                    );
                    painter.line_segment(
                        [at - egui::vec2(0.0, plus), at + egui::vec2(0.0, plus)],
                        thin,
                    );
                }
                for (n, at) in screen.iter().enumerate() {
                    if self.collider_shaping.picked == Some(n)
                        && self.collider_shaping.entity == Some(id)
                    {
                        painter.circle(
                            *at,
                            5.0,
                            colour::COLLIDER,
                            egui::Stroke::new(1.5, colour::TEXT_EMPHASIS),
                        );
                    } else {
                        painter.circle(*at, 4.0, colour::VIEWPORT, ring);
                    }
                }
            }
            Shape::Box { size, offset } => {
                for (_, at) in box_handles(view, &placed, *size, *offset) {
                    let handle = egui::Rect::from_center_size(at, egui::vec2(7.0, 7.0));
                    painter.rect_filled(handle, 1.0, colour::COLLIDER);
                }
            }
            Shape::Tiles => {}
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

/// A line's points on the screen, for its entity standing at `placed`.
fn line_on_screen(view: &View, placed: &Transform, points: &[[f32; 2]]) -> Vec<egui::Pos2> {
    points
        .iter()
        .map(|p| view.screen_of(placed.then(&Transform::at(*p)).position))
        .collect()
}

/// The middle of each piece of an open line, in order.
pub(super) fn middles(screen: &[egui::Pos2]) -> Vec<egui::Pos2> {
    screen
        .windows(2)
        .map(|w| w[0] + (w[1] - w[0]) / 2.0)
        .collect()
}

/// A box's edge handles on the screen: the middle of each edge.
pub(super) fn box_handles(
    view: &View,
    placed: &Transform,
    size: [f32; 2],
    offset: [f32; 2],
) -> Vec<(Edge, egui::Pos2)> {
    let [[x0, y0], [x1, y1]] = box_area(placed, size, offset);
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    vec![
        (Edge::Left, view.screen_of([x0, my])),
        (Edge::Right, view.screen_of([x1, my])),
        (Edge::Bottom, view.screen_of([mx, y0])),
        (Edge::Top, view.screen_of([mx, y1])),
    ]
}

/// A box's size and offset with its `edge` moved to the world point `to`,
/// the opposite edge staying, from `before` (its size and offset), for its
/// entity standing at `placed`. An edge can't cross its opposite one: the
/// box keeps no width or height there instead.
pub(super) fn edge_moved(
    placed: &Transform,
    before: ([f32; 2], [f32; 2]),
    edge: Edge,
    to: [f32; 2],
) -> ([f32; 2], [f32; 2]) {
    let (size, offset) = before;
    let [[mut x0, mut y0], [mut x1, mut y1]] = box_area(placed, size, offset);
    match edge {
        Edge::Left => x0 = to[0].min(x1),
        Edge::Right => x1 = to[0].max(x0),
        Edge::Bottom => y0 = to[1].min(y1),
        Edge::Top => y1 = to[1].max(y0),
    }
    let scale = placed.scale.abs().max(f32::EPSILON);
    let new_size = [
        ((x1 - x0) / scale).clamp(0.0, BIGGEST),
        ((y1 - y0) / scale).clamp(0.0, BIGGEST),
    ];
    let middle = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
    (new_size, placed.into_local(middle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_edge_moves_with_its_opposite_edge_staying() {
        let placed = Transform::at([10.0, 0.0]);
        // A box 2 across and 2 up, its middle 1 up: 9 to 11 across, 0 to 2 up.
        let before = ([2.0, 2.0], [0.0, 1.0]);
        let (size, offset) = edge_moved(&placed, before, Edge::Right, [14.0, 0.5]);
        assert_eq!(size, [5.0, 2.0]);
        assert_eq!(offset, [1.5, 1.0]);
        let (size, offset) = edge_moved(&placed, before, Edge::Top, [0.0, 3.0]);
        assert_eq!(size, [2.0, 3.0]);
        assert_eq!(offset, [0.0, 1.5]);
        // An edge pulled past its opposite one leaves no height, never less.
        let (size, _) = edge_moved(&placed, before, Edge::Bottom, [0.0, 9.0]);
        assert_eq!(size[1], 0.0);
    }

    #[test]
    fn a_box_edge_on_a_bigger_entity_keeps_its_size_at_size_one() {
        let mut placed = Transform::at([0.0, 0.0]);
        placed.scale = 2.0;
        // Drawn 4 across at size 2: -2 to 2.
        let (size, offset) = edge_moved(&placed, ([2.0, 1.0], [0.0, 0.0]), Edge::Left, [-4.0, 0.0]);
        assert_eq!(size, [3.0, 1.0]);
        assert_eq!(offset, [-0.5, 0.0]);
    }

    #[test]
    fn a_line_has_a_plus_between_each_two_points() {
        let screen = [
            egui::pos2(0.0, 0.0),
            egui::pos2(10.0, 0.0),
            egui::pos2(10.0, 20.0),
        ];
        assert_eq!(
            middles(&screen),
            [egui::pos2(5.0, 0.0), egui::pos2(10.0, 10.0)]
        );
        assert!(middles(&screen[..1]).is_empty());
    }
}
