use crate::code::{Component, Module, Signature, takes};
use crate::links::*;
use crate::world::{EntityId, Transform, World};

fn sig(name: &str, takes: &[&str]) -> Signature {
    Signature {
        name: name.to_string(),
        takes: takes.iter().map(|t| t.to_string()).collect(),
    }
}

fn modules() -> Vec<Module> {
    vec![
        Module {
            name: "Door".to_string(),
            file: "door.cas".to_string(),
            methods: vec![sig("open", &["Entity"]), sig("shut", &[])],
            events: vec![sig("Opened", &["int"])],
            ..Default::default()
        },
        Module {
            name: "Alarm".to_string(),
            file: "alarm.cas".to_string(),
            methods: vec![sig("ring", &["int"])],
            ..Default::default()
        },
    ]
}

fn entity_events() -> Vec<Signature> {
    vec![sig("Entered", &["Entity"]), sig("Landed", &[])]
}

fn link(from: &str, event: &str, to: EntityId, module: &str, method: &str) -> Link {
    Link {
        from: from.to_string(),
        event: event.to_string(),
        to,
        module: module.to_string(),
        method: method.to_string(),
    }
}

/// A zone and a door with Door and Alarm on it.
fn level() -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let zone = world.spawn("Zone", Transform::default());
    let door = world.spawn("Gate", Transform::default());
    world.get_mut(door).unwrap().code = vec![Component::new("Door"), Component::new("Alarm")];
    (world, zone, door)
}

fn said(world: &World, sender: EntityId, l: &Link) -> Option<String> {
    trouble(world, sender, l, &modules(), &entity_events())
}

#[test]
fn a_link_that_fits_has_no_trouble() {
    let (world, zone, door) = level();
    assert_eq!(
        said(&world, zone, &link(ENTITY, "Entered", door, "Door", "open")),
        None
    );
    assert_eq!(
        said(&world, door, &link("Door", "Opened", door, "Alarm", "ring")),
        None
    );
    assert_eq!(
        said(&world, zone, &link(ENTITY, "Landed", door, "Door", "shut")),
        None
    );
}

#[test]
fn each_broken_link_says_what_broke_and_how_to_fix_it() {
    let (mut world, zone, door) = level();
    let cases = [
        (
            link(ENTITY, "Pressed", door, "Door", "open"),
            "Zone's link Pressed → Door.open on Gate: an entity sends no event called Pressed. \
             Its events are `Entered` and `Landed`.",
        ),
        (
            link(ENTITY, "Entered", door, "Door", "close"),
            "Zone's link Entered → Door.close on Gate: Door has no method called close (its \
             methods are `open` and `shut`). Choose another, or write `method close(Entity who)` \
             in door.cas.",
        ),
        (
            link(ENTITY, "Entered", door, "Door", "shut"),
            "Zone's link Entered → Door.shut on Gate: Entered carries an `Entity`, but Door.shut \
             takes nothing. Write `method shut(Entity who)` in door.cas.",
        ),
        (
            link(ENTITY, "Entered", door, "Lamp", "on"),
            "Zone's link Entered → Lamp.on on Gate goes to Gate's Lamp component, which it no \
             longer has. Add one to Gate, or link to another.",
        ),
        (
            link("Door", "Opened", door, "Alarm", "ring"),
            "Zone's link Door.Opened → Alarm.ring on Gate is from its Door component, which it \
             no longer has. Add one, or remove the link.",
        ),
    ];
    for (l, words) in cases {
        assert_eq!(said(&world, zone, &l).as_deref(), Some(words));
    }
    // A module gone from the code, and a deleted entity.
    world
        .get_mut(door)
        .unwrap()
        .code
        .push(Component::new("Gone"));
    assert_eq!(
        said(&world, zone, &link(ENTITY, "Landed", door, "Gone", "x")).as_deref(),
        Some(
            "Zone's link Landed → Gone.x on Gate goes to Gone, which isn't in the game's code \
             any more (renamed or removed?). Remove the link, or make it again."
        )
    );
    world.despawn(door);
    assert_eq!(
        said(&world, zone, &link(ENTITY, "Landed", door, "Door", "shut")).as_deref(),
        Some(
            "Zone's link Landed → Door.shut on (deleted) goes to an entity that's been deleted. \
             Link it to another entity, or remove it."
        )
    );
}

#[test]
fn what_a_method_or_event_takes_is_read_from_its_type() {
    assert_eq!(takes("method int(int a, Entity who)"), ["int", "Entity"]);
    assert_eq!(takes("event()"), Vec::<String>::new());
    assert_eq!(takes("event(int times)"), ["int"]);
    assert_eq!(
        takes("async method(Array(int) list, Map(string, int) m)"),
        ["Array(int)", "Map(string, int)"]
    );
    assert_eq!(
        takes("method K(Blueprint(Component) K)"),
        ["Blueprint(Component)"]
    );
    assert_eq!(takes("nonsense"), Vec::<String>::new());
}
