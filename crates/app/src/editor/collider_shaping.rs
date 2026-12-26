//! Shaping a collider in the view, while its entity is picked alone and
//! the game is stopped, instead of typing its numbers on the Collider card:
//! - **a line (hills and slopes):** each point has a round handle; a drag
//!   moves it, a click picks it, and `Delete` takes the picked one away
//!   (never below two). A small + between two points adds one there, a
//!   drag moving it on.
//! - **a freeform shape:** as a line, closed (never below three points), and
//!   each of its holes the same; a hole's third last point takes it away.
//! - **a box or a pill:** a square handle in the middle of each edge; a drag
//!   moves that edge, the opposite one staying, changing its size and
//!   offset together.
//! - **a circle:** a square handle at its right edge, which a drag makes
//!   bigger or smaller.
//!
//! Each change is one undo step. Points and edges land on the snapping step
//! while snapping is on. The transform tools' handles keep their drags, and
//! a press anywhere else picks and moves as ever.

use super::Editor;
use super::selection::Quad;
use super::viewport::View;
use crate::ui::theme::colour;
use eframe::egui;
use game::colliders::{BIGGEST, MOST_POINTS, Shape};
use game::world::{EntityId, Transform};

/// How near the pointer must be to a handle, in screen points, to take it.
pub(super) const HANDLE_REACH: f32 = 7.0;

/// A drag going on, with the collider's shape as it began.
#[derive(Debug, Clone, PartialEq)]
struct ColliderDrag {
    what: Dragged,
    before: Shape,
}

/// What of a collider is dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Dragged {
    /// A line's or a freeform shape's point; `added` when the drag added it.
    Point { index: usize, added: bool },
    /// One of a box's or a pill's edges.
    Edge(Edge),
    /// A circle's edge.
    Radius,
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
    /// while stopped, if its collider isn't its tiles (and its zone isn't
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
        (entity.collider.as_ref()?.shape != Shape::Tiles).then_some(*id)
    }

    /// The collider being shaped: its entity's place, how far it's turned and
    /// its shape, forgetting what was picked on one no longer shaped.
    fn collider_shaped(&mut self) -> Option<(EntityId, Transform, f32, Shape)> {
        let id = self.collider_to_shape();
        if self.collider_shaping.entity != id {
            self.collider_shaping = ColliderShaping {
                entity: id,
                ..ColliderShaping::default()
            };
        }
        let id = id?;
        let placed = self.world.world_transform(id)?;
        let collider = self.world.get(id)?.collider.as_ref()?;
        let turned = turned(collider, &placed);
        Some((id, placed, turned, collider.shape.clone()))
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

    /// Gives `id`'s freeform collider the outline of what's seen of its
    /// picture.
    pub(super) fn trace_collider(&mut self, id: EntityId) {
        let picture = self.look_parts(id).and_then(|p| p.into_iter().next());
        let (Some(picture), Some([w, h])) = (picture, self.look_units(id)) else {
            self.message =
                Some("Its picture can't be read, so there's nothing to trace".to_string());
            return;
        };
        let cell = [picture.width().max(1), picture.height().max(1)];
        let alpha: Vec<u8> = picture.pixels().map(|p| p.0[3]).collect();
        let outline = game::tiles::trace_outline(&alpha, cell);
        // Standing on its entity's place, as its picture does.
        let place = |p: [f32; 2]| {
            [
                (p[0] / cell[0] as f32 - 0.5) * w,
                (1.0 - p[1] / cell[1] as f32) * h,
            ]
        };
        let points = if outline.is_empty() {
            vec![[-w / 2.0, 0.0], [w / 2.0, 0.0], [w / 2.0, h], [-w / 2.0, h]]
        } else {
            outline.into_iter().map(place).collect()
        };
        let count = points.len();
        self.set_collider_shape(
            id,
            Shape::Outline {
                points,
                holes: Vec::new(),
            },
        );
        self.keep_collider(id, |n| format!("Trace {n}'s collider: {count} points"));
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
        let Some((id, placed, turned, shape)) = self.collider_shaped() else {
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
                if let Some(moved) = dragged(&placed, turned, &drag, to) {
                    self.set_collider_shape(id, moved);
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.collider_shaping.drag = None;
                let now = self.collider_shaped().map(|(_, _, _, s)| s);
                let step: fn(&str) -> String = match drag.what {
                    Dragged::Point { added: true, .. } => {
                        |n| format!("Add a point to {n}'s collider")
                    }
                    Dragged::Point { .. } => |n| format!("Move a point of {n}'s collider"),
                    Dragged::Edge(_) | Dragged::Radius => |n| format!("Resize {n}'s collider"),
                };
                if now != Some(drag.before) {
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
        let start = |what: Dragged| ColliderDrag {
            what,
            before: shape.clone(),
        };
        if let Some((points, rings)) = points_of(&shape) {
            let screen = line_on_screen(view, &placed, &points);
            if let Some(index) = super::zone_shaping::nearest_point(&screen, at, HANDLE_REACH) {
                self.collider_shaping.picked = Some(index);
                if started {
                    self.collider_shaping.drag = Some(start(Dragged::Point {
                        index,
                        added: false,
                    }));
                }
                return true;
            }
            let edges = with_room(edges_of(&rings), &screen);
            let middles = middles_of(&screen, &edges);
            if let Some(edge) = super::zone_shaping::nearest_point(&middles, at, HANDLE_REACH) {
                if points.len() >= MOST_POINTS {
                    self.message = Some(format!(
                        "A collider has at most {MOST_POINTS} points: delete one to add another"
                    ));
                    return true;
                }
                let at = placed.into_local(world_at(middles[edge]));
                let edge = edges[edge].0;
                let Some(added) = with_added(&shape, edge, at) else {
                    return true;
                };
                self.set_collider_shape(id, added);
                self.collider_shaping.picked = Some(edge + 1);
                if started {
                    self.collider_shaping.drag = Some(start(Dragged::Point {
                        index: edge + 1,
                        added: true,
                    }));
                } else {
                    self.keep_collider(id, |n| format!("Add a point to {n}'s collider"));
                }
                return true;
            }
            self.collider_shaping.picked = None;
            return false;
        }
        let what = size_handles(view, &placed, turned, &shape)
            .into_iter()
            .find(|(_, spot)| spot.distance(at) <= HANDLE_REACH)
            .map(|(what, _)| what);
        if let Some(what) = what.filter(|_| started) {
            self.collider_shaping.drag = Some(start(what));
        }
        what.is_some()
    }

    /// The keys while a line's point is picked: `Delete` takes it away
    /// (never below two, or three of a freeform shape), `Esc` picks none. Whether one was used.
    pub(super) fn collider_keys(&mut self, input: &egui::InputState) -> bool {
        if self.collider_shaping.picked.is_none() || !input.modifiers.is_none() {
            return false;
        }
        let Some((id, _, _, shape)) = self.collider_shaped() else {
            return false;
        };
        let Some((_, rings)) = points_of(&shape) else {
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
        let Some(fewer) = without(&shape, index) else {
            let (least, what) = match rings.first() {
                Some(Ring { closed: false, .. }) => (2, "line"),
                _ => (3, "shape"),
            };
            self.message = Some(format!(
                "A {what} keeps at least {least} points: remove the collider from its card's ⋯ menu instead"
            ));
            return true;
        };
        self.set_collider_shape(id, fewer);
        self.collider_shaping.picked = None;
        self.keep_collider(id, |n| format!("Delete a point of {n}'s collider"));
        true
    }

    /// The shaped collider's handles over its outline: a ring on each of a
    /// line's or a freeform shape's points (the picked one filled) and a
    /// small + between each two; a square on each edge of the others.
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
        if let Some((points, rings)) = points_of(&collider.shape) {
            let screen = line_on_screen(view, &placed, &points);
            for at in middles_of(&screen, &with_room(edges_of(&rings), &screen)) {
                let thin = egui::Stroke::new(1.0, colour::COLLIDER);
                painter.circle(at, 4.0, colour::VIEWPORT, thin);
                for arm in [egui::vec2(2.0, 0.0), egui::vec2(0.0, 2.0)] {
                    painter.line_segment([at - arm, at + arm], thin);
                }
            }
            for (n, at) in screen.iter().enumerate() {
                let shaping = &self.collider_shaping;
                if shaping.picked == Some(n) && shaping.entity == Some(id) {
                    let ring = egui::Stroke::new(1.5, colour::TEXT_EMPHASIS);
                    painter.circle(*at, 5.0, colour::COLLIDER, ring);
                } else {
                    painter.circle(*at, 4.0, colour::VIEWPORT, ring);
                }
            }
        }
        let turned = turned(collider, &placed);
        for (_, at) in size_handles(view, &placed, turned, &collider.shape) {
            let handle = egui::Rect::from_center_size(at, egui::vec2(7.0, 7.0));
            painter.rect_filled(handle, 1.0, colour::COLLIDER);
        }
    }
}

/// A line, an outline or one of its holes, among all a shape's points: where
/// its own begin, how many they are, and whether the last joins the first.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ring {
    from: usize,
    count: usize,
    closed: bool,
}

/// A line's or a freeform shape's points, its holes' after its outline's, and
/// which are whose.
fn points_of(shape: &Shape) -> Option<(Vec<[f32; 2]>, Vec<Ring>)> {
    let ring = |from: usize, count: usize, closed: bool| Ring {
        from,
        count,
        closed,
    };
    match shape {
        Shape::Line { points } => Some((points.clone(), vec![ring(0, points.len(), false)])),
        Shape::Outline { points, holes } => {
            let mut all = points.clone();
            let mut rings = vec![ring(0, points.len(), true)];
            for hole in holes {
                rings.push(ring(all.len(), hole.len(), true));
                all.extend(hole);
            }
            Some((all, rings))
        }
        _ => None,
    }
}

/// The points the edges of `rings` go between, by their places among all.
fn edges_of(rings: &[Ring]) -> Vec<(usize, usize)> {
    let of = |r: &Ring| {
        let (from, count) = (r.from, r.count);
        let edges = if r.closed { count } else { count - 1 };
        (0..edges).map(move |n| (from + n, from + (n + 1) % count))
    };
    rings.iter().flat_map(of).collect()
}

/// The line, outline or hole of `shape` the point `index` of all is one of,
/// and which of it.
fn ring_of(shape: &mut Shape, mut index: usize) -> Option<(&mut Vec<[f32; 2]>, usize)> {
    match shape {
        Shape::Line { points } => (index < points.len()).then_some((points, index)),
        Shape::Outline { points, holes } => {
            for ring in std::iter::once(points).chain(holes) {
                if index < ring.len() {
                    return Some((ring, index));
                }
                index -= ring.len();
            }
            None
        }
        _ => None,
    }
}

/// `shape` with a point at `at` after the point `index`.
fn with_added(shape: &Shape, index: usize, at: [f32; 2]) -> Option<Shape> {
    let mut shape = shape.clone();
    let (ring, n) = ring_of(&mut shape, index)?;
    ring.insert(n + 1, at);
    Some(shape)
}

/// `shape` without its point `index`: a hole of three goes with it, and
/// nothing's given if there'd be too few for a line or an outline.
fn without(shape: &Shape, index: usize) -> Option<Shape> {
    let mut shape = shape.clone();
    let least = if matches!(shape, Shape::Line { .. }) {
        2
    } else {
        3
    };
    let outer = match &shape {
        Shape::Line { points } | Shape::Outline { points, .. } => points.len(),
        _ => return None,
    };
    let (ring, n) = ring_of(&mut shape, index)?;
    if ring.len() > least {
        ring.remove(n);
        return Some(shape);
    }
    if index < outer {
        return None;
    }
    ring.clear();
    if let Shape::Outline { holes, .. } = &mut shape {
        holes.retain(|hole| !hole.is_empty());
    }
    Some(shape)
}

/// How far `collider`'s edges are turned, its entity standing at `placed`: a
/// box stays upright unless it turns.
fn turned(collider: &game::colliders::Collider, placed: &Transform) -> f32 {
    if collider.turns || !matches!(collider.shape, Shape::Box { .. }) {
        placed.rotation
    } else {
        0.0
    }
}

/// The shape `drag` makes with the pointer at the world point `to`.
fn dragged(placed: &Transform, turned: f32, drag: &ColliderDrag, to: [f32; 2]) -> Option<Shape> {
    match (drag.what, &drag.before) {
        (Dragged::Point { index, added }, before) => {
            let to = placed.into_local(to);
            if added {
                return with_added(before, index.checked_sub(1)?, to);
            }
            let mut moved = before.clone();
            let (ring, n) = ring_of(&mut moved, index)?;
            ring[n] = to;
            Some(moved)
        }
        (Dragged::Edge(edge), Shape::Box { size, offset }) => {
            let (size, offset) = edge_moved(placed, turned, (*size, *offset), edge, to);
            Some(Shape::Box { size, offset })
        }
        (Dragged::Edge(edge), Shape::Pill { size, offset }) => {
            let (size, offset) = edge_moved(placed, turned, (*size, *offset), edge, to);
            Some(Shape::Pill { size, offset })
        }
        (Dragged::Radius, Shape::Circle { offset, .. }) => {
            let middle = placed.then(&Transform::at(*offset)).position;
            let far = (to[0] - middle[0]).hypot(to[1] - middle[1]);
            Some(Shape::Circle {
                radius: (far / placed.scale.abs().max(f32::EPSILON)).clamp(0.0, BIGGEST / 2.0),
                offset: *offset,
            })
        }
        _ => None,
    }
}

/// The handles that size `shape`, on the screen: none for one with points.
fn size_handles(
    view: &View,
    placed: &Transform,
    turned: f32,
    shape: &Shape,
) -> Vec<(Dragged, egui::Pos2)> {
    match shape {
        Shape::Box { size, offset } | Shape::Pill { size, offset } => {
            box_handles(view, placed, turned, *size, *offset)
                .into_iter()
                .map(|(edge, at)| (Dragged::Edge(edge), at))
                .collect()
        }
        Shape::Circle { radius, offset } => {
            let [x, y] = placed.then(&Transform::at(*offset)).position;
            let edge = [x + radius * placed.scale.abs(), y];
            vec![(Dragged::Radius, view.screen_of(edge))]
        }
        _ => Vec::new(),
    }
}

/// `at` on the snapping `step` of the world, while snapping is on.
pub(super) fn snapped(at: [f32; 2], step: Option<f32>) -> [f32; 2] {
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

/// Those of `edges` long enough on the screen for a + between their points.
fn with_room(mut edges: Vec<(usize, usize)>, screen: &[egui::Pos2]) -> Vec<(usize, usize)> {
    edges.retain(|(a, b)| screen[*a].distance(screen[*b]) >= HANDLE_REACH * 3.0);
    edges
}

/// The middle of each of `edges` between two points of `screen`.
fn middles_of(screen: &[egui::Pos2], edges: &[(usize, usize)]) -> Vec<egui::Pos2> {
    let middle = |(a, b): &(usize, usize)| screen[*a] + (screen[*b] - screen[*a]) / 2.0;
    edges.iter().map(middle).collect()
}

/// `[x, y]` turned by `by`.
fn turn_by([x, y]: [f32; 2], by: f32) -> [f32; 2] {
    let (sin, cos) = by.sin_cos();
    [x * cos - y * sin, x * sin + y * cos]
}

/// A box's edge handles on the screen, the box turned by `turned`: the
/// middle of each edge.
pub(super) fn box_handles(
    view: &View,
    placed: &Transform,
    turned: f32,
    size: [f32; 2],
    offset: [f32; 2],
) -> Vec<(Edge, egui::Pos2)> {
    let middle = placed.then(&Transform::at(offset)).position;
    let [x, y] = half_of(placed, size);
    let edges = [
        (Edge::Left, [-x, 0.0]),
        (Edge::Right, [x, 0.0]),
        (Edge::Bottom, [0.0, -y]),
        (Edge::Top, [0.0, y]),
    ];
    edges
        .map(|(edge, at)| {
            let [x, y] = turn_by(at, turned);
            (edge, view.screen_of([middle[0] + x, middle[1] + y]))
        })
        .to_vec()
}

/// Half a box's size as it stands in the world.
fn half_of(placed: &Transform, size: [f32; 2]) -> [f32; 2] {
    size.map(|v| v.clamp(0.0, BIGGEST) * placed.scale.abs() / 2.0)
}

/// A box's size and offset with its `edge` moved to the world point `to`,
/// the opposite edge staying, from `before` (its size and offset), for its
/// entity standing at `placed`, the box turned by `turned`. An edge can't cross its opposite one: the
/// box keeps no width or height there instead.
pub(super) fn edge_moved(
    placed: &Transform,
    turned: f32,
    before: ([f32; 2], [f32; 2]),
    edge: Edge,
    to: [f32; 2],
) -> ([f32; 2], [f32; 2]) {
    let (size, offset) = before;
    let from = placed.then(&Transform::at(offset)).position;
    let to = turn_by([to[0] - from[0], to[1] - from[1]], -turned);
    let [x, y] = half_of(placed, size);
    let ([mut x0, mut y0], [mut x1, mut y1]) = ([-x, -y], [x, y]);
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
    let [x, y] = turn_by([(x0 + x1) / 2.0, (y0 + y1) / 2.0], turned);
    (new_size, placed.into_local([from[0] + x, from[1] + y]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line, or the freeform shape if `closed`, of `points`.
    fn with_points(points: Vec<[f32; 2]>, closed: bool) -> Shape {
        if closed {
            Shape::Outline {
                points,
                holes: Vec::new(),
            }
        } else {
            Shape::Line { points }
        }
    }

    #[test]
    fn a_hole_s_points_are_changed_after_its_outline_s_and_its_last_three_go_together() {
        let square = |h: f32| vec![[-h, -h], [h, -h], [h, h], [-h, h]];
        let room = Shape::Outline {
            points: square(2.0),
            holes: vec![square(1.0)],
        };
        let (points, rings) = points_of(&room).unwrap();
        assert_eq!(points.len(), 8);
        let edges = edges_of(&rings);
        assert_eq!(
            (edges[3], edges[7]),
            ((3, 0), (7, 4)),
            "each goes round itself"
        );
        let added = with_added(&room, 7, [-1.0, 0.0]).unwrap();
        assert!(matches!(&added, Shape::Outline { holes, .. } if holes[0].len() == 5));
        let fewer = without(&room, 5).unwrap();
        let gone = without(&fewer, 4).unwrap();
        assert!(matches!(&gone, Shape::Outline { holes, .. } if holes.is_empty()));
        let three = with_points(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], true);
        assert_eq!(without(&three, 1), None, "an outline keeps three");
    }

    #[test]
    fn a_box_edge_moves_with_its_opposite_edge_staying() {
        let placed = Transform::at([10.0, 0.0]);
        // A box 2 across and 2 up, its middle 1 up: 9 to 11 across, 0 to 2 up.
        let before = ([2.0, 2.0], [0.0, 1.0]);
        let (size, offset) = edge_moved(&placed, 0.0, before, Edge::Right, [14.0, 0.5]);
        assert_eq!(size, [5.0, 2.0]);
        assert_eq!(offset, [1.5, 1.0]);
        let (size, offset) = edge_moved(&placed, 0.0, before, Edge::Top, [0.0, 3.0]);
        assert_eq!(size, [2.0, 3.0]);
        assert_eq!(offset, [0.0, 1.5]);
        // An edge pulled past its opposite one leaves no height, never less.
        let (size, _) = edge_moved(&placed, 0.0, before, Edge::Bottom, [0.0, 9.0]);
        assert_eq!(size[1], 0.0);
    }

    #[test]
    fn a_box_edge_on_a_bigger_entity_keeps_its_size_at_size_one() {
        let mut placed = Transform::at([0.0, 0.0]);
        placed.scale = 2.0;
        // Drawn 4 across at size 2: -2 to 2.
        let (size, offset) = edge_moved(
            &placed,
            0.0,
            ([2.0, 1.0], [0.0, 0.0]),
            Edge::Left,
            [-4.0, 0.0],
        );
        assert_eq!(size, [3.0, 1.0]);
        assert_eq!(offset, [-0.5, 0.0]);
    }

    #[test]
    fn a_turned_box_s_edge_moves_along_its_own_way() {
        let mut placed = Transform::at([0.0, 0.0]);
        placed.rotation = std::f32::consts::FRAC_PI_2;
        // Turned a quarter, its right edge is up.
        let before = ([2.0, 2.0], [0.0, 0.0]);
        let (size, offset) = edge_moved(&placed, placed.rotation, before, Edge::Right, [0.3, 3.0]);
        assert!((size[0] - 4.0).abs() < 1e-5 && size[1] == 2.0, "{size:?}");
        assert!(
            (offset[0] - 1.0).abs() < 1e-5 && offset[1].abs() < 1e-5,
            "{offset:?}"
        );
    }

    #[test]
    fn a_dragged_point_goes_where_the_pointer_is_in_a_line_and_a_freeform_shape() {
        let placed = Transform::at([1.0, 0.0]);
        for closed in [false, true] {
            let before = with_points(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], closed);
            let mut drag = ColliderDrag {
                what: Dragged::Point {
                    index: 1,
                    added: false,
                },
                before,
            };
            let to = [3.0, 0.5];
            let moved = dragged(&placed, 0.0, &drag, to);
            let points = vec![[0.0, 0.0], [2.0, 0.5], [1.0, 1.0]];
            assert_eq!(moved, Some(with_points(points, closed)));
            drag.what = Dragged::Point {
                index: 1,
                added: true,
            };
            let points = vec![[0.0, 0.0], [2.0, 0.5], [1.0, 0.0], [1.0, 1.0]];
            let moved = dragged(&placed, 0.0, &drag, to);
            assert_eq!(moved, Some(with_points(points, closed)));
        }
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
