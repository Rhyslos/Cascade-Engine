use crate::skeletons::*;
use std::collections::HashMap;

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

/// A body standing up from the entity's place, and an arm from its top
/// pointing right.
fn soldier() -> Skeleton {
    let body = Bone {
        length: 20.0,
        ..Bone::new("Body", None)
    };
    let arm = Bone {
        turn: -90.0,
        length: 10.0,
        ..Bone::new("Arm", Some(&body))
    };
    Skeleton {
        clips: Vec::new(),
        bones: vec![body, arm],
    }
}

#[test]
fn a_bone_hangs_from_its_parents_end_and_turns_with_it() {
    let skeleton = soldier();
    let placed = skeleton.pose(&HashMap::new());
    assert!(near(placed[0].end, [0.0, 20.0]));
    assert!(near(placed[1].start, [0.0, 20.0]));
    assert!(near(placed[1].end, [10.0, 20.0]), "{:?}", placed[1]);
    // Game code turns the body: the arm goes along.
    let turns = HashMap::from([("Body".to_string(), 0.0)]);
    let placed = skeleton.pose(&turns);
    assert!(near(placed[1].start, [20.0, 0.0]));
    assert!(near(placed[1].end, [20.0, -10.0]), "{:?}", placed[1]);
}

#[test]
fn a_picture_is_pinned_to_its_joint() {
    let placed = Placed {
        start: [5.0, 5.0],
        end: [5.0, 15.0],
        angle: 0.0,
    };
    // A 10 by 4 picture pinned by its left middle: its feet are 5 right
    // and 2 down from the joint.
    assert!(near(
        picture_feet(&placed, [0.0, 2.0], [10.0, 4.0], 0.0),
        [10.0, 3.0]
    ));
    // Turned a quarter from how it's drawn.
    assert!(near(
        picture_feet(&placed, [0.0, 2.0], [10.0, 4.0], 90.0),
        [7.0, 10.0]
    ));
}

#[test]
fn a_skeleton_reads_back_as_written() {
    let mut skeleton = soldier();
    skeleton.bones[1].picture = "abc123".to_string();
    skeleton.bones[1].piece = Some("arm".to_string());
    skeleton.bones[1].pin = [1.0, 2.5];
    assert_eq!(read(&write(&skeleton)).unwrap(), skeleton);
}

#[test]
fn a_file_it_cant_use_says_why() {
    let mut twice = soldier();
    twice.bones[1].name = "Body".to_string();
    let mut lost = soldier();
    lost.bones[1].parent = Some("Leg".to_string());
    let mut looped = soldier();
    looped.bones[0].parent = Some("Arm".to_string());
    let mut badly_named = soldier();
    badly_named.bones[0].name = "my body".to_string();
    let mut far = soldier();
    far.bones[0].length = f32::INFINITY;
    for (skeleton, says) in [
        (twice, "two bones"),
        (lost, "isn't there"),
        (looped, "below itself"),
        (badly_named, "can't use"),
        (far, "too far"),
    ] {
        let text = write(&skeleton);
        let why = read(&text).map(|_| ()).unwrap_err().0;
        assert!(why.contains(says), "{why}");
    }
    assert!(read("format = 99\n").unwrap_err().0.contains("newer"));
    assert!(read("this isn't toml [").unwrap_err().0.contains("damaged"));
}

#[test]
fn new_names_are_free() {
    let skeleton = soldier();
    assert_eq!(skeleton.free_name("Leg"), "Leg");
    assert_eq!(skeleton.free_name("Arm"), "Arm2");
}

#[test]
fn any_text_is_read_or_refused_without_crashing() {
    for text in [
        "",
        "format = 1\n[[bone]]\nname = \"A\"\nparent = \"A\"\n",
        "[[bone]]\nname = 3",
    ] {
        let _ = read(text);
    }
}

/// A body standing up 20, an upper arm and a forearm of 10 each from its
/// top, the forearm reaching for a gun held out from the body's top.
fn gunner(bend: Bend) -> Skeleton {
    let body = Bone {
        length: 20.0,
        ..Bone::new("Body", None)
    };
    let upper = Bone {
        turn: -90.0,
        length: 10.0,
        ..Bone::new("Upper", Some(&body))
    };
    let fore = Bone {
        length: 10.0,
        reach: Some(Reach {
            bone: "Gun".to_string(),
            grip: [4.0, 0.0],
            bend,
        }),
        ..Bone::new("Fore", Some(&upper))
    };
    let gun = Bone {
        turn: -90.0,
        length: 20.0,
        joint: [20.0, -10.0],
        ..Bone::new("Gun", Some(&body))
    };
    Skeleton {
        clips: Vec::new(),
        bones: vec![body, upper, fore, gun],
    }
}

fn length(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

#[test]
fn a_reaching_bone_holds_its_grip() {
    let skeleton = gunner(Bend::Down);
    let placed = skeleton.pose(&HashMap::new());
    // The gun starts 10 right of the body's top, its grip 4 further.
    let grip = skeleton.grip(2, &placed).unwrap();
    assert!(near(grip, [14.0, 20.0]), "{grip:?}");
    assert!(near(placed[2].end, grip), "{:?}", placed[2]);
    // The arm keeps its lengths, joined at the elbow.
    assert!(near(placed[1].end, placed[2].start));
    assert!((length(placed[1].start, placed[1].end) - 10.0).abs() < 1e-3);
    // Bending down, the elbow is below the line to the grip.
    assert!(placed[1].end[1] < 20.0, "{:?}", placed[1]);
}

#[test]
fn the_elbow_bends_the_way_set() {
    let skeleton = gunner(Bend::Up);
    let placed = skeleton.pose(&HashMap::new());
    assert!(placed[1].end[1] > 20.0, "{:?}", placed[1]);
    assert!(near(placed[2].end, skeleton.grip(2, &placed).unwrap()));
}

#[test]
fn the_hands_follow_a_gun_game_code_turns() {
    let skeleton = gunner(Bend::Down);
    // Game code points the gun up a little: the grip moves, the hand too.
    let turns = HashMap::from([("Gun".to_string(), -60.0)]);
    let placed = skeleton.pose(&turns);
    let grip = skeleton.grip(2, &placed).unwrap();
    assert!(!near(grip, [14.0, 20.0]));
    assert!(near(placed[2].end, grip), "{:?} {grip:?}", placed[2]);
}

#[test]
fn a_grip_out_of_reach_is_pointed_at_with_the_arm_straight() {
    let mut skeleton = gunner(Bend::Down);
    skeleton.bones[3].joint = [20.0, -100.0];
    let placed = skeleton.pose(&HashMap::new());
    let grip = skeleton.grip(2, &placed).unwrap();
    let start = placed[1].start;
    // The arm is straight, 20 long, pointing at the grip.
    assert!((length(start, placed[2].end) - 20.0).abs() < 1e-2);
    let way = [grip[0] - start[0], grip[1] - start[1]];
    let reach = [placed[2].end[0] - start[0], placed[2].end[1] - start[1]];
    assert!((way[0] * reach[1] - way[1] * reach[0]).abs() < 1e-1);
}

#[test]
fn the_own_pose_ignores_reaching() {
    let skeleton = gunner(Bend::Down);
    let rest = skeleton.rest();
    // The forearm carries on straight from the upper arm, as the file has it.
    assert!(near(rest[2].end, [20.0, 20.0]), "{:?}", rest[2]);
}

#[test]
fn reaching_is_saved_and_read_back() {
    let skeleton = gunner(Bend::Up);
    let text = write(&skeleton);
    assert!(text.contains("[bone.reach]"), "{text}");
    assert_eq!(read(&text).unwrap(), skeleton);
}

#[test]
fn reaching_for_a_bone_that_moves_with_the_arm_is_refused() {
    let mut skeleton = gunner(Bend::Down);
    skeleton.bones[3].parent = Some("Fore".to_string());
    let why = read(&write(&skeleton)).unwrap_err();
    assert!(why.0.contains("chase itself"), "{why}");
    skeleton.bones[2].reach.as_mut().unwrap().bone = "Nobody".to_string();
    let why = read(&write(&skeleton)).unwrap_err();
    assert!(why.0.contains("isn't there"), "{why}");
}

fn pose(at: f32, turns: &[(&str, f32)]) -> Pose {
    Pose {
        at,
        turns: turns.iter().map(|(n, t)| (n.to_string(), *t)).collect(),
    }
}

/// A walk: the arm swinging from -30 to 30 and back in a second.
fn walk(looping: bool) -> BoneClip {
    BoneClip {
        name: "Walk".to_string(),
        length: 1.0,
        looping,
        poses: vec![pose(0.0, &[("Arm", -30.0)]), pose(0.5, &[("Arm", 30.0)])],
    }
}

fn arm(clip: &BoneClip, moment: f32) -> f32 {
    clip.turns_at(moment)["Arm"]
}

#[test]
fn a_bone_turns_smoothly_between_poses() {
    let clip = walk(true);
    assert!((arm(&clip, 0.0) + 30.0).abs() < 1e-3);
    assert!((arm(&clip, 0.25) - 0.0).abs() < 1e-3);
    assert!((arm(&clip, 0.5) - 30.0).abs() < 1e-3);
    // Looping, the last pose turns on to the first.
    assert!((arm(&clip, 0.75) - 0.0).abs() < 1e-3);
}

#[test]
fn played_once_a_clip_stays_on_its_last_pose() {
    let clip = walk(false);
    assert!((arm(&clip, 0.75) - 30.0).abs() < 1e-3);
    assert_eq!(clip.moment(5.0), 1.0);
    assert!(clip.ended(1.0) && !clip.ended(0.9));
    assert_eq!(walk(true).moment(1.25), 0.25);
    assert!(!walk(true).ended(100.0));
}

#[test]
fn a_bone_turns_the_short_way_round() {
    let clip = BoneClip {
        poses: vec![pose(0.0, &[("Arm", 170.0)]), pose(1.0, &[("Arm", -170.0)])],
        ..walk(false)
    };
    // From 170 to -170 is 20 degrees through 180, not 340 back through 0.
    let half = arm(&clip, 0.5);
    assert!((half.rem_euclid(360.0) - 180.0).abs() < 1e-3, "{half}");
}

#[test]
fn a_clip_with_no_poses_turns_nothing() {
    assert!(BoneClip::new("Idle").turns_at(0.3).is_empty());
}

#[test]
fn keying_a_pose_puts_it_in_time_order_in_place_of_one_there() {
    let mut clip = walk(true);
    clip.key(pose(0.25, &[("Arm", 5.0)]));
    clip.key(pose(0.5, &[("Arm", 50.0)]));
    let times: Vec<f32> = clip.poses.iter().map(|p| p.at).collect();
    assert_eq!(times, [0.0, 0.25, 0.5]);
    assert_eq!(clip.poses[2].turns["Arm"], 50.0);
}

#[test]
fn clips_are_saved_and_read_back() {
    let mut skeleton = soldier();
    skeleton.clips.push(walk(true));
    skeleton.clips.push(BoneClip::new("Idle"));
    let text = write(&skeleton);
    assert!(
        text.contains("[[clip]]") && text.contains("loop = true"),
        "{text}"
    );
    assert_eq!(read(&text).unwrap(), skeleton);
    assert_eq!(skeleton.free_clip_name(), "Animation");
}

#[test]
fn a_clip_it_cant_use_says_why() {
    let cases = [
        (
            BoneClip {
                name: "2nd".into(),
                ..walk(true)
            },
            "can't use",
        ),
        (
            BoneClip {
                length: 0.0,
                ..walk(true)
            },
            "seconds long",
        ),
        (
            BoneClip {
                poses: vec![pose(2.0, &[])],
                ..walk(true)
            },
            "outside its length",
        ),
        (
            BoneClip {
                poses: vec![pose(0.5, &[]), pose(0.2, &[])],
                ..walk(true)
            },
            "out of time order",
        ),
    ];
    for (clip, why) in cases {
        let mut skeleton = soldier();
        skeleton.clips.push(clip);
        let refused = read(&write(&skeleton)).unwrap_err();
        assert!(refused.0.contains(why), "{refused} / {why}");
    }
    let mut skeleton = soldier();
    skeleton.clips = vec![walk(true), walk(false)];
    assert!(
        read(&write(&skeleton))
            .unwrap_err()
            .0
            .contains("two animations")
    );
}

#[test]
fn an_entity_plays_its_clip_from_when_it_started_with_codes_turns_over_it() {
    let mut skeleton = soldier();
    skeleton.clips.push(walk(true));
    let mut on = OnEntity {
        clip: Some("Walk".to_string()),
        started: 10.0,
        ..OnEntity::default()
    };
    // A quarter of a second in, the arm is halfway through its swing.
    assert!(on.turns_at(&skeleton, 10.25)["Arm"].abs() < 1e-3);
    on.turns.insert("Arm".to_string(), 45.0);
    assert_eq!(on.turns_at(&skeleton, 10.25)["Arm"], 45.0);
    // A clip the skeleton doesn't have plays nothing.
    on.clip = Some("Gone".to_string());
    on.turns.clear();
    assert!(on.turns_at(&skeleton, 10.25).is_empty());
}

#[test]
fn no_pose_goes_past_the_furthest_a_skeleton_reaches() {
    let skeleton = gunner(Bend::Up);
    let far = skeleton.furthest(|_| 0.0);
    let mut random = crate::random::Random::new(5);
    for _ in 0..500 {
        let turns: HashMap<String, f32> = skeleton
            .bones
            .iter()
            .map(|b| (b.name.clone(), random.float() as f32 * 720.0 - 360.0))
            .collect();
        for placed in skeleton.pose(&turns) {
            for point in [placed.start, placed.end] {
                assert!(
                    length(point, [0.0, 0.0]) <= far + 1e-3,
                    "{point:?} past {far}"
                );
            }
        }
    }
    // A picture reaching past its bone is counted too.
    assert!(skeleton.furthest(|_| 100.0) > far + 50.0);
}

#[test]
fn a_damaged_file_is_read_or_refused_and_what_reads_poses_and_plays() {
    let mut skeleton = gunner(Bend::Down);
    skeleton.clips.push(walk(true));
    let base = write(&skeleton);
    let mut random = crate::random::Random::new(11);
    for _ in 0..500 {
        let mut bytes = base.clone().into_bytes();
        for _ in 0..4 {
            let at = random.int(0, bytes.len() as i64 - 1) as usize;
            bytes[at] = random.int(32, 126) as u8;
        }
        if let Ok(read) = read(&String::from_utf8_lossy(&bytes)) {
            let on = OnEntity {
                clip: read.clips.first().map(|c| c.name.clone()),
                ..OnEntity::default()
            };
            for time in [0.0, 0.3, 7.5] {
                let placed = read.pose(&on.turns_at(&read, time));
                assert_eq!(placed.len(), read.bones.len());
            }
            let _ = read.furthest(|_| 0.0);
        }
    }
}

#[test]
fn posing_by_bone_gives_exactly_the_pose_by_name() {
    // Random skeletons (bones in any order, a missing parent, arms that
    // reach for a gun), random clips and turns from code: the pose found
    // by each bone's place in the list is the very pose found by names.
    for seed in 0..60u64 {
        let mut n = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(7);
        let mut next = |below: u64| {
            n = n
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (n >> 33) % below.max(1)
        };
        let count = 2 + next(8) as usize;
        let mut bones: Vec<Bone> = Vec::new();
        for at in 0..count {
            let parent = match next(4) {
                0 => None,
                1 => Some("Nobody".to_string()),
                _ => Some(format!("B{}", next(count as u64))),
            };
            bones.push(Bone {
                name: format!("B{at}"),
                parent: parent.filter(|p| *p != format!("B{at}")),
                joint: [next(9) as f32 - 4.0, next(9) as f32 - 4.0],
                length: 2.0 + next(10) as f32,
                turn: next(360) as f32 - 180.0,
                reach: (next(4) == 0).then(|| Reach {
                    bone: format!("B{}", next(count as u64)),
                    grip: [next(5) as f32, 1.0],
                    bend: if next(2) == 0 { Bend::Up } else { Bend::Down },
                }),
                ..Bone::new(&format!("B{at}"), None)
            });
        }
        let mut clip = BoneClip::new("Walk");
        clip.looping = next(2) == 0;
        for p in 0..1 + next(4) {
            let mut turns = std::collections::BTreeMap::new();
            for b in 0..count {
                if next(3) != 0 {
                    turns.insert(format!("B{b}"), next(360) as f32 - 180.0);
                }
            }
            turns.insert("Ghost".to_string(), 12.0);
            clip.key(Pose {
                at: p as f32 * 0.3,
                turns,
            });
        }
        let skeleton = Skeleton {
            bones,
            clips: vec![clip],
        };
        let mut code = HashMap::new();
        if next(2) == 0 {
            code.insert(format!("B{}", next(count as u64)), 33.0);
        }
        let on = OnEntity {
            file: "s".to_string(),
            clip: Some("Walk".to_string()),
            turns: code,
            ..Default::default()
        };
        for time in [0.0, 0.17, 0.55, 1.3, 4.9] {
            let by_name = skeleton.pose(&on.turns_at(&skeleton, time));
            let by_bone = skeleton.pose_by_bone(on.turns_by_bone(&skeleton, time));
            assert_eq!(by_name, by_bone, "seed {seed}, time {time}");
        }
    }
}
