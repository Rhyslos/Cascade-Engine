use super::*;
use crate::world::Transform;

fn near(a: V3, b: V3) -> bool {
    length(along(a, b, -1.0)) < 1.0e-4
}

fn put(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn shaped(at: V3, is: Is3, size: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        ..In3d::at(at)
    }
}

#[test]
fn a_turn_goes_as_cas_has_it() {
    let turned = |degrees, v| Turn3::from_degrees(degrees).turn(v);
    // The rulebook's own: a quarter turn about up takes forward to right.
    assert_eq!(turned([0.0, 90.0, 0.0], [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
    let tilt = Turn3::about([1.0, 0.0, 0.0], 30.0);
    let spin = Turn3::about([0.0, 1.0, 0.0], 90.0);
    assert!(near(spin.then(&tilt).degrees(), [30.0, 90.0, 0.0]));
    assert!(near(tilt.then(&spin).degrees(), [0.0, 90.0, 30.0]));
    // About z, then x, then y.
    let each = [
        ([0.0, 0.0, 1.0], 10.0),
        ([1.0, 0.0, 0.0], 30.0),
        ([0.0, 1.0, 0.0], 60.0),
    ];
    let made = each
        .iter()
        .fold(Turn3::NONE, |t, (way, by)| Turn3::about(*way, *by).then(&t));
    assert!(
        near(made.degrees(), [30.0, 60.0, 10.0]),
        "{:?}",
        made.degrees()
    );
}

#[test]
fn degrees_come_back_as_the_same_turn() {
    let mut n = 7_u32;
    let mut next = || {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (n >> 16) as f32 % 360.0 - 180.0
    };
    for _ in 0..2_000 {
        let turn = Turn3::from_degrees([next(), next(), next()]);
        let again = Turn3::from_degrees(turn.degrees());
        for (a, b) in turn.0.iter().zip(again.0) {
            assert!(length(along(*a, b, -1.0)) < 2.0e-3, "{turn:?} {again:?}");
        }
        let [r, u, f] = turn.0;
        assert!(near(cross(r, u), f));
        assert!(near(turn.back(turn.turn([1.0, 2.0, 3.0])), [1.0, 2.0, 3.0]));
    }
    for up in [90.0, -90.0] {
        let turn = Turn3::from_degrees([up, 25.0, 0.0]);
        assert!(
            near(turn.degrees(), [up, 25.0, 0.0]),
            "{:?}",
            turn.degrees()
        );
    }
}

#[test]
fn every_shape_is_whole_and_faces_out() {
    for is in Is3::ALL {
        let made = is.triangles();
        // What it takes up, summed from its sides: a whole one's is over 0,
        // and what it should be.
        let mut room = 0.0;
        for each in &made.each {
            let [a, b, c] = each.map(|n| made.corners[n as usize].0);
            room += dot(a, cross(b, c)) / 6.0;
            let out = cross(along(b, a, -1.0), along(c, a, -1.0));
            assert!(length(out) > 1.0e-7, "{is:?} has a flat triangle");
            for n in each {
                let side = made.corners[*n as usize].1;
                assert!((length(side) - 1.0).abs() < 1.0e-4);
                assert!(dot(side, out) > 0.0, "{is:?}: a side turned in");
            }
        }
        let wanted = match is {
            Is3::Box | Is3::Drawn | Is3::Block => 1.0,
            Is3::Ball => std::f32::consts::FRAC_PI_6,
            Is3::Cylinder | Is3::Pill => std::f32::consts::FRAC_PI_4,
            Is3::Ramp => 0.5,
            Is3::Stairs => 0.5833,
        };
        assert!((room - wanted).abs() < 0.015, "{is:?} takes up {room}");
        for (at, _) in &made.corners {
            assert!(
                at[0].abs() < 0.5001 && at[2].abs() < 0.5001 && (-1.0e-4..1.0001).contains(&at[1])
            );
        }
    }
}

#[test]
fn a_child_stands_on_its_parent_and_is_put_where_its_told() {
    let mut world = World::default();
    let cart = put(
        &mut world,
        "Cart",
        In3d {
            turn: [0.0, 90.0, 0.0],
            size: 2.0,
            ..In3d::at([10.0, 0.0, 0.0])
        },
    );
    let lamp = put(&mut world, "Lamp", In3d::at([0.0, 1.0, 3.0]));
    world.set_parent(lamp, Some(cart)).unwrap();
    let place = world.place3(lamp).unwrap();
    assert!(near(place.at, [16.0, 2.0, 0.0]), "{place:?}");
    assert_eq!(place.size, 2.0);
    let there = Place3 {
        at: [1.0, 2.0, 3.0],
        turn: Turn3::from_degrees([10.0, 20.0, 30.0]),
        size: 0.5,
    };
    world.put3(lamp, &there);
    let place = world.place3(lamp).unwrap();
    assert!(near(place.at, there.at) && (place.size - 0.5).abs() < 1.0e-5);
    assert!(
        near(place.turn.degrees(), [10.0, 20.0, 30.0]),
        "{:?}",
        place.turn.degrees()
    );
}

#[test]
fn a_line_meets_whats_first_from_its_front() {
    let mut world = World::default();
    let floor = put(
        &mut world,
        "Floor",
        shaped([0.0, -1.0, 0.0], Is3::Box, [20.0, 1.0, 20.0]),
    );
    let ball = put(
        &mut world,
        "Ball",
        shaped([0.0, 0.0, 4.0], Is3::Ball, [2.0; 3]),
    );
    let turned = In3d {
        turn: [0.0, 45.0, 0.0],
        ..shaped([5.0, 0.0, 0.0], Is3::Box, [2.0, 1.0, 2.0])
    };
    let crate_ = put(&mut world, "Crate", turned);
    let met = world.met3([0.0, 1.0, -5.0], [0.0, 0.0, 1.0], None).unwrap();
    assert_eq!(met.id, ball);
    assert!(
        (met.far - 8.0).abs() < 0.02 && near(met.at, [0.0, 1.0, 5.0 - 2.0 + 0.0]),
        "{met:?}"
    );
    assert!(met.out[2] < -0.99);
    // The corner of the turned one is 1.41 out.
    let met = world.met3([5.0, 0.5, -5.0], [0.0, 0.0, 1.0], None).unwrap();
    assert_eq!(met.id, crate_);
    assert!((met.far - (5.0 - 2.0_f32.sqrt())).abs() < 1.0e-3, "{met:?}");
    let below = world.below3(crate_).unwrap();
    assert!(below.id == floor && near(below.at, [5.0, 0.0, 0.0]));
    // From inside nothing of its own is met; hidden, it's not there.
    assert_ne!(
        world
            .met3([5.0, 0.5, 0.0], [0.0, 1.0, 0.0], None)
            .map(|m| m.id),
        Some(crate_)
    );
    world.get_mut(ball).unwrap().hidden = true;
    assert!(
        world
            .met3([0.0, 1.0, -5.0], [0.0, 0.0, 1.0], None)
            .is_none()
    );
    let [low, high] = world.box3(crate_).unwrap();
    assert!((high[0] - 5.0 - 2.0_f32.sqrt()).abs() < 1.0e-3 && low[1] == 0.0);
}

#[test]
fn a_3d_level_opens_as_it_was_saved() {
    let mut world = World::default();
    let sun = put(
        &mut world,
        "Sun",
        In3d {
            turn: SUN_TURN,
            sun: Some(Sun3::default()),
            ..In3d::at([0.0, 10.0, 0.0])
        },
    );
    let camera = put(
        &mut world,
        "Camera",
        In3d {
            camera: Some(Camera3 {
                off: true,
                angle: 60.0,
                round: Some(crate::character3::Round3::default()),
            }),
            ..In3d::at([0.1, 2.0, -5.0])
        },
    );
    let ramp = put(
        &mut world,
        "Ramp",
        shaped([1.0, 2.0, 3.0], Is3::Ramp, [1.0, 2.0, 0.3]),
    );
    world.set_parent(ramp, Some(camera)).unwrap();
    let text = crate::level::write(&world);
    assert!(
        !text.contains("position = [0.0, 0.0]"),
        "no 2D place is written:\n{text}"
    );
    let back = crate::level::read(&text).unwrap();
    for (name, id) in [("Sun", sun), ("Camera", camera), ("Ramp", ramp)] {
        let (_, entity) = back.iter().find(|(_, e)| e.name == name).unwrap();
        assert_eq!(entity.in3d, world.get(id).unwrap().in3d, "{name}");
    }
    assert!(back.has_any(crate::kinds::Kind::Sun3));
    let broken = text.replace("angle = 60.0", "angle = 400.0");
    let why = crate::level::read(&broken).unwrap_err().to_string();
    assert!(why.contains("1 to 170 degrees"), "{why}");
}

#[test]
fn a_copy_in_3d_keeps_its_place_and_takes_its_files_shape() {
    use crate::copies::{Link, Part};
    let mut file = World::default();
    let theirs = put(&mut file, "Crate", shaped([0.0; 3], Is3::Box, [2.0; 3]));
    let mut world = World::default();
    let copy = put(&mut world, "Crate", In3d::at([4.0, 5.0, 6.0]));
    world.get_mut(copy).unwrap().link = Some(Link::default());
    world.graft(&file, theirs, copy);
    let is = world.in3d(copy).unwrap();
    assert_eq!(
        (is.position, is.shape.as_ref().unwrap().size),
        ([4.0, 5.0, 6.0], [2.0; 3])
    );
    let text = crate::level::write(&world);
    assert!(
        text.contains("position = [4.0, 5.0, 6.0]") && !text.contains("shape"),
        "{text}"
    );
    // Its own shape stays its own.
    let own = world.get_mut(copy).unwrap();
    own.link.as_mut().unwrap().own.push(Part::Look);
    own.in3d.as_mut().unwrap().shape.as_mut().unwrap().size = [3.0; 3];
    world.graft(&file, theirs, copy);
    assert_eq!(
        world.in3d(copy).unwrap().shape.as_ref().unwrap().size,
        [3.0; 3]
    );
}

#[test]
fn the_sun_is_turned_by_the_hour_and_says_which() {
    for hour in [6.0, 9.0, 10.5, 12.0, 17.25] {
        let turn = sun_at(hour);
        assert!((hour_of(turn).unwrap() - hour).abs() < 0.01, "{hour}");
        assert!(turn[0] >= 0.0, "never from below");
    }
    assert_eq!(sun_at(9.0), SUN_TURN);
    assert_eq!(hour_of([10.0, 200.0, 5.0]), None);
}

#[test]
fn a_new_level_has_a_sun_a_floor_and_a_camera_that_sees_it() {
    let world = first_level();
    let names: Vec<_> = world.iter().map(|(_, e)| e.name.clone()).collect();
    assert_eq!(names, ["Sun", "Floor", "Camera"]);
    let camera = world.having(crate::kinds::Kind::Camera3)[0];
    let place = world.place3(camera).unwrap();
    let met = world.met3(place.at, place.turn.0[2], None).unwrap();
    assert_eq!(world.get(met.id).unwrap().name, "Floor");
    assert!(met.at[1].abs() < 1.0e-4, "its top is at 0");
}

/// How much room triangles that go all round something take up, and whether
/// every edge is shared by two that go along it opposite ways.
fn room_of(made: &Triangles) -> (f32, bool) {
    let mut edges = std::collections::BTreeMap::new();
    let mut room = 0.0;
    let named = |n: u32| {
        made.corners[n as usize]
            .0
            .map(|v| (v * 4096.0).round() as i32)
    };
    for each in &made.each {
        let [a, b, c] = each.map(|n| made.corners[n as usize].0);
        room += dot(a, cross(b, c)) / 6.0;
        let [a, b, c] = each.map(named);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from != to {
                *edges.entry((from, to)).or_insert(0) += 1;
                *edges.entry((to, from)).or_insert(0) -= 1;
            }
        }
    }
    (room, edges.values().all(|n| *n == 0))
}

#[test]
fn rounded_and_drawn_shapes_are_closed_and_as_big_as_they_say() {
    let of = |is, size, rounded| Shape3 {
        is,
        size,
        rounded,
        ..Shape3::default()
    };
    let slab = of(Is3::Box, [2.0, 1.0, 3.0], 0.2);
    let (room, closed) = room_of(&slab.own_triangles().unwrap());
    assert!(closed && room < 6.0 && room > 5.6, "{room}");
    let pill = of(Is3::Pill, [1.0, 3.0, 1.0], 0.0);
    let (room, closed) = room_of(&pill.own_triangles().unwrap());
    let whole = std::f32::consts::PI * (0.25 * 2.0 + 4.0 / 3.0 * 0.125);
    assert!(
        closed && (room / whole - 1.0).abs() < 0.03,
        "{room} {whole}"
    );
    let coin = of(Is3::Cylinder, [2.0, 0.4, 1.0], 9.0);
    assert_eq!(coin.edges(), 0.2);
    assert!(room_of(&coin.own_triangles().unwrap()).1);
    assert!(of(Is3::Box, [1.0; 3], 0.0).own_triangles().is_none());
    // An L, and the same drawn the other way round.
    let mut bend = of(Is3::Drawn, [4.0, 1.0, 4.0], 0.0);
    assert!((bend.room() - 12.0).abs() < 1e-4);
    let (room, _) = room_of(&bend.own_triangles().unwrap());
    assert!((room - 0.75).abs() < 1e-3, "{room}");
    bend.points = bend.drawn().iter().rev().copied().collect();
    let (room, _) = room_of(&bend.own_triangles().unwrap());
    assert!((room - 0.75).abs() < 1e-3, "{room}");
    let made = bend.own_triangles().unwrap();
    for each in &made.each {
        let [a, b, c] = each.map(|n| made.corners[n as usize]);
        let out = cross(along(b.0, a.0, -1.0), along(c.0, a.0, -1.0));
        assert!(dot(out, a.1) > 0.0, "it faces the way it's lit");
    }
}

#[test]
fn a_drawn_shape_is_as_big_as_its_drawn_and_says_when_it_crosses_itself() {
    let mut shape = Shape3 {
        is: Is3::Drawn,
        ..Shape3::default()
    };
    shape.draw(&[[0.0, 0.0], [3.0, 0.0], [3.0, 1.0], [0.0, 2.0]]);
    assert_eq!(shape.size, [6.0, 1.0, 4.0]);
    assert_eq!(shape.corners()[2], [3.0, 1.0]);
    assert!((shape.room() - 4.5).abs() < 1e-4);
    let mut is = In3d {
        shape: Some(shape),
        ..In3d::default()
    };
    assert_eq!(problem(&is), None);
    let bow = [[-0.5, -0.5], [0.5, 0.5], [0.5, -0.5], [-0.5, 0.5]];
    is.shape.as_mut().unwrap().points = bow.to_vec();
    assert!(problem(&is).unwrap().contains("crosses itself"));
}

#[test]
fn every_corner_of_a_known_shape_is_turned_the_way_its_sides_are() {
    for is in Is3::ALL {
        let known = is.known();
        for each in &known.each {
            let [a, b, c] = [0, 1, 2].map(|n| known.corners[each[n] as usize]);
            let way = |n: usize| {
                let [u, v] = [(n + 1) % 3, (n + 2) % 3];
                (b.0[u] - a.0[u]) * (c.0[v] - a.0[v]) - (b.0[v] - a.0[v]) * (c.0[u] - a.0[u])
            };
            let way = [0, 1, 2].map(way);
            for (at, out) in [a, b, c] {
                let long = out.iter().map(|v| v * v).sum::<f32>();
                assert!((long - 1.0).abs() < 1e-3, "{is:?} at {at:?}: {out:?}");
                let along: f32 = (0..3).map(|n| way[n] * out[n]).sum();
                assert!(along > 0.0, "{is:?} at {at:?}: {out:?} by {way:?}");
            }
        }
    }
}
