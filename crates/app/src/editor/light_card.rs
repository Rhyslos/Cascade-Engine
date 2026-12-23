//! A light: its card in Properties, and in the view the ring that shows
//! how far the one picked reaches, dragged by its dot.

use super::Editor;
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Color32, Stroke, pos2};
use game::lights::{FURTHEST, Light};
use game::world::{EntityId, World};

/// How near its dot the pointer takes hold of a ring, in points.
const HOLD: f32 = 9.0;

/// The Light card of the entity `id`, if it has a light (or one is being
/// added). Gives back the step's name when something changed, and none
/// while a field is still held.
pub(super) fn light_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.light.as_deref().copied();
    let mut light = before;
    let mut holding = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut light {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Light",
                |ui| {
                    if widgets::menu_row(ui, "Remove the light", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Reaches", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(FURTHEST),
                            ..Number::default()
                        }
                        .unit(" u");
                        let r = fields::number_box(
                            ui,
                            "Light's reach",
                            &mut shown.reach,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("light"));
                    });
                    fields::row(ui, "Colour", |ui| {
                        let [r, g, b] = shown.colour;
                        let mut rgba = [r, g, b, 1.0];
                        let (changed, held) =
                            fields::colour_box(ui, "Light's colour", &mut rgba, false);
                        if changed {
                            shown.colour = [rgba[0], rgba[1], rgba[2]];
                            pending.step = Some(whose("light"));
                        }
                        holding |= held;
                    });
                    let r = fields::checkbox_row(ui, "Flickers", &mut shown.flickers);
                    pending.note(&r, || whose("light"));
                    widgets::sentence(
                        ui,
                        "Shines where the level is dark: game code's World.setLight says how dark. What stops light throws a shadow.",
                    );
                },
            );
            if remove_asked.get() {
                light = None;
                pending.step = Some(format!("Remove {name}'s light"));
            }
        }
        None if add => {
            light = Some(Light::default());
            pending.step = Some(format!("Give {name} a light"));
        }
        None => {}
    }
    if light != before {
        world.get_mut(id)?.light = light.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

/// The ring's colour for a light coloured `rgb`: never too dark to see.
fn ring_colour(rgb: [f32; 3]) -> Color32 {
    let bright = rgb.iter().copied().fold(0.0, f32::max).max(0.01);
    let [r, g, b] = rgb.map(|c| (c / bright.max(0.6) * 255.0).clamp(0.0, 255.0) as u8);
    if bright < 0.2 {
        return colour::TEXT_EMPHASIS;
    }
    Color32::from_rgb(r, g, b)
}

impl Editor {
    /// The light whose ring shows: the first picked, if it has one, while
    /// the game isn't running.
    fn light_picked(&self) -> Option<EntityId> {
        let id = *self.selection.ids().first()?;
        (!self.running() && self.world.get(id)?.light.is_some()).then_some(id)
    }

    /// Where the ring's middle and its dot are in the view.
    fn ring(&self, view: &View, id: EntityId) -> Option<(egui::Pos2, egui::Pos2)> {
        let (at, reach) = self.world.light_place(id)?;
        let dot = view.screen_of([at[0] + reach, at[1]]);
        Some((view.screen_of(at), dot))
    }

    /// Drags the picked light's reach by its dot. Whether the mouse is its.
    pub(super) fn light_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
    ) -> bool {
        let Some(id) = self.light_picked() else {
            self.light_held = false;
            return false;
        };
        let Some((middle, dot)) = self.ring(view, id) else {
            return false;
        };
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let down = ui.input(|i| i.pointer.primary_down());
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let near = pointer.is_some_and(|p| p.distance(dot) <= HOLD) && response.hovered();
        if near || self.light_held {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if pressed && near {
            self.light_held = true;
        }
        if !self.light_held {
            return near;
        }
        if down
            && let Some(at) = pointer
            && let Some(scale) = self.world.world_transform(id).map(|t| t.scale.abs())
        {
            let ([x, y], from) = (view.world_at(at), view.world_at(middle));
            let far = (x - from[0]).hypot(y - from[1]) / scale.max(f32::EPSILON);
            // Quarters of a unit, so it's easy to set the same twice.
            let far = ((far * 4.0).round() / 4.0).clamp(0.25, FURTHEST);
            let light = self.world.get_mut(id).and_then(|e| e.light.as_deref_mut());
            if let Some(light) = light
                && light.reach != far
            {
                light.reach = far;
                self.light_moved = true;
            }
        }
        if !down {
            self.light_held = false;
            if std::mem::take(&mut self.light_moved) {
                let name = self.world.get(id).map(|e| e.name.clone());
                let step = format!("Change {}'s light", name.unwrap_or_default());
                self.commit(&step);
                self.message = Some(step);
            }
        }
        true
    }

    /// Draws the picked light's ring and its dot.
    pub(super) fn light_ring(&self, ui: &egui::Ui, view: &View) {
        let Some(id) = self.light_picked() else {
            return;
        };
        let light = self.world.get(id).and_then(|e| e.light.as_deref());
        let (Some((middle, dot)), Some(light)) = (self.ring(view, id), light) else {
            return;
        };
        let ink = ring_colour(light.colour);
        let painter = ui.painter().with_clip_rect(view.picture);
        // A dark line under it, so it shows over bright ground too.
        let far = middle.distance(dot);
        painter.circle_stroke(
            middle,
            far,
            Stroke::new(3.0, colour::APP.gamma_multiply(0.5)),
        );
        painter.circle_stroke(middle, far, Stroke::new(1.5, ink));
        painter.circle(pos2(dot.x, dot.y), 5.0, ink, Stroke::new(1.5, colour::APP));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::world::Transform;

    #[test]
    fn a_ring_is_seen_whatever_the_light_s_colour() {
        assert_eq!(ring_colour([0.0; 3]), colour::TEXT_EMPHASIS);
        assert_eq!(
            ring_colour([1.0, 1.0, 1.0]),
            Color32::from_rgb(255, 255, 255)
        );
        assert!(ring_colour([0.3, 0.1, 0.1]).r() > 120);
    }

    #[test]
    fn only_a_light_picked_while_editing_shows_its_ring() {
        let mut editor = Editor::headless();
        let id = editor.world.spawn("Lamp", Transform::default());
        editor.selection.only(id);
        assert_eq!(editor.light_picked(), None);
        editor.world.get_mut(id).unwrap().light = Some(Box::default());
        assert_eq!(editor.light_picked(), Some(id));
    }
}
