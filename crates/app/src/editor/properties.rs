//! The Properties slot: the settings of what's picked, as cards. For an
//! entity: its name and parent in the header (with several picked, the
//! first's name and how many more, and their settings shown together: a
//! dash where they differ, a change going to them all), then Transform (place, turn,
//! size, mirrored) and Look (its picture and tint, or a button to give it
//! one). A change is one undo step, kept when the field lets go: a drag
//! across a number is one step, not one a frame. With nothing picked, it
//! shows the game's own settings: its resolution, how many of its pixels
//! make a unit, how its picture fills the view, and its ticks a second.

use super::Editor;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Response, vec2};
use game::world::{EntityId, Look, Transform, World};

/// A change made in Properties and not yet an undo step: its name, kept
/// until the field that made it lets go. While any field holds on this
/// frame, no card takes it, so a drag on one card isn't kept, a frame at a
/// time, by a card drawn after it.
#[derive(Debug, Default)]
pub(super) struct Pending {
    pub(super) step: Option<String>,
    /// A field held on this frame, and last frame: a card drawn before
    /// the held one hasn't heard from it yet this frame, so last frame's
    /// hold counts too.
    holding: bool,
    held_before: bool,
}

impl Pending {
    /// Notes `response`'s change, named `step`; whether its field still
    /// holds on (being dragged or typed in).
    pub(super) fn note(&mut self, response: &Response, step: impl FnOnce() -> String) -> bool {
        if response.changed() {
            self.step = Some(step());
        }
        let held = response.dragged() || response.has_focus();
        self.holding |= held;
        held
    }

    /// Starts a frame of the cards: no field holds on yet this frame.
    pub(super) fn start_frame(&mut self) {
        self.held_before = self.holding;
        self.holding = false;
    }

    /// The step to keep now, if there's one and no field holds on, this
    /// frame or the last.
    pub(super) fn take(&mut self) -> Option<String> {
        if self.holding || self.held_before {
            None
        } else {
            self.step.take()
        }
    }
}

impl Editor {
    /// Draws the Properties slot over `slot`.
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, slot: Rect) {
        self.pending.start_frame();
        let picked = self.selection.ids().first().copied();
        // Something picked in the level takes Properties back from a
        // picture shown from the Library.
        if picked.is_some() {
            self.library_panel.shown = None;
        }
        let name = picked
            .and_then(|id| self.world.get(id))
            .map(|e| e.name.clone());
        let quiet = match (&name, self.selection.ids().len()) {
            (Some(_), 1) => String::new(),
            (Some(_), n) => format!("{n} picked"),
            (None, _) => "Nothing picked".to_string(),
        };
        let under = self.right_head(ui, slot, &quiet);
        if self.right_tab == super::links_tab::RightTab::Links {
            self.links_tab(ui, under);
            return;
        }
        let head = Rect::from_min_max(slot.min, egui::pos2(slot.right(), under.top()));
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(head.shrink2(vec2(size::GAP, 2.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let more = fields::icon_button(&mut tools, Icon::More, "Properties' menu");
        egui::Popup::menu(&more).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            let words = if self.sizes.hints_off {
                "Show hints"
            } else {
                "Hide hints"
            };
            if widgets::menu_row(ui, words, "").clicked() {
                self.sizes.hints_off = !self.sizes.hints_off;
                ui.close();
            }
        });
        // A `.cas` file dropped from the Library onto Properties goes on what's
        // picked as a component.
        if let Some(id) = picked
            && ui.rect_contains_pointer(under)
            && ui.input(|i| i.pointer.any_released())
            && egui::DragAndDrop::payload::<super::library_panel::Dragged>(ui.ctx())
                .is_some_and(|d| d.kind == crate::library::Kind::Code)
            && let Some(dragged) =
                egui::DragAndDrop::take_payload::<super::library_panel::Dragged>(ui.ctx())
        {
            self.drop_code(id, &dragged.path);
        }
        let room = under.shrink2(vec2(size::GAP + 2.0, size::GAP + 2.0));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        inside.set_clip_rect(under);
        match picked {
            Some(id) if self.world.get(id).is_some() => {
                // Each entity keeps its own scroll, so one picked for the
                // first time starts at its top, its name and + buttons
                // showing.
                egui::ScrollArea::vertical()
                    .id_salt(("properties", id))
                    .auto_shrink([false, false])
                    .show(&mut inside, |ui| {
                        let pictures = self.picture_choices();
                        let thumbs = self.picture_thumbs(ui.ctx(), &pictures);
                        let key = self
                            .world
                            .get(id)
                            .and_then(|e| e.look.as_ref())
                            .map(|l| l.picture.clone())
                            .unwrap_or_default();
                        let pieces: Vec<String> = self
                            .pieces_of(&key)
                            .iter()
                            .map(|p| p.name.clone())
                            .collect();
                        let ids = self.selection.ids().to_vec();
                        let clips_files = self.clips_choices();
                        let playing = self
                            .world
                            .get(id)
                            .and_then(|e| e.look.as_ref()?.clips.as_ref())
                            .map(|c| c.file.clone())
                            .unwrap_or_default();
                        let clips = self.clips_of(&playing).cloned();
                        // A copy's children from its file are the file's:
                        // shown, not changed here.
                        if self.world.get(id).is_some_and(|e| e.in_copy) {
                            self.file_child_card(ui, id);
                            ui.disable();
                        } else if self.world.get(id).is_some_and(|e| e.link.is_some()) {
                            self.copy_card(ui, id);
                        }
                        let mut adding = Adding {
                            offered: if ids.len() == 1 {
                                super::code_cards::code_offers(
                                    self.code.last.as_ref(),
                                    &self.world,
                                    id,
                                )
                            } else {
                                Vec::new()
                            },
                            can_code: ids.len() == 1
                                && self.library.is_some()
                                && !self.world.get(id).is_some_and(|e| e.in_copy),
                            built_in_for: self
                                .open_entity_file()
                                .filter(|_| ids.len() == 1)
                                .filter(|_| {
                                    self.world.get(id).is_some_and(|e| e.parent().is_none())
                                }),
                            tags: self
                                .project
                                .as_ref()
                                .filter(|_| !self.world.get(id).is_some_and(|e| e.in_copy))
                                .map(|p| p.file.tags.clone()),
                            ..Adding::default()
                        };
                        let kept = entity_cards(
                            ui,
                            &mut self.world,
                            &mut self.pending,
                            &ids,
                            &Choices {
                                pictures: &pictures,
                                thumbs: &thumbs,
                                pieces: &pieces,
                                clips_files: &clips_files,
                                clips: clips.as_ref(),
                            },
                            &mut adding,
                        );
                        if let Some(step) = kept {
                            self.first_clips(&ids);
                            self.commit(&step);
                            self.message = Some(step);
                        }
                        if adding.atlas {
                            self.atlas_asked = Some(id);
                        }
                        let asked = egui::Id::new(RENAME_ASKED);
                        if let Some(id) = ui.data_mut(|d| {
                            let id = d.get_temp::<EntityId>(asked);
                            d.remove::<EntityId>(asked);
                            id
                        }) && let Some(name) = self.world.get(id).map(|e| e.name.clone())
                        {
                            self.level.rename(id, &name);
                        }
                        // A tile map is painted one at a time: its card
                        // shows only while it's picked alone.
                        if ids.len() == 1 {
                            self.tile_map_card(ui, id);
                            let layer_names = self.layer_names();
                            let fit = self.look_units(id);
                            let kept = collider_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.collider,
                                fit,
                                &layer_names,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let mut live = self.game.as_ref().map(|game| Live {
                                inside: game
                                    .inside(id)
                                    .into_iter()
                                    .filter_map(|e| self.world.get(e).map(|e| e.name.clone()))
                                    .collect(),
                                shake: None,
                            });
                            let kept = zone_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.zone,
                                fit,
                                &layer_names,
                                live.as_mut(),
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let kept = projectile_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.projectile,
                                &layer_names,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let kept = super::character_card::character_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.character,
                                &self.actions,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let kept = super::path_cards::follows_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.follows,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let kept = super::path_cards::path_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.path,
                                None,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let kept =
                                text_card(ui, &mut self.world, &mut self.pending, id, adding.text);
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let skeletons = self.skeleton_choices();
                            let bone_clips: Vec<String> = self
                                .world
                                .get(id)
                                .and_then(|e| e.skeleton.as_deref())
                                .and_then(|on| self.skeleton_of(&on.file))
                                .map(|s| s.clips.iter().map(|c| c.name.clone()).collect())
                                .unwrap_or_default();
                            let kept = skeleton_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                &skeletons,
                                &bone_clips,
                                adding.skeleton,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let effects = self.effect_choices();
                            let kept = effect_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                &effects,
                                adding.effect,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let kept = parallax_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.parallax,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            // Draw order, for what draws something: every
                            // picked one that does.
                            let drawing: Vec<EntityId> = ids
                                .iter()
                                .copied()
                                .filter(|i| {
                                    self.world.get(*i).is_some_and(super::draw_layers::draws)
                                })
                                .collect();
                            if !drawing.is_empty() {
                                let kept = super::draw_layers::draw_card(
                                    ui,
                                    &mut self.world,
                                    &mut self.pending,
                                    &drawing,
                                );
                                if let Some(step) = kept {
                                    self.commit(&step);
                                    self.message = Some(step);
                                }
                            }
                            let kept = super::camera_areas::camera_area_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.camera_area,
                            );
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            let mut live = self.game.is_some().then(Live::default);
                            let kept = camera_card(
                                ui,
                                &mut self.world,
                                &mut self.pending,
                                id,
                                adding.camera,
                                live.as_mut(),
                            );
                            if let Some((strength, seconds)) = live.and_then(|l| l.shake) {
                                self.try_shake(id, strength, seconds);
                            }
                            if let Some(step) = kept {
                                self.commit(&step);
                                self.message = Some(step);
                            }
                            if let Some(module) = adding.code.take() {
                                self.add_component(id, &module);
                            }
                            if adding.new_code {
                                self.ask_code_for(super::new_files::CodeFor::Entity(id));
                            }
                            if adding.built_in {
                                self.make_built_in(id);
                            }
                            if let Some((tag, on)) = adding.tag_change.take() {
                                // A new name typed in + Tag's menu is the
                                // project's from now on.
                                if on {
                                    self.keep_tag(&tag);
                                }
                                self.change_tag(&ids, &tag, on);
                            }
                            self.code_cards(ui, id);
                        } else {
                            self.add_to_many(ui, &ids, &adding);
                        }
                        let hints = self.world.get(id).map(hints_for).unwrap_or_default();
                        self.hints_card(ui, hints);
                    });
            }
            // A saved entity's tab holds no level: its own card instead of
            // the Level card.
            _ if self.entity_file => self.entity_file_card(&mut inside),
            _ if self.library_panel.shown.is_some() => self.picture_card(&mut inside),
            _ => {
                if let Some(library) = &self.library {
                    let screens: Vec<String> = super::code_cards::screen_files(library)
                        .into_iter()
                        .map(|(name, _)| name)
                        .collect();
                    let shown = self.world.screens.clone();
                    let sounds = super::code_cards::sound_files(library);
                    let mut music = self.world.music.clone();
                    let mut music_rows = MusicRows::default();
                    let mut change = None;
                    let pending = &mut self.pending;
                    fields::card(&mut inside, "Level", |ui| {
                        widgets::label(
                            ui,
                            "Screens shown as it starts",
                            text::row(),
                            colour::TEXT_LABEL,
                        );
                        change = super::tags::names_row(
                            ui,
                            &shown,
                            &screens,
                            "+ Screen",
                            "Make one with the Library's New screen",
                            None,
                        );
                        ui.add_space(size::ROW_GAP);
                        music_rows = level_music_rows(ui, &mut music, &sounds, pending);
                    });
                    if music != self.world.music {
                        self.world.music = music;
                    }
                    if let Some(path) = music_rows.hear {
                        self.play_sound_file(&path);
                    }
                    if !music_rows.holding
                        && let Some(step) = self.pending.take()
                    {
                        self.commit(&step);
                        self.message = Some(step);
                    }
                    if let Some((screen, on)) = change {
                        if on {
                            self.world.screens.push(screen.clone());
                        } else {
                            self.world.screens.retain(|s| *s != screen);
                        }
                        let step = if on {
                            format!("Show {screen} as the level starts")
                        } else {
                            format!("Don't show {screen} as the level starts")
                        };
                        self.commit(&step);
                        self.message = Some(step);
                    }
                    self.level_code_cards(&mut inside);
                    self.game_code_card(&mut inside);
                }
                self.hints_card(
                    &mut inside,
                    &[
                        "Pick something in the level or the view to see its properties here.",
                        "Create › Entity or Sprite puts a new thing in the middle of the view.",
                        "The game's resolution, pixels and ticks are in File › Project settings.",
                    ],
                );
            }
        }
    }

    /// A picture clicked in the Library: its name and place, its size in
    /// pixels and units, how many pieces it's cut into, and buttons to cut
    /// it (Create sprite sheet) and to place it in the middle of the view.
    fn picture_card(&mut self, ui: &mut egui::Ui) {
        let Some(path) = self.library_panel.shown.clone() else {
            return;
        };
        let Some(entry) = self
            .library
            .as_ref()
            .and_then(|l| l.at(&path))
            .filter(|e| e.kind.is_picture())
            .cloned()
        else {
            self.library_panel.shown = None;
            return;
        };
        let size = self
            .library
            .as_ref()
            .and_then(|l| image::image_dimensions(l.pixels_path(&entry)).ok());
        let pieces = entry
            .id
            .as_ref()
            .map_or(0, |id| self.pieces_of(id.as_str()).len());
        let per_unit = self.pixels.per_unit.max(f32::EPSILON);
        let (mut cut, mut place) = (false, false);
        fields::card(ui, "Picture", |ui| {
            widgets::label(ui, entry.stem(), text::row(), colour::TEXT_PRIMARY);
            widgets::label(ui, &entry.path, text::small(), colour::TEXT_META);
            if let Some((w, h)) = size {
                fields::row(ui, "Size", |ui| {
                    widgets::label(
                        ui,
                        &format!(
                            "{w} × {h} px ({} × {} units)",
                            w as f32 / per_unit,
                            h as f32 / per_unit
                        ),
                        text::row(),
                        colour::TEXT_BODY,
                    );
                });
            }
            fields::row(ui, "Pieces", |ui| {
                let words = match pieces {
                    0 => "Not cut: drawn whole".to_string(),
                    1 => "1 piece".to_string(),
                    n => format!("{n} pieces"),
                };
                widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
            });
            ui.horizontal(|ui| {
                cut = widgets::plain(ui, "Create sprite sheet").clicked();
                place = widgets::plain(ui, "Place in the view").clicked();
            });
        });
        if cut {
            self.new_sheet_of(&entry.path);
        }
        if place {
            let dragged = super::library_panel::Dragged {
                id: entry.id,
                name: entry.stem().to_string(),
                kind: entry.kind,
                path: entry.path.clone(),
            };
            self.place_picture(&dragged, self.camera.centre);
        }
        self.hints_card(
            ui,
            &[
                "Drag it onto the view to place it where you let go.",
                "Pick something in the level to see its properties here again.",
            ],
        );
    }

    /// With a saved entity's tab in front and nothing picked: what the file
    /// is, how game code makes one, and a way to pick its top entity.
    fn entity_file_card(&mut self, ui: &mut egui::Ui) {
        let file = self
            .open_entity_file()
            .or_else(|| {
                self.path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .unwrap_or_default();
        let stem = file
            .rsplit('/')
            .next()
            .unwrap_or(&file)
            .trim_end_matches(&format!(".{}", crate::level_file::ENTITY_EXTENSION))
            .trim_end_matches(&format!(".{}", crate::level_file::SPRITE_EXTENSION))
            .to_string();
        let top = self
            .world
            .iter()
            .find(|(_, e)| e.parent().is_none())
            .map(|(id, e)| (id, e.name.clone()));
        let mut pick = None;
        fields::card(ui, "Entity file", |ui| {
            widgets::label(ui, &file, text::row(), colour::TEXT_BODY);
            let made = match super::code_cards::game_name(&stem) {
                Some(name) => format!(
                    "Placed from the Library, or made by game code with World.make(EntityFile.{name}, place)."
                ),
                None => "Placed from the Library. Game code can't make it until its name starts with a letter and has only letters and digits.".to_string(),
            };
            widgets::sentence(ui, &made);
            if let Some((id, name)) = &top
                && widgets::plain(ui, &format!("Pick {name}")).clicked()
            {
                pick = Some(*id);
            }
        });
        if let Some(id) = pick {
            self.selection.only(id);
        }
        self.hints_card(
            ui,
            &[
                "Pick its parts in the Hierarchy to see their properties here.",
                "Every copy of it in a level follows the file.",
            ],
        );
    }

    /// Hints about what's picked, at the bottom of Properties, until
    /// they're turned off (Properties' ⋯ turns them back on).
    fn hints_card(&mut self, ui: &mut egui::Ui, hints: &[&str]) {
        if self.sizes.hints_off || hints.is_empty() {
            return;
        }
        let mut off = false;
        fields::card_folding(
            ui,
            "Hints",
            |ui| {
                if widgets::menu_row(ui, "Turn hints off", "").clicked() {
                    off = true;
                    ui.close();
                }
            },
            |ui| {
                for hint in hints {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(*hint)
                                .font(text::row())
                                .color(colour::TEXT_META),
                        )
                        .wrap()
                        .selectable(false),
                    );
                }
            },
        );
        if off {
            self.sizes.hints_off = true;
        }
    }
}

/// Where a double-click on the entity's name asks for it to be renamed.
pub(super) const RENAME_ASKED: &str = "rename from properties";

/// The cards of what's picked: Transform and Look. With several picked,
/// they show the first's settings, a dash (or "Mixed") where the picked
/// differ, and a change goes to every one of them: a number typed or a
/// box ticked sets them all alike, a number dragged moves each by the same
/// amount (a size grows each by the same share), so things picked together
/// keep their places relative to each other. Once a field lets go, the
/// name of the step its change makes, for the caller to keep.
pub(super) fn entity_cards(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    ids: &[EntityId],
    choices: &Choices<'_>,
    adding: &mut Adding,
) -> Option<String> {
    let ids: Vec<EntityId> = ids
        .iter()
        .copied()
        .filter(|id| world.get(*id).is_some())
        .collect();
    let first_id = *ids.first()?;
    let first = world.get(first_id)?;
    let name = first.name.clone();
    let parent = first
        .parent()
        .and_then(|p| world.get(p))
        .map(|p| p.name.clone());
    let before = world.local(first_id)?;
    let mut local = before;
    let before_look = first.look.clone();
    let mut look = before_look.clone();
    let many = ids.len() > 1;
    let entities = || ids.iter().filter_map(|id| world.get(*id));
    let differ = |value: &dyn Fn(&Transform) -> f32| {
        let mut all = ids
            .iter()
            .filter_map(|id| world.local(*id))
            .map(|t| value(&t));
        let one = all.next();
        all.any(|v| Some(v) != one)
    };
    let mixed_position = [differ(&|t| t.position[0]), differ(&|t| t.position[1])];
    let mixed_rotation = differ(&|t| t.rotation);
    let mixed_scale = differ(&|t| t.scale);
    let mixed_flip = differ(&|t| f32::from(u8::from(t.flip_x)));
    let looks: Vec<Option<Look>> = entities().map(|e| e.look.clone()).collect();
    let mixed_picture = looks
        .iter()
        .flatten()
        .any(|l| before_look.as_ref().is_some_and(|f| f.picture != l.picture));
    let mixed_piece = looks
        .iter()
        .flatten()
        .any(|l| before_look.as_ref().is_some_and(|f| f.piece != l.piece));
    let mixed_clips = looks.iter().flatten().any(|l| {
        before_look
            .as_ref()
            .is_some_and(|f| f.clips.as_ref().map(|c| &c.file) != l.clips.as_ref().map(|c| &c.file))
    });
    let mixed_tint = looks
        .iter()
        .flatten()
        .any(|l| before_look.as_ref().is_some_and(|f| f.tint != l.tint));
    let mixed_visible = entities().any(|e| e.hidden != first.hidden);
    let mut visible = !first.hidden;
    let mut holding = false;
    let mut dragged = false;
    let whose = |what: &str| {
        if many {
            format!("Change {} entities' {what}", ids.len())
        } else {
            format!("Change {name}'s {what}")
        }
    };

    ui.spacing_mut().item_spacing.y = size::CARD_GAP;
    // The picked thing's row, as Solis's: its icon, name and kind, and
    // + Component, a menu of what it can be given.
    let add_look = std::cell::Cell::new(false);
    let has_collider = first.collider.is_some();
    let has_camera = first.camera.is_some();
    let has_parallax = first.parallax.is_some();
    let has_zone = first.zone.is_some();
    let has_projectile = first.projectile.is_some();
    let has_skeleton = first.skeleton.is_some();
    let has_effect = first.effect.is_some();
    let has_text = first.text.is_some();
    let has_path = first.path.is_some();
    let has_follows = first.follows.is_some();
    let has_character = first.character.is_some();
    let has_room = first.camera_area.is_some();
    let has_look = first.look.is_some();
    let lacks_look = looks.iter().any(Option::is_none);
    let lacking = Lacking::of(world, &ids);
    ui.horizontal(|ui| {
        let title = if many {
            format!("{name} and {} more", ids.len() - 1)
        } else {
            name.clone()
        };
        let icon = if has_camera {
            Icon::Camera
        } else if first.tiles.is_some() {
            Icon::TileMap
        } else if first.look.is_some() {
            Icon::Sprite
        } else if has_skeleton {
            Icon::Bones
        } else if has_effect {
            Icon::Sparkle
        } else if has_path {
            Icon::Route
        } else {
            Icon::Empty
        };
        let (spot, _) =
            ui.allocate_exact_size(vec2(size::ROW_ICON, size::ROW_ICON), egui::Sense::hover());
        crate::ui::icons::icon(ui.painter(), spot, icon, colour::ACCENT);
        let named = widgets::label(ui, &title, text::card_name(), colour::TEXT_EMPHASIS)
            .interact(egui::Sense::click())
            .on_hover_text("Double-click to rename");
        // A double-click renames it, in its Level row.
        if named.double_clicked() && !many {
            ui.data_mut(|d| d.insert_temp(egui::Id::new(RENAME_ASKED), first_id));
        }
        let kind = if has_camera {
            "Camera"
        } else if first.tiles.is_some() {
            "Tile map"
        } else if first.look.is_some() {
            "Sprite"
        } else if has_skeleton {
            "Skeleton"
        } else if has_effect {
            "Effect"
        } else if has_text {
            "Text"
        } else if has_zone {
            "Zone"
        } else if has_path {
            "Path"
        } else {
            "Entity"
        };
        let quiet = match parent.as_ref().filter(|_| !many) {
            Some(parent) => format!("{kind} · in {parent}"),
            None => kind.to_string(),
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // With several picked, the parts that can go on them all at
            // once, when any of them lacks it.
            let can_collide = if many {
                lacking.collider
            } else {
                !has_collider
            };
            let can_film = !many && !has_camera;
            let can_layer = !many && has_look && !has_parallax;
            let can_zone = if many { lacking.zone } else { !has_zone };
            let can_shoot = if many {
                lacking.projectile
            } else {
                !has_projectile
            };
            let can_bone = !many && !has_skeleton;
            let can_spark = !many && !has_effect;
            let can_write = if many { lacking.text } else { !has_text };
            let can_route = !many && !has_path;
            let can_follow = if many { lacking.follows } else { !has_follows };
            let can_run = if many {
                lacking.character
            } else {
                !has_character
            };
            let can_room = !many && !has_room;
            // Right to left: + Code at the edge, + Component before it.
            if adding.can_code {
                match code_button(
                    ui,
                    &adding.offered,
                    adding.built_in_for.as_deref(),
                    "+ Code",
                ) {
                    CodeAsk::Nothing => {}
                    CodeAsk::Put(module) => adding.code = Some(module),
                    CodeAsk::New => adding.new_code = true,
                    CodeAsk::BuiltIn => adding.built_in = true,
                }
            }
            let component = ui.add_enabled_ui(
                lacks_look
                    || can_collide
                    || can_zone
                    || can_shoot
                    || can_bone
                    || can_spark
                    || can_write
                    || can_route
                    || can_follow
                    || can_run
                    || can_room
                    || can_film
                    || can_layer,
                |ui| widgets::plain(ui, "+ Component"),
            );
            #[cfg(test)]
            crate::ui::test_window::note(&component.inner, "+ Component");
            // Every row, always in the same order, greyed when it can't be
            // added, so nothing moves under the mouse from one entity to the
            // next.
            egui::Popup::menu(&component.inner).show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                let row = |ui: &mut egui::Ui, can: bool, label: &str| {
                    let clicked = ui
                        .add_enabled_ui(can, |ui| {
                            let r = widgets::menu_row(ui, label, "");
                            #[cfg(test)]
                            crate::ui::test_window::note(&r, &format!("+ Component › {label}"));
                            r
                        })
                        .inner
                        .clicked();
                    if clicked {
                        ui.close();
                    }
                    clicked
                };
                if row(ui, lacks_look, if many { "Looks" } else { "Look" }) {
                    add_look.set(true);
                }
                adding.collider |= row(ui, can_collide, "Collider");
                adding.zone |= row(ui, can_zone, "Zone");
                adding.projectile |= row(ui, can_shoot, "Projectile");
                adding.skeleton |= row(ui, can_bone, "Skeleton");
                adding.effect |= row(ui, can_spark, "Effect");
                adding.text |= row(ui, can_write, "Text");
                adding.path |= row(ui, can_route, "Path");
                adding.follows |= row(ui, can_follow, "Follows a path");
                adding.character |= row(ui, can_run, "Character");
                adding.camera |= row(ui, can_film, "Camera");
                adding.camera_area |= row(ui, can_room, "Camera area");
                adding.parallax |= row(ui, can_layer, "Parallax");
            });
            widgets::shortened(ui, &quiet, text::row(), colour::TEXT_META);
        });
    });
    // Its tags, under its name, when the project has a list of them.
    if let Some(tags) = &adding.tags {
        adding.tag_change = super::tags::chip_row(ui, &first.tags, tags);
    }
    fields::card(ui, "Transform", |ui| {
        fields::row(ui, "Position", |ui| {
            let width = fields::share_of(ui, 2);
            for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
                let number = Number::default().on(axis).mixed(mixed_position[n]);
                let r =
                    fields::number_box(ui, axis_name(axis), &mut local.position[n], &number, width);
                dragged |= r.dragged();
                holding |= pending.note(&r, || whose("position"));
            }
        });
        fields::row(ui, "Rotation", |ui| {
            let mut degrees = local.rotation.to_degrees();
            let number = Number {
                speed: 1.0,
                decimals: 1,
                ..Number::default()
            }
            .unit("°")
            .mixed(mixed_rotation);
            let r = fields::number_box(ui, "Rotation", &mut degrees, &number, f32::INFINITY);
            if r.changed() {
                local.rotation = degrees.to_radians();
            }
            dragged |= r.dragged();
            holding |= pending.note(&r, || whose("rotation"));
        });
        fields::row(ui, "Scale", |ui| {
            let number = Number {
                speed: 0.01,
                range: SCALE.0..=SCALE.1,
                ..Number::default()
            }
            .mixed(mixed_scale);
            let r = fields::number_box(ui, "Scale", &mut local.scale, &number, f32::INFINITY);
            dragged |= r.dragged();
            holding |= pending.note(&r, || whose("scale"));
        });
        fields::row(ui, "Mirrored", |ui| {
            let r = fields::checkbox_of(ui, "Mirrored", &mut local.flip_x, mixed_flip);
            pending.note(&r, || whose("mirroring"));
        });
    });
    let mut look_change = LookChange::None;
    match &mut look {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            let remove_words = if many {
                "Remove their looks"
            } else {
                "Remove the look"
            };
            fields::card_folding(
                ui,
                "Look",
                |ui| {
                    if widgets::menu_row(ui, remove_words, "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Clips", |ui| {
                        let files = choices.clips_files;
                        let now = shown.clips.as_ref().map(|c| c.file.as_str());
                        let (names, at) = clips_names(files, now, mixed_clips);
                        let mut chosen = at;
                        if fields::dropdown(ui, "Clips", &mut chosen, &names, f32::INFINITY)
                            && chosen != at
                            && let Some(file) = chosen_clips(files, now, mixed_clips, chosen)
                        {
                            shown.clips = file
                                .as_deref()
                                .map(|key| game::clips::Playing::new(key, ""));
                            look_change = LookChange::ClipsFile(file);
                            pending.step = Some(whose("clips"));
                        }
                    });
                    if let (Some(playing), false, Some(clips)) =
                        (shown.clips.as_mut(), mixed_clips, choices.clips)
                    {
                        clip_rows(ui, playing, clips, &mut look_change, &mut |what| {
                            pending.step = Some(whose(what));
                        });
                    }
                    if shown.clips.is_none() {
                        fields::row(ui, "Picture", |ui| {
                            let pictures = choices.pictures;
                            let chosen_key = if mixed_picture {
                                // Several pictures: the first row says so, and
                                // the rest are every picture.
                                let mut names: Vec<&str> = vec!["Several pictures"];
                                names.extend(pictures.iter().map(|(_, name)| name.as_str()));
                                let seen = thumbs_after(choices.thumbs, 1);
                                let mut chosen = 0;
                                fields::picture_dropdown(
                                    ui,
                                    "Picture",
                                    &mut chosen,
                                    &names,
                                    &seen,
                                    f32::INFINITY,
                                )
                                .then(|| chosen.checked_sub(1))
                                .flatten()
                                .and_then(|n| pictures.get(n))
                                .map(|(key, _)| key.clone())
                            } else {
                                let (names, known) = picture_names(pictures, &shown.picture);
                                let seen =
                                    thumbs_after(choices.thumbs, usize::from(known.is_none()));
                                let mut chosen = known.unwrap_or(0);
                                fields::picture_dropdown(
                                    ui,
                                    "Picture",
                                    &mut chosen,
                                    &names,
                                    &seen,
                                    f32::INFINITY,
                                )
                                .then(|| picture_key(pictures, known, chosen))
                                .flatten()
                            };
                            if let Some(key) = chosen_key {
                                shown.picture.clone_from(&key);
                                shown.piece = None;
                                look_change = LookChange::Picture(key);
                                pending.step = Some(whose("picture"));
                            }
                        });
                        if !mixed_picture && (!choices.pieces.is_empty() || shown.piece.is_some()) {
                            fields::row(ui, "Piece", |ui| {
                                let (mut names, now) =
                                    piece_names(choices.pieces, shown.piece.as_deref());
                                let now = if mixed_piece {
                                    names.insert(0, "Several pieces");
                                    0
                                } else {
                                    now
                                };
                                let mut chosen = now;
                                if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                                    && let Some(piece) = chosen
                                        .checked_sub(usize::from(mixed_piece))
                                        .and_then(|row| {
                                            chosen_piece(
                                                choices.pieces,
                                                shown.piece.as_deref(),
                                                row,
                                            )
                                        })
                                {
                                    shown.piece = piece.clone();
                                    look_change = LookChange::Piece(piece);
                                    pending.step = Some(whose("piece"));
                                }
                            });
                        }
                        // One shape cut from the picture by hand, for one
                        // entity with a picture.
                        if !many && !mixed_picture && shown.picture != game::world::NO_PICTURE {
                            fields::row(ui, "Cut", |ui| {
                                let said = match shown.cut_part() {
                                    Some([x, y, w, h]) => format!("x {x}, y {y} · {w} × {h} px"),
                                    None => "Whole picture".to_string(),
                                };
                                if widgets::dashed_button(ui, "Atlas…")
                                    .on_hover_text(
                                        "Cut out the one shape this sprite shows from its picture",
                                    )
                                    .clicked()
                                {
                                    adding.atlas = true;
                                }
                                widgets::label(ui, &said, text::row(), colour::TEXT_BODY);
                            });
                        }
                    }
                    fields::row(ui, "Visible", |ui| {
                        let r = fields::checkbox_of(ui, "Visible", &mut visible, mixed_visible);
                        if r.changed() {
                            look_change = LookChange::Visible(visible);
                            let who = if many {
                                format!("{} entities", ids.len())
                            } else {
                                name.clone()
                            };
                            pending.step = Some(if visible {
                                format!("Show {who} as the game starts")
                            } else {
                                format!("Hide {who} as the game starts")
                            });
                        }
                        if !visible && !mixed_visible {
                            widgets::label(
                                ui,
                                "Hidden as it starts",
                                text::row(),
                                colour::TEXT_META,
                            );
                        }
                    });
                    fields::row(ui, "Tint", |ui| {
                        let (changed, open) =
                            fields::colour_box(ui, "Tint", &mut shown.tint, mixed_tint);
                        if changed {
                            look_change = LookChange::Tint(shown.tint);
                            pending.step = Some(whose("tint"));
                        }
                        holding |= open;
                    });
                    // Stretched across and up: a bar, a stretched platform.
                    fields::row(ui, "Stretch", |ui| {
                        let width = fields::share_of(ui, 2);
                        let mut stretch = shown.stretch;
                        for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
                            let number = Number {
                                speed: 0.01,
                                decimals: 2,
                                range: 0.0..=f64::from(game::world::MOST_STRETCH),
                                ..Number::default()
                            }
                            .on(axis);
                            let r = fields::number_box(
                                ui,
                                &format!("Stretch {}", axis_name(axis)),
                                &mut stretch[n],
                                &number,
                                width,
                            );
                            holding |= pending.note(&r, || whose("stretch"));
                        }
                        if stretch != shown.stretch {
                            shown.stretch = stretch;
                            look_change = LookChange::Stretch(stretch);
                        }
                    });
                },
            );
            if remove_asked.get() {
                look_change = LookChange::Remove;
            }
            if look_change == LookChange::Remove {
                pending.step = Some(if many {
                    format!("Remove {} entities' looks", ids.len())
                } else {
                    format!("Remove {name}'s look")
                });
            }
        }
        None => {
            if add_look.get() {
                look_change = LookChange::Add;
                pending.step = Some(if many {
                    format!("Give {} entities looks", ids.len())
                } else {
                    format!("Give {name} a look")
                });
            }
        }
    }
    for id in &ids {
        let Some((entity, place)) = world.parts_mut(*id) else {
            continue;
        };
        *place = carried(place, &before, &local, dragged);
        match &look_change {
            LookChange::None => {}
            LookChange::Picture(key) => {
                if let Some(look) = &mut entity.look {
                    look.picture.clone_from(key);
                    look.piece = None;
                    look.cut = None;
                }
            }
            LookChange::Piece(piece) => {
                // Pieces belong to one picture: only looks showing the
                // first's picture take the piece.
                if let Some(look) = entity
                    .look
                    .as_mut()
                    .filter(|l| before_look.as_ref().is_some_and(|f| f.picture == l.picture))
                {
                    look.piece.clone_from(piece);
                    look.cut = None;
                }
            }
            LookChange::Tint(tint) => {
                if let Some(look) = &mut entity.look {
                    look.tint = *tint;
                }
            }
            LookChange::Stretch(stretch) => {
                if let Some(look) = &mut entity.look {
                    look.stretch = *stretch;
                }
            }
            LookChange::Visible(visible) => {
                entity.hidden = !*visible;
            }
            LookChange::ClipsFile(file) => {
                if let Some(look) = &mut entity.look {
                    look.clips = file
                        .as_deref()
                        .map(|key| game::clips::Playing::new(key, ""));
                }
            }
            LookChange::Clip(_) | LookChange::ClipLook(_) | LookChange::Facing(_) => {
                // A clip's choices belong to one clips file: only looks
                // playing the first's file take them.
                let file = before_look
                    .as_ref()
                    .and_then(|l| l.clips.as_ref())
                    .map(|c| c.file.clone());
                if let Some(playing) = entity
                    .look
                    .as_mut()
                    .and_then(|l| l.clips.as_mut())
                    .filter(|c| Some(&c.file) == file.as_ref())
                {
                    match &look_change {
                        LookChange::Clip(clip) => playing.clip.clone_from(clip),
                        LookChange::ClipLook(look) => playing.look.clone_from(look),
                        LookChange::Facing(facing) => playing.facing = *facing,
                        _ => {}
                    }
                }
            }
            LookChange::Remove => entity.look = None,
            LookChange::Add => {
                if entity.look.is_none() {
                    entity.look = Some(Look::new(game::world::NO_PICTURE));
                }
            }
        }
    }
    if holding {
        return None;
    }
    pending.take()
}

/// What + Code's menu asked for.
pub(super) enum CodeAsk {
    Nothing,
    /// A module of the project's code, to put on the entity.
    Put(String),
    /// A new code file, named first, then put on the entity.
    New,
    /// The saved entity's built-in code, made if it has none, put on it
    /// and opened.
    BuiltIn,
}

/// A + Code button called `words` and its menu ([`code_menu`]): what was
/// asked for.
pub(super) fn code_button(
    ui: &mut egui::Ui,
    offered: &[super::code_cards::CodeOffer],
    built_in_for: Option<&str>,
    words: &str,
) -> CodeAsk {
    let button = widgets::plain(ui, words);
    #[cfg(test)]
    crate::ui::test_window::note(&button, words);
    let mut asked = CodeAsk::Nothing;
    egui::Popup::menu(&button).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        asked = code_menu(ui, offered, built_in_for);
        if !matches!(asked, CodeAsk::Nothing) {
            ui.close();
        }
    });
    asked
}

/// The menu of + Code, as the design draws it: a box to find code in when
/// there's more than a handful (Enter taking the first found that can go
/// on), every module of the project's code with
/// its file (greyed, "already on it", when the entity has it), and New
/// code file… under a line.
fn code_menu(
    ui: &mut egui::Ui,
    offered: &[super::code_cards::CodeOffer],
    built_in_for: Option<&str>,
) -> CodeAsk {
    let find_id = ui.id().with("find code");
    let mut typed: String = ui.data_mut(|d| d.get_temp(find_id).unwrap_or_default());
    let mut asked = CodeAsk::Nothing;
    if offered.len() > fields::HANDFUL {
        let found = fields::search_box(ui, "Find code", &mut typed, "Find code", f32::INFINITY);
        ui.data_mut(|d| d.insert_temp(find_id, typed.clone()));
        // Enter takes the first module found that can go on.
        if found.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && let Some(first) = offered
                .iter()
                .find(|o| !o.on && fields::matches(&o.module, &typed))
        {
            asked = CodeAsk::Put(first.module.clone());
        }
    }
    if !offered.is_empty() {
        widgets::menu_heading(ui, "IN THE PROJECT");
    }
    for offer in offered
        .iter()
        .filter(|o| fields::matches(&o.module, &typed))
    {
        let built_in = game::code::built_in_file(&offer.file).map(|f| format!("built into {f}"));
        let after = if offer.on {
            "already on it"
        } else {
            built_in.as_deref().unwrap_or(offer.file.as_str())
        };
        let row = ui
            .add_enabled_ui(!offer.on, |ui| {
                widgets::menu_row_icon(ui, Icon::CodeFile, colour::KIND_CODE, &offer.module, after)
            })
            .inner;
        if row.clicked() {
            asked = CodeAsk::Put(offer.module.clone());
        }
    }
    if !offered.is_empty() {
        widgets::menu_line(ui);
    }
    if widgets::menu_row_icon(ui, Icon::Plus, colour::KIND_CODE, "New code file…", "").clicked() {
        asked = CodeAsk::New;
    }
    if let Some(file) = built_in_for {
        let name = file.rsplit('/').next().unwrap_or(file);
        let row = widgets::menu_row_icon(
            ui,
            Icon::EntityFile,
            colour::KIND_ENTITY,
            "Built-in code",
            name,
        );
        if row.clicked() {
            asked = CodeAsk::BuiltIn;
        }
    }
    if !matches!(asked, CodeAsk::Nothing) {
        ui.data_mut(|d| d.remove::<String>(find_id));
    }
    asked
}

/// Which parts + Component can give several picked entities at once:
/// those any of them lacks.
#[derive(Debug, Clone, Copy, Default)]
struct Lacking {
    collider: bool,
    zone: bool,
    projectile: bool,
    text: bool,
    follows: bool,
    character: bool,
}

impl Lacking {
    fn of(world: &World, ids: &[EntityId]) -> Self {
        let any = |lacks: fn(&game::world::Entity) -> bool| {
            ids.iter().filter_map(|id| world.get(*id)).any(lacks)
        };
        Self {
            collider: any(|e| e.collider.is_none()),
            zone: any(|e| e.zone.is_none()),
            projectile: any(|e| e.projectile.is_none()),
            text: any(|e| e.text.is_none()),
            follows: any(|e| e.follows.is_none()),
            character: any(|e| e.character.is_none()),
        }
    }
}

impl Editor {
    /// Gives each of several picked entities `ids` the part + Component
    /// asked for, those that lack it, as each card gives one (a collider
    /// fitted to its picture); one undo step for them all.
    fn add_to_many(&mut self, ui: &mut egui::Ui, ids: &[EntityId], adding: &Adding) {
        let asked = [
            (adding.collider, "a collider"),
            (adding.zone, "a zone"),
            (adding.projectile, "a projectile"),
            (adding.text, "a text"),
            (adding.follows, "a path to follow"),
            (adding.character, "a character"),
        ];
        let Some((_, what)) = asked.iter().find(|(on, _)| *on) else {
            return;
        };
        // The cards make the part as they do for one entity, drawn
        // nowhere.
        let mut hidden = ui.new_child(egui::UiBuilder::new().invisible());
        let layer_names = self.layer_names();
        let mut given = 0;
        for &id in ids {
            let fit = self.look_units(id);
            let world = &mut self.world;
            let pending = &mut self.pending;
            let made = if adding.collider {
                collider_card(&mut hidden, world, pending, id, true, fit, &layer_names)
            } else if adding.zone {
                zone_card(
                    &mut hidden,
                    world,
                    pending,
                    id,
                    true,
                    fit,
                    &layer_names,
                    None,
                )
            } else if adding.projectile {
                projectile_card(&mut hidden, world, pending, id, true, &layer_names)
            } else if adding.text {
                text_card(&mut hidden, world, pending, id, true)
            } else if adding.follows {
                super::path_cards::follows_card(&mut hidden, world, pending, id, true)
            } else {
                super::character_card::character_card(
                    &mut hidden,
                    world,
                    pending,
                    id,
                    true,
                    &self.actions,
                )
            };
            given += usize::from(made.is_some());
        }
        if given > 0 {
            let step = format!("Give {given} entities {what}");
            self.commit(&step);
            self.message = Some(step);
        }
    }
}

/// What + Component asked to add to the entity picked alone, for its
/// cards to make.
#[derive(Debug, Default, Clone)]
pub(super) struct Adding {
    /// Whether the Sprite card's Atlas… was clicked: the pop-up opens.
    pub(super) atlas: bool,
    pub(super) collider: bool,
    pub(super) camera: bool,
    pub(super) parallax: bool,
    pub(super) zone: bool,
    pub(super) projectile: bool,
    pub(super) skeleton: bool,
    pub(super) effect: bool,
    pub(super) text: bool,
    pub(super) path: bool,
    pub(super) follows: bool,
    pub(super) character: bool,
    pub(super) camera_area: bool,
    /// The project's code + Code offers, given, with whether + Code shows
    /// (one entity picked, not a saved entity's part, with a project); the
    /// module picked, if one was, or New code file…
    pub(super) offered: Vec<super::code_cards::CodeOffer>,
    pub(super) can_code: bool,
    pub(super) code: Option<String>,
    pub(super) new_code: bool,
    /// The saved entity file open in front, when its top entity is picked:
    /// + Code offers its built-in code; whether that was asked for.
    pub(super) built_in_for: Option<String>,
    pub(super) built_in: bool,
    /// The project's tags, given when there's a project; a tag put on
    /// (true) or taken off what's picked, if one was.
    pub(super) tags: Option<Vec<String>>,
    pub(super) tag_change: Option<(String, bool)>,
}

/// The Camera card of the entity `id`, picked alone: Active (the camera
/// the game looks through; ticking it unticks the others, so a level has
/// one), what it Follows (none, or another entity), its Dead zone across
/// and up, its Smoothing in seconds, and a tile map it Stays inside (none,
/// or one of the level's); its ⋯ menu has Remove the camera. Added from
/// the + Component menu, active if the level has no active camera. Once a
/// field lets go, the name of the step its change makes, for the caller to
/// keep.
pub(super) fn camera_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    live: Option<&mut Live>,
) -> Option<String> {
    use game::cameras::{Camera, MOST_DEAD_ZONE, MOST_SMOOTHING};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.camera.as_deref().copied();
    let mut camera = before;
    // What it can follow (anything else) and stay inside (a tile map).
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut camera {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Camera",
                |ui| {
                    if widgets::menu_row(ui, "Remove the camera", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    let r = fields::checkbox_row(ui, "Active", &mut shown.active);
                    pending.note(&r, || format!("Make {name} the active camera"));
                    widgets::sentence(
                        ui,
                        if shown.active {
                            "The game looks through this camera: while playing, so does the view."
                        } else {
                            "Not looked through: tick Active to make this the game's camera."
                        },
                    );
                    if pick_from_world(ui, "Follows", &mut shown.follows, world, |o, _| o != id) {
                        pending.step = Some(whose("camera's target"));
                    }
                    fields::row(ui, "Dead zone", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in [
                            (0, Axis::W, "Dead zone across"),
                            (1, Axis::H, "Dead zone up"),
                        ] {
                            let number = Number {
                                range: 0.0..=f64::from(MOST_DEAD_ZONE),
                                ..Number::default()
                            }
                            .on(axis);
                            let r = fields::number_box(
                                ui,
                                field,
                                &mut shown.dead_zone[n],
                                &number,
                                width,
                            );
                            holding |= pending.note(&r, || whose("camera's dead zone"));
                        }
                    });
                    fields::row(ui, "Player at", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in [
                            (0, Axis::X, "Followed across from the middle"),
                            (1, Axis::Y, "Followed up from the middle"),
                        ] {
                            let number = Number {
                                range: -f64::from(MOST_DEAD_ZONE)..=f64::from(MOST_DEAD_ZONE),
                                ..Number::default()
                            }
                            .on(axis);
                            let r =
                                fields::number_box(ui, field, &mut shown.offset[n], &number, width);
                            holding |= pending.note(&r, || whose("camera's offset"));
                        }
                    });
                    fields::row(ui, "Smoothing", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(MOST_SMOOTHING),
                            ..Number::default()
                        };
                        let width = ui.available_width();
                        let r = fields::number_box(
                            ui,
                            "Smoothing",
                            &mut shown.smoothing,
                            &number,
                            width,
                        );
                        holding |= pending.note(&r, || whose("camera's smoothing"));
                    });
                    widgets::sentence(
                        ui,
                        "It moves once what it follows leaves the dead zone, catching up in about that many seconds (0 at once).",
                    );
                    if pick_from_world(ui, "Stays inside", &mut shown.stay_inside, world, |_, e| {
                        e.tiles.is_some()
                    }) {
                        pending.step = Some(whose("camera's edges"));
                    }
                    widgets::sentence(
                        ui,
                        "With a tile map chosen, it never shows past that map's edges.",
                    );
                    let r =
                        fields::checkbox_row(ui, "Stays inside its camera areas", &mut shown.areas);
                    pending.note(&r, || whose("camera areas"));
                    widgets::sentence(
                        ui,
                        "Ticked, it keeps to the camera area what it follows is in (+ Component › Camera area on an entity), moving to the next as it crosses.",
                    );
                    if let Some(live) = live {
                        try_shake_row(ui, live);
                    }
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s camera"));
            }
        }
        None => {
            if add {
                camera = Some(Camera {
                    active: world.active_camera().is_none(),
                    ..Camera::default()
                });
                pending.step = Some(format!("Give {name} a camera"));
            }
        }
    }
    if remove {
        camera = None;
    }
    if camera != before {
        // Made active, the others stop being.
        if camera.is_some_and(|c| c.active) && !before.is_some_and(|c| c.active) {
            let others: Vec<EntityId> = world
                .iter()
                .filter(|(other, e)| *other != id && e.camera.as_deref().is_some_and(|c| c.active))
                .map(|(other, _)| other)
                .collect();
            for other in others {
                if let Some(c) = world.get_mut(other).and_then(|e| e.camera.as_deref_mut()) {
                    c.active = false;
                }
            }
        }
        world.get_mut(id)?.camera = camera.map(Box::new);
    }
    if holding {
        return None;
    }
    pending.take()
}

/// The Parallax card of the entity `id`, picked alone: its Scroll across
/// and up (0 stays put on the screen, 1 moves with the world), Repeat
/// across and up, and In front; its ⋯ menu has Remove the parallax. Added
/// from the + Component menu to an entity with a look. Once a field lets
/// go, the name of the step its change makes, for the caller to keep.
pub(super) fn parallax_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    use game::parallax::{MOST_SCROLL, Parallax};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.parallax;
    let mut layer = before;
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut layer {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Parallax",
                |ui| {
                    if widgets::menu_row(ui, "Remove the parallax", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Scroll", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in
                            [(0, Axis::X, "Scroll across"), (1, Axis::Y, "Scroll up")]
                        {
                            let number = Number {
                                range: 0.0..=f64::from(MOST_SCROLL),
                                ..Number::default()
                            }
                            .on(axis);
                            let r =
                                fields::number_box(ui, field, &mut shown.scroll[n], &number, width);
                            holding |= pending.note(&r, || whose("scroll"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "How far it moves with the game's camera: 0 stays put on the screen, 0.5 half as far as the world, 1 with it, above 1 faster.",
                    );
                    for (n, label) in [(0, "Repeat across"), (1, "Repeat up")] {
                        let r = fields::checkbox_row(ui, label, &mut shown.repeat[n]);
                        pending.note(&r, || whose("parallax"));
                    }
                    let r = fields::checkbox_row(ui, "In front", &mut shown.in_front);
                    pending.note(&r, || whose("parallax"));
                    widgets::sentence(
                        ui,
                        if shown.in_front {
                            "Drawn over everything: give it a scroll above 1. A layer chosen in Draw order puts it there instead."
                        } else {
                            "Drawn behind everything, the slowest furthest back. A layer chosen in Draw order puts it there instead."
                        },
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s parallax"));
            }
        }
        None => {
            if add {
                layer = Some(Parallax::default());
                pending.step = Some(format!("Make {name} a parallax layer"));
            }
        }
    }
    if remove {
        layer = None;
    }
    if layer != before {
        world.get_mut(id)?.parallax = layer;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A row named `label` whose dropdown picks one of `list`'s entities (by
/// name), or Nothing, into `chosen`: whether it changed.
/// A row picking one of `world`'s entities that `fits` (or Nothing), as
/// `pick_entity`, the list of them made only while it's open: closed, only
/// the chosen one's name is looked up, so a big level costs nothing a
/// frame.
pub(super) fn pick_from_world(
    ui: &mut egui::Ui,
    label: &str,
    chosen: &mut Option<EntityId>,
    world: &World,
    fits: impl Fn(EntityId, &game::world::Entity) -> bool,
) -> bool {
    let mut changed = false;
    fields::row(ui, label, |ui| {
        // The dropdown is the next thing drawn: its list is open if egui
        // says so for its id. Only then are the entities listed.
        let open = egui::Popup::is_id_open(ui.ctx(), ui.next_auto_id().with("list"));
        let list: Vec<(EntityId, String)> = if open {
            world
                .iter()
                .filter(|(id, e)| fits(*id, e))
                .map(|(id, e)| (id, e.name.clone()))
                .collect()
        } else {
            chosen
                .and_then(|c| Some((c, world.get(c)?)))
                .filter(|(c, e)| fits(*c, e))
                .map(|(c, e)| (c, e.name.clone()))
                .into_iter()
                .collect()
        };
        changed = entity_dropdown(ui, label, chosen, &list);
    });
    changed
}

/// The dropdown of `list` (with Nothing first) choosing `chosen`; whether
/// it changed.
fn entity_dropdown(
    ui: &mut egui::Ui,
    label: &str,
    chosen: &mut Option<EntityId>,
    list: &[(EntityId, String)],
) -> bool {
    let mut names: Vec<&str> = vec!["Nothing"];
    names.extend(list.iter().map(|(_, n)| n.as_str()));
    let at = chosen
        .and_then(|c| list.iter().position(|(o, _)| *o == c))
        .map_or(0, |n| n + 1);
    let mut picked = at;
    if fields::dropdown(ui, label, &mut picked, &names, f32::INFINITY) && picked != at {
        *chosen = picked.checked_sub(1).map(|n| list[n].0);
        return true;
    }
    false
}

/// The Collider card of the entity `id`, picked alone: its shape (a box,
/// a line, or its tile map's cells, greyed without a tile map, on a switch
/// as the Zone card's), a
/// box's size and offset or a line's points (with Add a point and Remove
/// the last), whether it's one-way (not for a line, always stood on from
/// above), whether it carries what stands on it,
/// the layers it's on, and Remove the
/// collider; or Add a collider for an entity without one (its tiles for a
/// tile map, otherwise a box a unit square standing on its feet, on layer
/// 1). Once a field lets go, the
/// name of the step its change makes, for the caller to keep.
pub(super) fn collider_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    fit: Option<[f32; 2]>,
    layer_names: &[String],
) -> Option<String> {
    use game::colliders::{BIGGEST, Collider, MOST_POINTS, Shape, new_line};
    let new_box = || {
        let (size, offset) = fitted_box(fit, [1.0, 1.0]);
        Shape::Box { size, offset }
    };
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let has_map = entity.tiles.is_some();
    // The tiles painted, each once, for a collider of tiles' floor.
    let painted: Vec<String> = entity
        .tiles
        .as_deref()
        .map(|map| {
            map.cells()
                .map(|(_, tile)| tile.to_string())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    let before = entity.collider.clone();
    let mut collider = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut collider {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Collider",
                |ui| {
                    if widgets::menu_row(ui, "Remove the collider", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Shape", |ui| {
                        let at = match shown.shape {
                            Shape::Box { .. } => 0,
                            Shape::Line { .. } => 1,
                            Shape::Tiles => 2,
                        };
                        // A switch as the Zone card's; Tiles greyed for
                        // an entity with no tile map.
                        let mut chosen = at;
                        let choices = [(0, "Box"), (1, "Line"), (2, "Tiles")];
                        if widgets::segmented_some(
                            ui,
                            "Collider shape",
                            &mut chosen,
                            &choices,
                            |n| n != 2 || has_map || at == 2,
                        ) && chosen != at
                        {
                            shown.shape = match chosen {
                                1 => new_line(),
                                2 => Shape::Tiles,
                                _ => new_box(),
                            };
                            pending.step = Some(whose("collider's shape"));
                        }
                    });
                    if matches!(shown.shape, Shape::Tiles) {
                        widgets::label(
                            ui,
                            "Walked over (a floor)",
                            text::row(),
                            colour::TEXT_LABEL,
                        );
                        if let Some((tile, on)) = super::tags::names_row(
                            ui,
                            &shown.walked_over,
                            &painted,
                            "+ Floor tile",
                            "Every tile painted is walked over",
                            None,
                        ) {
                            if on {
                                shown.walked_over.push(tile);
                            } else {
                                shown.walked_over.retain(|t| *t != tile);
                            }
                            pending.step = Some(whose("floor tiles"));
                        }
                        widgets::sentence(
                            ui,
                            "Every other painted tile blocks, but those set as not Solid on the tile map's page: one tile map holds the floor and its walls.",
                        );
                    }
                    if let Shape::Line { points } = &mut shown.shape {
                        for (n, point) in points.iter_mut().enumerate() {
                            fields::row(ui, &format!("Point {}", n + 1), |ui| {
                                let width = fields::share_of(ui, 2);
                                for (i, axis, field) in [(0, Axis::X, "across"), (1, Axis::Y, "up")]
                                {
                                    let number = Number {
                                        range: -f64::from(BIGGEST)..=f64::from(BIGGEST),
                                        ..Number::default()
                                    }
                                    .on(axis);
                                    let r = fields::number_box(
                                        ui,
                                        &format!("Point {} {field}", n + 1),
                                        &mut point[i],
                                        &number,
                                        width,
                                    );
                                    holding |= pending.note(&r, || whose("collider's line"));
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            let more = points.len() < MOST_POINTS;
                            if ui
                                .add_enabled_ui(more, |ui| widgets::plain(ui, "Add a point"))
                                .inner
                                .clicked()
                            {
                                let last = points[points.len() - 1];
                                points.push([last[0] + 1.0, last[1]]);
                                pending.step = Some(whose("collider's line"));
                            }
                            if ui
                                .add_enabled_ui(points.len() > 2, |ui| {
                                    widgets::plain(ui, "Remove the last")
                                })
                                .inner
                                .clicked()
                            {
                                points.pop();
                                pending.step = Some(whose("collider's line"));
                            }
                        });
                        widgets::sentence(
                            ui,
                            "Ground stood on from above: walked up and down slopes up to 50°, jumped up through from below.",
                        );
                    }
                    if let Shape::Box { size, offset } = &mut shown.shape {
                        fields::row(ui, "Size", |ui| {
                            let width = fields::share_of(ui, 2);
                            for (n, axis, field) in [(0, Axis::W, "Width"), (1, Axis::H, "Height")]
                            {
                                let number = Number {
                                    range: 0.0..=f64::from(BIGGEST),
                                    ..Number::default()
                                }
                                .on(axis);
                                let r = fields::number_box(ui, field, &mut size[n], &number, width);
                                holding |= pending.note(&r, || whose("collider's size"));
                            }
                        });
                        fields::row(ui, "Offset", |ui| {
                            let width = fields::share_of(ui, 2);
                            for (n, axis, field) in
                                [(0, Axis::X, "Offset across"), (1, Axis::Y, "Offset up")]
                            {
                                let number = Number::default().on(axis);
                                let r =
                                    fields::number_box(ui, field, &mut offset[n], &number, width);
                                holding |= pending.note(&r, || whose("collider's offset"));
                            }
                        });
                    }
                    let is_line = matches!(shown.shape, Shape::Line { .. });
                    if !is_line {
                        fields::row(ui, "One-way", |ui| {
                            let r = fields::checkbox_of(ui, "One-way", &mut shown.one_way, false);
                            pending.note(&r, || whose("collider"));
                        });
                    }
                    // Said whether ticked or not, so ticking it never moves
                    // the rows under it.
                    if !is_line {
                        widgets::sentence(
                            ui,
                            "One-way: solid only from above, so things land on it and jump up through it.",
                        );
                    }
                    let r =
                        fields::checkbox_row(ui, "Carries what stands on it", &mut shown.carries);
                    pending.note(&r, || whose("collider"));
                    widgets::sentence(
                        ui,
                        "Carrying: what stands on it moves with it, however it's moved, as on a moving platform.",
                    );
                    fields::row(ui, "Layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose("collider's layers"));
                        }
                    });
                    widgets::sentence(ui, "Things block each other only on a layer they share.");
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s collider"));
            }
        }
        None => {
            if add {
                collider = Some(Collider::solid(if has_map {
                    Shape::Tiles
                } else {
                    new_box()
                }));
                pending.step = Some(format!("Give {name} a collider"));
            }
        }
    }
    if remove {
        collider = None;
    }
    if collider != before {
        world.get_mut(id)?.collider = collider;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A new box's size and offset: `fit` (the picture the entity shows, in
/// units), or `otherwise` when it shows none, standing on the entity's
/// feet, as the picture does.
fn fitted_box(fit: Option<[f32; 2]>, otherwise: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let size = fit
        .filter(|f| f.iter().all(|v| v.is_finite() && *v > 0.0))
        .map_or(otherwise, |f| f.map(|v| v.min(game::colliders::BIGGEST)));
    (size, [0.0, size[1] / 2.0])
}

/// The Zone card of the entity `id`, picked alone: its Shape (a box, a
/// circle, or a freeform outline, which starts with no shape, to be drawn
/// in the view), a box's Size and Offset, a circle's Radius and Offset, a
/// freeform outline's count of points (and how to draw one, while none), and the Layers it
/// notices; its ⋯ menu removes it. `add` (asked by + Component) gives it a
/// zone if it has none: 2 units square on its feet, on layer 1. Gives back
/// an undo step's name when a change is to be kept, as [`collider_card`]
/// does.
#[allow(clippy::too_many_arguments)]
pub(super) fn zone_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    fit: Option<[f32; 2]>,
    layer_names: &[String],
    live: Option<&mut Live>,
) -> Option<String> {
    use game::zones::{BIGGEST_ZONE, NEW_CIRCLE, Zone, ZoneShape};
    let new_box = || {
        let (size, offset) = fitted_box(fit, [2.0, 2.0]);
        ZoneShape::Box { size, offset }
    };
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.zone.clone();
    let mut zone = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut zone {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Zone",
                |ui| {
                    if widgets::menu_row(ui, "Remove the zone", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Shape", |ui| {
                        let at = match shown.shape {
                            ZoneShape::Box { .. } => 0,
                            ZoneShape::Circle { .. } => 1,
                            ZoneShape::Freeform { .. } => 2,
                        };
                        let mut chosen = at;
                        let choices = [(0, "Box"), (1, "Circle"), (2, "Freeform")];
                        if widgets::segmented(ui, "Zone shape", &mut chosen, &choices)
                            && chosen != at
                        {
                            // Freeform starts with no shape: it's drawn in
                            // the view (`zone_points.rs`).
                            shown.shape = match chosen {
                                1 => NEW_CIRCLE,
                                2 => ZoneShape::Freeform { points: Vec::new() },
                                _ => new_box(),
                            };
                            pending.step = Some(whose("zone's shape"));
                        }
                    });
                    match &mut shown.shape {
                        ZoneShape::Box { size, offset } => {
                            fields::row(ui, "Size", |ui| {
                                let width = fields::share_of(ui, 2);
                                for (n, axis, field) in
                                    [(0, Axis::W, "Zone width"), (1, Axis::H, "Zone height")]
                                {
                                    let number = Number {
                                        range: 0.0..=f64::from(BIGGEST_ZONE),
                                        ..Number::default()
                                    }
                                    .on(axis);
                                    let r =
                                        fields::number_box(ui, field, &mut size[n], &number, width);
                                    holding |= pending.note(&r, || whose("zone's size"));
                                }
                            });
                            holding |= zone_offset(ui, pending, offset, &whose);
                        }
                        ZoneShape::Circle { radius, offset } => {
                            fields::row(ui, "Radius", |ui| {
                                let number = Number {
                                    range: 0.0..=f64::from(BIGGEST_ZONE / 2.0),
                                    ..Number::default()
                                };
                                let width = ui.available_width();
                                let r =
                                    fields::number_box(ui, "Zone radius", radius, &number, width);
                                holding |= pending.note(&r, || whose("zone's radius"));
                            });
                            holding |= zone_offset(ui, pending, offset, &whose);
                        }
                        ZoneShape::Freeform { points } => {
                            let count = if points.is_empty() {
                                "None yet".to_string()
                            } else {
                                format!("{} points", points.len())
                            };
                            fields::row(ui, "Points", |ui| {
                                widgets::label(ui, &count, text::row(), colour::TEXT_BODY);
                            });
                            if points.is_empty() {
                                widgets::sentence(
                                    ui,
                                    "Click in the view to place its points; click the first point (or press Enter) to close the shape. Esc takes back the points placed.",
                                );
                            }
                        }
                    }
                    fields::row(ui, "Layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose("zone's layers"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Blocks nothing. Tells its code when a collider on these layers comes in (Entered) or goes out (Exited); what came in hears EnteredZone and LeftZone.",
                    );
                    if let Some(live) = &live {
                        fields::row(ui, "Inside now", |ui| {
                            if live.inside.is_empty() {
                                widgets::label(ui, "Nothing", text::row(), colour::TEXT_META);
                            }
                            for name in &live.inside {
                                widgets::tag_chip(ui, name, false);
                            }
                        });
                    }
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s zone"));
            }
        }
        None => {
            if add {
                zone = Some(Zone {
                    shape: new_box(),
                    ..Zone::default()
                });
                pending.step = Some(format!("Make {name} a zone"));
            }
        }
    }
    if remove {
        zone = None;
    }
    if zone != before {
        world.get_mut(id)?.zone = zone;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// A box's or circle's Offset row on the Zone card: whether a number is
/// being held.
fn zone_offset(
    ui: &mut egui::Ui,
    pending: &mut Pending,
    offset: &mut [f32; 2],
    whose: &dyn Fn(&str) -> String,
) -> bool {
    let mut holding = false;
    fields::row(ui, "Offset", |ui| {
        let width = fields::share_of(ui, 2);
        for (n, axis, field) in [
            (0, Axis::X, "Zone offset across"),
            (1, Axis::Y, "Zone offset up"),
        ] {
            let number = Number::default().on(axis);
            let r = fields::number_box(ui, field, &mut offset[n], &number, width);
            holding |= pending.note(&r, || whose("zone's offset"));
        }
    });
    holding
}

/// The least and most a scale may be.
const SCALE: (f64, f64) = (0.01, 100.0);

/// What was done to the looks of what's picked.
#[derive(Debug, Clone, PartialEq)]
enum LookChange {
    None,
    Picture(String),
    Piece(Option<String>),
    Tint([f32; 4]),
    Stretch([f32; 2]),
    /// Shown, or hidden, as the game starts.
    Visible(bool),
    /// Plays a clips file (by ID), or none.
    ClipsFile(Option<String>),
    Clip(String),
    /// Shown in one of the clips file's looks, or its own picture.
    ClipLook(Option<String>),
    Facing(game::clips::Facing),
    Remove,
    Add,
}

/// `own` after the shown transform went from `before` to `after`: each
/// setting that changed is set to the shown one, or, while `dragged`,
/// moved by the same amount (a scale grown by the same share), so several
/// things dragged together keep their places relative to each other.
pub(super) fn carried(
    own: &game::world::Transform,
    before: &game::world::Transform,
    after: &game::world::Transform,
    dragged: bool,
) -> game::world::Transform {
    let mut result = *own;
    for n in 0..2 {
        if after.position[n] != before.position[n] {
            result.position[n] = if dragged {
                own.position[n] + (after.position[n] - before.position[n])
            } else {
                after.position[n]
            };
        }
    }
    if after.rotation != before.rotation {
        result.rotation = if dragged {
            own.rotation + (after.rotation - before.rotation)
        } else {
            after.rotation
        };
    }
    if after.scale != before.scale {
        result.scale = if dragged && before.scale > 0.0 {
            (own.scale * after.scale / before.scale).clamp(SCALE.0 as f32, SCALE.1 as f32)
        } else {
            after.scale
        };
    }
    if after.flip_x != before.flip_x {
        result.flip_x = after.flip_x;
    }
    result
}

/// What a look's dropdowns offer: the pictures, as their key and name, the
/// pieces the look's picture is cut into, by name, the clips files, as
/// their key and name, and the clips file the look plays, read.
pub(super) struct Choices<'a> {
    pub(super) pictures: &'a [(String, String)],
    /// Each of `pictures`' thumbnail, in their order.
    pub(super) thumbs: &'a [Option<(egui::TextureId, [u32; 2])>],
    pub(super) pieces: &'a [String],
    pub(super) clips_files: &'a [(String, String)],
    pub(super) clips: Option<&'a game::clips::Clips>,
}

/// A look's rows for the clips it plays: which clip, the clips file's
/// look it's shown in, and for a clip of four or eight ways, the way it
/// faces. A choice changes `playing`, is noted in `change`, and `step`
/// is told what changed.
fn clip_rows(
    ui: &mut egui::Ui,
    playing: &mut game::clips::Playing,
    clips: &game::clips::Clips,
    change: &mut LookChange,
    step: &mut dyn FnMut(&str),
) {
    let clip_names: Vec<&str> = clips.clips.iter().map(|c| c.name.as_str()).collect();
    fields::row(ui, "Clip", |ui| {
        let (names, at) = named_choice(&clip_names, Some(&playing.clip), "A missing clip");
        let mut chosen = at;
        if fields::dropdown(ui, "Clip", &mut chosen, &names, f32::INFINITY)
            && chosen != at
            && let Some(Some(clip)) = chosen_named(&clip_names, Some(&playing.clip), chosen)
        {
            playing.clip = clip.clone();
            *change = LookChange::Clip(clip);
            step("clip");
        }
    });
    let look_names: Vec<&str> = clips.looks.iter().map(|l| l.name.as_str()).collect();
    if !look_names.is_empty() || playing.look.is_some() {
        fields::row(ui, "Shown in", |ui| {
            let mut offered = vec!["Its own picture"];
            offered.extend(&look_names);
            let now = playing.look.as_deref().unwrap_or("Its own picture");
            let (names, at) = named_choice(&offered, Some(now), "A missing look");
            let mut chosen = at;
            if fields::dropdown(ui, "Shown in", &mut chosen, &names, f32::INFINITY)
                && chosen != at
                && let Some(Some(name)) = chosen_named(&offered, Some(now), chosen)
            {
                let look = (name != "Its own picture").then_some(name);
                playing.look.clone_from(&look);
                *change = LookChange::ClipLook(look);
                step("clips' look");
            }
        });
    }
    let ways = clips
        .clip(&playing.clip)
        .map_or(game::clips::Ways::One, |c| c.ways);
    if ways != game::clips::Ways::One {
        fields::row(ui, "Facing", |ui| {
            let facings = game::clips::Facing::of(ways);
            let names: Vec<&str> = facings.iter().map(|f| f.word()).collect();
            let (names, at) = named_choice(&names, Some(playing.facing.word()), "Between");
            let mut chosen = at;
            if fields::dropdown(ui, "Facing", &mut chosen, &names, f32::INFINITY)
                && chosen != at
                && let Some(facing) = facings.get(chosen - usize::from(names.len() > facings.len()))
            {
                playing.facing = *facing;
                *change = LookChange::Facing(*facing);
                step("facing");
            }
        });
    }
}

/// A dropdown's names for choosing one of `names`, and which is chosen
/// now: `missing` first when `now` is none of them.
pub(super) fn named_choice<'a>(
    names: &[&'a str],
    now: Option<&str>,
    missing: &'a str,
) -> (Vec<&'a str>, usize) {
    match names.iter().position(|n| Some(*n) == now) {
        Some(at) => (names.to_vec(), at),
        None => {
            let mut shown = vec![missing];
            shown.extend(names);
            (shown, 0)
        }
    }
}

/// The name chosen as row `chosen` of [`named_choice`]'s list: none for
/// the missing one.
pub(super) fn chosen_named(
    names: &[&str],
    now: Option<&str>,
    chosen: usize,
) -> Option<Option<String>> {
    let missing = !names.iter().any(|n| Some(*n) == now);
    let row = if missing {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    names.get(row).map(|n| Some((*n).to_string()))
}

/// The names the Clips dropdown shows, and which is chosen now: None
/// (the look shows a picture), then the clips files, after "Several
/// clips" when the picked differ, or "Missing clips" when the look plays
/// a file that's gone.
pub(super) fn clips_names<'a>(
    files: &'a [(String, String)],
    now: Option<&str>,
    mixed: bool,
) -> (Vec<&'a str>, usize) {
    let mut names = vec!["None"];
    names.extend(files.iter().map(|(_, name)| name.as_str()));
    let at = match now {
        None => Some(0),
        Some(key) => files.iter().position(|(k, _)| k == key).map(|n| n + 1),
    };
    match (mixed, at) {
        (false, Some(at)) => (names, at),
        (true, _) => {
            names.insert(0, "Several clips");
            (names, 0)
        }
        (false, None) => {
            names.insert(0, "Missing clips");
            (names, 0)
        }
    }
}

/// The clips file chosen as row `chosen` of [`clips_names`]'s list:
/// `Some(None)` for None, `Some(Some(key))` for a file, and none for the
/// first row when it says "Several" or "Missing".
pub(super) fn chosen_clips(
    files: &[(String, String)],
    now: Option<&str>,
    mixed: bool,
    chosen: usize,
) -> Option<Option<String>> {
    let known = now.is_none_or(|key| files.iter().any(|(k, _)| k == key));
    let row = if mixed || !known {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    match row {
        0 => Some(None),
        n => files.get(n - 1).map(|(key, _)| Some(key.clone())),
    }
}

/// The names a look's piece dropdown shows, and which is chosen now:
/// "Whole picture", then the pieces, after "A missing piece" when the look
/// names a piece that's gone.
pub(super) fn piece_names<'a>(pieces: &'a [String], now: Option<&str>) -> (Vec<&'a str>, usize) {
    let mut names: Vec<&str> = vec!["Whole picture"];
    names.extend(pieces.iter().map(String::as_str));
    match now {
        None => (names, 0),
        Some(name) => match pieces.iter().position(|p| p == name) {
            Some(n) => (names, n + 1),
            None => {
                names.insert(0, "A missing piece");
                (names, 0)
            }
        },
    }
}

/// The piece chosen as row `chosen` of [`piece_names`]'s list: `Some(None)`
/// for the whole picture, `Some(Some(name))` for a piece, and `None` for
/// the missing one (nothing to change to).
pub(super) fn chosen_piece(
    pieces: &[String],
    now: Option<&str>,
    chosen: usize,
) -> Option<Option<String>> {
    let missing = now.is_some_and(|name| !pieces.iter().any(|p| p == name));
    let row = if missing {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    match row {
        0 => Some(None),
        n => pieces.get(n - 1).map(|p| Some(p.clone())),
    }
}

/// The names a look's picture dropdown shows, and which is chosen now:
/// the pictures' names, after "A missing picture" when the look's key is
/// none of theirs.
/// `thumbs` with `first` rows of nothing to see before them, for a list
/// whose first rows aren't pictures ("Several pictures").
pub(super) fn thumbs_after(
    thumbs: &[Option<(egui::TextureId, [u32; 2])>],
    first: usize,
) -> Vec<Option<(egui::TextureId, [u32; 2])>> {
    std::iter::repeat_n(None, first)
        .chain(thumbs.iter().copied())
        .collect()
}

pub(super) fn picture_names<'a>(
    pictures: &'a [(String, String)],
    key: &str,
) -> (Vec<&'a str>, Option<usize>) {
    let mut names: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
    match pictures.iter().position(|(k, _)| k == key) {
        Some(n) => (names, Some(n)),
        None => {
            names.insert(0, "A missing picture");
            (names, None)
        }
    }
}

/// The key of the picture chosen as row `chosen` of [`picture_names`]'s
/// list; none for the missing one.
pub(super) fn picture_key(
    pictures: &[(String, String)],
    known: Option<usize>,
    chosen: usize,
) -> Option<String> {
    let n = if known.is_some() {
        chosen
    } else {
        chosen.checked_sub(1)?
    };
    pictures.get(n).map(|(key, _)| key.clone())
}

/// An axis's name, for screen readers and tests.
fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::X | Axis::W => "Across",
        Axis::Y | Axis::H => "Up",
    }
}

#[cfg(test)]
#[path = "properties_tests.rs"]
mod tests;

/// What's worth knowing about `entity`, for the Hints card.
fn hints_for(entity: &game::world::Entity) -> &'static [&'static str] {
    if entity.camera.is_some() {
        &[
            "The frame round it in the view is what the game shows: press Play to look through it.",
            "Game code shakes it with Camera.shake(intensity, seconds).",
        ]
    } else if entity.tiles.is_some() {
        &[
            "Pick a tile in the Tile map tab below to paint with; right-click in the view to clear a cell.",
        ]
    } else if entity.look.is_some() {
        &[
            "Drag a picture from the Library onto the view to make another sprite.",
            "+ Component gives it a collider, so game code hears when things touch it.",
        ]
    } else {
        &[
            "An entity with no look shows as a marker in the view; drag it like any other.",
            "+ Component gives it a look or a collider.",
        ]
    }
}

/// The Projectile card of the entity `id`, picked alone: its Speed, how far it
/// Goes at most (0 for no limit), and whether walls and things it hits
/// Stop it; its ⋯ menu removes it. `add` (asked by + Component) makes it a
/// projectile: 12 units a second, 20 units at most, stopped by both. Gives back
/// an undo step's name when a change is to be kept, as [`zone_card`]
/// does.
/// The Skeleton card of the entity `id`, if it has a skeleton (or one is
/// being added): which skeleton file, from `files` (their IDs and names),
/// and which of its `clips` it plays as the game starts. A new one takes
/// the first file there is. Gives back the step's name when something
/// changed.
pub(super) fn skeleton_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    files: &[(String, String)],
    clips: &[String],
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.skeleton.clone();
    let mut skeleton = before.clone();
    let mut remove = false;
    match &mut skeleton {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Skeleton",
                |ui| {
                    if widgets::menu_row(ui, "Remove the skeleton", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "File", |ui| {
                        let mut names: Vec<&str> = vec!["None"];
                        names.extend(files.iter().map(|(_, n)| n.as_str()));
                        let at = files
                            .iter()
                            .position(|(key, _)| *key == shown.file)
                            .map_or(0, |at| at + 1);
                        let mut chosen = at;
                        if fields::dropdown(ui, "Skeleton file", &mut chosen, &names, f32::INFINITY)
                            && chosen != at
                        {
                            shown.file = chosen
                                .checked_sub(1)
                                .and_then(|at| files.get(at))
                                .map(|(key, _)| key.clone())
                                .unwrap_or_default();
                            // Another skeleton's clips aren't this one's.
                            shown.clip = None;
                            pending.step = Some(format!("Change {name}'s skeleton"));
                        }
                    });
                    fields::row(ui, "Clip", |ui| {
                        let mut names: Vec<&str> = vec!["None"];
                        names.extend(clips.iter().map(String::as_str));
                        let at = shown
                            .clip
                            .as_ref()
                            .and_then(|c| clips.iter().position(|n| n == c))
                            .map_or(0, |at| at + 1);
                        let mut chosen = at;
                        if fields::dropdown(ui, "Bone clip", &mut chosen, &names, f32::INFINITY)
                            && chosen != at
                        {
                            shown.clip = chosen.checked_sub(1).map(|c| clips[c].clone());
                            pending.step = Some(format!("Change {name}'s bone clip"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Its bones' pictures are drawn on it, turned as the skeleton file says, or moving with its clip as the game plays. Library › New skeleton makes one; clips are made under its Skeleton page.",
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s skeleton"));
            }
        }
        None => {
            if add {
                skeleton = Some(Box::new(game::skeletons::OnEntity {
                    file: files
                        .first()
                        .map(|(key, _)| key.clone())
                        .unwrap_or_default(),
                    ..game::skeletons::OnEntity::default()
                }));
                pending.step = Some(format!("Give {name} a skeleton"));
            }
        }
    }
    if remove {
        skeleton = None;
    }
    if skeleton != before {
        world.get_mut(id)?.skeleton = skeleton;
    }
    pending.take()
}

/// The Effect card of the entity `id`, if it has an effect (or one is
/// being added): which effect, from `files` (their IDs and names). A new
/// one takes the first there is. Gives back the step's name when
/// something changed.
pub(super) fn effect_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    files: &[(String, String)],
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.effect.clone();
    let mut effect = before.clone();
    match &mut effect {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Effect",
                |ui| {
                    if widgets::menu_row(ui, "Remove the effect", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "File", |ui| {
                        let mut names: Vec<&str> = vec!["None"];
                        names.extend(files.iter().map(|(_, n)| n.as_str()));
                        let at = files
                            .iter()
                            .position(|(key, _)| key == shown)
                            .map_or(0, |at| at + 1);
                        let mut chosen = at;
                        if fields::dropdown(ui, "Effect file", &mut chosen, &names, f32::INFINITY)
                            && chosen != at
                        {
                            *shown = chosen
                                .checked_sub(1)
                                .and_then(|at| files.get(at))
                                .map(|(key, _)| key.clone())
                                .unwrap_or_default();
                            pending.step = Some(format!("Change {name}'s effect"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "It plays where the entity stands while the game runs, starting again as each round ends: a torch, smoke from a chimney. Effects are made on the Effects tab; game code plays one once with Effects.play.",
                    );
                },
            );
            if remove_asked.get() {
                effect = None;
                pending.step = Some(format!("Remove {name}'s effect"));
            }
        }
        None => {
            if add {
                effect = Some(
                    files
                        .first()
                        .map(|(key, _)| key.clone())
                        .unwrap_or_default(),
                );
                pending.step = Some(format!("Give {name} an effect"));
            }
        }
    }
    if effect != before {
        world.get_mut(id)?.effect = effect;
    }
    pending.take()
}

/// The Text card of the entity `id`, if it has text in the world (or text
/// is being added): its words, size and colour, as a screen's text has
/// them. Gives back the step's name when something changed, and none while
/// a field is still held.
pub(super) fn text_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    use game::texts::{BIGGEST, Text};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.text.clone();
    let mut text = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut text {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Text",
                |ui| {
                    if widgets::menu_row(ui, "Remove the text", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Words", |ui| {
                        let mut words = shown.words.clone();
                        let r = fields::text_box(ui, "Words", &mut words, "12", f32::INFINITY);
                        if words != shown.words {
                            shown.set_words(&words);
                        }
                        holding |= pending.note(&r, || whose("words"));
                    });
                    fields::row(ui, "Text size", |ui| {
                        let number = Number::whole(1.0, f64::from(BIGGEST)).unit(" px");
                        let r = fields::number_box(
                            ui,
                            "Text size",
                            &mut shown.size,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("text size"));
                    });
                    fields::row(ui, "Colour", |ui| {
                        let (changed, open) =
                            fields::colour_box(ui, "Text colour", &mut shown.colour, false);
                        if changed {
                            pending.step = Some(whose("text colour"));
                        }
                        holding |= open;
                    });
                    fields::row(ui, "Offset", |ui| {
                        let width = fields::share_of(ui, 2);
                        for (n, axis, field) in [
                            (0, Axis::X, "Text offset across"),
                            (1, Axis::Y, "Text offset up"),
                        ] {
                            let number = Number::default().on(axis);
                            let r =
                                fields::number_box(ui, field, &mut shown.offset[n], &number, width);
                            holding |= pending.note(&r, || whose("text's offset"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Drawn centred on the entity's place moved by its offset (over a head, say), in the font screens use. It moves, turns, grows, tints and hides with the entity. Game code sets entity.text.",
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s text"));
            }
        }
        None => {
            if add {
                text = Some(Box::new(Text::default()));
                pending.step = Some(format!("Give {name} text"));
            }
        }
    }
    if remove {
        text = None;
    }
    if text != before {
        world.get_mut(id)?.text = text;
    }
    if holding {
        return None;
    }
    pending.take()
}

pub(super) fn projectile_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
    layer_names: &[String],
) -> Option<String> {
    use game::projectiles::{FASTEST, FURTHEST, Projectile};
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.projectile.clone();
    let mut projectile = before.clone();
    let mut holding = false;
    let mut remove = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut projectile {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Projectile",
                |ui| {
                    if widgets::menu_row(ui, "Remove the projectile", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    fields::row(ui, "Speed", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(FASTEST),
                            decimals: 1,
                            speed: 0.1,
                            ..Number::default()
                        }
                        .unit(" a second");
                        let r = fields::number_box(
                            ui,
                            "Projectile speed",
                            &mut shown.speed,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("projectile's speed"));
                    });
                    fields::row(ui, "Goes at most", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(FURTHEST),
                            decimals: 1,
                            speed: 0.1,
                            ..Number::default()
                        }
                        .unit(" units");
                        let r = fields::number_box(
                            ui,
                            "How far the projectile goes",
                            &mut shown.range,
                            &number,
                            f32::INFINITY,
                        );
                        holding |= pending.note(&r, || whose("projectile's range"));
                    });
                    fields::row(ui, "Stops on", |ui| {
                        ui.horizontal(|ui| {
                            for (on, label, what) in [
                                (&mut shown.stops_on_walls, "walls", "projectile's walls"),
                                (
                                    &mut shown.stops_on_things,
                                    "what it hits",
                                    "projectile's hits",
                                ),
                            ] {
                                if fields::checkbox_words(ui, label, label, on).changed() {
                                    pending.step = Some(whose(what));
                                }
                                ui.add_space(size::GAP);
                            }
                        });
                    });
                    fields::row(ui, "Hits layers", |ui| {
                        if fields::layers(ui, &mut shown.layers, layer_names) {
                            pending.step = Some(whose("projectile's layers"));
                        }
                    });
                    fields::row(ui, "One-way", |ui| {
                        use game::rays::OneWay;
                        let ways = [OneWay::Always, OneWay::FromAbove, OneWay::Never];
                        let names = ["Stop it", "Only from above", "Let it through"];
                        let now = ways.iter().position(|w| *w == shown.one_way).unwrap_or(0);
                        let mut chosen = now;
                        if fields::dropdown(
                            ui,
                            "One-way platforms",
                            &mut chosen,
                            &names,
                            f32::INFINITY,
                        ) && chosen != now
                        {
                            shown.one_way = ways[chosen];
                            pending.step = Some(whose("projectile's one-way platforms"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "Flies the way it faces (its turn, mirrored for the other way). Its code hears Hit with what it hit, and that hears HitBy. 0 goes on for ever; walls are tile maps and lines of ground. It meets only what's on the layers it hits, so a side's bullets can pass through their own side (game code sets entity.hitsLayers); one-way platforms stop it, stop it only coming down, or let it through.",
                    );
                },
            );
            if remove_asked.get() {
                remove = true;
                pending.step = Some(format!("Remove {name}'s projectile"));
            }
        }
        None => {
            if add {
                projectile = Some(Box::new(Projectile::default()));
                pending.step = Some(format!("Make {name} a projectile"));
            }
        }
    }
    if remove {
        projectile = None;
    }
    if projectile != before {
        world.get_mut(id)?.projectile = projectile;
    }
    if holding {
        return None;
    }
    pending.take()
}

/// What the Level card's music rows asked for.
#[derive(Debug, Default)]
struct MusicRows {
    /// A field still held (being dragged or typed in).
    holding: bool,
    /// The path of the sound to hear now, its ▶ pressed.
    hear: Option<String>,
}

/// The Level card's Music and Volume rows: the sound looped as the level
/// starts, picked from the project's `sounds` (by name, with its path), and
/// how loud. Changes are noted in `pending`.
fn level_music_rows(
    ui: &mut egui::Ui,
    music: &mut Option<game::world::LevelMusic>,
    sounds: &[(String, String)],
    pending: &mut Pending,
) -> MusicRows {
    use game::world::LevelMusic;
    let mut asked = MusicRows::default();
    let mut names: Vec<&str> = vec!["None"];
    names.extend(sounds.iter().map(|(name, _)| name.as_str()));
    let was = music.as_ref().map(|m| m.sound.clone());
    // A sound that's gone from the project still shows, so the level
    // doesn't lose it without being told.
    let gone = was
        .as_deref()
        .filter(|name| !sounds.iter().any(|(n, _)| n == name))
        .map(|name| format!("{name} (missing)"));
    if let Some(gone) = &gone {
        names.push(gone);
    }
    let mut chosen = match &was {
        None => 0,
        Some(name) => sounds
            .iter()
            .position(|(n, _)| n == name)
            .map_or(names.len() - 1, |n| n + 1),
    };
    fields::row(ui, "Music", |ui| {
        let room = ui.available_width() - size::FIELD_H - size::GAP;
        if fields::dropdown(ui, "Music", &mut chosen, &names, room) {
            match chosen {
                0 => {
                    *music = None;
                    pending.step = Some("Take the level's music away".into());
                }
                n if n <= sounds.len() => {
                    let sound = sounds[n - 1].0.clone();
                    let volume = music.as_ref().map_or(1.0, |m| m.volume);
                    pending.step = Some(format!("Play {sound} as the level starts"));
                    *music = Some(LevelMusic { sound, volume });
                }
                _ => {}
            }
        }
        let path = music
            .as_ref()
            .and_then(|m| sounds.iter().find(|(n, _)| *n == m.sound))
            .map(|(_, path)| path.clone());
        let hear = ui.add_enabled_ui(path.is_some(), |ui| {
            fields::icon_button(ui, Icon::Play, "Hear the music")
        });
        if hear.inner.clicked() {
            asked.hear = path;
        }
    });
    if let Some(shown) = music {
        fields::row(ui, "Volume", |ui| {
            let mut volume = f64::from(shown.volume);
            let room = ui.available_width();
            let box_w = size::SLIDER_NUMBER_W.min(room / 2.0);
            let step = || "Change the level music's volume".to_string();
            ui.allocate_ui(egui::vec2(room - box_w - size::GAP, size::FIELD_H), |ui| {
                let r = fields::slider(
                    ui,
                    "Volume",
                    &mut volume,
                    0.0,
                    f64::from(LevelMusic::LOUDEST),
                );
                asked.holding |= pending.note(&r, step);
            });
            let number = Number {
                speed: 0.01,
                range: 0.0..=f64::from(LevelMusic::LOUDEST),
                decimals: 2,
                ..Number::default()
            };
            let r = fields::number_box(ui, "Volume", &mut volume, &number, box_w);
            asked.holding |= pending.note(&r, step);
            shown.volume = volume as f32;
        });
    }
    asked
}

/// What a card shows and asks for while the game plays.
#[derive(Debug, Default)]
pub(super) struct Live {
    /// The names of what's inside a zone now.
    pub(super) inside: Vec<String>,
    /// A shake to try on a camera: how strong, and for how many seconds.
    pub(super) shake: Option<(f32, f32)>,
}

/// The Camera card's Try a shake row, while playing: how strong and how
/// long, kept between frames, and Shake, which asks for it in `live`.
fn try_shake_row(ui: &mut egui::Ui, live: &mut Live) {
    let key = ui.id().with("try a shake");
    let (mut strength, mut seconds) = ui
        .data(|d| d.get_temp::<(f32, f32)>(key))
        .unwrap_or((0.5, 0.3));
    fields::row(ui, "Try a shake", |ui| {
        let width = fields::share_of(ui, 3);
        let strong = Number {
            speed: 0.01,
            range: 0.0..=f64::from(game::cameras::MOST_DEAD_ZONE),
            decimals: 2,
            ..Number::default()
        };
        fields::number_box(ui, "Shake strength", &mut strength, &strong, width);
        let long = Number {
            speed: 0.01,
            range: 0.0..=10.0,
            decimals: 2,
            unit: " s",
            ..Number::default()
        };
        fields::number_box(ui, "Shake seconds", &mut seconds, &long, width);
        if widgets::plain(ui, "Shake").clicked() {
            live.shake = Some((strength, seconds));
        }
    });
    ui.data_mut(|d| d.insert_temp(key, (strength, seconds)));
    widgets::sentence(
        ui,
        "Feel a shake's numbers while playing: game code's Camera.shake(strength, seconds) does the same.",
    );
}
