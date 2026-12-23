use crate::effects::*;

fn sparks() -> Effect {
    Effect::default()
}

#[test]
fn a_burst_starts_its_particles_once() {
    let effect = sparks();
    let mut playing = Playing::new(1);
    playing.step(&effect, 1.0 / 60.0);
    assert_eq!(playing.alive(), 20);
    playing.step(&effect, 1.0 / 60.0);
    assert_eq!(playing.alive(), 20);
}

#[test]
fn particles_go_once_their_life_is_over_and_a_burst_once_finishes() {
    let effect = sparks();
    let mut playing = Playing::new(1);
    playing.step(&effect, 0.01);
    assert!(!playing.finished(&effect));
    for _ in 0..70 {
        playing.step(&effect, 0.01);
    }
    assert_eq!(playing.alive(), 0);
    assert!(playing.finished(&effect));
}

#[test]
fn bursts_come_again_every_so_often() {
    let mut effect = sparks();
    effect.emitters[0].burst = Burst {
        count: 5,
        every: Some(0.1),
    };
    effect.emitters[0].particle.lifetime = [10.0, 10.0];
    let mut playing = Playing::new(1);
    for _ in 0..25 {
        playing.step(&effect, 0.01);
    }
    // Bursts at 0, 0.1 and 0.2 seconds.
    assert_eq!(playing.alive(), 15);
    assert!(effect.repeats() && !playing.finished(&effect));
}

#[test]
fn particles_start_the_way_set_and_fall_with_gravity() {
    let mut effect = sparks();
    let start = &mut effect.emitters[0].particle;
    start.direction = 0.0;
    start.spread = 0.0;
    start.speed = [100.0, 100.0];
    start.lifetime = [5.0, 5.0];
    effect.emitters[0].gravity.pull = -10.0;
    let mut playing = Playing::new(1);
    for _ in 0..100 {
        playing.step(&effect, 0.01);
    }
    let p = playing.particles[0][0];
    // A second on: 100 pixels right, and falling.
    assert!((p.at[0] - 100.0).abs() < 1.5, "{p:?}");
    assert!(p.at[1] < 0.0 && p.moving[1] < 0.0, "{p:?}");
}

#[test]
fn the_same_seed_plays_the_same_and_restarting_plays_it_again() {
    let effect = sparks();
    let mut a = Playing::new(9);
    let mut b = Playing::new(9);
    for _ in 0..10 {
        a.step(&effect, 0.02);
        b.step(&effect, 0.02);
    }
    assert_eq!(a, b);
    let mut c = Playing::new(9);
    c.step(&effect, 0.02);
    a.restart();
    a.step(&effect, 0.02);
    assert_eq!(a, c);
}

#[test]
fn an_emitter_switched_off_starts_nothing() {
    let mut effect = sparks();
    effect.emitters[0].on = false;
    let mut playing = Playing::new(1);
    playing.step(&effect, 0.1);
    assert_eq!(playing.alive(), 0);
}

#[test]
fn colour_blends_between_stops() {
    let colour = ColourOverLife {
        stops: vec![
            ColourStop {
                at: 0.0,
                colour: [0.0, 0.0, 0.0, 1.0],
            },
            ColourStop {
                at: 0.5,
                colour: [1.0, 1.0, 1.0, 0.0],
            },
        ],
    };
    assert_eq!(colour.at(0.25), [0.5, 0.5, 0.5, 0.5]);
    assert_eq!(colour.at(0.9), [1.0, 1.0, 1.0, 0.0]);
    assert_eq!(ColourOverLife { stops: Vec::new() }.at(0.5), [1.0; 4]);
}

#[test]
fn an_effect_is_saved_and_read_back() {
    let mut effect = sparks();
    effect.emitters[0].look = Look {
        shape: Shape::Picture,
        picture: "a1b2".to_string(),
        blend: Blend::Add,
        long: 3.0,
    };
    effect.emitters[0].burst.every = Some(0.5);
    let text = write(&effect);
    assert!(
        text.contains("[[emitter]]") && text.contains("blend = \"add\""),
        "{text}"
    );
    assert_eq!(read(&text).unwrap(), effect);
}

#[test]
fn an_effect_it_cant_use_says_why() {
    let mut cases: Vec<(Effect, &str)> = Vec::new();
    let mut e = sparks();
    e.emitters[0].burst.count = MOST_IN_A_BURST + 1;
    cases.push((e, "can start up to"));
    let mut e = sparks();
    e.emitters[0].particle.lifetime = [1.0, f32::INFINITY];
    cases.push((e, "live too long"));
    let mut e = sparks();
    e.emitters[0].colour.stops.reverse();
    cases.push((e, "out of order"));
    let mut e = sparks();
    e.emitters.push(Emitter::default());
    cases.push((e, "one for now"));
    for (effect, why) in cases {
        let refused = read(&write(&effect)).unwrap_err();
        assert!(refused.0.contains(why), "{refused} / {why}");
    }
    assert!(read("format = 2").unwrap_err().0.contains("newer"));
}

#[test]
fn any_text_is_read_or_refused_without_crashing() {
    let mut random = crate::random::Random::new(3);
    let base = write(&sparks());
    for _ in 0..500 {
        let mut bytes = base.clone().into_bytes();
        for _ in 0..4 {
            let at = random.int(0, bytes.len() as i64 - 1) as usize;
            bytes[at] = random.int(32, 126) as u8;
        }
        if let Ok(effect) = read(&String::from_utf8_lossy(&bytes)) {
            let mut playing = Playing::new(1);
            for _ in 0..5 {
                playing.step(&effect, 0.05);
            }
        }
    }
}

#[test]
fn a_baked_effect_keeps_its_seed_in_its_file_and_plays_from_it() {
    let mut effect = Effect::default();
    assert!(
        !write(&effect).contains("baked"),
        "left out while not baked"
    );
    assert_eq!(effect.seed_or(9), 9);
    effect.baked = Some(1234);
    let again = read(&write(&effect)).unwrap();
    assert_eq!(again.baked, Some(1234));
    assert_eq!(again.seed_or(9), 1234);
    // The same seed plays the same way; another plays another way.
    let play = |seed: u64| {
        let mut playing = Playing::new(seed);
        playing.step(&again, 0.05);
        playing.particles
    };
    assert_eq!(play(1234), play(1234));
    assert_ne!(play(1234), play(99));
}

/// Rain over the whole view, or in a box: ten drops a tenth of a second.
fn rain(place: Where) -> Effect {
    let mut effect = Effect::default();
    let emitter = &mut effect.emitters[0];
    emitter.place = place;
    emitter.burst = Burst {
        count: 10,
        every: Some(0.1),
    };
    emitter.particle.lifetime = [1.0, 1.0];
    effect
}

#[test]
fn particles_start_anywhere_in_their_box_or_over_the_view() {
    let mut playing = Playing::new(3);
    playing.step(&rain(Where::Box { size: [40.0, 10.0] }), 0.0);
    let ats: Vec<[f32; 2]> = playing.particles[0].iter().map(|p| p.at).collect();
    assert!(ats.iter().all(|a| a[0].abs() <= 20.0 && a[1].abs() <= 5.0));
    assert!(ats.iter().any(|a| a[0].abs() > 5.0), "{ats:?}");
    let effect = rain(Where::View);
    let mut playing = Playing::new(3);
    playing.view = [100.0, 100.0];
    playing.been_going(&effect);
    let alive = playing.alive();
    assert!((90..=110).contains(&alive), "a full view at once: {alive}");
    // Wherever the camera looks, each is seen within its view.
    for p in &playing.particles[0] {
        let [x, y] = over_view(p.at, [5_000.0, -300.0], playing.view);
        let edge = 50.0 + PAST_VIEW;
        assert!((x - 5_000.0).abs() <= edge && (y + 300.0).abs() <= edge);
    }
}

#[test]
fn an_effect_ending_starts_no_more_and_goes_on_as_if_it_had() {
    let effect = rain(Where::Point);
    let mut playing = Playing::new(1);
    playing.step(&effect, 0.5);
    let alive = playing.alive();
    playing.step_ending(&effect, 0.4);
    assert!(playing.alive() <= alive);
    playing.step_ending(&effect, 0.7);
    assert_eq!(playing.alive(), 0);
    playing.step(&effect, 0.1);
    assert_eq!(playing.alive(), 10, "only the burst due now");
}

#[test]
fn swaying_goes_side_to_side_and_an_older_effect_plays_as_it_did() {
    let mut effect = rain(Where::Point);
    let mut playing = Playing::new(1);
    playing.step(&effect, 0.05);
    let p = playing.particles[0][0];
    assert_eq!(p.seen(&effect.emitters[0]), p.at);
    effect.emitters[0].sway = Sway {
        far: 6.0,
        every: 1.0,
    };
    let at = |age: f32| Particle { age, ..p }.seen(&effect.emitters[0])[0] - p.at[0];
    assert!((at(0.25) - 6.0).abs() < 1e-3 && (at(0.75) + 6.0).abs() < 1e-3);
    let text = write(&effect);
    assert_eq!(read(&text), Ok(effect));
    let plain = write(&Effect::default());
    assert!(!plain.contains("sway") && !plain.contains("where") && !plain.contains("long"));
}

#[test]
fn a_box_a_sway_or_a_length_out_of_range_is_refused() {
    for (from, to) in [
        (
            "[emitter.burst]",
            "[emitter.where]\nfrom = \"box\"\nsize = [-1.0, 4.0]\n[emitter.burst]",
        ),
        (
            "[emitter.burst]",
            "[emitter.sway]\nfar = 4.0\nevery = 0.0\n[emitter.burst]",
        ),
        ("shape = \"square\"", "shape = \"square\"\nlong = 0.5"),
    ] {
        let text = write(&Effect::default()).replace(from, to);
        assert!(text.contains(to), "{text}");
        let why = read(&text).expect_err(to).0;
        assert!(why.contains("the emitter `Sparks`"), "{why}");
    }
}
