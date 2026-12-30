//! The view's tools for changing what's picked, in a bar floating at the
//! foot of the view as in the earlier engine: Select (`Q`) only picks;
//! Move (`W`) drags, freely or along an arrow; Turn (`R`) turns with a
//! ring round what's picked; Size (`S`) grows or shrinks it from a handle
//! at its corner; Transform (`T`) has all three handles at once, as Solis's
//! does. Each drag is one undo step.

use super::selection::Quad;
use super::{Drag, Editor, viewport::View};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use eframe::egui::{self, Pos2, Rect, Stroke, pos2, vec2};
use game::world::EntityId;

/// A tool for what's picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tool {
    /// Picks only: a drag always draws a box.
    Select,
    /// Picks, and drags what's picked: anywhere on it freely, or along
    /// one of its arrows.
    #[default]
    Move,
    /// Turns what's picked with its ring.
    Turn,
    /// Grows or shrinks what's picked from its corner.
    Size,
    /// Moves, turns and sizes: Move's arrows, Turn's ring and Size's
    /// corner at once.
    Transform,
}

impl Tool {
    /// Every tool, its icon, its name and its key, in the bar's order.
    pub(super) const ALL: [(Tool, Icon, &'static str, egui::Key); 5] = [
        (Tool::Select, Icon::Select, "Select", egui::Key::Q),
        (Tool::Move, Icon::Move, "Move", egui::Key::W),
        (Tool::Turn, Icon::Rotate, "Turn", egui::Key::R),
        (Tool::Size, Icon::Scale, "Size", egui::Key::S),
        (Tool::Transform, Icon::Transform, "Transform", egui::Key::T),
    ];
}

/// An entity as it was when a turn or a resize started: its turn, its
/// size, and its place in the world and in its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Start {
    pub(super) id: EntityId,
    pub(super) rotation: f32,
    pub(super) scale: f32,
    pub(super) seen: [f32; 2],
    pub(super) local: [f32; 2],
}

/// Where `seen` goes when turned by `turn` (anticlockwise) round `pivot`.
pub(super) fn turned_round(pivot: [f32; 2], seen: [f32; 2], turn: f32) -> [f32; 2] {
    let (sin, cos) = turn.sin_cos();
    let [x, y] = [seen[0] - pivot[0], seen[1] - pivot[1]];
    [pivot[0] + x * cos - y * sin, pivot[1] + x * sin + y * cos]
}

/// Where `seen` goes when everything round `pivot` grows by `growth`.
pub(super) fn grown_from(pivot: [f32; 2], seen: [f32; 2], growth: f32) -> [f32; 2] {
    [
        pivot[0] + (seen[0] - pivot[0]) * growth,
        pivot[1] + (seen[1] - pivot[1]) * growth,
    ]
}

/// A handle in the view a drag can start on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Handle {
    /// Move's arrow along an axis: 0 across, 1 up.
    Arrow(usize),
    /// Move's square in the middle: free.
    Middle,
    /// Turn's ring.
    Ring,
    /// Size's corner.
    Corner,
}

/// Where a tool's handles are drawn, in window points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Gizmo {
    /// The middle of what's picked.
    pub(super) centre: Pos2,
    /// The top-right corner of what's picked.
    pub(super) corner: Pos2,
}

/// How long Move's arrows are, how big its middle square, Turn's ring's
/// radius, Size's handle's side, and how near a handle the pointer must
/// be, in points.
const ARROW: f32 = 44.0;
const MIDDLE: f32 = 10.0;
const RING: f32 = 40.0;
const CORNER: f32 = 9.0;
const NEAR: f32 = 6.0;

/// Where the handles go for the outlines `quads`, already in window
/// points; none for nothing picked. Move, Turn and Size go round `place`
/// when given (one entity picked: where it stands, which its position,
/// turn, size and its colliders' and zones' offsets count from), otherwise
/// round the middle of the outlines.
pub(super) fn gizmo(quads: &[[Pos2; 4]], place: Option<Pos2>) -> Option<Gizmo> {
    let mut points = quads.iter().flatten();
    let first = *points.next()?;
    let (least, most) = points.fold((first, first), |(l, m), p| (l.min(*p), m.max(*p)));
    Some(Gizmo {
        centre: place.unwrap_or_else(|| Rect::from_min_max(least, most).center()),
        corner: pos2(most.x, least.y),
    })
}

/// The handle of `tool` at window point `at`, if any.
pub(super) fn handle_at(tool: Tool, gizmo: &Gizmo, at: Pos2) -> Option<Handle> {
    let c = gizmo.centre;
    match tool {
        Tool::Select => None,
        Tool::Move => {
            if Rect::from_center_size(c, vec2(MIDDLE, MIDDLE))
                .expand(NEAR / 2.0)
                .contains(at)
            {
                return Some(Handle::Middle);
            }
            let across = at.y >= c.y - NEAR && at.y <= c.y + NEAR;
            if across && at.x > c.x + MIDDLE / 2.0 && at.x <= c.x + ARROW + NEAR {
                return Some(Handle::Arrow(0));
            }
            let up = at.x >= c.x - NEAR && at.x <= c.x + NEAR;
            if up && at.y < c.y - MIDDLE / 2.0 && at.y >= c.y - ARROW - NEAR {
                return Some(Handle::Arrow(1));
            }
            None
        }
        Tool::Turn => ((at.distance(c) - RING).abs() <= NEAR).then_some(Handle::Ring),
        Tool::Size => Rect::from_center_size(gizmo.corner, vec2(CORNER, CORNER))
            .expand(NEAR / 2.0)
            .contains(at)
            .then_some(Handle::Corner),
        // All three: the corner first (it can sit on the ring), then
        // Move's arrows and middle, then the ring.
        Tool::Transform => handle_at(Tool::Size, gizmo, at)
            .or_else(|| handle_at(Tool::Move, gizmo, at))
            .or_else(|| handle_at(Tool::Turn, gizmo, at)),
    }
}

/// The turn, in radians anticlockwise, of a drag round `centre` from
/// `from` to `now` (window points, y down). With `steps`, it's kept to
/// whole steps of 15°.
pub(super) fn turn_of(centre: Pos2, from: Pos2, now: Pos2, steps: bool) -> f32 {
    let angle = |p: Pos2| (-(p.y - centre.y)).atan2(p.x - centre.x);
    let mut turn = angle(now) - angle(from);
    if turn > std::f32::consts::PI {
        turn -= std::f32::consts::TAU;
    } else if turn < -std::f32::consts::PI {
        turn += std::f32::consts::TAU;
    }
    if steps {
        let step = 15f32.to_radians();
        turn = (turn / step).round() * step;
    }
    turn
}

/// How much a drag from `from` to `now` grows what's round `centre`: how
/// much farther from it the pointer is. Kept from 1/100 to 100 times.
pub(super) fn growth_of(centre: Pos2, from: Pos2, now: Pos2) -> f32 {
    let before = from.distance(centre);
    if before < 1.0 {
        return 1.0;
    }
    (now.distance(centre) / before).clamp(0.01, 100.0)
}

impl Editor {
    /// Picks a tool by its key, unless typing or the game is running (its
    /// keys are the game's then). Whether a key was used.
    pub(super) fn tool_keys(&mut self, input: &egui::InputState) -> bool {
        if self.running() || !input.modifiers.is_none() {
            return false;
        }
        for (tool, _, _, key) in Tool::ALL {
            if crate::ui::widgets::pressed_alone(input, key) {
                self.tool = tool;
                self.block_tool.turn(false);
                self.stop_pulling3();
                return true;
            }
        }
        if self.in_3d() && crate::ui::widgets::pressed_alone(input, egui::Key::B) {
            let on = !self.block_tool.on;
            self.block_tool.turn(on);
            return true;
        }
        false
    }

    /// Whether a tile map is being painted: its handles step aside then.
    fn painting_tiles(&self) -> bool {
        self.painting.tool.is_some() && self.picked_map().is_some()
    }

    /// The handles round what's picked: round where it stands when one
    /// entity is picked, otherwise round the middle of their outlines.
    fn picked_gizmo(&self, view: &View, shapes: &[(EntityId, Quad)]) -> Option<Gizmo> {
        let quads: Vec<[Pos2; 4]> = shapes
            .iter()
            .filter(|(id, _)| self.selection.has(*id))
            .map(|(_, quad)| quad.map(|p| view.screen_of(p)))
            .collect();
        let place = match self.selection.ids() {
            [one] => self
                .world
                .world_transform(*one)
                .map(|t| view.screen_of(t.position)),
            _ => None,
        };
        gizmo(&quads, place)
    }

    /// Whether `at`, on the screen, is on one of the tool's handles round
    /// what's picked: a drag there turns or sizes it.
    pub(super) fn on_handle(&self, view: &View, shapes: &[(EntityId, Quad)], at: Pos2) -> bool {
        !self.painting_tiles()
            && self
                .picked_gizmo(view, shapes)
                .and_then(|g| handle_at(self.tool, &g, at))
                .is_some()
    }

    /// The handle a drag starting at `at` takes, if it starts on one.
    pub(super) fn start_on_handle(
        &mut self,
        view: &View,
        shapes: &[(EntityId, Quad)],
        at: Pos2,
    ) -> Option<Drag> {
        if self.painting_tiles() {
            return None;
        }
        let gizmo = self.picked_gizmo(view, shapes)?;
        let handle = handle_at(self.tool, &gizmo, at)?;
        let ids = self.selection.ids().to_vec();
        let starts: Vec<Start> = super::selection::tops(&self.world, &ids)
            .into_iter()
            .filter_map(|id| {
                let local = self.world.local(id)?;
                Some(Start {
                    id,
                    rotation: local.rotation,
                    scale: local.scale,
                    seen: self.world.world_transform(id)?.position,
                    local: local.position,
                })
            })
            .collect();
        let pivot = view.world_at(gizmo.centre);
        Some(match handle {
            Handle::Arrow(axis) => Drag::Moving {
                from: view.world_at(at),
                starts: super::selection::starts(&self.world, &ids),
                axis: Some(axis),
            },
            Handle::Middle => Drag::Moving {
                from: view.world_at(at),
                starts: super::selection::starts(&self.world, &ids),
                axis: None,
            },
            Handle::Ring => Drag::Turning {
                centre: gizmo.centre,
                pivot,
                from: at,
                starts,
            },
            Handle::Corner => Drag::Sizing {
                centre: gizmo.centre,
                pivot,
                from: at,
                starts,
            },
        })
    }

    /// Turns or sizes what's picked as the drag goes on, round the
    /// middle of what's picked: each turns (or grows) and its place goes
    /// round (or away from) the middle with it, so what's picked turns
    /// as one, as the ring shows.
    pub(super) fn turn_or_size(&mut self, now: Pos2, steps: bool) {
        let changes: Vec<(Start, [f32; 2], f32, f32)> = match &self.dragging {
            Some(Drag::Turning {
                centre,
                pivot,
                from,
                starts,
            }) => {
                let turn = turn_of(*centre, *from, now, steps);
                starts
                    .iter()
                    .map(|s| {
                        (
                            *s,
                            turned_round(*pivot, s.seen, turn),
                            s.rotation + turn,
                            s.scale,
                        )
                    })
                    .collect()
            }
            Some(Drag::Sizing {
                centre,
                pivot,
                from,
                starts,
            }) => {
                let growth = growth_of(*centre, *from, now);
                starts
                    .iter()
                    .map(|s| {
                        let scale = (s.scale * growth).clamp(0.01, 100.0);
                        let real = scale / s.scale.max(f32::EPSILON);
                        (*s, grown_from(*pivot, s.seen, real), s.rotation, scale)
                    })
                    .collect()
            }
            _ => return,
        };
        for (start, seen, rotation, scale) in changes {
            let by = [seen[0] - start.seen[0], seen[1] - start.seen[1]];
            let local = super::selection::into_parent(&self.world, start.id, by);
            if let Some((_, at)) = self.world.parts_mut(start.id) {
                at.rotation = rotation;
                at.scale = scale;
                let place = [start.local[0] + local[0], start.local[1] + local[1]];
                if place.iter().all(|v| v.is_finite()) {
                    at.position = place;
                }
            }
        }
    }

    /// Draws the handles of the tool in hand round what's picked.
    pub(super) fn draw_gizmo(&self, ui: &egui::Ui, view: &View, shapes: &[(EntityId, Quad)]) {
        if self.painting_tiles() {
            return;
        }
        let Some(gizmo) = self.picked_gizmo(view, shapes) else {
            return;
        };
        // Handles may reach past the game's picture into the view round it.
        let painter = ui.painter();
        let hovered = ui
            .input(|i| i.pointer.hover_pos())
            .and_then(|at| handle_at(self.tool, &gizmo, at));
        let lit = |handle: Handle, ink: egui::Color32| {
            if hovered == Some(handle) {
                colour::TEXT_EMPHASIS
            } else {
                ink
            }
        };
        let c = gizmo.centre;
        let shows = |tool: Tool| self.tool == tool || self.tool == Tool::Transform;
        {
            if shows(Tool::Turn) {
                painter.circle_stroke(c, RING, Stroke::new(2.0, lit(Handle::Ring, colour::ACCENT)));
            }
            if shows(Tool::Size) {
                painter.line_segment(
                    [c, gizmo.corner],
                    Stroke::new(
                        1.0,
                        crate::ui::theme::mix(colour::ACCENT, colour::VIEWPORT, 0.5),
                    ),
                );
                painter.rect_filled(
                    Rect::from_center_size(gizmo.corner, vec2(CORNER, CORNER)),
                    2.0,
                    lit(Handle::Corner, colour::ACCENT),
                );
            }
            if shows(Tool::Move) {
                for (axis, tip, ink) in [
                    (0, c + vec2(ARROW, 0.0), colour::AXIS_X),
                    (1, c - vec2(0.0, ARROW), colour::AXIS_Y),
                ] {
                    let ink = lit(Handle::Arrow(axis), ink);
                    painter.arrow(c, tip - c, Stroke::new(2.5, ink));
                }
                painter.rect_filled(
                    Rect::from_center_size(c, vec2(MIDDLE, MIDDLE)),
                    2.0,
                    lit(Handle::Middle, colour::ACCENT),
                );
            }
        }
    }

    /// The tools' bar floating at the foot of the view: each tool's icon
    /// with its key in a corner, the one in hand lit.
    /// Gives the bar's place, so the view's other overlays keep clear of it.
    pub(super) fn tool_bar(&mut self, ui: &mut egui::Ui, area: Rect) -> Rect {
        let mut buttons: Vec<_> = Tool::ALL
            .iter()
            .map(|(tool, icon, name, key)| crate::ui::tool_bar::ToolButton {
                icon: *icon,
                name,
                key: Some(*key),
                on: self.tool == *tool,
            })
            .collect();
        // Snap, after the tools: a menu of where moved things land, lit
        // while they snap.
        let snap_name = format!("Snap: {}", self.snapping.snap.name());
        buttons.push(crate::ui::tool_bar::ToolButton {
            icon: Icon::Snap,
            name: &snap_name,
            key: None,
            on: self.snapping.snap != super::snapping::Snap::Off,
        });
        let (bar, clicked, responses) = crate::ui::tool_bar::tool_bar(
            ui,
            area,
            area.bottom() - size::TOOL_BAR_GAP,
            "tool",
            &buttons,
        );
        if let Some(n) = clicked
            && let Some((tool, ..)) = Tool::ALL.get(n)
        {
            self.tool = *tool;
        }
        if let Some(snap) = responses.last() {
            self.snap_menu(snap);
        }
        bar
    }
}

#[cfg(test)]
#[path = "transform_tools_tests.rs"]
mod tests;
