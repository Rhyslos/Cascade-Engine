use super::*;
use crate::in3d::{In3d, Is3, Shape3};
use crate::solid3::{Body3, Collider3};
use crate::world::{EntityId, Transform, World};

const TICK: f32 = 1.0 / 60.0;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn land(ground: Ground3) -> In3d {
    In3d {
        ground: Some(Box::new(ground)),
        collider: Some(Collider3::default()),
        ..In3d::default()
    }
}

fn loose(is: Is3, size: V3, at: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: Some(Body3::default()),
        ..In3d::at(at)
    }
}

fn hills() -> Ground3 {
    let mut ground = Ground3::flat([3, 2], 0.5);
    ground.earths.push(Earth {
        colour: [0.5; 3],
        material: "Stone".into(),
    });
    ground.roll(4.0, 9.0, 7);
    ground
}

#[test]
fn ground_is_kept_as_it_is_and_level_pieces_in_a_few_letters() {
    let mut ground = hills();
    ground.brush([3.0, -2.0], 2.0, Brush::Paint(1));
    ground.brush([-5.0, 2.0], 1.2, Brush::Hole(true));
    let text = toml::to_string(&ground).unwrap();
    let back: Ground3 = toml::from_str(&text).unwrap();
    assert_eq!(back, ground);
    let level = toml::to_string(&Ground3::flat([32, 32], 1.0)).unwrap();
    assert!(level.len() < 12_000, "{}", level.len());
    let broken = text.replacen("pieces = [\"", "pieces = [\"!", 1);
    assert!(toml::from_str::<Ground3>(&broken).is_err());
    assert_eq!(ground3_problem(&ground), None);
    ground.cell = 0.0;
    assert!(ground3_problem(&ground).unwrap().contains("cells"));
}

#[test]
fn how_high_it_is_goes_smoothly_and_lines_meet_it_there() {
    let ground = hills();
    let [w, d] = ground.wide();
    assert_eq!([w, d], [24.0, 16.0]);
    let [low, high] = ground.heights();
    assert!(high - low > 2.0 && high - low < 6.0, "{low} {high}");
    let mut was: Option<f32> = None;
    for n in 0..460 {
        let x = -11.5 + n as f32 * 0.05;
        let (up, out) = ground.at(x, 1.23).unwrap();
        assert!(was.is_none_or(|w| (up - w).abs() < 0.12), "{x}: {up}");
        assert!(out[1] > 0.3 && (length(out) - 1.0).abs() < 1e-4);
        was = Some(up);
        let met = ground.meets([x, 50.0, 1.23], [0.0, -1.0, 0.0], 100.0);
        assert!((50.0 - met.unwrap().far - up).abs() < 1e-3);
        // Aslant, to the same place.
        let from = [x - 6.0, up + 20.0, 1.23];
        let way = along([x, up, 1.23], from, -1.0);
        let met = ground.meets(from, way, 2.0).unwrap();
        assert!(met.far < 1.0 + 1e-3);
    }
    assert!(ground.at(12.1, 0.0).is_none());
    assert!(
        ground
            .meets([0.0, -50.0, 0.0], [0.0, 1.0, 0.0], 100.0)
            .is_none()
    );
}

#[test]
fn a_brush_changes_what_its_over_and_only_those_pieces() {
    let was = hills();
    let mut ground = was.clone();
    assert!(ground.is_same(&was));
    assert!(ground.brush([-8.0, -4.0], 1.5, Brush::Raise(1.0)));
    let up = |g: &Ground3, x: f32, z: f32| g.at(x, z).unwrap().0;
    assert!((up(&ground, -8.0, -4.0) - up(&was, -8.0, -4.0) - 1.0).abs() < 0.01);
    assert_eq!(up(&ground, -8.0, -2.0), up(&was, -8.0, -2.0));
    // Its own piece, and none beside it: those are far enough off.
    let same = (0..ground.count()).filter(|n| ground.is_same_piece(&was, *n));
    assert_eq!(same.count(), 5);
    let mut near = was.clone();
    near.brush([-4.2, 0.0], 0.6, Brush::Raise(1.0));
    let same = (0..near.count()).filter(|n| near.is_same_piece(&was, *n));
    assert_eq!(same.count(), 2, "where four meet, those four");
    ground.brush([5.0, 0.0], 3.0, Brush::Level(1.5, 1.0));
    assert!((up(&ground, 5.0, 0.0) - 1.5).abs() < 0.01);
    let rough = |g: &Ground3| {
        let all = (0..40).map(|n| up(g, -4.0 + 0.1 * n as f32, 3.0));
        let all: Vec<f32> = all.collect();
        all.windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .sum::<f32>()
    };
    let before = rough(&ground);
    for _ in 0..20 {
        ground.brush([-2.0, 3.0], 4.0, Brush::Smooth(1.0));
    }
    assert!(rough(&ground) < 0.8 * before);
    ground.brush([0.0, 0.0], 1.0, Brush::Hole(true));
    assert!(ground.at(0.1, 0.1).is_none());
    assert!(!ground.brush([500.0, 0.0], 1.0, Brush::Raise(1.0)));
    ground.resize([5, 2]);
    assert!((up(&ground, 5.0, 0.0) - 1.5).abs() < 0.01, "it stays put");
    assert_eq!(ground.pieces(), [5, 2]);
}

#[test]
fn things_lie_on_hills_and_fall_into_whats_dug_under_them() {
    let mut world = World::default();
    let ground = hills();
    let id = add(&mut world, "Hills", land(ground.clone()));
    let mut all = Vec::new();
    for n in 0..8 {
        let (x, z) = (-9.0 + 2.5 * n as f32, -3.0 + 0.7 * n as f32);
        let up = ground.at(x, z).unwrap().0;
        let is = [Is3::Box, Is3::Cylinder][n % 2];
        let is = loose(is, [0.6; 3], [x, up + 0.3, z]);
        all.push(add(&mut world, "Thing", is));
    }
    for _ in 0..300 {
        world.step_bodies3(TICK);
    }
    let middle = |world: &World, id| world.place3(id).unwrap().point([0.0, 0.3, 0.0]);
    for thing in &all {
        let [x, y, z] = middle(&world, *thing);
        let up = ground.at(x, z).unwrap().0;
        assert!(y - up > 0.2 && y - up < 0.5, "{y} over {up}");
    }
    let [x, was, z] = middle(&world, all[2]);
    assert!(world.is_resting3(all[2]));
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    let dug = is.ground.as_deref_mut().unwrap();
    assert!(dug.brush([x, z], 2.0, Brush::Raise(-2.0)));
    let far_off = all[7];
    world.step_bodies3(TICK);
    assert!(world.is_resting3(far_off) || !world.is_resting3(all[2]));
    for _ in 0..120 {
        world.step_bodies3(TICK);
    }
    let now = middle(&world, all[2])[1];
    assert!(was - now > 1.2, "{was} {now}");
    // Through a hole there's nothing under it.
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    is.ground
        .as_deref_mut()
        .unwrap()
        .brush([x, z], 3.0, Brush::Hole(true));
    for _ in 0..120 {
        world.step_bodies3(TICK);
    }
    assert!(middle(&world, all[2])[1] < now - 3.0);
}

#[test]
fn what_its_drawn_as_is_what_its_stood_on() {
    let mut ground = hills();
    ground.brush([0.0, 0.0], 1.0, Brush::Hole(true));
    let mut drawn = 0;
    for which in 0..ground.count() {
        let (made, colours) = ground.drawn(which);
        assert_eq!(made.corners.len(), colours.len());
        let solid = ground.solid(which, 1.0, Vec::new());
        assert_eq!(solid.count(), made.each.len());
        drawn += made.each.len();
        for each in &made.each {
            let [a, b, c] = each.map(|n| made.corners[n as usize].0);
            let out = cross(along(b, a, -1.0), along(c, a, -1.0));
            assert!(out[1] > 0.0, "it faces up");
            let middle = [0, 1, 2].map(|n| (a[n] + b[n] + c[n]) / 3.0);
            let up = ground.at(middle[0], middle[2]).unwrap().0;
            assert!((up - middle[1]).abs() < 2e-3, "{up} {middle:?}");
        }
    }
    assert!(drawn < 2 * 6 * ACROSS * ACROSS && drawn > 2 * 6 * ACROSS * ACROSS - 60);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_wide_ground_is_put_in_and_dug() {
    let mut world = World::default();
    let mut ground = Ground3::flat([32, 32], 1.0);
    ground.roll(30.0, 60.0, 3);
    let id = add(&mut world, "Hills", land(ground));
    add(
        &mut world,
        "Ball",
        loose(Is3::Ball, [1.0; 3], [0.0, 60.0, 0.0]),
    );
    let began = std::time::Instant::now();
    world.step_bodies3(TICK);
    println!("put in: {:?}", began.elapsed());
    for n in 0..5 {
        let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
        let ground = is.ground.as_deref_mut().unwrap();
        ground.brush([n as f32 * 20.0, 3.0], 4.0, Brush::Raise(-1.0));
        let began = std::time::Instant::now();
        world.step_bodies3(TICK);
        println!("dug: {:?}", began.elapsed());
    }
}
