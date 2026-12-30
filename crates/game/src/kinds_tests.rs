use crate::history::History;
use crate::kinds::Kind;
use crate::world::{Transform, World};

fn slow(world: &World, kind: Kind) -> Vec<crate::world::EntityId> {
    world
        .iter()
        .filter(|(_, e)| match kind {
            Kind::Clips => e.look.as_ref().is_some_and(|l| l.clips.is_some()),
            Kind::Zone => e.zone.is_some(),
            Kind::Projectile => e.projectile.is_some(),
            Kind::Camera => e.camera.is_some(),
            Kind::Follows => e.follows.is_some(),
            Kind::CameraArea => e.camera_area.is_some(),
            Kind::Character => e.character.is_some(),
            Kind::Parallax => e.parallax.is_some(),
            Kind::Effect => e.effect.is_some(),
            Kind::Walk => e.walk.is_some(),
            Kind::Light => e.light.is_some(),
            Kind::Sound => e.sound.is_some(),
            Kind::Trail => e.trail.is_some(),
            Kind::Body => e.body.is_some(),
            Kind::Trace => e.trace.is_some(),
            Kind::Joint => e.joint.is_some(),
            Kind::Breaks => e.breaks.is_some(),
            Kind::Strand => e.strand.is_some(),
            Kind::Skeleton => e.skeleton.is_some(),
            Kind::Limp => e.skeleton.as_ref().is_some_and(|s| s.limp.is_some()),
            Kind::Area => e.zone.as_ref().is_some_and(|z| z.area.is_some()),
            Kind::Shape3 => e.in3d.as_ref().is_some_and(|i| i.shape.is_some()),
            Kind::Block3 => {
                let shape = e.in3d.as_ref().and_then(|i| i.shape.as_ref());
                shape.is_some_and(|shape| shape.block.is_some())
            }
            Kind::Model3 => e.in3d.as_ref().is_some_and(|i| i.model.is_some()),
            Kind::OnBone3 => e.in3d.as_ref().is_some_and(|i| !i.bone.is_empty()),
            Kind::Ground3 => e.in3d.as_ref().is_some_and(|i| i.ground.is_some()),
            Kind::Line3 => e.in3d.as_ref().is_some_and(|i| i.line.is_some()),
            Kind::Area3 => e.in3d.as_ref().is_some_and(|i| i.area.is_some()),
            Kind::Collider3 => e.in3d.as_ref().is_some_and(|i| i.collider.is_some()),
            Kind::Body3 => e.in3d.as_ref().is_some_and(|i| i.body.is_some()),
            Kind::Character3 => e.in3d.as_ref().is_some_and(|i| i.character.is_some()),
            Kind::Sun3 => e.in3d.as_ref().is_some_and(|i| i.sun.is_some()),
            Kind::Light3 => e.in3d.as_ref().is_some_and(|i| i.light.is_some()),
            Kind::Dressed3 => {
                let shape = e.in3d.as_ref().and_then(|i| i.shape.as_ref());
                shape.is_some_and(|shape| !shape.material.is_empty())
            }
            Kind::Broken3 => e.in3d.as_ref().is_some_and(|i| i.broken.is_some()),
            Kind::Camera3 => e.in3d.as_ref().is_some_and(|i| i.camera.is_some()),
        })
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn the_lists_follow_parts_added_removed_and_entities_taken_away_in_the_levels_order() {
    let mut world = World::default();
    let ids: Vec<_> = (0..10)
        .map(|n| world.spawn(&format!("E{n}"), Transform::default()))
        .collect();
    assert!(world.having(Kind::Projectile).is_empty());
    for id in [ids[7], ids[2], ids[5]] {
        world.get_mut(id).unwrap().projectile = Some(Default::default());
    }
    assert_eq!(world.having(Kind::Projectile), [ids[2], ids[5], ids[7]]);
    world.get_mut(ids[5]).unwrap().projectile = None;
    world.get_mut(ids[3]).unwrap().camera = Some(Default::default());
    world.despawn(ids[7]);
    assert_eq!(world.having(Kind::Projectile), [ids[2]]);
    assert_eq!(world.having(Kind::Camera), [ids[3]]);
    // A slot reused by a new entity is the new one's.
    let again = world.spawn("New", Transform::default());
    assert_eq!(again.slot(), ids[7].slot());
    assert_eq!(world.having(Kind::Projectile), [ids[2]]);
    world.get_mut(again).unwrap().projectile = Some(Default::default());
    assert_eq!(world.having(Kind::Projectile), [ids[2], again]);
    for kind in [
        Kind::Clips,
        Kind::Zone,
        Kind::Projectile,
        Kind::Camera,
        Kind::Follows,
        Kind::CameraArea,
        Kind::Character,
    ] {
        assert_eq!(world.having(kind), slow(&world, kind), "{kind:?}");
    }
}

#[test]
fn undo_and_a_copied_world_keep_the_lists_true() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    assert!(world.having(Kind::Zone).is_empty());
    let mut history = History::new(&world);
    world.get_mut(a).unwrap().zone = Some(crate::zones::Zone::default());
    history.commit(&world, "Zone");
    assert_eq!(world.having(Kind::Zone), [a]);
    let copy = world.clone();
    history.undo(&mut world);
    assert!(world.having(Kind::Zone).is_empty());
    assert_eq!(copy.having(Kind::Zone), [a], "the copy keeps its own");
}

#[test]
fn the_tag_lists_follow_tags_added_removed_and_entities_taken_away() {
    let mut world = World::default();
    let ids: Vec<_> = (0..6)
        .map(|n| world.spawn(&format!("E{n}"), Transform::default()))
        .collect();
    assert!(world.tagged("Enemy").is_empty());
    for id in [ids[4], ids[1]] {
        world.get_mut(id).unwrap().tags.push("Enemy".into());
    }
    world.get_mut(ids[1]).unwrap().tags.push("Boss".into());
    assert_eq!(world.tagged("Enemy"), [ids[1], ids[4]]);
    assert_eq!(world.tagged("Boss"), [ids[1]]);
    world.get_mut(ids[1]).unwrap().tags.retain(|t| t != "Enemy");
    world.despawn(ids[4]);
    assert!(world.tagged("Enemy").is_empty());
    assert_eq!(world.tagged("Boss"), [ids[1]]);
    // Undo puts a tag back, and the list follows.
    let mut history = History::new(&world);
    world.get_mut(ids[2]).unwrap().tags.push("Enemy".into());
    history.commit(&world, "Tag");
    assert_eq!(world.tagged("Enemy"), [ids[2]]);
    history.undo(&mut world);
    assert!(world.tagged("Enemy").is_empty());
    let slow: Vec<_> = world
        .iter()
        .filter(|(_, e)| e.tags.iter().any(|t| t == "Boss"))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(world.tagged("Boss"), slow);
}

#[test]
fn changed_entities_are_given_once_to_who_asks() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let b = world.spawn("B", Transform::default());
    assert_eq!(world.take_changed(), [a, b], "every one, the first time");
    assert!(world.take_changed().is_empty());
    world.get_mut(b).unwrap().hidden = true;
    world.get_mut(b).unwrap().hidden = false;
    // A move isn't a change of what it is.
    world.place_mut(a).unwrap().position[0] = 1.0;
    assert_eq!(world.take_changed(), [b]);
    world.despawn(b);
    assert!(world.take_changed().is_empty());
    assert_eq!(world.clone().take_changed(), [a], "every one in a copy");
}

#[test]
fn a_stamp_is_new_after_any_change_to_it_or_what_its_on_and_never_anothers() {
    let mut world = World::default();
    let [on, id, other] = ["On", "It", "Other"].map(|n| world.spawn(n, Transform::default()));
    world.set_parent(id, Some(on)).unwrap();
    let was = world.stamp3(id);
    assert!(was.is_some());
    world.get_mut(other).unwrap().hidden = true;
    assert_eq!(world.stamp3(id), was, "nothing to do with it");
    let mut copy = world.clone();
    assert_eq!(copy.stamp3(id), was, "the same in a copy");
    world.get_mut(on).unwrap().hidden = true;
    copy.get_mut(on).unwrap().hidden = true;
    let all = [was, world.stamp3(id), copy.stamp3(id)];
    assert!(all[0] < all[1] && all[1] < all[2], "{all:?}");
    world.set_parent(id, None).unwrap();
    assert!(world.stamp3(id) > all[1]);
    world.despawn(id);
    assert_eq!(world.stamp3(id), None);
}
