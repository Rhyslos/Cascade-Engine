//! The row at Properties' top: what's picked, + Component and + Code, for one
//! or several entities; and giving several their parts at once.

use super::Editor;
use super::collider_card::{Named, collider_card, zone_card};
use super::new_files::NewFile;
use super::part_cards::{projectile_card, text_card};
use super::properties::{Picked, RENAME_ASKED};
use crate::ui::fields::{self};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, vec2};
use game::world::{EntityId, World};

/// The row at the top: the icon, name and kind, + Component and + Code.
/// Whether a look was asked for.
pub(super) fn name_row(
    ui: &mut egui::Ui,
    world: &World,
    first: &game::world::Entity,
    picked: &Picked,
    adding: &mut Adding,
) -> bool {
    let many = picked.many();
    let parent = first
        .parent()
        .and_then(|p| world.get(p))
        .map(|p| p.name.clone());
    let mut add_look = false;
    let has_collider = first.collider.is_some();
    let has_body = first.body.is_some();
    let has_camera = first.camera.is_some();
    let has_parallax = first.parallax.is_some();
    let has_zone = first.zone.is_some();
    let has_area = first.zone.as_ref().is_some_and(|z| z.area.is_some());
    let has_projectile = first.projectile.is_some();
    let has_skeleton = first.skeleton.is_some();
    let has_effect = first.effect.is_some();
    let has_light = first.light.is_some();
    let has_trail = first.trail.is_some();
    let has_breaks = first.breaks.is_some();
    let has_strand = first.strand.is_some();
    let has_joint = first.joint.is_some();
    let has_trace = first.trace.is_some();
    let has_sound = first.sound.is_some();
    let has_text = first.text.is_some();
    let has_path = first.path.is_some();
    let has_follows = first.follows.is_some();
    let has_character = first.character.is_some();
    let has_room = first.camera_area.is_some();
    let has_look = first.look.is_some();
    let lacks_look = picked
        .ids
        .iter()
        .any(|id| world.get(*id).is_some_and(|e| e.look.is_none()));
    let lacking = Lacking::of(world, &picked.ids);
    ui.horizontal(|ui| {
        let title = if many {
            format!("{} and {} more", picked.name, picked.ids.len() - 1)
        } else {
            picked.name.clone()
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
        // A double-click renames it, in its Level row.
        if named(ui, icon, &title).double_clicked() && !many {
            ui.data_mut(|d| d.insert_temp(egui::Id::new(RENAME_ASKED), picked.ids[0]));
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
        } else if has_light {
            "Light"
        } else if has_sound {
            "Sound"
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
            let can_fall = if many { lacking.body } else { !has_body };
            let can_zone = if many { lacking.zone } else { !has_zone };
            let can_push = !many && !has_area;
            let can_shoot = if many {
                lacking.projectile
            } else {
                !has_projectile
            };
            let can_bone = !many && !has_skeleton;
            let can_spark = !many && !has_effect;
            let can_shine = !many && !has_light;
            let can_trail = !many && !has_trail;
            let can_breaks = !many && !has_breaks;
            let can_strand = !many && !has_strand;
            let can_joint = !many && !has_joint;
            let can_trace = !many && !has_trace;
            let can_sound = !many && !has_sound;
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
            ask_for_code(ui, adding);
            let component = ui.add_enabled_ui(
                lacks_look
                    || can_collide
                    || can_fall
                    || can_zone
                    || can_push
                    || can_shoot
                    || can_bone
                    || can_spark
                    || can_shine
                    || can_sound
                    || can_trail
                    || can_breaks
                    || can_strand
                    || can_joint
                    || can_trace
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
                    add_look = true;
                }
                adding.collider |= row(ui, can_collide, "Collider");
                adding.body |= row(ui, can_fall, "Body");
                adding.zone |= row(ui, can_zone, "Zone");
                adding.area |= row(ui, can_push, "Area");
                adding.projectile |= row(ui, can_shoot, "Projectile");
                adding.skeleton |= row(ui, can_bone, "Skeleton");
                adding.effect |= row(ui, can_spark, "Effect");
                adding.light |= row(ui, can_shine, "Light");
                adding.trail |= row(ui, can_trail, "Trail");
                adding.breaks |= row(ui, can_breaks, "Breaks");
                adding.strand |= row(ui, can_strand, "Strand");
                adding.joint |= row(ui, can_joint, "Joint");
                adding.trace |= row(ui, can_trace, "Trace");
                adding.sound |= row(ui, can_sound, "Sound");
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
    add_look
}

/// What's picked, as Properties' top says it: its icon and its name, which a
/// double-click renames.
pub(super) fn named(ui: &mut egui::Ui, icon: Icon, title: &str) -> egui::Response {
    let (spot, _) =
        ui.allocate_exact_size(vec2(size::ROW_ICON, size::ROW_ICON), egui::Sense::hover());
    crate::ui::icons::icon(ui.painter(), spot, icon, colour::ACCENT);
    widgets::label(ui, title, text::card_name(), colour::TEXT_EMPHASIS)
        .interact(egui::Sense::click())
        .on_hover_text("Double-click to rename")
}

/// + Code, where code can go: what's asked for goes in `adding`.
pub(super) fn ask_for_code(ui: &mut egui::Ui, adding: &mut Adding) {
    if !adding.can_code {
        return;
    }
    match code_button(
        ui,
        &adding.offered,
        adding.built_in_for.as_deref(),
        "+ Code",
    ) {
        CodeAsk::Nothing => {}
        CodeAsk::Put(module) => adding.code = Some(module),
        CodeAsk::New => adding.new_code = Some(NewFile::Code),
        CodeAsk::NewFlow => adding.new_code = Some(NewFile::Flow),
        CodeAsk::BuiltIn => adding.built_in = true,
    }
}

/// What + Code's menu asked for.
pub(super) enum CodeAsk {
    Nothing,
    /// A module of the project's code, to put on the entity.
    Put(String),
    /// A new code file, named first, then put on the entity.
    New,
    /// A new flow, named first, then put on the entity.
    NewFlow,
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
pub(super) fn code_menu(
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
                let (icon, ink) = super::code_cards::code_icon(&offer.file);
                widgets::menu_row_icon(ui, icon, ink, &offer.module, after)
            })
            .inner;
        if row.clicked() {
            asked = CodeAsk::Put(offer.module.clone());
        }
    }
    if !offered.is_empty() {
        widgets::menu_line(ui);
    }
    if widgets::menu_row_icon(ui, Icon::Plus, colour::KIND_FLOW, "New flow…", "").clicked() {
        asked = CodeAsk::NewFlow;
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
pub(super) struct Lacking {
    pub(super) collider: bool,
    pub(super) body: bool,
    pub(super) zone: bool,
    pub(super) projectile: bool,
    pub(super) text: bool,
    pub(super) follows: bool,
    pub(super) character: bool,
}

impl Lacking {
    pub(super) fn of(world: &World, ids: &[EntityId]) -> Self {
        let any = |lacks: fn(&game::world::Entity) -> bool| {
            ids.iter().filter_map(|id| world.get(*id)).any(lacks)
        };
        Self {
            collider: any(|e| e.collider.is_none()),
            body: any(|e| e.body.is_none()),
            zone: any(|e| e.zone.is_none()),
            projectile: any(|e| e.projectile.is_none()),
            text: any(|e| e.text.is_none()),
            follows: any(|e| e.follows.is_none()),
            character: any(|e| e.character.is_none()),
        }
    }
}

/// What + Component asked to add to the entity picked alone, for its
/// cards to make.
#[derive(Debug, Default, Clone)]
pub(super) struct Adding {
    /// Whether the Sprite card's Atlas… was clicked: the pop-up opens.
    pub(super) atlas: bool,
    /// How the Transform card asked to line up what's picked.
    pub(super) align: Option<super::aligning::Align>,
    /// Whether two things picked touch, and why not, given.
    pub(super) why_apart: Option<String>,
    /// Whether the Look card's New… or Edit… beside Palette was clicked.
    pub(super) palette: bool,
    pub(super) collider: bool,
    pub(super) body: bool,
    pub(super) camera: bool,
    pub(super) parallax: bool,
    pub(super) zone: bool,
    pub(super) area: bool,
    pub(super) projectile: bool,
    pub(super) skeleton: bool,
    pub(super) effect: bool,
    pub(super) light: bool,
    pub(super) trail: bool,
    pub(super) breaks: bool,
    pub(super) strand: bool,
    pub(super) joint: bool,
    pub(super) trace: bool,
    pub(super) sound: bool,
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
    pub(super) new_code: Option<NewFile>,
    /// The saved entity file open in front, when its top entity is picked:
    /// + Code offers its built-in code; whether that was asked for.
    pub(super) built_in_for: Option<String>,
    pub(super) built_in: bool,
    /// The project's tags, given when there's a project; a tag put on
    /// (true) or taken off what's picked, if one was.
    pub(super) tags: Option<Vec<String>>,
    pub(super) tag_change: Option<(String, bool)>,
}

impl Editor {
    /// Gives each of several picked entities `ids` the part + Component
    /// asked for, those that lack it, as each card gives one (a collider
    /// fitted to its picture); one undo step for them all.
    pub(super) fn add_to_many(&mut self, ui: &mut egui::Ui, ids: &[EntityId], adding: &Adding) {
        let asked = [
            (adding.collider, "a collider"),
            (adding.body, "a body"),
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
                collider_card(&mut hidden, world, pending, id, true, fit, Named::default())
            } else if adding.body {
                super::body_card::body_card(&mut hidden, world, pending, id, true, fit, false)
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
                    None,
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
