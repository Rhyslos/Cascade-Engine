//! Properties while the game plays: each component on what's picked, as a
//! card of its fields' values now, changing as the game runs. A plain
//! value (a number, a tickbox, words, a `Vector2`) can be typed in to try
//! it: it's given to the game at once, as game code would, and like
//! everything the game does it's put back on Stop. Other values are shown
//! as words.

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
        let modules = bridge.live_modules(id);
        if modules.is_empty() {
            return false;
        }
        let mut tried = None;
        for (at, module) in modules.iter().enumerate() {
            ui.push_id(("live", at), |ui| {
                fields::card(ui, &module.name, |ui| {
                    widgets::label(ui, "● Live", text::row(), colour::SUCCESS_TEXT);
                    for field in module.fields.iter().filter(|f| !f.is_static) {
                        fields::row(ui, &field.name, |ui| {
                            if let Some(value) = value_field(ui, field) {
                                tried = Some((at, field.name.clone(), value));
                            }
                        });
                    }
                });
            });
        }
        widgets::sentence(ui, LIVE_TIP);
        if let Some((at, name, value)) = tried
            && let Some(bridge) = &mut self.game
            && let Err(why) = bridge.set_live_field(id, at, &name, &value)
        {
            self.message = Some(format!("{name} can't be {}: {why}", shown(&value)));
        }
        true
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
        Value::Blueprint(name) => name.clone(),
        Value::Other { text, .. } => text.clone(),
    }
}

#[cfg(test)]
#[path = "live_cards_tests.rs"]
mod tests;
