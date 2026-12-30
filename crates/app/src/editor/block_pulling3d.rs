//! Pulling a block about in a 3D level: its faces, edges and corners picked and
//! dragged, a new piece pulled out, a smaller face made in one, cuts across, and what
//! each face is made of.

use super::Editor;
use super::block_tool3d::Sheet;
use super::handles3d::{off_line, plain, stepped, words_at};
use super::view3d::{View3, axis_colour, line3};
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use crate::ui::tool_bar::{self, NamedButton};
use crate::ui::widgets;
use blocks::{Block, Laid, Trouble};
use eframe::egui::{self, Color32, Key, Pos2, Rect, Stroke, vec2};
use game::in3d::{Place3, Shape3, V3, along, dot};
use game::world::EntityId;
use std::collections::{BTreeMap, BTreeSet};

/// What of a block is picked and dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Of {
    #[default]
    Whole,
    Faces,
    Edges,
    Corners,
}

const ALL: [(Of, Icon, &str, Key, &str); 4] = [
    (
        Of::Whole,
        Icon::Cube,
        "Whole",
        Key::Num1,
        "All of it, as anything else",
    ),
    (
        Of::Faces,
        Icon::Faces,
        "Faces",
        Key::Num2,
        "Picks and drags its faces",
    ),
    (
        Of::Edges,
        Icon::Edges,
        "Edges",
        Key::Num3,
        "Picks and drags its edges",
    ),
    (
        Of::Corners,
        Icon::Corners,
        "Corners",
        Key::Num4,
        "Picks and drags its corners",
    ),
];
/// What's done to faces that are picked: its name, its key and what it says.
const DOES: [(&str, Key, &str); 3] = [
    (
        "Pull out",
        Key::E,
        "Pulls a new piece out of the faces, a step long. Shift and drag does too",
    ),
    (
        "Smaller one in it",
        Key::I,
        "Makes a smaller face in each, a step in from its edges",
    ),
    (
        "Cut across",
        Key::K,
        "New edges all the way round, where you click: it stays one piece",
    ),
];
/// How long an arrow is, in points.
const LONG: f32 = 64.0;
/// How near an edge or a corner the mouse picks it, in points.
const NEAR: f32 = 9.0;
/// The thickness of what's picked, in points.
const THICK: f32 = 2.5;

/// One of a block's parts: a face, an edge or a corner, by its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Face(usize),
    Edge([u32; 2]),
    Corner(u32),
}

/// A drag of what's picked.
#[derive(Debug, Clone)]
struct Pull {
    id: EntityId,
    /// As it was, and where it and what's under it stood.
    was: Box<Shape3>,
    place: Place3,
    under: Vec<(EntityId, Place3)>,
    block: Block,
    /// The way it goes, or any way on a flat place.
    goes: Goes,
    /// A new piece grows behind it.
    grows: bool,
    by: V3,
    began: Pos2,
}

#[derive(Debug, Clone, Copy)]
enum Goes {
    /// Along this way, from this place.
    Along(V3, V3),
    /// Any way on this flat place.
    On(Sheet),
}

/// What of a block is picked, and what's done to it.
#[derive(Debug, Clone, Default)]
pub(super) struct BlockPulling {
    pub(super) of: Of,
    whose: Option<EntityId>,
    picked: BTreeSet<Part>,
    over: Option<Part>,
    pull: Option<Pull>,
    /// It's being cut across: where a click would, if anywhere.
    cuts: bool,
    cut: Option<(V3, V3)>,
    /// The arrow the mouse is over, by its number.
    arrow: Option<usize>,
}

/// An arrow what's picked is dragged by: from where, which way, and its colour.
type Arrow = (V3, V3, Color32);

impl BlockPulling {
    /// Lets go of what's picked of it.
    fn clear(&mut self) {
        self.picked.clear();
        self.over = None;
        self.cuts = false;
        self.cut = None;
    }

    /// Whether there's something for Esc to let go of.
    fn is_busy(&self) -> bool {
        self.cuts || !self.picked.is_empty()
    }

    /// Lets go of what `block` hasn't, as when it was undone.
    fn keep_to(&mut self, block: &Block) {
        let edges = self.of == Of::Edges;
        let all = if edges {
            block.edges()
        } else {
            BTreeMap::new()
        };
        self.picked.retain(|part| match part {
            Part::Face(n) => *n < block.faces.len(),
            Part::Edge(ends) => all.contains_key(ends),
            Part::Corner(n) => (*n as usize) < block.corners.len(),
        });
    }

    fn faces(&self) -> Vec<usize> {
        let faces = self.picked.iter();
        faces
            .filter_map(|part| match part {
                Part::Face(n) => Some(*n),
                _ => None,
            })
            .collect()
    }

    /// The corners of all that's picked.
    fn corners(&self, block: &Block) -> Vec<u32> {
        let mut all: BTreeSet<u32> = block.corners_of(&self.faces()).into_iter().collect();
        for part in &self.picked {
            match part {
                Part::Edge(ends) => all.extend(ends),
                Part::Corner(n) => all.extend([*n]),
                Part::Face(_) => {}
            }
        }
        all.into_iter().collect()
    }
}

fn near(at: blocks::V3) -> V3 {
    at.map(|v| v as f32)
}

impl Editor {
    /// The one block that's picked, or a shape that can be one, and where it stands.
    fn pulled3(&self) -> Option<(EntityId, Place3, Block)> {
        let [id] = self.selection.ids() else {
            return None;
        };
        let entity = self.world.get(*id).filter(|e| !e.in_copy)?;
        let is = entity.in3d.as_ref().filter(|is| is.broken.is_none())?;
        let block = is.shape.as_ref()?.block()?;
        Some((*id, self.world.place3(*id)?, block))
    }

    /// Whether what's picked can be pulled about: its strip shows then.
    pub(super) fn can_pull3(&self) -> bool {
        !self.block_tool.on && !self.running() && !self.looks_back() && self.pulled3().is_some()
    }

    /// Whether the mouse is for a block's faces, edges or corners now.
    pub(super) fn pulls_parts3(&self) -> bool {
        self.pulling.of != Of::Whole && self.can_pull3()
    }

    /// Goes back to picking whole things.
    pub(super) fn stop_pulling3(&mut self) {
        self.let_go_of_pull3();
        self.pulling = BlockPulling::default();
    }

    /// The keys of a block that's picked. Whether one was used.
    pub(super) fn pulling_keys(&mut self, input: &egui::InputState) -> bool {
        if !input.modifiers.is_none() || !self.in_3d() || !self.can_pull3() {
            return false;
        }
        if self.pulling.pull.is_some() {
            return true;
        }
        let pressed = |key| widgets::pressed_alone(input, key);
        if let Some((of, ..)) = ALL.iter().find(|(_, _, _, key, _)| pressed(*key)) {
            self.pulling.of = *of;
            self.pulling.clear();
            return true;
        }
        if self.pulling.of == Of::Whole {
            return false;
        }
        if pressed(Key::Escape) && self.pulling.is_busy() {
            self.pulling.clear();
            return true;
        }
        if pressed(Key::Delete) && !self.pulling.picked.is_empty() {
            self.message = Some(
                "A block stays closed: push the face in, or bring its corners together, to be rid of it"
                    .to_string(),
            );
            return true;
        }
        let does = DOES.iter().position(|(_, key, _)| pressed(*key));
        let does = does.filter(|_| self.pulling.of == Of::Faces);
        if let Some(n) = does {
            self.do_to_faces3(n);
        }
        does.is_some()
    }

    /// Does what `n` of [`DOES`] says to the faces picked.
    fn do_to_faces3(&mut self, n: usize) {
        if n == 2 {
            self.pulling.cuts = !self.pulling.cuts;
            self.pulling.cut = None;
            return;
        }
        let faces = self.pulling.faces();
        let Some((id, _, mut block)) = self.pulled3().filter(|_| !faces.is_empty()) else {
            self.message = Some("Pick a face first: Faces, then click one".into());
            return;
        };
        let step = f64::from(self.snapping.steps3().step.max(0.05));
        let done = if n == 0 {
            block.pull(&faces, ways_out(&block, &faces).map(|v| v * step))
        } else {
            faces.iter().try_for_each(|n| block.smaller_in(*n, step))
        };
        let done = done.and_then(|()| self.be_block3(id, &block));
        let what = if n == 0 {
            "Pull a piece out of"
        } else {
            "Make a smaller face in"
        };
        self.say_pulled3(done, what, id);
    }

    /// Keeps a change to the block `id` as a step to undo, or says why it couldn't be.
    fn say_pulled3(&mut self, done: Result<(), Trouble>, what: &str, id: EntityId) {
        match done {
            Ok(()) => {
                let step = super::selection::step_name(&self.world, what, &[id]);
                self.commit(&step);
                self.message = Some(step);
            }
            Err(Trouble::Nothing) => {
                self.message = Some("There's no room for that: a smaller step, or less far".into());
            }
            Err(why) => self.message = Some(why.words().to_string()),
        }
    }

    /// What's under the window point `at`, of what's picked and dragged now.
    fn part_at3(&self, view: &View3, at: Pos2, (place, block): (&Place3, &Block)) -> Option<Part> {
        let (from, way) = view.line(at);
        let own_from = place.into_own(from).map(f64::from);
        let own_way = place.turn.back(way).map(f64::from);
        let first = super::block_tool3d::first_met(block, own_from, own_way);
        let faces_eye = |n: usize| {
            let (out, on) = (block.out(n), block.middle(n));
            (0..3).map(|k| out[k] * (own_from[k] - on[k])).sum::<f64>() > 0.0
        };
        let screen = |n: u32| {
            let at = place.point(near(block.corners[n as usize]));
            view.screen_of(at)
        };
        match self.pulling.of {
            Of::Whole => None,
            Of::Faces => first.map(|(n, _)| Part::Face(n)),
            Of::Edges => {
                let mut best: Option<(f32, [u32; 2])> = None;
                for (ends, sides) in block.edges() {
                    if !sides.iter().any(|n| faces_eye(*n)) {
                        continue;
                    }
                    let Some(((a, _), (b, _))) = screen(ends[0]).zip(screen(ends[1])) else {
                        continue;
                    };
                    let off = off_line(at, a, b);
                    if off < NEAR && best.is_none_or(|(was, _)| off < was) {
                        best = Some((off, ends));
                    }
                }
                best.map(|(_, ends)| Part::Edge(ends))
            }
            Of::Corners => {
                let mut seen: BTreeSet<u32> = BTreeSet::new();
                for (n, face) in block.faces.iter().enumerate() {
                    if faces_eye(n) {
                        seen.extend(face.corners());
                    }
                }
                let off = |n: &u32| screen(*n).map_or(f32::MAX, |(on, _)| on.distance(at));
                let best = seen.into_iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
                (off(&best) < NEAR).then_some(Part::Corner(best))
            }
        }
    }

    /// The arrows what's picked is dragged by: straight out of faces, and each way for
    /// edges and corners.
    fn arrows3(&self, place: &Place3, block: &Block) -> Vec<Arrow> {
        let faces = self.pulling.faces();
        let corners = self.pulling.corners(block);
        if corners.is_empty() || corners.iter().any(|n| *n as usize >= block.corners.len()) {
            return Vec::new();
        }
        if let [first, ..] = faces[..] {
            let middle = place.point(near(block.middle(first)));
            let out = place.turn.turn(near(ways_out(block, &faces)));
            return vec![(middle, out, colour::ACCENT)];
        }
        let share = 1.0 / corners.len() as f64;
        let middle = corners.iter().fold([0.0; 3], |sum: blocks::V3, n| {
            let at = block.corners[*n as usize];
            [0, 1, 2].map(|k| sum[k] + at[k] * share)
        });
        let at = place.point(near(middle));
        let arrow = |n: usize| (at, place.turn.0[n], axis_colour(n));
        [0, 1, 2].map(arrow).to_vec()
    }

    /// Those arrows as they're seen: from where to where, none for one that points at
    /// the eye.
    fn seen_arrows3(&self, view: &View3, place: &Place3, block: &Block) -> Vec<Option<[Pos2; 2]>> {
        let arrows = self.arrows3(place, block).into_iter();
        let seen = arrows.map(|(at, way, _)| {
            let (from, ahead) = view.screen_of(at)?;
            let long = LONG * view.units_a_point(ahead);
            let (to, _) = view.screen_of(along(at, way, long))?;
            (from.distance(to) > 12.0).then_some([from, to])
        });
        seen.collect()
    }

    /// Which of those arrows is under the window point `at`.
    fn arrow_at3(
        &self,
        view: &View3,
        at: Pos2,
        (place, block): (&Place3, &Block),
    ) -> Option<usize> {
        let is_near = |ends: Option<[Pos2; 2]>| {
            ends.is_some_and(|[a, b]| off_line(at, a + (b - a) * 0.2, b) < NEAR)
        };
        let all = self.seen_arrows3(view, place, block);
        all.into_iter().position(is_near)
    }

    /// The mouse over a block that's pulled about by its parts. Whether it's for that.
    pub(super) fn pull_parts3(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
    ) -> bool {
        use egui::PointerButton::Primary;
        let Some((id, place, block)) = self.pulled3().filter(|_| self.pulls_parts3()) else {
            self.pulling.clear();
            self.pulling.pull = None;
            return false;
        };
        if self.pulling.whose != Some(id) {
            self.pulling.clear();
            self.pulling.whose = Some(id);
        }
        self.pulling.keep_to(&block);
        if self.pulling.pull.is_some() {
            self.go_on_pulling3(ui, response, view);
            return true;
        }
        let Some(at) = ui.input(|i| i.pointer.latest_pos()) else {
            return false;
        };
        if self.pulling.cuts {
            self.cut_across3(response, view, at, (id, &place, &block));
            return true;
        }
        let hovers = response.hovered();
        let arrow = || self.arrow_at3(view, at, (&place, &block));
        let arrow = hovers.then(arrow).flatten();
        let part = || self.part_at3(view, at, (&place, &block));
        let over = (hovers && arrow.is_none()).then(part).flatten();
        (self.pulling.arrow, self.pulling.over) = (arrow, over);
        if egui::DragAndDrop::has_any_payload(ui.ctx()) {
            // A material's on its way to a face.
            return false;
        }
        let (ctrl, shift, alt) =
            ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
        if self.pulling.over.is_some() || arrow.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.drag_started_by(Primary) && !alt {
            let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
            if let Some(n) = self.arrow_at3(view, from, (&place, &block)) {
                let (at, way, _) = self.arrows3(&place, &block)[n];
                self.begin_pull3(from, (id, place, block), Goes::Along(at, way), shift);
                return true;
            }
            let Some(part) = self.part_at3(view, from, (&place, &block)) else {
                return false;
            };
            if !self.pulling.picked.contains(&part) {
                if !ctrl {
                    self.pulling.picked.clear();
                }
                self.pulling.picked.insert(part);
            }
            let goes = self.goes3(view, part, (&place, &block));
            self.begin_pull3(from, (id, place, block), goes, shift);
            return true;
        }
        if response.clicked_by(Primary) {
            if arrow.is_some() {
                return true;
            }
            let Some(part) = self.pulling.over else {
                // Beside it, what's there is picked: another block's parts next.
                if !ctrl {
                    self.pulling.picked.clear();
                }
                return false;
            };
            let all = if alt {
                all_round(&block, part)
            } else {
                BTreeSet::from([part])
            };
            let pulling = &mut self.pulling;
            if !ctrl {
                pulling.picked = all;
            } else if alt || !pulling.picked.remove(&part) {
                pulling.picked.extend(all);
            }
            return true;
        }
        (self.pulling.over.is_some() || arrow.is_some()) && !alt
    }

    /// The ways `part` goes as it's dragged itself: a face straight out.
    fn goes3(&self, view: &View3, part: Part, (place, block): (&Place3, &Block)) -> Goes {
        let own = |at: blocks::V3| place.point(near(at));
        match part {
            Part::Face(n) => Goes::Along(own(block.middle(n)), place.turn.turn(near(block.out(n)))),
            Part::Edge(ends) => {
                let [a, b] = ends.map(|n| own(block.corners[n as usize]));
                on_the_flattest(view, along(a, along(b, a, -1.0), 0.5))
            }
            Part::Corner(n) => on_the_flattest(view, own(block.corners[n as usize])),
        }
    }

    /// Takes hold of what's picked, at the window point `from`, to go as `goes`: a new
    /// piece `grows` behind faces.
    fn begin_pull3(
        &mut self,
        from: Pos2,
        (id, place, block): (EntityId, Place3, Block),
        goes: Goes,
        grows: bool,
    ) {
        let Some(was) = self.world.in3d(id).and_then(|is| is.shape.clone()) else {
            return;
        };
        let children = self.world.iter().filter(|(_, e)| e.parent() == Some(id));
        let under = children.filter_map(|(child, _)| Some((child, self.world.place3(child)?)));
        self.pulling.pull = Some(Pull {
            id,
            was: Box::new(was),
            place,
            under: under.collect(),
            block,
            goes,
            grows: grows && self.pulling.of == Of::Faces,
            by: [0.0; 3],
            began: from,
        });
    }

    /// The drag goes on, ends, or is let go of with Esc.
    fn go_on_pulling3(&mut self, ui: &egui::Ui, response: &egui::Response, view: &View3) {
        let Some(mut pull) = self.pulling.pull.take() else {
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let (now, free, stop) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.modifiers.command,
                i.key_pressed(Key::Escape),
            )
        });
        if stop {
            self.put_back_block3(&pull);
            return;
        }
        let step = if free {
            0.0
        } else {
            self.snapping.steps3().step
        };
        if let Some(now) = now {
            let by = dragged(view, &pull, now, step);
            if by != pull.by {
                pull.by = by;
                self.pull_to3(&pull);
            }
        }
        let is_over = response.drag_stopped_by(egui::PointerButton::Primary)
            || !ui.input(|i| i.pointer.primary_down());
        self.pulling.pull = Some(pull);
        if is_over {
            self.let_go_of_pull3();
        }
    }

    /// Lets go of what's dragged, where it is: one undo step.
    pub(super) fn let_go_of_pull3(&mut self) {
        let Some(pull) = self.pulling.pull.take() else {
            return;
        };
        let shape = self.world.in3d(pull.id).and_then(|is| is.shape.as_ref());
        if shape == Some(&*pull.was) {
            return;
        }
        let what = match (self.pulling.of, pull.grows) {
            (Of::Faces, true) => "Pull a piece out of",
            (Of::Faces, false) => "Move a face of",
            (Of::Edges, _) => "Move an edge of",
            _ => "Move a corner of",
        };
        let same = |block: Option<Block>| {
            block.is_some_and(|now| {
                pull.grows
                    || (now.corners.len(), now.faces.len())
                        == (pull.block.corners.len(), pull.block.faces.len())
            })
        };
        if !same(shape.and_then(Shape3::block)) {
            // Corners became one: the numbers aren't what they were.
            self.pulling.clear();
        }
        self.say_pulled3(Ok(()), what, pull.id);
    }

    /// Puts the block and what's under it back as they were.
    fn put_back_block3(&mut self, pull: &Pull) {
        let is = self
            .world
            .get_mut(pull.id)
            .and_then(|e| e.in3d.as_deref_mut());
        if let Some(is) = is {
            is.shape = Some((*pull.was).clone());
        }
        self.world.put3(pull.id, &pull.place);
        for (child, place) in &pull.under {
            self.world.put3(*child, place);
        }
    }

    /// Has the block be as the drag has pulled it: as it last was where it can't be.
    fn pull_to3(&mut self, pull: &Pull) {
        let own = pull.place.turn.back(pull.by);
        let by = own.map(|v| f64::from(v / pull.place.size.max(f32::EPSILON)));
        let mut block = pull.block.clone();
        let done = if by == [0.0; 3] {
            Ok(())
        } else if pull.grows {
            block.pull(&self.pulling.faces(), by)
        } else {
            block.move_corners(&self.pulling.corners(&pull.block), by)
        };
        if done.is_err() || (by != [0.0; 3] && block.holds() <= 0.0) {
            return;
        }
        self.put_back_block3(pull);
        if by != [0.0; 3]
            && let Err(why) = self.be_block3(pull.id, &block)
        {
            self.message = Some(why.words().to_string());
        }
    }

    /// The line a click would cut across along, and that click.
    fn cut_across3(
        &mut self,
        response: &egui::Response,
        view: &View3,
        at: Pos2,
        (id, place, block): (EntityId, &Place3, &Block),
    ) {
        self.pulling.cut = None;
        let (from, way) = view.line(at);
        let own_from = place.into_own(from).map(f64::from);
        let own_way = place.turn.back(way).map(f64::from);
        let met = super::block_tool3d::first_met(block, own_from, own_way);
        let Some((face, far)) = met.filter(|_| response.hovered()) else {
            return;
        };
        let on = [0, 1, 2].map(|n| own_from[n] + own_way[n] * far);
        // Across the edge the mouse is nearest to.
        let nearest = block.faces[face].edges().min_by(|a, b| {
            let off = |[a, b]: &[u32; 2]| {
                let ends = [*a, *b].map(|n| near(block.corners[n as usize]));
                off_edge(near(on), ends)
            };
            off(a).total_cmp(&off(b))
        });
        let Some([a, b]) = nearest else {
            return;
        };
        let [a, b] = [a, b].map(|n| near(block.corners[n as usize]));
        let by = along(b, a, -1.0);
        let long = dot(by, by).sqrt().max(1.0e-9);
        let way = by.map(|v| v / long);
        let step = self.snapping.steps3().step / place.size.max(f32::EPSILON);
        let share = stepped(dot(way, along(near(on), a, -1.0)), step);
        if share <= 1.0e-4 || share >= long - 1.0e-4 {
            return;
        }
        let through = along(a, way, share);
        self.pulling.cut = Some((through, way));
        if response.clicked() {
            let mut made = block.clone();
            let done = made
                .cut_across(through.map(f64::from), way.map(f64::from), None)
                .and_then(|()| self.be_block3(id, &made));
            self.pulling.picked.clear();
            self.say_pulled3(done, "Cut across", id);
        }
    }

    /// The block's edges, what's picked of it and what's over the mouse.
    pub(super) fn draw_parts3(&self, ui: &egui::Ui, view: &View3) {
        let Some((_, place, block)) = self.pulled3().filter(|_| self.pulls_parts3()) else {
            return;
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        let own = |n: u32| place.point(near(block.corners[n as usize]));
        let quiet = colour::TEXT_PRIMARY.gamma_multiply(0.45);
        for ends in block.edges().keys() {
            line3(&painter, view, ends.map(own), quiet);
        }
        let screen = |at: V3| view.screen_of(at).map(|(at, _)| at);
        let thick = |[a, b]: [u32; 2], ink: Color32, wide: f32| {
            if let Some((a, b)) = screen(own(a)).zip(screen(own(b))) {
                painter.line_segment([a, b], Stroke::new(wide, ink));
            }
        };
        let show = |part: &Part, ink: Color32, fill: f32| match part {
            Part::Face(n) => {
                let Some(face) = block.faces.get(*n) else {
                    return;
                };
                let of = block
                    .pieces()
                    .into_iter()
                    .filter(|piece| piece.face as usize == *n);
                for piece in of {
                    let three: Vec<Pos2> = piece
                        .corners
                        .iter()
                        .filter_map(|n| screen(own(*n)))
                        .collect();
                    if three.len() == 3 {
                        let fill = ink.gamma_multiply(fill);
                        let shape = egui::Shape::convex_polygon(three, fill, Stroke::NONE);
                        painter.add(shape);
                    }
                }
                face.edges().for_each(|ends| thick(ends, ink, THICK));
            }
            Part::Edge(ends) => {
                if ends.iter().all(|n| (*n as usize) < block.corners.len()) {
                    thick(*ends, ink, THICK * 1.6);
                }
            }
            Part::Corner(n) => {
                let at = block.corners.get(*n as usize).map(|_| own(*n));
                if let Some(at) = at.and_then(screen) {
                    let room = Rect::from_center_size(at, vec2(9.0, 9.0));
                    painter.rect_filled(room, 1.0, ink);
                }
            }
        };
        if self.pulling.of == Of::Corners {
            for n in 0..block.corners.len() as u32 {
                if let Some(at) = screen(own(n)) {
                    painter.rect_filled(Rect::from_center_size(at, vec2(5.0, 5.0)), 0.0, quiet);
                }
            }
        }
        for part in &self.pulling.picked {
            show(part, colour::ACCENT, 0.3);
        }
        if let Some(part) = self
            .pulling
            .over
            .filter(|p| !self.pulling.picked.contains(p))
        {
            show(&part, colour::TEXT_PRIMARY, 0.12);
        }
        if let Some((through, way)) = self.pulling.cut {
            for ends in cut_lines(&block, through, way) {
                let ends = ends.map(|at| place.point(at));
                if let Some((a, b)) = screen(ends[0]).zip(screen(ends[1])) {
                    painter.line_segment([a, b], Stroke::new(THICK, colour::ACCENT));
                }
            }
        }
        let arrows = self.arrows3(&place, &block).into_iter();
        let seen = self.seen_arrows3(view, &place, &block);
        for (n, ((.., ink), ends)) in arrows.zip(seen).enumerate() {
            let Some([a, b]) = ends else {
                continue;
            };
            let lit = self.pulling.arrow == Some(n) && self.pulling.pull.is_none();
            let ink = if lit { colour::PIVOT } else { ink };
            painter.line_segment([a, b], Stroke::new(2.0, ink));
            let way = (b - a).normalized();
            let side = way.rot90() * 4.5;
            let tip = vec![b + way * 13.0, b + side, b - side];
            painter.add(egui::Shape::convex_polygon(tip, ink, Stroke::NONE));
        }
        if let Some(pull) = &self.pulling.pull
            && let Some(at) = ui.input(|i| i.pointer.latest_pos())
        {
            let words = match pull.goes {
                Goes::Along(_, way) => {
                    let far = dot(way, pull.by);
                    let sign = if far > 0.0 { "+" } else { "" };
                    format!("{sign}{} m", plain(far))
                }
                Goes::On(..) => super::handles3d::moved_words(pull.by),
            };
            words_at(ui, &painter, at + vec2(16.0, 22.0), &words, true);
        }
    }

    /// The strip for a block that's picked, over the tools at `foot`: the room it takes.
    pub(super) fn pulling_strip3(&mut self, ui: &mut egui::Ui, area: Rect, foot: f32) -> Rect {
        let picks = ALL.map(|(of, icon, name, key, what)| NamedButton {
            icon: Some(icon),
            name,
            key,
            what,
            on: self.pulling.of == of,
        });
        let does = DOES.map(|(name, key, what)| NamedButton {
            icon: None,
            name,
            key,
            what,
            on: key == Key::K && self.pulling.cuts,
        });
        let groups: &[&[NamedButton<'_>]] = if self.pulling.of == Of::Faces {
            &[&picks, &does]
        } else {
            &[&picks]
        };
        let (room, clicked) = tool_bar::named_bar(ui, area, foot, "pulling", groups);
        match clicked {
            Some(n) if n < ALL.len() => {
                self.pulling.of = ALL[n].0;
                self.pulling.clear();
            }
            Some(n) => self.do_to_faces3(n - ALL.len()),
            None => {}
        }
        room
    }

    /// What the mouse does to a block's parts now.
    pub(super) fn pulling_hints3(&self) -> &'static [(&'static str, &'static str)] {
        if self.pulling.cuts {
            return &[("Click", "cuts all the way round"), ("Esc", "stop")];
        }
        match self.pulling.of {
            Of::Whole => &[],
            Of::Faces => &[
                ("Drag", "moves the face"),
                ("Shift + drag", "pulls a new piece out"),
                ("Alt + click", "all the way round"),
            ],
            Of::Edges => &[
                ("Drag", "moves the edge"),
                ("Ctrl + click", "one more"),
                ("Alt + click", "all round a face"),
            ],
            Of::Corners => &[
                ("Drag", "moves the corner"),
                ("Ctrl + click", "one more"),
                ("Alt + click", "all round a face"),
            ],
        }
    }

    /// What the faces picked are made of, and how that lies on them.
    pub(super) fn faces_card(&mut self, ui: &mut egui::Ui) {
        let faces = self.pulling.faces();
        if faces.is_empty() || !self.pulls_parts3() || self.pulling.pull.is_some() {
            return;
        }
        let Some((id, _, mut block)) = self.pulled3() else {
            return;
        };
        let Some(first) = faces.first().and_then(|n| block.faces.get(*n)).cloned() else {
            return;
        };
        let shape = self.world.in3d(id).and_then(|is| is.shape.clone());
        let Some(shape) = shape else {
            return;
        };
        let materials = self.material_file_choices();
        let before = shape.worn(first.wears).to_string();
        let (mut wears, mut laid) = (before.clone(), first.laid);
        let mut fits = false;
        let title = match faces.len() {
            1 => "Shape · 1 face".to_string(),
            n => format!("Shape · {n} faces"),
        };
        let own = self.material_looks.metres(&before);
        let pending = &mut self.pending;
        let what = || "Change what faces are made of".to_string();
        fields::card(ui, &title, |ui| {
            super::materials::file_row(ui, "Made of", &mut wears, &materials);
            fields::row(ui, "Picture", |ui| {
                let width = fields::share_of(ui, 2);
                let mut wide = laid.size * own;
                let number = Number {
                    range: 0.05..=200.0,
                    speed: 0.01,
                    ..Number::default()
                };
                let r =
                    fields::number_box(ui, "Picture's size", &mut wide, &number.unit(" m"), width);
                pending.note(&r, what);
                if r.changed() {
                    laid.size = wide / own;
                }
                let number = Number {
                    range: -360.0..=360.0,
                    speed: 1.0,
                    ..Number::default()
                };
                let r = fields::number_box(
                    ui,
                    "Picture's turn",
                    &mut laid.turn,
                    &number.unit("°"),
                    width,
                );
                pending.note(&r, what);
            });
            fields::row(ui, "Moved", |ui| {
                let width = fields::share_of(ui, 2);
                // On the card in metres right and up; a face keeps it in pictures.
                for (name, value) in ["Right", "Up"].into_iter().zip(&mut laid.moved) {
                    let mut metres = *value * laid.size;
                    let number = Number {
                        range: -1_000.0..=1_000.0,
                        speed: 0.01,
                        ..Number::default()
                    };
                    let r = fields::number_box(ui, name, &mut metres, &number.unit(" m"), width);
                    pending.note(&r, what);
                    if r.changed() {
                        *value = metres / laid.size;
                    }
                }
            });
            ui.horizontal(|ui| {
                let fit = widgets::plain(ui, "Fit it to the face");
                fits = fit
                    .on_hover_text("Its picture once across the face, from its lower left corner")
                    .clicked();
                let flat = widgets::plain(ui, "Flat");
                let says = "Its picture as its material has it: not turned, moved or resized";
                if flat.on_hover_text(says).clicked() {
                    laid = Laid::default();
                    pending.step = Some(what());
                }
            });
            let says = "A material dropped on a face goes on that face. With Whole, on all of it.";
            fields::tip_line(ui, says);
        });
        ui.add_space(size::CARD_GAP);
        if fits {
            laid = fitted(&block, faces[0], own);
            self.pending.step = Some(what());
        }
        if wears != before {
            self.wear_on_faces3(id, &faces, &wears);
            return;
        }
        if laid != first.laid {
            for n in &faces {
                if let Some(face) = block.faces.get_mut(*n) {
                    face.laid = laid;
                }
            }
            if let Err(why) = self.be_block3(id, &block) {
                self.message = Some(why.words().to_string());
            }
        }
    }

    /// Has the faces `faces` of the block `id` wear the material `key`: one undo step.
    fn wear_on_faces3(&mut self, id: EntityId, faces: &[usize], key: &str) {
        let is = self.world.in3d(id).and_then(|is| is.shape.clone());
        let Some((mut shape, mut block)) = is.and_then(|s| Some((s.clone(), s.block()?))) else {
            return;
        };
        // One that isn't a block yet has nowhere to keep it.
        if let Err(why) = shape.be_block(&block) {
            self.message = Some(why.words().to_string());
            return;
        }
        let made = game::in3d::Shape3::default().colour;
        let Some(number) = shape.number_of(key) else {
            self.message = Some("A block can have 64 materials: make another block".into());
            return;
        };
        if shape.material.is_empty() && shape.colour == made {
            // Its grey would only darken what it wears.
            shape.colour = [1.0; 3];
        }
        for n in faces {
            if let Some(face) = block.faces.get_mut(*n) {
                face.wears = number;
            }
        }
        if let Some(is) = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut()) {
            is.shape = Some(shape);
        }
        let done = self.be_block3(id, &block);
        self.say_pulled3(done, "Change what faces are made of on", id);
    }

    /// A material let go over a face of the block that's pulled about: it goes on that
    /// face. Whether it did.
    pub(super) fn drop_on_face3(&mut self, view: &View3, at: Pos2, key: &str) -> bool {
        if !self.pulls_parts3() || self.pulling.of != Of::Faces {
            return false;
        }
        let Some((id, place, block)) = self.pulled3() else {
            return false;
        };
        let Some(Part::Face(n)) = self.part_at3(view, at, (&place, &block)) else {
            return false;
        };
        let picked = self.pulling.faces();
        let faces = if picked.contains(&n) { picked } else { vec![n] };
        self.wear_on_faces3(id, &faces, key);
        true
    }
}

/// The way the faces go together: all the same way out, or the middle of theirs.
fn ways_out(block: &Block, faces: &[usize]) -> blocks::V3 {
    let sum = faces.iter().fold([0.0; 3], |sum: blocks::V3, n| {
        let out = block.out(*n);
        [0, 1, 2].map(|k| sum[k] + out[k])
    });
    let long = sum.iter().map(|v| v * v).sum::<f64>().sqrt();
    if long < 1.0e-6 {
        return faces.first().map_or([0.0, 1.0, 0.0], |n| block.out(*n));
    }
    sum.map(|v| v / long)
}

/// Any way on the level's flat place that's seen most from the front, through `at`.
fn on_the_flattest(view: &View3, at: V3) -> Goes {
    let ahead = view.eye.ways[2];
    // The ground first, unless it's hardly seen.
    let seen = [ahead[1].abs() * 1.6, ahead[0].abs(), ahead[2].abs()];
    let out = if seen[0] >= seen[1] && seen[0] >= seen[2] {
        [0.0, 1.0, 0.0]
    } else if seen[1] >= seen[2] {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    Goes::On(Sheet::new(at, out, None))
}

/// How far the mouse, now at `now`, has dragged `pull`, on steps this long.
fn dragged(view: &View3, pull: &Pull, now: Pos2, step: f32) -> V3 {
    match pull.goes {
        Goes::Along(at, way) => {
            // How far along it the line under the mouse passes nearest.
            let far = |on: Pos2| {
                let (from, look) = view.line(on);
                let lean = dot(look, way);
                let off = along(from, at, -1.0);
                (dot(off, way) - lean * dot(off, look)) / (1.0 - lean * lean).max(1.0e-6)
            };
            let lean = dot(view.eye.ways[2], way).abs();
            let by = if lean > 0.93 {
                // Straight at the eye, there's only up and down to tell by.
                let ahead = view.screen_of(at).map_or(1.0, |(_, ahead)| ahead);
                (pull.began.y - now.y) * view.units_a_point(ahead)
            } else {
                far(now) - far(pull.began)
            };
            way.map(|v| v * stepped(by, step))
        }
        Goes::On(sheet) => {
            let on = |at: Pos2| sheet.crossed(view.line(at)).map(|at| sheet.on(at));
            let Some((from, to)) = on(pull.began).zip(on(now)) else {
                return pull.by;
            };
            let [x, y] = [0, 1].map(|n| stepped(to[n] - from[n], step));
            along(sheet.right.map(|v| v * x), sheet.up, y)
        }
    }
}

/// How far `at` is from the line between two places.
fn off_edge(at: V3, [a, b]: [V3; 2]) -> f32 {
    let by = along(b, a, -1.0);
    let share = (dot(along(at, a, -1.0), by) / dot(by, by).max(1.0e-12)).clamp(0.0, 1.0);
    let off = along(at, along(a, by, share), -1.0);
    dot(off, off).sqrt()
}

/// Where the flat place through `at`, turned `way`, crosses the faces of `block`.
fn cut_lines(block: &Block, at: V3, way: V3) -> Vec<[V3; 2]> {
    let off = |p: V3| dot(way, along(p, at, -1.0));
    let mut all = Vec::new();
    for piece in block.pieces() {
        let three = piece.corners.map(|n| near(block.corners[n as usize]));
        let mut on = Vec::new();
        for n in 0..3 {
            let (a, b) = (three[n], three[(n + 1) % 3]);
            let (p, q) = (off(a), off(b));
            if (p > 0.0) != (q > 0.0) {
                on.push(along(a, along(b, a, -1.0), p / (p - q)));
            }
        }
        if let [a, b] = on[..] {
            all.push([a, b]);
        }
    }
    all
}

/// Everything all the way round from `part`: a face's ring of faces with four sides, or
/// all the edges or corners round a face it's on.
fn all_round(block: &Block, part: Part) -> BTreeSet<Part> {
    let edges = block.edges();
    let beside = |edge: [u32; 2], n: usize| {
        let key = [edge[0].min(edge[1]), edge[0].max(edge[1])];
        edges.get(&key)?.iter().copied().find(|other| *other != n)
    };
    let ring_of = |n: usize| {
        let face = &block.faces[n];
        (face.rings.len() == 1 && face.rings[0].len() == 4).then(|| face.rings[0].clone())
    };
    let round = |n: usize| match part {
        Part::Edge(_) => block.faces[n]
            .edges()
            .map(|[a, b]| Part::Edge([a.min(b), a.max(b)]))
            .collect::<BTreeSet<Part>>(),
        _ => block.faces[n].corners().map(Part::Corner).collect(),
    };
    match part {
        Part::Face(first) => {
            let mut all = BTreeSet::from([part]);
            // Out by its first and third edges: the way round that stays as high.
            let Some(ring) = ring_of(first) else {
                return all;
            };
            let up = |[a, b]: [u32; 2]| {
                let [a, b] = [a, b].map(|n| block.corners[n as usize]);
                (a[1] - b[1]).abs()
            };
            let from = usize::from(up([ring[1], ring[2]]) > up([ring[0], ring[1]]));
            for side in [from, from + 2] {
                let (mut n, mut edge) = (first, [ring[side], ring[(side + 1) % 4]]);
                while let Some(next) = beside(edge, n) {
                    if !all.insert(Part::Face(next)) {
                        break;
                    }
                    let Some(ring) = ring_of(next) else {
                        all.remove(&Part::Face(next));
                        break;
                    };
                    let at = (0..4).find(|k| ring[*k] == edge[1] && ring[(k + 1) % 4] == edge[0]);
                    let Some(at) = at else {
                        break;
                    };
                    edge = [ring[(at + 2) % 4], ring[(at + 3) % 4]];
                    n = next;
                }
            }
            all
        }
        Part::Edge(ends) => edges
            .get(&ends)
            .and_then(|on| on.first())
            .map_or_else(|| BTreeSet::from([part]), |n| round(*n)),
        Part::Corner(corner) => {
            let on =
                (0..block.faces.len()).find(|n| block.faces[*n].corners().any(|own| own == corner));
            on.map_or_else(|| BTreeSet::from([part]), round)
        }
    }
}

/// How a picture that's `wide` metres lies to be as wide as the face `n`, from its left
/// and its foot.
fn fitted(block: &Block, n: usize, wide: f32) -> Laid {
    let mut plain = block.clone();
    plain.faces[n].laid = Laid::default();
    let on: Vec<[f32; 2]> = plain.faces[n]
        .corners()
        .map(|corner| plain.lies(n, plain.corners[corner as usize]))
        .collect();
    let least = [0, 1].map(|k| on.iter().map(|at| at[k]).fold(f32::MAX, f32::min));
    let most = on.iter().map(|at| at[0]).fold(f32::MIN, f32::max);
    let size = ((most - least[0]) / wide).max(0.001);
    Laid {
        size,
        turn: 0.0,
        moved: least.map(|v| v / size),
    }
}

#[cfg(test)]
#[path = "block_pulling3d_tests.rs"]
mod tests;
