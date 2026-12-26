use super::*;
use crate::ui::test_window::{Window, click};
use game::world::Transform;

#[test]
fn an_area_brings_its_zone_and_its_rows_change_it() {
    let mut world = World::default();
    let id = world.spawn("Fan", Transform::default());
    let mut pending = Pending::default();
    let mut window = Window::new();
    let names = Names {
        tags: &[],
        materials: &[],
        moments: &[],
    };
    let (mut add, mut steps) = (true, Vec::new());
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let add = std::mem::take(&mut add);
        steps.extend(area_card(ui, &mut world, &mut pending, id, add, &names));
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let on = window.find("On").center();
    click(&mut window, on, &mut draw);
    window.frame(vec![], &mut draw);
    let zone = world.get(id).unwrap().zone.clone().unwrap();
    assert!(zone.area.unwrap().off);
    assert_eq!(steps, ["Make Fan an area", "Change Fan's area"]);
    assert_eq!(pulls_to(&world, id), None);
}
