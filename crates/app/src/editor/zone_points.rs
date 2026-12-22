//! Drawing a freeform zone's shape in the view (step 38c). While one
//! entity is picked whose zone is Freeform with no shape yet (just chosen
//! on its card), the view draws: each click places a point (on the grid's
//! steps while snapping is on), and clicking the first point, or `Enter`,
//! closes the shape, one undo step. `Esc` takes back the points placed. A
//! point whose edge would cross the outline, or a shape that can't close
//! without crossing, is refused, saying why in the status bar, and the
//! points placed stay. Panning and zooming work as ever meanwhile.

use super::Editor;
use super::viewport::View;
use crate::ui::theme::colour;
use eframe::egui;
use game::world::EntityId;
use game::zones::{ZoneShape, next_point_problem, outline_problem};

/// How near the pointer must be to the first point, in screen points, for
/// a click to close the shape.
pub(super) const CLOSE_REACH: f32 = 8.0;

/// What drawing a zone's shape remembers between frames: the zone being
/// drawn and the points placed so far, in the world, in order.
#[derive(Debug, Default)]
pub(super) struct ZonePoints {
    drawing: Option<(EntityId, Vec<[f32; 2]>)>,
}

impl Editor {
    /// The zone whose shape is being drawn: the one entity picked, while
    /// stopped, if its zone is Freeform with no shape yet.
    pub(super) fn zone_to_draw(&self) -> Option<EntityId> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let zone = self.world.get(*id)?.zone.as_ref()?;
        matches!(&zone.shape, ZoneShape::Freeform { points } if points.is_empty()).then_some(*id)
    }

    /// The points placed so far for the zone being drawn, forgetting those
    /// of one no longer drawn.
    fn placed_points(&mut self) -> Option<(EntityId, &mut Vec<[f32; 2]>)> {
        let id = self.zone_to_draw();
        if self.zone_points.drawing.as_ref().map(|(d, _)| Some(*d)) != Some(id) {
            self.zone_points.drawing = id.map(|id| (id, Vec::new()));
        }
        self.zone_points
            .drawing
            .as_mut()
            .map(|(id, points)| (*id, points))
    }

    /// Takes the view's clicks while a zone's shape is being drawn:
    /// placing a point, or closing the shape on the first. Whether it took
    /// them, so they don't pick or move things too.
    pub(super) fn draw_zone_in_view(&mut self, response: &egui::Response, view: &View) -> bool {
        let step = self.snapping.step(self.pixels.per_unit);
        let Some(points) = self.placed_points().map(|(_, p)| p.clone()) else {
            return false;
        };
        if !response.clicked_by(egui::PointerButton::Primary) {
            return true;
        }
        let Some(at) = response
            .interact_pointer_pos()
            .filter(|at| view.picture.contains(*at))
        else {
            return true;
        };
        let on_first = points
            .first()
            .is_some_and(|first| view.screen_of(*first).distance(at) <= CLOSE_REACH);
        match clicked(&points, view.world_at(at), on_first, step) {
            Click::Close => self.close_zone(),
            Click::Refused(problem) => self.message = Some(problem),
            Click::Place(point) => {
                if let Some((_, placed)) = self.zone_points.drawing.as_mut() {
                    placed.push(point);
                }
            }
        }
        true
    }

    /// Closes the shape being drawn, if it can be one: its points become
    /// the zone's, from its entity, one undo step.
    pub(super) fn close_zone(&mut self) {
        let Some((id, points)) = self.placed_points().map(|(id, p)| (id, p.clone())) else {
            return;
        };
        let Some(placed) = self.world.world_transform(id) else {
            return;
        };
        let local = match closed(&points, &placed) {
            Ok(local) => local,
            Err(problem) => {
                self.message = Some(problem);
                return;
            }
        };
        let Some(entity) = self.world.get_mut(id) else {
            return;
        };
        let name = entity.name.clone();
        if let Some(zone) = entity.zone.as_mut() {
            zone.shape = ZoneShape::Freeform { points: local };
        }
        self.zone_points.drawing = None;
        let step = format!("Draw {name}'s zone");
        self.commit(&step);
        self.message = Some(step);
    }

    /// The keys while a zone's shape is being drawn with points placed:
    /// `Enter` closes it, `Esc` takes the points back. Whether one was used.
    pub(super) fn zone_keys(&mut self, input: &egui::InputState) -> bool {
        let placed = self.placed_points().is_some_and(|(_, p)| !p.is_empty());
        if !placed || !input.modifiers.is_none() {
            return false;
        }
        if input.key_pressed(egui::Key::Enter) {
            self.close_zone();
            return true;
        }
        if input.key_pressed(egui::Key::Escape) {
            self.zone_points.drawing = None;
            self.message = Some("Took back the points placed".to_string());
            return true;
        }
        false
    }

    /// The shape being drawn, over the level: its edges and points in
    /// teal, the first point bigger (lit while the pointer is on it,
    /// ready to close), a line on to the pointer and a fainter one from
    /// there back to the first point.
    pub(super) fn zone_drawing(&self, ui: &egui::Ui, view: &View) {
        let Some((id, points)) = &self.zone_points.drawing else {
            return;
        };
        if self.zone_to_draw() != Some(*id) {
            return;
        }
        let painter = ui.painter().with_clip_rect(view.picture);
        let on_screen: Vec<egui::Pos2> = points.iter().map(|p| view.screen_of(*p)).collect();
        let pointer = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| view.picture.contains(*p));
        let stroke = egui::Stroke::new(1.5, colour::ZONE);
        painter.add(egui::Shape::line(on_screen.clone(), stroke));
        if let (Some(last), Some(first), Some(at)) = (on_screen.last(), on_screen.first(), pointer)
        {
            painter.line_segment([*last, at], stroke);
            painter.line_segment(
                [at, *first],
                egui::Stroke::new(1.0, colour::ZONE.gamma_multiply(0.4)),
            );
        }
        for (n, at) in on_screen.iter().enumerate() {
            if n == 0 {
                let ready =
                    points.len() >= 3 && pointer.is_some_and(|p| p.distance(*at) <= CLOSE_REACH);
                let fill = if ready {
                    colour::ZONE
                } else {
                    colour::VIEWPORT
                };
                painter.circle(*at, 5.5, fill, egui::Stroke::new(2.0, colour::ZONE));
            } else {
                painter.circle_filled(*at, 3.5, colour::ZONE);
            }
        }
    }
}

/// What a click does while a shape is drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Click {
    /// Places this point, in the world.
    Place([f32; 2]),
    /// Closes the shape.
    Close,
    /// Does nothing, for this reason, in words.
    Refused(String),
}

/// What a click at `at` in the world does to the points placed so far,
/// `so_far`: on the first point (`on_first`), with three or more placed, it
/// closes the shape; otherwise it places a point there, on a `step` of the
/// world while snapping, unless that would cross the outline.
pub(super) fn clicked(
    so_far: &[[f32; 2]],
    at: [f32; 2],
    on_first: bool,
    step: Option<f32>,
) -> Click {
    if on_first && so_far.len() >= 3 {
        return Click::Close;
    }
    let mut point = at;
    if let Some(step) = step.filter(|s| *s > 0.0) {
        point = point.map(|v| (v / step).round() * step);
    }
    match next_point_problem(so_far, point) {
        Some(problem) => Click::Refused(format!("Can't place a point there: {problem}")),
        None => Click::Place(point),
    }
}

/// The points placed in the world, `points`, as a closed shape's, from its
/// entity standing at `placed`; or why they can't close, in words.
pub(super) fn closed(
    points: &[[f32; 2]],
    placed: &game::world::Transform,
) -> Result<Vec<[f32; 2]>, String> {
    let local: Vec<[f32; 2]> = points.iter().map(|p| placed.into_local(*p)).collect();
    if local.is_empty() {
        return Err("Can't close the shape: no points are placed yet".to_string());
    }
    match outline_problem(&local) {
        Some(problem) => Err(format!("Can't close the shape: {problem}")),
        None => Ok(local),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::world::Transform;

    #[test]
    fn clicks_place_points_and_the_first_closes_once_there_are_three() {
        let mut points = Vec::new();
        for at in [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]] {
            // The first point can't close a shape of fewer than three.
            match clicked(&points, at, !points.is_empty(), None) {
                Click::Place(p) => points.push(p),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(clicked(&points, [0.1, 0.1], true, None), Click::Close);
    }

    #[test]
    fn a_point_lands_on_the_snapping_step_and_one_that_would_cross_is_refused() {
        let points = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]];
        assert_eq!(
            clicked(&points, [0.94, 2.6], false, Some(0.5)),
            Click::Place([1.0, 2.5])
        );
        let Click::Refused(why) = clicked(&points, [1.0, -1.0], false, None) else {
            panic!("crossing is refused");
        };
        assert!(why.starts_with("Can't place a point there"), "{why}");
    }

    #[test]
    fn a_closed_shape_is_kept_from_its_entity_however_it_stands() {
        let points = [[11.0, 5.0], [13.0, 5.0], [13.0, 9.0]];
        let placed = Transform {
            scale: 2.0,
            ..Transform::at([11.0, 5.0])
        };
        assert_eq!(
            closed(&points, &placed),
            Ok(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 2.0]])
        );
        // Closing back to the first would cross: refused, saying why.
        let crossing = [[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]];
        let why = closed(&crossing, &Transform::default()).unwrap_err();
        assert!(why.contains("crosses"), "{why}");
    }
}
