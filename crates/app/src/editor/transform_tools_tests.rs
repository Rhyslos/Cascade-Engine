use super::*;

fn square() -> Gizmo {
    gizmo(
        &[[
            pos2(100.0, 100.0),
            pos2(140.0, 100.0),
            pos2(140.0, 140.0),
            pos2(100.0, 140.0),
        ]],
        None,
    )
    .unwrap()
}

#[test]
fn the_handles_sit_round_the_middle_and_corner_of_what_s_picked() {
    let g = square();
    assert_eq!(g.centre, pos2(120.0, 120.0));
    assert_eq!(g.corner, pos2(140.0, 100.0));
    assert_eq!(gizmo(&[], None), None);
}

#[test]
fn with_one_entity_picked_the_handles_sit_where_it_stands() {
    // Its feet, the middle of its outline's foot, where its offsets count
    // from; the Size corner stays at its outline's corner.
    let quad = [
        pos2(100.0, 140.0),
        pos2(140.0, 140.0),
        pos2(140.0, 100.0),
        pos2(100.0, 100.0),
    ];
    let g = gizmo(&[quad], Some(pos2(120.0, 140.0))).unwrap();
    assert_eq!(g.centre, pos2(120.0, 140.0));
    assert_eq!(g.corner, pos2(140.0, 100.0));
}

#[test]
fn each_tool_finds_its_own_handles_and_select_has_none() {
    let g = square();
    let c = g.centre;
    assert_eq!(handle_at(Tool::Move, &g, c), Some(Handle::Middle));
    assert_eq!(
        handle_at(Tool::Move, &g, c + vec2(30.0, 1.0)),
        Some(Handle::Arrow(0))
    );
    assert_eq!(
        handle_at(Tool::Move, &g, c - vec2(1.0, 30.0)),
        Some(Handle::Arrow(1))
    );
    assert_eq!(handle_at(Tool::Move, &g, c + vec2(30.0, 30.0)), None);
    assert_eq!(
        handle_at(Tool::Turn, &g, c + vec2(RING, 0.0)),
        Some(Handle::Ring)
    );
    assert_eq!(handle_at(Tool::Turn, &g, c), None);
    assert_eq!(handle_at(Tool::Size, &g, g.corner), Some(Handle::Corner));
    assert_eq!(handle_at(Tool::Size, &g, c), None);
    for at in [c, g.corner, c + vec2(RING, 0.0)] {
        assert_eq!(handle_at(Tool::Select, &g, at), None);
    }
}

#[test]
fn a_quarter_way_round_the_ring_anticlockwise_is_a_quarter_turn() {
    let c = pos2(0.0, 0.0);
    // Window y goes down: from the right of the middle to above it is
    // anticlockwise.
    let turn = turn_of(c, pos2(10.0, 0.0), pos2(0.0, -10.0), false);
    assert!((turn - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    let back = turn_of(c, pos2(10.0, 0.0), pos2(0.0, 10.0), false);
    assert!((back + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    // Across the far side, the short way round.
    let short = turn_of(c, pos2(-10.0, 1.0), pos2(-10.0, -1.0), false);
    assert!(short.abs() < 0.3, "{short}");
}

#[test]
fn ctrl_keeps_turns_to_whole_steps_of_fifteen_degrees() {
    let c = pos2(0.0, 0.0);
    let from = pos2(10.0, 0.0);
    let at = |deg: f32| {
        let r = deg.to_radians();
        pos2(10.0 * r.cos(), -10.0 * r.sin())
    };
    let turn = turn_of(c, from, at(37.0), true).to_degrees();
    assert!((turn - 30.0).abs() < 1e-3, "{turn}");
}

#[test]
fn sizing_grows_by_how_much_farther_the_pointer_is() {
    let c = pos2(0.0, 0.0);
    assert!((growth_of(c, pos2(10.0, 0.0), pos2(20.0, 0.0)) - 2.0).abs() < 1e-6);
    assert!((growth_of(c, pos2(10.0, 0.0), pos2(0.0, 5.0)) - 0.5).abs() < 1e-6);
    // Never to nothing, never past a hundred times, nothing from the middle.
    assert_eq!(growth_of(c, pos2(10.0, 0.0), c), 0.01);
    assert_eq!(growth_of(c, pos2(1.0, 0.0), pos2(5000.0, 0.0)), 100.0);
    assert_eq!(growth_of(c, c, pos2(5.0, 0.0)), 1.0);
}

#[test]
fn places_go_round_and_away_from_the_middle() {
    let p = turned_round([0.0, 0.0], [2.0, 0.0], std::f32::consts::FRAC_PI_2);
    assert!((p[0]).abs() < 1e-5 && (p[1] - 2.0).abs() < 1e-5);
    assert_eq!(turned_round([1.0, 1.0], [1.0, 1.0], 1.0), [1.0, 1.0]);
    assert_eq!(grown_from([1.0, 1.0], [3.0, 2.0], 2.0), [5.0, 3.0]);
    assert_eq!(grown_from([1.0, 1.0], [1.0, 1.0], 9.0), [1.0, 1.0]);
}

#[test]
fn transform_has_every_handle_at_once() {
    let g = Gizmo {
        centre: egui::pos2(100.0, 100.0),
        corner: egui::pos2(160.0, 70.0),
    };
    let c = g.centre;
    assert_eq!(handle_at(Tool::Transform, &g, c), Some(Handle::Middle));
    assert_eq!(
        handle_at(Tool::Transform, &g, c + vec2(30.0, 0.0)),
        Some(Handle::Arrow(0))
    );
    assert_eq!(
        handle_at(Tool::Transform, &g, c - vec2(0.0, 30.0)),
        Some(Handle::Arrow(1))
    );
    assert_eq!(
        handle_at(Tool::Transform, &g, g.corner),
        Some(Handle::Corner)
    );
    assert_eq!(
        handle_at(Tool::Transform, &g, c + vec2(-RING, 0.0)),
        Some(Handle::Ring)
    );
    assert_eq!(handle_at(Tool::Transform, &g, c + vec2(-20.0, 20.0)), None);
    // Its key is T, after Size on the bar.
    assert_eq!(
        Tool::ALL[4],
        (Tool::Transform, Icon::Transform, "Transform", egui::Key::T)
    );
}
