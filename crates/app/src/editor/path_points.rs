//! Paths in the view (Alpha 1), while stopped. Every path is drawn in
//! purple, dashed, with arrows for its way: solid, with its points
//! numbered, when it's picked. A click on a path's line picks it.
//!
//! - **Drawing:** a path with no points yet (just made, or Draw it again
//!   on its card) is drawn while it's picked alone: each click places a
//!   point (on the grid's steps while snapping is on). `Enter` ends it,
//!   open; a click on the first point ends it closed, going round. `Esc`
//!   takes back the points placed. One undo step.
//! - **Editing:** once drawn, each point has a round handle: a drag moves
//!   it, a click picks it, and `Delete` takes the picked one away (never
//!   below two). A small + between two points adds one there, a drag
//!   moving it on. Each change is one undo step.

use super::Editor;
use super::selection::Quad;
use super::viewport::View;
use crate::ui::theme::colour;
use eframe::egui;
use game::paths::{MOST_POINTS, Path};
use game::world::{EntityId, Transform};

/// How near the pointer must be to a handle, in screen points, to take it.
pub(super) const HANDLE_REACH: f32 = 7.0;

/// How near the pointer must be to a path's line, in screen points, for a
/// click to pick it.
pub(super) const LINE_REACH: f32 = 5.0;

/// A point being dragged, with the path's points as the drag began;
/// `added` when the drag added it.
#[derive(Debug, Clone, PartialEq)]
struct PointDrag {
    index: usize,
    added: bool,
    before: Vec<[f32; 2]>,
}

/// What drawing and editing a path remembers between frames.
#[derive(Debug, Default)]
pub(super) struct PathPoints {
    /// The path being drawn and its points placed so far, in the world.
    drawing: Option<(EntityId, Vec<[f32; 2]>)>,
    /// The path being edited, its point picked (for `Delete`) and a drag.
    editing: Option<EntityId>,
    picked: Option<usize>,
    drag: Option<PointDrag>,
}

impl PathPoints {
    /// Lets go of a drag going on: an undo or redo in the middle of one
    /// isn't written over as it goes on.
    pub(super) fn let_go(&mut self) {
        self.drag = None;
    }
}

/// What a click does while a path is drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Click {
    /// Places a point, there.
    Place([f32; 2]),
    /// Ends the path closed, on its first point.
    Close,
    /// Can't: why.
    Refused(String),
}

/// What a click at `at` (in the world, snapped) does while `placed` points
/// are drawn: on the first point (`on_first`) with three or more placed,
/// it closes the path; otherwise it places one, up to the most a path has.
pub(super) fn clicked(placed: &[[f32; 2]], at: [f32; 2], on_first: bool) -> Click {
    if on_first && placed.len() >= 3 {
        return Click::Close;
    }
    if on_first && !placed.is_empty() {
        return Click::Refused(
            "A path going round needs at least 3 points: press Enter to end it open".into(),
        );
    }
    if placed.len() >= MOST_POINTS {
        return Click::Refused(format!(
            "A path has at most {MOST_POINTS} points: press Enter to end it"
        ));
    }
    Click::Place(at)
}

impl Editor {
    /// The path that can be drawn or edited: the one entity picked, while
    /// stopped, if it has a path and isn't part of a copy's file.
    fn path_to_edit(&self) -> Option<EntityId> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let entity = self.world.get(*id)?;
        (entity.path.is_some() && !entity.in_copy).then_some(*id)
    }

    /// The path being drawn (one with no points yet) and its points placed
    /// so far, forgetting those of one no longer drawn.
    fn path_drawn(&mut self) -> Option<(EntityId, Vec<[f32; 2]>)> {
        let id = self.path_to_edit().filter(|id| {
            self.world
                .get(*id)
                .and_then(|e| e.path.as_ref())
                .is_some_and(|p| p.points.is_empty())
        });
        if self.path_points.drawing.as_ref().map(|(d, _)| *d) != id {
            self.path_points.drawing = id.map(|id| (id, Vec::new()));
        }
        self.path_points.drawing.clone()
    }

    /// The path being edited, its entity's place and its path, forgetting
    /// what was picked on one no longer edited.
    fn path_edited(&mut self) -> Option<(EntityId, Transform, Path)> {
        let id = self.path_to_edit().filter(|id| {
            self.world
                .get(*id)
                .and_then(|e| e.path.as_ref())
                .is_some_and(|p| !p.points.is_empty())
        });
        if self.path_points.editing != id {
            self.path_points.editing = id;
            self.path_points.picked = None;
            self.path_points.drag = None;
        }
        let id = id?;
        let placed = self.world.world_transform(id)?;
        let path = self.world.get(id)?.path.clone()?;
        // An undo can take the picked point away.
        if self
            .path_points
            .picked
            .is_some_and(|p| p >= path.points.len())
        {
            self.path_points.picked = None;
        }
        Some((id, placed, path))
    }

    fn set_path_points(&mut self, id: EntityId, points: Vec<[f32; 2]>) {
        if let Some(path) = self.world.get_mut(id).and_then(|e| e.path.as_mut()) {
            path.points = points;
        }
    }

    /// Keeps a change to a path as an undo step named by `step` from its
    /// entity's name.
    fn keep_path(&mut self, id: EntityId, step: impl FnOnce(&str) -> String) {
        let name = self
            .world
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let step = step(&name);
        self.commit(&step);
        self.message = Some(step);
    }

    /// Ends the path being drawn: its entity moves to its first point, and
    /// its points become the path's, from there, going round if `closed`;
    /// one undo step. A path of fewer than two points isn't ended, saying
    /// why.
    pub(super) fn end_path(&mut self, closed: bool) {
        let Some((id, points)) = self.path_drawn() else {
            return;
        };
        if points.len() < 2 {
            self.message =
                Some("A path needs at least 2 points: click in the view to place them".into());
            return;
        }
        // Its place on its first point, so its handles sit on the path.
        let parent = self
            .world
            .get(id)
            .and_then(|e| e.parent())
            .and_then(|p| self.world.world_transform(p))
            .unwrap_or_default();
        if let Some(place) = self.world.place_mut(id) {
            place.position = parent.into_local(points[0]);
        }
        let Some(placed) = self.world.world_transform(id) else {
            return;
        };
        let local: Vec<[f32; 2]> = points.iter().map(|p| placed.into_local(*p)).collect();
        if let Some(path) = self.world.get_mut(id).and_then(|e| e.path.as_mut()) {
            path.points = local;
            path.closed = closed;
        }
        self.path_points.drawing = None;
        self.keep_path(id, |n| format!("Draw {n}"));
    }

    /// Takes the view's clicks and drags on paths: drawing the picked one,
    /// editing its points, or picking a path by its line. Whether it took
    /// them, so they don't pick or move things too.
    pub(super) fn path_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
    ) -> bool {
        if self.running() {
            return false;
        }
        let step = self.snapping.step(self.pixels.per_unit);
        let snap = |at: [f32; 2]| match step {
            Some(s) if s > 0.0 => [(at[0] / s).round() * s, (at[1] / s).round() * s],
            _ => at,
        };
        // Drawing a new path.
        if let Some((_, placed)) = self.path_drawn() {
            if !response.clicked_by(egui::PointerButton::Primary) {
                return true;
            }
            let Some(at) = response
                .interact_pointer_pos()
                .filter(|at| view.picture.contains(*at))
            else {
                return true;
            };
            let on_first = placed
                .first()
                .is_some_and(|first| view.screen_of(*first).distance(at) <= HANDLE_REACH);
            match clicked(&placed, snap(view.world_at(at)), on_first) {
                Click::Close => self.end_path(true),
                Click::Refused(why) => self.message = Some(why),
                Click::Place(point) => {
                    if let Some((_, points)) = self.path_points.drawing.as_mut() {
                        points.push(point);
                    }
                }
            }
            return true;
        }
        // Editing the picked path's points.
        if let Some((id, placed, path)) = self.path_edited() {
            let pointer = ui.input(|i| i.pointer.latest_pos());
            if let Some(drag) = self.path_points.drag.clone() {
                if response.dragged_by(egui::PointerButton::Primary)
                    && let Some(now) = pointer
                {
                    let mut points = drag.before.clone();
                    if drag.index < points.len() {
                        points[drag.index] = placed.into_local(snap(view.world_at(now)));
                    }
                    self.set_path_points(id, points);
                }
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    self.path_points.drag = None;
                    let now = self
                        .world
                        .get(id)
                        .and_then(|e| e.path.as_ref())
                        .map(|p| p.points.clone());
                    if drag.added {
                        self.keep_path(id, |n| format!("Add a point to {n}"));
                    } else if now.as_ref() != Some(&drag.before) {
                        self.keep_path(id, |n| format!("Move a point of {n}"));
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
            if let Some(at) = at.filter(|at| view.picture.contains(*at)) {
                if started && self.on_handle(view, shapes, at) {
                    return false;
                }
                let screen = path_on_screen(view, &placed, &path);
                let points = &screen[..path.points.len().min(screen.len())];
                if let Some(index) = super::zone_shaping::nearest_point(points, at, HANDLE_REACH) {
                    self.path_points.picked = Some(index);
                    if started {
                        self.path_points.drag = Some(PointDrag {
                            index,
                            added: false,
                            before: path.points,
                        });
                    }
                    return true;
                }
                let middles = super::collider_shaping::middles(&screen);
                if let Some(edge) = super::zone_shaping::nearest_point(&middles, at, HANDLE_REACH) {
                    if path.points.len() >= MOST_POINTS {
                        self.message = Some(format!(
                            "A path has at most {MOST_POINTS} points: delete one to add another"
                        ));
                        return true;
                    }
                    let mut added = path.points.clone();
                    added.insert(
                        edge + 1,
                        placed.into_local(snap(view.world_at(middles[edge]))),
                    );
                    self.set_path_points(id, added);
                    self.path_points.picked = Some(edge + 1);
                    if started {
                        self.path_points.drag = Some(PointDrag {
                            index: edge + 1,
                            added: true,
                            before: path.points,
                        });
                    } else {
                        self.keep_path(id, |n| format!("Add a point to {n}"));
                    }
                    return true;
                }
                self.path_points.picked = None;
            }
        }
        false
    }

    /// A click on a path's line, or on a camera area's edge, picks it,
    /// when there's nothing drawn under the click to pick instead: the
    /// last of the view's own picks, after every tool. Whether it took the
    /// click.
    pub(super) fn pick_by_line(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
    ) -> bool {
        if self.running()
            || !response.clicked_by(egui::PointerButton::Primary)
            || ui.input(|i| i.modifiers.command)
        {
            return false;
        }
        let Some(at) = response
            .interact_pointer_pos()
            .filter(|at| view.picture.contains(*at))
        else {
            return false;
        };
        if super::selection::pick(shapes, view.world_at(at)).is_some() {
            return false;
        }
        let Some(id) = self
            .path_at(view, at)
            .or_else(|| self.area_edge_at(view, at))
        else {
            return false;
        };
        self.selection.only(id);
        true
    }

    /// The path whose line passes within reach of `at` on the screen, the
    /// last in the level's order if several do.
    fn path_at(&self, view: &View, at: egui::Pos2) -> Option<EntityId> {
        self.world
            .iter()
            .filter(|(_, e)| e.path.is_some())
            .filter_map(|(id, e)| Some((id, e.path.as_ref()?, self.world.world_transform(id)?)))
            .filter(|(_, path, placed)| {
                let screen = path_on_screen(view, placed, path);
                screen.len() == 1 && screen[0].distance(at) <= LINE_REACH
                    || screen
                        .windows(2)
                        .any(|w| near_segment(w[0], w[1], at) <= LINE_REACH)
            })
            .map(|(id, _, _)| id)
            .last()
    }

    /// The keys for paths: while drawing, `Enter` ends it open and `Esc`
    /// takes the points back; while a point is picked, `Delete` takes it
    /// away (never below two) and `Esc` picks none. Whether one was used.
    pub(super) fn path_keys(&mut self, input: &egui::InputState) -> bool {
        if !input.modifiers.is_none() {
            return false;
        }
        if let Some((_, placed)) = self.path_drawn() {
            if placed.is_empty() {
                return false;
            }
            if input.key_pressed(egui::Key::Enter) {
                self.end_path(false);
                return true;
            }
            if input.key_pressed(egui::Key::Escape) {
                if let Some((_, points)) = self.path_points.drawing.as_mut() {
                    points.clear();
                }
                self.message = Some("Took back the points placed".to_string());
                return true;
            }
            return false;
        }
        let Some(index) = self.path_points.picked else {
            return false;
        };
        let Some((id, _, path)) = self.path_edited() else {
            return false;
        };
        if input.key_pressed(egui::Key::Escape) {
            self.path_points.picked = None;
            return true;
        }
        if !input.key_pressed(egui::Key::Delete) {
            return false;
        }
        if path.points.len() <= 2 {
            self.message = Some(
                "A path keeps at least 2 points: remove the path from its card's ⋯ menu instead"
                    .into(),
            );
            return true;
        }
        let mut fewer = path.points;
        if index < fewer.len() {
            fewer.remove(index);
        }
        self.set_path_points(id, fewer);
        self.path_points.picked = None;
        self.keep_path(id, |n| format!("Delete a point of {n}"));
        true
    }

    /// Every path over the level, while stopped: purple and dashed, an
    /// arrow on each stretch for its way; the picked one solid, its points
    /// numbered, with a ring on each point (the picked one filled) and a +
    /// between each two; and the one being drawn, its points placed and a
    /// line on to the pointer.
    pub(super) fn path_lines(&self, ui: &egui::Ui, view: &View) {
        if self.running() && !self.debugging().paths_and_areas {
            return;
        }
        let painter = ui.painter().with_clip_rect(view.picture);
        let editing = self.path_to_edit();
        for (id, entity) in self.world.iter() {
            let Some(path) = entity.path.as_ref() else {
                continue;
            };
            let Some(placed) = self.world.world_transform(id) else {
                continue;
            };
            let screen = path_on_screen(view, &placed, path);
            if screen.len() < 2 {
                continue;
            }
            // Solid when it's picked, or a picked entity follows it.
            let picked = self.selection.has(id)
                || self.selection.ids().iter().any(|f| {
                    self.world
                        .get(*f)
                        .and_then(|e| e.follows.as_deref())
                        .is_some_and(|f| f.path == Some(id))
                });
            if picked {
                painter.add(egui::Shape::line(
                    screen.clone(),
                    egui::Stroke::new(1.5, colour::PATH),
                ));
            } else {
                painter.extend(egui::Shape::dashed_line(
                    &screen,
                    egui::Stroke::new(1.0, colour::PATH),
                    5.0,
                    4.0,
                ));
            }
            for w in screen.windows(2) {
                arrow(&painter, w[0], w[1], picked);
            }
            if !picked {
                continue;
            }
            for (n, at) in screen.iter().take(path.points.len()).enumerate() {
                painter.text(
                    *at + egui::vec2(6.0, -6.0),
                    egui::Align2::LEFT_BOTTOM,
                    (n + 1).to_string(),
                    egui::FontId::proportional(11.0),
                    colour::TEXT_EMPHASIS,
                );
            }
            if editing != Some(id) {
                continue;
            }
            let thin = egui::Stroke::new(1.0, colour::PATH);
            for at in super::collider_shaping::middles(&screen) {
                painter.circle(at, 4.0, colour::VIEWPORT, thin);
                let plus = 2.0;
                painter.line_segment(
                    [at - egui::vec2(plus, 0.0), at + egui::vec2(plus, 0.0)],
                    thin,
                );
                painter.line_segment(
                    [at - egui::vec2(0.0, plus), at + egui::vec2(0.0, plus)],
                    thin,
                );
            }
            for (n, at) in screen.iter().take(path.points.len()).enumerate() {
                if self.path_points.picked == Some(n) && self.path_points.editing == Some(id) {
                    painter.circle(
                        *at,
                        5.0,
                        colour::PATH,
                        egui::Stroke::new(1.5, colour::TEXT_EMPHASIS),
                    );
                } else {
                    painter.circle(*at, 4.0, colour::PATH, egui::Stroke::NONE);
                }
            }
        }
        // The one being drawn.
        let Some((id, placed)) = &self.path_points.drawing else {
            return;
        };
        if editing != Some(*id) {
            return;
        }
        let on_screen: Vec<egui::Pos2> = placed.iter().map(|p| view.screen_of(*p)).collect();
        let pointer = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| view.picture.contains(*p));
        if on_screen.len() > 1 {
            painter.add(egui::Shape::line(
                on_screen.clone(),
                egui::Stroke::new(1.5, colour::PATH),
            ));
        }
        if let (Some(last), Some(pointer)) = (on_screen.last(), pointer) {
            painter.extend(egui::Shape::dashed_line(
                &[*last, pointer],
                egui::Stroke::new(1.0, colour::PATH),
                4.0,
                3.0,
            ));
        }
        for (n, at) in on_screen.iter().enumerate() {
            let first_lit = n == 0
                && on_screen.len() >= 3
                && pointer.is_some_and(|p| p.distance(*at) <= HANDLE_REACH);
            let r = if n == 0 { 5.0 } else { 4.0 };
            let stroke = if first_lit {
                egui::Stroke::new(2.0, colour::TEXT_EMPHASIS)
            } else {
                egui::Stroke::NONE
            };
            painter.circle(*at, r, colour::PATH, stroke);
        }
    }
}

impl Editor {
    /// The picked followers' marks: stopped, a ring where each starts (as
    /// Play puts it) named "starts here"; playing, how far along it is,
    /// by it.
    pub(super) fn follower_marks(&self, ui: &egui::Ui, view: &View) {
        let painter = ui.painter().with_clip_rect(view.picture);
        for id in self.selection.ids() {
            let Some(entity) = self.world.get(*id).filter(|e| e.follows.is_some()) else {
                continue;
            };
            let (at, words) = if self.running() {
                let (Some(share), Some(placed)) = (
                    self.world.follower_share(*id),
                    self.world.world_transform(*id),
                ) else {
                    continue;
                };
                (
                    placed.position,
                    format!("{}: now {:.0}% along", entity.name, share * 100.0),
                )
            } else {
                let Some(start) = self.world.follower_start(*id) else {
                    continue;
                };
                (start, format!("{} starts here", entity.name))
            };
            let spot = view.screen_of(at);
            if !self.running() {
                painter.circle_stroke(spot, 6.0, egui::Stroke::new(1.5, colour::PATH));
            }
            painter.text(
                spot + egui::vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                words,
                egui::FontId::proportional(11.0),
                colour::TEXT_EMPHASIS,
            );
        }
    }
}

/// A path's points on the screen, the first again at the end if it goes
/// round.
fn path_on_screen(view: &View, placed: &Transform, path: &Path) -> Vec<egui::Pos2> {
    game::paths::world_points(path, placed, false)
        .into_iter()
        .map(|p| view.screen_of(p))
        .collect()
}

/// How far `at` is from the stretch from `a` to `b`, on the screen.
pub(super) fn near_segment(a: egui::Pos2, b: egui::Pos2, at: egui::Pos2) -> f32 {
    let ab = b - a;
    let length = ab.length_sq();
    if length <= f32::EPSILON {
        return a.distance(at);
    }
    let t = ((at - a).dot(ab) / length).clamp(0.0, 1.0);
    (a + ab * t).distance(at)
}

/// A small arrowhead a third of the way along from `a` to `b`, pointing
/// the path's way; none on a stretch too short to hold one.
fn arrow(painter: &egui::Painter, a: egui::Pos2, b: egui::Pos2, picked: bool) {
    let along = b - a;
    if along.length() < 24.0 {
        return;
    }
    let way = along.normalized();
    let tip = a + along / 3.0;
    let side = egui::vec2(-way.y, way.x);
    let size = 5.0;
    let stroke = egui::Stroke::new(if picked { 1.5 } else { 1.0 }, colour::PATH);
    painter.line_segment([tip, tip - way * size + side * size * 0.7], stroke);
    painter.line_segment([tip, tip - way * size - side * size * 0.7], stroke);
}

#[cfg(test)]
#[path = "path_points_tests.rs"]
mod tests;
