//! A sound placed on an entity: its card in Properties, in the view the two
//! rings that show how near it's heard fully and how far off it fades out,
//! each dragged by its dot, and dropping a sound into the level.

use super::Editor;
use super::library_panel::Dragged;
use super::properties::Pending;
use super::viewport::View;
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use game::placed_sounds::{FURTHEST, PlacedSound, Plays, WAITS};
use game::world::{EntityId, Transform, World};

/// How near its dot the pointer takes hold of a ring, in points.
const HOLD: f32 = 9.0;
/// How long a sound newly made now and then waits, in seconds.
const NEW_WAITS: [f32; 2] = [4.0, 9.0];

/// One of a sound's rings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ring {
    /// How near it's heard fully.
    Full,
    /// How far off it fades out.
    Reach,
}

/// The Sound card of the entity `id`, if it has a sound (or one is being
/// added): which of `sounds` (their keys and names), when it plays and how
/// far it's heard. Gives back the step's name when something changed, and
/// none while a field is still held; `hear` takes the sound to play once.
pub(super) fn sound_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    sounds: &[(String, String)],
    add: bool,
    hear: &mut Option<String>,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let zoned = entity.zone.is_some();
    let before = entity.sound.as_deref().cloned();
    let mut sound = before.clone();
    let mut holding = false;
    let whose = || format!("Change {name}'s sound");
    match &mut sound {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Sound",
                |ui| {
                    if widgets::menu_row(ui, "Remove the sound", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Sound", |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if fields::icon_button(ui, Icon::Play, "Hear it").clicked() {
                                *hear = Some(shown.sound.clone());
                            }
                            let mut names: Vec<&str> = vec!["None"];
                            names.extend(sounds.iter().map(|(_, n)| n.as_str()));
                            let at = sounds
                                .iter()
                                .position(|(key, _)| *key == shown.sound)
                                .map_or(0, |at| at + 1);
                            let mut chosen = at;
                            if fields::dropdown(
                                ui,
                                "Placed sound",
                                &mut chosen,
                                &names,
                                f32::INFINITY,
                            ) && chosen != at
                            {
                                shown.sound = chosen
                                    .checked_sub(1)
                                    .and_then(|at| sounds.get(at))
                                    .map(|(key, _)| key.clone())
                                    .unwrap_or_default();
                                pending.step = Some(whose());
                            }
                        });
                    });
                    fields::row(ui, "Plays", |ui| {
                        let mut then = matches!(shown.plays, Plays::NowAndThen(_));
                        let was = then;
                        widgets::segmented(
                            ui,
                            "Plays",
                            &mut then,
                            &[(false, "Always"), (true, "Now and then")],
                        );
                        if then != was {
                            shown.plays = if then {
                                Plays::NowAndThen(NEW_WAITS)
                            } else {
                                Plays::Always
                            };
                            pending.step = Some(whose());
                        }
                    });
                    if let Plays::NowAndThen(waits) = &mut shown.plays {
                        fields::row(ui, "Every", |ui| {
                            let number = Number {
                                range: f64::from(WAITS.0)..=f64::from(WAITS.1),
                                decimals: 1,
                                ..Number::default()
                            }
                            .unit(" s");
                            let width = fields::share_of(ui, 2);
                            for (n, words) in ["At least", "At most"].into_iter().enumerate() {
                                let r =
                                    fields::number_box(ui, words, &mut waits[n], &number, width);
                                holding |= pending.note(&r, whose);
                            }
                        });
                    }
                    let far = Number {
                        range: 0.0..=f64::from(FURTHEST),
                        ..Number::default()
                    }
                    .unit(" u");
                    for (words, value) in [
                        ("Full within", &mut shown.full),
                        ("Heard up to", &mut shown.reach),
                    ] {
                        fields::row(ui, words, |ui| {
                            let r = fields::number_box(ui, words, value, &far, f32::INFINITY);
                            holding |= pending.note(&r, whose);
                        });
                    }
                    let r = fields::checkbox_row(ui, "Plays from the start", &mut shown.on);
                    pending.note(&r, whose);
                    widgets::sentence(
                        ui,
                        if zoned {
                            "Heard all over its zone, and this far past its edge. Now and then, it plays from anywhere in it."
                        } else {
                            "Heard from the middle of the game's view. Give the entity a Zone to hear it all over a place. Game code turns it on and off with entity.soundOn."
                        },
                    );
                },
            );
            if remove_asked.get() {
                sound = None;
                pending.step = Some(format!("Remove {name}'s sound"));
            }
        }
        None if add => {
            let key = sounds.first().map(|(key, _)| key.clone());
            sound = Some(PlacedSound::new(key.unwrap_or_default()));
            pending.step = Some(format!("Give {name} a sound"));
        }
        None => {}
    }
    if sound != before {
        world.get_mut(id)?.sound = sound.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

impl Editor {
    /// Puts the sound `dragged` from the Library on `onto`, if it was
    /// dropped on something, or on a new entity at `place`.
    pub(super) fn drop_sound(
        &mut self,
        dragged: &Dragged,
        onto: Option<EntityId>,
        place: [f32; 2],
    ) {
        let Some(key) = dragged.id.map(|id| id.as_str().to_string()) else {
            return;
        };
        let (id, step) = match onto {
            Some(id) => {
                let name = self.world.get(id).map(|e| e.name.clone());
                (id, format!("Give {} a sound", name.unwrap_or_default()))
            }
            None => {
                let name = super::code_cards::game_name(&dragged.name)
                    .unwrap_or_else(|| "Sound".to_string());
                let step = format!("Place {name}");
                (self.world.spawn(&name, Transform::at(place)), step)
            }
        };
        let Some(entity) = self.world.get_mut(id) else {
            return;
        };
        match entity.sound.as_deref_mut() {
            Some(sound) => sound.sound = key,
            None => entity.sound = Some(Box::new(PlacedSound::new(key))),
        }
        self.selection.only(id);
        self.commit(&step);
        self.message = Some(step);
    }

    /// The sound whose rings show: the first picked, if it has one, while
    /// the game isn't running. One heard all over a zone has none: the
    /// zone's own shape shows it.
    fn sound_picked(&self) -> Option<EntityId> {
        let id = *self.selection.ids().first()?;
        let entity = self.world.get(id)?;
        (!self.running() && entity.sound.is_some() && entity.zone.is_none()).then_some(id)
    }

    /// The rings' middle in the view, and each ring with its dot: Full's to
    /// the right, Reach's to the left, so neither hides the other.
    fn sound_ring_places(
        &self,
        view: &View,
        id: EntityId,
    ) -> Option<(egui::Pos2, [(Ring, egui::Pos2); 2])> {
        let sound = self.world.get(id)?.sound.as_deref()?;
        let [x, y] = self.world.world_transform(id)?.position;
        Some((
            view.screen_of([x, y]),
            [
                (Ring::Full, view.screen_of([x + sound.full, y])),
                (Ring::Reach, view.screen_of([x - sound.reach, y])),
            ],
        ))
    }

    /// Drags the picked sound's rings by their dots. Whether the mouse is
    /// theirs.
    pub(super) fn sound_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
    ) -> bool {
        let places = self
            .sound_picked()
            .and_then(|id| Some((id, self.sound_ring_places(view, id)?)));
        let Some((id, (middle, dots))) = places else {
            self.sound_held = None;
            return false;
        };
        let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let near = dots
            .iter()
            .find(|(_, dot)| pointer.is_some_and(|p| p.distance(*dot) <= HOLD))
            .filter(|_| response.hovered())
            .map(|(ring, _)| *ring);
        if near.is_some() || self.sound_held.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if pressed && near.is_some() {
            self.sound_held = near;
        }
        let Some(held) = self.sound_held else {
            return near.is_some();
        };
        if down && let Some(at) = pointer {
            let ([x, y], from) = (view.world_at(at), view.world_at(middle));
            // Quarters of a unit, so it's easy to set the same twice.
            let far = ((x - from[0]).hypot(y - from[1]) * 4.0).round() / 4.0;
            let sound = self.world.get_mut(id).and_then(|e| e.sound.as_deref_mut());
            if let Some(sound) = sound {
                let before = (sound.full, sound.reach);
                match held {
                    Ring::Full => sound.full = far.clamp(0.0, sound.reach),
                    Ring::Reach => sound.reach = far.clamp(sound.full.max(0.25), FURTHEST),
                }
                self.sound_moved |= before != (sound.full, sound.reach);
            }
        }
        if !down {
            self.sound_held = None;
            if std::mem::take(&mut self.sound_moved) {
                let name = self.world.get(id).map(|e| e.name.clone());
                let step = format!("Change {}'s sound", name.unwrap_or_default());
                self.commit(&step);
                self.message = Some(step);
            }
        }
        true
    }

    /// Draws the picked sound's rings and their dots.
    pub(super) fn sound_rings(&self, ui: &egui::Ui, view: &View) {
        let places = self
            .sound_picked()
            .and_then(|id| self.sound_ring_places(view, id));
        let Some((middle, dots)) = places else {
            return;
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        for (ring, dot) in dots {
            let far = middle.distance(dot);
            let faint = if ring == Ring::Full { 0.1 } else { 0.05 };
            painter.circle_filled(middle, far, colour::KIND_SOUND.gamma_multiply(faint));
            // A dark line under it, so it shows over bright ground too.
            let dark = colour::APP.gamma_multiply(0.5);
            painter.circle_stroke(middle, far, Stroke::new(3.0, dark));
            painter.circle_stroke(middle, far, Stroke::new(1.5, colour::KIND_SOUND));
        }
        for (_, dot) in dots {
            painter.circle(dot, 5.0, colour::KIND_SOUND, Stroke::new(1.5, colour::APP));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_sound_picked_while_editing_shows_its_rings_and_not_one_in_a_zone() {
        let mut editor = Editor::headless();
        let id = editor.world.spawn("Fire", Transform::default());
        editor.selection.only(id);
        assert_eq!(editor.sound_picked(), None);
        editor.world.get_mut(id).unwrap().sound = Some(Box::new(PlacedSound::new("k")));
        assert_eq!(editor.sound_picked(), Some(id));
        editor.world.get_mut(id).unwrap().zone = Some(game::zones::Zone::default());
        assert_eq!(editor.sound_picked(), None);
    }

    #[test]
    fn a_sound_dropped_goes_on_whats_under_it_or_on_an_entity_of_its_own() {
        use crate::library::{AssetId, Kind};
        let mut editor = Editor::headless();
        let dragged = Dragged {
            id: AssetId::parse("00000000000000a1"),
            name: "camp fire".into(),
            kind: Kind::MadeSound,
            path: "camp fire.csound".into(),
        };
        editor.drop_sound(&dragged, None, [2.0, 3.0]);
        let id = editor.selection.ids()[0];
        let made = editor.world.get(id).unwrap();
        assert_eq!(made.name, "Sound", "a name code can use");
        assert_eq!(made.sound.as_ref().unwrap().sound, "00000000000000a1");
        let tree = editor.world.spawn("Tree", Transform::default());
        editor.drop_sound(&dragged, Some(tree), [0.0, 0.0]);
        assert!(editor.world.get(tree).unwrap().sound.is_some());
    }
}
