use super::*;
use crate::cameras::Camera;
use crate::world::{Look, Transform};

/// A saved house: its walls (a look), a door under it, and a camera on
/// it that follows the door.
fn house() -> (World, EntityId) {
    let mut file = World::default();
    let house = file.spawn("House", Transform::default());
    let door = file.spawn_child(house, "Door", Transform::at([1.0, 0.0]));
    let house_entity = file.get_mut(house).unwrap();
    house_entity.look = Some(Look::new("walls"));
    house_entity.camera = Some(Box::new(Camera {
        follows: Some(door),
        ..Camera::default()
    }));
    let door_entity = file.get_mut(door).unwrap();
    door_entity.look = Some(Look::new("door"));
    door_entity.zone = Some(crate::zones::Zone::default());
    (file, house)
}

fn linked(world: &mut World, own: Vec<Part>) -> EntityId {
    let copy = world.spawn("House", Transform::at([10.0, 0.0]));
    world.get_mut(copy).unwrap().link = Some(Link {
        file: "house-id".to_string(),
        own,
    });
    copy
}

#[test]
fn a_copy_takes_its_file_s_parts_and_children_pointing_inside_itself() {
    let (file, house) = house();
    let mut level = World::default();
    let copy = linked(&mut level, vec![]);
    let made = level.graft(&file, house, copy);
    assert_eq!(made.len(), 2);
    let entity = level.get(copy).unwrap();
    assert_eq!(entity.look.as_ref().unwrap().picture, "walls");
    let door = entity.children()[0];
    let door_entity = level.get(door).unwrap();
    assert!(door_entity.in_copy && door_entity.name == "Door");
    assert!(door_entity.zone.is_some(), "its children's zones come too");
    // At the copy's place, and its camera follows its own door.
    assert_eq!(level.world_transform(door).unwrap().position, [11.0, 0.0]);
    assert_eq!(
        level.get(copy).unwrap().camera.as_deref().unwrap().follows,
        Some(door)
    );
    assert_eq!(level.copies(), vec![copy]);
}

#[test]
fn a_copy_keeps_its_own_parts_whatever_the_file_says() {
    let (file, house) = house();
    let mut level = World::default();
    let copy = linked(&mut level, vec![Part::Look]);
    level.get_mut(copy).unwrap().look = Some(Look::new("red walls"));
    level.graft(&file, house, copy);
    assert_eq!(
        level.get(copy).unwrap().look.as_ref().unwrap().picture,
        "red walls"
    );
    assert!(level.get(copy).unwrap().camera.is_some());
}

#[test]
fn a_level_saves_a_copy_s_link_and_own_parts_but_not_what_comes_from_its_file() {
    let (file, house) = house();
    let mut level = World::default();
    let copy = linked(&mut level, vec![Part::Look]);
    level.get_mut(copy).unwrap().look = Some(Look::new("red walls"));
    level.graft(&file, house, copy);
    // A child of its own, not from the file, is saved.
    level.spawn_child(copy, "Flag", Transform::at([0.0, 3.0]));
    let text = crate::level::write(&level);
    assert!(
        text.contains("[entity.link]\nfile = \"house-id\"\nown = [\"look\"]"),
        "{text}"
    );
    assert!(
        text.contains("red walls") && text.contains("Flag"),
        "{text}"
    );
    assert!(
        !text.contains("Door") && !text.contains("[entity.camera]"),
        "{text}"
    );
    let read = crate::level::read(&text).unwrap();
    let (id, entity) = read.iter().find(|(_, e)| e.link.is_some()).unwrap();
    assert_eq!(
        entity.link,
        Some(Link {
            file: "house-id".to_string(),
            own: vec![Part::Look]
        })
    );
    assert_eq!(read.get(id).unwrap().children().len(), 1);
    // A part a copy can't have is refused, saying why.
    let bad = text.replace("own = [\"look\"]", "own = [\"wings\"]");
    assert!(crate::level::read(&bad).unwrap_err().0.contains("wings"));
}

#[test]
fn a_copy_s_follower_follows_the_copy_s_own_path() {
    use crate::paths::{Follows, Path};
    let mut file = World::default();
    let lift = file.spawn("Lift", Transform::default());
    let track = file.spawn_child(lift, "Track", Transform::default());
    let platform = file.spawn_child(lift, "Platform", Transform::default());
    file.get_mut(track).unwrap().path = Some(Path {
        points: vec![[0.0, 0.0], [0.0, 5.0]],
        closed: false,
    });
    file.get_mut(platform).unwrap().follows = Some(Box::new(Follows {
        path: Some(track),
        ..Follows::default()
    }));
    let mut level = World::default();
    // Something in the level where the file's track is, by number.
    let _ = level.spawn("Bystander", Transform::default());
    let copy = linked(&mut level, vec![]);
    let made = level.graft(&file, lift, copy);
    let follows = level
        .get(made[&platform])
        .unwrap()
        .follows
        .as_ref()
        .unwrap();
    assert_eq!(follows.path, Some(made[&track]));
}

#[test]
fn a_copy_and_its_file_s_children_take_tags_and_code_too() {
    let (mut file, house) = house();
    file.get_mut(house).unwrap().tags = vec!["Building".into()];
    file.get_mut(house).unwrap().code = vec![crate::code::Component::new("Shop")];
    let door = file.get(house).unwrap().children()[0];
    file.get_mut(door).unwrap().tags = vec!["Door".into()];
    file.get_mut(door).unwrap().code = vec![crate::code::Component::new("Opens")];
    let mut level = World::default();
    let copy = linked(&mut level, vec![]);
    level.graft(&file, house, copy);
    let entity = level.get(copy).unwrap();
    assert_eq!(entity.tags, ["Building"]);
    assert_eq!(entity.code[0].module, "Shop");
    let child = level.get(entity.children()[0]).unwrap();
    assert_eq!(child.tags, ["Door"]);
    assert_eq!(child.code[0].module, "Opens");
    // A copy that came with tags of its own (a level from before tags
    // were a part) keeps them, as its own.
    let mut old = World::default();
    let copy = linked(&mut old, vec![]);
    old.get_mut(copy).unwrap().tags = vec!["Player".into()];
    old.graft(&file, house, copy);
    let entity = old.get(copy).unwrap();
    assert_eq!(entity.tags, ["Player"]);
    assert!(entity.link.as_ref().unwrap().own.contains(&Part::Tags));
}

#[test]
fn links_and_paths_inside_a_file_are_the_copy_s_own() {
    use crate::links::Link;
    let link = |to, method: &str| Link {
        from: "Button".into(),
        event: "Pressed".into(),
        to,
        module: "Door".into(),
        method: method.into(),
    };
    let mut file = World::default();
    let top = file.spawn("Button", Transform::default());
    let door = file.spawn_child(top, "Door", Transform::default());
    let outside = file.spawn("Outside", Transform::default());
    file.get_mut(top).unwrap().links = vec![link(door, "open"), link(outside, "open")];
    file.get_mut(door).unwrap().links = vec![link(top, "press")];
    file.get_mut(top).unwrap().follows = Some(Box::new(crate::paths::Follows {
        path: Some(door),
        ..Default::default()
    }));
    let mut level = World::default();
    // Its numbers aren't the file's.
    level.spawn("First", Transform::default());
    let copy = level.spawn("Copy", Transform::default());
    level.get_mut(copy).unwrap().link = Some(crate::copies::Link {
        file: "f".into(),
        own: vec![Part::Follows],
    });
    level.get_mut(copy).unwrap().follows = Some(Box::default());
    for _ in 0..2 {
        level.ungraft(copy);
        let made = level.graft(&file, top, copy);
        let entity = level.get(copy).unwrap();
        // The file's, once, to the copy's own door.
        assert_eq!(entity.links, [link(made[&door], "open")]);
        let follows = entity.follows.as_ref().unwrap();
        assert_eq!(follows.path, Some(made[&door]));
        let there = level.get(made[&door]).unwrap();
        assert_eq!(there.links, [link(copy, "press")]);
    }
}

#[test]
fn a_copy_hung_from_a_place_hangs_as_far_from_it_wherever_it_is() {
    use crate::joints::{Is, Joint};
    let mut file = World::default();
    let lamp = file.spawn("Lamp", Transform::at([1.0, 1.0]));
    file.get_mut(lamp).unwrap().joint = Some(Box::new(Joint {
        there: Some([1.0, 4.0]),
        ..Joint::new(Is::Rope)
    }));
    let mut world = World::default();
    let copy = world.spawn("Lamp", Transform::at([50.0, 20.0]));
    world.graft(&file, lamp, copy);
    let there = |world: &World| world.get(copy).unwrap().joint.as_ref().unwrap().there;
    assert_eq!(there(&world), Some([50.0, 23.0]));
    // One of its own stays where it was put.
    let own = world.get_mut(copy).unwrap();
    own.joint.as_mut().unwrap().there = Some([49.0, 25.0]);
    own.link = Some(Link {
        file: "Lamp".into(),
        own: vec![Part::Joint],
    });
    world.graft(&file, lamp, copy);
    assert_eq!(there(&world), Some([49.0, 25.0]));
}

#[test]
fn a_joint_to_what_s_inside_a_copy_is_joined_to_it_again_when_opened() {
    use crate::joints::{Is, Joint};
    let mut file = World::default();
    let cart = file.spawn("Cart", Transform::default());
    file.spawn_child(cart, "Seat", Transform::at([0.0, 1.0]));
    let axle = file.spawn_child(cart, "Axle", Transform::at([1.0, 0.0]));
    let wheel = file.spawn_child(axle, "Wheel", Transform::default());
    let mut world = World::default();
    let copy = world.spawn("Cart", Transform::at([5.0, 0.0]));
    let made = world.graft(&file, cart, copy);
    let rope = world.spawn("Rope", Transform::at([5.0, 3.0]));
    let joint = Joint {
        to: Some(made[&wheel]),
        there: Some([0.1, 0.2]),
        ..Joint::new(Is::Rope)
    };
    for id in [copy, rope] {
        world.get_mut(id).unwrap().joint = Some(Box::new(joint.clone()));
    }
    world.get_mut(copy).unwrap().link = Some(Link {
        file: "Cart".into(),
        own: vec![Part::Joint],
    });
    let joined = |world: &World, name: &str| {
        let (_, entity) = world.iter().find(|(_, e)| e.name == name).unwrap();
        let joint = entity.joint.as_deref().unwrap();
        assert!(joint.there == Some([0.1, 0.2]) && joint.down.is_empty());
        world.get(joint.to.unwrap()).unwrap().name.clone()
    };
    // Its file changed while the level's open.
    world.ungraft(copy);
    world.graft(&file, cart, copy);
    assert_eq!(joined(&world, "Rope"), "Wheel");
    // Saved and opened.
    let mut opened = crate::level::read(&crate::level::write(&world)).unwrap();
    let again = opened.copies()[0];
    opened.graft(&file, cart, again);
    assert_eq!(joined(&opened, "Cart"), "Wheel");
    assert_eq!(joined(&opened, "Rope"), "Wheel");
    // Gone from its file, it holds nothing.
    opened.ungraft(again);
    file.despawn(wheel);
    opened.graft(&file, cart, again);
    assert!(opened.get(again).unwrap().joint.as_ref().unwrap().off);
}
