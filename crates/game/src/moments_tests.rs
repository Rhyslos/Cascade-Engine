use super::*;

fn part(at: f32, lasts: f32, does: Does) -> Part {
    Part { at, lasts, does }
}

fn hit() -> Moment {
    Moment {
        far: 12.0,
        parts: vec![
            part(0.0, 0.06, Does::Freeze),
            part(0.06, 0.2, Does::Shake { strength: 0.2 }),
            part(
                0.0,
                0.1,
                Does::Flash {
                    colour: [1.0; 4],
                    whole: false,
                },
            ),
            part(
                0.06,
                0.0,
                Does::Effect {
                    effect: "abc".into(),
                },
            ),
            part(0.0, 0.2, Does::Zoom { by: 0.05 }),
            part(0.0, 0.2, Does::Push { by: 2.0 }),
            part(0.0, 0.2, Does::Squash { by: 0.3 }),
        ],
        ..Moment::default()
    }
}

#[test]
fn a_moment_is_the_same_once_written_and_read() {
    let hit = hit();
    let text = write(&hit);
    assert!(text.contains("does = \"freeze\""), "{text}");
    assert_eq!(read(&text), Ok(hit));
    assert_eq!(read(""), Ok(Moment::default()));
}

#[test]
fn a_newer_one_and_one_that_s_damaged_say_so_and_wild_numbers_are_brought_in() {
    assert!(read("format = 99").unwrap_err().contains("newer"));
    assert!(
        read("[[part]]\nat = 0\ndoes = \"dance\"")
            .unwrap_err()
            .contains("dance")
    );
    let wild =
        "strength = inf\nfar = -4.0\n[[part]]\nat = 1e9\nlasts = nan\ndoes = \"zoom\"\nby = 50.0\n";
    let moment = read(wild).unwrap();
    assert_eq!((moment.strength, moment.far), (1.0, 0.0));
    assert_eq!(moment.parts[0].at, LONGEST);
    assert_eq!(moment.parts[0].does, Does::Zoom { by: MOST_BY });
}

#[test]
fn what_s_felt_starts_and_ends_when_it_says() {
    let hit = hit();
    assert_eq!(hit.length(), 0.26);
    assert_eq!(hit.feel(0.05, 1.0).shake, 0.0);
    assert!((hit.feel(0.06, 1.0).shake - 0.2).abs() < 1e-6);
    assert!(hit.feel(0.16, 1.0).shake < 0.06, "dying away");
    assert_eq!(hit.feel(0.05, 1.0).on_it, Some([1.0; 4]));
    assert_eq!(hit.feel(0.11, 1.0).on_it, None);
    let middle = hit.feel(0.1, 1.0);
    assert!((middle.closer - 0.05).abs() < 1e-6);
    assert!((middle.stretch[0] - 1.3).abs() < 1e-6 && (middle.stretch[1] - 0.7).abs() < 1e-6);
    let after = hit.feel(5.0, 1.0);
    assert_eq!(
        after,
        Feel {
            pushed: 2.0,
            ..Feel::default()
        },
        "all gone, but where it was pushed to"
    );
    assert_eq!(hit.feel(5.0, 2.0).pushed, 4.0);
}

#[test]
fn it_s_weaker_far_from_the_view_and_not_felt_past_its_reach() {
    let hit = hit();
    let near = [0.0, 6.0, 9.0, 12.0, 50.0].map(|d| hit.near(d));
    assert_eq!(near, [1.0, 1.0, 0.5, 0.0, 0.0]);
    assert_eq!(Moment::default().near(1e6), 1.0, "anywhere");
}

#[test]
fn what_starts_is_found_once_in_order_however_long_a_tick_is() {
    let hit = hit();
    let mut seen = 0;
    for tick in 0..60 {
        let from = tick as f32 / 60.0;
        seen += hit.starting(from, (tick + 1) as f32 / 60.0).len();
    }
    assert_eq!(seen, hit.parts.len());
    let all = hit.starting(0.0, 1.0);
    assert!(all.windows(2).all(|w| w[0].at <= w[1].at));
}

#[test]
fn every_ready_made_one_is_within_what_s_allowed_and_is_felt() {
    for ready in Ready::ALL {
        let moment = ready.moment();
        assert_eq!(read(&write(&moment)).as_ref(), Ok(&moment), "{ready:?}");
        assert!(moment.length() > 0.1 && moment.length() < 1.0, "{ready:?}");
    }
    assert!(Ready::Hit.moment().needs_someone());
    assert!(!Ready::Bang.moment().needs_someone());
}
