use crate::clips::{Clip, Clips, Hitbox, Playing};
use crate::colliders::{Collider, NEW_BOX};
use crate::world::{EntityId, Look, Transform, World};
use std::collections::BTreeMap;

/// A slash of four frames at ten a second, looping, its hitbox on frames 2
/// and 3: a box 2 across, its middle 1.5 in front.
pub(crate) fn slash_clips() -> BTreeMap<String, Clips> {
    let mut clips = Clips::new("hero");
    let mut slash = Clip::new("Slash", (1..=4).map(|n| format!("s{n}")).collect());
    slash.fps = 10.0;
    slash.hitboxes.push(Hitbox {
        name: "Blade".to_string(),
        size: [2.0, 1.0],
        offset: [1.5, 0.5],
        frames: vec![2, 3],
        layers: 1,
    });
    clips.clips.push(slash);
    BTreeMap::from([("hero".to_string(), clips)])
}

/// A hero slashing at the start, and a goblin's box `at`.
pub(crate) fn duel(at: [f32; 2]) -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    world.get_mut(hero).unwrap().look = Some(Look {
        clips: Some(Playing::new("hero", "Slash")),
        ..Look::new("")
    });
    let goblin = world.spawn("Goblin", Transform::at(at));
    world.get_mut(goblin).unwrap().collider = Some(Collider::solid(NEW_BOX));
    (world, hero, goblin)
}

#[test]
fn a_hitbox_is_on_only_for_its_frames() {
    let (world, hero, _) = duel([1.5, 0.0]);
    let clips = slash_clips();
    // Frame 1 (0 to 0.1 s): off; frames 2 and 3: on; frame 4: off.
    assert!(world.hitboxes_on(&clips, 0.05).is_empty());
    let on = world.hitboxes_on(&clips, 0.15);
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].0, hero);
    assert_eq!(on[0].2, [[0.5, 0.0], [2.5, 1.0]]);
    assert_eq!(world.hitboxes_on(&clips, 0.25).len(), 1);
    assert!(world.hitboxes_on(&clips, 0.35).is_empty());
}

#[test]
fn a_hitbox_strikes_what_it_overlaps_on_its_layers_never_its_family() {
    let clips = slash_clips();
    let (mut world, hero, goblin) = duel([1.5, 0.0]);
    let on = world.hitboxes_on(&clips, 0.15);
    let strikes = world.strikes(&on, 16.0);
    assert_eq!(strikes.len(), 1);
    assert_eq!((strikes[0].by, strikes[0].what), (hero, goblin));
    assert_eq!(strikes[0].hitbox, "Blade");
    // On another layer: not struck.
    world
        .get_mut(goblin)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 2;
    assert!(world.strikes(&on, 16.0).is_empty());
    // The hero's own child, in the blade's way: not struck.
    let shield = world.spawn_child(hero, "Shield", Transform::at([1.5, 0.0]));
    world.get_mut(shield).unwrap().collider = Some(Collider::solid(NEW_BOX));
    assert!(world.strikes(&on, 16.0).is_empty());
}

#[test]
fn a_mirrored_hitbox_strikes_behind() {
    let clips = slash_clips();
    let (mut world, _, _) = duel([-1.5, 0.0]);
    let on = world.hitboxes_on(&clips, 0.15);
    assert!(world.strikes(&on, 16.0).is_empty());
    let hero = world.iter().find(|(_, e)| e.name == "Hero").unwrap().0;
    world.parts_mut(hero).unwrap().1.flip_x = true;
    let on = world.hitboxes_on(&clips, 0.15);
    assert_eq!(world.strikes(&on, 16.0).len(), 1);
}

#[test]
fn hitboxes_are_saved_with_their_clip_and_bad_ones_refused() {
    let clips = slash_clips();
    let file = &clips["hero"];
    let text = crate::clips::write(file);
    assert!(text.contains("[[clip.hitbox]]"), "{text}");
    assert_eq!(&crate::clips::read(&text).unwrap(), file);
    for (from, to, why) in [
        ("frames = [2, 3]", "frames = [0, 3]", "count from 1"),
        (
            "size = [2.0, 1.0]",
            "size = [2.0, -1.0]",
            "too big or not a number",
        ),
    ] {
        let bad = text.replacen(from, to, 1);
        assert_ne!(bad, text, "{from}");
        let refused = crate::clips::read(&bad).unwrap_err();
        assert!(refused.0.contains(why), "{refused}");
    }
}

#[test]
fn a_hitbox_goes_to_the_other_side_with_a_mirrored_animation() {
    use crate::clips::{Facing, Ways};
    let mut clips = slash_clips();
    let slash = &mut clips.get_mut("hero").unwrap().clips[0];
    slash.set_ways(Ways::Four);
    let (mut world, hero, _) = duel([1.5, 0.0]);
    let look = world.get_mut(hero).unwrap().look.as_mut().unwrap();
    look.clips.as_mut().unwrap().facing = Facing::Left;
    assert_eq!(
        world.hitboxes_on(&clips, 0.15)[0].2,
        [[0.5, 0.0], [2.5, 1.0]]
    );
    clips.get_mut("hero").unwrap().clips[0].mirrors = true;
    let on = world.hitboxes_on(&clips, 0.15);
    assert_eq!(on[0].2, [[-2.5, 0.0], [-0.5, 1.0]]);
}
