//! The ready-made character in the editor (Alpha 1): its card in
//! Properties, and its jump drawn in the view while it's picked, so a
//! level is built to fit the jump.

use super::Editor;
use super::look_card::{chosen_named, named_choice};
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Number};
use crate::ui::widgets;
use eframe::egui;
use game::character::{Character, FASTEST, HIGHEST, Keeps, LONGEST};
use game::input::{Action, Actions};
use game::world::{EntityId, World};

/// The jump's colour in the view: the mock-up's warm yellow.
const ARC: egui::Color32 = egui::Color32::from_rgb(0xf0, 0xc0, 0x5a);

/// The grace after an edge, in the view: green.
const GRACE: egui::Color32 = egui::Color32::from_rgb(0x5a, 0xd0, 0x8a);

/// Said for a clip not chosen, which game code plays instead.
const TO_CODE: &str = "Left to game code";

/// The actions a character can move with (axes) and jump with
/// (buttons), by name, each with `now` added if the project lacks it, so
/// the card still says what it's set to.
pub(super) fn action_names(actions: &Actions, axis: bool, now: &str) -> Vec<String> {
    let mut names: Vec<String> = actions
        .0
        .iter()
        .filter(|(_, a)| matches!(a, Action::Axis { .. }) == axis)
        .map(|(n, _)| n.clone())
        .collect();
    if !now.is_empty() && !names.iter().any(|n| n == now) {
        names.push(now.to_string());
    }
    names
}

/// The Character card of the entity `id`, if it has one (or it's `add`ed,
/// asked by + Component): Moving (run speed, and the times to speed up
/// and slow down), Jumping (height, time up, a lower jump when let go,
/// the grace after an edge, an early press, the fastest fall), the slopes
/// and steps it walks, how it is among bodies, and its
/// Keys (the actions it moves and jumps with, from Project settings ›
/// Input), and seen from above, its Look: whether it faces the way it
/// walks, and which of `clips` (its look's, by name; none when its look
/// plays none) it shows walking and standing. Its ⋯ menu removes it. Gives back an undo step's name when a
/// change is to be kept.
pub(super) fn character_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    actions: &Actions,
    clips: Option<&[String]>,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.character.clone();
    let mut character = before.clone();
    let mut holding = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut character {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Character",
                |ui| {
                    if widgets::menu_row(ui, "Remove the character", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    let mut number = |ui: &mut egui::Ui,
                                      pending: &mut Pending,
                                      label: &str,
                                      value: &mut f32,
                                      high: f32,
                                      decimals: usize,
                                      unit: &'static str,
                                      what: &str| {
                        fields::row(ui, label, |ui| {
                            let number = Number {
                                range: 0.0..=f64::from(high),
                                decimals,
                                speed: if decimals > 1 { 0.01 } else { 0.1 },
                                ..Number::default()
                            }
                            .unit(unit);
                            let r = fields::number_box(ui, label, value, &number, f32::INFINITY);
                            holding |= pending.note(&r, || whose(what));
                        });
                    };
                    fields::row(ui, "Seen from", |ui| {
                        let mut chosen = shown.top_down;
                        if widgets::segmented(
                            ui,
                            "Seen from",
                            &mut chosen,
                            &[(false, "The side"), (true, "Above")],
                        ) && chosen != shown.top_down
                        {
                            shown.top_down = chosen;
                            pending.step = Some(whose("view"));
                        }
                    });
                    let top_down = shown.top_down;
                    fields::group_heading(ui, "Moving");
                    number(
                        ui,
                        pending,
                        "Run speed",
                        &mut shown.run_speed,
                        FASTEST,
                        1,
                        " units/s",
                        "run speed",
                    );
                    number(
                        ui,
                        pending,
                        "Speeds up",
                        &mut shown.speed_up,
                        LONGEST,
                        2,
                        " s to full",
                        "speeding up",
                    );
                    number(
                        ui,
                        pending,
                        "Slows down",
                        &mut shown.slow_down,
                        LONGEST,
                        2,
                        " s to stop",
                        "slowing down",
                    );
                    // Jumping and falling are a side view's: greyed from
                    // above, kept in their places.
                    let jumping = ui.add_enabled_ui(!top_down, |ui| {
                        fields::group_heading(ui, "Jumping");
                        number(
                            ui,
                            pending,
                            "Height",
                            &mut shown.jump_height,
                            HIGHEST,
                            1,
                            " units",
                            "jump height",
                        );
                        let was = shown.time_up;
                        number(
                            ui,
                            pending,
                            "Time up",
                            &mut shown.time_up,
                            LONGEST,
                            2,
                            " s",
                            "jump's time up",
                        );
                        // A jump takes some time to rise: changed to less, it's the least.
                        if shown.time_up != was && shown.time_up < 0.01 {
                            shown.time_up = 0.01;
                        }
                        let r = fields::checkbox_row(
                            ui,
                            "Lower jump when let go",
                            &mut shown.lower_jump,
                        );
                        pending.note(&r, || whose("lower jump"));
                        number(
                            ui,
                            pending,
                            "After edge",
                            &mut shown.grace,
                            LONGEST,
                            2,
                            " s grace",
                            "grace after an edge",
                        );
                        number(
                            ui,
                            pending,
                            "Early press",
                            &mut shown.early_press,
                            LONGEST,
                            2,
                            " s counts",
                            "early jump press",
                        );
                        number(
                            ui,
                            pending,
                            "Falls at",
                            &mut shown.fastest_fall,
                            FASTEST,
                            1,
                            " units/s at most",
                            "fastest fall",
                        );
                    });
                    drop(jumping);
                    fields::group_heading(ui, "Slopes and steps");
                    number(
                        ui,
                        pending,
                        "Climbs",
                        &mut shown.climbs,
                        HIGHEST,
                        2,
                        " units high",
                        "steps climbed",
                    );
                    let mut own = shown.steepest.is_some();
                    let r = fields::checkbox_row(ui, "Its own steepest slope", &mut own);
                    pending.note(&r, || whose("steepest slope"));
                    if own != shown.steepest.is_some() {
                        shown.steepest = own.then_some(game::moving::STEEPEST);
                    }
                    if let Some(steepest) = &mut shown.steepest {
                        let (_, most) = game::moving::STEEPEST_RANGE;
                        let what = "steepest slope";
                        number(ui, pending, "Steepest", steepest, most, 0, "°", what);
                    }
                    for (on, words, what) in [
                        (&mut shown.even, "As fast along slopes", "speed on slopes"),
                        (&mut shown.leans, "Its up is the way it's turned", "way up"),
                    ] {
                        let r = fields::checkbox_row(ui, words, on);
                        pending.note(&r, || whose(what));
                    }
                    fields::group_heading(ui, "Among bodies");
                    let heaviest = game::body::HEAVIEST;
                    let what = "pushing";
                    number(
                        ui,
                        pending,
                        "Pushes",
                        &mut shown.pushes,
                        heaviest,
                        1,
                        " weight",
                        what,
                    );
                    let mut from_size = shown.weight.is_none();
                    let r =
                        fields::checkbox_row(ui, "Weighs what its size makes it", &mut from_size);
                    pending.note(&r, || whose("weight"));
                    if from_size != shown.weight.is_none() {
                        shown.weight = (!from_size).then_some(1.0);
                    }
                    if let Some(weight) = &mut shown.weight {
                        number(ui, pending, "Weight", weight, heaviest, 2, "", "weight");
                        *weight = weight.max(0.001);
                    }
                    let r =
                        fields::checkbox_row(ui, "Stands firm: nothing shoves it", &mut shown.firm);
                    pending.note(&r, || whose("standing firm"));
                    fields::row(ui, "Keeps", |ui| {
                        let choices = [
                            (Keeps::All, "All"),
                            (Keeps::Up, "Up"),
                            (Keeps::Nothing, "None"),
                        ];
                        if widgets::segmented(ui, "Speed kept", &mut shown.keeps, &choices) {
                            pending.step = Some(whose("speed kept"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Pushes is the heaviest thing it can move on level ground. Keeps is the speed it leaves a moving platform with. These and the slopes above count on full movement (Project settings › Physics).",
                    );
                    fields::group_heading(ui, "Keys (Project settings › Actions)");
                    for (label, axis, value, what) in [
                        ("Moves with", true, &mut shown.moves, "moving keys"),
                        ("Jump", false, &mut shown.jump, "jump key"),
                    ] {
                        let names = action_names(actions, axis, value);
                        let open = axis || !top_down;
                        fields::row(ui, label, |ui| {
                            ui.add_enabled_ui(open, |ui| {
                                let shown_names: Vec<&str> =
                                    names.iter().map(String::as_str).collect();
                                let now = names.iter().position(|n| n == value).unwrap_or(0);
                                let mut chosen = now;
                                if !shown_names.is_empty()
                                    && fields::dropdown(
                                        ui,
                                        label,
                                        &mut chosen,
                                        &shown_names,
                                        f32::INFINITY,
                                    )
                                    && chosen != now
                                {
                                    *value = names[chosen].clone();
                                    pending.step = Some(whose(what));
                                }
                            });
                        });
                    }
                    // Turning and clips are for a view from above: greyed
                    // from the side, kept in their places.
                    ui.add_enabled_ui(top_down && clips.is_some(), |ui| {
                        fields::group_heading(ui, "Its look, seen from above");
                        let r =
                            fields::checkbox_row(ui, "Faces the way it walks", &mut shown.turns);
                        pending.note(&r, || whose("turning"));
                        for (label, value, what) in [
                            ("Walking", &mut shown.walk_clip, "walking animation"),
                            ("Standing", &mut shown.stand_clip, "standing animation"),
                        ] {
                            fields::row(ui, label, |ui| {
                                let mut offered = vec![TO_CODE];
                                offered
                                    .extend(clips.unwrap_or_default().iter().map(String::as_str));
                                let was = value.clone();
                                let now = if was.is_empty() {
                                    TO_CODE
                                } else {
                                    was.as_str()
                                };
                                let (names, at) =
                                    named_choice(&offered, Some(now), "A missing animation");
                                let mut row = at;
                                if fields::dropdown(ui, label, &mut row, &names, f32::INFINITY)
                                    && row != at
                                    && let Some(Some(name)) = chosen_named(&offered, Some(now), row)
                                {
                                    *value = if name == TO_CODE { String::new() } else { name };
                                    pending.step = Some(whose(what));
                                }
                            });
                        }
                    });
                    let look = match clips {
                        None => {
                            " Its look plays no animations: choose an animations file on its Look card, and it can face the way it walks."
                        }
                        Some(_) if shown.walk_clip.is_empty() != shown.stand_clip.is_empty() => {
                            " Choose both a walking and a standing animation, or its animations are left to game code."
                        }
                        Some(_) => {
                            " An animation of four or eight ways shows the frames for the way it faces. Another animation game code plays, such as a swing, is left until code plays one of these two again."
                        }
                    };
                    let said = if top_down {
                        format!(
                            "Walks every way with {moves}, never faster on a slant, with no jumping or falling. It moves against colliders itself. Game code turns it off with characterOn, and hears HitWall when it walks into something.{look}",
                            moves = shown.moves,
                        )
                    } else {
                        format!(
                            "Runs across with {moves}, jumps with {jump}, and drops through a one-way platform with down on {moves} and {jump} together. It moves against colliders itself. Game code reads isOnGround, turns it off with characterOn, and hears Jumped and Landed.",
                            moves = shown.moves,
                            jump = shown.jump
                        )
                    };
                    widgets::sentence(ui, &said);
                },
            );
            if remove_asked.get() {
                character = None;
                pending.step = Some(format!("Remove {name}'s character"));
            }
        }
        None => {
            if add {
                character = Some(Box::new(Character::default()));
                pending.step = Some(format!("Make {name} a character"));
            }
        }
    }
    if character != before {
        world.get_mut(id)?.character = character;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A jump's points from its feet, across and up in units, at full run:
/// up to its height and back down to where it left, `steps` of them.
pub(super) fn jump_points(character: &Character, steps: usize) -> Vec<[f32; 2]> {
    let up = character.jump_speed();
    let pull = character.gravity();
    let air = 2.0 * character.time_up.max(0.01);
    (0..=steps)
        .map(|n| {
            let t = air * n as f32 / steps as f32;
            [character.run_speed * t, up * t - pull * t * t / 2.0]
        })
        .collect()
}

impl Editor {
    /// The picked character's jump, while stopped: a dashed arc from its
    /// feet the way it faces, at full run, with how high it goes and how
    /// far across; and the grace after an edge, a short green stretch
    /// ahead of it.
    pub(super) fn jump_arc(&self, ui: &egui::Ui, view: &View) {
        if self.running() {
            return;
        }
        let [id] = self.selection.ids() else {
            return;
        };
        let (Some(character), Some(placed)) = (
            self.world.get(*id).and_then(|e| e.character.as_deref()),
            self.world.world_transform(*id),
        ) else {
            return;
        };
        let way = if placed.flip_x { -1.0 } else { 1.0 };
        let feet = placed.position;
        let at = |p: [f32; 2]| view.screen_of([feet[0] + p[0] * way, feet[1] + p[1]]);
        let painter = ui.painter().with_clip_rect(view.picture);
        let points: Vec<egui::Pos2> = jump_points(character, 32).into_iter().map(at).collect();
        painter.extend(egui::Shape::dashed_line(
            &points,
            egui::Stroke::new(1.5, ARC),
            5.0,
            4.0,
        ));
        let font = egui::FontId::proportional(11.0);
        // Its height: a dotted line at the top.
        let height = character.jump_height;
        let across = character.jump_across();
        let top_left = at([-across * 0.25, height]);
        let top_right = at([across * 0.75, height]);
        painter.extend(egui::Shape::dotted_line(
            &[top_left, top_right],
            ARC,
            6.0,
            1.0,
        ));
        painter.text(
            top_right + egui::vec2(6.0 * way, 0.0),
            if way > 0.0 {
                egui::Align2::LEFT_CENTER
            } else {
                egui::Align2::RIGHT_CENTER
            },
            format!("{} units high", trimmed(height)),
            font.clone(),
            ARC,
        );
        painter.text(
            at([across, 0.0]) + egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_TOP,
            format!("{} units across, at full run", trimmed(across)),
            font.clone(),
            ARC,
        );
        // The grace after an edge: how far it runs in that time.
        if character.grace > 0.0 {
            let ahead = character.run_speed * character.grace;
            let (from, to) = (at([0.0, 0.0]), at([-ahead, 0.0]));
            painter.line_segment([from, to], egui::Stroke::new(2.0, GRACE));
            painter.text(
                to + egui::vec2(-4.0 * way, -10.0),
                if way > 0.0 {
                    egui::Align2::RIGHT_BOTTOM
                } else {
                    egui::Align2::LEFT_BOTTOM
                },
                format!("still jumps {} s after the edge", trimmed(character.grace)),
                font,
                GRACE,
            );
        }
    }
}

/// `value` with at most two decimals and no trailing zeros.
fn trimmed(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_switches_a_character_to_walking_seen_from_above() {
        use crate::ui::test_window::{Window, click};
        let mut world = World::default();
        let id = world.spawn("Hero", game::world::Transform::default());
        world.get_mut(id).unwrap().character = Some(Box::new(Character::default()));
        let mut pending = Pending::default();
        let actions = Actions::default();
        let mut window = Window::high(700.0);
        let mut steps = Vec::new();
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            if let Some(step) =
                character_card(ui, &mut world, &mut pending, id, false, &actions, None)
            {
                steps.push(step);
            }
        };
        window.frame(vec![], &mut draw);
        let above = window.find("Seen from: Above").center();
        click(&mut window, above, &mut draw);
        window.frame(vec![], &mut draw);
        assert!(world.get(id).unwrap().character.as_ref().unwrap().top_down);
        assert_eq!(steps, ["Change Hero's view"]);
    }

    #[test]
    fn the_card_chooses_the_walking_clip_and_turning_seen_from_above() {
        use crate::ui::test_window::{Window, click};
        let mut world = World::default();
        let id = world.spawn("Farmer", game::world::Transform::default());
        world.get_mut(id).unwrap().character = Some(Box::new(Character {
            top_down: true,
            ..Character::default()
        }));
        let clips = ["Idle".to_string(), "Walk".to_string()];
        let mut pending = Pending::default();
        let actions = Actions::default();
        let mut window = Window::high(900.0);
        let mut steps = Vec::new();
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            steps.extend(character_card(
                ui,
                &mut world,
                &mut pending,
                id,
                false,
                &actions,
                Some(&clips),
            ));
        };
        window.frame(vec![], &mut draw);
        let turning = window.find("Faces the way it walks").center();
        click(&mut window, turning, &mut draw);
        let walking = window.find("Walking").center();
        click(&mut window, walking, &mut draw);
        window.frame(vec![], &mut draw);
        let walk = window.find("Walk").center();
        click(&mut window, walk, &mut draw);
        window.frame(vec![], &mut draw);
        let c = world.get(id).unwrap().character.clone().unwrap();
        assert!(!c.turns);
        assert_eq!((c.walk_clip.as_str(), c.stand_clip.as_str()), ("Walk", ""));
        assert_eq!(
            steps,
            [
                "Change Farmer's turning",
                "Change Farmer's walking animation"
            ]
        );
    }

    #[test]
    fn a_jump_goes_up_to_its_height_and_back_down_across_its_width() {
        let character = Character::default();
        let points = jump_points(&character, 40);
        let highest = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((highest - character.jump_height).abs() < 1e-3, "{highest}");
        let last = points.last().unwrap();
        assert!(last[1].abs() < 1e-3);
        assert!((last[0] - character.jump_across()).abs() < 1e-3);
    }

    #[test]
    fn a_jump_with_no_height_or_speed_stays_on_the_ground() {
        let character = Character {
            jump_height: 0.0,
            run_speed: 0.0,
            ..Character::default()
        };
        assert!(jump_points(&character, 8).iter().all(|p| p == &[0.0, 0.0]));
    }

    #[test]
    fn the_card_offers_axes_to_move_with_and_buttons_to_jump_with() {
        let actions = Actions::default();
        assert_eq!(action_names(&actions, true, "Move"), ["Move"]);
        assert_eq!(action_names(&actions, false, "Jump"), ["Jump"]);
        // One the project lacks is still named.
        assert_eq!(action_names(&actions, false, "Hop"), ["Jump", "Hop"]);
    }

    #[test]
    fn numbers_are_shown_short() {
        assert_eq!(trimmed(3.0), "3");
        assert_eq!(trimmed(7.5), "7.5");
        assert_eq!(trimmed(0.1), "0.1");
    }
}
