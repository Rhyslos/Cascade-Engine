//! Drawing a line through a 3D level and bending it: its points clicked out, dragged and
//! pulled, turned sharp or smooth, put in between and taken away.

use super::Editor;
use super::handles3d::{moved_words, off_line, plain, stepped, words_at};
use super::view3d::{View3, line3};
use crate::ui::icons::Icon;
use crate::ui::theme::colour;
use crate::ui::tool_bar::{self, NamedButton};
use crate::ui::widgets;
use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke, vec2};
use game::in3d::{In3d, Place3, V3, along, length};
use game::lines3::{Line3, MOST_POINTS, Point3};
use game::solid3::Collider3;
use game::world::EntityId;

/// How near a point the mouse is on it, and how near the line, in points.
const NEAR: f32 = 10.0;
const NEAR_LINE: f32 = 7.0;
/// How far a click's dragged before it pulls the line, in points.
const DRAGS: f32 = 6.0;
/// The colour of what pulls a point.
const PULL: Color32 = Color32::from_rgb(0xE8, 0xB0, 0x4A);

/// What of a line the mouse is on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grip {
    Point(usize),
    /// What pulls the picked point before it (0), or after it (1).
    Pull(usize, usize),
    /// So far along, as a point's number and more.
    Line(f32),
}

/// A point or what pulls one, dragged.
#[derive(Debug, Clone)]
struct Drag {
    id: EntityId,
    grip: Grip,
    was: Box<Line3>,
    began: Pos2,
    /// It was only just put there, and pulls the line as it's dragged on.
    is_new: bool,
    moved: V3,
}

/// The Line tool: whether it's in hand, and what of the line that's picked is.
#[derive(Debug, Clone, Default)]
pub(super) struct LineTool {
    pub(super) on: bool,
    whose: Option<EntityId>,
    /// The picked point.
    pub(super) picked: Option<usize>,
    over: Option<Grip>,
    drag: Option<Drag>,
    /// Points put down next turn at once.
    sharp: bool,
    /// Each click goes on from the last point: until something else is picked.
    draws: bool,
}

impl LineTool {
    /// Takes it up, or puts it down.
    pub(super) fn turn(&mut self, on: bool) {
        *self = Self {
            on,
            sharp: self.sharp,
            ..Self::default()
        };
    }
}

impl Editor {
    /// The one line that's picked, and where it is.
    fn line_picked3(&self) -> Option<(EntityId, Place3, &Line3)> {
        let [id] = self.selection.ids() else {
            return None;
        };
        let entity = self.world.get(*id).filter(|e| !e.in_copy)?;
        let line = entity.in3d.as_ref()?.line.as_deref()?;
        Some((*id, self.world.place3(*id)?, line))
    }

    /// Whether the Line tool's in hand: the mouse is its.
    pub(super) fn draws_lines3(&self) -> bool {
        self.line_tool.on && !self.running() && !self.looks_back()
    }

    /// Which line's being drawn or bent.
    pub(super) fn edited_line3(&self) -> Option<EntityId> {
        self.draws_lines3()
            .then(|| self.line_picked3().map(|(id, ..)| id))?
    }

    /// Takes up the Line tool to draw a new one.
    pub(super) fn begin_line3(&mut self) {
        self.put_down_tools3();
        self.selection.clear();
        self.line_tool.turn(true);
        self.message = Some("Click where the line goes, point by point".into());
    }

    /// Puts down the tools that draw.
    pub(super) fn put_down_tools3(&mut self) {
        self.let_go_of_line3();
        self.block_tool.turn(false);
        self.line_tool.turn(false);
        self.stop_pulling3();
    }

    /// The Line tool's keys. Whether one was used.
    pub(super) fn line_keys(&mut self, input: &egui::InputState) -> bool {
        if !input.modifiers.is_none() || !self.in_3d() || self.running() {
            return false;
        }
        let pressed = |key| widgets::pressed_alone(input, key);
        if pressed(egui::Key::Escape) && self.joining3.take().is_some() {
            return true;
        }
        if pressed(egui::Key::L) {
            let on = !self.line_tool.on;
            self.put_down_tools3();
            self.line_tool.turn(on);
            return true;
        }
        if !self.draws_lines3() {
            return false;
        }
        if pressed(egui::Key::Escape) {
            self.stop_line3();
            return true;
        }
        if pressed(egui::Key::Delete) && self.line_tool.picked.is_some() {
            self.take_point3();
            return true;
        }
        false
    }

    /// Esc: lets go of a drag, then of the point, then of the line, then puts the tool
    /// down.
    fn stop_line3(&mut self) {
        if let Some(drag) = self.line_tool.drag.take() {
            self.set_line3(drag.id, *drag.was);
        } else if self.line_tool.picked.is_some() && !self.line_tool.draws {
            self.line_tool.picked = None;
        } else if self.line_picked3().is_some() {
            self.selection.clear();
            self.line_tool.turn(true);
        } else {
            self.line_tool.turn(false);
        }
    }

    fn set_line3(&mut self, id: EntityId, line: Line3) {
        let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
        if let Some(is) = is {
            is.line = Some(Box::new(line));
        }
    }

    /// Changes the line that's picked, keeping `what` was done as one undo step.
    fn change_line3(&mut self, what: &str, with: impl FnOnce(&mut Line3)) {
        let Some((id, _, line)) = self.line_picked3() else {
            return;
        };
        let mut line = line.clone();
        with(&mut line);
        self.set_line3(id, line);
        self.keep_line3(id, what);
    }

    fn keep_line3(&mut self, id: EntityId, what: &str) {
        let step = super::selection::step_name(&self.world, what, &[id]);
        self.commit(&step);
        self.message = Some(step);
    }

    fn take_point3(&mut self) {
        let Some(n) = self.line_tool.picked else {
            return;
        };
        self.line_tool.picked = None;
        self.change_line3("Take a point of", |line| {
            if n < line.points.len() {
                line.points.remove(n);
            }
        });
    }

    /// What's under the window point `at`, but the line itself, on the grid's steps.
    fn lands3(&self, view: &View3, at: Pos2, but: Option<EntityId>, free: bool) -> Option<V3> {
        let (from, way) = view.line(at);
        let met = self.world.met3(from, way, but);
        let mut on = match met {
            Some(met) => met.at,
            None if way[1] < -1.0e-4 && from[1] > 0.0 => along(from, way, -from[1] / way[1]),
            None => return None,
        };
        let step = if free {
            0.0
        } else {
            self.snapping.steps3().step
        };
        for n in [0, 2] {
            on[n] = stepped(on[n], step);
        }
        // To a tenth of a millimetre: where a line met it is off by a hair.
        Some(on.map(|v| (v * 1.0e4).round() / 1.0e4 + 0.0))
    }

    /// The point, what pulls it or how far along the line, under the window point `at`.
    fn line_grip3(&self, view: &View3, at: Pos2) -> Option<Grip> {
        let (_, place, line) = self.line_picked3()?;
        let on = |own: V3| Some(view.screen_of(place.point(own))?.0);
        let near = |own: V3| on(own).map_or(f32::MAX, |on| on.distance(at));
        if let Some((n, point)) = self
            .line_tool
            .picked
            .and_then(|n| Some((n, line.points.get(n)?)))
        {
            let pulls = line.pulls(n);
            for (side, pull) in pulls.into_iter().enumerate() {
                if length(pull) > 1.0e-3 && near(along(point.at, pull, 1.0)) < NEAR {
                    return Some(Grip::Pull(n, side));
                }
            }
        }
        let points = line.points.iter().enumerate();
        let nearest = points
            .map(|(n, point)| (near(point.at), n))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, n)) = nearest.filter(|(off, _)| *off < NEAR) {
            return Some(Grip::Point(n));
        }
        let laid = line.laid(self.world.shells());
        let mut best: Option<(f32, f32)> = None;
        for two in laid.stops.windows(2) {
            let Some((a, b)) = on(two[0].at).zip(on(two[1].at)) else {
                continue;
            };
            let off = off_line(at, a, b);
            if off < NEAR_LINE && best.is_none_or(|(was, _)| off < was) {
                let by = b - a;
                let share = ((at - a).dot(by) / by.length_sq().max(1.0e-6)).clamp(0.0, 1.0);
                // The first of a bend says the next one's number.
                let to = if two[1].on < two[0].on {
                    two[0].on.ceil()
                } else {
                    two[1].on
                };
                best = Some((off, two[0].on + (to - two[0].on) * share));
            }
        }
        best.map(|(_, on)| Grip::Line(on))
    }

    /// The line that's picked, if the window point `at` is on it.
    pub(super) fn near_picked_line3(&self, view: &View3, at: Pos2) -> Option<EntityId> {
        self.line_grip3(view, at)?;
        self.line_picked3().map(|(id, ..)| id)
    }

    /// The mouse with the Line tool in hand. Whether it's the tool's now.
    pub(super) fn draw_line3(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
    ) -> bool {
        if !self.draws_lines3() {
            return false;
        }
        let whose = self
            .line_picked3()
            .map(|(id, _, line)| (id, line.points.len()));
        if self.line_tool.whose != whose.map(|(id, _)| id) {
            self.line_tool.turn(true);
            self.line_tool.whose = whose.map(|(id, _)| id);
        }
        let count = whose.map_or(0, |(_, count)| count);
        self.line_tool.picked = self.line_tool.picked.filter(|n| *n < count);
        if self.line_tool.drag.is_some() {
            self.go_on_with_line3(ui, view);
            return true;
        }
        let (now, pressed, keys) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.button_pressed(PointerButton::Primary),
                i.modifiers,
            )
        });
        if egui::DragAndDrop::has_any_payload(ui.ctx()) {
            return false;
        }
        let Some(now) = now.filter(|_| !keys.alt) else {
            return false;
        };
        let is_over = response.hovered() || response.is_pointer_button_down_on();
        self.line_tool.over = is_over.then(|| self.line_grip3(view, now)).flatten();
        if !is_over {
            return false;
        }
        ui.ctx().set_cursor_icon(match self.line_tool.over {
            Some(Grip::Line(_)) => egui::CursorIcon::PointingHand,
            Some(_) => egui::CursorIcon::Grab,
            None => egui::CursorIcon::Crosshair,
        });
        if response.double_clicked()
            && let Some(Grip::Line(on)) = self.line_tool.over
        {
            self.put_in_point3(on);
            return true;
        }
        if !pressed {
            return true;
        }
        match self.line_tool.over {
            Some(Grip::Line(_)) => {}
            Some(grip) => self.take_line3(grip, now),
            None => self.put_point3(view, now, keys.command),
        }
        true
    }

    /// Takes hold of a point, or what pulls it. The first one clicked while drawing closes
    /// the line.
    fn take_line3(&mut self, grip: Grip, at: Pos2) {
        let Some((id, _, line)) = self.line_picked3() else {
            return;
        };
        let was = Box::new(line.clone());
        if self.line_tool.draws && grip == Grip::Point(0) && was.points.len() > 2 && !was.closed {
            self.line_tool.draws = false;
            self.line_tool.picked = None;
            self.change_line3("Close", |line| line.closed = true);
            return;
        }
        self.line_tool.draws = false;
        if let Grip::Point(n) = grip {
            self.line_tool.picked = Some(n);
        }
        self.line_tool.drag = Some(Drag {
            id,
            grip,
            was,
            began: at,
            is_new: false,
            moved: [0.0; 3],
        });
    }

    /// Puts a point where the window point `at` is, after the last or before the first if
    /// that's picked: the first one of a new line if none's picked.
    fn put_point3(&mut self, view: &View3, at: Pos2, free: bool) {
        let picked = self
            .line_picked3()
            .map(|(id, place, line)| (id, place, line.clone()));
        let but = picked.as_ref().map(|(id, ..)| *id);
        let Some(on) = self.lands3(view, at, but, free) else {
            return;
        };
        let sharp = self.line_tool.sharp;
        let point = |at: V3| Point3 {
            at,
            sharp,
            ..Point3::default()
        };
        let (id, was, n) = match picked {
            Some((_, _, line)) if line.points.len() >= MOST_POINTS => {
                self.message = Some(format!(
                    "A line has at most {MOST_POINTS} points: draw another from here"
                ));
                return;
            }
            Some((_, _, line)) if line.closed => {
                self.message = Some(
                    "It goes all the way round: double-click it for a point in it, or Esc for a new line"
                        .into(),
                );
                return;
            }
            Some((id, place, line)) => {
                let mut now = line.clone();
                let own = place.into_own(on);
                let n = if self.line_tool.picked == Some(0) && line.points.len() > 1 {
                    0
                } else {
                    line.points.len()
                };
                now.points.insert(n, point(own));
                self.set_line3(id, now);
                (id, line, n)
            }
            None => {
                let mut line = Line3::default();
                line.points.push(point([0.0; 3]));
                let made = In3d {
                    line: Some(Box::new(line)),
                    collider: Some(Collider3::default()),
                    ..In3d::at(on)
                };
                let name = super::commands::free_name(&self.world, "Line");
                let id = self
                    .world
                    .spawn(&name, game::world::Transform::at([0.0; 2]));
                if let Some(entity) = self.world.get_mut(id) {
                    entity.in3d = Some(Box::new(made));
                }
                self.put_under_the_top(id);
                self.selection.only(id);
                (id, Line3::default(), 0)
            }
        };
        self.line_tool.whose = Some(id);
        self.line_tool.picked = Some(n);
        self.line_tool.draws = true;
        self.line_tool.drag = Some(Drag {
            id,
            grip: Grip::Point(n),
            was: Box::new(was),
            began: at,
            is_new: true,
            moved: [0.0; 3],
        });
    }

    fn put_in_point3(&mut self, on: f32) {
        self.line_tool.draws = false;
        let mut made = None;
        self.change_line3("Put a point in", |line| made = line.put_in(on));
        self.line_tool.picked = made;
    }

    /// The drag goes on, or ends.
    fn go_on_with_line3(&mut self, ui: &egui::Ui, view: &View3) {
        let Some(mut drag) = self.line_tool.drag.take() else {
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let (now, down, keys) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_down(),
                i.modifiers,
            )
        });
        let place = self.world.place3(drag.id);
        if let Some((now, place)) = now.zip(place)
            && (drag.moved != [0.0; 3] || now.distance(drag.began) > DRAGS)
        {
            self.drag_line3(&mut drag, view, &place, (now, keys));
        }
        self.line_tool.drag = Some(drag);
        if !down {
            self.let_go_of_line3();
        }
    }

    /// Moves what's dragged to the mouse at `now`: level, or up and down with Shift.
    fn drag_line3(
        &mut self,
        drag: &mut Drag,
        view: &View3,
        place: &Place3,
        (now, keys): (Pos2, egui::Modifiers),
    ) {
        let (n, side) = match drag.grip {
            Grip::Point(n) => (n, None),
            Grip::Pull(n, side) => (n, Some(side)),
            Grip::Line(_) => return,
        };
        let Some(current) = self.world.in3d(drag.id).and_then(|is| is.line.as_deref()) else {
            return;
        };
        let mut line = if drag.is_new {
            current.clone()
        } else {
            (*drag.was).clone()
        };
        let pulls = drag.was.pulls(n);
        let Some(point) = line.points.get_mut(n) else {
            return;
        };
        let held = match side {
            Some(side) => along(point.at, pulls[side], 1.0),
            None => point.at,
        };
        let held = place.point(held);
        let by = if keys.shift && !drag.is_new {
            let ahead = view.screen_of(held).map_or(1.0, |(_, ahead)| ahead);
            [0.0, (drag.began.y - now.y) * view.units_a_point(ahead), 0.0]
        } else {
            let on = |at: Pos2| {
                let (from, way) = view.line(at);
                let far = (held[1] - from[1]) / way[1];
                (way[1].abs() > 1.0e-4 && far > 0.0).then(|| along(from, way, far))
            };
            let Some((from, to)) = on(drag.began).zip(on(now)) else {
                return;
            };
            along(to, from, -1.0)
        };
        let step = if keys.command || side.is_some() || drag.is_new {
            0.0
        } else {
            self.snapping.steps3().step
        };
        let to = [0, 1, 2].map(|k| {
            if by[k] == 0.0 {
                held[k]
            } else {
                stepped(held[k] + by[k], step)
            }
        });
        drag.moved = along(to, held, -1.0);
        let own = place.into_own(to);
        match side {
            _ if drag.is_new => {
                // As far on as it's dragged, and as far back the other way.
                let pull = along(own, point.at, -1.0);
                point.sharp = false;
                (point.before, point.after) = (Some(pull.map(|v| -v)), Some(pull));
            }
            None => point.at = own,
            Some(side) => {
                let pull = along(own, point.at, -1.0);
                let mut both = pulls;
                both[side] = pull;
                if !point.sharp {
                    let long = length(pull).max(1.0e-6);
                    let other = length(pulls[1 - side]);
                    both[1 - side] = pull.map(|v| -v / long * other);
                }
                (point.before, point.after) = (Some(both[0]), Some(both[1]));
            }
        }
        self.set_line3(drag.id, line);
    }

    /// Lets go of what's dragged, where it is: one undo step.
    pub(super) fn let_go_of_line3(&mut self) {
        let Some(drag) = self.line_tool.drag.take() else {
            return;
        };
        let what = match drag.grip {
            _ if drag.is_new => "Draw",
            Grip::Point(_) => "Move a point of",
            _ => "Bend",
        };
        let line = self.world.in3d(drag.id).and_then(|is| is.line.as_deref());
        if line != Some(&*drag.was) {
            self.keep_line3(drag.id, what);
        }
    }

    /// Lets every point of the line that's picked down on what's under it.
    fn lower_line3(&mut self) {
        let Some((id, place, line)) = self.line_picked3() else {
            return;
        };
        let mut line = line.clone();
        let mut left = 0;
        for point in &mut line.points {
            let at = place.point(point.at);
            let down = |from: f32| {
                let from = [at[0], at[1] + from, at[2]];
                self.world.met3(from, [0.0, -1.0, 0.0], Some(id))
            };
            // Under a hill, up to it.
            match down(0.01).or_else(|| down(500.0)) {
                Some(met) => point.at = place.into_own([at[0], met.at[1], at[2]]),
                None => left += 1,
            }
        }
        self.set_line3(id, line);
        self.keep_line3(id, "Let down");
        if left > 0 {
            self.message = Some(format!("{left} of its points have nothing under them"));
        }
    }

    /// The strip for the Line tool, over the tools at `foot`: the room it takes.
    pub(super) fn line_strip3(&mut self, ui: &mut egui::Ui, area: Rect, foot: f32) -> Rect {
        let line = self.line_picked3().map(|(_, _, line)| line);
        let picked = self.line_tool.picked;
        let point = line.zip(picked).and_then(|(line, n)| line.points.get(n));
        let sharp = point.map_or(self.line_tool.sharp, |point| point.sharp);
        let closed = line.is_some_and(|line| line.closed);
        let button = |icon, name, what, on| NamedButton {
            icon,
            name,
            key: None,
            what,
            on,
        };
        let bends = [
            button(
                Some(Icon::Bend),
                "Smooth",
                "The line bends through the point",
                !sharp,
            ),
            button(
                Some(Icon::Corners),
                "Sharp",
                "The line turns at once at the point",
                sharp,
            ),
        ];
        let does = [
            button(
                None,
                "Add a point",
                "One halfway on from the point picked. Or double-click the line",
                false,
            ),
            button(
                None,
                "Close it",
                "It goes on from its last point to its first",
                closed,
            ),
            button(
                None,
                "Down to the ground",
                "Lets every point down on what's under it",
                false,
            ),
        ];
        let id = "line strip";
        let (room, _, clicked) = tool_bar::named_bar(ui, area, foot, id, &[&bends, &does], 0.0);
        match clicked {
            Some(n @ (0 | 1)) => self.bend_point3(n == 1),
            Some(2) => {
                let bends = line_bends(self.line_picked3().map(|(_, _, line)| line));
                if bends == 0 {
                    self.message = Some("Click two points first: one goes in between".into());
                } else {
                    let after = picked.unwrap_or(0).min(bends - 1);
                    self.put_in_point3(after as f32 + 0.5);
                }
            }
            Some(3) => {
                self.line_tool.draws = false;
                let what = if closed { "Open" } else { "Close" };
                self.change_line3(what, |line| line.closed = !line.closed);
            }
            Some(_) => self.lower_line3(),
            None => {}
        }
        room
    }

    /// Has the picked point turn at once or bend, or those put down next if none's picked.
    fn bend_point3(&mut self, sharp: bool) {
        self.line_tool.sharp = sharp;
        let Some(n) = self.line_tool.picked else {
            return;
        };
        let what = if sharp { "Sharpen" } else { "Smooth" };
        self.change_line3(what, |line| {
            if let Some(point) = line.points.get_mut(n) {
                *point = Point3 {
                    at: point.at,
                    sharp,
                    ..Point3::default()
                };
            }
        });
    }

    /// What the mouse does with the Line tool now.
    pub(super) fn line_hints3(&self) -> &'static [(&'static str, &'static str)] {
        if self.line_picked3().is_none() {
            return &[
                ("Click", "puts a point"),
                ("Drag", "bends it there"),
                ("Esc", "stop"),
            ];
        }
        if self.line_tool.draws {
            return &[
                ("Click", "puts a point"),
                ("Drag", "bends it there"),
                ("Click the first", "closes it"),
                ("Esc", "stops there"),
            ];
        }
        &[
            ("Drag a point", "moves it"),
            ("Shift", "up and down"),
            ("Double-click the line", "a point in it"),
            ("Delete", "takes the point"),
        ]
    }

    /// The bits of lines with nothing along them, as they're seen.
    fn bare_lines3<'a>(
        &'a self,
        view: &'a View3,
    ) -> impl Iterator<Item = (EntityId, [Pos2; 2])> + 'a {
        let all = self.world.having(game::kinds::Kind::Line3).into_iter();
        let bare = all.filter(|id| !self.world.hidden(*id)).filter_map(|id| {
            let line = self.world.in3d(id)?.line.as_deref()?;
            let is_bare = line.along.is_empty();
            is_bare.then(|| Some((id, self.world.place3(id)?, self.world.laid3(id)?)))?
        });
        bare.flat_map(move |(id, place, laid)| {
            let seen = |at: V3| Some(view.screen_of(place.point(at))?.0);
            let ends = laid.stops.windows(2);
            let ends = ends.filter_map(|two| Some((id, [seen(two[0].at)?, seen(two[1].at)?])));
            ends.collect::<Vec<_>>()
        })
    }

    /// Which line with nothing along it the window point `at` is on.
    pub(super) fn under_bare_line3(&self, view: &View3, at: Pos2) -> Option<EntityId> {
        let near = |(_, [a, b]): &(EntityId, [Pos2; 2])| off_line(at, *a, *b) < NEAR_LINE;
        self.bare_lines3(view).find(near).map(|(id, _)| id)
    }

    /// The line that's picked, its points and what pulls the one picked: only the line
    /// while the tool isn't in hand.
    pub(super) fn draw_the_line3(&self, ui: &egui::Ui, view: &View3) {
        let painter = ui.painter().with_clip_rect(view.picture);
        for (id, ends) in self.bare_lines3(view) {
            let ink = if self.hovered == Some(id) {
                colour::TEXT_BODY
            } else {
                colour::TEXT_BODY.gamma_multiply(0.5)
            };
            painter.line_segment(ends, Stroke::new(1.5, ink));
        }
        let Some((_, place, line)) = self.line_picked3().filter(|_| !self.running()) else {
            return;
        };
        let on = self.draws_lines3();
        let ink = if on {
            colour::ACCENT
        } else {
            colour::ACCENT.gamma_multiply(0.7)
        };
        let laid = line.laid(self.world.shells());
        let screen = |own: V3| view.screen_of(place.point(own)).map(|(at, _)| at);
        for two in laid.stops.windows(2) {
            match screen(two[0].at).zip(screen(two[1].at)) {
                Some((a, b)) if on => {
                    painter.line_segment([a, b], Stroke::new(2.5, ink));
                }
                _ => {
                    let ends = [two[0].at, two[1].at].map(|at| place.point(at));
                    line3(&painter, view, ends, ink);
                }
            }
        }
        if !on {
            return;
        }
        let dot = |at: Pos2, ink: Color32, wide: f32| {
            let edge = Stroke::new(1.0, colour::VIEWPORT);
            let room = Rect::from_center_size(at, vec2(wide, wide));
            painter.rect(room, 1.0, ink, edge, egui::StrokeKind::Outside);
        };
        let tool = &self.line_tool;
        for (n, point) in line.points.iter().enumerate() {
            let Some(at) = screen(point.at) else {
                continue;
            };
            let is_picked = tool.picked == Some(n);
            if is_picked {
                for (side, pull) in line.pulls(n).into_iter().enumerate() {
                    let end = screen(along(point.at, pull, 1.0));
                    if let Some(end) = end.filter(|_| length(pull) > 1.0e-3) {
                        let lit = tool.over == Some(Grip::Pull(n, side));
                        let ink = if lit { Color32::WHITE } else { PULL };
                        painter.line_segment([at, end], Stroke::new(1.5, PULL));
                        painter.circle(end, 5.0, ink, Stroke::new(1.0, colour::VIEWPORT));
                    }
                }
            }
            let lit = tool.over == Some(Grip::Point(n));
            let ink = if is_picked || lit {
                Color32::WHITE
            } else {
                colour::ACCENT
            };
            dot(
                at,
                ink,
                if n == 0 && tool.draws && lit {
                    13.0
                } else {
                    9.0
                },
            );
        }
        let at = ui.input(|i| i.pointer.latest_pos());
        if let Some((Grip::Line(_), at)) = tool.over.zip(at) {
            painter.circle_filled(at, 4.0, Color32::WHITE);
        }
        let drag = tool.drag.as_ref().filter(|drag| drag.moved != [0.0; 3]);
        if let Some((drag, at)) = drag.zip(at) {
            let words = match drag.grip {
                Grip::Point(_) if !drag.is_new => moved_words(drag.moved),
                _ => format!("{} m", plain(length(drag.moved))),
            };
            words_at(ui, &painter, at + vec2(16.0, 22.0), &words, true);
        } else if tool.draws
            && tool.over.is_none()
            && let Some((last, at)) = line.points.last().zip(at)
            && view.picture.contains(at)
            && !ui.input(|i| i.pointer.any_down())
        {
            // Where the next click's point goes on to.
            let but = self.edited_line3();
            let free = ui.input(|i| i.modifiers.command);
            if let Some(to) = self.lands3(view, at, but, free) {
                let from = if tool.picked == Some(0) && line.points.len() > 1 {
                    line.points[0].at
                } else {
                    last.at
                };
                let quiet = colour::ACCENT.gamma_multiply(0.5);
                line3(&painter, view, [place.point(from), to], quiet);
                let far = length(along(to, place.point(from), -1.0));
                if far > 0.01 {
                    let words = format!("{} m", plain(far));
                    words_at(ui, &painter, at + vec2(16.0, 22.0), &words, false);
                }
            }
        }
    }
}

fn line_bends(line: Option<&Line3>) -> usize {
    line.map_or(0, Line3::bends)
}

#[cfg(test)]
#[path = "line_tool3d_tests.rs"]
mod tests;
