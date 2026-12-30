use super::*;
use crate::in3d::In3d;
use crate::world::{Transform, World};

/// A wall with a door through it, off its own middle.
fn wall() -> Shape3 {
    let mut shape = Shape3 {
        size: [6.0, 3.0, 0.25],
        ..Shape3::default()
    };
    let mut door = Block::a_box([1.0, 2.0, 1.0]);
    door.move_all([1.0, 0.0, 0.0]);
    let block = shape.block().unwrap().cut(&door).unwrap();
    assert_eq!(shape.be_block(&block), Ok([0.0; 3]));
    shape
}

fn level(shape: Shape3) -> (World, crate::world::EntityId) {
    let mut world = World::default();
    let id = world.spawn("Wall", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(shape),
        collider: Some(crate::solid3::Collider3::default()),
        ..In3d::at([2.0, 0.0, 5.0])
    }));
    (world, id)
}

#[test]
fn a_block_is_kept_in_a_level_as_it_was() {
    let mut shape = wall();
    assert_eq!(shape.number_of("0011223344556677"), Some(1));
    let mut block = shape.block().unwrap();
    block.faces[2].wears = 1;
    block.faces[2].laid.turn = 45.0;
    shape.be_block(&block).unwrap();
    assert_eq!(shape.worn(1), "0011223344556677");
    let (world, _) = level(shape.clone());
    let text = crate::level::write(&world);
    let read = crate::level::read(&text).unwrap();
    let id = read.iter().next().unwrap().0;
    assert_eq!(read.in3d(id).unwrap().shape.as_ref(), Some(&shape));
    // One broken in its file is refused in words.
    let broken = text.replacen("wears = 1", "wears = 9", 1);
    assert!(broken != text && crate::level::read(&broken).is_err());
}

#[test]
fn what_goes_through_the_door_meets_nothing_and_beside_it_the_wall() {
    let (world, id) = level(wall());
    let ahead = |x: f32| world.met3([2.0 + x, 1.0, 0.0], [0.0, 0.0, 1.0], None);
    assert!(ahead(1.0).is_none());
    let met = ahead(-1.0).unwrap();
    assert_eq!(met.id, id);
    assert!(
        (met.far - 4.875).abs() < 1.0e-4 && met.out[2] < -0.999,
        "{met:?}"
    );
}

#[test]
fn a_block_holds_what_it_does_and_moves_its_place_as_it_grows() {
    let mut shape = wall();
    assert!((shape.room() - 4.0).abs() < 1.0e-4);
    let mut block = shape.block().unwrap();
    let right =
        (0..block.faces.len()).find(|n| block.out(*n)[0] > 0.9 && block.middle(*n)[0] > 2.9);
    block.pull(&[right.unwrap()], [2.0, 0.0, 0.0]).unwrap();
    assert_eq!(shape.be_block(&block), Ok([1.0, 0.0, 0.0]));
    assert_eq!(shape.size, [8.0, 3.0, 0.25]);
    // Every corner's still where it was in the level.
    let now = shape.block().unwrap();
    for (a, b) in block.corners.iter().zip(&now.corners) {
        assert!((a[0] - 1.0 - b[0]).abs() < 1.0e-5 && (a[1] - b[1]).abs() < 1.0e-5);
    }
}

#[test]
fn a_ball_rolls_through_a_door_and_stops_at_a_wall() {
    use crate::solid3::{Body3, Collider3};
    let reach = |x: f32| {
        let (mut world, _) = level(wall());
        let mut add = |is: In3d| {
            let id = world.spawn("It", Transform::default());
            world.get_mut(id).unwrap().in3d = Some(Box::new(is));
            id
        };
        add(In3d {
            shape: Some(Shape3 {
                size: [30.0, 1.0, 30.0],
                ..Shape3::default()
            }),
            collider: Some(Collider3::default()),
            ..In3d::at([0.0, -1.0, 0.0])
        });
        let ball = add(In3d {
            shape: Some(Shape3 {
                is: Is3::Ball,
                size: [0.5; 3],
                ..Shape3::default()
            }),
            collider: Some(Collider3::default()),
            body: Some(Body3 {
                sets_off: [0.0, 0.0, 6.0],
                ..Body3::default()
            }),
            ..In3d::at([2.0 + x, 0.0, 1.0])
        });
        for _ in 0..120 {
            world.step_bodies(1.0 / 60.0, 16.0);
        }
        world.place3(ball).unwrap().at[2]
    };
    assert!(reach(1.0) > 7.0, "through the door: {}", reach(1.0));
    assert!(reach(-1.0) < 5.0, "at the wall: {}", reach(-1.0));
}

#[test]
fn a_blocks_triangles_are_told_apart_by_what_they_wear() {
    let mut block = Block::a_box([2.0, 1.0, 1.0]);
    block.faces[1].wears = 2;
    let made = parts(&block);
    assert_eq!(made.len(), 2);
    let count = |wears| made.iter().find(|p| p.wears == wears).map(|p| p.each.len());
    assert_eq!((count(0), count(2)), (Some(10), Some(2)));
}

#[test]
fn a_wall_with_a_door_is_sliced_as_the_solids_it_is() {
    let (mut world, id) = level(wall());
    let made = world.slice3(id, [2.0, 1.0, 5.0], [1.0, 0.0, 0.0]);
    let bits = made.len();
    assert!(bits >= 2, "{bits} bits");
}

#[test]
fn a_face_pulled_out_of_flat_is_lit_as_the_two_it_is_of() {
    let mut block = Block::a_box([2.0; 3]);
    let flat: usize = parts(&block).iter().map(|part| part.corners.len()).sum();
    assert_eq!(flat, 24);
    block.move_corners(&[0], [-0.5, 0.0, -0.5]).unwrap();
    for part in parts(&block) {
        for three in &part.each {
            let [a, b, c] = three.map(|n| part.corners[n as usize].0);
            let way = cross(along(b, a, -1.0), along(c, a, -1.0));
            let long = dot(way, way).sqrt();
            for n in three {
                let out = part.corners[*n as usize].1;
                assert!(dot(out, way) > 0.999 * long, "{out:?} {way:?}");
            }
        }
    }
}

#[test]
fn a_block_made_longer_keeps_the_pictures_on_its_other_sides_where_they_were() {
    let mut shape = Shape3 {
        size: [4.0, 2.0, 1.0],
        ..Shape3::default()
    };
    let before = shape.block().unwrap();
    let right = (0..6).find(|n| before.out(*n)[0] > 0.9).unwrap();
    let front = (0..6).find(|n| before.out(*n)[2] < -0.9).unwrap();
    let mut longer = before.clone();
    let corners = longer.corners_of(&[right]);
    longer.move_corners(&corners, [1.5, 0.0, 0.0]).unwrap();
    let by = shape.be_block(&longer).unwrap();
    assert_eq!(by, [0.75, 0.0, 0.0]);
    let after = shape.block().unwrap();
    // The same place in the level, in each one's own.
    let was = before.lies(front, [-1.0, 0.5, -0.5]);
    let is = after.lies(front, [-1.75, 0.5, -0.5]);
    assert!(
        (0..2).all(|n| (was[n] - is[n]).abs() < 1.0e-5),
        "{was:?} {is:?}"
    );
}

#[test]
fn a_material_no_face_wears_any_more_is_forgotten_and_one_goes_on_all_of_it() {
    let mut shape = wall();
    let keys = ["0011223344556677", "8899aabbccddeeff"];
    let mut block = shape.block().unwrap();
    for (n, key) in keys.into_iter().enumerate() {
        block.faces[n].wears = shape.number_of(key).unwrap();
    }
    shape.be_block(&block).unwrap();
    let mut block = shape.block().unwrap();
    block.faces[0].wears = 0;
    shape.be_block(&block).unwrap();
    let wears = shape.block().unwrap().faces[1].wears;
    assert_eq!((wears, shape.worn(wears)), (1, keys[1]));
    shape.wear_all(keys[0]);
    let block = shape.block().unwrap();
    assert!(block.faces.iter().all(|face| face.wears == 0));
    assert_eq!(shape.worn(0), keys[0]);
}
