use super::*;
use game::moves3::Moves3;
use models::{Animation, Bone, Skeleton, Stand};
use std::sync::Arc;

/// A model with one foot under its hips, and an animation Walk of a second, that
/// `is` so.
pub(in crate::editor) fn known(is: &ModelIs) -> Known3 {
    let bone = |name: &str, on: Option<usize>, up: f32| Bone {
        name: name.into(),
        on,
        stands: Stand {
            at: [0.0, up, 0.0],
            ..Stand::default()
        },
    };
    let model = models::Model {
        skeleton: Some(Skeleton {
            bones: vec![bone("Hips", None, 1.0), bone("LeftFoot", Some(0), -1.0)],
            hooks: Vec::new(),
            root: models::STRAIGHT,
        }),
        animations: vec![Animation {
            name: "Walk".into(),
            long: 1.0,
            ..Animation::default()
        }],
        ..models::Model::default()
    };
    let shell = models::Shell::new(vec![[[0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]]);
    Known3 {
        called: "Hero".into(),
        worked: Default::default(),
        shell: Arc::new(game::in3d::Shell3::new(shell)),
        is: Arc::new(is.clone()),
        moves: Moves3::of(&model).map(Arc::new),
    }
}

/// Does `asked` in turn on the timeline of the animation shown.
fn on_it(is: &mut ModelIs, motion: &mut Motion, asked: &[Asked]) {
    for asked in asked {
        let known = known(is);
        let own = motion.own(&known).unwrap();
        change(is, motion, &own, *asked, "dust");
    }
}

fn shown(is: &ModelIs) -> Motion {
    let mut motion = Motion::default();
    motion.show(&known(is), "Walk");
    motion
}

#[test]
fn its_trimmed_and_marked_on_its_timeline() {
    let mut is = ModelIs::default();
    let mut motion = shown(&is);
    on_it(
        &mut is,
        &mut motion,
        &[
            Asked::Uses([0.25, 1.0]),
            Asked::Goes(0.5),
            Asked::Adds(MOMENTS),
            Asked::Adds(HEARD),
        ],
    );
    let walk = &is.animations["Walk"];
    assert_eq!((walk.from, walk.to), (0.25, None));
    assert_eq!((walk.moments[0].at, walk.hears[0].at), (0.5, 0.5));
    assert_eq!(walk.moments[0].moment, "dust");
    assert_eq!(motion.marked, Some(Marked::Heard(0)));
    let moves = [Asked::Moves(HEARD, 0, 0.75), Asked::Copies(HEARD, 0)];
    on_it(&mut is, &mut motion, &moves);
    let at: Vec<f32> = is.animations["Walk"].hears.iter().map(|h| h.at).collect();
    assert_eq!(at, [0.75, 0.75 + A_STEP]);
    // A moment that code hears is on both lanes, and is one thing.
    is.animations.get_mut("Walk").unwrap().moments[0].hears = "Boom".into();
    on_it(&mut is, &mut motion, &[Asked::Picks(HEARD, 2)]);
    assert_eq!(motion.marked, Some(Marked::Moment(0)));
    let gone = [
        Asked::Deletes(HEARD, 2),
        Asked::Deletes(HEARD, 1),
        Asked::Deletes(HEARD, 0),
        Asked::Uses([0.0, 1.0]),
    ];
    on_it(&mut is, &mut motion, &gone);
    assert!(is.animations.is_empty(), "as its file has it: {is:?}");
}

#[test]
fn its_feet_are_found_until_theyre_put_by_hand() {
    let mut is = ModelIs::default();
    let whole = |is: &ModelIs| lanes_of(&known(is).own("Walk").unwrap(), &str::to_string, None);
    let feet = &whole(&is)[FEET];
    assert_eq!((feet.marks[0].words.as_str(), feet.adds), ("Left", None));
    assert!(feet.marks[0].still);
    let feet = known(&is).own("Walk").unwrap().feet().to_vec();
    said(&mut is, "Walk").feet = Some(feet);
    let mut motion = shown(&is);
    let ask = [
        Asked::Stretches(FEET, 0, [0.0, 0.25]),
        Asked::Goes(0.5),
        Asked::Adds(FEET),
        Asked::Moves(FEET, 1, 0.75),
    ];
    on_it(&mut is, &mut motion, &ask);
    let feet = is.animations["Walk"].feet.as_ref().unwrap();
    assert_eq!((feet[0].from, feet[0].to), (0.0, 0.25));
    assert_eq!((feet[1].bone.as_str(), feet[1].from), ("LeftFoot", 0.75));
    assert!(!whole(&is)[FEET].marks[1].still);
}

#[test]
fn a_strike_is_put_on_the_hand_and_goes_as_the_others_do() {
    let mut is = ModelIs::default();
    let mut motion = shown(&is);
    let ask = [
        Asked::Goes(0.25),
        Asked::Adds(STRIKES),
        Asked::Copies(STRIKES, 0),
        Asked::Stretches(STRIKES, 0, [0.25, 0.5]),
        Asked::Moves(STRIKES, 1, 0.5),
    ];
    on_it(&mut is, &mut motion, &ask);
    let strikes = &is.animations["Walk"].strikes;
    let names: Vec<&str> = strikes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Swing", "Swing2"]);
    assert_eq!((strikes[0].from, strikes[0].to), (0.25, 0.5));
    assert_eq!(strikes[1].from, 0.5);
    // With no hand, it's the last bone, and it reaches on past it.
    assert_eq!(strikes[0].bone, "LeftFoot");
    assert!(strikes[0].reach[1] < -0.2, "{:?}", strikes[0].reach);
    on_it(&mut is, &mut motion, &[Asked::Deletes(STRIKES, 0)]);
    assert_eq!(is.animations["Walk"].strikes.len(), 1);
}

#[test]
fn one_is_renamed_cut_again_and_put_back() {
    let mut is = ModelIs::default();
    let mut motion = shown(&is);
    let mut ask = |is: &mut ModelIs, key: &str, asked: Wanted| {
        let known = known(is);
        change_whole(is, &mut motion, &known, (key, asked))
    };
    let called = |name: &str| Wanted::Called(name.to_string());
    ask(&mut is, "Walk", called("Stroll")).unwrap();
    ask(&mut is, "Walk", Wanted::Cut).unwrap();
    let names = |is: &ModelIs| -> Vec<String> {
        known(is).owns().map(|own| own.name.to_string()).collect()
    };
    assert_eq!(names(&is), ["Stroll", "Stroll2"]);
    let why = ask(&mut is, "Stroll2", called("Stroll")).unwrap_err();
    assert!(why.contains("called Stroll already"), "{why}");
    let why = ask(&mut is, "Stroll2", called("2 left")).unwrap_err();
    assert!(
        why.contains("letter first") || why.contains("starting with a letter"),
        "{why}"
    );
    ask(&mut is, "Stroll2", called("Turn")).unwrap();
    assert_eq!(names(&is), ["Stroll", "Turn"]);
    ask(&mut is, "Walk", Wanted::AsMade).unwrap();
    ask(&mut is, "Stroll2", Wanted::Deleted).unwrap();
    assert_eq!(is, ModelIs::default());
    assert_eq!(motion.shown, None);
}

#[test]
fn a_level_follows_an_animation_thats_renamed() {
    let mut editor = Editor::headless();
    let id = AssetId::parse("a1b2c3d4e5f60718").unwrap();
    let hero = editor
        .world
        .spawn("Hero", game::world::Transform::default());
    editor.world.get_mut(hero).unwrap().in3d = Some(Box::new(game::in3d::In3d {
        model: Some(game::in3d::Model3 {
            file: id.as_str().into(),
            animation: "Walk".into(),
            ..Default::default()
        }),
        ..Default::default()
    }));
    let mut is = ModelIs::default();
    said(&mut is, "Walk").name = "Stroll".into();
    editor.follow_animations(id, &ModelIs::default(), &is);
    let starts = |editor: &Editor| {
        let is = editor.world.in3d(hero).unwrap();
        is.model.as_ref().unwrap().animation.clone()
    };
    assert_eq!(starts(&editor), "Stroll");
    editor.follow_animations(id, &is, &ModelIs::default());
    assert_eq!(starts(&editor), "Walk");
    // A mix too, called one thing and then another before it's saved.
    let of = |name: &str| ModelIs {
        mixes: [(name.to_string(), Default::default())].into(),
        ..ModelIs::default()
    };
    let model = editor.world.get_mut(hero).unwrap().in3d.as_mut().unwrap();
    model.model.as_mut().unwrap().animation = "Moving".into();
    let called = [("Moving", "Goes"), ("Goes", "Runs")];
    let called = called.map(|(was, now)| (id, was.to_string(), now.to_string()));
    editor.model_page.mixes_called.extend(called);
    editor.follow_animations(id, &of("Moving"), &of("Runs"));
    assert_eq!(starts(&editor), "Runs");
}
