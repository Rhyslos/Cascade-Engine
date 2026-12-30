//! A model's page, as the drawing the project lead approved
//! (`docs/design/model-page/`): the model on the stage, the pieces its file has
//! it in on the left, and in Properties how every one of it is: its size and
//! front, the materials it wears, and how it's solid. A change is seen in the
//! level at once.

use super::Editor;
use super::doc_tabs::Front;
use super::library_panel::Dragged;
use super::materials::{bone_row, file_row_or};
use super::model_files::About;
use super::model_limbs::Limbs;
use super::model_motion::Motion;
use super::model_sways::Moving;
use super::open_files::OpenFiles;
use super::solid_cards3d::{STILL_CUTTING, solid_rows};
use super::stage3d::{Set, Sight, Stage};
use super::view3d::Drawn3;
use crate::library::{AssetId, Kind, Library};
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Color32, Rect, Stroke, Ui, vec2};
use eframe::egui_wgpu;
use game::model_is::{Faces, MODEL_SIZES, ModelIs, StandsOn};
use game::moves3::Moves3;
use render::solid::{MeshId, Solid, Stands};
use std::collections::BTreeSet;
use std::sync::Arc;

/// More triangles than this aren't drawn as wires.
const MOST_WIRES: usize = 60_000;
/// How much of the stage a model fills: a little room round it.
const ROOM: f32 = 1.1;

/// What it's seen as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SeenAs {
    #[default]
    Lit,
    Clay,
    Wires,
}

/// What's listed first on the left: what was last asked to be shown on the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum First {
    #[default]
    Parts,
    Bones,
    Limbs,
}

/// A piece on the graphics card alone, for the line round it: of which reading
/// of which model, and which of its pieces.
struct Alone {
    of: (AssetId, u64, usize),
    mesh: Option<MeshId>,
}

/// The models open, and the one in front.
#[derive(Default)]
pub(super) struct ModelPage {
    pub(super) files: OpenFiles<ModelIs>,
    stage: Stage,
    seen_as: SeenAs,
    /// Shown with the solids it's cut into.
    solids: bool,
    /// The piece picked.
    picked: Option<usize>,
    pub(super) motion: Motion,
    pub(super) limbs: Limbs,
    pub(super) moving: Moving,
    first: First,
    alone: Option<Alone>,
    /// Each mix called something else since its model was opened: whose, what it
    /// was called and what it is.
    pub(super) mixes_called: Vec<(AssetId, String, String)>,
}

impl ModelPage {
    /// Nothing of it picked or played.
    fn put_away(&mut self) {
        self.picked = None;
        self.motion = Motion::default();
        self.limbs.put_away();
        self.moving = Moving::default();
        self.first = First::default();
    }

    /// The model in front, to be on the graphics card.
    pub(super) fn seen(&self) -> Option<AssetId> {
        self.files.front()?.id
    }

    /// The materials it wears, to be there too.
    pub(super) fn worn(&self) -> impl Iterator<Item = AssetId> {
        let worn = self.files.front().into_iter();
        worn.flat_map(|open| open.file.materials.values())
            .filter_map(|key| AssetId::parse(key))
    }
}

impl Editor {
    /// Opens the model at `path` in the project on its tab, in front.
    pub(super) fn open_model(&mut self, path: &str) {
        if let Some(at) = self.model_page.files.find(path) {
            self.bring_model_forward(at);
            return;
        }
        let Some(entry) = self.library.as_ref().and_then(|l| l.at(path)) else {
            return;
        };
        if !self.in_3d() {
            self.message = Some(format!(
                "{} is a 3D model: it's for a project in 3D, which File › New project makes",
                entry.stem()
            ));
            return;
        }
        let is = entry.model.as_deref().cloned().unwrap_or_default();
        let named = (path, entry.stem());
        let at = self.model_page.files.add(named, entry.id, is);
        self.bring_model_forward(at);
    }

    /// Brings the open model `at` to the front, on its tab.
    pub(super) fn bring_model_forward(&mut self, at: usize) {
        if self.model_page.files.front_at() != Some(at) {
            self.model_page.put_away();
            self.model_page.stage.see_front();
        }
        self.model_page.files.bring(at);
        self.in_front = Front::Model;
    }

    /// Closes the model open on `path`, if it is: every one of it is as it was
    /// kept again.
    pub(super) fn close_model_at(&mut self, path: &str) {
        let Some(closed) = self.model_page.files.close(path) else {
            return;
        };
        self.model_page.put_away();
        if self.model_page.files.front().is_none() {
            self.put_behind(Front::Model);
        }
        if let Some(id) = closed.id {
            self.model_page.mixes_called.retain(|(of, ..)| *of != id);
            self.models.try_on(id, None);
        }
    }

    /// Undoes (`back`) or redoes a change to the model in front; what the status
    /// bar says.
    pub(super) fn step_model(&mut self, back: bool) -> String {
        let said = self.model_page.files.step(back);
        self.see_model();
        said
    }

    /// Saves how every one of the model in front is; whether it's saved.
    pub(super) fn save_model(&mut self) -> bool {
        let Some((library, open)) = self.library.as_mut().zip(self.model_page.files.front_mut())
        else {
            return false;
        };
        let was = library.at(&open.path).and_then(|entry| entry.model.clone());
        if let Err(why) = library.set_model(&open.path, &open.file) {
            self.message = Some(format!("Couldn't save {}: {why}", open.name));
            return false;
        }
        open.unsaved = false;
        let (id, is) = (open.id, open.file.clone());
        if let Some(id) = id {
            self.follow_animations(id, &was.unwrap_or_default(), &is);
        }
        true
    }

    /// Why the model `id` isn't seen on its page.
    fn why_unseen(&self, id: AssetId) -> String {
        let is_there = |library: &Library| library.get(&id).is_some();
        if !self.library.as_ref().is_some_and(is_there) {
            return "Its file is gone from the project. Put it back, or close this tab."
                .to_string();
        }
        self.models.wrong(id.as_str()).map_or_else(
            || "Being read…".to_string(),
            |why| format!("It can't be read. {why}"),
        )
    }

    /// Has every one of the model in front seen as it is now.
    pub(super) fn see_model(&mut self) {
        if let Some(open) = self.model_page.files.front()
            && let Some(id) = open.id
        {
            let is = open.unsaved.then(|| Arc::new(open.file.clone()));
            self.models.try_on(id, is);
        }
    }

    /// The model in front wears the material `dragged` in place of its file's
    /// `own`: one step.
    fn model_wears(&mut self, own: &str, dragged: &Dragged) {
        let Some((open, key)) = self.model_page.files.front_mut().zip(dragged.id.as_ref()) else {
            return;
        };
        let was = open.file.clone();
        let key = key.as_str().to_string();
        open.file.materials.insert(own.to_string(), key);
        if open.file != was {
            open.steps.note(was);
            open.unsaved = true;
        }
        self.message = Some(format!("{own} is {} now", dragged.name));
        self.see_model();
    }

    /// The left column on a model's page: the pieces its file has it in, each
    /// with its material, then its bones and its animations. A click picks one or
    /// plays it, and a material may be dropped on a piece.
    pub(super) fn model_parts(&mut self, ui: &mut Ui, area: Rect) {
        let id = self.model_page.seen();
        let from = match (id, &self.library) {
            (Some(id), Some(library)) => self.models.with_animations(library, id),
            _ => Vec::new(),
        };
        let about = id.and_then(|id| self.models.about(id.as_str()));
        let pieces = about.map_or(0, |about| about.pieces.len());
        let known = id.and_then(|id| self.models.known3(id)).cloned();
        let bones = about.and_then(|about| about.moves.as_deref());
        let bones = bones.map_or(0, |moves| moves.skeleton.bones.len());
        let first = self.model_page.first;
        let (title, count) = match (first, &known) {
            (First::Limbs, Some(known)) => ("Limbs", known.parts().len()),
            (First::Bones, _) => ("Bones", bones),
            _ => ("Parts", pieces),
        };
        let head = frame::column_head(ui, area, title, "", &count.to_string());
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::GAP)));
        inside.spacing_mut().item_spacing.y = 0.0;
        let Some((about, open)) = about.zip(self.model_page.files.front()) else {
            return;
        };
        let names = self.material_file_choices();
        let mut picked = self.model_page.picked;
        let mut motion = std::mem::take(&mut self.model_page.motion);
        let mut limbs = std::mem::take(&mut self.model_page.limbs);
        let (mut dropped, mut asked, mut mixes) = (None, None, None);
        let (mut others, mut limb_asked) = (None, None);
        let was_bone = motion.bone();
        let sways: BTreeSet<usize> = known.as_ref().map_or_else(BTreeSet::new, |known| {
            (0..bones).filter(|n| known.sway_of(*n).is_some()).collect()
        });
        let was_limb = known
            .as_ref()
            .and_then(|k| limbs.picked_name(k))
            .map(str::to_string);

        egui::ScrollArea::vertical()
            .id_salt("model's parts")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                let moves = about.moves.as_ref();
                match (first, &known, moves) {
                    (First::Limbs, Some(known), _) => limb_asked = limbs.rows(ui, known),
                    (First::Bones, _, Some(moves)) => {
                        motion.bone_rows(ui, &moves.skeleton, &sways);
                    }
                    _ => {}
                }
                if title != "Parts" {
                    section(ui, "Parts", pieces, None);
                }
                for (n, piece) in about.pieces.iter().enumerate() {
                    let own = &about.materials[piece.material].name;
                    let worn = open.file.materials.get(own);
                    let worn = worn.and_then(|key| names.iter().find(|(kept, _)| kept == key));
                    let made_of = worn.map_or(own, |(_, name)| name);
                    let icon = Some((Icon::Cube, colour::KIND_MODEL));
                    let is_picked = picked == Some(n);
                    let (row, response) =
                        frame::list_row(ui, icon, &piece.name, made_of, 0, is_picked);
                    if response.clicked() {
                        picked = (!is_picked).then_some(n);
                    }
                    if let Some(dragged) = material_over(ui, row) {
                        dropped = Some((own.clone(), dragged));
                    }
                }
                let Some(moves) = moves else {
                    return;
                };
                if let Some(known) = known.as_ref().filter(|_| !moves.animations.is_empty()) {
                    section(ui, "Animations", known.owns().count(), None);
                    asked = motion.animation_rows(ui, known);
                    let adds = Some("Add a mix of animations");
                    let added = section(ui, "Mixes", known.is.mixes.len(), adds);
                    let added = added.filter(|add| add.clicked());
                    let added = added.map(|_| super::model_mix::Asked::Adds);
                    let done = motion.mix_rows(ui, known);
                    mixes = done.or(added);
                }
                if let Some(known) = &known {
                    others = other_rows(ui, &known.is, &from);
                }
                if first != First::Bones {
                    section(ui, "Bones", bones, None);
                    motion.bone_rows(ui, &moves.skeleton, &sways);
                }
            });
        let page = &mut self.model_page;
        page.picked = picked;
        page.motion = motion;
        page.limbs = limbs;
        if let Some(known) = &known {
            // One thing's looked at at a time.
            let is_other = page.motion.is_shown() || page.motion.bone().is_some();
            let limb = page.limbs.picked_name(known);
            if limb.is_some() && limb != was_limb.as_deref() {
                page.show_limbs(true);
            } else if is_other && page.limbs.shown {
                page.show_limbs(false);
            }
            if page.motion.bone() != was_bone {
                page.moving.put_away();
            }
            if let Some((name, found)) = limb_asked {
                self.change_limb(&name, found);
            }
            if let Some((key, asked)) = asked {
                self.change_animation(known, &key, asked);
            }
            if let Some(asked) = mixes {
                self.change_mixes(known, asked);
            }
        }
        if let Some((own, dragged)) = dropped {
            self.model_wears(&own, &dragged);
        }
        if let Some(others) = others {
            self.model_borrows(others);
        }
    }

    /// The model in front has animations from the `others`' files now: one step.
    fn model_borrows(&mut self, others: Vec<String>) {
        let Some(open) = self.model_page.files.front_mut() else {
            return;
        };
        open.steps.note(open.file.clone());
        open.unsaved = true;
        open.file.others = others;
        self.see_model();
    }

    /// The middle of a model's page: the model on the stage.
    pub(super) fn model_centre(&mut self, ui: &mut Ui, area: Rect, gpu: &egui_wgpu::RenderState) {
        let Some(id) = self.model_page.seen() else {
            return;
        };
        self.keep_models(ui.ctx());
        let known = self.models.known3(id).cloned();
        let seconds = ui.input(|i| i.stable_dt).min(0.1);
        let mut area = area;
        if let Some(known) = &known {
            let went = self.model_page.motion.go_on(known, seconds);
            self.hear_moments(known, &went);
            area = self.animation_foot(ui, area, known);
            area = self.mix_foot(ui, area, known);
            if self.model_page.motion.bone().is_some() {
                area = self.sway_foot(ui, area, known);
            }
        }
        let limbs_shown = self.model_page.limbs.shown;
        if let Some(about) = self.models.about(id.as_str()).filter(|_| limbs_shown) {
            let floor = set_of(about, false).floor;
            area = self.limbs_foot(ui, area, floor);
        }
        let drawn = self.drawn3.get_or_insert_with(|| Drawn3::new(gpu));
        if drawn.put_models_of(&mut self.models, (&self.world, Some(id)), gpu) {
            drawn.changed = true;
        }
        let page = &mut self.model_page;
        let (Some(about), Some(open)) = (self.models.about(id.as_str()), page.files.front()) else {
            let words = self.why_unseen(id);
            frame::empty_note(ui, area, &words);
            return;
        };
        let clay = page.seen_as != SeenAs::Lit;
        let mut set = set_of(about, clay);
        let moves = known.as_ref().filter(|known| known.moves.is_some());
        let moves_now = page.motion.going || page.moving.goes() || page.limbs.is_moving();
        if moves_now {
            ui.ctx().request_repaint();
        }
        set.held = page.limbs.holds();
        let reaches = (set.reach, set.floor);
        let has_bone = page.motion.bone().is_some();
        if has_bone && page.moving.is_round() {
            set.reach *= super::model_sways::ROOM;
        }
        let shells = self.models.shells();
        let places = moves.zip(about.moves.as_deref()).map(|(known, moves)| {
            let skeleton = &moves.skeleton;
            let of = (shells, id.as_str(), known);
            let tried = if has_bone {
                page.moving.go_on(of, reaches, seconds)
            } else {
                page.limbs.go_on(known, seconds)
            };
            let made = || skeleton.places(&page.motion.pose(known));
            let places = tried.unwrap_or_else(made);
            set.hooks = skeleton.hung(&places).collect();
            places
        });
        let [right, ahead] = page.limbs.seen();
        set.middle[0] += right;
        set.middle[2] += ahead;
        let hangs = places.as_ref().map(|_| 0);
        let solid = |mesh: MeshId, own: &str, picked: bool| Solid {
            mesh,
            wears: (open.file.materials.get(own)).and_then(|key| self.material_looks.skin(key)),
            stands: Stands {
                ways: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                at: [0.0; 3],
            },
            tint: if clay { [0.5; 3] } else { [1.0; 3] },
            hooks: hangs,
            shades: !picked,
            picked,
            stays_out: false,
        };
        page.picked = page.picked.filter(|n| *n < about.pieces.len());
        let alone = drawn.keep_alone(&mut page.alone, (id, page.picked), about, gpu);
        let parts = drawn.models_on_card().parts(id.as_str()).iter();
        set.things = parts.map(|(mesh, own)| solid(*mesh, own, false)).collect();
        if let Some((mesh, n)) = alone {
            let own = &about.materials[about.pieces[n].material].name;
            set.things.push(solid(mesh, own, true));
        }
        let response = page.stage.show(ui, area, gpu, drawn, &set);
        let sight = page.stage.sight(&set, area);
        let on_card = drawn.models_on_card();
        // Its triangles as they're seen.
        let triangles = || on_card.bent(id.as_str(), &set.hooks);
        // The piece under a place on the stage.
        let under = |at: egui::Pos2| {
            let (from, way) = sight.line(at);
            let which = models::Shell::new(triangles()).meets(from, way)?.which;
            let has = |[from, to]: [u32; 2]| (from..to).contains(&which);
            about.pieces.iter().position(|p| has(p.triangles))
        };
        if response.clicked()
            && !page.limbs.shown
            && let Some(at) = response.interact_pointer_pos()
        {
            page.picked = under(at).filter(|n| page.picked != Some(*n));
        }
        let over = ui.painter().with_clip_rect(area);
        let mut said = vec![high(about)];
        if page.seen_as == SeenAs::Wires {
            if about.triangles > MOST_WIRES {
                said.push("Too many triangles to draw the wires of".to_string());
            } else {
                wires(&over, &sight, &triangles());
            }
        }
        if page.solids
            && let Some(known) = &known
        {
            match known.shell.cut_soon(open.file.pieces.unwrap_or(0).max(1)) {
                Some(pieces) => {
                    let line = Stroke::new(1.0, colour::ACCENT);
                    for [a, b] in pieces.edges() {
                        if let Some((a, b)) = sight.spot(a).zip(sight.spot(b)) {
                            over.line_segment([a, b], line);
                        }
                    }
                }
                None => ui.ctx().request_repaint_after(STILL_CUTTING),
            }
        }
        let skeleton = about.moves.as_deref().map(|moves| &moves.skeleton);
        if let Some((skeleton, places)) = skeleton.zip(places.as_ref())
            && page.motion.bones
        {
            page.motion.draw_bones(&over, &sight, skeleton, places);
        }
        if let Some((known, places)) = moves.zip(places.as_ref())
            && let Some(n) = page.motion.bone()
        {
            super::model_sways::draw_lean(&over, &sight, known, places, n);
        }
        page.limbs.pull(ui, &response, &sight);
        page.pills(ui, area, moves.is_some());
        label(&over, area, &said.join(" · "));
        let dropped = material_over(ui, area).and_then(|dragged| {
            let at = ui.input(|i| i.pointer.latest_pos())?;
            let own = &about.materials[about.pieces.get(under(at)?)?.material].name;
            Some((own.clone(), dragged))
        });
        if let Some((own, dragged)) = dropped {
            self.model_wears(&own, &dragged);
        }
        if let Some((known, places)) = known.as_ref().zip(places.as_ref()) {
            self.strikes_over(ui, (&over, &sight), known, places);
            if self.model_page.limbs.shown {
                let under = self.limbs_over(ui, (&over, &sight), known, places);
                if let Some(folds) = self.model_page.limbs.folds(known) {
                    super::model_limbs::legend(ui, area, folds);
                }
                if response.clicked() && !self.model_page.limbs.falls() {
                    self.pick_limb(known, under);
                }
            }
        }
    }

    /// The right column on a model's page.
    pub(super) fn model_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some((name, id)) = self
            .model_page
            .files
            .front()
            .map(|o| (o.name.clone(), o.id))
        else {
            return;
        };
        let known = id.and_then(|id| self.models.known3(id)).cloned();
        let own = known.as_ref().and_then(|k| self.model_page.motion.own(k));
        let tried = self.model_page.motion.tried.as_ref();
        let shown = tried.map(|tried| tried.name.as_str());
        let shown = shown.or(own.as_ref().map(|own| own.name));
        let limbs = &self.model_page.limbs;
        let limbs_of = known.as_ref().filter(|_| limbs.shown);
        let shown = shown.or(limbs_of.and_then(|known| limbs.picked_name(known)));
        let bone = self.model_page.motion.bone();
        let bone = known.as_ref().zip(bone);
        let bone = bone.filter(|(known, n)| {
            let moves = known.moves.as_deref();
            moves.is_some_and(|moves| *n < moves.skeleton.bones.len())
        });
        let shown = shown.or(bone.map(|(known, n)| {
            let moves = known.moves.as_deref();
            moves.map_or("", |moves| moves.skeleton.bones[n].name.as_str())
        }));
        let is_mix = tried.is_some();
        let title = shown.map_or(name.clone(), |shown| format!("{name} · {shown}"));
        let head = frame::column_head(ui, area, "Properties", &title, "");
        if let Some((own, known)) = own.zip(known.as_ref()) {
            self.animation_properties(ui, head, (&own, known));
            return;
        }
        if let Some(known) = known.as_ref().filter(|_| is_mix) {
            self.mix_properties(ui, head, known);
            return;
        }
        if let Some(known) = limbs_of {
            self.limb_properties(ui, head, known);
            return;
        }
        if let Some((known, n)) = bone {
            self.bone_properties(ui, head, known, n);
            return;
        }
        let moves = known.as_ref().and_then(|known| known.moves.clone());
        let materials = self.material_file_choices();
        let worn: Vec<AssetId> = self.model_page.worn().collect();
        let balls: Vec<(AssetId, Option<egui::TextureId>)> =
            (worn.into_iter().map(|id| (id, self.material_ball_of(id)))).collect();
        let about = id.and_then(|id| self.models.about(id.as_str()));
        let shell = id
            .and_then(|id| self.models.known3(id))
            .map(|k| k.shell.clone());
        let Some(open) = self.model_page.files.front_mut() else {
            return;
        };
        if let Some(library) = &self.library {
            open.used.look(library, &open.path, &open.name, "Model");
        }
        let before = open.file.clone();
        let mut opened = None;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("model settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let is = &mut open.file;
                fields::card(ui, "Model", |ui| model_rows(ui, is, about));
                ui.add_space(size::CARD_GAP);
                if let Some(about) = about {
                    fields::card(ui, "Materials", |ui| {
                        worn_rows(ui, is, about, &materials, &balls);
                    });
                    ui.add_space(size::CARD_GAP);
                }
                fields::card(ui, "Solid", |ui| {
                    let most = is.pieces.unwrap_or(0).max(1);
                    let cut = shell.as_ref().map(|shell| shell.cut_soon(most));
                    if cut.as_ref().is_some_and(Option::is_none) {
                        ui.ctx().request_repaint_after(STILL_CUTTING);
                    }
                    let count = cut.flatten().map(|cut| cut.count());
                    solid_rows(ui, &mut is.pieces, None, false, count);
                    fields::tip_line(
                        ui,
                        "Wherever it's solid, unless its Collider says otherwise.",
                    );
                });
                ui.add_space(size::CARD_GAP);
                if let Some(moves) = &moves {
                    fields::card(ui, "Reaching", |ui| reaching_rows(ui, is, moves));
                    ui.add_space(size::CARD_GAP);
                }
                opened = open.used.card(ui);
            });
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
        if let Some(path) = opened {
            let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
            if let Some(entry) = entry {
                self.open_entry(&entry);
            }
        }
    }
}

impl ModelPage {
    /// Shows its limbs, or doesn't: with nothing else picked or played.
    fn show_limbs(&mut self, shown: bool) {
        if shown {
            self.motion.stand();
            self.motion.bones = false;
            self.moving.put_away();
            self.limbs.shown = true;
        } else {
            self.limbs.put_away();
        }
    }

    /// What it's seen as, and whether its bones, if it `has_bones`, and its
    /// solids are shown, over `area`'s top.
    fn pills(&mut self, ui: &mut Ui, area: Rect, has_bones: bool) {
        let row = Rect::from_min_size(
            area.min + vec2(size::GAP, size::GAP),
            vec2(area.width() * 0.6, size::FIELD_H),
        );
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let ways = [
            (SeenAs::Lit, "Lit"),
            (SeenAs::Clay, "Clay"),
            (SeenAs::Wires, "Wires"),
        ];
        widgets::segmented(&mut at, "Seen as", &mut self.seen_as, &ways);
        let mut left = at.min_rect().right() + size::GAP;
        let mut pill = |words: &str, on: &mut bool| {
            let wide = vec2(widgets::pill_width(ui, words, false), size::FIELD_H);
            let spot = Rect::from_min_size(egui::pos2(left, row.top()), wide);
            left = spot.right() + size::GAP;
            if widgets::pill(ui, spot, words, false, *on, words).clicked() {
                *on = !*on;
            }
        };
        let (mut bones, mut limbs) = (self.motion.bones, self.limbs.shown);
        if has_bones {
            pill("Bones", &mut bones);
        }
        pill("Solids", &mut self.solids);
        if has_bones {
            pill("Limbs", &mut limbs);
        }
        if bones != self.motion.bones {
            self.motion.bones = bones;
            if bones {
                self.first = First::Bones;
                self.show_limbs(false);
            }
        }
        if limbs != self.limbs.shown {
            self.show_limbs(limbs);
            if limbs {
                self.first = First::Limbs;
            }
        }
        self.stage.light_pills(ui, area);
    }
}

impl Drawn3 {
    /// Has the piece `picked` of a model on the card alone, for the line round
    /// it: which mesh, and which piece.
    fn keep_alone(
        &mut self,
        alone: &mut Option<Alone>,
        (id, picked): (AssetId, Option<usize>),
        about: &About,
        gpu: &egui_wgpu::RenderState,
    ) -> Option<(MeshId, usize)> {
        let serial = self.models_on_card().serial(id.as_str());
        let of = serial.zip(picked).map(|(serial, n)| (id, serial, n));
        if alone.as_ref().map(|alone| alone.of) != of {
            if let Some(mesh) = alone.take().and_then(|old| old.mesh) {
                self.solids().forget(mesh);
            }
            if let Some(of) = of {
                let piece = about.pieces.get(of.2);
                let mesh = piece.and_then(|piece| self.models_on_card().piece(id.as_str(), piece));
                let mesh = mesh.and_then(|mesh| {
                    let solids = self.solids();
                    solids.add_mesh(&gpu.device, &gpu.queue, &mesh)
                });
                *alone = Some(Alone { of, mesh });
            }
        }
        let alone = alone.as_ref()?;
        Some((alone.mesh?, alone.of.2))
    }
}

/// The other files a model that `is` so has animations from, and a + that adds one
/// of those there are, `from`: which it has now, if that's changed.
fn other_rows(
    ui: &mut Ui,
    is: &ModelIs,
    from: &[(String, String, usize, usize)],
) -> Option<Vec<String>> {
    if from.is_empty() && is.others.is_empty() {
        return None;
    }
    let mut now = None;
    let add = section(
        ui,
        "From other files",
        is.others.len(),
        Some("Animations from another model's file"),
    );
    for (n, key) in is.others.iter().enumerate() {
        let there = from.iter().find(|(own, ..)| own == key);
        let (name, quiet) = match there {
            Some((_, name, _, 0)) => (name.as_str(), "its bones differ".to_string()),
            Some((_, name, count, _)) => (name.as_str(), count.to_string()),
            None => ("A file that's gone", String::new()),
        };
        let icon = Some((Icon::Cube, colour::KIND_MODEL));
        let (_, response) = frame::list_row(ui, icon, name, &quiet, 0, false);
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Take away", "").clicked() {
                let mut others = is.others.clone();
                others.remove(n);
                now = Some(others);
                ui.close();
            }
        });
    }
    if let Some(add) = add {
        egui::Popup::menu(&add).show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            let free = from.iter().filter(|(key, ..)| !is.others.contains(key));
            let mut any = false;
            for (key, name, count, alike) in free {
                any = true;
                let quiet = if *alike == 0 {
                    "bones differ".to_string()
                } else {
                    count.to_string()
                };
                if widgets::menu_row(ui, name, &quiet).clicked() {
                    let mut others = is.others.clone();
                    others.push(key.clone());
                    now = Some(others);
                    ui.close();
                }
            }
            if !any {
                widgets::menu_heading(ui, "No other model has animations");
            }
        });
    }
    now
}

/// The heading of a part of the left column, with how many there are, and a +
/// that `adds` one, if it does.
pub(super) fn section(
    ui: &mut Ui,
    title: &str,
    count: usize,
    adds: Option<&str>,
) -> Option<egui::Response> {
    ui.add_space(size::GAP);
    let room = vec2(ui.available_width(), size::COLUMN_HEADER_H);
    let (row, _) = ui.allocate_exact_size(room, egui::Sense::hover());
    let line = Stroke::new(size::LINE, colour::STRONG_LINE);
    ui.painter().hline(row.x_range(), row.top(), line);
    let (font, ink) = (text::column_title(), colour::TEXT_PRIMARY);
    let words = row.shrink2(vec2(size::GAP, 0.0));
    widgets::words(ui, words, egui::Align2::LEFT_CENTER, title, font, ink);
    let (count, ink) = (count.to_string(), colour::TEXT_META);
    let right = egui::Align2::RIGHT_CENTER;
    widgets::words(ui, words, right, &count, text::row(), ink);
    let adds = adds?;
    let side = vec2(size::FIELD_H, size::FIELD_H);
    let spot = egui::pos2(words.right() - 28.0, row.center().y);
    let mut at = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(spot, side)));
    Some(fields::icon_button(&mut at, Icon::Plus, adds))
}

/// The stage for a model: its middle, how far it reaches, and its floor, where
/// it stands or under it.
pub(super) fn set_of(about: &About, clay: bool) -> Set {
    let [low, high] = about.bounds;
    let half = [0, 1, 2].map(|n| 0.5 * (high[n] - low[n]));
    Set {
        middle: [0, 1, 2].map(|n| 0.5 * (low[n] + high[n])),
        reach: half.iter().map(|v| v * v).sum::<f32>().sqrt() * ROOM,
        floor: low[1].min(0.0),
        clay,
        ..Set::default()
    }
}

/// How high it is, in words.
fn high(about: &About) -> String {
    format!("{} m high", super::cards3d::short(about.measures[1]))
}

/// `words` at the foot of `area`, on a dark back.
fn label(painter: &egui::Painter, area: Rect, words: &str) {
    let ink = colour::TEXT_PRIMARY;
    let laid = painter.layout_no_wrap(words.to_string(), text::small(), ink);
    let room = laid.size() + vec2(2.0 * size::GAP, size::GAP);
    let at = area.left_bottom() + vec2(size::GAP, -size::GAP - room.y);
    let back = Rect::from_min_size(at, room);
    painter.rect_filled(back, size::radius::SMALL, colour::PANEL);
    painter.galley(at + vec2(size::GAP, 0.5 * size::GAP), laid, ink);
}

/// The edges of those of `triangles` that face the eye.
fn wires(painter: &egui::Painter, sight: &Sight, triangles: &[[[f32; 3]; 3]]) {
    let line = Stroke::new(1.0, colour::TEXT_META);
    for three in triangles.iter().filter(|three| sight.faces(**three)) {
        let [Some(a), Some(b), Some(c)] = three.map(|at| sight.spot(at)) else {
            continue;
        };
        for ends in [[a, b], [b, c], [c, a]] {
            painter.line_segment(ends, line);
        }
    }
}

/// The material let go of over `area` this frame, if one is. While one's held
/// there, a line says it would be taken.
fn material_over(ui: &Ui, area: Rect) -> Option<Dragged> {
    let at = ui.input(|i| i.pointer.latest_pos())?;
    let held = egui::DragAndDrop::payload::<Dragged>(ui.ctx())?;
    if held.kind != Kind::Material || !area.contains(at) || !ui.clip_rect().contains(at) {
        return None;
    }
    if ui.input(|i| i.pointer.any_released()) {
        let taken = egui::DragAndDrop::take_payload::<Dragged>(ui.ctx())?;
        return Some((*taken).clone());
    }
    let line = Stroke::new(1.0, colour::ACCENT);
    let inside = egui::StrokeKind::Inside;
    ui.painter().rect_stroke(area, 0.0, line, inside);
    None
}

fn model_rows(ui: &mut Ui, is: &mut ModelIs, about: Option<&About>) {
    fields::row(ui, "Size", |ui| {
        let number = Number {
            range: f64::from(MODEL_SIZES[0])..=f64::from(MODEL_SIZES[1]),
            speed: f64::from(is.size).clamp(0.01, 10.0) * 0.01,
            decimals: if is.size < 0.1 { 4 } else { 2 },
            ..Number::default()
        };
        fields::number_box(ui, "Size", &mut is.size, &number, f32::INFINITY);
    });
    fields::row(ui, "Its front is", |ui| {
        let ways = [Faces::Forward, Faces::Right, Faces::Back, Faces::Left];
        let words = ["Forward", "What's right", "What's behind", "What's left"];
        let mut chosen = ways.iter().position(|w| *w == is.faces).unwrap_or(0);
        if fields::dropdown(ui, "Its front is", &mut chosen, &words, f32::INFINITY) {
            is.faces = ways[chosen];
        }
    });
    fields::row(ui, "Stands on", |ui| {
        let ways = [StandsOn::AsMade, StandsOn::Feet, StandsOn::Middle];
        let words = ["What its file says", "Its foot", "Its middle"];
        let mut chosen = ways.iter().position(|w| *w == is.stands).unwrap_or(0);
        if fields::dropdown(ui, "Stands on", &mut chosen, &words, f32::INFINITY) {
            is.stands = ways[chosen];
        }
    });
    let Some(about) = about else {
        return;
    };
    for line in super::cards3d::about_lines(about) {
        widgets::sentence(ui, &line);
    }
}

/// What its limbs reach for by themselves, and which bones they are.
fn reaching_rows(ui: &mut Ui, is: &mut ModelIs, moves: &Moves3) {
    let own = &mut is.reaches;
    let bones = &moves.skeleton.bones;
    let names: Vec<String> = bones.iter().map(|bone| bone.name.clone()).collect();
    let found = |n: Option<&usize>| {
        n.map_or("None found".to_string(), |n| {
            format!("Found: {}", bones[*n].name)
        })
    };
    fields::row(ui, "Feet", |ui| {
        let words = "Follow the ground";
        fields::checkbox_words(ui, "Feet follow the ground", words, &mut own.feet);
    });
    let feet = &moves.limbs.feet;
    if let [_, _, more @ ..] = feet.as_slice()
        && !more.is_empty()
    {
        let feet: Vec<&str> = feet.iter().map(|n| bones[*n].name.as_str()).collect();
        widgets::sentence(ui, &format!("{} feet: {}.", feet.len(), feet.join(", ")));
    } else {
        let left = found(feet.first());
        bone_row(ui, "Left foot", &mut own.left_foot, &names, &left);
        let right = found(feet.get(1));
        bone_row(ui, "Right foot", &mut own.right_foot, &names, &right);
    }
    let head = found(moves.limbs.head.as_ref());
    bone_row(ui, "Head", &mut own.head, &names, &head);
    fields::tip_line(
        ui,
        "A character's feet follow slopes and steps. Its head and hands reach when code asks, or for what they hold.",
    );
}

/// A row for each material its file gives it: what it looks like, its name, and
/// what's worn in its place.
fn worn_rows(
    ui: &mut Ui,
    is: &mut ModelIs,
    about: &About,
    materials: &[(String, String)],
    balls: &[(AssetId, Option<egui::TextureId>)],
) {
    for own in &about.materials {
        let mut key = is.materials.get(&own.name).cloned().unwrap_or_default();
        let was = key.clone();
        let top = ui.cursor().min;
        ui.horizontal(|ui| {
            ui.add_space(BALL + size::GAP);
            ui.vertical(|ui| {
                file_row_or(ui, &own.name, &mut key, materials, "From the file");
            });
        });
        let spot = Rect::from_min_size(
            top + vec2(0.0, 0.5 * (size::FIELD_H - BALL)),
            vec2(BALL, BALL),
        );
        let ball = AssetId::parse(&was).and_then(|id| balls.iter().find(|(k, _)| *k == id));
        match ball.and_then(|(_, texture)| *texture) {
            Some(texture) => {
                let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture, spot, whole, Color32::WHITE);
            }
            None => {
                let [r, g, b] = own.colour;
                let ink = Color32::from_rgb(r, g, b);
                ui.painter().circle_filled(spot.center(), 0.42 * BALL, ink);
            }
        }
        if key != was {
            is.materials.insert(own.name.clone(), key);
            is.materials.retain(|_, key| !key.is_empty());
        }
    }
    fields::tip_line(
        ui,
        "Every one in the game looks so. One of them can wear something else on its own card in the level.",
    );
}

/// How big a material's ball is in its row.
const BALL: f32 = 20.0;

#[cfg(test)]
#[path = "model_page_tests.rs"]
mod tests;
