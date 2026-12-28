use super::*;
use crate::character3::Character3;
use crate::in3d::{In3d, Shape3};
use crate::limp::Which;
use crate::model_is::ModelIs;
use crate::moves3::tests::have_all;
use crate::reaching3::tests::{add, bone, hero, near};
use crate::solid3::Collider3;

fn someone() -> (World, EntityId) {
    let (mut world, id) = hero([0.0; 3]);
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().character =
        Some(Box::new(Character3::default()));
    have_all(&mut world, ModelIs::default());
    (world, id)
}

fn shoot(world: &mut World, x: f32, y: f32) -> Vec<Hit3> {
    world.shoot3([x, y, -5.0], [x, y, 5.0], &[][..])
}

#[test]
fn a_shot_hits_the_part_its_aimed_at_and_misses_between_the_legs() {
    let (mut world, id) = someone();
    let hit = |world: &mut World, x: f32, y: f32| {
        let hit = shoot(world, x, y).first().copied()?;
        assert_eq!(hit.id, id);
        assert!(hit.normal[2] < -0.5, "it faces the shot: {hit:?}");
        assert!((hit.distance - (hit.point[2] + 5.0)).abs() < 1.0e-3);
        world.bone_at3(id, hit.point)
    };
    let called = |bone: &str| Some(format!("Hero.{bone}"));
    assert_eq!(hit(&mut world, 0.0, 1.88), called("Head"));
    assert_eq!(hit(&mut world, 0.4, 1.5), called("RightArm"));
    // Out past the pill it walks as.
    assert_eq!(hit(&mut world, -0.9, 1.5), called("LeftHand"));
    assert_eq!(hit(&mut world, 0.1, 0.35), called("RightShin"));
    assert_eq!(hit(&mut world, 0.0, 0.35), None, "between its legs");
    assert_eq!(hit(&mut world, 0.4, 1.0), None, "under its arm");
    // Where its limbs have gone.
    world
        .turn_bone3(id, "LeftArm", Some([0.0, 0.0, -80.0]))
        .unwrap();
    assert_eq!(hit(&mut world, -0.9, 1.5), None);
}

#[test]
fn whats_behind_someone_is_met_after_them_and_they_never_shoot_themselves() {
    let (mut world, id) = someone();
    let shape = Shape3 {
        size: [4.0, 4.0, 0.5],
        ..Shape3::default()
    };
    let wall = add(
        &mut world,
        In3d {
            shape: Some(shape),
            collider: Some(Collider3::default()),
            ..In3d::at([0.0, 0.0, 3.0])
        },
    );
    let gun = add(&mut world, In3d::at([0.0, 1.5, 0.0]));
    world.set_parent(gun, Some(id)).unwrap();
    let all: Vec<EntityId> = shoot(&mut world, 0.0, 1.6)
        .iter()
        .map(|hit| hit.id)
        .collect();
    assert_eq!(all, [id, wall]);
    let own = world.shoot3([0.0, 1.6, 0.0], [0.0, 1.6, 5.0], &[gun]);
    assert_eq!(own.iter().map(|hit| hit.id).collect::<Vec<_>>(), [wall]);
    let other = Of3 {
        layers: 2,
        but: &[],
    };
    assert!(
        world
            .shoot3([0.0, 1.6, -5.0], [0.0, 1.6, 5.0], other)
            .is_empty()
    );
}

#[test]
fn someone_limp_is_met_once_as_who_they_are() {
    let (mut world, id) = someone();
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    let head = bone(&world, id, "Head");
    let hits = world.shoot3([head[0], 5.0, 0.0], [head[0], -1.0, 0.0], &[][..]);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].id, id);
    assert_eq!(world.bone_at3(id, hits[0].point), Some("Hero.Head".into()));
}

#[test]
fn a_line_meets_a_pill_and_a_box_where_they_are() {
    let (share, out) = meets_pill([0.0, 0.5, -2.0], [0.0, 0.0, 4.0], 1.0, 0.5).unwrap();
    assert!((share - 0.375).abs() < 1.0e-5 && near(out, [0.0, 0.0, -1.0], 1.0e-4));
    let (share, out) = meets_pill([0.0, 4.0, 0.0], [0.0, -5.0, 0.0], 1.0, 0.5).unwrap();
    assert!((share - 0.5).abs() < 1.0e-5 && near(out, [0.0, 1.0, 0.0], 1.0e-4));
    assert_eq!(
        meets_pill([0.6, 0.5, -2.0], [0.0, 0.0, 4.0], 1.0, 0.5),
        None
    );
    assert_eq!(
        meets_pill([0.4, 1.45, -2.0], [0.0, 0.0, 4.0], 1.0, 0.5),
        None
    );
    let (share, out) = meets_box([-2.0, 0.5, 0.0], [4.0, 0.0, 0.0], [1.0; 3]).unwrap();
    assert!((share - 0.375).abs() < 1.0e-5 && out == [-1.0, 0.0, 0.0]);
    assert_eq!(meets_box([-2.0, 1.1, 0.0], [4.0, 0.0, 0.0], [1.0; 3]), None);
}
