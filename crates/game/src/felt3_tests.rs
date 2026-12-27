use super::*;
use crate::in3d::{Camera3, In3d, Is3, Shape3};
use crate::materials::Material;
use crate::placed_sounds::PlacedSound;
use crate::solid3::Body3;
use crate::world::Transform;

const TICK: f32 = 1.0 / 60.0;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn made_of(material: &str, size: V3, at: V3, loose: bool) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3 {
            material: material.into(),
            ..Collider3::default()
        }),
        body: loose.then(Body3::default),
        ..In3d::at(at)
    }
}

/// A stone floor and, at `at`, a crate of wood; the two heard and felt.
fn yard(at: V3) -> (World, EntityId) {
    let mut world = World::default();
    let mut all = Material::ready_made();
    for one in &mut all {
        one.hits = ["Soft", "Middling", "Hard"].map(|w| format!("{}{w}", one.name));
        one.slides = format!("{}Slides", one.name);
    }
    world.set_materials(Materials::new(&all));
    let floor = made_of("Stone", [40.0, 1.0, 40.0], [0.0, -1.0, 0.0], false);
    add(&mut world, "Floor", floor);
    let id = add(&mut world, "Crate", made_of("Wood", [1.0; 3], at, true));
    (world, id)
}

fn eye(at: V3, turn: V3) -> In3d {
    In3d {
        turn,
        camera: Some(Camera3::default()),
        ..In3d::at(at)
    }
}

#[test]
fn a_material_gives_its_weight_and_grip_and_a_change_is_felt_at_once() {
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    world.step_bodies3(TICK);
    assert!((world.weight3(id).unwrap() - 0.7).abs() < 1e-3);
    let mut all = Material::ready_made();
    let wood = all.iter_mut().find(|m| m.name == "Wood").unwrap();
    (wood.heavy, wood.grip) = (0.3, 0.0);
    world.set_materials(Materials::new(&all));
    world.step_bodies3(TICK);
    assert!((world.weight3(id).unwrap() - 0.3).abs() < 1e-3);
    // One that isn't in the project leaves its own numbers.
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    is.collider.as_mut().unwrap().material = "Gone".into();
    world.step_bodies3(TICK);
    assert!((world.weight3(id).unwrap() - 1.0).abs() < 1e-3);
}

#[test]
fn a_fall_is_felt_as_hard_as_it_lands_by_both_materials() {
    let (mut world, _) = yard([0.0, 3.0, 0.0]);
    let mut felt = Vec::new();
    let mut bumped = Vec::new();
    for tick in 1..=90 {
        let (_, happened) = world.step_bodies3(TICK);
        bumped.extend(happened.into_iter().filter_map(|h| match h {
            crate::bodies::Happened::Bumped3 { made_of, .. } => Some(made_of),
            _ => None,
        }));
        felt.extend(world.take_felt(tick).into_iter().map(|k| k.moment));
    }
    assert!(felt.contains(&"StoneMiddling".to_string()), "{felt:?}");
    assert!(felt.contains(&"WoodMiddling".to_string()), "{felt:?}");
    assert_eq!(bumped[0], ["Wood", "Stone"].map(String::from));
}

#[test]
fn what_slides_is_heard_louder_the_faster_and_nearer() {
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    add(&mut world, "Eye", eye([0.0, 1.0, -3.0], [0.0; 3]));
    world.step_bodies3(TICK);
    world.set_speed3(id, Some([6.0, 0.0, 0.0]), None);
    let mut heard = Vec::new();
    for _ in 0..80 {
        world.step_bodies3(TICK);
        let now = world.sliding_heard([0.0; 2]);
        heard.push(now.first().map_or(0.0, |(_, one)| one.volume));
    }
    assert!(heard[2] > 0.8 && heard[12] < heard[2], "{heard:?}");
    assert_eq!(heard[79], 0.0, "it lies still");
}

#[test]
fn a_place_is_as_far_off_and_as_far_to_the_side_as_the_camera_sees_it() {
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    assert_eq!(world.ear3(), None);
    // Looking along x: z is to its left.
    add(&mut world, "Eye", eye([0.0, 0.0, 0.0], [0.0, 90.0, 0.0]));
    let [side, off] = world.heard_at3([3.0, 0.0, 4.0]);
    assert!(
        (side + 4.0).abs() < 1e-4 && (off - 3.0).abs() < 1e-4,
        "{side} {off}"
    );
    let [side, off] = world.heard_at3([0.0, 5.0, 0.0]);
    assert!(side.abs() < 1e-4 && (off - 5.0).abs() < 1e-4);
    // A fire's crackle, and a wood's birds heard all through it.
    let entity = world.get_mut(id).unwrap();
    entity.in3d.as_deref_mut().unwrap().position = [0.0, 0.0, -6.0];
    entity.sound = Some(Box::new(PlacedSound::new("Fire")));
    let heard = world.sounds_heard([0.0; 2]);
    assert!((heard[0].volume - 1.0 / 3.0).abs() < 0.01, "{heard:?}");
    assert_eq!(heard[0].pan, 1.0);
    let area = crate::areas3::Area3 {
        size: [30.0, 10.0, 30.0],
        ..crate::areas3::Area3::new(crate::areas::What::Notices)
    };
    let entity = world.get_mut(id).unwrap();
    entity.in3d.as_deref_mut().unwrap().area = Some(Box::new(area));
    assert_eq!(world.sounds_heard([0.0; 2])[0].volume, 1.0);
}

#[test]
fn what_he_stands_on_is_told_by_its_material() {
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    let hero = In3d {
        character: Some(Box::default()),
        ..In3d::at([0.0, 1.0, 0.0])
    };
    let hero = add(&mut world, "Hero", hero);
    assert_eq!(world.ground_material3(hero).as_deref(), Some("Wood"));
    assert_eq!(world.ground_material3(id).as_deref(), Some("Stone"));
    assert_eq!(world.material3(id), Some("Wood"));
}

#[test]
fn a_shape_feels_like_the_material_it_wears_and_code_changes_both() {
    let file = |name: &str, heavy: f32| Material {
        name: name.into(),
        heavy,
        ..Material::default()
    };
    let (oak, iron) = ("00000000000000aa", "00000000000000bb");
    let files = [(oak, file("Oak", 0.7)), (iron, file("Iron", 7.8))];
    let files = files.map(|(key, m)| (key.to_string(), m));
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    let list = Material::ready_made();
    world.set_materials(Materials::with_files(&list, &files));
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    is.collider.as_mut().unwrap().material.clear();
    is.shape.as_mut().unwrap().material = iron.into();
    world.step_bodies3(TICK);
    assert!((world.weight3(id).unwrap() - 7.8).abs() < 1e-3);
    assert_eq!(world.material3(id), Some("Iron"), "by its name");
    // The collider's own comes first, by a file's key or by name.
    for (own, heavy) in [(oak, 0.7), ("Stone", 2.5)] {
        let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
        is.collider.as_mut().unwrap().material = own.into();
        world.step_bodies3(TICK);
        assert!((world.weight3(id).unwrap() - heavy).abs() < 1e-3, "{own}");
    }
    assert!(world.set_material3(id, "Oak"));
    let is = world.in3d(id).unwrap();
    assert_eq!(is.shape.as_ref().unwrap().material, oak, "it looks it too");
    assert_eq!(world.material3(id), Some("Oak"));
    assert!(world.set_material3(id, ""));
    assert_eq!(world.material3(id), None);
}

#[test]
fn a_foot_coming_down_is_heard_as_what_it_treads_on() {
    use crate::animation_is::{AnimationIs, MomentAt, tests::known};
    use crate::moves3::Came3;
    let (mut world, _) = yard([5.0, 0.0, 0.0]);
    let moment = MomentAt {
        at: 0.5,
        moment: "Dust".into(),
        bone: "RightFoot".into(),
        ..MomentAt::default()
    };
    let is = AnimationIs {
        moments: vec![moment],
        ..AnimationIs::default()
    };
    let shells: crate::in3d::Shells = [("walker".to_string(), known(is, false))].into();
    world.set_shells(&std::sync::Arc::new(shells));
    let walker = In3d {
        model: Some(crate::in3d::Model3 {
            file: "walker".into(),
            animation: "Walk".into(),
            ..Default::default()
        }),
        ..In3d::at([0.0; 3])
    };
    let id = add(&mut world, "Walker", walker);
    let heard = |world: &mut World| -> Vec<String> {
        let came = (0..60).flat_map(|_| world.step_moves3(TICK));
        came.filter_map(|(_, came)| match came {
            Came3::Moment(key, ..) => Some(key),
            _ => None,
        })
        .collect()
    };
    assert_eq!(heard(&mut world), ["Dust"], "stone has no footstep yet");
    let mut all = Material::ready_made();
    let stone = all.iter_mut().find(|m| m.name == "Stone").unwrap();
    stone.steps = "Clack".into();
    world.set_materials(Materials::new(&all));
    assert_eq!(
        heard(&mut world),
        ["Clack", "Clack"],
        "both feet, by itself"
    );
    // In the air there's nothing to tread on.
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().position[1] = 3.0;
    assert_eq!(heard(&mut world), ["Dust"]);
}
