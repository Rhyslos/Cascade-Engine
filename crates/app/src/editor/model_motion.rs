//! What moves on a model's page: its bones, listed and drawn over it, and its
//! animations, listed and played on the bar under it. What one of them has is
//! `model_animation.rs`'s.

use super::model_mix::Tried;
use super::stage3d::Sight;
use crate::ui::fields::{self, Renamed};
use crate::ui::frame::{self, TreeRow};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Stroke, Ui, vec2};
use game::animation_is::Own;
use game::in3d::Known3;
use models::{Pose, Rows, Skeleton};
use std::collections::BTreeSet;

/// How fast they may be played: a share of how fast they are.
const SPEEDS: [(f32, &str); 4] = [(0.25, "¼×"), (0.5, "½×"), (1.0, "1×"), (2.0, "2×")];
/// How high the bar is.
pub(super) const BAR: f32 = 36.0;

/// Something picked on its timeline: which, of those its animation has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Marked {
    /// A spell of a foot being down.
    Foot(usize),
    Moment(usize),
    /// Something code hears.
    Heard(usize),
    /// Something that strikes.
    Strike(usize),
}

/// What of a model's moving, and what's picked of its bones.
pub(super) struct Motion {
    /// The animation it's shown in, if it's in one: what it's kept by.
    pub(super) shown: Option<String>,
    pub(super) going: bool,
    /// How far into its file's it is, in seconds.
    pub(super) time: f32,
    speed: f32,
    /// Its bones are drawn over it.
    pub(super) bones: bool,
    bone: Option<usize>,
    /// The bones whose own are folded away.
    folded: BTreeSet<usize>,
    /// What's picked on the timeline.
    pub(super) marked: Option<Marked>,
    /// The mix that's tried, in place of an animation.
    pub(super) tried: Option<Tried>,
    /// What's being renamed, what's typed, and whether it started now.
    renaming: Option<(String, String, bool)>,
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
            marked: None,
            tried: None,
            renaming: None,
        }
    }
}

/// What was asked of one of the animations in the list.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Asked {
    /// To be called something else.
    Called(String),
    /// Another cut from it.
    Cut,
    /// To be as its file has it.
    AsMade,
    /// To be gone: a cut.
    Deleted,
}

impl Motion {
    /// The animation it's shown in, if it's in one.
    pub(super) fn own<'a>(&self, known: &'a Known3) -> Option<Own<'a>> {
        let key = self.shown.as_deref()?;
        known.owns().find(|own| own.key == key)
    }

    /// Goes on by `seconds`: the times of its file that went by, each from one
    /// to another.
    pub(super) fn go_on(&mut self, known: &Known3, seconds: f32) -> Vec<[f32; 2]> {
        if let Some(tried) = &mut self.tried {
            let by = if self.going { seconds } else { 0.0 };
            if !tried.go_on(known, by * self.speed) {
                self.tried = None;
            }
            return Vec::new();
        }
        let Some(own) = self.own(known) else {
            self.shown = None;
            return Vec::new();
        };
        let ([from, to], was) = (own.part(), self.time);
        self.time = self.time.clamp(0.0, own.animation.long);
        if !self.going || to <= from {
            return Vec::new();
        }
        self.time = was.clamp(from, to) + seconds * self.speed * own.is.speed;
        if self.time < to {
            return vec![[was, self.time]];
        }
        if own.round() {
            self.time = from + (self.time - from).rem_euclid(to - from);
            return vec![[was, to], [from, self.time]];
        }
        (self.time, self.going) = (to, false);
        vec![[was, to + 1.0e-3]]
    }

    /// Shows the animation kept by `key` from its start, playing.
    pub(super) fn show(&mut self, known: &Known3, key: &str) {
        self.shown = Some(key.to_string());
        self.time = self.own(known).map_or(0.0, |own| own.part()[0]);
        (self.going, self.marked, self.tried) = (true, None, None);
        self.bone = None;
    }

    /// Whether what's kept by `key` is being renamed.
    pub(super) fn renames(&self, key: &str) -> bool {
        self.renaming.as_ref().is_some_and(|(at, ..)| at == key)
    }

    /// Has what's kept by `key`, called `name`, be renamed in its row.
    pub(super) fn rename(&mut self, key: &str, name: &str) {
        self.renaming = Some((key.to_string(), name.to_string(), true));
    }

    /// The field over `row` that what's called `name` is renamed in: another
    /// name, once it's kept.
    pub(super) fn rename_row(&mut self, ui: &mut Ui, row: Rect, name: &str) -> Option<String> {
        let (key, typed, first) = self.renaming.as_mut()?;
        let words = row.shrink2(vec2(size::ROW_PAD, 0.0));
        let field = Rect::from_min_max(
            words.min + vec2(size::ROW_ICON + size::GAP, 1.0),
            words.max - vec2(0.0, 1.0),
        );
        let id = ui.id().with(("rename", key));
        let answer = fields::rename_in(ui, field, id, name, typed, *first);
        *first = false;
        match answer {
            Renamed::Typing => return None,
            Renamed::Leave => {}
            Renamed::Keep(now) => {
                self.renaming = None;
                return Some(now);
            }
        }
        self.renaming = None;
        None
    }

    /// Shows the time `at` of it, and stays there.
    pub(super) fn stay_at(&mut self, at: f32) {
        (self.time, self.going) = (at, false);
    }

    /// Plays it, or pauses it.
    fn play(&mut self, own: &Own<'_>) {
        self.going = !self.going;
        let [from, to] = own.part();
        if self.going && !(from..to).contains(&self.time) {
            self.time = from;
        }
    }

    /// The bone picked, while no animation or mix is.
    pub(super) fn bone(&self) -> Option<usize> {
        self.bone
            .filter(|_| self.shown.is_none() && self.tried.is_none())
    }

    /// Whether an animation or a mix is.
    pub(super) fn is_shown(&self) -> bool {
        self.shown.is_some() || self.tried.is_some()
    }

    /// Nothing's played, and no bone's picked.
    pub(super) fn stand(&mut self) {
        (self.shown, self.tried, self.marked) = (None, None, None);
        (self.bone, self.going) = (None, false);
    }

    /// How its skeleton stands now.
    pub(super) fn pose(&self, known: &Known3) -> Pose {
        let moves = known.moves.as_deref();
        if let Some(pose) = self.tried.as_ref().and_then(|tried| tried.pose(known)) {
            return pose;
        }
        let mut pose = moves.map_or_else(Pose::new, |moves| moves.skeleton.rest());
        if let Some(own) = self.own(known) {
            own.put(self.time - own.part()[0], &mut pose);
        }
        pose
    }

    /// A row for each bone, in the one it's on, those that sway saying so; a click
    /// picks it, has them drawn, and nothing play: whether one was picked.
    pub(super) fn bone_rows(
        &mut self,
        ui: &mut Ui,
        skeleton: &Skeleton,
        sways: &BTreeSet<usize>,
    ) -> bool {
        let mut was_picked = false;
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
                    count: if sways.contains(&n) { "sways" } else { "" },
                    count_ink: colour::TEXT_META,
                    draggable: false,
                },
            );
            if answer.fold_clicked {
                if !self.folded.remove(&n) {
                    self.folded.insert(n);
                }
            } else if answer.response.on_hover_text(&bone.name).clicked() {
                let picked = (self.bone() != Some(n)).then_some(n);
                self.stand();
                self.bone = picked;
                self.bones |= picked.is_some();
                was_picked |= picked.is_some();
            }
        }
        was_picked
    }

    /// A row for each animation; a click plays it, and another lets it stand as
    /// it's made again. What was asked of one, and what that one's kept by.
    pub(super) fn animation_rows(
        &mut self,
        ui: &mut Ui,
        known: &Known3,
    ) -> Option<(String, Asked)> {
        let mut asked = None;
        for own in known.owns() {
            let key = own.key;
            let is_shown = self.shown.as_deref() == Some(key);
            let icon = if is_shown && self.going {
                Icon::Pause
            } else {
                Icon::Play
            };
            let icon = Some((icon, colour::KIND_SKELETON));
            let once = if own.round() { "" } else { "once · " };
            let long = format!("{once}{:.1} s", own.long() / own.is.speed);
            let renamed = self.renames(key);
            // While it's renamed, the field is drawn over the row.
            let (name, quiet) = if renamed {
                ("", "")
            } else {
                (own.name, long.as_str())
            };
            let (row, response) = frame::list_row(ui, icon, name, quiet, 0, is_shown);
            if renamed && let Some(name) = self.rename_row(ui, row, own.name) {
                asked = Some((key.to_string(), Asked::Called(name)));
            }
            if response.double_clicked() {
                self.rename(key, own.name);
            } else if response.clicked() {
                if is_shown {
                    (self.shown, self.marked) = (None, None);
                } else {
                    self.show(known, key);
                }
            }
            let mut ask = |what: Asked| asked = Some((key.to_string(), what));
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Rename", "").clicked() {
                    self.rename(key, own.name);
                    ui.close();
                }
                if widgets::menu_row(ui, "Another cut from it", "").clicked() {
                    ask(Asked::Cut);
                    ui.close();
                }
                widgets::menu_line(ui);
                if own.is.cut_from.is_empty() {
                    let is_changed = !own.is.is_as_made();
                    let row = |ui: &mut Ui| widgets::menu_row(ui, "As its file has it", "");
                    if ui.add_enabled_ui(is_changed, row).inner.clicked() {
                        ask(Asked::AsMade);
                        ui.close();
                    }
                } else if widgets::menu_row(ui, "Delete", "").clicked() {
                    ask(Asked::Deleted);
                    ui.close();
                }
            });
        }
        asked
    }

    /// The bar over the timeline: playing `own`, the time, and how fast.
    pub(super) fn bar(&mut self, ui: &mut Ui, area: Rect, own: &Own<'_>) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let room = area.shrink2(vec2(size::GAP, 0.5 * (BAR - size::FIELD_H)));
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
            self.play(own);
        }
        let [from, to] = own.part();
        let mut words = |words: &str, wide: f32, ink| {
            let wide = vec2(wide, size::FIELD_H);
            let (spot, _) = at.allocate_exact_size(wide, egui::Sense::hover());
            widgets::words(&at, spot, Align2::LEFT_CENTER, words, text::mono(), ink);
        };
        let into = (self.time - from).clamp(0.0, to - from);
        words(&format!("{into:.2} s"), TIME_W, colour::TEXT_PRIMARY);
        words(&format!("of {:.2}", to - from), TIME_W, colour::TEXT_META);
        at.allocate_ui(vec2(SPEEDS_W, size::FIELD_H), |ui| {
            widgets::segmented(ui, "Speed", &mut self.speed, &SPEEDS);
        });
        at.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (tip, ink) = (
                "Drag the gold ends to trim it. Its file stays as it is.",
                colour::TEXT_META,
            );
            widgets::shortened(ui, tip, text::small(), ink);
        });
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
const TIME_W: f32 = 52.0;

#[cfg(test)]
mod tests {
    use super::*;
    use game::animation_is::AnimationIs;
    use game::model_is::ModelIs;
    use game::moves3::Moves3;
    use std::sync::Arc;

    /// One with an animation of two seconds that `is` so.
    fn known(is: AnimationIs) -> Known3 {
        let model = models::Model {
            skeleton: Some(Skeleton {
                bones: Vec::new(),
                hooks: Vec::new(),
                root: models::STRAIGHT,
            }),
            animations: vec![models::Animation {
                name: "Walk".into(),
                long: 2.0,
                ..Default::default()
            }],
            ..Default::default()
        };
        let shell = models::Shell::new(vec![[[0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]]);
        let is = ModelIs {
            animations: [("Walk".to_string(), is)].into(),
            ..ModelIs::default()
        };
        Known3 {
            called: "Hero".into(),
            worked: Default::default(),
            shell: Arc::new(game::in3d::Shell3::new(shell)),
            is: Arc::new(is),
            moves: Moves3::of(&model).map(Arc::new),
        }
    }

    #[test]
    fn it_goes_round_the_part_thats_used_and_stays_where_its_put() {
        let is = |round: bool| AnimationIs {
            from: 0.5,
            to: Some(1.5),
            round: Some(round),
            ..AnimationIs::default()
        };
        let (round, once) = (known(is(true)), known(is(false)));
        let mut motion = Motion {
            speed: 0.5,
            ..Motion::default()
        };
        motion.show(&round, "Walk");
        assert_eq!((motion.time, motion.going), (0.5, true));
        assert_eq!(motion.go_on(&round, 1.0), [[0.5, 1.0]]);
        assert_eq!(motion.go_on(&round, 1.5), [[1.0, 1.5], [0.5, 0.75]]);
        motion.go_on(&once, 9.0);
        assert_eq!((motion.time, motion.going), (1.5, false), "to its end");
        let own = once.own("Walk").unwrap();
        motion.play(&own);
        assert_eq!((motion.time, motion.going), (0.5, true), "from its start");
        motion.stay_at(1.8);
        assert!(motion.go_on(&once, 1.0).is_empty());
        assert_eq!(motion.time, 1.8, "past its end too, when it's put there");
        // Its file changed, and it's gone.
        let gone = Known3 {
            called: "Hero".into(),
            worked: Default::default(),
            moves: None,
            ..once
        };
        motion.go_on(&gone, 1.0);
        assert_eq!(motion.shown, None);
    }
}
