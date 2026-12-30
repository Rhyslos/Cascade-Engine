use super::*;
use crate::in3d::In3d;
use crate::laid3::{Ran3, Runs3};
use crate::solid3::Collider3;
use crate::world::{EntityId, Transform, World};

/// A line that bends both ways, turns tightly and climbs.
fn winding() -> Line3 {
    Line3::through(&[
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 9.0],
        [12.0, 1.0, 11.0],
        [13.0, 2.0, 14.0],
        [9.0, 2.0, 15.0],
        [8.0, 0.5, 30.0],
    ])
}

/// One with room for its corners, that climbs too.
fn cornered() -> Line3 {
    Line3::through(&[
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 12.0],
        [10.0, 1.0, 16.0],
        [18.0, 1.0, 8.0],
        [12.0, 0.0, -4.0],
    ])
}

fn holds(ran: &Ran3) -> f32 {
    let each = ran.each.iter().map(|three| {
        let [a, b, c] = three.map(|n| ran.corners[n as usize].0);
        dot(a, cross(b, c)) / 6.0
    });
    each.sum()
}

/// Every edge has a triangle on either side, by where its ends are.
fn is_closed(ran: &Ran3, what: &str) {
    let key = |n: u32| {
        ran.corners[n as usize]
            .0
            .map(|v| (v * 1.0e3).round() as i64)
    };
    let mut edges = std::collections::BTreeMap::new();
    for three in &ran.each {
        for n in 0..3 {
            let [a, b] = [three[n], three[(n + 1) % 3]].map(key);
            if a != b {
                *edges
                    .entry(if a < b { [a, b] } else { [b, a] })
                    .or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
    }
    let open: Vec<_> = edges.iter().filter(|(_, n)| **n != 0).take(8).collect();
    assert!(open.is_empty(), "{what}: of {} edges {open:?}", edges.len());
}

#[test]
fn a_line_goes_through_its_points_and_never_turns_in_jumps() {
    for closed in [false, true] {
        let line = Line3 {
            closed,
            ..winding()
        };
        let stops = line.stops();
        for point in &line.points {
            let nearest = stops.iter().map(|stop| length(less(stop.at, point.at)));
            assert!(nearest.fold(f32::MAX, f32::min) < 1.0e-3, "{point:?}");
        }
        for pair in stops.windows(2) {
            let turns = dot(pair[0].ahead, pair[1].ahead).clamp(-1.0, 1.0).acos();
            assert!(turns.to_degrees() < 6.0, "{pair:?}");
            assert!(pair[1].far > pair[0].far);
        }
        let ends = [stops[0], stops[stops.len() - 1]];
        assert_eq!(length(less(ends[0].at, ends[1].at)) < 1.0e-3, closed);
    }
}

#[test]
fn straight_ones_have_nothing_between_and_a_sharp_one_two_at_its_turn() {
    let mut line = Line3::through(&[[0.0; 3], [0.0, 0.0, 10.0]]);
    assert_eq!(line.stops().len(), 2);
    line = Line3::through(&[[0.0; 3], [0.0, 0.0, 10.0], [6.0, 0.0, 10.0]]);
    line.points.iter_mut().for_each(|point| point.sharp = true);
    let stops = line.stops();
    assert_eq!(stops.len(), 4);
    assert_eq!(line.long(), 16.0);
    // Both go across to the same corner, as wide as the rest.
    assert_eq!(stops[1].across, stops[2].across);
    let across = stops[1].across;
    assert!((across[0] - 1.0).abs() < 1.0e-4 && (across[2] + 1.0).abs() < 1.0e-4);
}

#[test]
fn a_point_put_in_changes_nothing_of_where_it_goes() {
    let mut line = winding();
    let before = line.stops();
    let long = line.long();
    for on in [0.5, 2.3, 4.7, 6.2] {
        let n = line.put_in(on).unwrap();
        assert_eq!(n, on as usize + 1);
    }
    assert!((line.long() - long).abs() < 0.01, "{} {long}", line.long());
    for stop in line.stops() {
        let near = before.windows(2).map(|pair| {
            let by = less(pair[1].at, pair[0].at);
            let share = dot(less(stop.at, pair[0].at), by) / dot(by, by);
            length(less(stop.at, along(pair[0].at, by, share.clamp(0.0, 1.0))))
        });
        let near = near.fold(f32::MAX, f32::min);
        assert!(near < 0.02, "{near} off at {:?}", stop.at);
    }
}

#[test]
fn what_lies_along_it_is_whole_smooth_and_never_folded_over() {
    for (closed, sharp) in [(false, false), (true, false), (false, true), (true, true)] {
        for is in Runs3::ALL {
            for beside in [0.0, 0.5, -0.5] {
                let mut line = if sharp { cornered() } else { winding() };
                line.closed = closed;
                line.points.iter_mut().for_each(|point| point.sharp = sharp);
                line.along = vec![Along3 {
                    beside: [beside, 0.2],
                    ..Along3::new(is)
                }];
                let laid = line.laid(&Shells::new());
                let ran = &laid.ran[0];
                is_closed(ran, &format!("{is:?} {closed} {sharp} {beside}"));
                let [w, h] = ran_size(is);
                let much = holds(ran);
                let about = w * h * laid.long;
                assert!(
                    much > 0.75 * about && much < 1.25 * about,
                    "{is:?}: {much} {about}"
                );
                // Lit as it faces, but for a hair where it climbs round a tight corner.
                let (mut all, mut off) = (0.0, 0.0);
                for three in &ran.each {
                    let [a, b, c] = three.map(|n| ran.corners[n as usize]);
                    let out = cross(less(b.0, a.0), less(c.0, a.0));
                    let lit = [a, b, c].map(|corner| dot(corner.1, out) / length(out));
                    all += length(out);
                    if lit.iter().any(|lit| *lit < 0.95) {
                        off += length(out);
                    }
                }
                let share = off / all;
                assert!(share < 0.02, "{is:?} {closed} {sharp} {beside}: {share}");
            }
        }
    }
}

fn ran_size(is: Runs3) -> [f32; 2] {
    let [w, h] = is.size();
    if is == Runs3::Pipe {
        // Round, by its sides.
        [w * 0.25 * std::f32::consts::PI, h]
    } else {
        [w, h]
    }
}

#[test]
fn a_straight_wall_is_a_box_with_its_picture_upright_and_unmirrored() {
    let mut line = Line3::through(&[[0.0; 3], [0.0, 0.0, 10.0]]);
    line.along = vec![Along3::new(Runs3::Wall)];
    let laid = line.laid(&Shells::new());
    let ran = &laid.ran[0];
    assert!((holds(ran) - 3.0).abs() < 1.0e-3);
    for (at, out, on) in &ran.corners {
        if out[0].abs() > 0.9 {
            // Right on the picture is right of who looks at that side.
            let right = if out[0] > 0.0 { at[2] } else { -at[2] };
            assert!((on[0] - right).abs() < 1.0e-4 && (on[1] - at[1]).abs() < 1.0e-4);
        }
    }
}

fn level(line: Line3) -> (World, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Road", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        line: Some(Box::new(line)),
        collider: Some(Collider3::default()),
        ..In3d::at([5.0, 0.0, 0.0])
    }));
    (world, id)
}

#[test]
fn a_road_is_kept_in_a_level_met_and_stood_on() {
    let mut line = winding();
    line.points[2].sharp = true;
    line.put_in(1.5).unwrap();
    let beside = Along3 {
        beside: [-2.0, 0.0],
        ..Along3::new(Runs3::Wall)
    };
    line.along = vec![Along3::new(Runs3::Road), beside];
    let place = line.place_at(3.0).unwrap();
    let which = |x: f32| {
        let over = place.point([x, 5.0, 0.0]);
        line.laid(&Shells::new()).met(over, [0.0, -1.0, 0.0])
    };
    assert_eq!([0.0, -2.0, 9.0].map(which), [Some(0), Some(1), None]);
    let (mut world, id) = level(line);
    let text = crate::level::write(&world);
    let read = crate::level::read(&text).unwrap();
    let back = read.iter().next().unwrap().0;
    let line = |world: &World, id| world.in3d(id).unwrap().line.clone().unwrap();
    assert_eq!(line(&read, back), line(&world, id));

    let on = line(&world, id).place_at(6.0).unwrap().at;
    let place = along(on, [5.0, 0.0, 0.0], 1.0);
    let down =
        |world: &World| world.met3(along(place, [0.0, 5.0, 0.0], 1.0), [0.0, -1.0, 0.0], None);
    let met = down(&world).unwrap();
    assert_eq!(met.id, id);
    assert!(
        (met.at[1] - place[1] - 0.1).abs() < 0.02 && met.out[1] > 0.9,
        "{met:?}"
    );

    let ball = world.spawn("Ball", Transform::default());
    world.get_mut(ball).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(crate::in3d::Shape3 {
            is: crate::in3d::Is3::Box,
            size: [0.5; 3],
            ..crate::in3d::Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: Some(crate::solid3::Body3::default()),
        ..In3d::at(along(place, [0.0, 1.0, 0.0], 1.0))
    }));
    for _ in 0..90 {
        world.step_bodies(1.0 / 60.0, 16.0);
    }
    let high = world.place3(ball).unwrap().at[1];
    assert!(
        high > place[1] && high < place[1] + 0.3,
        "{high} on {place:?}"
    );
}

#[test]
fn a_place_along_it_goes_round_a_closed_one_and_stops_at_an_ends() {
    let mut line = winding();
    let long = line.long();
    assert_eq!(line.place_at(long + 5.0), line.place_at(long));
    assert_eq!(line.place_at(-5.0).unwrap().at, line.points[0].at);
    line.closed = true;
    let round = line.long();
    let [a, b] = [2.0, 2.0 + round].map(|far| line.place_at(far).unwrap().at);
    assert!(length(less(a, b)) < 1.0e-2);
    for n in 0..200 {
        let place = line.place_at(round * n as f32 / 200.0).unwrap();
        let [right, up, ahead] = place.turn.0;
        assert!(dot(cross(right, up), ahead) > 0.999);
    }
}
