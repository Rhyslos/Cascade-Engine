use super::*;
use game::in3d::{Known3, Shell3};
use game::moves3::Moves3;
use models::{Bone, Skeleton, Stand};

/// A tail of three bones on a body, being so.
fn tail(is: ModelIs) -> Known3 {
    let bone = |name: &str, on: Option<usize>, at: V3| Bone {
        name: name.into(),
        on,
        stands: Stand {
            at,
            ..Stand::default()
        },
    };
    let model = models::Model {
        skeleton: Some(Skeleton {
            bones: vec![
                bone("Body", None, [0.0, 1.0, 0.0]),
                bone("Tail1", Some(0), [0.0, 0.0, -0.5]),
                bone("Tail2", Some(1), [0.0, 0.0, -0.3]),
                bone("Tail3", Some(2), [0.0, 0.0, -0.3]),
            ],
            hooks: Vec::new(),
            root: models::STRAIGHT,
        }),
        ..models::Model::default()
    };
    let shell = models::Shell::new(vec![[[0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]]);
    Known3 {
        called: "Fox".into(),
        worked: Default::default(),
        shell: Arc::new(Shell3::new(shell)),
        is: Arc::new(is),
        moves: Moves3::of(&model).map(Arc::new),
    }
}

#[test]
fn a_bone_sways_with_the_one_its_on_till_told_its_own_way() {
    let mut is = ModelIs::default();
    is.sways.insert("Tail1".into(), SwayIs::default());
    let known = tail(is.clone());
    assert_eq!(sways_with(&known, &is, 3).as_deref(), Some("Tail1"));
    assert_eq!(sways_with(&known, &is, 1), None);
    assert!(known.sway_of(0).is_none());
    let loose = |n: usize| known.sway_of(n).unwrap().loose;
    assert!(loose(3) > loose(2) && loose(2) > loose(1));
    is.sways.get_mut("Tail1").unwrap().all = false;
    assert_eq!(sways_with(&known, &is, 3), None);
}

#[test]
fn it_goes_round_once_something_sways_and_stands_when_its_paused() {
    let mut is = ModelIs::default();
    is.sways.insert("Tail1".into(), SwayIs::default());
    let known = tail(is);
    let shells: Shells = [("fox".to_string(), known.clone())].into();
    let shells = Arc::new(shells);
    let mut moving = Moving::default();
    moving.begin(&known, false);
    assert!(!moving.going, "nothing sways");
    moving.begin(&known, true);
    assert!(moving.going && moving.round);
    let body = |moving: &mut Moving| {
        let places = moving.go_on((&shells, "fox", &known), (1.0, 0.0), 1.0 / 30.0);
        places.unwrap()[0].map(|row| row[3])
    };
    let first = body(&mut moving);
    let then = body(&mut moving);
    assert_ne!(first, then);
    let far = first[0].hypot(first[2]);
    assert!((far - RING).abs() < 0.01, "{far}");
    moving.going = false;
    assert_eq!(body(&mut moving), then, "it's paused");
}
