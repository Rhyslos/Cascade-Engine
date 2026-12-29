//! A bone picked on a model's page, as the drawing the project lead approved
//! (`docs/design/limbs/`): its cards, whether it sways and how, and the model
//! moving on the stage so that's seen.

use super::Editor;
use super::material_page::slid;
use super::model_motion::BAR;
use super::stage3d::Sight;
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Pos2, Rect, Shape, Stroke, Ui, vec2};
use game::in3d::{Known3, Shells, V3, along, cross, length};
use game::limbs3::LimbIs;
use game::model_is::ModelIs;
use game::sways3::SwayIs;
use game::trying3::Trying3;
use models::Rows;
use std::sync::Arc;

/// How far a bone leans is drawn in this many pieces.
const PIECES: usize = 24;
/// The farthest one leans, in degrees.
const MOST_LEAN: f64 = 175.0;
/// How wide the ring it goes round is, for how far it reaches.
const RING: f32 = 0.7;
/// How much farther off it's seen from as it goes round.
pub(super) const ROOM: f32 = 1.5;
/// The slowest it goes round, for how far it reaches, in a second.
const SLOWEST: f32 = 0.7;
/// How wide the choice of its animation is.
const PLAYS_W: f32 = 150.0;
const ROUND_W: f32 = 190.0;

/// The model moving on the stage while a bone of it is picked.
#[derive(Default)]
pub(super) struct Moving {
    tried: Option<Trying3>,
    /// The animation it plays, by its name: none to stand as it's made.
    plays: Option<String>,
    going: bool,
    round: bool,
    /// It has been set going for something that sways.
    began: bool,
}

impl Moving {
    /// Whether it goes on by itself.
    pub(super) fn goes(&self) -> bool {
        self.going && self.tried.is_some()
    }

    /// Whether it goes round the stage.
    pub(super) fn is_round(&self) -> bool {
        self.round
    }

    /// No bone's picked: the next one starts afresh, moving as this did.
    pub(super) fn put_away(&mut self) {
        self.tried = None;
    }

    /// Sets it going the first time something that `sways` is picked: walking round,
    /// if it can walk.
    fn begin(&mut self, known: &Known3, sways: bool) {
        if !sways || self.began {
            return;
        }
        (self.began, self.going, self.round) = (true, true, true);
        let walks = |name: &str| name.to_ascii_lowercase().contains("walk");
        let own = known.owns().find(|own| own.round() && walks(own.name));
        let own = own.or_else(|| known.owns().find(|own| own.round() && own.goes() > 0.1));
        self.plays = own.map(|own| own.name.to_string());
    }

    /// Goes on by `seconds`, the model `file` of `shells` reaching so `far` and
    /// having its floor so high: where its bones are then.
    pub(super) fn go_on(
        &mut self,
        (shells, file, known): (&Arc<Shells>, &str, &Known3),
        (far, floor): (f32, f32),
        seconds: f32,
    ) -> Option<Vec<Rows>> {
        let plays = self.plays.as_deref();
        let own = plays.and_then(|name| known.own(name));
        if own.is_none() {
            self.plays = None;
        }
        let new = || Trying3::new(shells, file, floor);
        let is_new = self.tried.is_none();
        let tried = self.tried.get_or_insert_with(new);
        tried.follow(shells);
        tried.play(self.plays.as_deref());
        let fast = own.map_or(0.0, |own| own.goes() * own.is.speed);
        let round = [RING * far, fast.max(SLOWEST * far)];
        let round = self.round.then_some(round);
        // One that stands still is as its animation starts.
        let seconds = if self.going || is_new { seconds } else { 0.0 };
        tried.go_on(seconds, round);
        let (pose, place) = tried.stands();
        let skeleton = &known.moves.as_deref()?.skeleton;
        let pose = pose.unwrap_or_else(|| skeleton.rest());
        let places = skeleton.places(&pose).into_iter();
        Some(places.map(|own| models::after(&place, &own)).collect())
    }
}

/// Draws how far the bone `n` leans as it sways, whose bones are at `places`.
pub(super) fn draw_lean(
    painter: &egui::Painter,
    sight: &Sight,
    known: &Known3,
    places: &[Rows],
    n: usize,
) {
    let found = || {
        let is = known.sway_of(n)?;
        let bones = &known.moves.as_deref()?.skeleton.bones;
        // Where its animation would have it, near enough: as it's made on what
        // it's on.
        let own = bones[n].stands.rows();
        let made = bones[n]
            .on
            .map_or(own, |on| models::after(&places[on], &own));
        let end = models::put(&made, known.bone_end(n)?);
        Some((made.map(|row| row[3]), end, is.leans))
    };
    let Some((joint, end, leans)) = found() else {
        return;
    };
    let off = along(end, joint, -1.0);
    let (_, looking) = sight
        .spot(joint)
        .map_or(([0.0; 3], [0.0, 0.0, 1.0]), |spot| sight.line(spot));
    let side = cross(looking, off);
    let long = length(side);
    if long < 1.0e-6 {
        return;
    }
    let side: V3 = side.map(|v| v * length(off) / long);
    let arc = (0..=PIECES).filter_map(|n| {
        let share = n as f32 / PIECES as f32 * 2.0 - 1.0;
        let (sin, cos) = (leans * share).to_radians().sin_cos();
        let way = along(off.map(|v| v * cos), side, sin);
        sight.spot(along(joint, way, 1.0))
    });
    let arc: Vec<Pos2> = arc.collect();
    painter.add(Shape::line(arc, Stroke::new(1.5, colour::ACCENT)));
}

/// What the bone `n` of `known` is on, that has it sway too: its name.
fn sways_with(known: &Known3, is: &ModelIs, n: usize) -> Option<String> {
    let bones = &known.moves.as_deref()?.skeleton.bones;
    let mut on = bones[n].on;
    while let Some(up) = on {
        if let Some(own) = is.sways.get(&bones[up].name) {
            return own.all.then(|| bones[up].name.clone());
        }
        on = bones[up].on;
    }
    None
}

/// Whether the bone `n` goes limp by itself, with those on it.
fn limb_row(ui: &mut Ui, is: &mut ModelIs, known: &Known3, n: usize, name: &str) {
    let parts = known.parts();
    let at = parts.iter().position(|part| part.bone == n);
    if parts.is_empty() || at == Some(0) {
        return;
    }
    let mut own = at.is_some();
    let was = own;
    fields::row(ui, "Limp", |ui| {
        let words = "A limb of its own";
        fields::checkbox_words(ui, words, words, &mut own);
    });
    if own != was {
        let limb = LimbIs {
            own: Some(own),
            ..LimbIs::default()
        };
        is.limp.limbs.insert(name.to_string(), limb);
    }
}

fn sway_rows(ui: &mut Ui, is: &mut ModelIs, name: &str, with: Option<&str>) {
    let mut own = is.sways.contains_key(name);
    let was = own;
    fields::checkbox_line(ui, "Swings by itself as it moves", &mut own);
    if own != was {
        if own {
            is.sways.insert(name.to_string(), SwayIs::default());
        } else {
            is.sways.remove(name);
        }
    }
    let Some(sway) = is.sways.get_mut(name) else {
        let words = with.map_or(
            "For hair, a tail, a scarf, or a lantern on its ring.".to_string(),
            |with| format!("It sways with {with} already. Tick this to have it sway its own way."),
        );
        fields::tip_line_in(ui, &words, colour::TEXT_META);
        return;
    };
    slid(ui, "How loose", &mut sway.loose, 1.0);
    slid(ui, "Hangs", &mut sway.hangs, 1.0);
    fields::tip_line_in(
        ui,
        "How much it hangs straight down, whatever the animation does with it: hair a little, a lantern nearly all.",
        colour::TEXT_META,
    );
    fields::row(ui, "Leans", |ui| {
        let number = Number {
            range: 0.0..=MOST_LEAN,
            speed: 0.5,
            decimals: 0,
            unit: "°",
            ..Number::default()
        };
        let half = fields::share_of(ui, 2);
        fields::number_box(ui, "Leans", &mut sway.leans, &number, half);
        widgets::label(ui, "at most", text::row(), colour::TEXT_META);
    });
    fields::checkbox_line(ui, "Keeps out of its body", &mut sway.clear);
    fields::tip_line_in(
        ui,
        "By its limbs' own shapes, so hair lies on a back and a tail on a leg.",
        colour::TEXT_META,
    );
}

impl Editor {
    /// The bar under the stage while a bone of the model in front is picked, at the
    /// foot of `area`: what's left above it.
    pub(super) fn sway_foot(&mut self, ui: &mut Ui, area: Rect, known: &Known3) -> Rect {
        let page = &mut self.model_page;
        let bone = page.motion.bone();
        let sways = bone.is_some_and(|n| known.sway_of(n).is_some());
        let moving = &mut page.moving;
        moving.begin(known, sways);
        let (above, foot) = area.split_top_bottom_at_y(area.bottom() - BAR);
        ui.painter().rect_filled(foot, 0.0, colour::PANEL);
        let room = foot.shrink2(vec2(size::GAP, 0.5 * (BAR - size::FIELD_H)));
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(room)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let (icon, name) = if moving.going {
            (Icon::Pause, "Pause it")
        } else {
            (Icon::Play, "Have it move")
        };
        if fields::icon_button(&mut at, icon, name).clicked() {
            moving.going = !moving.going;
        }
        let names: Vec<String> = known.owns().map(|own| own.name.to_string()).collect();
        let mut words = vec!["No animation"];
        words.extend(names.iter().map(String::as_str));
        let plays = names
            .iter()
            .position(|name| Some(name) == moving.plays.as_ref());
        let mut chosen = plays.map_or(0, |n| n + 1);
        if fields::dropdown(&mut at, "Its animation", &mut chosen, &words, PLAYS_W) {
            moving.plays = chosen.checked_sub(1).map(|n| names[n].clone());
            moving.going = true;
        }
        at.allocate_ui(vec2(ROUND_W, size::FIELD_H), |ui| {
            let ways = [(false, "On the spot"), (true, "Goes round")];
            if widgets::segmented(ui, "Where it goes", &mut moving.round, &ways) {
                moving.going = true;
            }
        });
        at.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let words = "Going round, what sways has something to sway by";
            widgets::shortened(ui, words, text::small(), colour::TEXT_META);
        });
        above
    }

    /// The right column on a model's page while the bone `n` of it is picked.
    pub(super) fn bone_properties(&mut self, ui: &mut Ui, area: Rect, known: &Known3, n: usize) {
        let Some(open) = self.model_page.files.front_mut() else {
            return;
        };
        let bones = known.moves.as_deref().map(|moves| &moves.skeleton.bones);
        let Some((bones, bone)) = bones.and_then(|bones| Some((bones, bones.get(n)?))) else {
            return;
        };
        let before = open.file.clone();
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("bone settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let is = &mut open.file;
                fields::card(ui, "Bone", |ui| {
                    fields::row(ui, "Name", |ui| {
                        let on = bone.on.map(|on| format!(", on {}", bones[on].name));
                        let words = format!("{}{}", bone.name, on.unwrap_or_default());
                        widgets::shortened(ui, &words, text::row(), colour::TEXT_LABEL);
                    });
                    limb_row(ui, is, known, n, &bone.name);
                    let words = format!("In code: Bone.{}.{}", known.called, bone.name);
                    fields::tip_line_in(ui, &words, colour::TEXT_META);
                });
                ui.add_space(size::CARD_GAP);
                let with = sways_with(known, is, n);
                fields::card(ui, "Sways", |ui| {
                    sway_rows(ui, is, &bone.name, with.as_deref());
                });
                ui.add_space(size::CARD_GAP);
                if let Some(sway) = is.sways.get_mut(&bone.name) {
                    fields::card(ui, "And what's on it", |ui| {
                        fields::checkbox_line(ui, "Every bone after it, too", &mut sway.all);
                        let words = "A plait or a tail of six bones: say it on the first. Each is a little looser than the one before.";
                        fields::tip_line_in(ui, words, colour::TEXT_META);
                    });
                }
            });
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
    }
}

#[cfg(test)]
#[path = "model_sways_tests.rs"]
mod tests;
