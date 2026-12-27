//! What moves on a model's page: its bones, listed and drawn over it, and its
//! animations, listed and played on the bar under it.

use super::stage3d::Sight;
use crate::ui::fields;
use crate::ui::frame::{self, TreeRow};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Stroke, Ui, pos2, vec2};
use models::{Animation, Pose, Rows, Skeleton};
use std::collections::BTreeSet;

/// How fast they may be played: a share of how fast they are.
const SPEEDS: [(f32, &str); 4] = [(0.25, "¼×"), (0.5, "½×"), (1.0, "1×"), (2.0, "2×")];
/// How high the bar is.
const BAR: f32 = 36.0;

/// What of a model's moving, and what's picked of its bones.
pub(super) struct Motion {
    /// The animation it's shown in, if it's in one.
    shown: Option<usize>,
    going: bool,
    /// How far into it, in seconds.
    time: f32,
    speed: f32,
    /// Its bones are drawn over it.
    pub(super) bones: bool,
    bone: Option<usize>,
    /// The bones whose own are folded away.
    folded: BTreeSet<usize>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            shown: None,
            going: false,
            time: 0.0,
            speed: 1.0,
            bones: false,
            bone: None,
            folded: BTreeSet::new(),
        }
    }
}

impl Motion {
    /// The animation it's shown in, if it's in one.
    pub(super) fn shown<'a>(&self, animations: &'a [Animation]) -> Option<&'a Animation> {
        self.shown.and_then(|n| animations.get(n))
    }

    /// Goes on by `seconds`, `round` and round or to its end; whether it's going.
    pub(super) fn go_on(&mut self, animations: &[Animation], seconds: f32, round: bool) -> bool {
        let Some(animation) = self.shown.and_then(|n| animations.get(n)) else {
            self.shown = None;
            return false;
        };
        if self.going && animation.long > 0.0 {
            self.time += seconds * self.speed;
            if round {
                self.time = self.time.rem_euclid(animation.long);
            }
            self.going = self.time < animation.long;
        }
        self.time = self.time.clamp(0.0, animation.long);
        self.going
    }

    /// How `skeleton` stands now.
    pub(super) fn pose(&self, skeleton: &Skeleton, animations: &[Animation]) -> Pose {
        let mut pose = skeleton.rest();
        if let Some(animation) = self.shown.and_then(|n| animations.get(n)) {
            animation.put(self.time, &mut pose);
        }
        pose
    }

    /// A row for each bone, in the one it's on; a click picks it and has them
    /// drawn.
    pub(super) fn bone_rows(&mut self, ui: &mut Ui, skeleton: &Skeleton) {
        let bones = &skeleton.bones;
        let mut has_own = vec![false; bones.len()];
        for on in bones.iter().filter_map(|bone| bone.on) {
            has_own[on] = true;
        }
        // How deep each is, or none for one folded away.
        let mut depths: Vec<Option<usize>> = Vec::with_capacity(bones.len());
        for (n, bone) in bones.iter().enumerate() {
            let depth = match bone.on {
                None => Some(0),
                Some(on) if self.folded.contains(&on) => None,
                Some(on) => depths[on].map(|depth| depth + 1),
            };
            depths.push(depth);
            let Some(depth) = depth else {
                continue;
            };
            let fold_id = ui.id().with(("bone", n));
            let answer = frame::tree_row(
                ui,
                &TreeRow {
                    name: &bone.name,
                    icon: Icon::Bones,
                    depth,
                    fold_room: true,
                    folded: has_own[n].then(|| self.folded.contains(&n)),
                    fold_id,
                    picked: self.bone == Some(n),
                    quiet: false,
                    band: None,
                    line_above: false,
                    drop_here: false,
                    marks: &[],
                    count: "",
                    count_ink: colour::TEXT_META,
                    draggable: false,
                },
            );
            if answer.fold_clicked {
                if !self.folded.remove(&n) {
                    self.folded.insert(n);
                }
            } else if answer.response.on_hover_text(&bone.name).clicked() {
                self.bone = (self.bone != Some(n)).then_some(n);
                self.bones |= self.bone.is_some();
            }
        }
    }

    /// A row for each animation; a click plays it, and another lets it stand as
    /// it's made again.
    pub(super) fn animation_rows(&mut self, ui: &mut Ui, animations: &[Animation]) {
        for (n, animation) in animations.iter().enumerate() {
            let is_shown = self.shown == Some(n);
            let icon = if is_shown && self.going {
                Icon::Pause
            } else {
                Icon::Play
            };
            let icon = Some((icon, colour::KIND_SKELETON));
            let long = format!("{:.1} s", animation.long);
            let (_, response) = frame::list_row(ui, icon, &animation.name, &long, 0, is_shown);
            if response.clicked() {
                self.shown = (!is_shown).then_some(n);
                (self.going, self.time) = (!is_shown, 0.0);
            }
        }
    }

    /// The bar at the foot of `area` that plays the animation shown, and says
    /// whether it goes `round`: what of `area` is left over it.
    pub(super) fn bar(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        animations: &[Animation],
        round: &mut bool,
    ) -> Rect {
        let Some(animation) = self.shown.and_then(|n| animations.get(n)) else {
            return area;
        };
        let foot = area.shrink(size::GAP);
        let bar = Rect::from_min_max(pos2(foot.left(), foot.bottom() - BAR), foot.max);
        ui.painter()
            .rect_filled(bar, size::radius::CONTROL, colour::PANEL);
        // What's under the bar isn't the stage's to drag.
        ui.interact(
            bar,
            ui.id().with("motion bar"),
            egui::Sense::click_and_drag(),
        );
        let room = bar.shrink2(vec2(size::GAP, 0.5 * (BAR - size::FIELD_H)));
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(room)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let (icon, name) = if self.going {
            (Icon::Pause, "Pause the animation")
        } else {
            (Icon::Play, "Play the animation")
        };
        if fields::icon_button(&mut at, icon, name).clicked() {
            self.going = !self.going;
            if self.going && self.time >= animation.long {
                self.time = 0.0;
            }
        }
        let name_w = widgets::width_of(ui, &animation.name, text::row()).min(room.width() * 0.25);
        let (name_room, _) =
            at.allocate_exact_size(vec2(name_w, size::FIELD_H), egui::Sense::hover());
        let (ink, font) = (colour::TEXT_PRIMARY, text::row());
        widgets::words_cut(
            ui,
            name_room,
            Align2::LEFT_CENTER,
            &animation.name,
            font,
            ink,
        );
        at.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.allocate_ui(vec2(SPEEDS_W, size::FIELD_H), |ui| {
                widgets::segmented(ui, "Speed", &mut self.speed, &SPEEDS);
            });
            ui.allocate_ui(vec2(LOOPS_W, size::FIELD_H), |ui| {
                let on = "Goes round and round in the game, not once";
                fields::checkbox_words(ui, "Loops", "Loops", round).on_hover_text(on);
            });
            let words = format!("{:.2} s", self.time);
            let (spot, _) =
                ui.allocate_exact_size(vec2(TIME_W, size::FIELD_H), egui::Sense::hover());
            let ink = colour::TEXT_META;
            widgets::words(ui, spot, Align2::RIGHT_CENTER, &words, text::mono(), ink);
            let mut time = f64::from(self.time);
            let long = f64::from(animation.long).max(1.0e-3);
            let slid = fields::slider(ui, "Time in the animation", &mut time, 0.0, long);
            if slid.changed() || slid.dragged() {
                (self.time, self.going) = (time as f32, false);
            }
        });
        Rect::from_min_max(area.min, pos2(area.right(), bar.top()))
    }

    /// Draws the bones over the model, each from where it is to those on it, at
    /// `places`.
    pub(super) fn draw_bones(
        &self,
        painter: &egui::Painter,
        sight: &Sight,
        skeleton: &Skeleton,
        places: &[Rows],
    ) {
        let at = |n: usize| sight.spot(places[n].map(|row| row[3]));
        let ink = |is_picked: bool| {
            if is_picked {
                colour::ACCENT
            } else {
                colour::KIND_SKELETON
            }
        };
        for (n, bone) in skeleton.bones.iter().enumerate() {
            let Some((from, to)) = bone.on.and_then(&at).zip(at(n)) else {
                continue;
            };
            let line = Stroke::new(1.5, ink(self.bone.is_some() && self.bone == bone.on));
            painter.line_segment([from, to], line);
        }
        for n in 0..skeleton.bones.len() {
            let is_picked = self.bone == Some(n);
            if let Some(spot) = at(n) {
                let round = if is_picked { 5.0 } else { 3.0 };
                painter.circle_filled(spot, round, ink(is_picked));
                if is_picked {
                    let words = spot + vec2(size::GAP + 2.0, 0.0);
                    let name = &skeleton.bones[n].name;
                    let ink = colour::TEXT_PRIMARY;
                    painter.text(words, Align2::LEFT_CENTER, name, text::small(), ink);
                }
            }
        }
    }
}

/// How much room the bar's speeds and its time take.
const SPEEDS_W: f32 = 150.0;
const TIME_W: f32 = 56.0;
const LOOPS_W: f32 = 64.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_round_and_round_as_fast_as_asked_and_stays_where_its_put() {
        let animations = [Animation {
            long: 2.0,
            ..Animation::default()
        }];
        let mut motion = Motion {
            shown: Some(0),
            going: true,
            speed: 0.5,
            ..Motion::default()
        };
        assert!(motion.go_on(&animations, 3.0, true));
        assert!((motion.time - 1.5).abs() < 1.0e-6);
        motion.go_on(&animations, 2.0, true);
        assert!((motion.time - 0.5).abs() < 1.0e-6, "round again");
        motion.going = true;
        assert!(!motion.go_on(&animations, 9.0, false), "once, to its end");
        assert_eq!(motion.time, 2.0);
        (motion.time, motion.going) = (0.5, false);
        assert!(!motion.go_on(&animations, 1.0, true));
        assert!((motion.time - 0.5).abs() < 1.0e-6);
        // Its file changed, and it's gone.
        assert!(!motion.go_on(&[], 1.0, true));
        assert_eq!(motion.shown, None);
    }
}
