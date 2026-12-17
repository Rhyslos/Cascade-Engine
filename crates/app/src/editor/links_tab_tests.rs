use super::*;
use game::code::{CodeLink, Component, Module, Signature};
use game::world::Transform;

fn link(from: &str, event: &str, to: EntityId, module: &str, method: &str) -> Link {
    Link {
        from: from.to_string(),
        event: event.to_string(),
        to,
        module: module.to_string(),
        method: method.to_string(),
    }
}

/// A zone sending Entered to the gate's Door, and the gate's Door sending
/// Opened to its own Alarm.
fn level() -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let zone = world.spawn("Zone", Transform::default());
    let gate = world.spawn("Gate", Transform::default());
    world.get_mut(gate).unwrap().code = vec![Component::new("Door"), Component::new("Alarm")];
    world.get_mut(zone).unwrap().links = vec![link(ENTITY, "Entered", gate, "Door", "open")];
    world.get_mut(gate).unwrap().links = vec![link("Door", "Opened", gate, "Alarm", "ring")];
    (world, zone, gate)
}

fn checked() -> crate::code::Checked {
    let sig = |name: &str, takes: &[&str]| Signature {
        name: name.to_string(),
        takes: takes.iter().map(|t| t.to_string()).collect(),
    };
    crate::code::Checked {
        modules: vec![
            Module {
                name: "Door".to_string(),
                file: "door.cas".to_string(),
                methods: vec![sig("open", &["Entity"])],
                events: vec![sig("Opened", &["int"])],
                ..Default::default()
            },
            Module {
                name: "Alarm".to_string(),
                file: "door.cas".to_string(),
                methods: vec![sig("ring", &["int"])],
                ..Default::default()
            },
        ],
        entity_events: vec![sig("Entered", &["Entity"])],
        links: vec![
            CodeLink {
                event: "Landed".to_string(),
                from: "host".to_string(),
                from_name: Some("entity".to_string()),
                method: "landed".to_string(),
                module: Some("Alarm".to_string()),
                file: "door.cas".to_string(),
                line: 9,
                ..Default::default()
            },
            CodeLink {
                event: "Scored".to_string(),
                from: "game".to_string(),
                method: "cheer".to_string(),
                module: Some("Crowd".to_string()),
                file: "crowd.cas".to_string(),
                line: 3,
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

#[test]
fn an_entity_s_links_are_what_it_sends_and_what_its_components_hear() {
    let (world, zone, gate) = level();
    let sent: Vec<String> = sends(&world, zone)
        .into_iter()
        .map(|f| f.link.event)
        .collect();
    assert_eq!(sent, ["Entered"]);
    // The gate hears the zone's link and its own Door's.
    let heard: Vec<(EntityId, String)> = hears(&world, gate)
        .iter()
        .map(|f| (f.sender, f.link.event.clone()))
        .collect();
    assert_eq!(
        heard,
        [(zone, "Entered".to_string()), (gate, "Opened".to_string())]
    );
    assert!(hears(&world, zone).is_empty());
    assert_eq!(every(&world).len(), 2);
    // Links written in code show for the entity whose components wrote them.
    let checked = checked();
    let written: Vec<&str> = written_for(&checked.links, &world, gate)
        .iter()
        .map(|l| l.file.as_str())
        .collect();
    assert_eq!(written, ["door.cas"]);
    assert!(written_for(&checked.links, &world, zone).is_empty());
    assert_eq!(checked.links[0].event_written(), "entity.Landed");
    assert_eq!(checked.links[1].event_written(), "Scored");
}

#[test]
fn broken_links_are_counted_only_once_the_code_reads() {
    let (mut world, zone, gate) = level();
    let mut code = checked();
    assert_eq!(
        broken_now(&world, Some(&code), &|k: &str| Some(k.to_string())).len(),
        0
    );
    world.get_mut(zone).unwrap().links[0].method = "close".to_string();
    assert_eq!(
        broken_now(&world, Some(&code), &|k: &str| Some(k.to_string())).len(),
        1
    );
    let found = &sends(&world, zone)[0];
    assert!(
        broken(&world, found, Some(&code))
            .unwrap()
            .contains("Door has no method called close")
    );
    // Deleting the gate breaks both: the zone's goes nowhere, and the
    // gate's own is gone with it.
    world.despawn(gate);
    assert_eq!(
        broken_now(&world, Some(&code), &|k: &str| Some(k.to_string())).len(),
        1
    );
    // With mistakes in the code, or none checked yet, nothing is called
    // broken: what the code has isn't known.
    code.mistakes.push(crate::code::Mistake {
        file: "door.cas".to_string(),
        line: 1,
        words: "a mistake".to_string(),
    });
    assert_eq!(
        broken_now(&world, Some(&code), &|k: &str| Some(k.to_string())).len(),
        0
    );
    assert_eq!(
        broken_now(&world, None, &|k: &str| Some(k.to_string())).len(),
        0
    );
}

#[test]
fn what_an_entity_points_at_is_marked_when_it_s_gone() {
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    let ground = world.spawn("Ground", Transform::default());
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(game::cameras::Camera {
        follows: Some(hero),
        stay_inside: Some(ground),
        areas: false,
        ..game::cameras::Camera::default()
    }));
    world.get_mut(hero).unwrap().look = Some(game::world::Look::new("a1"));
    let files = |key: &str| (key == "a1").then(|| "hero.png".to_string());
    let shown = |world: &World, id| {
        points_at(world, id, &files)
            .iter()
            .map(|p| (p.what, p.name.clone(), p.gone))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shown(&world, cam),
        [
            ("Follows", "Hero".to_string(), false),
            ("Stays inside", "Ground".to_string(), false)
        ]
    );
    assert_eq!(
        shown(&world, hero),
        [("Picture", "hero.png".to_string(), false)]
    );
    assert_eq!(broken_now(&world, None, &files).len(), 0);
    // Each leads where it points, while it's there.
    let goes: Vec<Option<Goes>> = points_at(&world, cam, &files)
        .into_iter()
        .map(|p| p.goes)
        .collect();
    assert_eq!(goes, [Some(Goes::Entity(hero)), Some(Goes::Entity(ground))]);
    assert_eq!(
        points_at(&world, hero, &files)[0].goes,
        Some(Goes::File("a1".to_string()))
    );
    world.despawn(ground);
    world.get_mut(hero).unwrap().look = Some(game::world::Look::new("b2"));
    assert_eq!(
        shown(&world, cam)[1],
        ("Stays inside", "a deleted entity".to_string(), true)
    );
    assert_eq!(
        shown(&world, hero),
        [("Picture", "a missing file".to_string(), true)]
    );
    assert_eq!(broken_now(&world, None, &files).len(), 2);
    assert!(
        points_at(&world, hero, &files)[0].goes.is_none(),
        "a missing file leads nowhere"
    );
    // No picture yet points at nothing.
    world.get_mut(hero).unwrap().look = Some(game::world::Look::new(game::world::NO_PICTURE));
    assert!(shown(&world, hero).is_empty());
}

#[test]
fn the_form_offers_an_entity_s_events_and_only_methods_that_fit() {
    let (mut world, zone, gate) = level();
    world.get_mut(zone).unwrap().code = vec![Component::new("Door")];
    let code = checked();
    // Every entity's own events, then its components'.
    let events: Vec<String> = events_of(&world, zone, &code)
        .iter()
        .map(Sent::shown)
        .collect();
    assert_eq!(events, ["Entered(Entity)", "Door.Opened(int)"]);
    // Entered carries an Entity: only Door.open takes one; Opened carries
    // an int: only Alarm.ring.
    let entered = &events_of(&world, zone, &code)[0].event.takes;
    assert_eq!(
        fitting(&world, gate, entered, &code),
        [("Door".to_string(), "open".to_string())]
    );
    let opened = &events_of(&world, zone, &code)[1].event.takes;
    assert_eq!(
        fitting(&world, gate, opened, &code),
        [("Alarm".to_string(), "ring".to_string())]
    );
    assert!(fitting(&world, gate, &[], &code).is_empty());
    // A link goes to an entity with a component.
    let plain = world.spawn("Rock", Transform::default());
    let can: Vec<EntityId> = hearers(&world);
    assert!(can.contains(&gate) && can.contains(&zone) && !can.contains(&plain));
}

#[test]
fn the_watcher_pops_up_what_a_change_breaks_but_not_what_was_broken_already() {
    let (mut world, zone, gate) = level();
    let code = checked();
    let names = |k: &str| Some(k.to_string());
    world.get_mut(zone).unwrap().links[0].method = "close".to_string();
    let mut watch = Watch::default();
    // Broken as the level opens: marked, no pop-up.
    watch.take_in(broken_now(&world, Some(&code), &names));
    assert!(watch.marks(zone) && !watch.marks(gate));
    assert_eq!(watch.alert, None);
    // A change breaks the gate's own link: it pops up.
    world.get_mut(gate).unwrap().links[0].method = "buzz".to_string();
    watch.take_in(broken_now(&world, Some(&code), &names));
    assert_eq!(
        watch.alert,
        Some((gate, "Gate's link Door.Opened → Alarm.buzz".to_string()))
    );
    // Looking again changes nothing; fixing it takes the pop-up away.
    watch.take_in(broken_now(&world, Some(&code), &names));
    assert!(watch.alert.is_some());
    world.get_mut(gate).unwrap().links[0].method = "ring".to_string();
    watch.take_in(broken_now(&world, Some(&code), &names));
    assert_eq!(watch.alert, None);
    assert!(!watch.marks(gate));
    // Forgetting the level: the next look pops up nothing.
    watch.forget();
    world.get_mut(gate).unwrap().links[0].method = "buzz".to_string();
    watch.take_in(broken_now(&world, Some(&code), &names));
    assert_eq!(watch.alert, None);
}
