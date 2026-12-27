use super::*;
use crate::body::{Body, Kind, Part};
use crate::ground::Ground;
use crate::maths::Turn;
use crate::space::Settings;

const TICK: f32 = 1.0 / 60.0;
const PULL: f32 = 20.0;
const HERO: Key = 1_000;

fn hero() -> Walker {
    Walker::new(1.8, 0.6, 46.0, 0.45).unwrap()
}

fn still(space: &mut Space, key: Key, size: V3, at: V3, turn: Turn) {
    let body = Body {
        kind: Kind::Still,
        place: Place::at(at),
        turn,
        ..Body::default()
    };
    let shape = Shape::a_box(size.x, size.y, size.z);
    space.put(key, body, vec![Part::new(shape)]).unwrap();
}

/// A space with a wide floor, its top at 0.
fn yard() -> Space {
    let mut space = Space::new(Settings::default());
    still(
        &mut space,
        1,
        v3(200.0, 2.0, 200.0),
        v3(0.0, -1.0, 0.0),
        Turn::NONE,
    );
    space
}

/// Someone walking, tick by tick, as a game would have them.
struct Someone {
    walker: Walker,
    feet: Place,
    falls: f32,
    on: Option<On>,
}

impl Someone {
    fn at(x: f32, y: f32, z: f32) -> Self {
        Self {
            walker: hero(),
            feet: Place::at(v3(x, y, z)),
            falls: 0.0,
            on: None,
        }
    }

    /// One tick at `speed` across.
    fn tick(&mut self, space: &Space, speed: V3) -> Walked {
        self.falls = if self.on.is_some() && self.falls <= 0.0 {
            -PULL * TICK
        } else {
            self.falls - PULL * TICK
        };
        let carried = self.on.and_then(|on| space.speed_at(on.key?, on.at));
        let goes = Goes {
            by: speed * TICK,
            rises: self.falls * TICK,
            on: self.on,
            carried: carried.unwrap_or(V3::ZERO) * TICK,
        };
        let among = Among {
            but: &[HERO],
            ..Among::default()
        };
        let walked = self.walker.go(space, self.feet, &goes, &among);
        if walked.on.is_some() || walked.head {
            self.falls = 0.0;
        }
        (self.feet, self.on) = (walked.feet, walked.on);
        walked
    }

    fn go(&mut self, space: &Space, speed: V3, ticks: usize) {
        for _ in 0..ticks {
            self.tick(space, speed);
        }
    }

    fn near(&self) -> V3 {
        self.feet.near()
    }
}

#[test]
fn it_stands_an_hour_wherever_it_may_and_slides_down_where_it_may_not() {
    let slope = |degrees: f32| Turn::about(v3(0.0, 0.0, 1.0), degrees.to_radians());
    let hour = if cfg!(debug_assertions) {
        3_000
    } else {
        216_000
    };
    for degrees in [5.0, 30.0, 44.0] {
        let mut space = Space::new(Settings::default());
        still(&mut space, 1, v3(40.0, 2.0, 40.0), V3::ZERO, slope(degrees));
        let mut hero = Someone::at(0.0, 2.0, 0.0);
        hero.go(&space, V3::ZERO, 120);
        assert!(hero.on.is_some(), "{degrees}");
        let was = hero.near();
        hero.go(&space, V3::ZERO, hour);
        assert!(
            (hero.near() - was).length() < 1.0e-3,
            "{degrees}: {was:?} {:?}",
            hero.near()
        );
    }
    let mut space = Space::new(Settings::default());
    still(&mut space, 1, v3(40.0, 2.0, 40.0), V3::ZERO, slope(55.0));
    let mut hero = Someone::at(0.0, 2.2, 0.0);
    hero.go(&space, V3::ZERO, 60);
    assert!(
        hero.on.is_none() && hero.near().y < -2.0,
        "{:?}",
        hero.near()
    );
    // On a crest, on the corner of a crate, on a tilted one, and wedged between
    // two steep things.
    let eighth = std::f32::consts::FRAC_PI_4;
    let crest = |space: &mut Space| {
        still(
            space,
            1,
            v3(4.0, 4.0, 40.0),
            v3(0.0, -2.83, 0.0),
            slope(45.0),
        );
    };
    let corner = |space: &mut Space| {
        still(
            space,
            1,
            v3(2.0, 2.0, 2.0),
            v3(-1.2, -1.0, -1.1),
            Turn::about(V3::UP, eighth * 0.0),
        );
    };
    let tilted = |space: &mut Space| {
        let turn = Turn::about(v3(0.7, 0.0, 0.7), 0.4);
        still(space, 1, v3(2.0, 2.0, 2.0), v3(0.0, -1.0, 0.0), turn);
    };
    let wedged = |space: &mut Space| {
        still(
            space,
            1,
            v3(8.0, 2.0, 8.0),
            v3(-2.8, 0.0, 0.0),
            slope(-60.0),
        );
        still(space, 2, v3(8.0, 2.0, 8.0), v3(2.8, 0.0, 0.0), slope(60.0));
    };
    type Makes<'a> = &'a dyn Fn(&mut Space);
    let places: [(&str, Makes<'_>); 4] = [
        ("crest", &crest),
        ("corner", &corner),
        ("tilted", &tilted),
        ("wedged", &wedged),
    ];
    for (name, make) in places {
        let mut space = Space::new(Settings::default());
        make(&mut space);
        let mut hero = Someone::at(0.0, 1.0, 0.0);
        hero.go(&space, V3::ZERO, 240);
        let was = hero.near();
        assert!(hero.on.is_some() && was.y > -4.0, "{name}: {was:?}");
        hero.go(&space, V3::ZERO, hour / 10);
        assert!(
            (hero.near() - was).length() < 2.0e-3,
            "{name}: {was:?} {:?}",
            hero.near()
        );
        assert!(hero.on.is_some(), "{name}");
    }
}

/// Stairs going up along x from 2 on, ten steps `high` and `deep`.
fn stairs(space: &mut Space, high: f32, deep: f32) {
    for n in 0..10 {
        let up = high * (n + 1) as f32;
        let size = v3(deep, up, 30.0);
        let at = v3(2.0 + deep * (n as f32 + 0.5), 0.5 * up, 0.0);
        still(space, 10 + n, size, at, Turn::NONE);
    }
    let top = high * 10.0;
    let far = 2.0 + deep * 10.0;
    still(
        space,
        30,
        v3(40.0, top, 30.0),
        v3(far + 20.0, 0.5 * top, 0.0),
        Turn::NONE,
    );
}

#[test]
fn it_climbs_stairs_at_any_angle_at_a_steady_pace_and_goes_down_them() {
    for high in [0.1, 0.2, 0.3, 0.4] {
        for degrees in [0.0f32, 30.0, 60.0] {
            for fast in [1.5, 5.0] {
                let mut space = yard();
                stairs(&mut space, high, 0.35);
                let mut hero = Someone::at(0.5, 0.0, -8.0);
                let (s, c) = degrees.to_radians().sin_cos();
                let speed = v3(c, 0.0, s) * fast;
                let ticks = ((5.0 / c) / (fast * TICK)) as usize;
                hero.go(&space, speed, ticks);
                let at = hero.near();
                let what = format!("{high} at {degrees}, {fast}: {at:?}");
                assert!((at.y - 10.0 * high).abs() < 0.01, "{what}");
                // As far as over level ground, but for a hand's breadth.
                assert!((at.x - 5.5).abs() < 0.35, "{what}");
                assert!((at.z + 8.0 - 5.0 * s / c).abs() < 0.35, "{what}");
                // And down again, never off the ground.
                for n in 0..ticks {
                    let walked = hero.tick(&space, -speed);
                    assert!(walked.on.is_some(), "{what}: in the air after {n}");
                }
                let back = hero.near();
                assert!(
                    back.y.abs() < 0.01 && (back.x - 0.5).abs() < 0.6,
                    "{what}: {back:?}"
                );
            }
        }
    }
}

#[test]
fn a_step_too_high_and_a_slope_too_steep_stop_it() {
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(4.0, 0.5, 30.0),
        v3(5.0, 0.25, 0.0),
        Turn::NONE,
    );
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    hero.go(&space, v3(4.0, 0.0, 0.0), 180);
    assert!(
        (hero.near() - v3(2.69, 0.0, 0.0)).length() < 0.02,
        "{:?}",
        hero.near()
    );
    let mut space = yard();
    let turn = Turn::about(v3(0.0, 0.0, 1.0), 55.0f32.to_radians());
    still(&mut space, 2, v3(10.0, 2.0, 30.0), v3(6.0, 0.0, 0.0), turn);
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    hero.go(&space, v3(4.0, 0.0, 0.0), 240);
    assert!(
        hero.near().y < 0.1 && hero.on.is_some(),
        "{:?}",
        hero.near()
    );
}

#[test]
fn along_a_wall_it_goes_no_faster_and_an_inner_corner_doesnt_stop_it() {
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(1.0, 4.0, 60.0),
        v3(3.0, 2.0, 0.0),
        Turn::NONE,
    );
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    let speed = v3(3.0, 0.0, 4.0);
    hero.go(&space, speed, 120);
    let was = hero.near();
    hero.go(&space, speed, 60);
    let went = hero.near() - was;
    assert!(
        (went.z - 4.0).abs() < 0.02 && went.x.abs() < 1.0e-3,
        "{went:?}"
    );
    // Where that wall turns a little away, and where it turns towards it.
    for degrees in [20.0f32, -20.0, -60.0] {
        let mut space = yard();
        still(
            &mut space,
            2,
            v3(1.0, 4.0, 10.0),
            v3(3.0, 2.0, 0.0),
            Turn::NONE,
        );
        let turn = Turn::about(V3::UP, degrees.to_radians());
        let along = turn.turn(v3(0.0, 0.0, 1.0));
        let middle = v3(2.5, 2.0, 5.0) + along * 5.0 + turn.turn(v3(0.5, 0.0, 0.0));
        still(&mut space, 3, v3(1.0, 4.0, 10.0), middle, turn);
        let mut hero = Someone::at(1.5, 0.0, 0.0);
        hero.go(&space, v3(1.0, 0.0, 4.0), 150);
        assert!(hero.near().z > 5.3, "{degrees}: {:?}", hero.near());
    }
    // Square into a corner it stands still.
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(1.0, 4.0, 60.0),
        v3(3.0, 2.0, 0.0),
        Turn::NONE,
    );
    still(
        &mut space,
        3,
        v3(60.0, 4.0, 1.0),
        v3(0.0, 2.0, 3.0),
        Turn::NONE,
    );
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    hero.go(&space, v3(4.0, 0.0, 3.0), 200);
    let was = hero.near();
    assert!((was - v3(2.19, 0.0, 2.19)).length() < 0.03, "{was:?}");
    hero.go(&space, v3(4.0, 0.0, 3.0), 200);
    assert!((hero.near() - was).length() < 1.0e-3);
}

#[test]
fn level_ground_of_pieces_is_crossed_without_a_hop() {
    let mut space = Space::new(Settings::default());
    // Uneven triangles, then separate boxes.
    let mix = |i: i32, j: i32| ((i * 37 + j * 91).rem_euclid(17)) as f32 / 34.0 - 0.25;
    let corner = |i: i32, j: i32| {
        v3(
            (i as f32 + mix(i, j)) * 0.7,
            0.0,
            (j as f32 + mix(j, i)) * 0.7,
        )
    };
    let mut all = Vec::new();
    for i in -3..20 {
        for j in -6..6 {
            all.push([corner(i, j), corner(i, j + 1), corner(i + 1, j)]);
            all.push([corner(i + 1, j + 1), corner(i + 1, j), corner(i, j + 1)]);
        }
    }
    let ground = Ground::new(all.into_iter().map(|t| (t, 0)), Vec::new()).unwrap();
    let body = Body {
        kind: Kind::Still,
        ..Body::default()
    };
    space.put(1, body, vec![Part::new(ground.into())]).unwrap();
    for i in 0..20 {
        for j in -4..4 {
            let at = v3(14.0 + i as f32, -0.5, j as f32 + 0.5);
            still(
                &mut space,
                100 + (i * 10 + j + 5) as u64,
                v3(1.0, 1.0, 1.0),
                at,
                Turn::NONE,
            );
        }
    }
    for fast in [1.0, 6.0, 20.0] {
        let mut hero = Someone::at(0.0, 0.0, 0.3);
        let ticks = (30.0 / fast / TICK) as usize;
        for n in 0..ticks {
            let walked = hero.tick(&space, v3(fast, 0.0, 0.02 * fast));
            assert!(walked.on.is_some(), "{fast}: in the air after {n}");
            assert!(
                walked.feet.y.abs() < 1.0e-3,
                "{fast}, {n}: {:?}",
                walked.feet
            );
            assert!(
                walked.met.is_empty(),
                "{fast}, {n}: {:?} {:?}",
                walked.met,
                walked.feet
            );
        }
        assert!((hero.near().x - fast * TICK * ticks as f32).abs() < 0.01);
    }
}

#[test]
fn up_and_down_slopes_it_goes_as_far_across_as_on_the_level() {
    for degrees in [15.0f32, 40.0] {
        let mut space = yard();
        let turn = Turn::about(v3(0.0, 0.0, 1.0), degrees.to_radians());
        let up = turn.turn(v3(20.0, -1.0, 0.0));
        still(
            &mut space,
            2,
            v3(40.0, 2.0, 30.0),
            up + v3(3.0, 0.0, 0.0),
            turn,
        );
        let mut hero = Someone::at(0.0, 0.0, 0.0);
        hero.go(&space, v3(4.0, 0.0, 0.0), 180);
        let at = hero.near();
        assert!((at.x - 12.0).abs() < 0.05, "{degrees}: {at:?}");
        assert!(at.y > 8.0 * degrees.to_radians().tan(), "{degrees}: {at:?}");
        for n in 0..180 {
            let walked = hero.tick(&space, v3(-4.0, 0.0, 0.0));
            assert!(walked.on.is_some(), "{degrees}: off the ground after {n}");
        }
        assert!(hero.near().length() < 0.1, "{degrees}: {:?}", hero.near());
    }
}

#[test]
fn it_stands_on_an_edge_falls_past_it_and_lands() {
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(4.0, 3.0, 4.0),
        v3(0.0, 1.5, 0.0),
        Turn::NONE,
    );
    // Its middle past the edge, but its sole on it.
    let mut hero = Someone::at(2.2, 3.0, 0.0);
    hero.go(&space, V3::ZERO, 60);
    assert!((hero.near().y - 3.0).abs() < 1.0e-3, "{:?}", hero.near());
    // Past that it falls, never pushed aside by the edge or stuck at it.
    let mut hero = Someone::at(0.0, 3.0, 0.0);
    let mut landed = None;
    for n in 0..240 {
        let walked = hero.tick(&space, v3(2.0, 0.0, 0.0));
        if walked.on.is_some() && walked.feet.y < 0.1 && landed.is_none() {
            landed = Some(n);
        }
    }
    let at = hero.near();
    assert!(
        landed.is_some() && at.y.abs() < 1.0e-3 && (at.x - 8.0).abs() < 0.05,
        "{at:?}"
    );
}

#[test]
fn it_jumps_meets_a_ceiling_and_never_goes_through_a_thin_floor() {
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(9.0, 0.05, 9.0),
        v3(0.0, 2.4, 0.0),
        Turn::NONE,
    );
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    hero.go(&space, V3::ZERO, 10);
    (hero.falls, hero.on) = (12.0, None);
    let mut head = false;
    for _ in 0..90 {
        head |= hero.tick(&space, V3::ZERO).head;
        assert!(hero.near().y < 0.58, "{:?}", hero.near());
    }
    assert!(head && hero.on.is_some() && hero.near().y.abs() < 1.0e-3);
    // From far up, at any speed.
    for fast in [5.0, 60.0, 300.0] {
        let mut hero = Someone::at(0.0, 30.0, 0.0);
        hero.falls = -fast;
        hero.go(&space, V3::ZERO, 200);
        assert!(
            (hero.near().y - 2.425).abs() < 1.0e-3,
            "{fast}: {:?}",
            hero.near()
        );
    }
}

#[test]
fn put_into_a_wall_or_a_floor_it_comes_out() {
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(1.0, 4.0, 60.0),
        v3(3.0, 2.0, 0.0),
        Turn::NONE,
    );
    let mut hero = Someone::at(2.35, -0.05, 0.0);
    hero.go(&space, V3::ZERO, 10);
    let at = hero.near();
    assert!(
        at.x < 2.21 && at.y.abs() < 1.0e-3 && hero.on.is_some(),
        "{at:?}"
    );
}

#[test]
fn it_swims_along_walls_and_climbs_out_where_there_is_a_bank() {
    let mut space = yard();
    still(
        &mut space,
        2,
        v3(10.0, 3.0, 40.0),
        v3(8.0, 1.5, 0.0),
        Turn::NONE,
    );
    let hero = hero();
    // Under the bank it stops at it, and knows it's there; once its edge is a
    // step up, it's on it.
    let mut feet = Place::new(0.0, 1.0, 0.0);
    for _ in 0..120 {
        feet = hero
            .float(&space, feet, v3(0.05, 0.0, 0.02), &Among::default())
            .feet;
    }
    assert!((feet.x - 2.69).abs() < 0.02 && feet.z > 2.3, "{feet:?}");
    let ahead = v3(0.05, 0.0, 0.0);
    let bank = |reach: f32| hero.bank(&space, feet, ahead, reach, &Among::default());
    assert!(bank(2.1) && !bank(1.9), "{feet:?}");
    let mut on = None;
    for _ in 0..120 {
        let went = hero.float(&space, feet, v3(0.05, 0.02, 0.0), &Among::default());
        (feet, on) = (went.feet, went.on);
        if on.is_some() {
            break;
        }
    }
    assert!(
        on.is_some() && (feet.y - 3.0).abs() < 1.0e-3 && feet.x > 2.7,
        "{feet:?}"
    );
}

#[test]
fn one_that_cant_be_says_why() {
    for (high, wide, steep, step) in [
        (1.0, 2.0, 45.0, 0.3),
        (1.8, 0.0, 45.0, 0.3),
        (1.8, 0.6, 120.0, 0.3),
        (1.8, 0.6, 45.0, 5.0),
        (f32::NAN, 0.6, 45.0, 0.3),
    ] {
        assert!(Walker::new(high, wide, steep, step).is_err());
    }
}

/// A loose crate of `size`, standing at `at`.
fn crate_at(space: &mut Space, key: Key, size: f32, at: V3) {
    let body = Body {
        place: Place::at(at + V3::UP * (0.5 * size)),
        ..Body::default()
    };
    space
        .put(key, body, vec![Part::new(Shape::a_box(size, size, size))])
        .unwrap();
}

impl Someone {
    /// One tick among loose things, which go on too.
    fn live(&mut self, space: &mut Space, wants: V3) -> Walked {
        if !space.has(HERO) {
            let (body, parts) = self.walker.body(self.feet, 0.1);
            space.put(HERO, body, parts).unwrap();
        }
        let was = self.feet;
        let walked = self.tick(space, wants);
        let stands = Stands {
            was,
            walked: &walked,
            wants,
            pushes: 1.5,
            pull: PULL,
            firm: false,
        };
        self.walker.clone().stand(space, HERO, &stands, TICK);
        space.step(TICK);
        walked
    }
}

#[test]
fn it_pushes_what_it_can_and_stands_on_it() {
    // A crate of a tonne goes along slowly, a smaller one nearly at its pace,
    // and one of eight tonnes stays.
    for (size, least_far, most_far) in [(1.0, 3.0, 6.0), (0.6, 9.0, 14.0), (2.0, -0.01, 0.01)] {
        let mut space = yard();
        crate_at(&mut space, 5, size, v3(2.0 + 0.5 * size, 0.0, 0.0));
        let mut hero = Someone::at(0.0, 0.0, 0.0);
        let mut fastest: f32 = 0.0;
        for _ in 0..240 {
            hero.live(&mut space, v3(4.0, 0.0, 0.0));
            fastest = fastest.max(space.state(5).unwrap().moving.length());
            assert!(
                hero.on.is_some() && hero.near().y.abs() < 1.0e-3,
                "{:?}",
                hero.near()
            );
        }
        let is = space.state(5).unwrap();
        let far = is.place.near().x - 2.0 - 0.5 * size;
        assert!(far >= least_far && far <= most_far, "{size}: {far}");
        assert!(fastest <= 4.4, "{size}: {fastest}");
        assert!(is.turn.turn(V3::UP).y > 0.999, "{size}: {:?}", is.turn);
    }
    // On a crate it stands still, and that still stands.
    let mut space = yard();
    crate_at(&mut space, 5, 1.0, V3::ZERO);
    crate_at(&mut space, 6, 1.0, V3::UP);
    let mut hero = Someone::at(0.2, 2.1, 0.1);
    for _ in 0..600 {
        hero.live(&mut space, V3::ZERO);
    }
    assert!(
        (hero.near() - v3(0.2, 2.0, 0.1)).length() < 0.02,
        "{:?}",
        hero.near()
    );
    // A crate that falls on its head neither goes through it nor moves it far.
    let mut space = yard();
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    crate_at(&mut space, 5, 0.5, v3(0.05, 4.0, 0.0));
    for _ in 0..240 {
        hero.live(&mut space, V3::ZERO);
    }
    let fell = space.state(5).unwrap().place.near();
    assert!(
        hero.near().length() < 0.3 && (fell.y - 0.25).abs() < 0.02,
        "{fell:?} {:?}",
        hero.near()
    );
}

#[test]
fn what_it_stands_on_carries_it() {
    let mut space = yard();
    let shape = Shape::a_box(3.0, 0.5, 3.0);
    let body = Body {
        kind: Kind::Moved,
        place: Place::new(0.0, 0.25, 0.0),
        ..Body::default()
    };
    space.put(5, body, vec![Part::new(shape)]).unwrap();
    let mut hero = Someone::at(0.5, 0.5, 0.0);
    for n in 0..600 {
        // Up, then along, then down and back.
        let t = f64::from(n) * f64::from(TICK) * 0.6;
        let at = Place::new(3.0 * t.sin(), 0.25 + 2.0 * (1.0 - t.cos()), 0.0);
        space.glide(5, at, Turn::NONE);
        hero.live(&mut space, V3::ZERO);
        assert!(hero.on.is_some(), "off it after {n}");
        let is = space.state(5).unwrap().place;
        let from = hero.feet.seen_from(is);
        assert!((from - v3(0.5, 0.25, 0.0)).length() < 0.06, "{n}: {from:?}");
    }
}

#[test]
fn it_goes_the_same_way_every_time() {
    let run = || {
        let mut space = yard();
        stairs(&mut space, 0.25, 0.4);
        for n in 0..12 {
            crate_at(
                &mut space,
                40 + n,
                0.6,
                v3(0.5 + 0.7 * n as f32 % 3.0, 0.0, n as f32 - 6.0),
            );
        }
        let mut hero = Someone::at(-1.0, 0.0, -7.0);
        for n in 0..600 {
            let way = if n % 200 < 120 {
                v3(1.0, 0.0, 3.0)
            } else {
                v3(3.0, 0.0, -1.0)
            };
            hero.live(&mut space, way);
        }
        (hero.feet, space.fingerprint())
    };
    let (feet, print) = run();
    let (again, other) = run();
    assert_eq!(
        (feet.near().three().map(f32::to_bits), print),
        (again.near().three().map(f32::to_bits), other)
    );
}

#[test]
fn any_way_up_it_goes_as_it_does_upright() {
    // A yard with stairs, a ramp and a wall, as it is and tipped over.
    let scene = |turn: Turn| {
        let mut space = Space::new(Settings::default());
        let mut put = |key: Key, size: V3, at: V3, own: Turn| {
            still(&mut space, key, size, turn.turn(at), turn.then(own));
        };
        put(1, v3(200.0, 2.0, 200.0), v3(0.0, -1.0, 0.0), Turn::NONE);
        for n in 0..5 {
            let up = 0.3 * (n + 1) as f32;
            let at = v3(2.0 + 0.4 * (n as f32 + 0.5), 0.5 * up, 0.0);
            put(10 + n, v3(0.4, up, 30.0), at, Turn::NONE);
        }
        put(20, v3(10.0, 1.5, 30.0), v3(9.0, 0.75, 0.0), Turn::NONE);
        put(21, v3(1.0, 9.0, 30.0), v3(11.0, 0.0, 0.0), Turn::NONE);
        put(
            22,
            v3(6.0, 1.0, 6.0),
            v3(0.0, 0.0, 8.0),
            Turn::about(v3(1.0, 0.0, 0.0), -0.5),
        );
        space
    };
    let plain = scene(Turn::NONE);
    for (way, angle) in [
        (v3(0.0, 0.0, 1.0), 0.7),
        (v3(1.0, 0.0, 0.0), 1.5),
        (v3(1.0, 0.0, 0.0), HALF_TURN as f32),
        (v3(0.6, 0.0, 0.8), 2.4),
    ] {
        let turn = Turn::about(way, angle);
        let tipped = scene(turn);
        for (speed, ticks) in [(v3(5.0, 0.0, 0.7), 240), (v3(0.3, 0.0, 4.0), 160)] {
            let (mut one, mut other) = (Someone::at(0.0, 0.5, 0.0), Someone::at(0.0, 0.5, 0.0));
            other.walker.stands(turn.turn(V3::UP));
            other.feet = Place::at(turn.turn(v3(0.0, 0.5, 0.0)));
            let mut off_by = 0;
            for n in 0..ticks {
                one.tick(&plain, speed);
                other.tick(&tipped, turn.turn(speed));
                let off = turn.back(other.near()) - one.near();
                // Up a step a tick sooner or later, now and then.
                assert!(off.length() < 0.35, "{way:?} {angle}, {n}: {off:?}");
                off_by += u32::from(off.length() > 0.02);
            }
            assert!(off_by < 6, "{way:?} {angle}: {off_by}");
            assert!(
                one.near().y > 1.0,
                "up the stairs or the ramp: {:?}",
                one.near()
            );
        }
    }
}

#[test]
fn a_crate_pushed_off_its_middle_turns_and_never_lifts() {
    let mut space = yard();
    crate_at(&mut space, 5, 0.8, v3(1.2, 0.0, 0.25));
    let mut hero = Someone::at(0.0, 0.0, 0.0);
    let mut highest: f32 = 0.0;
    for _ in 0..60 {
        hero.live(&mut space, v3(3.0, 0.0, 0.0));
        highest = highest.max(space.state(5).unwrap().place.near().y);
    }
    let is = space.state(5).unwrap();
    let ahead = is.turn.turn(v3(1.0, 0.0, 0.0));
    assert!(ahead.z.abs() > 0.3, "{ahead:?}");
    assert!(highest < 0.402, "{highest}");
}
