//! Someone going from one level to another and taking their place there:
//! a player walking through a door into a room, and back out.

use crate::world::{EntityId, World};
use std::collections::BTreeMap;

impl World {
    /// Brings `who` of the world `from`, with its children, into this one:
    /// it takes the place of the entity here with its name, so what follows
    /// or names that one follows it, and stands where that one stood. With
    /// none of its name, it stands where it stood in `from`. What it
    /// pointed at and left behind, it points at no longer. Each entity
    /// brought, with what it is here: none for a `who` that's gone.
    pub fn arrive(&mut self, from: &World, who: EntityId) -> BTreeMap<EntityId, EntityId> {
        let mut made = BTreeMap::new();
        let (Some(top), Some(stood)) = (from.get(who), from.world_transform(who)) else {
            return made;
        };
        let holding = self.iter().find(|(_, e)| e.name == top.name);
        let here = holding.and_then(|(id, _)| self.place3(id));
        let onto = match holding.map(|(id, _)| id) {
            None => self.spawn(&top.name, stood),
            Some(id) => {
                self.drop_limbs(id);
                self.let_all_go(id);
                let _ = self.set_parent(id, None);
                let children = self.get(id).map(|e| e.children().to_vec());
                for child in children.unwrap_or_default() {
                    self.despawn(child);
                }
                if let Some(place) = self.place_mut(id) {
                    let position = place.position;
                    *place = stood;
                    place.position = position;
                }
                id
            }
        };
        if let Some(entity) = self.get_mut(onto) {
            entity.take_insides_of(top);
            // On its own now, it stands where the one whose place it takes stood.
            if let Some((stood, is)) = from.place3(who).zip(entity.in3d.as_mut()) {
                is.bone.clear();
                is.put(&crate::in3d::Place3 {
                    at: here.map_or(stood.at, |here| here.at),
                    ..stood
                });
            }
        }
        made.insert(who, onto);
        let mut waiting: Vec<(EntityId, EntityId)> =
            top.children().iter().rev().map(|c| (*c, onto)).collect();
        while let Some((child, parent)) = waiting.pop() {
            let (Some(entity), Some(local)) = (from.get(child), from.local(child)) else {
                continue;
            };
            let id = self.spawn_child(parent, &entity.name, local);
            if let Some(copy) = self.get_mut(id) {
                copy.take_insides_of(entity);
            }
            made.insert(child, id);
            waiting.extend(entity.children().iter().rev().map(|c| (*c, id)));
        }
        for id in made.values() {
            self.stand_up(*id);
            self.stand_up3(*id);
            let Some(entity) = self.get_mut(*id) else {
                continue;
            };
            // Nothing it lay on came along.
            if let Some(body) = entity.body.as_deref_mut() {
                body.asleep = false;
            }
            let body3 = entity.in3d.as_deref_mut().and_then(|is| is.body.as_mut());
            if let Some(going) = body3.and_then(|b| b.going.as_mut()) {
                (going.asleep, going.born) = (false, 0);
            }
            // The way it was walking is on the other level's ground.
            entity.walk = None;
            entity.links.retain_mut(|link| match made.get(&link.to) {
                Some(to) => {
                    link.to = *to;
                    true
                }
                None => false,
            });
            if let Some(camera) = entity.camera.as_deref_mut() {
                camera.follows = camera.follows.and_then(|f| made.get(&f).copied());
                camera.stay_inside = camera.stay_inside.and_then(|m| made.get(&m).copied());
            }
            if let Some(follows) = entity.follows.as_deref_mut() {
                follows.path = follows.path.and_then(|p| made.get(&p).copied());
            }
            // A place it was held by was the other level's: held by one here.
            if let Some(joint) = entity.joint.as_deref_mut()
                && joint.to.is_none()
            {
                joint.forget_there();
                joint.let_go();
            }
            // Joined to what stayed behind, it holds nothing.
            if let Some(joint) = entity.joint.as_deref_mut()
                && let Some(to) = joint.to
            {
                joint.to = made.get(&to).copied();
                joint.off |= joint.to.is_none();
            }
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Transform;

    #[test]
    fn a_lamp_held_by_a_place_hangs_where_it_arrives() {
        use crate::joints::{Is, Joint};
        let mut town = World::default();
        let lamp = town.spawn("Lamp", Transform::at([100.0, 0.0]));
        let entity = town.get_mut(lamp).unwrap();
        entity.collider = Some(crate::colliders::Collider::solid(crate::colliders::NEW_BOX));
        entity.body = Some(Box::default());
        entity.joint = Some(Box::new(Joint::new(Is::Rope)));
        for _ in 0..5 {
            town.step_bodies(1.0 / 60.0, 16.0);
        }
        let mut house = World::default();
        house.spawn("Lamp", Transform::at([2.0, 0.0]));
        let here = house.arrive(&town, lamp)[&lamp];
        for _ in 0..60 {
            house.step_bodies(1.0 / 60.0, 16.0);
        }
        let [x, y] = house.world_transform(here).unwrap().position;
        assert!((x - 2.0).abs() < 0.1 && y.abs() < 0.1, "{x} {y}");
    }

    #[test]
    fn who_comes_back_isn_t_still_carrying_what_they_left() {
        let mut town = World::default();
        let hero = town.spawn("Hero", Transform::at([0.0, 0.0]));
        let load = town.spawn("Load", Transform::at([0.0, 1.0]));
        let entity = town.get_mut(load).unwrap();
        entity.collider = Some(crate::colliders::Collider::solid(crate::colliders::NEW_BOX));
        entity.body = Some(Box::default());
        let lift = town.spawn("Lift", Transform::at([3.0, 0.0]));
        town.carry(hero, load, [0.0, 1.0]).unwrap();
        town.hold_on(hero, lift);
        let mut house = World::default();
        let inside = house.arrive(&town, hero)[&hero];
        assert_eq!(house.carried_by(inside), None);
        let back = town.arrive(&house, inside)[&inside];
        assert_eq!((back, town.carried_by(back)), (hero, None));
        assert!(!town.feet.contains_key(&back));
    }

    #[test]
    fn one_arriving_takes_the_place_of_its_name_and_the_camera_follows_it() {
        let mut town = World::default();
        let hero = town.spawn("Hero", Transform::at([9.0, 9.0]));
        let hat = town.spawn_child(hero, "Hat", Transform::at([0.0, 1.0]));
        town.get_mut(hero).unwrap().tags = vec!["Player".into()];
        let mut house = World::default();
        let stand_in = house.spawn("Hero", Transform::at([2.0, 0.0]));
        house.spawn_child(stand_in, "Old hat", Transform::default());
        let camera = house.spawn("Camera", Transform::default());
        house.get_mut(camera).unwrap().camera = Some(Box::new(crate::cameras::Camera {
            follows: Some(stand_in),
            ..Default::default()
        }));
        let made = house.arrive(&town, hero);
        let here = made[&hero];
        let follows = house.get(camera).unwrap().camera.as_ref().unwrap().follows;
        assert_eq!(follows, Some(here));
        assert_eq!(house.local(here).unwrap().position, [2.0, 0.0]);
        assert_eq!(house.get(here).unwrap().tags, ["Player"]);
        let worn = house.get(here).unwrap().children();
        assert_eq!(worn, [made[&hat]], "its own hat, not the stand-in's");
        // With no one of its name, it's simply there.
        let mut empty = World::default();
        let made = empty.arrive(&town, hero);
        assert_eq!(empty.local(made[&hero]).unwrap().position, [9.0, 9.0]);
    }

    fn solid(at: [f32; 3]) -> crate::in3d::In3d {
        crate::in3d::In3d {
            shape: Some(crate::in3d::Shape3::default()),
            collider: Some(crate::solid3::Collider3::default()),
            ..crate::in3d::In3d::at(at)
        }
    }

    fn put(world: &mut World, name: &str, is: crate::in3d::In3d) -> EntityId {
        let id = world.spawn(name, Transform::default());
        world.get_mut(id).unwrap().in3d = Some(Box::new(is));
        id
    }

    #[test]
    fn one_who_was_on_something_in_3d_arrives_where_they_stood_in_the_world() {
        let mut town = World::default();
        let mut cart = crate::in3d::In3d::at([10.0, 0.0, 5.0]);
        cart.turn = [0.0, 90.0, 0.0];
        let cart = put(&mut town, "Cart", cart);
        let hero = put(&mut town, "Hero", solid([0.0, 1.0, 2.0]));
        town.set_parent(hero, Some(cart)).unwrap();
        let stood = town.place3(hero).unwrap();
        let mut empty = World::default();
        let made = empty.arrive(&town, hero);
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-4);
        let here = empty.place3(made[&hero]).unwrap();
        assert!(near(here.at, stood.at), "{here:?} {stood:?}");
        assert!(near(here.turn.0[2], stood.turn.0[2]), "{here:?} {stood:?}");
        // And where one who holds their place on something there stands.
        let mut house = World::default();
        let hall = put(&mut house, "Hall", crate::in3d::In3d::at([100.0, 0.0, 0.0]));
        let stand_in = put(&mut house, "Hero", solid([1.0, 0.0, 0.0]));
        house.set_parent(stand_in, Some(hall)).unwrap();
        let made = house.arrive(&town, hero);
        let here = house.place3(made[&hero]).unwrap();
        assert!(near(here.at, [101.0, 0.0, 0.0]), "{here:?}");
    }
}
