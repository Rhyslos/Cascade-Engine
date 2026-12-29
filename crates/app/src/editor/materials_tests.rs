use super::*;
use crate::ui::test_window::{Window, click};
use game::in3d::{In3d, Model3};

#[test]
fn a_material_is_chosen_from_the_project_s_and_a_missing_one_is_said() {
    let mut window = Window::new();
    let names = ["Ice".to_string(), "Wood".to_string()];
    let mut material = "Gone".to_string();
    let mut changed = 0;
    let mut draw = |ui: &mut egui::Ui| {
        changed += u32::from(material_row(ui, &mut material, &names, NO_MATERIAL));
    };
    window.frame(vec![], &mut draw);
    let row = window.find("Material").center();
    click(&mut window, row, &mut draw);
    window.frame(vec![], &mut draw);
    let wood = window.find("Wood").center();
    click(&mut window, wood, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!((material.as_str(), changed), ("Wood", 1));
}

#[test]
fn renaming_and_deleting_a_material_changes_what_s_made_of_it() {
    let mut world = World::default();
    let id = world.spawn("Crate", game::world::Transform::default());
    let mut collider = game::colliders::Collider::solid(game::colliders::NEW_BOX);
    collider.surface.get_or_insert_default().material = "Wood".into();
    world.get_mut(id).unwrap().collider = Some(collider);
    let wood = Material {
        name: "Oak".into(),
        ..Material::default()
    };
    assert_eq!(
        material_problems(&world, std::slice::from_ref(&wood)).len(),
        1
    );
    assert!(remake(&mut world, "Wood", "Oak"));
    assert_eq!(made_of(world.get(id).unwrap()), "Oak");
    assert!(material_problems(&world, &[wood]).is_empty());
    assert!(!remake(&mut world, "Wood", ""));
}

#[test]
fn whats_made_of_a_material_in_3d_follows_it() {
    let mut world = World::default();
    let id = world.spawn("Yard", game::world::Transform::default());
    let mut ground = game::hills::Ground3::default();
    ground.earths = vec![game::hills::Earth {
        material: "Wood".into(),
        ..Default::default()
    }];
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(game::in3d::Shape3 {
            material: "Wood".into(),
            ..Default::default()
        }),
        collider: Some(game::solid3::Collider3 {
            material: "Wood".into(),
            ..Default::default()
        }),
        ground: Some(Box::new(ground)),
        ..Default::default()
    }));
    let made_of = |world: &World| {
        let is = world.in3d(id).unwrap();
        let earth = is.ground.as_ref().unwrap().earths[0].material.clone();
        let shape = is.shape.as_ref().unwrap().material.clone();
        [shape, is.collider.as_ref().unwrap().material.clone(), earth]
    };
    assert!(remake(&mut world, "Wood", "Oak"));
    assert_eq!(made_of(&world), ["Oak"; 3]);
    assert!(remake(&mut world, "Oak", ""));
    assert_eq!(made_of(&world), [""; 3]);
}

#[test]
fn a_material_s_name_is_one_game_code_can_use() {
    let made = Material::ready_made();
    assert!(name_trouble(&made, "", "Wet ice").is_some());
    assert!(name_trouble(&made, "", "Wood").is_some());
    assert!(name_trouble(&made, "Wood", "Wood").is_none());
    assert!(name_trouble(&made, "", "Oak").is_none());
    assert_eq!(free_name(&made, "Wood"), "Wood2");
}

#[test]
fn in_3d_materials_are_files_and_an_older_list_becomes_them() {
    let base = std::env::temp_dir().join(format!("cascade-materials-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let root = crate::project::create_in(&base, "Yard", true).unwrap().root;
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    let names = ["Ice", "Metal", "Rubber", "Stone", "Wood"].map(String::from);
    assert_eq!(editor.material_names(), names);
    assert!(editor.project_materials().is_empty());
    let own = |name: &str| Material {
        name: name.into(),
        heavy: 3.0,
        ..Material::default()
    };
    editor.set_materials(vec![own("Clay"), own("Wood")]);
    assert_eq!(editor.made_of_choices().len(), 6);
    assert_eq!(
        editor.make_materials_files(),
        Ok(1),
        "Wood's a file already"
    );
    assert!(editor.project_materials().is_empty());
    let materials = editor.materials_now();
    assert_eq!(materials.get("Clay").unwrap().heavy, 3.0);
    let key = materials.key_of("Clay").unwrap().to_string();
    let id = editor.world.spawn("Pot", game::world::Transform::default());
    let is = game::in3d::In3d {
        shape: Some(game::in3d::Shape3 {
            ..Default::default()
        }),
        ..Default::default()
    };
    editor.world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    let entry = editor
        .library
        .as_ref()
        .unwrap()
        .at("materials/Clay.cmaterial");
    let dragged = crate::editor::library_panel::Dragged::of(entry.unwrap());
    editor.drop_material(&dragged, Some(id));
    let shape = editor.world.in3d(id).unwrap().shape.clone().unwrap();
    assert_eq!((shape.material, shape.colour), (key, [1.0; 3]));
    // What's still made of it by its name goes along when its file's renamed.
    let is = editor.world.get_mut(id).unwrap().in3d.as_deref_mut();
    is.unwrap().shape.as_mut().unwrap().material = "Clay".into();
    editor.rename_file("materials/Clay.cmaterial", "Chalk.cmaterial");
    let choices = editor.made_of_choices();
    assert_eq!(made_of_problems(&editor.world, &choices), []);
    let said = made_of_problems(&editor.world, &choices[1..]);
    assert!(said[0].words.contains("whose file is gone"), "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn whats_fastened_to_a_bone_that_isnt_there_is_said() {
    let mut world = World::default();
    let sword = world.spawn("Sword", game::world::Transform::default());
    let is = In3d {
        bone: "Hand".into(),
        ..In3d::at([0.0; 3])
    };
    world.get_mut(sword).unwrap().in3d = Some(Box::new(is));
    let found = bone_problems(&world);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].words.contains("the bone Hand"),
        "{}",
        found[0].words
    );
    // Under a model that's still being read, it may have it.
    let hero = world.spawn("Hero", game::world::Transform::default());
    let is = In3d {
        model: Some(Model3::default()),
        ..In3d::at([0.0; 3])
    };
    world.get_mut(hero).unwrap().in3d = Some(Box::new(is));
    world.set_parent(sword, Some(hero)).unwrap();
    assert!(bone_problems(&world).is_empty());
}
