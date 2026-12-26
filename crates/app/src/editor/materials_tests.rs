use super::*;
use crate::ui::test_window::{Window, click};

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
fn a_material_s_name_is_one_game_code_can_use() {
    let made = Material::ready_made();
    assert!(name_trouble(&made, "", "Wet ice").is_some());
    assert!(name_trouble(&made, "", "Wood").is_some());
    assert!(name_trouble(&made, "Wood", "Wood").is_none());
    assert!(name_trouble(&made, "", "Oak").is_none());
    assert_eq!(free_name(&made, "Wood"), "Wood2");
}
