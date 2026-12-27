//! The Character card in a 3D level and what a camera that goes round has on
//! its card, adding a character, and the outline that shows how big it is.

use super::Editor;
use super::character_card::action_names;
use super::properties::Picked;
use super::solid_cards3d::{Rows, weight_words};
use super::view3d::{View3, line3};
use crate::ui::fields;
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui::{self, Color32};
use game::character::{FASTEST, HIGHEST, LONGEST};
use game::character3::{Character3, MEASURES, Round3, STEEPEST, STRONGEST, pace};
use game::in3d::{Camera3, In3d, Is3, Place3, Shape3, Turn3, along};
use game::input::Actions;
use game::world::{EntityId, Transform, World};

/// How many sides the rounds of a character's outline have.
const ROUND: u32 = 24;
/// A new character's colours: itself, and what shows the way it faces.
const COLOURS: [[f32; 3]; 2] = [[0.34, 0.47, 0.60], [0.12, 0.13, 0.15]];

/// `own` with what changed from `before` to `after`.
pub(super) fn carry(own: &mut Character3, before: &Character3, after: &Character3) {
    macro_rules! carry {
        ($($field:ident)+) => { $(
            if after.$field != before.$field {
                own.$field.clone_from(&after.$field);
            }
        )+ };
    }
    carry!(high wide run_speed speed_up slow_down jump_height time_up lower_jump grace
        early_press fastest_fall swims low creeps flies any_way steepest climbs pushes weight layers firm turns
        moves jump crouch sprint sprints on);
}

/// Draws how big `character` is, standing at `place`, and the way it faces.
pub(super) fn draw(
    painter: &egui::Painter,
    view: &View3,
    place: &Place3,
    character: &Character3,
    ink: Color32,
) {
    let round = 0.5 * character.wide;
    let high = character.high.max(character.wide);
    let way = |n: u32| {
        let turn = Turn3::from_degrees([0.0, 360.0 * n as f32 / ROUND as f32, 0.0]);
        [turn.0[2][0] * round, turn.0[2][2] * round]
    };
    let line = |a, b| line3(painter, view, [place.point(a), place.point(b)], ink);
    for n in 0..ROUND {
        let ([s, c], [t, d]) = (way(n), way(n + 1));
        for y in [round, high - round] {
            line([s, y, c], [t, y, d]);
        }
        // Its two ends, seen from the front and from the side.
        let middle = if !(ROUND / 4..ROUND * 3 / 4).contains(&n) {
            high - round
        } else {
            round
        };
        line([s, middle + c, 0.0], [t, middle + d, 0.0]);
        line([0.0, middle + c, s], [0.0, middle + d, t]);
    }
    for [x, z] in [[round, 0.0], [-round, 0.0], [0.0, round], [0.0, -round]] {
        line([x, round, z], [x, high - round, z]);
    }
    line([0.0, 0.01, round], [0.0, 0.01, round * 2.5]);
}

/// A dropdown of the project's actions, those with two axes or those that are
/// buttons.
fn keys(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    actions: &Actions,
    (label, axis): (&str, bool),
    value: &mut String,
) {
    fields::row(ui, label, |ui| {
        let names = action_names(actions, axis, value);
        let shown: Vec<&str> = names.iter().map(String::as_str).collect();
        let now = names.iter().position(|n| n == value).unwrap_or(0);
        let mut chosen = now;
        if !shown.is_empty()
            && fields::dropdown(ui, label, &mut chosen, &shown, f32::INFINITY)
            && chosen != now
        {
            value.clone_from(&names[chosen]);
            rows.step("keys");
        }
    });
}

/// What it does now, and how fast it goes.
fn now_words(c: &Character3) -> String {
    let goes = c.going.unwrap_or_default();
    let does = if goes.climbs {
        "Climbing out"
    } else if goes.swims {
        "Swimming"
    } else if c.flies {
        "Flying"
    } else if goes.low {
        "Crouching"
    } else if goes.ground {
        "On the ground"
    } else {
        "In the air"
    };
    format!("{does}, {:.1} m/s", pace(&goes))
}

fn character_rows(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    (actions, layers): (&Actions, &[String]),
    c: &mut Character3,
) {
    let mut number = |ui: &mut egui::Ui, row, value: &mut f32, range| {
        rows.number(ui, row, value, range, false);
    };
    let time = [0.0, LONGEST];
    number(ui, ("High", " m", "height"), &mut c.high, MEASURES);
    number(ui, ("Wide", " m", "width"), &mut c.wide, MEASURES);
    c.wide = c.wide.min(c.high);
    number(
        ui,
        ("Crouching", " m high", "crouching height"),
        &mut c.low,
        [c.wide, c.high],
    );
    c.climbs = c.climbs.min(c.high);
    fields::group_heading(ui, "Moving");
    let fast = [0.0, FASTEST];
    number(ui, ("Runs", " m/s", "run speed"), &mut c.run_speed, fast);
    let sprints = ("Sprints", " m/s", "sprint speed");
    number(ui, sprints, &mut c.sprints, fast);
    number(
        ui,
        ("Speeds up", " s to full", "speeding up"),
        &mut c.speed_up,
        time,
    );
    number(
        ui,
        ("Slows down", " s to stop", "slowing down"),
        &mut c.slow_down,
        time,
    );
    number(
        ui,
        ("Crouched", " m/s", "crouching speed"),
        &mut c.creeps,
        fast,
    );
    number(ui, ("Swims", " m/s", "swimming"), &mut c.swims, fast);
    number(
        ui,
        ("Steps up", " m", "steps climbed"),
        &mut c.climbs,
        [0.0, c.high],
    );
    number(
        ui,
        ("Steepest", "°", "steepest slope"),
        &mut c.steepest,
        [0.0, STEEPEST],
    );
    let r = fields::checkbox_row(ui, "Faces the way it goes", &mut c.turns);
    rows.note(&r, "turning");
    let r = fields::checkbox_row(ui, "Flies", &mut c.flies);
    let r = r.on_hover_text("Nothing pulls it down, and it goes where the camera looks");
    rows.note(&r, "flying");
    let r = fields::checkbox_row(ui, "Stands the way gravity pulls", &mut c.any_way);
    let r = r.on_hover_text("Round a planet, or on a ceiling: an area pulls it there");
    rows.note(&r, "standing any way");
    fields::group_heading(ui, "Jumping");
    let mut number = |ui: &mut egui::Ui, row, value: &mut f32, range| {
        rows.number(ui, row, value, range, false);
    };
    number(
        ui,
        ("Height", " m", "jump height"),
        &mut c.jump_height,
        [0.0, HIGHEST],
    );
    number(
        ui,
        ("Time up", " s", "jump's time up"),
        &mut c.time_up,
        [0.01, LONGEST],
    );
    number(
        ui,
        ("After edge", " s grace", "grace after an edge"),
        &mut c.grace,
        time,
    );
    number(
        ui,
        ("Early press", " s counts", "early jump press"),
        &mut c.early_press,
        time,
    );
    number(
        ui,
        ("Falls at", " m/s at most", "fastest fall"),
        &mut c.fastest_fall,
        fast,
    );
    let r = fields::checkbox_row(ui, "Lower jump when let go", &mut c.lower_jump);
    rows.note(&r, "lower jump");
    fields::group_heading(ui, "Among bodies");
    let strong = [0.0, STRONGEST];
    rows.number(
        ui,
        ("Pushes", " t", "pushing"),
        &mut c.pushes,
        strong,
        false,
    );
    let heavy = [0.0001, STRONGEST];
    rows.number(ui, ("Weighs", " t", "weight"), &mut c.weight, heavy, false);
    let r = fields::checkbox_row(ui, "Stands firm", &mut c.firm);
    let r = r.on_hover_text("Nothing loose shoves it");
    rows.note(&r, "standing firm");
    fields::row(ui, "Layers", |ui| {
        if fields::layers(ui, &mut c.layers, layers) {
            rows.step("layers");
        }
    });
    fields::group_heading(ui, "Keys (Project settings › Actions)");
    keys(ui, rows, actions, ("Moves with", true), &mut c.moves);
    keys(ui, rows, actions, ("Jump", false), &mut c.jump);
    keys(ui, rows, actions, ("Crouch", false), &mut c.crouch);
    keys(ui, rows, actions, ("Sprint", false), &mut c.sprint);
    let said = format!(
        "Goes the way the camera looks with {}, and jumps with {}. It pushes things up to {} along level ground, and swims in water over its chest: {} rises, {} sinks, and it dives the way the camera looks.",
        c.moves,
        c.jump,
        weight_words(c.pushes),
        c.jump,
        c.crouch
    );
    widgets::sentence(ui, &said);
}

/// How a camera goes round what it's in: its rows on the Camera card, `inside`
/// being what that is.
pub(super) fn round_rows(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    actions: &Actions,
    camera: &mut Camera3,
    inside: Option<&str>,
) {
    let mut goes = camera.round.is_some();
    let r = fields::checkbox_row(ui, "Goes round what it's in", &mut goes);
    let r = r.on_hover_text("The player turns it, and it follows");
    rows.note(&r, "camera");
    if goes != camera.round.is_some() {
        camera.round = goes.then(Round3::default);
    }
    let Some(round) = &mut camera.round else {
        return;
    };
    match inside {
        Some(name) => {
            let words = format!("Follows {name}, turned by the player.");
            widgets::sentence(ui, &words);
        }
        None => {
            let words = "It's in nothing: drag it onto a character in the Level panel.";
            widgets::label(ui, words, text::row(), colour::WARNING);
        }
    }
    let mut number = |ui: &mut egui::Ui, row, value: &mut f32, range| {
        rows.number(ui, row, value, range, false);
    };
    number(
        ui,
        ("Far off", " m", "camera"),
        &mut round.far,
        [0.0, 1000.0],
    );
    number(
        ui,
        ("Looks at", " m up", "camera"),
        &mut round.high,
        [-1000.0, 1000.0],
    );
    let [low, high] = &mut round.between;
    number(ui, ("Highest", "°", "camera"), high, [*low, 89.0]);
    number(ui, ("Lowest", "°", "camera"), low, [-89.0, *high]);
    let turn = ("Stick turns", "°/s", "camera");
    number(ui, turn, &mut round.speed, [0.0, 10_000.0]);
    let r = fields::checkbox_row(ui, "The mouse turns it", &mut round.mouse);
    rows.note(&r, "camera");
    if round.mouse {
        let turn = ("Mouse turns", "° a 100 points", "camera");
        let range = [0.0, 10_000.0];
        rows.number(ui, turn, &mut round.mouse_speed, range, false);
    }
    for (words, on) in [
        ("Up is down", &mut round.upside_down),
        ("Keeps clear of walls", &mut round.keeps_clear),
    ] {
        let r = fields::checkbox_row(ui, words, on);
        rows.note(&r, "camera");
    }
    keys(ui, rows, actions, ("Turned with", true), &mut round.look);
}

impl Editor {
    /// The Character card of what's picked. Whether a field's held.
    pub(super) fn character_card3(
        &mut self,
        ui: &mut egui::Ui,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let running = self.game.is_some();
        let layers = self.layer_names();
        // In words, why it goes as it does: for a game that runs, or one looked
        // back at.
        let why = match picked.ids.as_slice() {
            [id] if running && now.character.is_some() => self.world.why3(*id),
            _ => Vec::new(),
        };
        let Some(character) = now.character.as_deref_mut() else {
            return false;
        };
        let mut rows = Rows::new(&mut self.pending, picked);
        let actions = &self.actions;
        let layers = &layers;
        let remove = std::cell::Cell::new(false);
        fields::card_folding(
            ui,
            "Character",
            |ui| {
                if widgets::menu_row(ui, "Remove the character", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                if !why.is_empty() {
                    fields::row(ui, "Now", |ui| {
                        let words = now_words(character);
                        widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
                    });
                    widgets::sentence(ui, &why.join(" "));
                }
                character_rows(ui, &mut rows, (actions, layers), character);
            },
        );
        if remove.get() {
            now.character = None;
            rows.step("character");
        }
        rows.holding()
    }

    /// Adds a character where the view looks: something to see, with the
    /// level's camera going round it, or one of its own.
    pub(super) fn add_character3(&mut self) {
        let hero = In3d {
            shape: Some(Shape3 {
                is: Is3::Cylinder,
                size: [0.5, 1.35, 0.5],
                colour: COLOURS[0],
                ..Shape3::default()
            }),
            character: Some(Box::default()),
            ..In3d::at(self.new_place3())
        };
        let name = super::commands::free_name(&self.world, "Hero");
        let hero = put(&mut self.world, &name, hero, None);
        let part = |is, size, colour, at| In3d {
            shape: Some(Shape3 {
                is,
                size,
                colour,
                ..Shape3::default()
            }),
            ..In3d::at(at)
        };
        let head = part(Is3::Ball, [0.42; 3], COLOURS[0], [0.0, 1.38, 0.0]);
        let head = put(&mut self.world, "Head", head, Some(hero));
        let visor = part(Is3::Box, [0.3, 0.1, 0.12], COLOURS[1], [0.0, 0.2, 0.17]);
        put(&mut self.world, "Visor", visor, Some(head));
        let free = self
            .world
            .camera3()
            .filter(|id| self.world.get(*id).is_some_and(|e| e.parent().is_none()));
        let took = free.is_some();
        let camera = free.unwrap_or_else(|| {
            let name = super::commands::free_name(&self.world, "Camera");
            put(&mut self.world, &name, In3d::at([0.0; 3]), None)
        });
        let round = Round3::default();
        let turn = Turn3::from_degrees([15.0, 0.0, 0.0]);
        let angle = self.world.in3d(camera).and_then(|is| is.camera.as_ref());
        let angle = angle.map_or(Camera3::default().angle, |c| c.angle);
        let is = In3d {
            turn: turn.degrees(),
            ..In3d::at(along([0.0, round.high, 0.0], turn.0[2], -round.far))
        };
        let is = In3d {
            camera: Some(Camera3 {
                off: false,
                angle,
                round: Some(round),
            }),
            ..is
        };
        if let Some(entity) = self.world.get_mut(camera) {
            entity.in3d = Some(Box::new(is));
        }
        // It's in nothing it could be under.
        let _ = self.world.set_parent(camera, Some(hero));
        self.put_under_the_top(hero);
        self.commit("Add a character");
        self.selection.only(hero);
        self.message = Some(if took {
            format!("Added {name}: the level's camera goes round it now")
        } else {
            format!("Added {name}, with a camera that goes round it")
        });
    }
}

/// Puts a new entity called `name` in `world`, under `parent`.
fn put(world: &mut World, name: &str, is: In3d, parent: Option<EntityId>) -> EntityId {
    let id = world.spawn(name, Transform::at([0.0; 2]));
    if let Some(entity) = world.get_mut(id) {
        entity.in3d = Some(Box::new(is));
    }
    if parent.is_some() {
        // New, it's over nothing.
        let _ = world.set_parent(id, parent);
    }
    id
}

#[cfg(test)]
#[path = "character_card3d_tests.rs"]
mod tests;
