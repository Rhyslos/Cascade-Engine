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
use super::camera_card::{camera_card, parallax_card};
use super::collider_card::{Named, collider_card, zone_card};
use super::component_menu::{Adding, name_row};
use super::joint_card::joint_card;
use super::light_card::light_card;
use super::look_card::{Choices, LookChange, look_card};
use super::part_cards::{effect_card, projectile_card, skeleton_card, text_card};
use super::sound_card::sound_card;
use super::trace_card::trace_card;
use super::trail_card::trail_card;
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
    /// Everything on the entity `id`, the first of what's picked.
    fn entity_properties(&mut self, ui: &mut egui::Ui, id: EntityId) {
        self.scatter_card(ui);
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
        if self.looks_back() {
            widgets::sentence(ui, "As it was then: Back to now to change it.");
            ui.disable();
        }
        self.faces_card(ui);
        // A copy's children from its file are the file's:
        // shown, not changed here.
        if self.world.get(id).is_some_and(|e| e.in_copy) {
            self.file_child_card(ui, id);
            ui.disable();
        } else if self.world.get(id).is_some_and(|e| e.link.is_some()) {
            self.copy_card(ui, id);
        }
        let mut adding = Adding {
            why_apart: self.why_two_are_apart(&ids),
            offered: if ids.len() == 1 {
                super::code_cards::code_offers(self.code.last.as_ref(), &self.world, id)
            } else {
                Vec::new()
            },
            can_code: ids.len() == 1
                && self.library.is_some()
                && !self.world.get(id).is_some_and(|e| e.in_copy),
            built_in_for: self
                .open_entity_file()
                .filter(|_| ids.len() == 1)
                .filter(|_| self.world.get(id).is_some_and(|e| e.parent().is_none())),
            tags: self
                .project
                .as_ref()
                .filter(|_| !self.world.get(id).is_some_and(|e| e.in_copy))
                .map(|p| p.file.tags.clone()),
            ..Adding::default()
        };
        let palettes: Option<Vec<String>> = self.project.as_ref().map(|p| {
            let palettes = &p.file.palettes;
            palettes.iter().map(|p| p.name.clone()).collect()
        });
        let kept = if self.in_3d() {
            self.cards3(ui, &ids, &mut adding)
        } else {
            entity_cards(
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
                    palettes: palettes.as_deref(),
                },
                &mut adding,
            )
        };
        if self.in_3d() && !self.looks_back() {
            self.do_with_block3();
        }
        if let Some(step) = kept {
            self.first_clips(&ids);
            self.commit(&step);
            self.message = Some(step);
        }
        if let Some(align) = adding.align {
            self.align(align);
        }
        if adding.palette {
            let now = self
                .world
                .get(id)
                .and_then(|e| e.look.as_ref()?.palette.clone());
            self.palette_asked = Some(
                match now.filter(|n| self.project_palettes().iter().any(|p| p.name == **n)) {
                    Some(name) => super::palettes::Asked::Edit(name.into(), Some(id)),
                    None => super::palettes::Asked::New(ids.clone()),
                },
            );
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
            self.one_entity_cards(ui, id, &mut adding);
        } else {
            self.add_to_many(ui, &ids, &adding);
        }
        let hints = match self.world.get(id) {
            _ if self.in_3d() => HINTS_3D,
            Some(entity) => hints_for(entity),
            None => &[],
        };
        self.hints_card(ui, hints);
    }

    /// The cards that show for one entity picked alone, and what + Component
    /// and + Code asked for (`adding`).
    fn one_entity_cards(&mut self, ui: &mut egui::Ui, id: EntityId, adding: &mut Adding) {
        self.tile_map_card(ui, id);
        let layer_names = self.layer_names();
        let tags = self.project_tags();
        let materials = self.material_names();
        let trace = std::cell::Cell::new(false);
        let has_look = self.world.get(id).is_some_and(|e| e.look.is_some());
        let fit = self.look_units(id);
        let kept = collider_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.collider,
            fit,
            Named {
                layers: &layer_names,
                tags: &tags,
                materials: &materials,
                trace: has_look.then_some(&trace),
            },
        );
        self.keep_step(kept);
        if trace.get() {
            self.trace_collider(id);
        }
        let running = self.running();
        let kept = super::body_card::body_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.body,
            fit,
            running,
        );
        self.keep_step(kept);
        let kept = joint_card(ui, &mut self.world, &mut self.pending, id, adding.joint);
        self.keep_step(kept);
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
        self.keep_step(kept);
        let moments = self.moment_choices();
        let names = super::area_card::Names {
            tags: &tags,
            materials: &materials,
            moments: &moments,
        };
        let kept = super::area_card::area_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.area,
            &names,
        );
        self.keep_step(kept);
        let kept = projectile_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.projectile,
            &layer_names,
        );
        self.keep_step(kept);
        let its_clips: Option<Vec<String>> = self
            .world
            .get(id)
            .and_then(|e| Some(e.look.as_ref()?.clips.as_ref()?.file.clone()))
            .and_then(|file| self.clips_of(&file))
            .map(|c| c.clips.iter().map(|c| c.name.clone()).collect());
        let kept = super::character_card::character_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.character,
            &self.actions,
            its_clips.as_deref(),
        );
        self.keep_step(kept);
        let kept = super::path_cards::follows_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.follows,
        );
        self.keep_step(kept);
        let kept = super::path_cards::path_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.path,
            None,
        );
        self.keep_step(kept);
        let kept = text_card(ui, &mut self.world, &mut self.pending, id, adding.text);
        self.keep_step(kept);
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
        self.keep_step(kept);
        let effects = self.effect_choices();
        let kept = effect_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            &effects,
            adding.effect,
        );
        self.keep_step(kept);
        let kept = light_card(ui, &mut self.world, &mut self.pending, id, adding.light);
        self.keep_step(kept);
        let tall = self.look_units(id).map_or(1.0, |[_, tall]| tall);
        let kept = trail_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            tall,
            adding.trail,
        );
        self.keep_step(kept);
        let kept = super::breaks_card::breaks_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.breaks,
            &moments,
        );
        self.keep_step(kept);
        let has_strand = self.world.get(id).is_some_and(|e| e.strand.is_some());
        let all = if has_strand {
            self.picture_choices()
        } else {
            Vec::new()
        };
        let library = self.library.as_ref();
        let pieces_of = |key: &str| -> Vec<String> {
            let id = crate::library::AssetId::parse(key);
            let pieces = id.zip(library).map(|(id, l)| l.pieces_of(&id));
            pieces
                .unwrap_or_default()
                .iter()
                .map(|p| p.name.clone())
                .collect()
        };
        let pictures = super::strands::Pictures {
            all: &all,
            pieces_of: &pieces_of,
        };
        let kept = super::strands::strand_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.strand,
            &pictures,
        );
        self.keep_step(kept);
        let kept = trace_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            &layer_names,
            adding.trace,
        );
        self.keep_step(kept);
        let sounds = self.sound_choices();
        let mut hear = None;
        let kept = sound_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            &sounds,
            adding.sound,
            &mut hear,
        );
        self.keep_step(kept);
        if let Some(key) = hear {
            self.try_sound(&key, 1.0);
        }
        let kept = parallax_card(ui, &mut self.world, &mut self.pending, id, adding.parallax);
        self.keep_step(kept);
        // Draw order, for what draws something: every
        // picked one that does.
        let drawing: Vec<EntityId> = [id]
            .iter()
            .copied()
            .filter(|i| self.world.get(*i).is_some_and(super::draw_layers::draws))
            .collect();
        if !drawing.is_empty() {
            let kept =
                super::draw_layers::draw_card(ui, &mut self.world, &mut self.pending, &drawing);
            self.keep_step(kept);
        }
        let kept = super::camera_areas::camera_area_card(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            adding.camera_area,
        );
        self.keep_step(kept);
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
        self.keep_step(kept);
        if let Some(module) = adding.code.take() {
            self.add_component(id, &module);
        }
        if let Some(new) = adding.new_code {
            self.ask_code_for(new, super::new_files::CodeFor::Entity(id));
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
            self.change_tag(&[id], &tag, on);
        }
        self.code_cards(ui, id);
    }

    /// Makes the change a card finished, if it did, one step to undo.
    fn keep_step(&mut self, kept: Option<String>) {
        if let Some(step) = kept {
            self.commit(&step);
            self.message = Some(step);
        }
    }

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
        // A `.cas` file or a flow dropped from the Library onto Properties goes on what's
        // picked as a component.
        if let Some(id) = picked
            && ui.rect_contains_pointer(under)
            && ui.input(|i| i.pointer.any_released())
            && egui::DragAndDrop::payload::<super::library_panel::Dragged>(ui.ctx())
                .is_some_and(|d| d.kind.is_code())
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
                        if self.block_tool.on {
                            self.new_block_card(ui);
                            ui.add_space(size::CARD_GAP);
                        }
                        self.entity_properties(ui, id);
                    });
            }
            // A saved entity's tab holds no level: its own card instead of
            // the Level card.
            _ if self.entity_file => self.entity_file_card(&mut inside),
            _ if self.library_panel.shown.is_some() => self.picture_card(&mut inside),
            _ => {
                if self.in_3d() {
                    inside.spacing_mut().item_spacing.y = size::CARD_GAP;
                    if self.block_tool.on {
                        self.new_block_card(&mut inside);
                    }
                    self.sky_card3(&mut inside);
                    self.picture_card3(&mut inside);
                }
                self.level_card(&mut inside);
                self.hints_card(
                    &mut inside,
                    &[
                        "Pick something in the level or the view to see its properties here.",
                        "Create puts a new thing in the middle of the view.",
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

impl Editor {
    /// For two things picked, both with a collider: whether they touch, and
    /// why not.
    fn why_two_are_apart(&mut self, ids: &[EntityId]) -> Option<String> {
        let [one, two] = ids else {
            return None;
        };
        let has = |id| self.world.get(id).is_some_and(|e| e.collider.is_some());
        let per_unit = self.pixels.per_unit;
        (has(*one) && has(*two)).then(|| self.world.why_apart(*one, *two, per_unit))
    }
}

/// Where a double-click on the entity's name asks for it to be renamed.
pub(super) const RENAME_ASKED: &str = "rename from properties";

/// The cards of the entities `ids`: the name row, Transform and Look, for
/// one or several at once. Gives the finished change's name, if one was.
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
    let picked = Picked {
        name: first.name.clone(),
        ids,
    };
    let looks: Vec<Option<Look>> = picked
        .ids
        .iter()
        .filter_map(|id| world.get(*id))
        .map(|e| e.look.clone())
        .collect();
    let before_look = first.look.clone();

    ui.spacing_mut().item_spacing.y = size::CARD_GAP;
    let add_look = name_row(ui, world, first, &picked, adding);
    // Its tags, under its name, when the project has a list of them.
    if let Some(tags) = &adding.tags {
        adding.tag_change = super::tags::chip_row(ui, &first.tags, tags);
    }
    let before = world.local(first_id)?;
    let mut local = before;
    let (mut holding, dragged) =
        transform_card(ui, world, &picked, &mut local, pending, &mut adding.align);
    if let Some(why) = &adding.why_apart {
        fields::card(ui, "Do they touch?", |ui| widgets::sentence(ui, why));
    }
    let mut change = LookChange::None;
    match before_look.clone() {
        Some(mut shown) => {
            let hidden: Vec<bool> = picked
                .ids
                .iter()
                .filter_map(|id| world.get(*id))
                .map(|e| e.hidden)
                .collect();
            let (made, held) = look_card(
                ui, &picked, &looks, &hidden, &mut shown, choices, pending, adding,
            );
            change = made;
            holding |= held;
        }
        None if add_look => {
            change = LookChange::Add;
            pending.step = Some(if picked.many() {
                format!("Give {} entities looks", picked.ids.len())
            } else {
                format!("Give {} a look", picked.name)
            });
        }
        None => {}
    }
    for id in &picked.ids {
        if let Some((entity, place)) = world.parts_mut(*id) {
            *place = carried(place, &before, &local, dragged);
            change.make(entity, before_look.as_ref());
        }
    }
    if holding {
        return None;
    }
    pending.take()
}

/// What's picked, as the cards name it: one entity, or several led by the
/// first.
pub(super) struct Picked {
    pub(super) ids: Vec<EntityId>,
    /// The first's name.
    pub(super) name: String,
}

impl Picked {
    pub(super) fn many(&self) -> bool {
        self.ids.len() > 1
    }

    /// A change to their `what`, as a step's name.
    pub(super) fn change(&self, what: &str) -> String {
        if self.many() {
            format!("Change {} entities' {what}", self.ids.len())
        } else {
            format!("Change {}'s {what}", self.name)
        }
    }
}

/// Where they stand, relative to their parents. Whether a field is held,
/// and whether it's dragged. `align` is told when they're to be lined up.
fn transform_card(
    ui: &mut egui::Ui,
    world: &World,
    picked: &Picked,
    local: &mut Transform,
    pending: &mut Pending,
    align: &mut Option<super::aligning::Align>,
) -> (bool, bool) {
    let differ = |value: &dyn Fn(&Transform) -> f32| {
        let mut all = picked
            .ids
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
    let (mut holding, mut dragged) = (false, false);
    fields::card(ui, "Transform", |ui| {
        fields::row(ui, "Position", |ui| {
            let width = fields::share_of(ui, 2);
            for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
                let number = Number::default().on(axis).mixed(mixed_position[n]);
                let r =
                    fields::number_box(ui, axis_name(axis), &mut local.position[n], &number, width);
                dragged |= r.dragged();
                holding |= pending.note(&r, || picked.change("position"));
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
            holding |= pending.note(&r, || picked.change("rotation"));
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
            holding |= pending.note(&r, || picked.change("scale"));
        });
        fields::row(ui, "Mirrored", |ui| {
            let r = fields::checkbox_of(ui, "Mirrored", &mut local.flip_x, mixed_flip);
            pending.note(&r, || picked.change("mirroring"));
        });
        if picked.many() {
            *align = super::aligning::align_rows(ui, picked.ids.len());
        }
    });
    (holding, dragged)
}

/// The least and most a scale may be.
const SCALE: (f64, f64) = (0.01, 100.0);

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

/// An axis's name, for screen readers and tests.
pub(super) fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::X | Axis::W => "Across",
        Axis::Y | Axis::H => "Up",
        Axis::Z | Axis::D => "Forward",
    }
}

#[cfg(test)]
#[path = "properties_tests.rs"]
mod tests;

/// What's worth knowing about something in 3D, for the Hints card.
const HINTS_3D: &[&str] = &[
    "F goes to it; Alt and a drag go round it.",
    "Turned is in degrees about each axis; X tips it forward, Y turns it right.",
];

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

/// What a card shows and asks for while the game plays.
#[derive(Debug, Default)]
pub(super) struct Live {
    /// The names of what's inside a zone now.
    pub(super) inside: Vec<String>,
    /// A shake to try on a camera: how strong, and for how many seconds.
    pub(super) shake: Option<(f32, f32)>,
}
