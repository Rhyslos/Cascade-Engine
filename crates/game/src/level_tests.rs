use crate::level::*;
use crate::world::*;
use proptest::prelude::*;

fn sample() -> World {
    let mut world = World::default();
    let knight = world.spawn("Knight", Transform::at([2.0, -0.5]));
    world.get_mut(knight).unwrap().look = Some(Look {
        tint: [1.0, 0.5, 0.25, 1.0],
        palette: Some("Frozen".into()),
        ..Look::new("knight")
    });
    world.spawn_child(
        knight,
        "Sword",
        Transform {
            rotation: 0.1,
            scale: 0.5,
            flip_x: true,
            ..Transform::at([0.4, 0.3])
        },
    );
    world.spawn("Tree", Transform::at([-3.0, 1.0]));
    world
}

/// Every entity's name, place, look and parent's name, in order.
fn summary(world: &World) -> Vec<(String, Transform, Option<Look>, Option<String>)> {
    world
        .iter_placed()
        .map(|(_, local, e)| {
            let parent = e
                .parent()
                .and_then(|p| world.get(p))
                .map(|p| p.name.clone());
            (e.name.clone(), *local, e.look.clone(), parent)
        })
        .collect()
}

#[test]
fn a_level_reads_back_as_it_was_written() {
    let world = sample();
    let read_back = read(&write(&world)).unwrap();
    assert_eq!(summary(&read_back), summary(&world));
}

#[test]
fn numbers_are_written_plainly_and_what_is_as_made_is_left_out() {
    let text = write(&sample());
    assert!(text.contains("rotation = 0.1\n"), "{text}");
    assert!(text.contains("format = 2"));
    // The tree is unturned, as made: none of that is written.
    let tree = &text[text.find("\"Tree\"").unwrap()..];
    assert!(
        !tree.contains("rotation") && !tree.contains("scale"),
        "{tree}"
    );
}

#[test]
fn parents_come_before_their_children() {
    let mut world = World::default();
    let child = world.spawn("Child", Transform::default());
    let parent = world.spawn("Parent", Transform::default());
    world.set_parent(child, Some(parent)).unwrap();
    let text = write(&world);
    assert!(text.find("Parent").unwrap() < text.find("Child").unwrap());
    let read_back = read(&text).unwrap();
    assert_eq!(summary(&read_back)[1].3.as_deref(), Some("Parent"));
}

#[test]
fn an_empty_level_is_fine() {
    assert!(read("format = 1\n").unwrap().is_empty());
    assert!(read(&write(&World::default())).unwrap().is_empty());
}

#[test]
fn damaged_levels_are_refused_saying_why() {
    for (text, why) in [
        ("", "format"),
        ("format = 3\n", "newer"),
        ("format = 1\n[[entity]]\nname = \"A\"\n", "position"),
        (
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\nparent = 5\n",
            "isn't in the level",
        ),
        (
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\nparent = 0\n",
            "grandparent",
        ),
        (
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [nan, 0.0]\n",
            "number",
        ),
        (
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [1e300, 0.0]\n",
            "number",
        ),
        (
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\nspeed = 3\n",
            "speed",
        ),
    ] {
        let error = read(text).expect_err(text);
        assert!(error.0.contains(why), "{text:?}: {error}");
    }
}

#[test]
fn two_entities_that_are_each_others_parent_are_refused() {
    let text = "format = 1\n\
        [[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\nparent = 1\n\
        [[entity]]\nname = \"B\"\nposition = [0.0, 0.0]\nparent = 0\n";
    assert!(read(text).unwrap_err().0.contains("grandparent"));
}

proptest! {
    #[test]
    fn any_text_is_read_or_refused_never_a_crash(text in ".{0,400}") {
        let _ = read(&text);
    }

    #[test]
    fn a_damaged_real_level_is_read_or_refused(cut in 0usize..400, junk in "[\\[\\]=\"a-z0-9., \n]{0,20}") {
        let text = write(&sample());
        let cut = text.char_indices().map(|(i, _)| i).nth(cut).unwrap_or(text.len());
        let _ = read(&format!("{}{junk}{}", &text[..cut], &text[cut..]));
    }

    #[test]
    fn any_world_reads_back(places in prop::collection::vec((-1e6f32..1e6, -1e6f32..1e6, -10f32..10.0), 0..20)) {
        let mut world = World::default();
        let mut last = None;
        for (n, (x, y, r)) in places.iter().enumerate() {
            let local = Transform { rotation: *r, ..Transform::at([*x, *y]) };
            let id = match last {
                Some(parent) if n % 3 == 1 => world.spawn_child(parent, &format!("E{n}"), local),
                _ => world.spawn(&format!("E{n}"), local),
            };
            last = Some(id);
        }
        let read_back = read(&write(&world)).unwrap();
        let mut a: Vec<_> = summary(&world).into_iter().map(|s| format!("{s:?}")).collect();
        let mut b: Vec<_> = summary(&read_back).into_iter().map(|s| format!("{s:?}")).collect();
        a.sort();
        b.sort();
        prop_assert_eq!(a, b);
    }
}

#[test]
fn a_look_s_piece_is_saved_and_read_back_and_left_out_when_whole() {
    let mut world = World::default();
    let a = world.spawn("Knight", Transform::default());
    let b = world.spawn("Tree", Transform::default());
    world.get_mut(a).unwrap().look = Some(Look {
        piece: Some("knight 3".to_string()),
        ..Look::new("0123456789abcdef")
    });
    world.get_mut(b).unwrap().look = Some(Look::new("tree"));
    let text = write(&world);
    assert!(text.contains("piece = \"knight 3\""), "{text}");
    assert_eq!(text.matches("piece").count(), 1);
    let read_back = read(&text).unwrap();
    let looks: Vec<Option<String>> = read_back
        .iter()
        .map(|(_, e)| e.look.as_ref().and_then(|l| l.piece.clone()))
        .collect();
    assert_eq!(looks, vec![Some("knight 3".to_string()), None]);
}

#[test]
fn a_tile_map_is_saved_and_read_back() {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::default());
    let mut map = crate::tiles::TileMap::new("0123456789abcdef", [16, 16]);
    map.set((0, 0), Some("grass 1"));
    map.set((-1, 2), Some("stone 2"));
    world.get_mut(id).unwrap().tiles = Some(Box::new(map.clone()));
    let text = write(&world);
    assert!(text.contains("cells"), "{text}");
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.tiles.as_deref(), Some(&map));
    let damaged = text.replace("cells = [[", "cells = [[9, 9, 7], [");
    assert!(read(&damaged).unwrap_err().to_string().contains("tile map"));
}

#[test]
fn a_tile_map_with_a_file_keeps_its_cells_in_the_level() {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::default());
    let mut map = crate::tiles::TileMap::new("0123456789abcdef", [16, 16]);
    map.set((0, 0), Some("grass 1"));
    map.file = "fedcba9876543210".into();
    world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    let text = write(&world);
    assert!(text.contains("fedcba9876543210"), "{text}");
    assert!(
        text.contains("grass 1") && !text.contains("picture"),
        "{text}"
    );
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    let map = entity.tiles.as_deref().unwrap();
    assert_eq!(map.file, "fedcba9876543210");
    assert_eq!(map.get((0, 0)), Some("grass 1"));
    assert!(!map.cells_in_file);
    // An older level kept them in the file.
    let older = read(&text.replace("format = 2", "format = 1")).unwrap();
    let (_, entity) = older.iter().next().unwrap();
    assert!(entity.tiles.as_deref().unwrap().cells_in_file);
    let neither = text.replace("file = \"fedcba9876543210\"", "");
    assert!(read(&neither).unwrap_err().to_string().contains("neither"));
}

#[test]
fn the_old_test_slime_is_read_as_no_picture() {
    let text = "format = 1\n\n[[entity]]\nname = \"Slime\"\nposition = [0.0, 0.0]\nlook = { picture = \"slime\", tint = [1.0, 1.0, 1.0, 1.0] }\n";
    let world = read(text).unwrap();
    let (_, slime) = world.iter().next().unwrap();
    assert_eq!(slime.look.as_ref().unwrap().picture, NO_PICTURE);
}

#[test]
fn a_look_s_clips_are_kept_but_not_when_they_started() {
    use crate::clips::{Facing, Playing};
    let mut world = World::default();
    let id = world.spawn("Walker", Transform::at([0.0, 0.0]));
    world.get_mut(id).unwrap().look = Some(Look {
        clips: Some(Playing {
            look: Some("Red".to_string()),
            facing: Facing::Down,
            started: 3.0,
            ..Playing::new("01ABC", "Walk")
        }),
        ..Look::new(NO_PICTURE)
    });
    let text = write(&world);
    assert!(text.contains("clip = \"Walk\""), "{text}");
    let read_back = read(&text).unwrap();
    let playing = read_back
        .iter()
        .next()
        .unwrap()
        .1
        .look
        .clone()
        .unwrap()
        .clips
        .unwrap();
    assert_eq!(
        playing,
        Playing {
            look: Some("Red".to_string()),
            facing: Facing::Down,
            ..Playing::new("01ABC", "Walk")
        }
    );
}

#[test]
fn colliders_are_saved_and_read_back() {
    use crate::colliders::{Collider, Shape};
    let mut world = World::default();
    let crate_box = world.spawn("Crate", Transform::default());
    world.get_mut(crate_box).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.5, 0.75],
        offset: [0.0, 0.375],
    }));
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().collider = Some(Collider {
        shape: Shape::Tiles,
        one_way: true,
        layers: 0b1000_0000_0000_0101,
        carries: true,
        turns: false,
        rounded: 0.0,
        never: vec!["Ghost".into()],
        on: true,
        surface: None,
        walked_over: Vec::new(),
    });
    let hill = world.spawn("Hill", Transform::default());
    world.get_mut(hill).unwrap().collider = Some(Collider::solid(Shape::Line {
        points: vec![[-1.0, 0.0], [0.5, 0.75], [2.0, 0.0]],
    }));
    let cloud = world.spawn("Cloud", Transform::default());
    world.get_mut(cloud).unwrap().collider = Some(Collider {
        turns: true,
        rounded: 0.25,
        on: false,
        ..Collider::solid(crate::colliders::NEW_BOX)
    });
    let text = write(&world);
    assert!(
        text.contains(
            "[entity.collider]
line = [[-1.0, 0.0], [0.5, 0.75], [2.0, 0.0]]
"
        ),
        "{text}"
    );
    assert!(
        text.contains("[entity.collider]\nsize = [1.5, 0.75]\noffset = [0.0, 0.375]\n"),
        "{text}"
    );
    assert!(
        text.contains(
            "[entity.collider]\ntiles = true\nnever = [\"Ghost\"]\none_way = true\nlayers = [1, 3, 16]\ncarries = true\n"
        ),
        "{text}"
    );
    let colliders: Vec<_> = read(&text)
        .unwrap()
        .iter()
        .map(|(_, e)| e.collider.clone())
        .collect();
    let written: Vec<_> = world.iter().map(|(_, e)| e.collider.clone()).collect();
    assert_eq!(colliders, written);
}

#[test]
fn damaged_colliders_are_refused_saying_why() {
    let level = |collider: &str| {
        read(&format!(
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\ncollider = {collider}\n"
        ))
    };
    assert!(level("{ size = [1.0, 1.0], offset = [0.0, 0.0] }").is_ok());
    for (bad, why) in [
        ("{ size = [1.0, 1.0] }", "no offset"),
        ("{ tiles = true, layers = [0] }", "layer 0"),
        ("{ tiles = true, layers = [17] }", "layer 17"),
        ("{ offset = [0.0, 0.0] }", "no size"),
        (
            "{ size = [-1.0, 1.0], offset = [0.0, 0.0] }",
            "smaller than nothing",
        ),
        ("{ size = [1e9, 1.0], offset = [0.0, 0.0] }", "bigger than"),
        ("{ tiles = true, size = [1.0, 1.0] }", "its tiles and a box"),
        ("{ line = [[0.0, 0.0]] }", "has 1 points"),
        ("{ line = [[0.0, 0.0], [1e9, 0.0]] }", "farther than"),
        (
            "{ line = [[0.0, 0.0], [1.0, 0.0]], size = [1.0, 1.0] }",
            "a line and a box",
        ),
        (
            "{ size = [1.0, 1.0], offset = [0.0, 0.0], round = true }",
            "unknown field",
        ),
    ] {
        let error = level(bad).unwrap_err().0;
        assert!(error.contains(why), "{bad}: {error}");
    }
}

#[test]
fn zones_are_saved_and_read_back_and_damaged_ones_refused() {
    use crate::zones::{Zone, ZoneShape};
    let mut world = World::default();
    let door = world.spawn("Door zone", Transform::default());
    world.get_mut(door).unwrap().zone = Some(Zone::default());
    let pit = world.spawn("Pit", Transform::default());
    world.get_mut(pit).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box {
            size: [4.0, 0.5],
            offset: [0.0, -0.25],
        },
        layers: 0b110,
        zones: false,
        area: None,
    });
    let pool = world.spawn("Pool", Transform::default());
    world.get_mut(pool).unwrap().zone = Some(Zone {
        shape: ZoneShape::Circle {
            radius: 1.5,
            offset: [0.0, 0.5],
        },
        layers: 1,
        zones: true,
        area: None,
    });
    let cave = world.spawn("Cave", Transform::default());
    world.get_mut(cave).unwrap().zone = Some(Zone {
        shape: ZoneShape::Freeform {
            points: vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [1.0, 1.0], [0.0, 2.0]],
        },
        layers: 1,
        zones: false,
        area: None,
    });
    let blank = world.spawn("To draw", Transform::default());
    world.get_mut(blank).unwrap().zone = Some(Zone {
        shape: ZoneShape::Freeform { points: vec![] },
        layers: 1,
        zones: false,
        area: None,
    });
    let text = write(&world);
    for written in [
        "[entity.zone]\nsize = [2.0, 2.0]\noffset = [0.0, 1.0]\n",
        "[entity.zone]\nsize = [4.0, 0.5]\noffset = [0.0, -0.25]\nlayers = [2, 3]\n",
        "[entity.zone]\nradius = 1.5\noffset = [0.0, 0.5]\n",
        "[entity.zone]\npoints = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [1.0, 1.0], [0.0, 2.0]]\n",
        "[entity.zone]\npoints = []\n",
    ] {
        assert!(text.contains(written), "{written}\n{text}");
    }
    let zones: Vec<_> = read(&text)
        .unwrap()
        .iter()
        .map(|(_, e)| e.zone.clone())
        .collect();
    let written: Vec<_> = world.iter().map(|(_, e)| e.zone.clone()).collect();
    assert_eq!(zones, written);
    let level = |zone: &str| {
        read(&format!(
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\nzone = {zone}\n"
        ))
    };
    assert!(level("{ size = [1.0, 1.0], offset = [0.0, 0.0] }").is_ok());
    for (bad, why) in [
        ("{ size = [1.0, 1.0] }", "no offset"),
        ("{ radius = 1.0 }", "no offset"),
        (
            "{ size = [-1.0, 1.0], offset = [0.0, 0.0] }",
            "smaller than nothing",
        ),
        ("{ size = [1e9, 1.0], offset = [0.0, 0.0] }", "bigger than"),
        (
            "{ radius = -1.0, offset = [0.0, 0.0] }",
            "smaller than nothing",
        ),
        (
            "{ size = [1.0, 1.0], radius = 1.0, offset = [0.0, 0.0] }",
            "one shape",
        ),
        ("{ offset = [0.0, 0.0] }", "one shape"),
        ("{ points = [[0.0, 0.0], [1.0, 0.0]] }", "at least 3 points"),
        (
            "{ points = [[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]] }",
            "crosses",
        ),
        (
            "{ points = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]] }",
            "one line",
        ),
        (
            "{ points = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], offset = [0.0, 0.0] }",
            "no offset",
        ),
        (
            "{ size = [1.0, 1.0], offset = [0.0, 0.0], layers = [17] }",
            "zone is on layer 17",
        ),
        (
            "{ size = [1.0, 1.0], offset = [0.0, 0.0], once = true }",
            "unknown field",
        ),
    ] {
        let error = level(bad).unwrap_err().0;
        assert!(error.contains(why), "{bad}: {error}");
    }
}

#[test]
fn cameras_are_saved_with_what_they_follow_and_stay_inside_by_number() {
    use crate::cameras::Camera;
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let hero = world.spawn("Hero", Transform::at([1.0, 2.0]));
    let cam = world.spawn("Camera", Transform::at([1.0, 2.0]));
    world.get_mut(cam).unwrap().camera = Some(Box::new(Camera {
        active: true,
        follows: Some(hero),
        dead_zone: [1.5, 0.5],
        smoothing: 0.25,
        stay_inside: Some(ground),
        areas: false,
        offset: [0.0, 0.0],
    }));
    let text = write(&world);
    assert!(
        text.contains(
            "[entity.camera]\nactive = true\nfollows = 1\ndead_zone = [1.5, 0.5]\nsmoothing = 0.25\nstay_inside = 0\n"
        ),
        "{text}"
    );
    let read_back = read(&text).unwrap();
    let (cam2, entity) = read_back.iter().find(|(_, e)| e.camera.is_some()).unwrap();
    let camera = entity.camera.as_deref().unwrap();
    assert_eq!(read_back.get(camera.follows.unwrap()).unwrap().name, "Hero");
    assert_eq!(
        read_back.get(camera.stay_inside.unwrap()).unwrap().name,
        "Ground"
    );
    assert_eq!(
        (camera.dead_zone, camera.smoothing, camera.active),
        ([1.5, 0.5], 0.25, true)
    );
    assert_ne!(cam2, camera.follows.unwrap());
    // An offset is kept too.
    world
        .get_mut(cam)
        .unwrap()
        .camera
        .as_deref_mut()
        .unwrap()
        .offset = [-3.0, 1.0];
    let back = read(&write(&world)).unwrap();
    let (_, entity) = back.iter().find(|(_, e)| e.camera.is_some()).unwrap();
    assert_eq!(entity.camera.as_deref().unwrap().offset, [-3.0, 1.0]);
    // Damaged: a missing entity, or numbers out of range, say why.
    for (bad, why) in [
        (
            "{ follows = 7, dead_zone = [1.0, 1.0], smoothing = 0.2 }",
            "isn't in the level",
        ),
        ("{ dead_zone = [-1.0, 1.0], smoothing = 0.2 }", "below 0"),
        ("{ dead_zone = [1.0, 1.0], smoothing = 99.0 }", "over 10"),
    ] {
        let error = read(&format!(
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\ncamera = {bad}\n"
        ))
        .unwrap_err()
        .0;
        assert!(error.contains(why), "{bad}: {error}");
    }
}

#[test]
fn links_made_in_the_editor_are_saved_on_the_sender_by_number() {
    use crate::links::{ENTITY, Link};
    let mut world = World::default();
    let zone = world.spawn("Zone", Transform::default());
    let door = world.spawn("Door", Transform::at([3.0, 0.0]));
    world.get_mut(zone).unwrap().links = vec![Link {
        from: ENTITY.to_string(),
        event: "Entered".to_string(),
        to: door,
        module: "Door".to_string(),
        method: "open".to_string(),
    }];
    world.get_mut(door).unwrap().links = vec![Link {
        from: "Door".to_string(),
        event: "Opened".to_string(),
        to: door,
        module: "Alarm".to_string(),
        method: "ring".to_string(),
    }];
    let text = write(&world);
    assert!(
        text.contains(
            "[[entity.sends]]\nevent = \"Entered\"\nto = 1\nmodule = \"Door\"\nmethod = \"open\"\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("event = \"Opened\"\nof = \"Door\"\nto = 1\n"),
        "{text}"
    );
    // A link kept from before an event was renamed hears it still.
    let old = text.replacen("event = \"Entered\"", "event = \"ClipEnded\"", 1);
    let old = read(&old).unwrap();
    let mut heard = old.iter().flat_map(|(_, e)| &e.links);
    assert!(heard.any(|l| l.from == ENTITY && l.event == "AnimationEnded"));
    let read_back = read(&text).unwrap();
    let find = |name: &str| read_back.iter().find(|(_, e)| e.name == name).unwrap();
    let (door2, d) = find("Door");
    let (_, z) = find("Zone");
    assert_eq!(z.links.len(), 1);
    assert_eq!(z.links[0].from, ENTITY);
    assert_eq!(z.links[0].to, door2);
    assert_eq!(
        (
            d.links[0].from.as_str(),
            d.links[0].event.as_str(),
            d.links[0].to
        ),
        ("Door", "Opened", door2)
    );
    assert_eq!(write(&read_back), text);
    // Damaged: a missing entity, or nothing named, say why.
    for (bad, why) in [
        (
            "{ event = \"Entered\", to = 7, module = \"Door\", method = \"open\" }",
            "goes to entity 7, which isn't in the level",
        ),
        (
            "{ event = \"\", to = 0, module = \"Door\", method = \"open\" }",
            "no event, module or method named",
        ),
        (
            "{ event = \"Entered\", to = 0, module = \"Door\" }",
            "method",
        ),
    ] {
        let error = read(&format!(
            "format = 1\n[[entity]]\nname = \"A\"\nposition = [0.0, 0.0]\nsends = [{bad}]\n"
        ))
        .unwrap_err()
        .0;
        assert!(error.contains(why), "{bad}: {error}");
    }
}

#[test]
fn categories_are_saved_in_order_with_each_top_entity_s() {
    let mut world = World::default();
    world.categories = vec!["Enemies".to_string(), "Empty".to_string()];
    let slime = world.spawn("Slime", Transform::default());
    world.get_mut(slime).unwrap().category = Some("Enemies".to_string());
    let eye = world.spawn_child(slime, "Eye", Transform::default());
    // A child's category, or one the level doesn't have, isn't written.
    world.get_mut(eye).unwrap().category = Some("Enemies".to_string());
    let rock = world.spawn("Rock", Transform::default());
    world.get_mut(rock).unwrap().category = Some("Gone".to_string());
    let text = write(&world);
    assert!(
        text.starts_with("format = 2\ncategories = [\"Enemies\", \"Empty\"]\n"),
        "{text}"
    );
    assert_eq!(text.matches("category = ").count(), 1, "{text}");
    let back = read(&text).unwrap();
    assert_eq!(back.categories, ["Enemies", "Empty"]);
    let (_, slime) = back.iter().find(|(_, e)| e.name == "Slime").unwrap();
    assert_eq!(slime.category.as_deref(), Some("Enemies"));
    assert_eq!(write(&back), text);
    for bad in ["categories = [\"\"]", "categories = [\"A\", \"A\"]"] {
        let error = read(&format!("format = 1\n{bad}\n")).unwrap_err().0;
        assert!(error.contains("empty name or one twice"), "{bad}: {error}");
    }
}

#[test]
fn tags_are_kept_each_once_and_blank_ones_left_out() {
    let mut world = sample();
    let knight = world.iter().next().unwrap().0;
    world.get_mut(knight).unwrap().tags = vec!["Enemy".into(), "Flying".into()];
    let text = write(&world);
    assert!(text.contains("tags = [\"Enemy\", \"Flying\"]"), "{text}");
    let back = read(&text).unwrap();
    assert_eq!(back.iter().next().unwrap().1.tags, ["Enemy", "Flying"]);
    let messy = text.replace(
        "tags = [\"Enemy\", \"Flying\"]",
        "tags = [\"Enemy\", \"\", \"Enemy\", \"  \"]",
    );
    let back = read(&messy).unwrap();
    assert_eq!(back.iter().next().unwrap().1.tags, ["Enemy"]);
    // Nobody else has any: none is written.
    assert_eq!(text.matches("tags =").count(), 1);
}

#[test]
fn a_projectile_is_kept_and_nonsense_is_refused() {
    let mut world = sample();
    let knight = world.iter().next().unwrap().0;
    world.get_mut(knight).unwrap().projectile = Some(Box::new(crate::projectiles::Projectile {
        speed: 30.0,
        range: 0.0,
        stops_on_walls: false,
        ..crate::projectiles::Projectile::default()
    }));
    let text = write(&world);
    assert!(text.contains("[entity.projectile]"), "{text}");
    let back = read(&text).unwrap();
    let projectile = back.iter().next().unwrap().1.projectile.clone().unwrap();
    assert_eq!(
        (
            projectile.speed,
            projectile.range,
            projectile.stops_on_walls,
            projectile.stops_on_things
        ),
        (30.0, 0.0, false, true)
    );
    assert!(read(&text.replace("speed = 30", "speed = -3")).is_err());
    assert!(read(&text.replace("speed = 30", "speed = 99999999")).is_err());
}

#[test]
fn a_level_from_before_the_rename_still_reads_its_shots_as_projectiles() {
    let mut world = sample();
    let knight = world.iter().next().unwrap().0;
    world.get_mut(knight).unwrap().projectile =
        Some(Box::new(crate::projectiles::Projectile::default()));
    let old = write(&world).replace("[entity.projectile]", "[entity.shot]");
    let back = read(&old).unwrap();
    assert!(back.iter().next().unwrap().1.projectile.is_some());
    assert_eq!(
        crate::copies::Part::named("shot"),
        Some(crate::copies::Part::Projectile)
    );
}

#[test]
fn a_skeleton_is_kept_by_its_files_key() {
    let mut world = World::default();
    let id = world.spawn("Soldier", Transform::default());
    world.get_mut(id).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "a1b2c3".to_string(),
        ..Default::default()
    }));
    let text = write(&world);
    assert!(text.contains("[entity.skeleton]"), "{text}");
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.skeleton.as_deref().unwrap().file, "a1b2c3");
}

#[test]
fn a_skeletons_clip_is_kept_and_left_out_when_none() {
    let mut world = World::default();
    let id = world.spawn("Soldier", Transform::default());
    world.get_mut(id).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "a1b2c3".to_string(),
        clip: Some("Walk".to_string()),
        ..Default::default()
    }));
    let text = write(&world);
    assert!(text.contains("clip = \"Walk\""), "{text}");
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(
        entity.skeleton.as_deref().unwrap().clip.as_deref(),
        Some("Walk")
    );
    world
        .get_mut(id)
        .unwrap()
        .skeleton
        .as_deref_mut()
        .unwrap()
        .clip = None;
    assert!(!write(&world).contains("clip ="));
}

#[test]
fn a_projectiles_layers_and_one_way_are_kept() {
    let mut world = World::default();
    let id = world.spawn("Bullet", Transform::default());
    world.get_mut(id).unwrap().projectile = Some(Box::new(crate::projectiles::Projectile {
        layers: 0b110,
        one_way: crate::rays::OneWay::Never,
        ..Default::default()
    }));
    let text = write(&world);
    assert!(text.contains("hits_layers = [2, 3]"), "{text}");
    assert!(text.contains("one_way = \"never\""), "{text}");
    let back = read(&text).unwrap();
    let projectile = back.iter().next().unwrap().1.projectile.clone().unwrap();
    assert_eq!(
        (projectile.layers, projectile.one_way),
        (0b110, crate::rays::OneWay::Never)
    );
    // Made as it was: every layer, as solid, nothing written.
    let mut plain = World::default();
    let id = plain.spawn("Bullet", Transform::default());
    plain.get_mut(id).unwrap().projectile = Some(Default::default());
    let text = write(&plain);
    assert!(
        !text.contains("hits_layers") && !text.contains("one_way"),
        "{text}"
    );
    assert!(read(&text.replace("speed", "one_way = \"sideways\"\nspeed")).is_err());
}

#[test]
fn hidden_and_a_flash_are_kept_and_left_out_when_as_made() {
    let mut world = World::default();
    let id = world.spawn("Soldier", Transform::default());
    let entity = world.get_mut(id).unwrap();
    entity.look = Some(crate::world::Look::new("soldier"));
    let text = write(&world);
    assert!(
        !text.contains("hidden") && !text.contains("flash"),
        "{text}"
    );
    let entity = world.get_mut(id).unwrap();
    entity.hidden = true;
    entity.look.as_mut().unwrap().flash = [1.0, 1.0, 1.0, 0.5];
    let text = write(&world);
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert!(entity.hidden);
    assert_eq!(entity.look.as_ref().unwrap().flash, [1.0, 1.0, 1.0, 0.5]);
}

#[test]
fn text_in_the_world_is_kept_and_nonsense_refused() {
    let mut world = World::default();
    let id = world.spawn("Damage", Transform::default());
    world.get_mut(id).unwrap().text = Some(Box::new(crate::texts::Text::default()));
    let text = write(&world);
    assert!(
        text.contains("[entity.text]") && text.contains("words = \"Words\""),
        "{text}"
    );
    assert!(
        !text.contains("size") && !text.contains("colour") && !text.contains("offset"),
        "{text}"
    );
    world.get_mut(id).unwrap().text = Some(Box::new(crate::texts::Text {
        words: "12".into(),
        size: 16.0,
        colour: [1.0, 0.85, 0.3, 1.0],
        offset: [0.0, 1.5],
    }));
    let back = read(&write(&world)).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(
        entity.text.as_deref(),
        Some(&crate::texts::Text {
            words: "12".into(),
            size: 16.0,
            colour: [1.0, 0.85, 0.3, 1.0],
            offset: [0.0, 1.5],
        })
    );
    let written = write(&world);
    assert!(read(&written.replace("size = 16", "size = 0")).is_err());
    assert!(read(&written.replace("size = 16", "size = 99999")).is_err());
}

#[test]
fn a_level_s_music_is_saved_and_read_back_and_left_out_when_none() {
    let mut world = World::default();
    assert!(!write(&world).contains("music"));
    world.music = Some(LevelMusic {
        sound: "Battle".into(),
        volume: 0.6,
    });
    let text = write(&world);
    assert!(
        text.contains("[music]\nsound = \"Battle\"\nvolume = 0.6\n"),
        "{text}"
    );
    assert_eq!(read(&text).unwrap().music, world.music);
    // The volume is 1 unless given, and kept between silent and twice as loud.
    let read_in = read("format = 1\nmusic = { sound = \"Calm\" }\n").unwrap();
    assert_eq!(read_in.music.unwrap().volume, 1.0);
    let loud = read("format = 1\nmusic = { sound = \"Calm\", volume = 9 }\n").unwrap();
    assert_eq!(loud.music.unwrap().volume, LevelMusic::LOUDEST);
}

#[test]
fn a_level_whose_music_is_not_a_sound_s_name_is_refused_saying_why() {
    let why = read("format = 1\nmusic = { sound = \"2 drums\" }\n").unwrap_err();
    assert!(why.to_string().contains("isn't a sound's name"), "{why}");
}

#[test]
fn an_effect_is_kept_by_its_files_key() {
    let mut world = World::default();
    let id = world.spawn("Torch", Transform::default());
    world.get_mut(id).unwrap().effect = Some("e1f2".to_string());
    let text = write(&world);
    assert!(text.contains("[entity.effect]"), "{text}");
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.effect.as_deref(), Some("e1f2"));
}

#[test]
fn the_level_s_own_code_is_kept_with_its_values_and_a_module_twice_is_refused() {
    let mut world = World::default();
    let mut day = crate::code::Component::new("DayNight");
    day.values
        .insert("length".to_string(), crate::code::Saved::Float(90.0));
    world.level_code.push(day);
    world.level_code.push(crate::code::Component::new("Prices"));
    let text = write(&world);
    assert!(text.contains("[[level_code]]"));
    let back = read(&text).unwrap();
    assert_eq!(back.level_code, world.level_code);
    let twice =
        "format = 1\n[[level_code]]\nmodule = \"Prices\"\n[[level_code]]\nmodule = \"Prices\"\n";
    assert!(read(twice).unwrap_err().0.contains("Prices twice"));
    let unnamed = "format = 1\n[[level_code]]\nmodule = \"\"\n";
    assert!(
        read(unnamed)
            .unwrap_err()
            .0
            .contains("the level has a component")
    );
}

#[test]
fn a_saved_entity_keeps_its_built_in_code_beside_its_entities() {
    let mut world = World::default();
    world.spawn("Slime", Transform::default());
    let code = "module Slime {\n    int hp: 3;\n}\nend\n";
    let text = write_with_built_in(&world, Some(code)).unwrap();
    assert_eq!(built_in(&text).unwrap().as_deref(), Some(code));
    assert_eq!(read(&text).unwrap().len(), 1, "its entities read as ever");
    assert_eq!(built_in(&write(&world)).unwrap(), None);
    let huge = write_with_built_in(&world, Some(&"x".repeat(MOST_BUILT_IN + 1))).unwrap();
    assert!(built_in(&huge).is_err());
    assert!(built_in("not = [ toml").is_err());
}

#[test]
fn how_an_entity_is_drawn_is_kept_and_left_out_when_not_said() {
    let mut world = World::default();
    let house = world.spawn("House", Transform::default());
    world.get_mut(house).unwrap().draw = Some(Box::new(crate::drawing::Draw {
        layer: Some("Background".into()),
        order: -3,
        sort_point: 1.5,
    }));
    world.spawn("Plain", Transform::default());
    let text = write(&world);
    assert!(
        text.contains("[entity.draw]") && text.contains("order = -3"),
        "{text}"
    );
    assert_eq!(text.matches("[entity.draw]").count(), 1);
    let back = read(&text).unwrap();
    let draws: Vec<_> = back.iter().map(|(_, e)| e.draw.clone()).collect();
    assert_eq!(draws, vec![world.get(house).unwrap().draw.clone(), None]);
    // An order past the most, or a sort point past the most, is refused.
    let far = text.replace("order = -3", "order = 99999");
    assert!(read(&far).is_err());
    let high = text.replace("sort_point = 1.5", "sort_point = 5000.0");
    assert!(read(&high).is_err());
}

#[test]
fn a_collider_of_tiles_keeps_its_floor_tiles() {
    let mut world = World::default();
    let room = world.spawn("Room", Transform::default());
    let entity = world.get_mut(room).unwrap();
    entity.tiles = Some(Box::new(crate::tiles::TileMap::new("tiles", [16, 16])));
    entity.collider = Some(crate::colliders::Collider {
        turns: false,
        rounded: 0.0,
        on: true,
        surface: None,
        walked_over: vec!["Grass".to_string(), "Path".to_string()],
        ..crate::colliders::Collider::solid(crate::colliders::Shape::Tiles)
    });
    let text = write(&world);
    assert!(
        text.contains("walked_over = [\"Grass\", \"Path\"]"),
        "{text}"
    );
    let back = read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(
        entity.collider.as_ref().unwrap().walked_over,
        ["Grass", "Path"]
    );
    // Renaming a tile renames it here too.
    let mut renames = std::collections::BTreeMap::new();
    renames.insert("Grass".to_string(), "Meadow".to_string());
    world.rename_pieces("tiles", &renames);
    let (_, entity) = world.iter().next().unwrap();
    assert_eq!(
        entity.collider.as_ref().unwrap().walked_over,
        ["Meadow", "Path"]
    );
}

#[test]
fn a_look_s_stretch_is_saved_and_read_back_and_left_out_when_none() {
    let mut world = World::default();
    let a = world.spawn("Bar", Transform::default());
    let b = world.spawn("Tree", Transform::default());
    world.get_mut(a).unwrap().look = Some(Look {
        stretch: [0.25, 2.0],
        ..Look::new("bar")
    });
    world.get_mut(b).unwrap().look = Some(Look::new("tree"));
    let text = write(&world);
    assert_eq!(text.matches("stretch").count(), 1, "{text}");
    let back = read(&text).unwrap();
    let stretches: Vec<[f32; 2]> = back
        .iter()
        .filter_map(|(_, e)| e.look.as_ref().map(|l| l.stretch))
        .collect();
    assert_eq!(stretches, [[0.25, 2.0], [1.0, 1.0]]);
    let wrong = text.replace("stretch = [0.25, 2.0]", "stretch = [-1.0, 2.0]");
    assert!(read(&wrong).is_err(), "{text}");
}

#[test]
fn a_look_s_cut_reads_back_and_one_nothing_wide_is_refused() {
    let mut world = World::default();
    let house = world.spawn("House", Transform::default());
    world.get_mut(house).unwrap().look = Some(Look {
        cut: Some([96, 32, 64, 80]),
        ..Look::new("town")
    });
    let written = write(&world);
    assert!(written.contains("cut = [96, 32, 64, 80]"), "{written}");
    let read_back = read(&written).unwrap();
    assert_eq!(summary(&read_back), summary(&world));
    assert!(read(&written.replace("cut = [96, 32, 64, 80]", "cut = [96, 32, 0, 80]")).is_err());
    assert!(read(&written.replace("cut = [96, 32, 64, 80]", "cut = [0, 0, 99999, 8]")).is_err());
    // Uncut, nothing is written.
    assert!(!write(&sample()).contains("cut"));
}

#[test]
fn a_saved_game_keeps_copies_whole_and_what_moves_where_it_was() {
    use crate::clips::Playing;
    let mut world = World::default();
    let top = world.spawn("Enemy", Transform::default());
    let arm = world.spawn_child(top, "Arm", Transform::at([1.0, 0.0]));
    world.get_mut(arm).unwrap().in_copy = true;
    let entity = world.get_mut(top).unwrap();
    entity.link = Some(crate::copies::Link::default());
    let mut look = Look::new("enemy");
    look.tint = [1.0, 0.0, 0.0, 1.0];
    look.clips = Some(Playing {
        started: 3.0,
        ..Playing::new("clips", "Die")
    });
    entity.look = Some(look);
    entity.projectile = Some(Box::new(crate::projectiles::Projectile {
        gone: 7.0,
        started: true,
        met: vec![arm],
        ..Default::default()
    }));
    entity.character = Some(Box::new(crate::character::Character {
        moving: [6.0, 9.0],
        rising: true,
        ..Default::default()
    }));
    entity.skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "bones".into(),
        started: 4.0,
        turns: [("Gun".to_string(), 30.0)].into(),
        pieces: [("Gun".to_string(), None)].into(),
        ..Default::default()
    }));
    // The level's own file has none of it: the copy is its file's.
    let level = read(&write(&world)).unwrap();
    assert_eq!(level.iter().count(), 1);

    let (text, order) = write_played(&world, 5.0).unwrap();
    let (mut back, ids) = read_numbered(&text).unwrap();
    assert_eq!((order.len(), ids.len()), (2, 2));
    let rules = crate::starting::Rules {
        looks: crate::look_files::Looks::default(),
        gravity: crate::world::GRAVITY,
        full_movement: false,
        materials: crate::materials::Materials::default(),
        steepest_slope: 50.0,
        drawing: Default::default(),
    };
    back.start_saved(&rules, 100.0, None);
    let (was, now) = (world.get(top).unwrap(), back.get(ids[0]).unwrap());
    assert!(now.link.is_none());
    assert_eq!(now.look.as_ref().unwrap().tint, [1.0, 0.0, 0.0, 1.0]);
    let clip = now.look.as_ref().unwrap().clips.as_ref().unwrap();
    assert_eq!(clip.started, 98.0, "two seconds in, still");
    assert_eq!(now.character, was.character);
    let flight = now.projectile.as_ref().unwrap();
    assert!((flight.gone, flight.started) == (7.0, true));
    assert_eq!(flight.met, [ids[1]]);
    let bones = now.skeleton.as_ref().unwrap();
    assert_eq!((bones.started, bones.turns["Gun"]), (99.0, 30.0));
    assert_eq!(bones.pieces["Gun"], None);
}

#[test]
fn what_couldn_t_be_opened_again_isn_t_written() {
    let mut world = World::default();
    let door = world.spawn("Door", Transform::at([f32::INFINITY, 0.0]));
    let why = write_with_built_in(&world, None).unwrap_err().0;
    assert_eq!(why, "Door's position isn't a number that fits");
    assert_eq!(write_played(&world, 0.0).unwrap_err().0, why);
    world.place_mut(door).unwrap().position = [0.0, 0.0];
    assert!(write_with_built_in(&world, None).is_ok());
}
