//! Changing what's picked in a 3D level by hand: Move's arrows, squares and
//! dot, Turn's rings, Size's dots on a shape's sides, the line down to what's
//! under it, and where moved things land. Each drag is one undo step.

use super::Editor;
use super::joint_handles3d::{self, Joint3, JointGrip};
use super::selection;
use super::transform_tools::Tool;
use super::view3d::{View3, axis_colour};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, mix, size, text};
use crate::ui::tool_bar::{ToolButton, tool_bar};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Shape, Stroke, vec2};
use game::in3d::{In3d, Is3, Place3, SIZES, Shape3, Turn3, V3, along, cross, dot, length};
use game::joints::Joint;
use game::world::EntityId;

/// How long an arrow is, where a square lies along two of them, how big a ring
/// and the dots are, and how near the mouse must be, in points.
const ARROW: f32 = 78.0;
const SQUARE: [f32; 2] = [20.0, 38.0];
const RING: f32 = 66.0;
const DOT: f32 = 4.0;
const NEAR: f32 = 7.0;
/// How far off a shape's side its dot is, in points.
const OFF: f32 = 18.0;
/// How many straight pieces a ring is drawn with.
const PIECES: usize = 72;
/// An arrow, a square or a ring seen nearer to end or edge on isn't there.
const EDGE_ON: f32 = 0.12;
/// How many points up or down double, or halve, the size.
const DOUBLES: f32 = 120.0;
/// The least and the most something's size is.
const SIZE: [f32; 2] = [0.01, 1000.0];
/// How far off the ground something must be for the line down to show.
const OFF_THE_GROUND: f32 = 0.02;

/// Something to take hold of; numbers are axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Handle3 {
    /// An arrow: along an axis.
    Along(usize),
    /// A square: anywhere but along this axis.
    Across(usize),
    /// The dot, or the thing itself: over the level, at its own height.
    Over,
    /// A ring: about an axis.
    About(usize),
    /// A dot on a shape's side: how much it measures that way.
    Side(usize),
    /// The dot in the middle: its whole size.
    Whole,
    /// A drawn shape's corner.
    Corner(usize),
    /// The dot between a corner and the next: a new corner.
    Between(usize),
    /// An end of its joint, or how far that goes.
    Joint(JointGrip),
}

impl Handle3 {
    /// Whether it changes the shape itself.
    fn is_of_shape(self) -> bool {
        matches!(self, Self::Side(_) | Self::Corner(_) | Self::Between(_))
    }
}

/// A handle being dragged.
#[derive(Debug, Clone)]
pub(super) struct Drag3 {
    handle: Handle3,
    /// Each thing dragged, as it stood in the world.
    starts: Vec<(EntityId, Place3)>,
    /// The shape dragged by a side or a corner, as it was.
    was: Option<Shape3>,
    /// The joint dragged by one of its ends, as it was and as it was seen.
    joint: Option<(Box<Joint>, Joint3)>,
    /// Where the handles were, and the flat the mouse is followed on.
    pivot: V3,
    flat: V3,
    /// Where on it the drag began, and where in the window.
    from: V3,
    pressed: Pos2,
    /// What's come of it, in words.
    words: String,
}

/// Where moved things land, and how far apart the grid's lines are, in a 3D
/// level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Steps3 {
    /// How far apart the places moved things land on are: 0 for anywhere.
    pub(super) step: f32,
    /// How far apart the turns things land on are, in degrees: 0 for any.
    pub(super) turns: f32,
}

/// `value` on the nearest `step`: as it is for none.
pub(super) fn stepped(value: f32, step: f32) -> f32 {
    if step > 0.0 {
        // From -0 to 0 as well.
        (value / step).round() * step + 0.0
    } else {
        value
    }
}

/// The way of `axis` in the world.
fn axis_way(axis: usize) -> V3 {
    [0, 1, 2].map(|n| if n == axis { 1.0 } else { 0.0 })
}

/// Where the line from `from` along `way` crosses the flat through `on` facing
/// `out`.
fn crosses((from, way): (V3, V3), on: V3, out: V3) -> Option<V3> {
    let towards = dot(way, out);
    if towards.abs() < 1.0e-5 {
        return None;
    }
    let far = dot(along(on, from, -1.0), out) / towards;
    (far > 0.0 && far < 1.0e5).then(|| along(from, way, far))
}

/// How far `at` is from the line between `a` and `b`.
pub(super) fn off_line(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let (by, to) = (b - a, at - a);
    let share = (to.dot(by) / by.length_sq().max(1.0e-6)).clamp(0.0, 1.0);
    (a + by * share).distance(at)
}

/// `metres` without what isn't needed after the point.
pub(super) fn plain(metres: f32) -> String {
    let rounded = (metres * 100.0).round() / 100.0;
    format!("{}", rounded + 0.0)
}

/// How far something's moved, in words: "1.25 m up, 0.5 m left".
pub(super) fn moved_words(by: V3) -> String {
    let ways = [("right", "left"), ("up", "down"), ("forward", "back")];
    let said: Vec<String> = ways
        .into_iter()
        .zip(by)
        .filter(|(_, by)| by.abs() >= 0.005)
        .map(|((more, less), by)| {
            let way = if by > 0.0 { more } else { less };
            format!("{} m {way}", plain(by.abs()))
        })
        .collect();
    if said.is_empty() {
        "Not moved".to_string()
    } else {
        said.join(", ")
    }
}

/// The handles round what's picked, as they're seen.
struct Seen3<'a> {
    view: &'a View3,
    /// Where they are, there in the window, and how many units a point is.
    at: V3,
    middle: Pos2,
    unit: f32,
    /// The way from the eye to them.
    looking: V3,
    tool: Tool,
    /// The one shape picked alone, and where it stands.
    shape: Option<(Place3, &'a Shape3)>,
    /// The joint of the one picked alone.
    joint: Option<Joint3>,
}

impl Seen3<'_> {
    fn on_screen(&self, at: V3) -> Option<Pos2> {
        self.view.screen_of(at).map(|(at, _)| at)
    }

    /// Whether the tool in hand has arrows, or rings.
    fn has(&self, rings: bool) -> bool {
        matches!(
            (self.tool, rings),
            (Tool::Transform, _) | (Tool::Move, false) | (Tool::Turn, true)
        )
    }

    /// An arrow's two ends, unless it's seen from its end.
    fn arrow(&self, axis: usize) -> Option<[Pos2; 2]> {
        let way = axis_way(axis);
        if dot(way, self.looking).abs() > 1.0 - EDGE_ON * EDGE_ON {
            return None;
        }
        let far = |points: f32| self.on_screen(along(self.at, way, points * self.unit));
        Some([far(DOT + 4.0)?, far(ARROW)?])
    }

    /// The corners of the square facing along `axis`.
    fn square(&self, axis: usize) -> Option<[Pos2; 4]> {
        if self.tool != Tool::Move || dot(axis_way(axis), self.looking).abs() < EDGE_ON {
            return None;
        }
        let [a, b] = [(axis + 1) % 3, (axis + 2) % 3].map(axis_way);
        let corner = |x: usize, y: usize| {
            let across = along(self.at, a, SQUARE[x] * self.unit);
            self.on_screen(along(across, b, SQUARE[y] * self.unit))
        };
        Some([corner(0, 0)?, corner(1, 0)?, corner(1, 1)?, corner(0, 1)?])
    }

    /// The ring about `axis`: each piece's two ends, and whether it's on the
    /// near side.
    fn ring(&self, axis: usize) -> Vec<([Pos2; 2], bool)> {
        let way = axis_way(axis);
        let [a, b] = [(axis + 1) % 3, (axis + 2) % 3].map(axis_way);
        let edge_on = dot(way, self.looking).abs() < 0.02;
        let corner = |n: usize| {
            let turn = std::f32::consts::TAU * (n % PIECES) as f32 / PIECES as f32;
            let out = along(a.map(|v| v * turn.cos()), b, turn.sin());
            let at = self.on_screen(along(self.at, out, RING * self.unit));
            at.map(|at| (at, edge_on || dot(out, self.looking) < 0.05))
        };
        (0..PIECES)
            .filter_map(|n| {
                let ((one, near), (other, _)) = corner(n).zip(corner(n + 1))?;
                Some(([one, other], near))
            })
            .collect()
    }

    /// The dot on the shape's side along `axis`, and the middle it grows from.
    fn side(&self, axis: usize) -> Option<[Pos2; 2]> {
        let (place, shape) = self.shape.filter(|_| self.tool == Tool::Size)?;
        let [from, to] = side_ends(&place, shape.size, axis);
        // A little off the side, so a thin shape's dots don't lie on each other.
        let to = along(to, place.turn.0[axis], OFF * self.unit);
        Some([self.on_screen(from)?, self.on_screen(to)?])
    }

    /// The corners of a drawn shape, on its top: each, and the dot between it
    /// and the next.
    fn corners(&self) -> Vec<[Option<Pos2>; 2]> {
        let drawn = self
            .shape
            .filter(|(_, shape)| self.tool == Tool::Size && shape.is == Is3::Drawn);
        let Some((place, shape)) = drawn else {
            return Vec::new();
        };
        let all = shape.corners();
        let top = |[x, z]: [f32; 2]| self.on_screen(place.point([x, shape.size[1], z]));
        (0..all.len())
            .map(|n| {
                let (a, b) = (all[n], all[(n + 1) % all.len()]);
                [top(a), top([0, 1].map(|i| 0.5 * (a[i] + b[i])))]
            })
            .collect()
    }

    /// What there is of its joint to take hold of, and where in the window.
    fn grips(&self) -> Vec<(JointGrip, Pos2)> {
        let grips = self.joint.iter().flat_map(Joint3::grips);
        grips
            .filter_map(|(grip, at)| Some((grip, self.on_screen(at)?)))
            .collect()
    }

    /// The handle under the window point `at`.
    fn under(&self, at: Pos2) -> Option<Handle3> {
        if self.tool == Tool::Select {
            return None;
        }
        let near = |spot: Option<Pos2>| spot.is_some_and(|spot| spot.distance(at) <= DOT + 3.0);
        // Last drawn, first taken; but where they lie on the middle, that's it.
        let grips = self.grips().into_iter().rev();
        let mut grips = grips.filter(|(_, spot)| spot.distance(self.middle) > DOT);
        if let Some((grip, _)) = grips.find(|(_, spot)| near(Some(*spot))) {
            return Some(Handle3::Joint(grip));
        }
        let corners = self.corners();
        if let Some(n) = corners.iter().position(|[corner, _]| near(*corner)) {
            return Some(Handle3::Corner(n));
        }
        if let Some(n) = corners.iter().position(|[_, between]| near(*between)) {
            return Some(Handle3::Between(n));
        }
        for axis in 0..3 {
            if self
                .side(axis)
                .is_some_and(|[_, to]| to.distance(at) <= DOT + 3.0)
            {
                return Some(Handle3::Side(axis));
            }
        }
        if self.tool != Tool::Turn && self.middle.distance(at) <= DOT + 3.0 {
            return Some(if self.tool == Tool::Size {
                Handle3::Whole
            } else {
                Handle3::Over
            });
        }
        if self.has(false) {
            let near = (0..3)
                .filter_map(|axis| {
                    let [a, b] = self.arrow(axis)?;
                    Some((axis, off_line(at, a, b)))
                })
                .filter(|(_, off)| *off <= NEAR)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((axis, _)) = near {
                return Some(Handle3::Along(axis));
            }
            for axis in 0..3 {
                if self.square(axis).is_some_and(|four| holds(&four, at)) {
                    return Some(Handle3::Across(axis));
                }
            }
        }
        if self.has(true) {
            let near = (0..3)
                .flat_map(|axis| self.ring(axis).into_iter().map(move |piece| (axis, piece)))
                .filter(|(_, (_, near))| *near)
                .map(|(axis, ([a, b], _))| (axis, off_line(at, a, b)))
                .filter(|(_, off)| *off <= NEAR)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((axis, _)) = near {
                return Some(Handle3::About(axis));
            }
        }
        None
    }
}

/// The middle a shape's side along `axis` grows from, and the middle of the
/// side: up from its foot, the others from its middle.
fn side_ends(place: &Place3, [w, h, d]: V3, axis: usize) -> [V3; 2] {
    let ends = match axis {
        0 => [[0.0, h / 2.0, 0.0], [w / 2.0, h / 2.0, 0.0]],
        1 => [[0.0; 3], [0.0, h, 0.0]],
        _ => [[0.0, h / 2.0, 0.0], [0.0, h / 2.0, d / 2.0]],
    };
    ends.map(|own| place.point(own))
}

/// Whether `at` is inside the four corners, going round.
fn holds(four: &[Pos2; 4], at: Pos2) -> bool {
    let sides = (0..4).map(|n| {
        let (a, b) = (four[n], four[(n + 1) % 4]);
        (b - a).x * (at - a).y - (b - a).y * (at - a).x
    });
    let (mut more, mut less) = (false, false);
    for side in sides {
        more |= side > 0.0;
        less |= side < 0.0;
    }
    more != less
}

impl Editor {
    /// Where the handles are: where the one picked stands, or in the middle of
    /// several.
    fn handles_at3(&self) -> Option<V3> {
        let ids = self.selection.ids();
        if let [one] = ids {
            return self.world.place3(*one).map(|p| p.at);
        }
        let all: Vec<V3> = ids
            .iter()
            .filter_map(|id| Some(self.world.place3(*id)?.at))
            .collect();
        let n = all.len() as f32;
        (n > 0.0).then(|| [0, 1, 2].map(|i| all.iter().map(|at| at[i]).sum::<f32>() / n))
    }

    fn seen3<'a>(&'a self, view: &'a View3) -> Option<Seen3<'a>> {
        let at = self.handles_at3()?;
        let (middle, ahead) = view.screen_of(at)?;
        let off = along(at, view.eye.at, -1.0);
        let shape = match self.selection.ids() {
            [one] => self
                .world
                .place3(*one)
                .zip(self.world.in3d(*one).and_then(|is| is.shape.as_ref())),
            _ => None,
        };
        let joint = match self.selection.ids() {
            [one] => Joint3::of(&self.world, *one),
            _ => None,
        };
        Some(Seen3 {
            view,
            at,
            middle,
            unit: view.units_a_point(ahead),
            looking: off.map(|v| v / length(off).max(1.0e-6)),
            tool: self.tool,
            shape,
            joint,
        })
    }

    /// The left button on a handle, or on what's picked: drags it. Whether the
    /// mouse is the handles' now.
    pub(super) fn drag_handles3(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
    ) -> bool {
        use egui::PointerButton::Primary;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        if self.dragged3.is_none() {
            self.over_handle3 = pointer
                .filter(|_| response.hovered())
                .and_then(|at| self.seen3(view)?.under(at));
            if self.over_handle3.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if response.drag_started_by(Primary)
            && !ui.input(|i| i.modifiers.alt)
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            self.dragged3 = self.take_hold3(view, at);
        }
        let Some(mut drag) = self.dragged3.take() else {
            return self.over_handle3.is_some();
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.put_back3(&drag);
            // Held on still, the button no longer drags anything.
            self.over_handle3 = None;
            return true;
        }
        let free = ui.input(|i| i.modifiers.command);
        if let Some(now) = pointer
            && response.dragged_by(Primary)
        {
            self.drag_to3(&mut drag, view, now, free);
        }
        if response.drag_stopped_by(Primary) || !ui.input(|i| i.pointer.primary_down()) {
            self.let_go3(&drag);
        } else {
            self.dragged3 = Some(drag);
        }
        true
    }

    /// Takes hold of the handle at `at`, or of what's picked there.
    fn take_hold3(&self, view: &View3, at: Pos2) -> Option<Drag3> {
        let seen = self.seen3(view)?;
        let on_it = || {
            let id = self.under3(view, at)?;
            let moves = matches!(self.tool, Tool::Move | Tool::Transform);
            (moves && self.is_picked3(id)).then_some(Handle3::Over)
        };
        let on_handle = seen.under(at);
        let handle = on_handle.or_else(on_it)?;
        let starts: Vec<(EntityId, Place3)> = selection::tops(&self.world, self.selection.ids())
            .into_iter()
            .filter(|id| self.world.get(*id).is_some_and(|e| !e.in_copy))
            .filter_map(|id| Some((id, self.world.place3(id)?)))
            .collect();
        if starts.is_empty() {
            return None;
        }
        let line = view.line(at);
        // Facing the eye, but for the way it's dragged along.
        let facing = |way: V3| {
            let left = along(seen.looking, way, -dot(seen.looking, way));
            left.map(|v| v / length(left).max(1.0e-6))
        };
        let mut pivot = seen.at;
        let flat = match handle {
            Handle3::Along(axis) => facing(axis_way(axis)),
            Handle3::Across(axis) | Handle3::About(axis) => axis_way(axis),
            Handle3::Side(axis) => {
                let (place, shape) = seen.shape?;
                pivot = side_ends(&place, shape.size, axis)[0];
                facing(place.turn.0[axis])
            }
            // By the thing itself: at the height it's held.
            Handle3::Over if on_handle.is_none() => {
                if let Some(met) = self.world.met3(line.0, line.1, None) {
                    pivot = met.at;
                }
                [0.0, 1.0, 0.0]
            }
            Handle3::Over => [0.0, 1.0, 0.0],
            Handle3::Whole => seen.looking,
            Handle3::Corner(_) | Handle3::Between(_) => {
                let (place, shape) = seen.shape?;
                pivot = place.point([0.0, shape.size[1], 0.0]);
                place.turn.0[1]
            }
            Handle3::Joint(grip) => {
                let (at, out) = seen.joint.as_ref()?.flat(grip, seen.looking)?;
                pivot = at;
                out
            }
        };
        // Level with the eye, the ground gives nothing to follow.
        let flat = if handle == Handle3::Over && dot(line.1, flat).abs() < EDGE_ON {
            seen.looking
        } else {
            flat
        };
        let first = starts[0].0;
        Some(Drag3 {
            handle,
            starts,
            was: seen.shape.map(|(_, shape)| shape.clone()),
            joint: matches!(handle, Handle3::Joint(_))
                .then(|| {
                    let joint = self.world.get(first)?.joint.clone()?;
                    Some((joint, seen.joint?))
                })
                .flatten(),
            pivot,
            flat,
            from: crosses(line, pivot, flat)?,
            pressed: at,
            words: String::new(),
        })
    }

    /// Moves, turns or sizes what `drag` holds to where the mouse is `now`;
    /// `free` of the steps things land on.
    fn drag_to3(&mut self, drag: &mut Drag3, view: &View3, now: Pos2, free: bool) {
        let Some(to) = crosses(view.line(now), drag.pivot, drag.flat) else {
            return;
        };
        let steps = if free {
            Steps3 {
                step: 0.0,
                turns: 0.0,
            }
        } else {
            self.snapping.steps3()
        };
        let by = along(to, drag.from, -1.0);
        match drag.handle {
            Handle3::Along(axis) => self.move3(drag, |n| n == axis, by, steps.step),
            Handle3::Across(axis) => self.move3(drag, |n| n != axis, by, steps.step),
            Handle3::Over => {
                // Followed on what faces the eye, up and down too.
                let any = drag.flat[1] != 1.0;
                self.move3(drag, |n| any || n != 1, by, steps.step);
            }
            Handle3::About(axis) => {
                let (a, b) = (
                    along(drag.from, drag.pivot, -1.0),
                    along(to, drag.pivot, -1.0),
                );
                let way = axis_way(axis);
                let turned = dot(way, cross(a, b)).atan2(dot(a, b)).to_degrees();
                self.turn3(drag, axis, stepped(turned, steps.turns));
            }
            Handle3::Side(axis) => self.measure3(drag, axis, to, steps.step),
            Handle3::Joint(grip) => {
                if let Some((was, shown)) = &drag.joint {
                    let id = drag.starts[0].0;
                    // From where it was, however the mouse took hold of it.
                    let to = along(drag.pivot, by, 1.0);
                    let of = (shown, was.as_ref());
                    drag.words = joint_handles3d::drag(&mut self.world, id, of, grip, to, steps);
                }
            }
            Handle3::Corner(n) => self.draw3_corner(drag, n, false, to, steps.step),
            Handle3::Between(n) => self.draw3_corner(drag, n + 1, true, to, steps.step),
            Handle3::Whole => {
                let grown = 2.0f32.powf((drag.pressed.y - now.y) / DOUBLES);
                let grown = if free {
                    grown
                } else {
                    stepped(grown, 0.05).max(0.05)
                };
                for (id, start) in &drag.starts {
                    let size = (start.size * grown).clamp(SIZE[0], SIZE[1]);
                    let off = along(start.at, drag.pivot, -1.0);
                    let at = along(drag.pivot, off, size / start.size);
                    self.world.put3(*id, &Place3 { at, size, ..*start });
                }
                drag.words = format!("{} times as big", plain(grown));
            }
        }
    }

    /// Moves what `drag` holds `by` that much along the axes `on` says, the
    /// first of them landing on the `step`s.
    fn move3(&mut self, drag: &mut Drag3, on: impl Fn(usize) -> bool, by: V3, step: f32) {
        let first = drag.starts[0].1.at;
        let by = [0, 1, 2].map(|n| {
            if on(n) {
                stepped(first[n] + by[n], step) - first[n]
            } else {
                0.0
            }
        });
        for (id, start) in &drag.starts {
            let at = along(start.at, by, 1.0);
            self.world.put3(*id, &Place3 { at, ..*start });
        }
        drag.words = moved_words(by);
    }

    /// Turns what `drag` holds round the handles.
    fn turn3(&mut self, drag: &mut Drag3, axis: usize, degrees: f32) {
        let turn = Turn3::about(axis_way(axis), degrees);
        for (id, start) in &drag.starts {
            let off = along(start.at, drag.pivot, -1.0);
            let turned = Place3 {
                at: along(drag.pivot, turn.turn(off), 1.0),
                turn: turn.then(&start.turn),
                size: start.size,
            };
            self.world.put3(*id, &turned);
        }
        drag.words = format!("{}° about {}", plain(degrees), ["X", "Y", "Z"][axis]);
    }

    /// Has the shape `drag` holds measure as much more along its own `axis` as
    /// the mouse went, to `to`.
    fn measure3(&mut self, drag: &mut Drag3, axis: usize, to: V3, step: f32) {
        let (id, start) = drag.starts[0];
        let far = dot(along(to, drag.from, -1.0), start.turn.0[axis]) / start.size;
        let share = if axis == 1 { 1.0 } else { 2.0 };
        let Some(mut shape) = drag.was.clone() else {
            return;
        };
        let measures =
            stepped(shape.size[axis] + far * share, step).clamp(SIZES[0].max(step), SIZES[1]);
        shape.size[axis] = measures;
        self.keep_shape3(id, shape);
        let way = ["wide", "high", "deep"][axis];
        drag.words = format!("{} m {way}", plain(measures * start.size));
    }

    /// Has `id` be the shape `shape`.
    fn keep_shape3(&mut self, id: EntityId, shape: Shape3) {
        let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
        if let Some(own) = is.and_then(|is| is.shape.as_mut()) {
            *own = shape;
        }
    }

    /// Puts the corner `n` of the shape `drag` holds, a new one if `is_new`,
    /// where the mouse is, at `to`: left as it was where it can't be.
    fn draw3_corner(&mut self, drag: &mut Drag3, n: usize, is_new: bool, to: V3, step: f32) {
        let (id, start) = drag.starts[0];
        let Some(mut shape) = drag.was.clone() else {
            return;
        };
        let mut corners = shape.corners();
        if is_new {
            corners.insert(n, [0.0; 2]);
        }
        let [x, _, z] = start.into_own(to).map(|v| stepped(v, step));
        corners[n] = [x, z];
        shape.draw(&corners);
        let is = In3d {
            shape: Some(shape),
            ..In3d::default()
        };
        if let Some(why) = game::in3d::problem(&is) {
            drag.words = why;
            return;
        }
        if let Some(shape) = is.shape {
            self.keep_shape3(id, shape);
        }
        drag.words = format!("{} m right, {} m forward", plain(x), plain(z));
    }

    /// Takes away the corner of a drawn shape under the window point `at`:
    /// whether there was one.
    pub(super) fn take_corner3(&mut self, view: &View3, at: Pos2) -> bool {
        let under = self.seen3(view).and_then(|seen| seen.under(at));
        let (Some(Handle3::Corner(n)), [id]) = (under, self.selection.ids()) else {
            return false;
        };
        let id = *id;
        let shape = self.world.in3d(id).and_then(|is| is.shape.clone());
        let Some(mut shape) = shape.filter(|_| !self.world.get(id).is_some_and(|e| e.in_copy))
        else {
            return true;
        };
        let mut corners = shape.corners();
        corners.remove(n);
        shape.draw(&corners);
        let is = In3d {
            shape: Some(shape),
            ..In3d::default()
        };
        if corners.len() < 3 || game::in3d::problem(&is).is_some() {
            self.message = Some("Its other corners need that one".into());
            return true;
        }
        if let Some(shape) = is.shape {
            self.keep_shape3(id, shape);
        }
        let step = selection::step_name(&self.world, "Take a corner from", &[id]);
        self.commit(&step);
        self.message = Some(step);
        true
    }

    /// Puts what `drag` held back as it was.
    fn put_back3(&mut self, drag: &Drag3) {
        for (id, start) in &drag.starts {
            self.world.put3(*id, start);
        }
        if let (true, Some(was)) = (drag.handle.is_of_shape(), &drag.was) {
            self.keep_shape3(drag.starts[0].0, was.clone());
        }
        if let Some((was, _)) = &drag.joint
            && let Some(entity) = self.world.get_mut(drag.starts[0].0)
        {
            entity.joint = Some(was.clone());
        }
    }

    /// Lets go of what `drag` held: a step to undo, if anything changed.
    pub(super) fn let_go3(&mut self, drag: &Drag3) {
        let shape = self.world.in3d(drag.starts[0].0);
        let shape = shape.and_then(|is| is.shape.as_ref());
        let measured = drag.handle.is_of_shape() && shape != drag.was.as_ref();
        let joint = self.world.get(drag.starts[0].0).map(|e| &e.joint);
        let joined = drag
            .joint
            .as_ref()
            .is_some_and(|(was, _)| joint.is_some_and(|now| now.as_ref() != Some(was)));
        let changed = measured
            || joined
            || drag
                .starts
                .iter()
                .any(|(id, start)| self.world.place3(*id).is_some_and(|now| now != *start));
        if !changed {
            return;
        }
        let what = match drag.handle {
            Handle3::Along(_) | Handle3::Across(_) | Handle3::Over => "Move",
            Handle3::About(_) => "Turn",
            Handle3::Side(_) | Handle3::Whole => "Resize",
            Handle3::Corner(_) | Handle3::Between(_) => "Draw",
            Handle3::Joint(_) => "Join",
        };
        let ids: Vec<EntityId> = drag.starts.iter().map(|(id, _)| *id).collect();
        let name = |id| self.world.get(id).map_or("It", |e| e.name.as_str());
        let step = match drag.handle {
            Handle3::Joint(JointGrip::Own | JointGrip::There) => {
                format!("Move {}'s joint", name(ids[0]))
            }
            Handle3::Joint(_) => format!("Change how far {}'s joint goes", name(ids[0])),
            _ => selection::step_name(&self.world, what, &ids),
        };
        self.commit(&step);
        self.message = Some(step);
    }

    /// Whether `id`, or something it's under, is picked.
    fn is_picked3(&self, id: EntityId) -> bool {
        super::view3d::is_picked(&self.world, &self.selection, id)
    }

    /// Stands each thing picked on what's under it; one undo step.
    pub(super) fn put_down3(&mut self) {
        let ids = selection::tops(&self.world, self.selection.ids());
        if ids.is_empty() {
            return;
        }
        let mut moved = Vec::new();
        for id in ids {
            let Some((place, met)) = self.world.place3(id).zip(self.world.below3(id)) else {
                continue;
            };
            if (place.at[1] - met.at[1]).abs() > 1.0e-5 {
                self.world.put3(
                    id,
                    &Place3 {
                        at: met.at,
                        ..place
                    },
                );
                moved.push(id);
            }
        }
        if moved.is_empty() {
            self.message =
                Some("There's nothing under it to stand on, or it stands already".into());
            return;
        }
        let step = selection::step_name(&self.world, "Put down", &moved);
        self.commit(&step);
        self.message = Some(step);
    }
}

/// Drawing them.
impl Editor {
    /// The handles, the line down to what's under it, and what a drag has done.
    pub(super) fn draw_handles3(&self, ui: &egui::Ui, view: &View3) {
        let painter = ui.painter_at(view.picture);
        if self.brushed3().is_some() {
            self.draw_brush3(ui, &painter, view);
            return;
        }
        self.line_down3(ui, &painter, view);
        let Some(seen) = self.seen3(view) else {
            return;
        };
        if seen.tool == Tool::Select {
            return;
        }
        let held = self.dragged3.as_ref().map(|d| d.handle);
        let lit = held.or(self.over_handle3);
        let ink = |handle: Handle3, own: Color32| {
            if lit == Some(handle) {
                colour::PIVOT
            } else {
                own
            }
        };
        if seen.has(true) {
            for axis in 0..3 {
                let own = ink(Handle3::About(axis), axis_colour(axis));
                for (ends, near) in seen.ring(axis) {
                    let shown = if near { own } else { own.gamma_multiply(0.25) };
                    painter.line_segment(ends, Stroke::new(1.5, shown));
                }
            }
        }
        if seen.has(false) {
            for axis in 0..3 {
                if let Some(four) = seen.square(axis) {
                    let own = ink(Handle3::Across(axis), axis_colour(axis));
                    painter.add(Shape::convex_polygon(
                        four.to_vec(),
                        own.gamma_multiply(0.25),
                        Stroke::new(1.0, own),
                    ));
                }
            }
            for axis in 0..3 {
                if let Some([a, b]) = seen.arrow(axis) {
                    let own = ink(Handle3::Along(axis), axis_colour(axis));
                    painter.line_segment([a, b], Stroke::new(1.5, own));
                    let way = (b - a).normalized();
                    let side = way.rot90() * 3.5;
                    let tip = vec![b + way * 12.0, b + side, b - side];
                    painter.add(Shape::convex_polygon(tip, own, Stroke::NONE));
                }
            }
        }
        for axis in 0..3 {
            if let Some([a, b]) = seen.side(axis) {
                let own = ink(Handle3::Side(axis), axis_colour(axis));
                painter.line_segment([a, b], Stroke::new(1.0, own.gamma_multiply(0.6)));
                let round = Stroke::new(1.0, colour::VIEWPORT);
                let room = Rect::from_center_size(b, egui::Vec2::splat(2.0 * DOT));
                painter.rect(room, 0.0, own, round, egui::StrokeKind::Outside);
            }
        }
        self.draw_corners3(&painter, &seen, ink);
        for (grip, at) in seen.grips() {
            let own = ink(Handle3::Joint(grip), colour::JOINT);
            painter.circle(at, DOT, own, Stroke::new(1.0, colour::VIEWPORT));
        }
        if seen.tool != Tool::Turn {
            let handle = if seen.tool == Tool::Size {
                Handle3::Whole
            } else {
                Handle3::Over
            };
            let round = Stroke::new(1.0, colour::VIEWPORT);
            let room = Rect::from_center_size(seen.middle, egui::Vec2::splat(2.0 * DOT));
            let own = ink(handle, Color32::WHITE);
            painter.rect(room, 0.0, own, round, egui::StrokeKind::Outside);
        }
        if let Some(drag) = self.dragged3.as_ref().filter(|d| !d.words.is_empty()) {
            let at = seen.middle + vec2(22.0, 26.0);
            words_at(ui, &painter, at, &drag.words, true);
        }
    }

    /// A drawn shape's outline on its top, its corners and the dots between.
    fn draw_corners3(
        &self,
        painter: &egui::Painter,
        seen: &Seen3<'_>,
        ink: impl Fn(Handle3, Color32) -> Color32,
    ) {
        let corners = seen.corners();
        for (n, [corner, between]) in corners.iter().enumerate() {
            let next = corners[(n + 1) % corners.len()][0];
            if let (Some(a), Some(b)) = (corner, next) {
                painter.line_segment([*a, b], Stroke::new(1.0, colour::PIVOT));
            }
            if let Some(at) = between {
                let own = ink(Handle3::Between(n), colour::PIVOT.gamma_multiply(0.6));
                painter.circle_filled(*at, 0.6 * DOT, own);
            }
        }
        for (n, [corner, _]) in corners.iter().enumerate() {
            if let Some(at) = corner {
                let room = Rect::from_center_size(*at, egui::Vec2::splat(2.0 * DOT));
                let own = ink(Handle3::Corner(n), Color32::WHITE);
                let round = Stroke::new(1.0, colour::VIEWPORT);
                painter.rect(room, 0.0, own, round, egui::StrokeKind::Outside);
            }
        }
    }

    /// The dotted line from the one picked down to what's under it, with how
    /// high up it is.
    fn line_down3(&self, ui: &egui::Ui, painter: &egui::Painter, view: &View3) {
        let [one] = self.selection.ids() else {
            return;
        };
        let Some((place, met)) = self.world.place3(*one).zip(self.world.below3(*one)) else {
            return;
        };
        let up = place.at[1] - met.at[1];
        if up < OFF_THE_GROUND {
            return;
        }
        let Some(((top, _), (foot, ahead))) = view.screen_of(place.at).zip(view.screen_of(met.at))
        else {
            return;
        };
        let ink = Color32::WHITE;
        painter.extend(Shape::dashed_line(
            &[top, foot],
            Stroke::new(1.0, ink),
            3.0,
            3.0,
        ));
        // A cross lying on what's met.
        let round = 9.0 * view.units_a_point(ahead);
        let side = if met.out[1].abs() > 0.99 {
            [1.0, 0.0, 0.0]
        } else {
            let level = cross([0.0, 1.0, 0.0], met.out);
            level.map(|v| v / length(level).max(1.0e-6))
        };
        let other = cross(met.out, side);
        for way in [side, other] {
            let ends = [along(met.at, way, -round), along(met.at, way, round)];
            super::view3d::line3(painter, view, ends, ink);
        }
        let at = top + (foot - top) * 0.6 + vec2(12.0, 0.0);
        words_at(ui, painter, at, &format!("{} m up", plain(up)), false);
    }

    /// Whether the mouse is the handles', and no tool's that draws.
    pub(super) fn uses_handles3(&self) -> bool {
        !self.block_tool.on && !self.line_tool.on && !self.pulls_parts3()
    }

    /// The tools at the view's foot, and where moved things land.
    pub(super) fn tool_bar3(&mut self, ui: &mut egui::Ui, area: Rect) -> Rect {
        let mut buttons: Vec<_> = Tool::ALL
            .iter()
            .map(|(tool, icon, name, key)| ToolButton {
                icon: *icon,
                name,
                key: Some(*key),
                on: self.tool == *tool && self.uses_handles3(),
            })
            .collect();
        let name = self.snapping.words3();
        buttons.push(ToolButton {
            icon: Icon::Snap,
            name: &name,
            key: None,
            on: self.snapping.steps3().step > 0.0,
        });
        buttons.push(ToolButton {
            icon: Icon::Block,
            name: "Draw blocks",
            key: Some(egui::Key::B),
            on: self.block_tool.on,
        });
        buttons.push(ToolButton {
            icon: Icon::Bend,
            name: "Draw a line",
            key: Some(egui::Key::L),
            on: self.line_tool.on,
        });
        let foot = area.bottom() - size::TOOL_BAR_GAP;
        let (bar, clicked, responses) = tool_bar(ui, area, foot, "tool", &buttons);
        if let Some((tool, ..)) = clicked.and_then(|n| Tool::ALL.get(n)) {
            self.tool = *tool;
            self.put_down_tools3();
        }
        if clicked == Some(Tool::ALL.len() + 1) {
            let on = !self.block_tool.on;
            self.put_down_tools3();
            self.block_tool.turn(on);
        }
        if clicked == Some(Tool::ALL.len() + 2) {
            let on = !self.line_tool.on;
            self.put_down_tools3();
            self.line_tool.turn(on);
        }
        if let Some(snap) = responses.get(Tool::ALL.len()) {
            self.snap_menu(snap);
        }
        bar
    }
}

/// Words on a pill, the left end at `at`; `strong` for what a drag does.
pub(super) fn words_at(
    ui: &egui::Ui,
    painter: &egui::Painter,
    at: Pos2,
    words: &str,
    strong: bool,
) {
    let (fill, ink) = if strong {
        (colour::ACCENT, colour::ON_ACCENT)
    } else {
        (
            mix(colour::PILL, colour::VIEWPORT, 0.9),
            colour::TEXT_EMPHASIS,
        )
    };
    let width = widgets::width_of(ui, words, text::mono()) + 2.0 * size::PILL_PAD;
    let room = Rect::from_min_size(
        at - vec2(0.0, size::PILL_H / 2.0),
        vec2(width, size::PILL_H),
    );
    painter.rect_filled(room, size::radius::CONTROL, fill);
    painter.text(
        room.center(),
        Align2::CENTER_CENTER,
        words,
        text::mono(),
        ink,
    );
}

#[cfg(test)]
#[path = "handles3d_tests.rs"]
mod tests;
