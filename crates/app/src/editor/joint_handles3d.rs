//! What a joint in a 3D level is seen as over the view, and changed by hand
//! there: its two ends, and how far it turns, swings, slides or reaches.

use super::handles3d::{Steps3, plain, stepped};
use super::view3d::{View3, line3};
use crate::ui::theme::colour;
use eframe::egui::{self, Stroke};
use game::in3d::{SIZES, V3, along, cross, dot, length};
use game::joints::{Is, Joint};
use game::world::{EntityId, World};

/// How many pieces a turn is drawn in.
const PIECES: usize = 48;
/// The farthest a ball swings, in degrees.
const WIDEST: f32 = 180.0;

/// Something of a joint to take hold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum JointGrip {
    /// Where it's joined on its own entity.
    Own,
    /// Its other end.
    There,
    /// How far it goes: the less, or the more.
    Limit(usize),
    /// How far a ball swings.
    Swing,
}

/// A joint as it's seen: where it is, the ways it turns or goes, and how far.
#[derive(Debug, Clone)]
pub(super) struct Joint3 {
    is: Is,
    /// Its two ends, its other's first.
    there: V3,
    at: V3,
    /// What it turns about or goes along, and two ways across that.
    way: V3,
    ahead: V3,
    side: V3,
    /// How far out what turns is drawn, in metres.
    far: f32,
    /// How far it's turned since it was joined, in degrees.
    since: f32,
    limits: Option<[f32; 2]>,
    swings: Option<f32>,
    /// Its other end is its own to move.
    is_apart: bool,
}

impl Joint3 {
    /// The joint of `id`, if it has one that's on.
    pub(super) fn of(world: &World, id: EntityId) -> Option<Self> {
        let joint = world.get(id)?.joint.as_deref()?;
        let ([there, at], way) = world.joint_ends3(id)?;
        let solid = joint.solid.as_deref();
        // Towards its middle, if that's off what it turns about.
        let middle = world.place3(id).map_or(at, |place| place.point([0.0; 3]));
        let [ahead, side] = across(way, along(middle, there, -1.0));
        Some(Self {
            is: joint.is,
            there,
            at,
            way,
            ahead,
            side,
            far: drawn_out(world, id),
            since: world.joint_now(id).map_or(0.0, |now| now.angle),
            limits: joint.limits,
            swings: solid.and_then(|s| s.swings),
            is_apart: joint.is.has_length() || solid.is_some_and(|s| s.there.is_some()),
        })
    }

    /// The way from its other end to it, for one with a length.
    fn reaches(&self) -> V3 {
        let off = along(self.at, self.there, -1.0);
        let far = length(off);
        if far > 1.0e-3 {
            off.map(|v| v / far)
        } else {
            [0.0, -1.0, 0.0]
        }
    }

    /// The place `out` from `from` once it's turned to `degrees`.
    fn round(&self, from: V3, out: f32, degrees: f32) -> V3 {
        let (sin, cos) = (degrees - self.since).to_radians().sin_cos();
        along(along(from, self.ahead, out * cos), self.side, out * sin)
    }

    /// How far out how far it turns is drawn: nearer for a ball, whose swing's
    /// drawn too.
    fn out(&self) -> f32 {
        if self.is == Is::Ball {
            0.6 * self.far
        } else {
            self.far
        }
    }

    /// The middle and the size of the ring a ball swings within.
    fn rim(&self, swings: f32) -> (V3, f32) {
        let (sin, cos) = swings.to_radians().sin_cos();
        (along(self.there, self.way, self.far * cos), self.far * sin)
    }

    /// Everything of it to take hold of, and where in the world.
    pub(super) fn grips(&self) -> Vec<(JointGrip, V3)> {
        let mut grips = vec![(JointGrip::Own, self.at)];
        if self.is_apart {
            grips.push((JointGrip::There, self.there));
        }
        let limits = self
            .limits
            .into_iter()
            .flat_map(|l| l.into_iter().enumerate());
        for (n, limit) in limits {
            let at = match self.is {
                Is::Pin | Is::Ball => self.round(self.there, self.out(), limit),
                Is::Slider => along(self.there, self.way, limit),
                Is::Elastic => along(self.there, self.reaches(), limit),
                Is::Rope if n == 1 => along(self.there, self.reaches(), limit),
                _ => continue,
            };
            grips.push((JointGrip::Limit(n), at));
        }
        if let (Is::Ball, Some(swings)) = (self.is, self.swings) {
            let (from, out) = self.rim(swings);
            grips.push((JointGrip::Swing, along(from, self.ahead, out)));
        }
        grips
    }

    /// The flat the mouse is followed on while `grip` is dragged, by where it
    /// goes through and the way it faces, seen the way `looking`.
    pub(super) fn flat(&self, grip: JointGrip, looking: V3) -> Option<(V3, V3)> {
        let grips = self.grips();
        let (_, at) = grips.into_iter().find(|(g, _)| *g == grip)?;
        // Facing the eye, but for the way it goes along.
        let facing = |way: V3| {
            let left = along(looking, way, -dot(looking, way));
            let far = length(left);
            (far > 1.0e-3).then(|| left.map(|v| v / far))
        };
        let out = match (grip, self.is) {
            (JointGrip::Own | JointGrip::There, _) => looking,
            (JointGrip::Swing, _) => self.side,
            (_, Is::Pin | Is::Ball) => self.way,
            (_, Is::Slider) => facing(self.way)?,
            _ => facing(self.reaches())?,
        };
        Some((at, out))
    }

    /// How far it goes when `grip` is at `to`, in degrees or metres, having
    /// been `was`.
    fn reached(&self, grip: JointGrip, to: V3, was: f32) -> f32 {
        let off = along(to, self.there, -1.0);
        if grip == JointGrip::Swing {
            let up = dot(off, self.way);
            return dot(off, self.ahead).max(0.0).atan2(up).to_degrees();
        }
        match self.is {
            Is::Pin | Is::Ball => {
                let turned = dot(off, self.side).atan2(dot(off, self.ahead));
                let turned = turned.to_degrees() + self.since;
                // The turn nearest to how it was, so it may go right round.
                turned + 360.0 * ((was - turned) / 360.0).round()
            }
            Is::Slider => dot(off, self.way),
            _ => dot(off, self.reaches()),
        }
    }

    /// Draws it: a line between its two ends, a ring on what holds it, and for
    /// one that's `picked` what it turns about and how far it goes.
    pub(super) fn draw(&self, painter: &egui::Painter, view: &View3, off: bool, picked: bool) {
        let ink = colour::JOINT.gamma_multiply(match (off, picked) {
            (true, _) => 0.25,
            (_, true) => 1.0,
            _ => 0.6,
        });
        line3(painter, view, [self.there, self.at], ink);
        let line = Stroke::new(if picked { 2.0 } else { 1.5 }, ink);
        if let Some((spot, _)) = view.screen_of(self.there) {
            painter.circle_stroke(spot, 5.0, line);
        }
        if let Some((spot, _)) = view.screen_of(self.at) {
            painter.circle_filled(spot, 2.5, ink);
        }
        if !picked || matches!(self.is, Is::Weld | Is::Pull | Is::Rod) {
            return;
        }
        let thin = ink.gamma_multiply(0.7);
        if self.is.has_length() {
            if let Some([low, high]) = self.limits {
                let low = if self.is == Is::Rope { 0.0 } else { low };
                let ends = [low, high].map(|far| along(self.there, self.reaches(), far));
                line3(painter, view, ends, thin);
            }
            return;
        }
        if self.is == Is::Slider {
            let ends = self.limits.unwrap_or([-1.0, 1.0]);
            line3(
                painter,
                view,
                ends.map(|far| along(self.there, self.way, far)),
                ink,
            );
            return;
        }
        let ends = [-self.far, self.far].map(|to| along(self.there, self.way, to));
        line3(painter, view, ends, thin);
        let arc = |from: V3, wide: f32, [low, high]: [f32; 2]| {
            let step = (high - low) / PIECES as f32;
            for n in 0..PIECES {
                let ends = [n, n + 1].map(|n| self.round(from, wide, low + step * n as f32));
                line3(painter, view, ends, thin);
            }
        };
        if let (Is::Ball, Some(swings)) = (self.is, self.swings) {
            let (rim, wide) = self.rim(swings);
            arc(rim, wide, [0.0, 360.0]);
            for turned in [0.0, 90.0, 180.0, 270.0] {
                let to = self.round(rim, wide, turned + self.since);
                line3(painter, view, [self.there, to], thin);
            }
        }
        match (self.is, self.limits) {
            (Is::Ball | Is::Pin, Some(limits)) => {
                arc(self.there, self.out(), limits);
                for end in limits {
                    let to = self.round(self.there, self.out(), end);
                    line3(painter, view, [self.there, to], thin);
                }
            }
            (Is::Pin | Is::Wheel, _) => arc(self.there, 0.5 * self.far, [0.0, 360.0]),
            _ => {}
        }
    }
}

/// Has `grip` of the joint of `id`, as it was `shown` when it was taken hold
/// of, be at `to`, landing on `steps`: what came of it, in words.
pub(super) fn drag(
    world: &mut World,
    id: EntityId,
    (shown, was): (&Joint3, &Joint),
    grip: JointGrip,
    to: V3,
    steps: Steps3,
) -> String {
    let place = |place: Option<game::in3d::Place3>| {
        let own = place.map_or(to, |place| place.into_own(to));
        own.map(|v| stepped(v, steps.step).clamp(-SIZES[1], SIZES[1]))
    };
    let own = place(world.place3(id));
    let there = place(was.to.and_then(|to| world.place3(to)));
    let Some(joint) = world.get_mut(id).and_then(|e| e.joint.as_mut()) else {
        return String::new();
    };
    let words =
        |[x, y, z]: V3| format!("{}, {}, {} m from its place", plain(x), plain(y), plain(z));
    let degrees = matches!(shown.is, Is::Pin | Is::Ball);
    let by = if degrees { steps.turns } else { steps.step };
    let said = |v: f32| format!("{}{}", plain(v), if degrees { "°" } else { " m" });
    match grip {
        JointGrip::Own => {
            joint.solid.get_or_insert_default().at = own;
            words(own)
        }
        JointGrip::There => {
            joint.solid.get_or_insert_default().there = Some(there);
            words(there)
        }
        JointGrip::Limit(n) => {
            let Some(limits) = was.limits else {
                return String::new();
            };
            let mut now = limits;
            let least = if shown.is.has_length() { 0.0 } else { f32::MIN };
            let far = stepped(shown.reached(grip, to, limits[n]), by).max(least);
            now[n] = if n == 0 {
                far.min(limits[1])
            } else {
                far.max(limits[0])
            };
            joint.limits = Some(now);
            let which = ["No less than", "No more than"][n];
            format!("{which} {}", said(now[n]))
        }
        JointGrip::Swing => {
            let far = stepped(shown.reached(grip, to, 0.0), by).clamp(0.0, WIDEST);
            joint.solid.get_or_insert_default().swings = Some(far);
            format!("Leans up to {}", said(far))
        }
    }
}

/// How far from its middle a turning joint of something is drawn, in metres:
/// as suits how big it is.
fn drawn_out(world: &World, id: EntityId) -> f32 {
    let shape = world.in3d(id).and_then(|is| is.shape.as_ref());
    let biggest = shape.map_or(1.0, |shape| shape.size.into_iter().fold(0.0, f32::max));
    let size = world.place3(id).map_or(1.0, |place| place.size);
    (0.5 * biggest * size).clamp(0.1, 1.0)
}

/// Two ways across `way`, each a quarter turn from the other about it: the
/// first towards `to`, if that's any way across it.
fn across(way: V3, to: V3) -> [V3; 2] {
    let off = |to: V3| {
        let flat = along(to, way, -dot(to, way));
        let far = length(flat);
        (far > 0.02).then(|| flat.map(|v| v / far))
    };
    let ways = [to, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let ahead = ways.into_iter().find_map(off).unwrap_or([0.0, 1.0, 0.0]);
    [ahead, cross(way, ahead)]
}

#[cfg(test)]
#[path = "joint_handles3d_tests.rs"]
mod tests;
