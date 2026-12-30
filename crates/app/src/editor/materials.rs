//! Materials in the editor: the project's list in File › Project settings ›
//! Materials, each opened to change how it grips, bounces, weighs and sounds;
//! the row a material is chosen in, on the Collider card and a sheet's
//! Collision tab; and Problems for one that's gone.

use super::Editor;
use super::problems::{Cause, Problem, Weight};
use crate::ui::fields::{self, Number, Renamed};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align, Align2, Layout, Rect, Sense, Ui, vec2};
use game::colliders::{FASTEST_ALONG, HEAVIEST_UNIT, MOST_GRIP};
use game::materials::{MOST_MATERIALS, Material};
use game::world::{EntityId, World};

/// Project settings › Materials' own state: the material being renamed, as
/// typed, and the one open.
#[derive(Debug, Default)]
pub(crate) struct MaterialsPage {
    renaming: Option<(String, String, bool)>,
    open: Option<String>,
    /// Changed since it was last kept in the project's file.
    changed: bool,
}

/// What's chosen when a collider or tile has no material of the project's.
pub(super) const NO_MATERIAL: &str = "Its own";

/// A row to choose one of `names` in: `material` empty for none, called
/// `none`. Whether another was chosen.
pub(super) fn material_row(
    ui: &mut Ui,
    material: &mut String,
    names: &[String],
    none: &str,
) -> bool {
    let missing = (!material.is_empty() && !names.contains(material))
        .then(|| format!("{material} (missing)"));
    let mut rows: Vec<&str> = vec![none];
    rows.extend(names.iter().map(String::as_str));
    let at = match &missing {
        Some(words) => {
            rows.push(words);
            rows.len() - 1
        }
        None => rows
            .iter()
            .skip(1)
            .position(|n| n == material)
            .map_or(0, |n| n + 1),
    };
    let mut chosen = at;
    let changed = fields::row(ui, "Material", |ui| {
        fields::dropdown(ui, "Material", &mut chosen, &rows, f32::INFINITY)
    });
    if !changed || chosen == at {
        return false;
    }
    *material = match chosen {
        0 => String::new(),
        n => names.get(n - 1).cloned().unwrap_or_default(),
    };
    true
}

/// A row to choose what something in 3D is made of in, of `choices`, each what's
/// kept and its name: `material` empty for none, called `none`. Whether another
/// was chosen.
pub(super) fn made_of_row(
    ui: &mut Ui,
    material: &mut String,
    choices: &[(String, String)],
    none: &str,
) -> bool {
    let missing = match game::material_files::is_key(material) {
        true => "A missing file".to_string(),
        false => format!("{material} (missing)"),
    };
    let mut rows: Vec<&str> = vec![none];
    rows.extend(choices.iter().map(|(_, name)| name.as_str()));
    // An older one's kept by its name.
    let place = (choices.iter()).position(|(kept, name)| kept == material || name == material);
    let at = match place {
        Some(n) => n + 1,
        None if material.is_empty() => 0,
        None => {
            rows.push(&missing);
            rows.len() - 1
        }
    };
    let mut chosen = at;
    fields::row(ui, "Material", |ui| {
        fields::dropdown(ui, "Material", &mut chosen, &rows, f32::INFINITY)
    });
    if chosen == at {
        return false;
    }
    let kept = chosen.checked_sub(1).and_then(|n| choices.get(n));
    *material = kept.map_or(String::new(), |(kept, _)| kept.clone());
    true
}

/// Why `was` (empty for a new one) can't be called `name` among
/// `materials`, if it can't.
fn name_trouble(materials: &[Material], was: &str, name: &str) -> Option<String> {
    if name == was && !name.is_empty() {
        None
    } else if name.is_empty() {
        Some("A material needs a name, like Wood".to_string())
    } else if materials.iter().any(|m| m.name == name) {
        Some(format!("There's a material called {name} already"))
    } else if !game::bridge::usable_action(name) {
        Some(format!(
            "A material can't be called {name}: use letters, digits and _, starting with a letter, and not one of Cas's own words"
        ))
    } else {
        None
    }
}

/// `stem`, or `stem2` and on: the first no material has.
fn free_name(materials: &[Material], stem: &str) -> String {
    game::names::free(game::names::stem(stem), |name| {
        materials.iter().any(|m| m.name == name)
    })
}

fn made_of(entity: &game::world::Entity) -> &str {
    let surface = entity.collider.as_ref().and_then(|c| c.surface.as_deref());
    surface.map_or("", |s| s.material.as_str())
}

/// The one material an entity's area moves things made of, if it has one.
fn moves(entity: &game::world::Entity) -> Option<&str> {
    let area = entity.zone.as_ref()?.area.as_deref()?;
    Some(area.material.as_str()).filter(|m| !m.is_empty())
}

/// All of `is` that says what it's made of: its shape, its collider and the
/// earths of its ground.
fn made_of3(is: &mut game::in3d::In3d) -> impl Iterator<Item = &mut String> {
    let shape = is.shape.as_mut().map(|s| &mut s.material);
    let collider = is.collider.as_mut().map(|c| &mut c.material);
    let earths = is.ground.iter_mut().flat_map(|g| &mut g.earths);
    let earths = earths.map(|earth| &mut earth.material);
    let along = is.line.iter_mut().flat_map(|line| &mut line.along);
    let along = along.map(|own| &mut own.material);
    shape.into_iter().chain(collider).chain(earths).chain(along)
}

/// Gives everything in `world` made of `was` the material `now` instead, or
/// none. Whether anything was.
fn remake(world: &mut World, was: &str, now: &str) -> bool {
    let is_of3 = |e: &game::world::Entity| {
        let Some(is) = e.in3d.as_deref() else {
            return false;
        };
        let earths = is.ground.iter().flat_map(|g| &g.earths);
        let mut along = is.line.iter().flat_map(|line| &line.along);
        along.any(|own| own.material == was)
            || is.shape.as_ref().is_some_and(|s| s.material == was)
            || is.collider.as_ref().is_some_and(|c| c.material == was)
            || earths.into_iter().any(|earth| earth.material == was)
    };
    let ids: Vec<EntityId> = world
        .iter()
        .filter(|(_, e)| made_of(e) == was || moves(e) == Some(was) || is_of3(e))
        .map(|(id, _)| id)
        .collect();
    for id in &ids {
        let Some(entity) = world.get_mut(*id) else {
            continue;
        };
        let area = entity.zone.as_mut().and_then(|z| z.area.as_deref_mut());
        let area = area.map(|area| &mut area.material);
        let collider = entity.collider.as_mut().and_then(|c| c.surface.as_mut());
        let collider = collider.map(|surface| &mut surface.material);
        let solid = entity.in3d.as_deref_mut().into_iter().flat_map(made_of3);
        let all = area.into_iter().chain(collider).chain(solid);
        for material in all.filter(|material| *material == was) {
            *material = now.to_string();
        }
    }
    !ids.is_empty()
}

/// The colliders and tiles in `world` made of a material the project's
/// `materials` don't have.
pub(super) fn material_problems(world: &World, materials: &[Material]) -> Vec<Problem> {
    let gone = |name: &str| !name.is_empty() && !materials.iter().any(|m| m.name == name);
    let mut found = Vec::new();
    for (id, entity) in world.iter() {
        let own = made_of(entity);
        let tiles = entity.tiles.iter().flat_map(|map| map.tiles.iter());
        let tile = tiles
            .map(|t| t.material.as_str())
            .find(|name| gone(name))
            .map(|name| (name, "has a tile", "on its sheet's Collision tab"));
        let collider = gone(own).then_some((own, "is", "on its Collider card"));
        if let Some(name) = moves(entity).filter(|m| gone(m)) {
            found.push(Problem {
                weight: Weight::Warning,
                words: format!(
                    "{} moves only what's made of {name}, a material the project doesn't have, so it moves nothing: choose another on its Area card.",
                    entity.name
                ),
                place: entity.name.clone(),
                cause: Cause::Entity(id),
            });
        }
        let Some((name, is, place)) = collider.or(tile) else {
            continue;
        };
        found.push(Problem {
            weight: Weight::Warning,
            words: format!(
                "{} {is} made of {name}, a material the project doesn't have, so it's as made: choose another {place}, or add {name} in File › Project settings › Materials.",
                entity.name
            ),
            place: entity.name.clone(),
            cause: Cause::Entity(id),
        });
    }
    found
}

/// What in a 3D level is made of a material that's gone: of `choices`, each
/// what's kept and its name.
pub(super) fn made_of_problems(world: &World, choices: &[(String, String)]) -> Vec<Problem> {
    let gone = |material: &str| {
        !material.is_empty() && !choices.iter().any(|(k, n)| k == material || n == material)
    };
    let mut found = Vec::new();
    for (id, entity) in world.iter() {
        let Some(is) = entity.in3d.as_deref() else {
            continue;
        };
        let shape = is.shape.as_ref().map(|s| (s.material.as_str(), "Shape"));
        let collider = (is.collider.as_ref()).map(|c| (c.material.as_str(), "Collider"));
        let earths = is.ground.iter().flat_map(|g| &g.earths);
        let earths = earths.map(|e| (e.material.as_str(), "Ground"));
        let along = is.line.iter().flat_map(|line| &line.along);
        let along = along.map(|own| (own.material.as_str(), "Along the line"));
        let mut all = shape.into_iter().chain(collider).chain(earths).chain(along);
        let Some((material, card)) = all.find(|(m, _)| gone(m)) else {
            continue;
        };
        let what = if game::material_files::is_key(material) {
            "a material whose file is gone".to_string()
        } else {
            format!("{material}, a material the project doesn't have")
        };
        found.push(Problem {
            weight: Weight::Warning,
            words: format!(
                "{} is made of {what}: choose another on its {card} card.",
                entity.name
            ),
            place: entity.name.clone(),
            cause: Cause::Entity(id),
        });
    }
    found
}

/// What in a 3D level is fastened to a bone that isn't there.
pub(super) fn bone_problems(world: &World) -> Vec<Problem> {
    let fastened = world.having(game::kinds::Kind::OnBone3).into_iter();
    fastened
        .filter_map(|id| {
            let bone = &world.in3d(id)?.bone;
            let model = world.get(id)?.parent();
            let known = model.and_then(|model| world.known3(model));
            // One whose model's still being read may have it.
            let shows = model.and_then(|model| world.in3d(model)?.model.as_ref());
            let is_read = known.is_some() || shows.is_none();
            let moves = known.and_then(|known| known.moves.as_ref());
            if !is_read || moves.is_some_and(|moves| moves.bone(bone).is_some()) {
                return None;
            }
            let name = world.get(id)?.name.clone();
            Some(Problem {
                weight: Weight::Warning,
                words: format!(
                    "{name} is fastened to the bone {bone}, which what it's under doesn't have: choose another on its Place card."
                ),
                place: name,
                cause: Cause::Entity(id),
            })
        })
        .collect()
}

/// What in a 3D level is to be held by a bone that can't: it's gone, or nothing it's
/// on is fastened to a bone.
pub(super) fn held_problems(world: &World) -> Vec<Problem> {
    let all = world.iter().filter_map(|(id, entity)| {
        let by = &entity.in3d.as_ref()?.held_by;
        let is_wrong = !by.is_empty() && !world.hands_for3(id).contains(by);
        is_wrong.then(|| (id, entity.name.clone(), by.clone()))
    });
    let reading = world.having(game::kinds::Kind::Model3).into_iter();
    // Those still being read may have it.
    if reading.into_iter().any(|id| world.known3(id).is_none()) {
        return Vec::new();
    }
    all.map(|(id, name, by)| Problem {
        weight: Weight::Warning,
        words: format!(
            "{name} is held by {by}, which can't reach it: put it on something that's on a bone of the same model, or choose another on its Place card."
        ),
        place: name,
        cause: Cause::Entity(id),
    })
    .collect()
}

/// The models in a 3D level that start in an animation theirs hasn't got.
pub(super) fn animation_problems(world: &World) -> Vec<Problem> {
    let shown = world.having(game::kinds::Kind::Model3).into_iter();
    shown
        .filter_map(|id| {
            let model = world.in3d(id)?.model.as_ref()?;
            let mut names = world.known3(id)?.all_names();
            let there = names.any(|name| name == model.animation);
            if model.animation.is_empty() || there {
                return None;
            }
            let name = world.get(id)?.name.clone();
            Some(Problem {
                weight: Weight::Warning,
                words: format!(
                    "{name} starts in the animation {}, which its model doesn't have: choose another on its Model card.",
                    model.animation
                ),
                place: name,
                cause: Cause::Entity(id),
            })
        })
        .collect()
}

impl Editor {
    /// The project's materials, by name.
    pub(super) fn project_materials(&self) -> &[Material] {
        self.project.as_ref().map_or(&[], |p| &p.file.materials)
    }

    /// Their names, those of a 3D game's material files among them.
    pub(super) fn material_names(&self) -> Vec<String> {
        let all = self.project_materials().iter().map(|m| m.name.clone());
        let mut names: Vec<String> = all.collect();
        if self.in_3d() {
            names.extend(self.material_file_choices().into_iter().map(|(_, n)| n));
            names.sort();
            names.dedup();
        }
        names
    }

    /// What a 3D game's things can be made of, as what's kept and its name:
    /// its material files, by their keys, and its list's own.
    pub(super) fn made_of_choices(&self) -> Vec<(String, String)> {
        let mut choices = self.material_file_choices();
        for material in self.project_materials() {
            if !choices.iter().any(|(_, name)| *name == material.name) {
                choices.push((material.name.clone(), material.name.clone()));
            }
        }
        choices.sort_by(|a, b| a.1.cmp(&b.1));
        choices
    }

    /// The materials as a game has them now: the project's list, and in 3D its
    /// material files, as they're read now.
    pub(super) fn materials_now(&self) -> game::materials::Materials {
        let Some(library) = self.library.as_ref().filter(|_| self.in_3d()) else {
            return game::materials::Materials::new(self.project_materials());
        };
        let entries = library.entries().iter();
        let files: Vec<(String, Material)> = entries
            .filter(|e| e.kind == crate::library::Kind::Material)
            .filter_map(|entry| {
                let most = game::material_files::MAX_BYTES;
                let text = crate::files::read_text(&library.full_path(entry), most).ok()?;
                let mut material = game::material_files::read(&text).ok()?.touch;
                material.name = entry.stem().to_string();
                Some((entry.id?.as_str().to_string(), material))
            })
            .collect();
        game::materials::Materials::with_files(self.project_materials(), &files)
    }

    /// Keeps `materials` as the project's, in its file and in the order of
    /// their names; a game running has them at once.
    fn set_materials(&mut self, mut materials: Vec<Material>) {
        let Some(project) = &mut self.project else {
            return;
        };
        materials.sort_by(|a, b| a.name.cmp(&b.name));
        project.file.materials = materials;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's materials: {why}"));
        }
        if self.running() {
            let materials = self.materials_now();
            self.world.set_materials(materials);
        }
    }

    /// Project settings › Materials: what they're for, + Add material, a row
    /// for each, and the one open under them.
    pub(super) fn materials_tab(&mut self, ui: &mut Ui) {
        if self.in_3d() {
            self.materials_are_files(ui);
            return;
        }
        let room = vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, Layout::top_down(Align::Min), |ui| {
            widgets::sentence(
                ui,
                "What things are made of: how well it grips and bounces, what it weighs, and what's felt and heard as it's hit or slides. Choose one on an entity's Collider card, or on a tile in its sheet's Collision tab.",
            );
            ui.add_space(size::CARD_GAP);
            let bar = vec2(ui.available_width(), size::PAGE_BUTTON_H);
            ui.allocate_ui_with_layout(bar, Layout::right_to_left(Align::Center), |ui| {
                let materials = self.project_materials().to_vec();
                if materials.len() < MOST_MATERIALS
                    && widgets::primary(ui, "+ Add material").clicked()
                {
                    let name = free_name(&materials, "Material");
                    self.add_materials(vec![Material {
                        name: name.clone(),
                        ..Material::default()
                    }]);
                    self.materials_page.renaming = Some((name.clone(), name.clone(), true));
                    self.materials_page.open = Some(name);
                }
                let lacking: Vec<Material> = Material::ready_made()
                    .into_iter()
                    .filter(|made| !materials.iter().any(|m| m.name == made.name))
                    .collect();
                if !lacking.is_empty()
                    && widgets::plain(ui, "Add the ready-made ones")
                        .on_hover_text("Ice, Metal, Rubber, Stone and Wood: those the project lacks")
                        .clicked()
                {
                    self.add_materials(lacking);
                }
            });
            ui.add_space(size::CARD_GAP);
            widgets::table_card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let materials = self.project_materials().to_vec();
                if materials.is_empty() {
                    let (row, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), size::INPUT_ROW_H),
                        Sense::hover(),
                    );
                    widgets::words(
                        ui,
                        row.shrink2(vec2(size::ROW_PAD, 0.0)),
                        Align2::LEFT_CENTER,
                        "No materials yet.",
                        text::row(),
                        colour::TEXT_META,
                    );
                }
                for material in &materials {
                    self.material_line(ui, material);
                }
            });
            ui.add_space(size::CARD_GAP);
            self.open_material(ui);
        });
    }

    /// What Project settings › Materials says of a 3D game: each of its
    /// materials is a file, and an older project's list can be made into them.
    fn materials_are_files(&mut self, ui: &mut Ui) {
        ui.set_max_width(size::SETTINGS_W);
        widgets::sentence(
            ui,
            "In a 3D game each material is a file in the Library: how it looks, grips, weighs and sounds, all in one. + in the Library makes a new one, and a double click opens one on its page.",
        );
        let listed = self.project_materials().len();
        if listed == 0 {
            return;
        }
        ui.add_space(size::CARD_GAP);
        widgets::sentence(
            ui,
            "This project has some in a list of its own, from before. As files they get a look too, and what's made of them stays so.",
        );
        ui.add_space(size::CARD_GAP);
        if widgets::primary(ui, "Make them files").clicked() {
            self.message = Some(match self.make_materials_files() {
                Ok(1) => "Made 1 material's file".to_string(),
                Ok(n) => format!("Made {n} materials' files"),
                Err(why) => format!("Couldn't make the materials' files: {why}"),
            });
        }
    }

    /// Writes a file for each material on the project's list, in its folder of
    /// materials, and empties the list; how many were written.
    fn make_materials_files(&mut self) -> Result<usize, String> {
        use game::material_files;
        let known: Vec<String> = (self.material_file_choices().into_iter())
            .map(|(_, name)| name)
            .collect();
        let materials = self.project_materials().to_vec();
        let Some(library) = &mut self.library else {
            return Ok(0);
        };
        let folder = library.root().join(crate::project::MATERIALS);
        std::fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
        let ready = material_files::ready_made();
        let mut made = 0;
        for touch in materials.into_iter().filter(|m| !known.contains(&m.name)) {
            let like = ready.iter().find(|(name, _)| *name == touch.name);
            let path = folder.join(format!("{}.{}", touch.name, material_files::EXTENSION));
            let file = material_files::MaterialFile {
                touch,
                ..like.map(|(_, file)| file.clone()).unwrap_or_default()
            };
            crate::files::write_whole(&path, material_files::write(&file))
                .map_err(|why| why.to_string())?;
            made += 1;
        }
        library.rescan();
        self.set_materials(Vec::new());
        Ok(made)
    }

    fn add_materials(&mut self, added: Vec<Material>) {
        let mut materials = self.project_materials().to_vec();
        materials.extend(added);
        self.set_materials(materials);
    }

    /// One material's row: its name, how it grips and bounces, and Delete; a
    /// click opens it under the list, a right-click offers the rest.
    fn material_line(&mut self, ui: &mut Ui, material: &Material) {
        let name = material.name.as_str();
        let is_open = self.materials_page.open.as_deref() == Some(name);
        let (row, response) = crate::ui::frame::table_row(ui, size::INPUT_ROW_H, name, is_open);
        let inside = row.shrink2(vec2(size::ROW_PAD, 0.0));
        let name_room = inside.with_max_x(inside.left() + inside.width() * 0.4);
        let page = &mut self.materials_page;
        let renaming = page.renaming.clone().filter(|(was, _, _)| was == name);
        if let Some((was, mut typed, first)) = renaming {
            let field = name_room.shrink2(vec2(0.0, (row.height() - size::FIELD_H) / 2.0));
            let id = egui::Id::new(("material", &was));
            match fields::rename_in(ui, field, id, &was, &mut typed, first) {
                Renamed::Typing => page.renaming = Some((was, typed, false)),
                Renamed::Keep(now) => {
                    page.renaming = None;
                    self.rename_material(&was, &now);
                }
                Renamed::Leave => page.renaming = None,
            }
        } else {
            widgets::words(
                ui,
                name_room,
                Align2::LEFT_CENTER,
                name,
                text::row(),
                colour::TEXT_PRIMARY,
            );
        }
        let short = |v: f32| super::effects_tab::short(v);
        widgets::words(
            ui,
            inside.with_max_x(inside.right() - size::ICON_BUTTON - size::ROW_GAP),
            Align2::RIGHT_CENTER,
            &format!(
                "grip {} · bounce {} · weight {}",
                short(material.grip),
                short(material.bounce),
                short(material.heavy)
            ),
            text::row(),
            colour::TEXT_META,
        );
        let button = Rect::from_center_size(
            egui::pos2(inside.right() - size::ICON_BUTTON / 2.0, row.center().y),
            vec2(size::ICON_BUTTON, size::ICON_BUTTON),
        );
        let mut at = ui.new_child(egui::UiBuilder::new().max_rect(button));
        let says = format!("Delete the material {name}");
        let mut delete = fields::icon_button(&mut at, Icon::Trash, &says).clicked();
        if response.double_clicked() {
            self.materials_page.renaming = Some((name.to_string(), name.to_string(), true));
        } else if response.clicked() {
            self.materials_page.open = Some(name.to_string());
        }
        response.context_menu(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Rename", "").clicked() {
                self.materials_page.renaming = Some((name.to_string(), name.to_string(), true));
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", "").clicked() {
                let copy = free_name(self.project_materials(), name);
                self.add_materials(vec![Material {
                    name: copy.clone(),
                    ..material.clone()
                }]);
                self.materials_page.renaming = Some((copy.clone(), copy, true));
                ui.close();
            }
            if widgets::menu_row(ui, "Delete", "").clicked() {
                delete = true;
                ui.close();
            }
        });
        if delete {
            let mut materials = self.project_materials().to_vec();
            materials.retain(|m| m.name != name);
            self.set_materials(materials);
            if remake(&mut self.world, name, "") {
                self.commit(&format!("Delete material {name}"));
            }
            self.message = Some(format!("Deleted the material {name}"));
        }
    }

    /// Has whatever in 3D is made of a material by its name `was`, as things made
    /// before materials were files are, be so by its file's `key`: that file is
    /// called something else from now on.
    pub(super) fn follow_material_file(&mut self, was: &str, key: &str) {
        if self.project_materials().iter().any(|m| m.name == was) {
            return;
        }
        let change = |world: &mut World| remake(world, was, key);
        self.change_every_level("Rename a material", &change);
    }

    fn rename_material(&mut self, was: &str, now: &str) {
        let mut materials = self.project_materials().to_vec();
        if let Some(why) = name_trouble(&materials, was, now) {
            self.message = Some(why);
            return;
        }
        if let Some(material) = materials.iter_mut().find(|m| m.name == was) {
            material.name = now.to_string();
        }
        self.set_materials(materials);
        if self.materials_page.open.as_deref() == Some(was) {
            self.materials_page.open = Some(now.to_string());
        }
        self.message = Some(format!("Renamed the material {was} to {now}"));
        if was != now && remake(&mut self.world, was, now) {
            self.commit(&format!("Rename material {was} to {now}"));
        }
    }

    /// The open material's settings, kept once a number is let go of.
    fn open_material(&mut self, ui: &mut Ui) {
        let Some(name) = self.materials_page.open.clone() else {
            return;
        };
        let found = self.project_materials().iter().find(|m| m.name == name);
        let Some(mut material) = found.cloned() else {
            self.materials_page.open = None;
            return;
        };
        let before = material.clone();
        let (moments, sounds) = (self.moment_choices(), self.sound_choices());
        let mut held = false;
        fields::card(ui, &name, |ui| {
            held = material_settings(ui, &mut material, &moments, &sounds);
        });
        if material != before
            && let Some(project) = &mut self.project
            && let Some(kept) = project.file.materials.iter_mut().find(|m| m.name == name)
        {
            *kept = material;
            self.materials_page.changed = true;
        }
        if self.materials_page.changed && !held {
            self.materials_page.changed = false;
            self.set_materials(self.project_materials().to_vec());
        }
    }
}

/// The settings of `material`: whether one's being dragged or typed in.
fn material_settings(
    ui: &mut Ui,
    material: &mut Material,
    moments: &[(String, String)],
    sounds: &[(String, String)],
) -> bool {
    let mut held = false;
    let numbers = [
        ("Grip", &mut material.grip, 0.0, MOST_GRIP),
        ("Bounce", &mut material.bounce, 0.0, 1.0),
        ("Slows rolling", &mut material.rolls, 0.0, MOST_GRIP),
        ("Heaviness", &mut material.heavy, 0.0, HEAVIEST_UNIT),
        (
            "Carries along",
            &mut material.along,
            -FASTEST_ALONG,
            FASTEST_ALONG,
        ),
    ];
    for (label, value, least, most) in numbers {
        fields::row(ui, label, |ui| {
            let number = Number {
                range: f64::from(least)..=f64::from(most),
                speed: 0.01,
                ..Number::default()
            };
            let r = fields::number_box(ui, label, value, &number, f32::INFINITY);
            held |= r.dragged() || r.has_focus();
        });
    }
    fields::checkbox_row(
        ui,
        "Its own grip and bounce always count",
        &mut material.wins,
    );
    widgets::sentence(
        ui,
        "Grip: 0 is ice, 1 rubber; under 0.4 a character slides on it. Bounce: 1 comes back as high. Heaviness is what each square unit weighs. Carries along is a conveyor, in units a second.",
    );
    fields::group_heading(ui, "Felt and heard");
    let labels = ["Soft hit", "Middling hit", "Hard hit"];
    for (n, label) in labels.into_iter().enumerate() {
        file_row(ui, label, &mut material.hits[n], moments);
    }
    fields::row(ui, "From", |ui| {
        let width = fields::share_of(ui, 3);
        for (label, speed) in labels.into_iter().zip(&mut material.speeds) {
            let number = Number {
                range: 0.0..=1_000.0,
                speed: 0.1,
                ..Number::default()
            };
            let label = format!("{label} from");
            let r = fields::number_box(ui, &label, speed, &number, width);
            held |= r.dragged() || r.has_focus();
        }
    });
    file_row(ui, "Slides", &mut material.slides, sounds);
    widgets::sentence(
        ui,
        "A moment for each: its sound, its dust, its shake. From is how fast each hit is at least, in units a second. Slides is a sound that goes on while it's dragged along.",
    );
    held
}

/// A row to choose one of the project's `files`, by their keys, or none.
pub(super) fn file_row(ui: &mut Ui, label: &str, key: &mut String, files: &[(String, String)]) {
    file_row_or(ui, label, key, files, "None");
}

/// The same, with another word than None for none of them.
pub(super) fn file_row_or(
    ui: &mut Ui,
    label: &str,
    key: &mut String,
    files: &[(String, String)],
    none: &str,
) {
    named_row(ui, label, key, files, (none, "A missing file"));
}

/// A row to choose one of `bones` in, by its name, `none` being the word for none
/// of them.
pub(super) fn bone_row(ui: &mut Ui, label: &str, name: &mut String, bones: &[String], none: &str) {
    let named: Vec<(String, String)> = bones.iter().map(|b| (b.clone(), b.clone())).collect();
    let gone = format!("{name}, which is gone");
    named_row(ui, label, name, &named, (none, &gone));
}

/// A row to choose one of `files` in, by its key, with the words for none of them
/// and for one that isn't there.
fn named_row(
    ui: &mut Ui,
    label: &str,
    key: &mut String,
    files: &[(String, String)],
    (none, gone): (&str, &str),
) {
    let mut rows: Vec<&str> = vec![none];
    rows.extend(files.iter().map(|(_, name)| name.as_str()));
    let place = files.iter().position(|(k, _)| k == key);
    let mut chosen = place.map_or(0, |n| n + 1);
    if place.is_none() && !key.is_empty() {
        rows.push(gone);
        chosen = rows.len() - 1;
    }
    let was = chosen;
    fields::row(ui, label, |ui| {
        fields::dropdown(ui, label, &mut chosen, &rows, f32::INFINITY);
    });
    if chosen != was {
        *key = match chosen {
            0 => String::new(),
            n => files.get(n - 1).map_or(String::new(), |(k, _)| k.clone()),
        };
    }
}

#[cfg(test)]
#[path = "materials_tests.rs"]
mod tests;
