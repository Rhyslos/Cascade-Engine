use super::*;
use crate::areas::{What, ZoneArea};
use crate::zones::{Zone, ZoneShape};

const SEEN: Area = [[-50.0, -50.0], [50.0, 50.0]];

fn with(strand: Strand, at: [f32; 2]) -> (World, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Vine", Transform::at(at));
    world.get_mut(id).unwrap().strand = Some(Box::new(strand));
    (world, id)
}

fn tip(strands: &Strands, id: EntityId) -> [f32; 2] {
    let found = strands.each().find(|(whose, ..)| *whose == id);
    *found.unwrap().2.last().unwrap()
}

fn long(points: &[[f32; 2]]) -> f32 {
    let pieces = points.windows(2);
    pieces
        .map(|p| length([p[1][0] - p[0][0], p[1][1] - p[0][1]]))
        .sum()
}

#[test]
fn a_rope_hangs_down_sags_between_two_ends_and_grass_stands() {
    let calm = Strand {
        sways: 0.0,
        ..Strand::default()
    };
    let (world, id) = with(calm.clone(), [0.0, 5.0]);
    let mut strands = Strands::default();
    strands.step(&world, 0.0, &SEEN, true);
    let [x, y] = tip(&strands, id);
    assert!(x.abs() < 0.05 && (y - 3.0).abs() < 0.1, "{x} {y}");
    let slack = Strand {
        to: Some([3.0, 0.0]),
        long: 4.0,
        ..calm
    };
    let (world, _) = with(slack, [0.0, 5.0]);
    let mut strands = Strands::default();
    strands.step(&world, 0.0, &SEEN, true);
    let (_, _, points) = strands.each().next().unwrap();
    let lowest = points.iter().map(|p| p[1]).fold(9.0, f32::min);
    assert!((3.4..4.2).contains(&lowest), "it sags: {lowest}");
    assert!((long(points) - 4.0).abs() < 0.2, "{}", long(points));
    let (world, _) = with(Strand::grass(), [0.0, 0.0]);
    let mut strands = Strands::default();
    strands.step(&world, 0.0, &SEEN, true);
    assert_eq!(strands.each().count(), 7);
    assert!(strands.each().all(|(_, _, p)| p.last().unwrap()[1] > 0.4));
}

#[test]
fn grass_is_brushed_aside_and_a_flag_streams_in_the_wind() {
    let (mut world, id) = with(Strand::grass(), [0.0, 0.0]);
    let mut strands = Strands::default();
    strands.step(&world, 0.0, &SEEN, false);
    let before = tip(&strands, id)[0];
    let runner = world.spawn("Runner", Transform::at([0.0, 0.0]));
    let entity = world.get_mut(runner).unwrap();
    entity.collider = Some(crate::colliders::Collider::solid(crate::colliders::NEW_BOX));
    entity.character = Some(Box::new(crate::character::Character {
        moving: [6.0, 0.0],
        ..Default::default()
    }));
    for n in 1..10 {
        strands.step(&world, f64::from(n) / 60.0, &SEEN, false);
    }
    assert!(tip(&strands, id)[0] > before + 0.15, "it bends his way");
    world.despawn(runner);
    for n in 10..200 {
        strands.step(&world, f64::from(n) / 60.0, &SEEN, false);
    }
    assert!(
        (tip(&strands, id)[0] - before).abs() < 0.15,
        "and comes back"
    );

    let (mut world, id) = with(Strand::cloth(), [0.0, 5.0]);
    let fan = world.spawn("Fan", Transform::at([0.0, 5.0]));
    world.get_mut(fan).unwrap().zone = Some(Zone {
        shape: ZoneShape::Circle {
            radius: 10.0,
            offset: [0.0, 0.0],
        },
        area: Some(Box::new(ZoneArea {
            way: [20.0, 0.0],
            ..ZoneArea::new(What::Wind)
        })),
        ..Zone::default()
    });
    world.know_areas();
    let mut strands = Strands::default();
    for n in 0..60 {
        strands.step(&world, f64::from(n) / 60.0, &SEEN, false);
    }
    let [x, _] = tip(&strands, id);
    assert!(x > 0.6, "it streams out: {x}");
}

#[test]
fn a_strand_keeps_its_length_however_it_s_thrown_about() {
    let (mut world, id) = with(Strand::default(), [0.0, 0.0]);
    let mut strands = Strands::default();
    let mut random = Random::new(9);
    for n in 0..600 {
        let to = [0, 1].map(|_| random.float() as f32 * 30.0 - 15.0);
        let jumps = n % 40 == 0;
        let now = world.place_mut(id).unwrap();
        if jumps {
            now.position = to;
        } else {
            now.position[0] += to[0] * 0.02;
            now.rotation += to[1] * 0.01;
        }
        strands.step(&world, f64::from(n) / 60.0, &SEEN, false);
        let (_, _, points) = strands.each().next().unwrap();
        let start = world.world_transform(id).unwrap().position;
        assert!(length([points[0][0] - start[0], points[0][1] - start[1]]) < 0.001);
        assert!((long(points) - 2.0).abs() < 0.5, "{}", long(points));
    }
}

#[test]
fn those_out_of_view_wait_and_a_strand_is_saved() {
    let (world, _) = with(Strand::grass(), [200.0, 0.0]);
    let mut strands = Strands::default();
    strands.step(&world, 0.0, &SEEN, false);
    assert_eq!(strands.each().count(), 0);
    let text = crate::level::write(&world);
    let back = crate::level::read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.strand.as_deref(), Some(&Strand::grass()));
    assert!(crate::level::read(&text.replace("count = 7", "count = 700")).is_err());
}

#[test]
fn a_level_plays_the_same_without_its_strands() {
    let run = |strands: bool| {
        let mut world = World::default();
        for n in 0..5 {
            let id = world.spawn("Crate", Transform::at([n as f32 * 0.6, n as f32 * 1.2]));
            let entity = world.get_mut(id).unwrap();
            entity.collider = Some(crate::colliders::Collider::solid(crate::colliders::NEW_BOX));
            entity.body = Some(Box::default());
            entity.strand = strands.then(|| Box::new(Strand::cloth()));
        }
        let mut hang = Strands::default();
        for n in 0..120 {
            world.step_bodies(STEP, 16.0);
            if strands {
                hang.step(&world, f64::from(n) / 60.0, &SEEN, false);
            }
        }
        world.physics_print()
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn a_flag_streams_in_a_level_with_nothing_that_falls_or_walks() {
    let (mut world, id) = with(Strand::cloth(), [0.0, 5.0]);
    let fan = world.spawn("Fan", Transform::at([0.0, 5.0]));
    let wind = ZoneArea {
        way: [12.0, 0.0],
        ..ZoneArea::new(What::Wind)
    };
    world.get_mut(fan).unwrap().zone = Some(Zone {
        shape: ZoneShape::Circle {
            radius: 5.0,
            offset: [0.0, 0.0],
        },
        area: Some(Box::new(wind)),
        ..Default::default()
    });
    let mut strands = Strands::default();
    for n in 0..120 {
        world.step_bodies(1.0 / 60.0, 16.0);
        world.place_mut(fan).unwrap().position[1] = 5.0 + f32::from(n as u8) * 0.001;
        strands.step(&world, f64::from(n) / 60.0, &SEEN, false);
    }
    assert!(tip(&strands, id)[0] > 0.6, "{:?}", tip(&strands, id));
    assert!(world.areas.stirred.is_empty(), "nothing's kept for later");
}

#[test]
fn a_cape_is_where_its_wearer_was_as_time_goes_back() {
    let (mut world, id) = with(Strand::cloth(), [0.0, 5.0]);
    let mut strands = Strands::default();
    for n in 0..60 {
        world.place_mut(id).unwrap().position[0] = n as f32 * 0.2;
        strands.step(&world, f64::from(n) / 60.0, &SEEN, false);
    }
    world.place_mut(id).unwrap().position[0] = 0.0;
    strands.step(&world, 0.0, &SEEN, false);
    let (_, _, points) = strands.each().next().unwrap();
    assert!(points.iter().all(|p| p[0].abs() < 0.3), "{points:?}");
}
