use super::*;
use game::areas::What;
use game::in3d::{In3d, cross, dot, length};
use game::world::Transform;

fn sea(size: V3, turn: V3) -> (World, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Sea", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        turn,
        area: Some(Box::new(Area3 {
            size,
            waves: 0.4,
            ..Area3::new(What::Water)
        })),
        ..In3d::at([5.0, -2.0, 3.0])
    }));
    (world, id)
}

#[test]
fn lines_reach_both_sides_and_are_close_by_the_eye() {
    for (half, eye) in [(5.0, 0.0), (500.0, 120.0), (2000.0, -9000.0), (0.2, 0.0)] {
        let all = lines(half, eye, 0.5);
        assert!(all.len() <= MOST_LINES, "{half}: {}", all.len());
        assert!((all[0] + half).abs() < 1e-3 && (all[all.len() - 1] - half).abs() < 1e-3);
        assert!(all.windows(2).all(|two| two[1] > two[0]), "{half} {eye}");
        let nearest = all.windows(2).map(|t| t[1] - t[0]).fold(f32::MAX, f32::min);
        assert!(nearest <= 0.5 + 1e-3, "{half}: {nearest}");
    }
}

#[test]
fn its_as_high_as_the_level_has_it_and_faces_out_all_round() {
    let (world, id) = sea([30.0, 4.0, 20.0], [0.0, 30.0, 0.0]);
    let place = world.place3(id).unwrap();
    let sea = world.sea3(id, 0.0).unwrap();
    assert!(sea.is_stirred());
    let mesh = laid_out(&sea, &place, [30.0, 4.0, 20.0], ([5.0, 3.0, 3.0], 0.6));
    let (mut highest, mut lowest) = (f32::MIN, f32::MAX);
    for corner in &mesh.corners {
        let at = along(corner.at, place.at, 1.0);
        if corner.out[1] > 0.5 {
            let (high, _) = sea.high(at[0], at[2]);
            assert!((high - at[1]).abs() < 1e-3, "{at:?} {high}");
            (highest, lowest) = (highest.max(at[1]), lowest.min(at[1]));
        }
    }
    assert!(
        highest > 2.15 && highest <= 2.4 && lowest < 1.85,
        "{lowest} {highest}"
    );
    // Every triangle is seen from outside.
    for three in &mesh.triangles {
        let [a, b, c] = three.map(|n| mesh.corners[n as usize]);
        let out = cross(along(b.at, a.at, -1.0), along(c.at, a.at, -1.0));
        assert!(length(out) > 0.0 && dot(out, a.out) > 0.0, "{three:?}");
    }
}

#[test]
fn a_tanks_water_lies_level_however_its_tipped_and_the_sea_stays_out() {
    let (mut world, id) = sea([4.0, 2.0, 4.0], [0.0, 20.0, 25.0]);
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    is.area.as_mut().unwrap().full = Some(0.4);
    let place = world.place3(id).unwrap();
    let area = world.in3d(id).unwrap().area.clone().unwrap();
    let level = world.sea3(id, 0.0).unwrap().high(5.0, 3.0).0;
    let mesh = in_tank(&area, &place);
    let highest = mesh.corners.iter().map(|c| c.at[1] + place.at[1]);
    assert!((highest.fold(f32::MIN, f32::max) - level).abs() < 0.02);
    for three in &mesh.triangles {
        let [a, b, c] = three.map(|n| mesh.corners[n as usize]);
        let out = cross(along(b.at, a.at, -1.0), along(c.at, a.at, -1.0));
        assert!(dot(out, a.out) > -1e-6, "{three:?}");
    }
    let rooms = dry_rooms(&world, |id| world.place3(id), [0.0; 3]);
    let [room] = rooms.iter().flatten().collect::<Vec<_>>()[..] else {
        panic!("one: {rooms:?}");
    };
    assert!((length(room.ways[0]) - 2.0).abs() < 1e-4 && (length(room.ways[1]) - 1.0).abs() < 1e-4);
}
