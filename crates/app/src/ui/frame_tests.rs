use super::*;
use proptest::prelude::*;

fn window(w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
}

#[test]
fn the_design_s_window_is_laid_out_as_drawn() {
    let places = place(window(1440.0, 900.0), &Sizes::default());
    assert_eq!(places.tab_bar.height(), size::TAB_BAR_H);
    assert_eq!(places.ribbon.top(), 34.0);
    // One row with room to read (the project lead, 2026-12-17): 44 high.
    assert_eq!(places.ribbon.bottom(), 34.0 + size::RIBBON_H);
    assert_eq!(places.status.top(), 876.0);
    assert_eq!(places.left.width(), LEFT);
    assert_eq!(places.right.width(), RIGHT);
    assert_eq!(places.bottom.height(), BOTTOM);
    // The centre sits between the slots, a line from each.
    assert_eq!(places.centre.left(), LEFT + 1.0);
    assert_eq!(places.centre.right(), 1440.0 - RIGHT - 1.0);
    assert_eq!(places.centre.bottom() + 1.0, places.bottom.top());
    assert_eq!(places.bottom.bottom(), places.status.top());
    assert_eq!(places.sizes, Sizes::default());
}

#[test]
fn slots_keep_within_their_limits() {
    let room = window(1440.0, 900.0);
    let tiny = place(
        room,
        &Sizes {
            left: 10.0,
            right: -50.0,
            bottom: 1.0,
            ribbon_folded: false,
            hints_off: false,
        },
    );
    assert_eq!(tiny.sizes.left, SIDE_MIN);
    assert_eq!(tiny.sizes.right, SIDE_MIN);
    assert_eq!(tiny.sizes.bottom, BOTTOM_MIN);
    let huge = place(
        room,
        &Sizes {
            left: 5000.0,
            right: 5000.0,
            bottom: 5000.0,
            ribbon_folded: false,
            hints_off: false,
        },
    );
    assert!(huge.centre.width() >= CENTRE_MIN_W - 0.01);
    assert!(huge.centre.height() >= size::DOC_TAB_H + VIEW_MIN_H - 0.01);
}

#[test]
fn a_size_that_isn_t_a_number_is_the_standard() {
    let places = place(
        window(1440.0, 900.0),
        &Sizes {
            left: f32::NAN,
            right: f32::INFINITY,
            bottom: f32::NEG_INFINITY,
            ribbon_folded: false,
            hints_off: false,
        },
    );
    assert_eq!(places.sizes, Sizes::default());
}

#[test]
fn a_narrow_window_narrows_the_sides_alike_and_keeps_the_centre() {
    let places = place(window(560.0, 520.0), &Sizes::default());
    assert!(places.centre.width() >= CENTRE_MIN_W - 0.01);
    let share = places.sizes.left / places.sizes.right;
    assert!((share - SIDE_MIN / SIDE_MIN).abs() < 0.01, "{share}");
}

#[test]
fn the_launcher_s_smallest_window_still_fits_everything() {
    let places = place(window(760.0, 520.0), &Sizes::default());
    assert!(places.centre.width() >= CENTRE_MIN_W - 0.01);
    assert!(places.left.width() > 0.0 && places.right.width() > 0.0);
    assert!(places.bottom.height() >= BOTTOM_MIN);
}

proptest! {
    #[test]
    fn nothing_is_ever_drawn_inside_out_or_outside_the_window(
        w in 0.0f32..4000.0,
        h in 0.0f32..3000.0,
        left in -10_000.0f32..10_000.0,
        right in -10_000.0f32..10_000.0,
        bottom in -10_000.0f32..10_000.0,
    ) {
        let room = window(w, h);
        let places = place(room, &Sizes { left, right, bottom, ribbon_folded: false, hints_off: false });
        for part in [
            places.tab_bar, places.ribbon, places.left, places.right,
            places.centre, places.bottom, places.status,
        ] {
            prop_assert!(part.width() >= 0.0 && part.height() >= 0.0, "{part:?}");
            prop_assert!(part.left() >= room.left() - 0.01 && part.right() <= room.right() + 0.01, "{part:?} in {room:?}");
        }
        prop_assert!(places.left.right() <= places.centre.left());
        prop_assert!(places.centre.right() <= places.right.left() + 0.01);
    }
}

#[test]
fn a_closable_document_tab_closes_from_the_cross_inside_it() {
    use crate::ui::test_window::{Window, click};
    use std::cell::Cell;
    let mut window = Window::new();
    let closed = Cell::new(false);
    let picked = Cell::new(false);
    let tab_rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        let (tab, close) = closable_doc_tab(ui, Icon::Clips, "slimes.cclips", true);
        tab_rect.set(tab.rect);
        closed.set(closed.get() || close);
        picked.set(picked.get() || (tab.clicked() && !close));
    };
    window.frame(vec![], &mut draw);
    let cross = window.find("Close slimes.cclips");
    assert!(
        tab_rect.get().contains_rect(cross),
        "the × is inside the tab"
    );
    click(
        &mut window,
        tab_rect.get().left_center() + vec2(8.0, 0.0),
        &mut draw,
    );
    assert!(picked.get() && !closed.get());
    click(&mut window, cross.center(), &mut draw);
    assert!(closed.get());
}

#[test]
fn remembered_sizes_that_aren_t_numbers_fit_to_use_go_back_to_the_standard() {
    let damaged = Sizes {
        left: f32::NAN,
        right: -40.0,
        bottom: f32::INFINITY,
        ribbon_folded: false,
        hints_off: false,
    };
    assert_eq!(damaged.sane(), Sizes::default());
    let dragged = Sizes {
        left: 300.0,
        right: 280.0,
        bottom: 200.0,
        ribbon_folded: false,
        hints_off: false,
    };
    assert_eq!(dragged.sane(), dragged);
}

#[test]
fn the_bottom_panel_folds_to_its_tab_bar_and_the_view_takes_the_room() {
    let room = window(1440.0, 900.0);
    let open = place_folding(room, &Sizes::default(), 1.0);
    let folded = place_folding(room, &Sizes::default(), 0.0);
    let half = place_folding(room, &Sizes::default(), 0.5);
    assert_eq!(folded.bottom.height(), size::BOTTOM_BAR_H);
    assert_eq!(open.bottom.height(), BOTTOM);
    assert!(half.bottom.height() > folded.bottom.height() && half.bottom.height() < BOTTOM);
    assert_eq!(
        folded.centre.height() - open.centre.height(),
        BOTTOM - size::BOTTOM_BAR_H,
        "the view grows by what the panel gave up"
    );
    assert_eq!(folded.sizes.bottom, BOTTOM, "its size open is kept");
    for odd in [f32::NAN, -1.0, 7.0] {
        let placed = place_folding(room, &Sizes::default(), odd);
        assert!(placed.bottom.height() >= size::BOTTOM_BAR_H, "{odd}");
    }
}

#[test]
fn a_folded_ribbon_gives_its_room_to_everything_under_it() {
    let room = window(1440.0, 900.0);
    let open = place(room, &Sizes::default());
    let folded = place(
        room,
        &Sizes {
            ribbon_folded: true,
            hints_off: false,
            ..Sizes::default()
        },
    );
    assert_eq!(open.ribbon.height(), size::RIBBON_H);
    assert_eq!(folded.ribbon.height(), 0.0);
    assert_eq!(folded.left.top(), folded.tab_bar.bottom());
    assert_eq!(
        folded.centre.height() - open.centre.height(),
        size::RIBBON_H
    );
}

#[test]
fn a_middle_click_closes_a_document_tab() {
    use crate::ui::test_window::Window;
    let mut window = Window::new();
    let mut closed = false;
    let tab_at = std::cell::Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut egui::Ui| {
        let (response, close) = closable_doc_tab(ui, Icon::LevelFile, "level", true);
        tab_at.set(response.rect);
        closed |= close;
    };
    window.frame(vec![], &mut draw);
    let at = tab_at.get().center();
    let middle = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Middle,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    window.frame(vec![egui::Event::PointerMoved(at), middle(true)], &mut draw);
    window.frame(vec![middle(false)], &mut draw);
    assert!(closed);
}

#[test]
fn a_long_message_wraps_onto_more_lines_instead_of_running_off_the_row() {
    let mut window = crate::ui::test_window::Window::new();
    let long = "A collider of tiles is on Wall, which has no tile map: give it a tile map in Properties, or choose a box for its collider's shape.";
    let mut rows = Vec::new();
    window.frame(vec![], |ui| {
        ui.set_width(300.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        rows.push(wrapped_message_row(ui, 26.0, None, "Short", "").0);
        rows.push(
            wrapped_message_row(
                ui,
                26.0,
                Some((Icon::Error, colour::ERROR)),
                long,
                "in the level · Wall",
            )
            .0,
        );
    });
    assert_eq!(rows[0].height(), 26.0);
    assert!(rows[1].height() > 26.0 * 2.0, "{:?}", rows[1]);
    assert!(rows[1].width() <= 300.0 + 0.5, "{:?}", rows[1]);
    assert_eq!(rows[1].top(), rows[0].bottom());
}
