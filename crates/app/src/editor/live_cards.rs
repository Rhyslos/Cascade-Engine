//! Properties while the game plays: each component on what's picked, as a
//! card of its state's option (when it has a state) and its fields' values
//! now, changing as the game runs. A plain
//! value (a number, a tickbox, words, a `Vector2`) can be typed in to try
//! it: it's given to the game at once, as game code would, and like
//! everything the game does it's put back on Stop. Other values are shown
//! as words; a list, a grid or a data block opens with a click to show
//! what's in it.

use super::Editor;
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use game::bridge::{CodeField as Field, CodeValue as Value};
use game::world::EntityId;

/// What Properties says under the live cards.
const LIVE_TIP: &str =
    "Values change as the game runs. A value typed here is tried now, and put back on Stop.";

impl Editor {
    /// The live cards of entity `id`'s components while the game plays;
    /// whether there were any.
    pub(super) fn live_cards(&mut self, ui: &mut egui::Ui, id: EntityId) -> bool {
        let Some(bridge) = &self.game else {
            return false;
        };
        let modules = named(bridge.live_modules(id, &mut self.world), &self.world);
        if modules.is_empty() {
            return false;
        }
        let tried = module_cards(ui, &modules);
        widgets::sentence(ui, LIVE_TIP);
        if let Some((at, name, value)) = tried
            && let Some(bridge) = &mut self.game
            && let Err(why) = bridge.set_live_field(id, at, &name, &value, &mut self.world)
        {
            self.message = Some(format!("{name} can't be {}: {why}", shown(&value)));
        }
        true
    }

    /// The live cards of the game's code for the whole game (its single
    /// modules) while the game plays, `Game.money` and the like, to watch
    /// and try values on; whether there were any.
    pub(super) fn live_single_cards(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(bridge) = &self.game else {
            return false;
        };
        // The game's own, not the engine's library's.
        let names: Vec<String> = self
            .code
            .last
            .as_ref()
            .map(|c| c.singles.iter().map(|s| s.name.clone()).collect())
            .unwrap_or_default();
        let modules = named(bridge.live_singles(&names, &mut self.world), &self.world);
        if modules.is_empty() {
            return false;
        }
        let tried = module_cards(ui, &modules);
        widgets::sentence(ui, LIVE_TIP);
        if let Some((at, name, value)) = tried
            && let Some(single) = modules.get(at)
            && let Some(bridge) = &mut self.game
            && let Err(why) = bridge.set_single_field(&single.name, &name, &value, &mut self.world)
        {
            self.message = Some(format!("{name} can't be {}: {why}", shown(&value)));
        }
        true
    }
}

/// A card for each of `modules`, its state and its fields' values now; a
/// value typed in one, by the module's place, the field's name and the
/// value.
pub(super) fn module_cards(
    ui: &mut egui::Ui,
    modules: &[game::bridge::LiveModule],
) -> Option<(usize, String, Value)> {
    let mut tried = None;
    for (at, module) in modules.iter().enumerate() {
        ui.push_id(("live", at), |ui| {
            fields::card(ui, &module.name, |ui| {
                widgets::label(ui, "● Live", text::row(), colour::SUCCESS_TEXT);
                // Its own state's option now, as its code's `state`.
                if let Some(state) = &module.state {
                    fields::row(ui, "State", |ui| {
                        widgets::label(ui, &shown(state), text::row(), colour::TEXT_BODY)
                            .on_hover_text("The option its `state` is in now");
                    });
                }
                for field in module.fields.iter().filter(|f| !f.is_static) {
                    let open_id = ui.id().with(("open", &field.name));
                    let open = ui.data(|d| d.get_temp::<bool>(open_id)) == Some(true);
                    fields::code_row(ui, &field.name, |ui| {
                        if openable(&field.value) {
                            if opener(ui, &field.value, open).clicked() {
                                ui.data_mut(|d| d.insert_temp(open_id, !open));
                            }
                        } else if let Some(value) = value_field(ui, field) {
                            tried = Some((at, field.name.clone(), value));
                        }
                    });
                    if open && openable(&field.value) {
                        ui.indent(("inside", &field.name), |ui| {
                            inside(ui, &field.value, 0);
                        });
                    }
                }
            });
        });
    }
    tried
}

/// `modules` with each entity a field holds shown by its name: Cas hands
/// back an entity as its stand-in and the number it was made with.
pub(super) fn named(
    mut modules: Vec<game::bridge::LiveModule>,
    world: &game::world::World,
) -> Vec<game::bridge::LiveModule> {
    for module in &mut modules {
        for field in &mut module.fields {
            field.value = name_entities(std::mem::replace(&mut field.value, Value::Nothing), world);
        }
    }
    modules
}

/// `value` with every entity in it as its name: an entity still there by
/// its name, one gone as "gone".
pub(super) fn name_entities(value: Value, world: &game::world::World) -> Value {
    match value {
        Value::StandIn { module, handle, .. } => {
            let text = handle
                .as_ref()
                .and_then(|h| game::bridge::Bridge::entity_of(world, h))
                .and_then(|id| world.get(id))
                .map_or_else(|| format!("{module} (gone)"), |e| e.name.clone());
            Value::Other { kind: module, text }
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|(k, v)| (name_entities(k, world), name_entities(v, world)))
                .collect(),
        ),
        Value::Data { name, values } => Value::Data {
            name,
            values: values
                .into_iter()
                .map(|(k, v)| (k, name_entities(v, world)))
                .collect(),
        },
        Value::Grid {
            width,
            height,
            squares,
        } => Value::Grid {
            width,
            height,
            squares: squares
                .into_iter()
                .map(|v| name_entities(v, world))
                .collect(),
        },
        other => other,
    }
}

/// A field's value now, in a box that can change it if it's a plain value
/// the game lets a host write; the value typed, once there is one.
fn value_field(ui: &mut egui::Ui, field: &Field) -> Option<Value> {
    let fixed = field.locked || field.part;
    match &field.value {
        Value::Int(n) if !fixed => {
            let mut x = *n;
            let number = Number {
                speed: 0.1,
                range: -9_007_199_254_740_991.0..=9_007_199_254_740_991.0,
                decimals: 0,
                ..Number::default()
            };
            let r = fields::number_box(ui, &field.name, &mut x, &number, f32::INFINITY);
            (r.changed() && x != *n).then_some(Value::Int(x))
        }
        Value::Float(f) if !fixed => {
            let mut x = *f;
            let number = Number {
                decimals: 2,
                range: f64::MIN..=f64::MAX,
                ..Number::default()
            };
            let r = fields::number_box(ui, &field.name, &mut x, &number, f32::INFINITY);
            (r.changed() && x != *f).then_some(Value::Float(x))
        }
        Value::Bool(on) if !fixed => {
            let mut now = *on;
            let r = fields::checkbox(ui, &field.name, &mut now);
            r.changed().then_some(Value::Bool(now))
        }
        Value::Text(words) if !fixed => {
            // What's typed is kept while the box is in use, so the game's
            // own value doesn't type over it; it's tried once let go.
            let id = ui.id().with(("typing", &field.name));
            let mut typed = ui
                .data(|d| d.get_temp::<String>(id))
                .unwrap_or_else(|| words.clone());
            let r = fields::text_box(ui, &field.name, &mut typed, "", f32::INFINITY);
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(id, typed));
                None
            } else {
                ui.data_mut(|d| d.remove::<String>(id));
                (r.lost_focus() && typed != *words).then_some(Value::Text(typed))
            }
        }
        Value::Vector2([x, y]) if !fixed => {
            let mut v = [*x, *y];
            let width = fields::share_of(ui, 2);
            let number = Number {
                decimals: 2,
                range: f64::MIN..=f64::MAX,
                ..Number::default()
            };
            let a = fields::number_box(
                ui,
                &format!("{} x", field.name),
                &mut v[0],
                &number.clone().on(fields::Axis::X),
                width,
            );
            let b = fields::number_box(
                ui,
                &format!("{} y", field.name),
                &mut v[1],
                &number.on(fields::Axis::Y),
                width,
            );
            ((a.changed() || b.changed()) && v != [*x, *y]).then_some(Value::Vector2(v))
        }
        value => {
            let room = egui::vec2(ui.available_width(), size::FIELD_H);
            let (rect, _) = ui.allocate_exact_size(room, egui::Sense::hover());
            widgets::words_cut(
                ui,
                rect,
                egui::Align2::LEFT_CENTER,
                &shown(value),
                text::row(),
                colour::TEXT_BODY,
            );
            None
        }
    }
}

/// Whether a value holds others to open and look through: a list, a grid
/// or a data block with something in it.
pub(super) fn openable(value: &Value) -> bool {
    match value {
        Value::Array(items) => !items.is_empty(),
        Value::Grid { squares, .. } => !squares.is_empty(),
        Value::Data { values, .. } => !values.is_empty(),
        _ => false,
    }
}

/// An openable value's row: a fold arrow and what it is in short, a click
/// opening or folding it.
fn opener(ui: &mut egui::Ui, value: &Value, open: bool) -> egui::Response {
    let room = egui::vec2(ui.available_width(), size::FIELD_H);
    let (rect, response) = ui.allocate_exact_size(room, egui::Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 3.0, colour::ROW_HOVER);
    }
    let arrow = if open {
        crate::ui::icons::Icon::ChevronDown
    } else {
        crate::ui::icons::Icon::ChevronRight
    };
    let spot = egui::Rect::from_center_size(
        egui::pos2(rect.left() + size::ICON_SMALL / 2.0, rect.center().y),
        egui::vec2(size::ICON_SMALL, size::ICON_SMALL),
    );
    crate::ui::icons::icon(ui.painter(), spot, arrow, colour::TEXT_META);
    widgets::words_cut(
        ui,
        rect.with_min_x(spot.right() + size::GAP),
        egui::Align2::LEFT_CENTER,
        &shown(value),
        text::row(),
        colour::TEXT_BODY,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if open {
            "Fold it"
        } else {
            "Open it to see what's in it"
        })
}

/// The most of a list's items, or a grid's rows, shown open.
const MOST_SHOWN: usize = 50;

/// What an open value holds, a row each: a list's items by key, a data
/// block's values by name, a grid's rows of squares. What's inside those
/// opens too, a few steps down.
fn inside(ui: &mut egui::Ui, value: &Value, depth: usize) {
    let rows: Vec<(String, &Value)> = match value {
        Value::Array(items) => items.iter().map(|(k, v)| (key_words(k), v)).collect(),
        Value::Data { values, .. } => values.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Grid { width, squares, .. } => {
            for (y, row) in squares.chunks((*width).max(1)).take(MOST_SHOWN).enumerate() {
                let words: Vec<String> = row.iter().map(shown).collect();
                fields::row(ui, &format!("Row {y}"), |ui| {
                    widgets::label(ui, &words.join("  "), text::mono(), colour::TEXT_BODY);
                });
            }
            let rows = squares.len() / (*width).max(1);
            if rows > MOST_SHOWN {
                widgets::label(
                    ui,
                    &format!("… {} more rows", rows - MOST_SHOWN),
                    text::row(),
                    colour::TEXT_META,
                );
            }
            return;
        }
        _ => return,
    };
    let count = rows.len();
    for (key, item) in rows.into_iter().take(MOST_SHOWN) {
        let open_id = ui.id().with(("open item", &key));
        let open = ui.data(|d| d.get_temp::<bool>(open_id)) == Some(true);
        let can_open = openable(item) && depth < 3;
        fields::row(ui, &key, |ui| {
            if can_open {
                if opener(ui, item, open).clicked() {
                    ui.data_mut(|d| d.insert_temp(open_id, !open));
                }
            } else {
                widgets::label(ui, &shown(item), text::row(), colour::TEXT_BODY);
            }
        });
        if open && can_open {
            ui.indent(("inside item", &key), |ui| inside(ui, item, depth + 1));
        }
    }
    if count > MOST_SHOWN {
        widgets::label(
            ui,
            &format!("… {} more", count - MOST_SHOWN),
            text::row(),
            colour::TEXT_META,
        );
    }
}

/// A list item's key as its row names it: `0`, `"gold"`, `Mood.Calm`.
fn key_words(key: &Value) -> String {
    match key {
        Value::Int(n) => n.to_string(),
        other => shown(other),
    }
}

/// A value as words, the way Cas writes it, short enough for a row.
pub(super) fn shown(value: &Value) -> String {
    let number = |n: f64| {
        let text = format!("{n:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    let list = |parts: &[f64]| {
        let parts: Vec<String> = parts.iter().map(|n| number(*n)).collect();
        format!("[{}]", parts.join(", "))
    };
    match value {
        Value::Nothing => "nothing".into(),
        Value::Int(n) => n.to_string(),
        Value::BigInt(digits) => digits.clone(),
        Value::Float(f) => number(*f),
        Value::Bool(on) => on.to_string(),
        Value::Text(words) => format!("\"{words}\""),
        Value::Vector2(v) => list(v),
        Value::Vector3(v) | Value::Rotation(v) => list(v),
        Value::Colour(c) => list(c),
        Value::Option { state, option } => format!("{state}.{option}"),
        Value::Data { name, values } => format!("{name} ({} values)", values.len()),
        Value::Array(items) => match items.len() {
            1 => "1 item".into(),
            n => format!("{n} items"),
        },
        Value::Grid { width, height, .. } => format!("{width} × {height} grid"),
        Value::Module(module) => module.name().unwrap_or_else(|| "a module".into()),
        Value::StandIn { module, .. } => module.clone(),
        Value::Blueprint(name) => name.clone(),
        Value::Other { text, .. } => text.clone(),
    }
}

#[cfg(test)]
#[path = "live_cards_tests.rs"]
mod tests;
