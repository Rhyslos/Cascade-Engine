//! Ends dragged in the view, while their entity is picked alone and the game
//! is stopped: a Trace's two, a ribbon trail's, a joint's, and the point an
//! area pulls to. Each is a round handle;
//! a drag moves it, onto the snapping step while snapping is on, as one undo
//! step.

use super::Editor;
use super::collider_shaping::HANDLE_REACH;
use super::selection::Quad;
use super::viewport::View;
use crate::ui::theme::colour;
use eframe::egui::{self, Stroke};
use game::trails::Kind;
use game::world::{EntityId, Transform, World};

/// An end of something on an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// Where its Trace starts (0) or ends (1).
    Trace(usize),
    /// One of its ribbon's.
    Ribbon(usize),
    /// Its joint's end on it.
    Joint,
    /// Its joint's other end, dragged from where it would be found.
    JointThere,
    /// How far its joint goes, the less or the more.
    Limit(usize),
    /// Its area's point, which it pulls to.
    Pull,
    /// Where its strands start, or are held.
    Strand(usize),
}

impl End {
    fn step(self, name: &str) -> String {
        match self {
            End::Trace(_) => format!("Move {name}'s Trace"),
            End::Ribbon(_) => format!("Move an end of {name}'s trail"),
            End::Joint | End::JointThere => format!("Move {name}'s joint"),
            End::Strand(_) => format!("Move an end of {name}'s strands"),
            End::Pull => format!("Move the point {name} pulls to"),
            End::Limit(_) => format!("Change how far {name}'s joint goes"),
        }
    }
}

/// The end being dragged, and where it was as the drag began.
#[derive(Debug, Default)]
pub(super) struct EndsDragged(Option<(EntityId, End, [f32; 2])>);

impl EndsDragged {
    /// Lets go of a drag going on, as something's undone in the middle of it.
    pub(super) fn let_go(&mut self) {
        self.0 = None;
    }
}

/// Every end of `id`'s, each from its entity's place.
fn ends_of(world: &World, id: EntityId) -> Vec<(End, [f32; 2])> {
    let Some(entity) = world.get(id) else {
        return Vec::new();
    };
    let mut ends = Vec::new();
    if let (Some(joint), Some([there, _])) = (entity.joint.as_deref(), world.joint_ends(id)) {
        // One with both ends in one place is moved whole.
        let apart = joint.there.is_some() || joint.is.has_length();
        if let Some(placed) = world.world_transform(id).filter(|_| apart) {
            ends.push((End::JointThere, placed.into_local(there)));
        }
        ends.push((End::Joint, joint.at));
        let shown = super::joint_card::limits_shown(world, id);
        if let Some(placed) = world.world_transform(id) {
            let shown = shown.into_iter().enumerate();
            ends.extend(shown.filter_map(|(n, p)| Some((End::Limit(n), placed.into_local(p?)))));
        }
    }
    if let Some(strand) = &entity.strand {
        ends.push((End::Strand(0), strand.at));
        ends.extend(strand.to.map(|to| (End::Strand(1), to)));
    }
    ends.extend(super::area_card::pulls_to(world, id).map(|at| (End::Pull, at)));
    if let Some(trace) = entity.trace.as_deref() {
        ends.extend([(End::Trace(1), trace.to), (End::Trace(0), trace.from)]);
    }
    if let Some(Kind::Ribbon { ends: two }) = entity.trail.as_deref().map(|t| t.kind) {
        ends.extend([(End::Ribbon(0), two[0]), (End::Ribbon(1), two[1])]);
    }
    ends
}

/// Puts an end of `id`'s at `at`, from its entity's place, as far off as it
/// may be.
fn set_end(world: &mut World, id: EntityId, end: End, at: [f32; 2]) {
    let far = match end {
        End::Strand(_) => game::strands::LONGEST,
        _ => game::colliders::BIGGEST,
    };
    let at = at.map(|v| v.clamp(-far, far));
    // The other end is kept as the other sees it.
    let to = world.get(id).and_then(|e| e.joint.as_ref()?.to);
    let there = world.world_transform(id).map(|placed| {
        let there = placed.then(&Transform::at(at)).position;
        let seen_by = to.and_then(|to| world.world_transform(to));
        seen_by.map_or(there, |seen| seen.into_local(there))
    });
    if let (End::Limit(which), Some(placed)) = (end, world.world_transform(id)) {
        let place = placed.then(&Transform::at(at)).position;
        super::joint_card::set_limit(world, id, which, place);
        return;
    }
    let Some(entity) = world.get_mut(id) else {
        return;
    };
    match end {
        End::Limit(_) => {}
        End::Strand(which) => {
            if let Some(strand) = entity.strand.as_mut() {
                match which {
                    0 => strand.at = at,
                    _ => strand.to = Some(at),
                }
            }
        }
        End::Pull => {
            let zone = entity.zone.as_mut();
            if let Some(area) = zone.and_then(|z| z.area.as_deref_mut()) {
                area.at = at;
            }
        }
        End::Trace(which) => {
            if let Some(trace) = entity.trace.as_deref_mut() {
                *(if which == 0 {
                    &mut trace.from
                } else {
                    &mut trace.to
                }) = at;
            }
        }
        End::Joint => {
            if let Some(joint) = entity.joint.as_mut() {
                joint.at = at;
            }
        }
        End::JointThere => {
            if let Some(joint) = entity.joint.as_mut() {
                joint.there = there;
            }
        }
        End::Ribbon(which) => {
            if let Some(Kind::Ribbon { ends }) = entity.trail.as_deref_mut().map(|t| &mut t.kind) {
                ends[which.min(1)] = at;
            }
        }
    }
}

impl Editor {
    /// The one picked, while stopped.
    fn has_ends(&self) -> Option<EntityId> {
        match self.selection.ids() {
            [id] if !self.running() && !self.world.get(*id)?.in_copy => Some(*id),
            _ => None,
        }
    }

    /// Takes the view's drags on the picked entity's ends. Whether it took
    /// them, so they don't pick or move things too.
    pub(super) fn drag_ends_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
    ) -> bool {
        let Some(id) = self.has_ends() else {
            self.ends_dragged.0 = None;
            return false;
        };
        let Some(placed) = self.world.world_transform(id) else {
            return false;
        };
        if let Some((on, end, before)) = self.ends_dragged.0.filter(|(on, ..)| *on == id) {
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(now) = ui.input(|i| i.pointer.latest_pos())
            {
                let step = self.snapping.step(self.pixels.per_unit);
                let to = super::collider_shaping::snapped(view.world_at(now), step);
                set_end(&mut self.world, on, end, placed.into_local(to));
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.ends_dragged.0 = None;
                let now = ends_of(&self.world, on)
                    .into_iter()
                    .find(|(e, _)| *e == end);
                if now.is_some_and(|(_, at)| at != before) {
                    let name = self.world.get(on).map_or("", |e| e.name.as_str());
                    let step = end.step(name);
                    self.commit(&step);
                }
            }
            return true;
        }
        if !response.drag_started_by(egui::PointerButton::Primary) {
            return false;
        }
        let Some(at) = ui.input(|i| i.pointer.press_origin()) else {
            return false;
        };
        if !view.picture.contains(at) || self.on_handle(view, shapes, at) {
            return false;
        }
        let on_screen = |p: [f32; 2]| view.screen_of(placed.then(&Transform::at(p)).position);
        let near = ends_of(&self.world, id)
            .into_iter()
            .find(|(_, p)| on_screen(*p).distance(at) <= HANDLE_REACH);
        self.ends_dragged.0 = near.map(|(end, p)| (id, end, p));
        near.is_some()
    }

    /// The handles of the picked entity's ends.
    pub(super) fn end_handles(&self, ui: &egui::Ui, view: &View) {
        let Some(id) = self.has_ends() else {
            return;
        };
        let Some(placed) = self.world.world_transform(id) else {
            return;
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        for (_, p) in ends_of(&self.world, id) {
            let at = view.screen_of(placed.then(&Transform::at(p)).position);
            painter.circle(at, 4.0, colour::ACCENT, Stroke::new(1.5, colour::APP));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trace_s_a_ribbon_s_and_a_joint_s_ends_are_found_and_put_elsewhere() {
        let mut world = World::default();
        let id = world.spawn("Sword", Transform::default());
        assert!(ends_of(&world, id).is_empty());
        let entity = world.get_mut(id).unwrap();
        entity.trace = Some(Box::default());
        let ribbon = game::trails::Trail::ribbon([[0.0, 0.0], [0.0, 1.0]]);
        entity.trail = Some(Box::new(ribbon));
        entity.joint = Some(Box::new(game::joints::Joint::new(game::joints::Is::Rope)));
        for (end, _) in ends_of(&world, id) {
            set_end(&mut world, id, end, [5.0, 6.0]);
        }
        let ends = ends_of(&world, id);
        assert_eq!(ends.len(), 6);
        assert!(ends.iter().all(|(_, at)| *at == [5.0, 6.0]));
    }

    #[test]
    fn a_strand_s_end_dragged_far_off_can_be_opened_again() {
        let mut world = World::default();
        let id = world.spawn("Vine", Transform::default());
        world.get_mut(id).unwrap().strand = Some(Box::default());
        set_end(&mut world, id, End::Strand(1), [5_000.0, 6.0]);
        let strand = world.get(id).unwrap().strand.as_ref().unwrap();
        assert_eq!(strand.to, Some([100.0, 6.0]));
        assert!(game::level::read(&game::level::write(&world)).is_ok());
    }
}
