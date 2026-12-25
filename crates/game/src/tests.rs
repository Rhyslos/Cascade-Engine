use super::*;

#[test]
fn a_second_is_sixty_ticks_however_it_is_drawn() {
    let mut fast = Clock::default();
    let fast_ticks: u32 = (0..144).map(|_| fast.advance(1.0 / 144.0)).sum();
    let mut slow = Clock::default();
    let slow_ticks: u32 = (0..30).map(|_| slow.advance(1.0 / 30.0)).sum();
    // Within one tick of 60: the last may be a hair short of due.
    assert!((59..=60).contains(&fast_ticks), "{fast_ticks}");
    assert!((59..=60).contains(&slow_ticks), "{slow_ticks}");
}

#[test]
fn time_is_ticks_times_their_length() {
    let mut clock = Clock::default();
    for _ in 0..30 {
        clock.advance(1.0 / 60.0 + 1e-9);
    }
    assert_eq!(clock.ticks(), 30);
    assert!((clock.time() - 0.5).abs() < 1e-12);
}

#[test]
fn half_speed_runs_half_the_ticks() {
    let mut clock = Clock::default();
    clock.speed = 0.5;
    let ticks: u32 = (0..60).map(|_| clock.advance(1.0 / 60.0)).sum();
    assert!((29..=30).contains(&ticks), "{ticks}");
}

#[test]
fn paused_runs_nothing_and_time_stands_still() {
    let mut clock = Clock::default();
    clock.advance(0.05);
    let before = clock.time();
    clock.paused = true;
    assert_eq!(clock.advance(10.0), 0);
    assert_eq!(clock.time(), before);
}

#[test]
fn a_long_stall_is_dropped_not_raced() {
    let mut clock = Clock::default();
    assert_eq!(clock.advance(30.0), clock.most_ticks_a_frame());
    assert_eq!(clock.most_ticks_a_frame(), 5, "5 ticks at 60 a second");
    // The next frame doesn't owe the other 1,795 ticks.
    assert!(clock.advance(1.0 / 60.0) <= 2);
}

#[test]
fn nonsense_times_run_nothing() {
    let mut clock = Clock::default();
    for real in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        assert_eq!(clock.advance(real), 0, "{real}");
    }
    assert_eq!(clock.ticks(), 0);
}

#[test]
fn between_says_how_far_into_the_next_tick() {
    let mut clock = Clock::default();
    clock.advance(1.5 / 60.0);
    assert_eq!(clock.ticks(), 1);
    assert!((clock.between() - 0.5).abs() < 1e-9);
}

#[test]
fn a_step_runs_one_tick_even_while_paused() {
    let mut clock = Clock::default();
    clock.paused = true;
    assert_eq!(clock.advance(1.0), 0);
    assert_eq!(clock.step(), 1);
    assert_eq!(clock.ticks(), 1);
    assert!((clock.time() - 1.0 / 60.0).abs() < 1e-12);
    assert_eq!(clock.between(), 0.0);
}

#[test]
fn a_game_can_ask_for_another_number_of_ticks_a_second() {
    let mut clock = Clock::new(30);
    assert_eq!(clock.ticks_per_second(), 30);
    let ticks: u32 = (0..60).map(|_| clock.advance(1.0 / 60.0 + 1e-9)).sum();
    assert_eq!(ticks, 30);
    assert!((clock.time() - 1.0).abs() < 1e-9);
    assert_eq!(Clock::new(0).ticks_per_second(), TICKS_A_SECOND_RANGE.0);
    assert_eq!(
        Clock::new(100_000).ticks_per_second(),
        TICKS_A_SECOND_RANGE.1
    );
    assert_eq!(Clock::default().ticks_per_second(), TICKS_PER_SECOND);
}

#[test]
fn many_ticks_a_second_still_keep_up_with_a_slow_screen() {
    for ticks in [10, 30, 60, 120, 240] {
        let mut clock = Clock::new(ticks);
        // A screen drawing 20 times a second: each drawing must run all of
        // its game time, whatever the ticks a second.
        let mut ran = 0;
        for _ in 0..20 {
            ran += clock.advance(1.0 / 20.0);
        }
        assert!(
            ran + 1 >= ticks,
            "{ticks} ticks a second ran {ran} in a second at 20 drawings"
        );
    }
    assert_eq!(Clock::new(240).most_ticks_a_frame(), 20);
    assert_eq!(Clock::new(10).most_ticks_a_frame(), 1);
}

#[test]
fn a_window_drawn_seldom_keeps_the_game_s_speed_whatever_it_may_catch_up() {
    let mut clock = Clock::new(60).catching_up(1);
    let ticks: u32 = (0..15).map(|_| clock.advance_drawn(1.0 / 15.0, 15)).sum();
    assert!((59..=60).contains(&ticks), "{ticks}");
}
