//! Properties of what's in a 3D level: its name and what can be added, its
//! place, its shape, the sky and light, and what a camera sees. And making new
//! things in one.

use super::Editor;
use super::component_menu::{Adding, ask_for_code, named};
use super::material_page::slid;
use super::materials::bone_row;
use super::properties::{Picked, RENAME_ASKED};
use super::view3d::kind_of;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use game::in3d::{self, Camera3, In3d, Is3, Model3, Shape3, Sun3, V3};
use game::kinds::Kind;
use game::lamps3::Light3;
use game::solid3::{Body3, Collider3};
use game::world::{EntityId, Transform, World};

/// The axes, with the letter before each number.
const AXES: [(Axis, &str); 3] = [(Axis::X, "across"), (Axis::Y, "up"), (Axis::Z, "forward")];

/// `number` without what isn't needed after the point: 1.5, 2.
pub(super) fn short(number: f32) -> String {
    let rounded = (number * 100.0).round() / 100.0;
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

/// `own` after the one shown went from `before` to `after`: what changed is
/// set to the same, or, `dragged`, moved as much.
pub(super) fn carried3(own: &In3d, before: &In3d, after: &In3d, dragged: bool) -> In3d {
    let mut now = own.clone();
    let each = |own: &mut V3, before: V3, after: V3| {
        for n in 0..3 {
            if after[n] != before[n] {
                own[n] = if dragged {
                    own[n] + after[n] - before[n]
                } else {
                    after[n]
                };
            }
        }
    };
    each(&mut now.position, before.position, after.position);
    each(&mut now.turn, before.turn, after.turn);
    if after.size != before.size {
        now.size = if dragged && before.size > 0.0 {
            own.size * after.size / before.size
        } else {
            after.size
        };
    }
    if after.bone != before.bone {
        now.bone.clone_from(&after.bone);
    }
    if after.held_by != before.held_by {
        now.held_by.clone_from(&after.held_by);
    }
    match (&mut now.shape, &before.shape, &after.shape) {
        (Some(own), Some(before), Some(after)) => {
            each(&mut own.size, before.size, after.size);
            own.size = own.size.map(|v| v.clamp(in3d::SIZES[0], in3d::SIZES[1]));
            if after.is != before.is {
                own.is = after.is;
            }
            if after.rounded != before.rounded {
                own.rounded = after.rounded;
            }
            if after.colour != before.colour {
                own.colour = after.colour;
            }
            if after.no_shadow != before.no_shadow {
                own.no_shadow = after.no_shadow;
            }
            if after.material != before.material {
                own.material.clone_from(&after.material);
            }
        }
        (own @ None, None, Some(after)) => *own = Some(after.clone()),
        (own, Some(_), None) => *own = None,
        _ => {}
    }
    match (&mut now.collider, &before.collider, &after.collider) {
        (Some(own), Some(before), Some(after)) => {
            carry_collider(own, before, after);
        }
        (own @ None, None, Some(after)) => *own = Some(after.clone()),
        (own, Some(_), None) => *own = None,
        _ => {}
    }
    match (&mut now.body, &before.body, &after.body) {
        (Some(own), Some(before), Some(after)) => carry_body(own, before, after),
        (own @ None, None, Some(after)) => *own = Some(after.clone()),
        (own, Some(_), None) => *own = None,
        _ => {}
    }
    match (&mut now.character, &before.character, &after.character) {
        (Some(own), Some(before), Some(after)) => {
            super::character_card3d::carry(own, before, after);
        }
        (own @ None, None, Some(after)) => *own = Some(after.clone()),
        (own, Some(_), None) => *own = None,
        _ => {}
    }
    match (&mut now.area, &before.area, &after.area) {
        (Some(own), Some(before), Some(after)) => {
            super::area_card3d::carry(own, before, after, dragged);
        }
        (own @ None, None, Some(after)) => *own = Some(after.clone()),
        (own, Some(_), None) => *own = None,
        _ => {}
    }
    if after.line != before.line {
        now.line.clone_from(&after.line);
    }
    if after.ground != before.ground {
        now.ground.clone_from(&after.ground);
    }
    if after.trace != before.trace {
        now.trace.clone_from(&after.trace);
    }
    match (&mut now.model, &before.model, &after.model) {
        (Some(own), Some(before), Some(after)) => {
            if after.file != before.file {
                own.file.clone_from(&after.file);
            }
            if after.materials != before.materials {
                own.materials.clone_from(&after.materials);
            }
            if after.no_shadow != before.no_shadow {
                own.no_shadow = after.no_shadow;
            }
            if after.states != before.states {
                own.states.clone_from(&after.states);
            }
            if after.animation != before.animation {
                own.animation.clone_from(&after.animation);
            }
            if after.eases != before.eases {
                own.eases = after.eases;
            }
        }
        (own @ None, None, Some(after)) => *own = Some(after.clone()),
        (own, Some(_), None) => *own = None,
        _ => {}
    }
    if after.sun != before.sun {
        now.sun.clone_from(&after.sun);
    }
    match (&mut now.light, &before.light, &after.light) {
        (Some(own), Some(before), Some(after)) => {
            super::light_card3d::carry(own, before, after);
        }
        (own, was, now) if was != now => *own = *now,
        _ => {}
    }
    if after.camera != before.camera {
        now.camera.clone_from(&after.camera);
    }
    now
}

/// `own` with what changed from `before` to `after`.
fn carry_body(own: &mut Body3, before: &Body3, after: &Body3) {
    macro_rules! carry {
        ($($field:ident)+) => { $(
            if after.$field != before.$field {
                own.$field = after.$field;
            }
        )+ };
    }
    carry!(moves weight strength gravity slows spin_slows sets_off locks turn_locks fast push twist middle
        wakeful off);
}

/// `own` with what changed from `before` to `after`.
fn carry_collider(own: &mut Collider3, before: &Collider3, after: &Collider3) {
    macro_rules! carry {
        ($($field:ident)+) => { $(
            if after.$field != before.$field {
                own.$field.clone_from(&after.$field);
            }
        )+ };
    }
    carry!(material grip bounce rolls heavy along wins layers never pieces off);
}

/// The level's sun, if it has one.
fn sun_of(world: &World) -> Option<EntityId> {
    world.having(Kind::Sun3).first().copied()
}

impl Editor {
    /// The cards of what's picked in a 3D level: its name, its place and what
    /// it is. Gives the finished change's name, if one was.
    pub(super) fn cards3(
        &mut self,
        ui: &mut egui::Ui,
        ids: &[EntityId],
        adding: &mut Adding,
    ) -> Option<String> {
        ui.spacing_mut().item_spacing.y = size::CARD_GAP;
        let id = *ids.first()?;
        let first = self.world.get(id)?;
        let picked = Picked {
            name: first.name.clone(),
            ids: ids.to_vec(),
        };
        let tags = first.tags.clone();
        let before = first.in3d.as_deref().cloned().unwrap_or_default();
        let mut after = before.clone();
        self.name_row3(ui, id, &picked, &mut after, adding);
        if let Some(all) = &adding.tags {
            adding.tag_change = super::tags::chip_row(ui, &tags, all);
        }
        let (mut holding, dragged) = self.place_card3(ui, &picked, &mut after);
        holding |= self.shape_card3(ui, &picked, &mut after);
        self.block_card3(ui);
        holding |= self.model_card3(ui, &picked, &mut after);
        if !picked.many() {
            holding |= self.line_cards3(ui, &picked, &mut after);
            holding |= self.ground_card3(ui, &picked, &mut after);
        }
        holding |= self.character_card3(ui, &picked, &mut after);
        holding |= self.area_card3(ui, &picked, &mut after);
        holding |= self.solid_cards3(ui, &picked, &mut after);
        holding |= self.lamp_card3(ui, &picked, &mut after);
        if !picked.many() {
            holding |= self.sun_card3(ui, &picked, &mut after);
            holding |= self.camera_card3(ui, id, &picked, &mut after);
        }
        self.keep3(&picked.ids, &before, &after, dragged);
        if let Some(was) = before.ground.filter(|_| after.ground.is_some()) {
            self.carry_on_ground3(id, &was);
        }
        if holding { None } else { self.pending.take() }
    }

    /// Gives each of `ids` what changed in the one shown.
    fn keep3(&mut self, ids: &[EntityId], before: &In3d, after: &In3d, dragged: bool) {
        if before == after {
            return;
        }
        for id in ids {
            let Some(entity) = self.world.get_mut(*id) else {
                continue;
            };
            let own = entity.in3d.as_deref().cloned().unwrap_or_default();
            let now = carried3(&own, before, after, dragged);
            if in3d::problem(&now).is_none() {
                entity.in3d = Some(Box::new(now));
            }
        }
    }

    /// The icon, name and kind, + Component and + Code.
    fn name_row3(
        &mut self,
        ui: &mut egui::Ui,
        id: EntityId,
        picked: &Picked,
        after: &mut In3d,
        adding: &mut Adding,
    ) {
        let Some(entity) = self.world.get(id) else {
            return;
        };
        let (icon, kind) = kind_of(entity);
        let parent = entity.parent().and_then(|p| self.world.get(p));
        let quiet = match parent.filter(|_| !picked.many()) {
            Some(parent) => format!("{kind} · in {}", parent.name),
            None => kind.to_string(),
        };
        let title = if picked.many() {
            format!("{} and {} more", picked.name, picked.ids.len() - 1)
        } else {
            picked.name.clone()
        };
        let models = self.model_choices();
        let can = [
            ("Shape", after.shape.is_none()),
            ("Model", after.model.is_none() && !models.is_empty()),
            ("Ground", !picked.many() && after.ground.is_none()),
            ("Line", !picked.many() && after.line.is_none()),
            ("Area", after.area.is_none()),
            ("Collider", after.collider.is_none()),
            ("Trace", after.trace.is_none()),
            ("Joint", !picked.many() && entity.joint.is_none()),
            ("Body", after.body.is_none() && after.character.is_none()),
            (
                "Character",
                after.character.is_none() && after.body.is_none(),
            ),
            (
                "Sun and sky",
                !picked.many() && after.sun.is_none() && sun_of(&self.world).is_none(),
            ),
            ("Light", after.light.is_none()),
            ("Camera", !picked.many() && after.camera.is_none()),
            ("Breaks", !picked.many() && entity.breaks.is_none()),
            ("Sound", !picked.many() && entity.sound.is_none()),
        ];
        ui.horizontal(|ui| {
            if named(ui, icon, &title).double_clicked() && !picked.many() {
                ui.data_mut(|d| d.insert_temp(egui::Id::new(RENAME_ASKED), id));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ask_for_code(ui, adding);
                let button = widgets::plain(ui, "+ Component");
                #[cfg(test)]
                crate::ui::test_window::note(&button, "+ Component");
                egui::Popup::menu(&button).show(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_width(size::FILE_MENU_W);
                    for (name, can) in can {
                        let row = ui
                            .add_enabled_ui(can, |ui| widgets::menu_row(ui, name, ""))
                            .inner;
                        #[cfg(test)]
                        crate::ui::test_window::note(&row, &format!("+ Component › {name}"));
                        if !row.clicked() {
                            continue;
                        }
                        ui.close();
                        match name {
                            "Shape" => after.shape = Some(Shape3::default()),
                            "Model" => {
                                after.model = models.first().map(|(file, _)| Model3 {
                                    file: file.clone(),
                                    ..Model3::default()
                                });
                            }
                            "Ground" => {
                                after.ground = Some(Box::default());
                                after.collider.get_or_insert_default();
                            }
                            "Line" => {
                                let ends = [[0.0; 3], [0.0, 0.0, 6.0]];
                                after.line = Some(Box::new(game::lines3::Line3::through(&ends)));
                                after.collider.get_or_insert_default();
                            }
                            "Area" => after.area = Some(Box::default()),
                            "Trace" => after.trace = Some(Box::default()),
                            "Collider" => after.collider = Some(Collider3::default()),
                            "Body" => {
                                after.body = Some(Body3::default());
                                after.collider.get_or_insert_default();
                            }
                            "Character" => after.character = Some(Box::default()),
                            "Sun and sky" => after.sun = Some(Sun3::default()),
                            "Light" => after.light = Some(Light3::default()),
                            "Camera" => after.camera = Some(Camera3::default()),
                            "Joint" => {
                                adding.joint = true;
                                continue;
                            }
                            "Breaks" => {
                                adding.breaks = true;
                                continue;
                            }
                            _ => {
                                adding.sound = true;
                                continue;
                            }
                        }
                        self.pending.step = Some(picked.change("parts"));
                    }
                });
                widgets::shortened(ui, &quiet, text::row(), colour::TEXT_META);
            });
        });
    }

    /// Where it stands, how it's turned and how big it is. Whether a field's
    /// held, and whether it's dragged.
    fn place_card3(&mut self, ui: &mut egui::Ui, picked: &Picked, now: &mut In3d) -> (bool, bool) {
        let all: Vec<&In3d> = picked
            .ids
            .iter()
            .filter_map(|id| self.world.in3d(*id))
            .collect();
        let differ = |value: &dyn Fn(&In3d) -> f32| {
            let one = all.first().map(|is| value(is));
            all.iter().any(|is| Some(value(is)) != one)
        };
        let mixed = [
            [0, 1, 2].map(|n| differ(&|is| is.position[n])),
            [0, 1, 2].map(|n| differ(&|is| is.turn[n])),
            [differ(&|is| is.size); 3],
        ];
        let measures = self
            .world
            .box3(picked.ids[0])
            .filter(|_| !picked.many())
            .map(|[low, high]| {
                let [w, h, d] = [0, 1, 2].map(|n| short(high[n] - low[n]));
                format!("{w} × {h} × {d} m")
            });
        // The bones it can be fastened to: those of the model it's right under.
        let one = (!picked.many()).then_some(picked.ids[0]);
        let model = one.and_then(|id| self.world.get(id)?.parent());
        let moves = model.and_then(|model| self.world.moves3(model));
        let bones = moves.iter().flat_map(|moves| &moves.skeleton.bones);
        let bones: Vec<String> = bones.map(|bone| bone.name.clone()).collect();
        let hands = one.map_or(Vec::new(), |id| self.world.hands_for3(id));
        let was_on = now.bone.clone();
        // Where it is, under its model with no bone between.
        let there = one.zip(model).and_then(|(id, model)| {
            let place = self.world.place3(id)?;
            Some(self.world.place3(model)?.inside(&place))
        });
        let pending = &mut self.pending;
        let (mut holding, mut dragged) = (false, false);
        fields::card(ui, "Place", |ui| {
            if !bones.is_empty() || !now.bone.is_empty() {
                bone_row(ui, "On the bone", &mut now.bone, &bones, "None");
                if now.bone != was_on {
                    if was_on.is_empty() {
                        // At the bone, and straight on the model.
                        (now.position, now.turn) = ([0.0; 3], [0.0; 3]);
                    } else if now.bone.is_empty()
                        && let Some(there) = &there
                    {
                        now.put(there);
                    }
                    pending.step = Some(picked.change("bone"));
                }
                if !now.bone.is_empty() {
                    fields::tip_line(ui, "It goes where the bone goes, and is in nobody's way.");
                }
            }
            if !hands.is_empty() || !now.held_by.is_empty() {
                let was = now.held_by.clone();
                bone_row(ui, "Held by", &mut now.held_by, &hands, "None");
                if now.held_by != was {
                    pending.step = Some(picked.change("held by"));
                }
                if !now.held_by.is_empty() {
                    fields::tip_line(ui, "That hand reaches for here, turned as this is.");
                }
            }
            for (row, name, what) in [(0, "Position", "position"), (1, "Turned", "turn")] {
                fields::row(ui, name, |ui| {
                    let width = fields::share_of(ui, 3);
                    let value = if row == 0 {
                        &mut now.position
                    } else {
                        &mut now.turn
                    };
                    for (n, (axis, way)) in AXES.into_iter().enumerate() {
                        let number = Number {
                            speed: if row == 0 { 0.05 } else { 1.0 },
                            unit: if row == 0 { "" } else { "°" },
                            decimals: if row == 0 { 2 } else { 1 },
                            ..Number::default()
                        }
                        .on(axis)
                        .mixed(mixed[row][n]);
                        let label = format!("{name} {way}");
                        let r = fields::number_box(ui, &label, &mut value[n], &number, width);
                        dragged |= r.dragged();
                        holding |= pending.note(&r, || picked.change(what));
                    }
                });
            }
            fields::row(ui, "Size", |ui| {
                let number = Number {
                    speed: 0.01,
                    range: 0.01..=1000.0,
                    ..Number::default()
                }
                .mixed(mixed[2][0]);
                let width = fields::share_of(ui, 3);
                let r = fields::number_box(ui, "Size", &mut now.size, &number, width);
                dragged |= r.dragged();
                holding |= pending.note(&r, || picked.change("size"));
                if let Some(measures) = &measures {
                    widgets::shortened(ui, measures, text::small(), colour::TEXT_META);
                }
            });
        });
        (holding, dragged)
    }

    /// What shape it is. Whether a field's held.
    fn shape_card3(&mut self, ui: &mut egui::Ui, picked: &Picked, now: &mut In3d) -> bool {
        let all: Vec<&Shape3> = picked
            .ids
            .iter()
            .filter_map(|id| self.world.in3d(*id)?.shape.as_ref())
            .collect();
        let differ = [0, 1, 2].map(|n| {
            all.first()
                .is_some_and(|f| all.iter().any(|s| s.size[n] != f.size[n]))
        });
        let mixed_edges = all.windows(2).any(|w| w[0].rounded != w[1].rounded);
        let mixed_colour = all.windows(2).any(|w| w[0].colour != w[1].colour);
        let materials = self.material_file_choices();
        let pending = &mut self.pending;
        let Some(shape) = &mut now.shape else {
            return false;
        };
        let mut holding = false;
        let remove = std::cell::Cell::new(false);
        fields::card_folding(
            ui,
            "Shape",
            |ui| {
                if widgets::menu_row(ui, "Remove the shape", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                if shape.is == Is3::Block {
                    fields::tip_line(ui, "A block, cut to its shape in the view.");
                } else {
                    fields::row(ui, "Shape", |ui| {
                        let mut at = Is3::ALL.iter().position(|is| *is == shape.is).unwrap_or(0);
                        let names = Is3::ALL.map(Is3::name);
                        if fields::dropdown(ui, "Shape", &mut at, &names, f32::INFINITY) {
                            shape.is = Is3::ALL[at];
                            pending.step = Some(picked.change("shape"));
                        }
                    });
                }
                fields::row(ui, "Measures", |ui| {
                    let width = fields::share_of(ui, 3);
                    let ways = [(Axis::W, "Wide"), (Axis::H, "High"), (Axis::D, "Deep")];
                    for (n, (axis, name)) in ways.into_iter().enumerate() {
                        let number = Number {
                            range: f64::from(in3d::SIZES[0])..=f64::from(in3d::SIZES[1]),
                            ..Number::default()
                        }
                        .on(axis)
                        .mixed(differ[n]);
                        let r = fields::number_box(ui, name, &mut shape.size[n], &number, width);
                        holding |= pending.note(&r, || picked.change("measures"));
                    }
                });
                if shape.is.has_edges() {
                    fields::row(ui, "Rounded", |ui| {
                        let [w, h, d] = shape.size;
                        let number = Number {
                            range: 0.0..=f64::from(0.5 * w.min(h).min(d)),
                            speed: 0.01,
                            ..Number::default()
                        }
                        .unit(" m")
                        .mixed(mixed_edges);
                        let mut rounded = shape.edges();
                        let shown = &mut rounded;
                        let r = fields::number_box(ui, "Rounded", shown, &number, f32::INFINITY);
                        if r.changed() {
                            shape.rounded = rounded;
                        }
                        holding |= pending.note(&r, || picked.change("edges"));
                    });
                }
                if shape.is == Is3::Drawn {
                    widgets::sentence(
                        ui,
                        "With Size, drag its corners, or a dot between two for a new one. A double click takes one away.",
                    );
                }
                let mut wears = shape.material.clone();
                super::materials::file_row(ui, "Material", &mut wears, &materials);
                if shape.material != wears {
                    shape.wear(&wears);
                    pending.step = Some(picked.change("material"));
                }
                fields::row(ui, "Colour", |ui| {
                    holding |= colour_field(
                        ui,
                        "Shape's colour",
                        &mut shape.colour,
                        mixed_colour,
                        || {
                            pending.step = Some(picked.change("colour"));
                        },
                    );
                });
                fields::row(ui, "Shadow", |ui| {
                    let mut throws = !shape.no_shadow;
                    let r =
                        fields::checkbox_words(ui, "Throws a shadow", "Throws one", &mut throws);
                    shape.no_shadow = !throws;
                    pending.note(&r, || picked.change("shadow"));
                });
            },
        );
        if remove.get() {
            now.shape = None;
            pending.step = Some(format!("Take {}'s shape", picked.name));
        }
        holding
    }

    /// The model it shows: which, what it starts in, and what this one wears.
    /// Whether a field's held.
    fn model_card3(&mut self, ui: &mut egui::Ui, picked: &Picked, now: &mut In3d) -> bool {
        if now.model.is_none() {
            return false;
        }
        let choices = self.model_choices();
        let worn = self.material_file_choices();
        let pages = self.states_choices();
        let mut opens = false;
        let mixed = {
            let mut all = picked.ids.iter().map(|id| self.world.in3d(*id));
            !all.all(|is| is.map(|is| &is.model) == Some(&now.model))
        };
        let (pending, models) = (&mut self.pending, &self.models);
        let Some(model) = &mut now.model else {
            return false;
        };
        let mut holding = false;
        let remove = std::cell::Cell::new(false);
        fields::card_folding(
            ui,
            "Model",
            |ui| {
                if widgets::menu_row(ui, "Remove the model", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                fields::row(ui, "File", |ui| {
                    let known = choices.iter().position(|(id, _)| *id == model.file);
                    let mut at = known.unwrap_or(choices.len());
                    let mut names: Vec<&str> = choices.iter().map(|(_, n)| n.as_str()).collect();
                    if known.is_none() {
                        names.push("Missing");
                    }
                    if fields::dropdown(ui, "Model's file", &mut at, &names, f32::INFINITY)
                        && let Some((id, _)) = choices.get(at)
                    {
                        model.file.clone_from(id);
                        pending.step = Some(picked.change("model"));
                    }
                });
                if !mixed {
                    for line in about_model(models, &model.file) {
                        widgets::sentence(ui, &line);
                    }
                    opens = widgets::plain(ui, "Open its page").clicked();
                }
                fields::row(ui, "Shadow", |ui| {
                    let mut throws = !model.no_shadow;
                    let label = "Model throws a shadow";
                    let r = fields::checkbox_words(ui, label, "Throws one", &mut throws);
                    model.no_shadow = !throws;
                    pending.note(&r, || picked.change("shadow"));
                });
                let about = models.about(&model.file);
                let known = crate::library::AssetId::parse(&model.file);
                let known = known.and_then(|id| models.known3(id));
                let all: Vec<(String, String)> = known
                    .iter()
                    .flat_map(|known| known.all_names())
                    .map(|name| (name.to_string(), name.to_string()))
                    .collect();
                if !all.is_empty() {
                    let was = model.states.clone();
                    let by = &mut model.states;
                    super::materials::file_row_or(ui, "Moved by", by, &pages, "Code");
                    if model.states != was {
                        pending.step = Some(picked.change("page of states"));
                    }
                }
                if !all.is_empty() && model.states.is_empty() {
                    let was = model.animation.clone();
                    let plays = &mut model.animation;
                    super::materials::file_row_or(ui, "Starts in", plays, &all, "Nothing");
                    if model.animation != was {
                        pending.step = Some(picked.change("animation"));
                    }
                    fields::row(ui, "Eases over", |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(game::moves3::MOST_EASE),
                            speed: 0.01,
                            ..Number::default()
                        }
                        .unit(" s");
                        let eases = &mut model.eases;
                        let r = fields::number_box(ui, "Eases over", eases, &number, f32::INFINITY);
                        holding |= pending.note(&r, || picked.change("easing"));
                    });
                    let tip = "How long it takes from one animation to the next.";
                    fields::tip_line(ui, tip);
                }
                if let Some(about) = about.filter(|_| !mixed) {
                    fields::group_heading(ui, "This one wears");
                    for own in &about.materials {
                        let mut key = model.materials.get(&own.name).cloned().unwrap_or_default();
                        let was = key.clone();
                        let none = "As its page says";
                        super::materials::file_row_or(ui, &own.name, &mut key, &worn, none);
                        if key != was {
                            model.materials.insert(own.name.clone(), key);
                            model.materials.retain(|_, key| !key.is_empty());
                            pending.step = Some(picked.change("material"));
                        }
                    }
                }
            },
        );
        if remove.get() {
            now.model = None;
            pending.step = Some(format!("Take {}'s model", picked.name));
        }
        let file = now.model.as_ref().filter(|_| opens).map(|m| m.file.clone());
        let path = file.and_then(|file| {
            let id = crate::library::AssetId::parse(&file)?;
            Some(self.library.as_ref()?.get(&id)?.path.clone())
        });
        if let Some(path) = path {
            self.open_model(&path);
        }
        holding
    }

    /// The sun and the sky. Whether a field's held.
    fn sun_card3(&mut self, ui: &mut egui::Ui, picked: &Picked, now: &mut In3d) -> bool {
        let pending = &mut self.pending;
        let Some(sun) = &mut now.sun else {
            return false;
        };
        let turn = &mut now.turn;
        let mut holding = false;
        let remove = std::cell::Cell::new(false);
        let step = || picked.change("light");
        fields::card_folding(
            ui,
            "Sky and light",
            |ui| {
                if widgets::menu_row(ui, "Remove the sun and sky", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                fields::row(ui, "Time of day", |ui| {
                    let hour = in3d::hour_of(*turn);
                    let mut shown = hour.unwrap_or(12.0);
                    let number = Number {
                        range: 6.0..=18.0,
                        speed: 0.02,
                        ..Number::default()
                    }
                    .unit(" h")
                    .mixed(hour.is_none());
                    let r =
                        fields::number_box(ui, "Time of day", &mut shown, &number, f32::INFINITY);
                    if r.changed() {
                        *turn = in3d::sun_at(shown);
                    }
                    holding |= pending.note(&r, || picked.change("time of day"));
                });
                for (label, name, colour) in [
                    ("Sun", "Sun's colour", &mut sun.colour),
                    ("Sky", "Sky's colour", &mut sun.sky),
                    ("Horizon", "Horizon's colour", &mut sun.foot),
                ] {
                    fields::row(ui, label, |ui| {
                        holding |= colour_field(ui, name, colour, false, || {
                            pending.step = Some(step());
                        });
                    });
                }
                fields::row(ui, "Brightness", |ui| {
                    let number = Number {
                        range: 0.0..=20.0,
                        speed: 0.01,
                        ..Number::default()
                    };
                    let r = fields::number_box(
                        ui,
                        "Brightness",
                        &mut sun.bright,
                        &number,
                        f32::INFINITY,
                    );
                    holding |= pending.note(&r, step);
                });
                fields::row(ui, "Fog", |ui| {
                    let mut on = sun.fog.is_some();
                    let r = fields::checkbox_words(ui, "Fog", "From", &mut on);
                    pending.note(&r, step);
                    if on != sun.fog.is_some() {
                        sun.fog = on.then_some(FOG_FROM);
                    }
                    let mut from = sun.fog.unwrap_or(FOG_FROM);
                    ui.add_enabled_ui(on, |ui| {
                        let number = Number {
                            range: 0.0..=f64::from(in3d::FARTHEST),
                            speed: 0.5,
                            decimals: 0,
                            ..Number::default()
                        }
                        .unit(" m");
                        let r =
                            fields::number_box(ui, "Fog from", &mut from, &number, f32::INFINITY);
                        if r.changed() {
                            sun.fog = Some(from);
                        }
                        holding |= pending.note(&r, step);
                    });
                });
                let r = slid(ui, "Corners", &mut sun.corners, 1.0);
                holding |= pending.note(&r, step);
                fields::tip_line(ui, "How dark it gets where things meet.");
            },
        );
        if remove.get() {
            now.sun = None;
            pending.step = Some(format!("Take {}'s sun and sky", picked.name));
        }
        holding
    }

    /// What a camera sees. Whether a field's held.
    fn camera_card3(
        &mut self,
        ui: &mut egui::Ui,
        id: EntityId,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let parent = self.world.get(id).and_then(|e| e.parent());
        let parent = parent.and_then(|p| self.world.get(p));
        let inside = parent.map(|p| p.name.clone());
        let seen = self.world.camera3() == Some(id);
        let actions = &self.actions;
        let pending = &mut self.pending;
        let Some(camera) = &mut now.camera else {
            return false;
        };
        let mut holding = false;
        let was_seen = seen;
        let mut seen = seen;
        let (mut remove, mut here, mut through) = (false, false, false);
        fields::card_folding(
            ui,
            "Camera",
            |ui| {
                if widgets::menu_row(ui, "Remove the camera", "").clicked() {
                    remove = true;
                    ui.close();
                }
            },
            |ui| {
                fields::row(ui, "Sees", |ui| {
                    let number = Number {
                        range: 1.0..=170.0,
                        speed: 0.5,
                        decimals: 0,
                        ..Number::default()
                    }
                    .unit("° from top to bottom");
                    let r = fields::number_box(
                        ui,
                        "Camera's angle",
                        &mut camera.angle,
                        &number,
                        f32::INFINITY,
                    );
                    holding |= pending.note(&r, || picked.change("angle"));
                });
                let r = fields::checkbox_row(ui, "The game's seen through it", &mut seen);
                let r = r.on_hover_text("On, every other camera's off");
                pending.note(&r, || picked.change("camera"));
                ui.horizontal(|ui| {
                    here = widgets::plain(ui, "Put it where I look from").clicked();
                    through = widgets::plain(ui, "Look from it").clicked();
                });
                let mut rows = super::solid_cards3d::Rows::new(pending, picked);
                super::character_card3d::round_rows(
                    ui,
                    &mut rows,
                    actions,
                    camera,
                    inside.as_deref(),
                );
                holding |= rows.holding();
            },
        );
        if seen != was_seen {
            self.world.see_through3(id, seen);
            if let Some(camera) = &mut now.camera {
                camera.off = !seen;
            }
        }
        if remove {
            now.camera = None;
            pending.step = Some(format!("Take {}'s camera", picked.name));
        }
        if here {
            let look = &self.look3;
            let place = in3d::Place3 {
                at: look.at,
                turn: in3d::Turn3::from_degrees([-look.up, look.right, 0.0]),
                size: now.size,
            };
            let parent = self.world.get(id).and_then(|e| e.parent());
            let own = match parent.and_then(|p| self.world.place3(p)) {
                Some(parent) => parent.inside(&place),
                None => place,
            };
            now.put(&in3d::Place3 {
                size: now.size,
                ..own
            });
            self.pending.step = Some(format!("Move {}", picked.name));
        }
        if through && let Some(place) = self.world.place3(id) {
            self.look3.look_as(&place);
        }
        holding
    }

    /// With nothing picked, the level's sky and light.
    pub(super) fn sky_card3(&mut self, ui: &mut egui::Ui) {
        let Some(id) = sun_of(&self.world) else {
            if !self.entity_file {
                fields::card(ui, "Sky and light", |ui| {
                    widgets::sentence(ui, "This level has no sun: Create › Sun gives it one.");
                });
            }
            return;
        };
        let Some(entity) = self.world.get(id) else {
            return;
        };
        let picked = Picked {
            name: entity.name.clone(),
            ids: vec![id],
        };
        let before = entity.in3d.as_deref().cloned().unwrap_or_default();
        let mut after = before.clone();
        let holding = self.sun_card3(ui, &picked, &mut after);
        self.keep3(&picked.ids, &before, &after, false);
        if !holding && let Some(step) = self.pending.take() {
            self.commit(&step);
            self.message = Some(step);
        }
    }

    /// Adds an entity in 3D, called `name`, in the middle of the view: picked,
    /// its row waiting for a name; one undo step.
    pub(super) fn add3(&mut self, name: &str, step: &str, is: In3d) {
        let name = super::commands::free_name(&self.world, name);
        let id = self.world.spawn(&name, Transform::at([0.0; 2]));
        if let Some(entity) = self.world.get_mut(id) {
            entity.in3d = Some(Box::new(is));
        }
        self.put_under_the_top(id);
        self.commit(step);
        self.selection.only(id);
        self.level.rename(id, &name);
    }

    /// Adds the shape `is`, standing where the view looks.
    pub(super) fn add_shape3(&mut self, is: Is3) {
        let shape = Shape3 {
            is,
            ..Shape3::default()
        };
        let made = In3d {
            shape: Some(shape),
            collider: Some(Collider3::default()),
            ..In3d::at(self.new_place3())
        };
        self.add3(is.name(), "Add a shape", made);
    }

    /// Puts the model `dragged` in the level as a new entity, its lowest corner
    /// at `place`, picked: one undo step.
    pub(super) fn place_model(&mut self, dragged: &super::library_panel::Dragged, place: V3) {
        let Some(id) = &dragged.id else {
            return;
        };
        if !self.in_3d() {
            self.message = Some(format!(
                "{} is a 3D model: it's for a project in 3D, which File › New project makes",
                dragged.name
            ));
            return;
        }
        let file = id.as_str().to_string();
        let low = self.models.lowest(&file).unwrap_or(0.0);
        let made = In3d {
            model: Some(Model3 {
                file,
                ..Model3::default()
            }),
            ..In3d::at([place[0], place[1] - low, place[2]])
        };
        let name = super::commands::free_name(&self.world, &dragged.name);
        let id = self.world.spawn(&name, Transform::at([0.0; 2]));
        if let Some(entity) = self.world.get_mut(id) {
            entity.in3d = Some(Box::new(made));
        }
        self.put_under_the_top(id);
        let step = format!("Place {name}");
        self.commit(&step);
        self.selection.only(id);
        self.message = Some(step);
    }

    /// Has the shape of `onto` wear the material `dragged` onto it.
    pub(super) fn drop_material(
        &mut self,
        dragged: &super::library_panel::Dragged,
        onto: Option<EntityId>,
    ) {
        let shape = onto
            .and_then(|id| self.world.get_mut(id))
            .and_then(|e| Some((e.name.clone(), e.in3d.as_mut()?.shape.as_mut()?)));
        let Some((id, (name, shape))) = dragged.id.as_ref().zip(shape) else {
            self.message = Some(format!(
                "Let {} go on a shape, for that to wear it",
                dragged.name
            ));
            return;
        };
        shape.wear_all(id.as_str());
        let step = format!("Make {name} of {}", dragged.name);
        self.commit(&step);
        self.message = Some(step);
    }

    /// Adds the sun and sky, or picks the one there is.
    pub(super) fn add_sun3(&mut self) {
        if let Some(id) = sun_of(&self.world) {
            self.selection.only(id);
            self.message = Some("The level has its sun already: it's picked now".to_string());
            return;
        }
        let [x, y, z] = self.new_place3();
        let made = In3d {
            turn: in3d::SUN_TURN,
            sun: Some(Sun3::default()),
            ..In3d::at([x, y + 5.0, z])
        };
        self.add3("Sun", "Add a sun", made);
    }

    /// Adds a lamp where the view looks, or a spotlight shining down there.
    pub(super) fn add_light3(&mut self, is_spot: bool) {
        let [x, y, z] = self.new_place3();
        let (name, high, turn, cone) = match is_spot {
            true => ("Spotlight", 4.0, [90.0, 0.0, 0.0], Some(50.0)),
            false => ("Lamp", 2.0, [0.0; 3], None),
        };
        let light = Light3 {
            cone,
            ..Light3::default()
        };
        let made = In3d {
            turn,
            light: Some(light),
            ..In3d::at([x, y + high, z])
        };
        self.add3(name, &format!("Add a {}", name.to_lowercase()), made);
    }

    /// Adds a camera seeing what the view sees.
    pub(super) fn add_camera3(&mut self) {
        let made = In3d {
            turn: [-self.look3.up, self.look3.right, 0.0],
            camera: Some(Camera3::default()),
            ..In3d::at(self.look3.at)
        };
        self.add3("Camera", "Add a camera", made);
        self.message = Some("Added a camera that sees what you see now".to_string());
    }
}

/// What's said of the model `file` on its card.
fn about_model(models: &super::model_files::ModelFiles, file: &str) -> Vec<String> {
    if let Some(why) = models.wrong(file) {
        return vec![format!("It can't be read. {why}")];
    }
    models.about(file).map(about_lines).unwrap_or_default()
}

/// What's said of a model that was read.
pub(super) fn about_lines(about: &super::model_files::About) -> Vec<String> {
    let [w, h, d] = about.measures.map(short);
    let count = |n: usize, one: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{} {one}s", thousands(n)),
    };
    let mut said = vec![format!(
        "{w} × {h} × {d} m. {}, {}.",
        count(about.triangles, "triangle"),
        count(about.materials.len(), "material"),
    )];
    if !about.missing.is_empty() {
        said.push(format!("Missing: {}", about.missing.join(" ")));
    }
    if !about.left_out.is_empty() {
        said.push(format!("Not shown: {}", about.left_out.join(" ")));
    }
    said
}

/// `n` with its thousands apart: 12,400.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut said = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            said.push(',');
        }
        said.push(digit);
    }
    said
}

/// How far off fog begins when it's turned on, in units.
const FOG_FROM: f32 = 40.0;

/// A colour's box; `changed` hears a change. Whether it's held.
pub(super) fn colour_field(
    ui: &mut egui::Ui,
    name: &str,
    colour: &mut [f32; 3],
    mixed: bool,
    changed: impl FnOnce(),
) -> bool {
    let [r, g, b] = *colour;
    let mut rgba = [r, g, b, 1.0];
    let (is, held) = fields::colour_box(ui, name, &mut rgba, mixed);
    if is {
        *colour = [rgba[0], rgba[1], rgba[2]];
        changed();
    }
    held
}

#[cfg(test)]
#[path = "cards3d_tests.rs"]
mod tests;
