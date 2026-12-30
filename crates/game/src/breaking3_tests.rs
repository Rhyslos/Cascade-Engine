use super::*;
use crate::in3d::{Is3, Shape3};
use crate::solid3::Collider3;

fn put(world: &mut World, name: &str, is: In3d, on: Option<EntityId>) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    if on.is_some() {
        world.set_parent(id, on).unwrap();
    }
    id
}

fn solid(at: V3, size: V3, falls: bool) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: falls.then(Body3::default),
        ..In3d::at(at)
    }
}

fn floor(world: &mut World) {
    put(
        world,
        "Floor",
        solid([0.0, -1.0, 0.0], [60.0, 1.0, 60.0], false),
        None,
    );
}

fn breaks(world: &mut World, id: EntityId, breaks: Breaks) {
    world.get_mut(id).unwrap().breaks = Some(Box::new(breaks));
}

/// Plays on, taking away what's gone: what broke.
fn steps(world: &mut World, seconds: f32) -> Vec<EntityId> {
    let mut broken = Vec::new();
    for _ in 0..(seconds * 60.0).round() as u32 {
        world.step_bodies(1.0 / 60.0, 16.0);
        let broke = world.break_due(1.0 / 60.0, 16.0);
        broken.extend(&broke.broken);
        for id in broke.broken.into_iter().chain(broke.faded) {
            world.despawn(id);
        }
    }
    broken
}

fn bits(world: &World) -> Vec<EntityId> {
    let all = world.iter();
    let named = all.filter(|(_, e)| e.name.contains("Bit") || e.name.contains("Chunk"));
    named.map(|(id, _)| id).collect()
}

#[test]
fn a_crate_dropped_hard_breaks_into_bits_that_weigh_as_it_did_and_go_for_good() {
    let mut world = World::default();
    floor(&mut world);
    let ids = [[-5.0, 0.5, 0.0], [5.0, 6.0, 0.0]].map(|at| {
        let id = put(&mut world, "Crate", solid(at, [1.0; 3], true), None);
        breaks(
            &mut world,
            id,
            Breaks {
                bits: 8,
                hard: 5.0,
                lasts: 3.0,
                ..Breaks::default()
            },
        );
        id
    });
    let broken = steps(&mut world, 1.5);
    assert_eq!(broken, [ids[1]], "the one from high up");
    let made = bits(&world);
    assert!((6..=9).contains(&made.len()), "{}", made.len());
    world.step_bodies(1.0 / 60.0, 16.0);
    let weigh: f32 = made.iter().map(|id| world.weight3(*id).unwrap()).sum();
    assert!((weigh - 1.0).abs() < 0.02, "{weigh}");
    for id in &made {
        let [low, high] = world.box3(*id).unwrap();
        // Its box is that of its own, tipped.
        assert!(low[1] > -0.4 && high[1] < 3.0, "{low:?} {high:?}");
    }
    // Saved and gone on from, they're as they were.
    let (text, _) = crate::level::write_played(&world, 0.0).unwrap();
    let again = crate::level::read(&text).unwrap();
    assert_eq!(bits(&again).len(), made.len());
    assert!(steps(&mut world, 0.1).is_empty());
    assert!(world.lies3(made[0]) > 0.99);
    steps(&mut world, 5.0);
    assert!(bits(&world).is_empty(), "gone for good");
}

#[test]
fn bits_go_on_as_the_whole_went_and_fly_from_the_hit() {
    let mut world = World::default();
    let mut spins = solid([0.0; 3], [2.0, 0.5, 2.0], true);
    spins.body.as_mut().unwrap().gravity = 0.0;
    spins.body.as_mut().unwrap().sets_off = [3.0, 0.0, 0.0];
    let id = put(&mut world, "Plate", spins, None);
    steps(&mut world, 0.1);
    world.set_speed3(id, None, Some([0.0, 2.0, 0.0]));
    let middle = world.box3(id).unwrap()[0][0] + 1.0;
    let made = world.shatter3(id, 12, None);
    assert!(made.len() > 8 && world.get(id).unwrap().hidden);
    for id in made {
        let going = world
            .in3d(id)
            .unwrap()
            .body
            .as_ref()
            .unwrap()
            .going
            .unwrap();
        let broken = world.in3d(id).unwrap().broken.clone().unwrap();
        let [low, high] = broken.bounds().unwrap();
        // As fast as that part of it: its middle's near its box's.
        let z = 0.5 * (low[2] + high[2]);
        assert!(
            (going.moving[0] - 3.0 - 2.0 * z).abs() < 0.6,
            "{going:?} {z} {middle}"
        );
        assert_eq!(going.spinning, [0.0, 2.0, 0.0]);
    }
}

#[test]
fn a_slice_parts_a_table_into_two_of_several_parts_each() {
    let mut world = World::default();
    floor(&mut world);
    let table = put(
        &mut world,
        "Table",
        solid([0.0, 1.0, 0.0], [3.0, 0.2, 1.0], true),
        None,
    );
    for x in [-1.3, 1.3] {
        let leg = solid([x, -1.0, 0.0], [0.2, 1.0, 0.8], false);
        put(&mut world, "Leg", leg, Some(table));
    }
    steps(&mut world, 0.5);
    let made = world.slice3(table, [0.2, 0.5, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(made.len(), 2);
    for id in &made {
        assert_eq!(
            world.get(*id).unwrap().children().len(),
            2,
            "its top and its leg"
        );
    }
    world.despawn(table);
    steps(&mut world, 2.0);
    for id in &made {
        assert!(world.box3(*id).unwrap()[0][1] > -0.05);
    }
    let own = world.get(made[0]).unwrap().children()[0];
    assert!(
        world
            .slice3(own, [0.0, 90.0, 0.0], [0.0, 1.0, 0.0])
            .is_empty(),
        "missed"
    );
}

#[test]
fn only_what_s_near_comes_off_a_wall_and_what_nothing_holds_comes_down() {
    let mut world = World::default();
    floor(&mut world);
    let wall = put(
        &mut world,
        "Wall",
        solid([0.0; 3], [8.0, 4.0, 0.3], false),
        None,
    );
    breaks(
        &mut world,
        wall,
        Breaks {
            bits: 32,
            near: 0.8,
            lasts: 0.0,
            ..Breaks::default()
        },
    );
    steps(&mut world, 0.1);
    world.note_break3(wall, [[0.0, 2.0, 0.0], [0.0, 0.0, 1.0]], 100.0);
    assert!(steps(&mut world, 0.5).is_empty(), "it still stands");
    let left = world
        .in3d(wall)
        .unwrap()
        .broken
        .clone()
        .unwrap()
        .cells
        .len();
    let off = bits(&world).len();
    assert!(off >= 2 && left > 14, "{off} {left}");
    let top = world.box3(wall).unwrap()[1][1];
    assert!((top - 4.0).abs() < 1e-3, "{top}");
    // Its foot knocked out from end to end, the rest comes down.
    for x in -8..=8 {
        for y in [0.2, 0.9] {
            world.note_break3(wall, [[0.5 * x as f32, y, 0.0], [0.0, 0.0, 1.0]], 100.0);
            steps(&mut world, 0.1);
        }
    }
    steps(&mut world, 3.0);
    let chunks = world
        .iter()
        .filter(|(_, e)| e.name.contains("Chunk"))
        .count();
    assert!(chunks > 0, "what hung there");
    let high = bits(&world).into_iter().filter_map(|id| world.box3(id));
    let high = high.map(|[_, high]| high[1]).fold(0.0, f32::max);
    assert!(high < 3.6, "{high}");
}

#[test]
fn a_part_of_something_breaks_off_by_itself() {
    let mut world = World::default();
    floor(&mut world);
    let car = put(
        &mut world,
        "Car",
        solid([0.0, 0.5, 0.0], [2.0, 0.6, 4.0], true),
        None,
    );
    let pane = solid([0.0, 0.6, 1.0], [1.6, 0.6, 0.05], false);
    let pane = put(&mut world, "Pane", pane, Some(car));
    breaks(
        &mut world,
        pane,
        Breaks {
            bits: 10,
            ..Breaks::default()
        },
    );
    steps(&mut world, 0.2);
    world.note_break3(pane, [[0.0, 1.2, 1.0], [0.0, 0.0, 1.0]], 50.0);
    assert_eq!(steps(&mut world, 0.5), [pane]);
    assert!(world.lives(car) && bits(&world).len() > 6);
    world.note_break3(car, [[0.0, 1.2, 1.0], [0.0, 0.0, 1.0]], 5000.0);
    assert!(steps(&mut world, 0.1).is_empty(), "it doesn't break");
}

/// A level with a rock in it that shows a model and is solid as `collider` says.
fn a_rock(collider: Collider3) -> (World, EntityId) {
    use crate::in3d::{Known3, Model3, Shell3, Shells};
    let made = Is3::Box.known();
    let triangles = made.each.iter();
    let triangles = triangles.map(|t| t.map(|n| made.corners[n as usize].0));
    let shell = models::Shell::new(triangles.collect());
    let known = Known3 {
        called: "Rock".into(),
        worked: Default::default(),
        shell: Arc::new(Shell3::new(shell)),
        is: Arc::default(),
        moves: None,
    };
    let shells: Shells = [("rock".to_string(), known)].into();
    let mut world = World::default();
    world.set_shells(&Arc::new(shells));
    let model = Model3 {
        file: "rock".into(),
        ..Model3::default()
    };
    let is = In3d {
        model: Some(model),
        collider: Some(collider),
        ..In3d::at([0.0; 3])
    };
    let rock = put(&mut world, "Rock", is, None);
    (world, rock)
}

#[test]
fn models_are_made_solid_before_a_level_begins() {
    let pieces = Some(6);
    let (world, rock) = a_rock(Collider3 {
        pieces,
        ..Collider3::default()
    });
    let shell = world.shell(rock).unwrap();
    assert!(!shell.is_cut(6));
    world.ready_solids3();
    assert!(shell.is_cut(6));
}

#[test]
fn a_model_that_may_break_is_cut_before_anything_hits_it() {
    let (mut world, rock) = a_rock(Collider3::default());
    put(
        &mut world,
        "Ball",
        solid([5.0, 0.0, 0.0], [1.0; 3], true),
        None,
    );
    steps(&mut world, 0.1);
    let shell = world.shell(rock).unwrap().clone();
    assert!(!shell.is_cut(AS_IT_LOOKS), "nothing says it breaks");
    breaks(&mut world, rock, Breaks::default());
    steps(&mut world, 0.1);
    let start = std::time::Instant::now();
    while !shell.is_cut(AS_IT_LOOKS) && start.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(shell.is_cut(AS_IT_LOOKS));
}
