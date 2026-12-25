//! Tests of the ways a whole screen is drawn.

use super::*;
use crate::ui::test_window::Window;

/// What a brush of `drawing` puts down, drawn by `with`.
fn drawn(drawing: Drawing, with: impl Fn(&egui::Ui, &Brush<'_>)) -> usize {
    let mut window = Window::new();
    let count = std::cell::Cell::new(0);
    for _ in 0..2 {
        window.frame(vec![], |ui| {
            let layer = ui.layer_id();
            let all = || {
                ui.ctx()
                    .graphics(|g| g.get(layer).map_or(0, |l| l.all_entries().count()))
            };
            let before = all();
            let brush = Brush {
                ctx: ui.ctx(),
                painter: ui.painter(),
                style: Style::of(drawing),
                scale: 3.0,
                origin: egui::Pos2::ZERO,
                fade: 1.0,
            };
            with(ui, &brush);
            count.set(all() - before);
        });
    }
    count.get()
}

#[test]
fn a_line_or_a_light_goes_under_words_boxes_and_shapes() {
    let words = |ui: &egui::Ui, brush: &Brush<'_>| {
        let font = egui::FontId::proportional(20.0);
        let laid = ui
            .painter()
            .layout_no_wrap("Farm".into(), font, Color32::WHITE);
        brush.words(&laid, pos2(10.0, 10.0), 1.0, Color32::WHITE);
    };
    let boxed = |_: &egui::Ui, brush: &Brush<'_>| {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(60.0, 30.0));
        brush.boxed(rect, 2.0, [1.0; 4], ([0.0; 4], 0.0));
    };
    let line = [[0.0, 0.0], [60.0, 0.0], [30.0, 40.0]];
    let shape = |_: &egui::Ui, brush: &Brush<'_>| {
        brush.shape(&line, true, [1.0; 4], ([0.0, 0.0, 0.0, 1.0], 1.0));
    };
    for (name, plain, outline, glow) in [
        (
            "words",
            drawn(Drawing::Plain, words),
            drawn(Drawing::Outline, words),
            drawn(Drawing::Glow, words),
        ),
        (
            "a box",
            drawn(Drawing::Plain, boxed),
            drawn(Drawing::Outline, boxed),
            drawn(Drawing::Glow, boxed),
        ),
        (
            "a shape",
            drawn(Drawing::Plain, shape),
            drawn(Drawing::Outline, shape),
            drawn(Drawing::Glow, shape),
        ),
    ] {
        assert!(
            outline > plain && glow > plain,
            "{name}: {plain} {outline} {glow}"
        );
    }
    // On its pixels, each is one picture.
    assert_eq!(drawn(Drawing::Pixel, words), 1);
    assert_eq!(drawn(Drawing::Pixel, shape), 1);
}

#[test]
fn a_letter_on_the_screen_s_pixels_looks_the_same_wherever_it_is() {
    let mut window = Window::new();
    window.frame(vec![], |ui| {
        let font = egui::FontId::proportional(12.0);
        let laid = ui
            .painter()
            .layout_no_wrap("till lit".into(), font, Color32::WHITE);
        let found = letters(ui.painter(), &laid, ui.ctx().pixels_per_point());
        assert_eq!(found.len(), 7, "a space has none");
        assert!(found.windows(2).all(|two| two[0].at.x < two[1].at.x));
        assert!(found.iter().all(|l| l.at == l.at.round()));
        let ls: Vec<_> = [2, 3, 4].iter().map(|n| found[*n].from).collect();
        assert!(ls.windows(2).all(|two| two[0] == two[1]), "{ls:?}");
    });
}

#[test]
fn a_box_s_round_corners_stay_in_it() {
    let rect = Rect::from_min_size(pos2(5.0, 5.0), vec2(30.0, 10.0));
    let line = rounded(rect, 99.0);
    let inside = rect.expand(0.001);
    assert!(line.iter().all(|p| inside.contains((*p).into())));
    assert_eq!(bounds(&line).map(f32::round), [5.0, 5.0, 30.0, 10.0]);
}

#[test]
fn words_of_nearly_the_line_s_colour_get_no_line() {
    let line = Color32::from_rgb(20, 16, 22);
    assert!(alike(Color32::from_rgb(58, 40, 44), line));
    assert!(!alike(Color32::WHITE, line));
    assert!(!alike(Color32::from_rgb(200, 30, 30), line));
}

#[test]
fn curved_words_rise_in_the_middle_and_keep_their_place_across() {
    let mut window = Window::new();
    window.frame(vec![], |ui| {
        let font = egui::FontId::proportional(20.0);
        let words = "a long line of words".to_string();
        let plain = ui.painter().layout_no_wrap(words, font, Color32::WHITE);
        assert!(Arc::ptr_eq(&curved(plain.clone(), 0.0, 1.0), &plain));
        let foot = |galley: &egui::Galley, n: usize| galley.rows[0].row.glyphs[n].pos;
        let last = plain.rows[0].row.glyphs.len() - 1;
        for degrees in [40.0, -40.0] {
            let bent = curved(plain.clone(), degrees, 1.0);
            assert!((bent.mesh_bounds.center().x - plain.mesh_bounds.center().x).abs() < 1.0);
            let down = foot(&bent, 0).y - foot(&bent, last / 2).y;
            assert!(down * degrees > 0.0, "{degrees}: {down}");
            assert!((foot(&bent, 0).y - foot(&bent, last).y).abs() < 1.5);
            // Its box holds all of it.
            let room = bent.rect.expand(4.0);
            assert!(
                room.contains_rect(bent.mesh_bounds),
                "{room} {}",
                bent.mesh_bounds
            );
            assert!(bent.size().y > plain.size().y);
        }
        // Never so far round that its ends meet.
        let round = curved(plain.clone(), 180.0, 0.1);
        let ends = foot(&round, last) - foot(&round, 0);
        assert!(ends.length() > 5.0, "{ends:?}");
    });
}

#[test]
fn a_light_is_even_all_round_and_gone_past_its_reach() {
    let dot = Rect::from_min_size(pos2(10.0, 10.0), vec2(2.0, 2.0));
    let mut light = Light::new(dot, 14.0);
    light.add(dot.center(), 40.0);
    let before: f32 = light.held.iter().sum();
    light.soften();
    let after: f32 = light.held.iter().sum();
    assert!(
        (before - after).abs() < 0.01,
        "none is lost: {before} {after}"
    );
    let at = |x: f32, y: f32| {
        let near = |n: &usize| (light.middle(*n) - (dot.center() + vec2(x, y))).length_sq();
        let nearest = (0..light.held.len()).min_by(|a, b| near(a).total_cmp(&near(b)));
        light.held[nearest.unwrap()]
    };
    let [right, left, up, down] = [at(6.0, 0.0), at(-6.0, 0.0), at(0.0, -6.0), at(0.0, 6.0)];
    assert!(right > 0.0 && at(0.0, 0.0) > right);
    for other in [left, up, down] {
        assert!((right - other).abs() < right * 0.35, "{right} {other}");
    }
    assert!(light.held[0] < 0.001);
}
