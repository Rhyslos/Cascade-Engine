use super::*;

fn moved(mut block: Block, by: V3) -> Block {
    block.move_all(by);
    block
}

fn holds(block: &Block, much: f64) {
    block.check().unwrap();
    let has = block.holds();
    assert!(
        (has - much).abs() < 1.0e-3 * much.max(1.0),
        "{has}, not {much}"
    );
}

/// Every face is flat, and turned away from what it's a side of.
fn is_sound(block: &Block) {
    block.check().unwrap();
    for (n, face) in block.faces.iter().enumerate() {
        let (out, middle) = (block.out(n), block.middle(n));
        for corner in face.corners() {
            let off = dot(out, minus(block.corners[corner as usize], middle));
            assert!(off.abs() < 1.0e-4, "face {n} isn't flat: {off}");
        }
    }
}

#[test]
fn what_is_drawn_out_is_closed_and_holds_what_it_should() {
    holds(&Block::a_box([2.0, 3.0, 4.0]), 24.0);
    holds(&Block::ramp([2.0, 3.0, 4.0]), 12.0);
    let stairs = Block::stairs([2.0, 2.0, 4.0], 0.5);
    holds(&stairs, 2.0 * 0.5 * (1.0 + 2.0 + 3.0 + 4.0));
    assert_eq!(stairs.faces.len(), 2 + 2 + 2 * 4);
    let round = Block::round([2.0, 3.0, 2.0], 32);
    assert!(round.holds() > 9.3 && round.holds() < 9.43);
    let room = Block::room([5.0, 3.0, 4.0], 0.25);
    holds(&room, 60.0 - 4.5 * 2.75 * 3.5);
    // Its foot, its four sides, its rim, and four walls and a floor inside.
    assert_eq!(room.faces.len(), 11);
    assert_eq!(room.faces.iter().filter(|f| f.rings.len() == 2).count(), 1);
    for block in [&stairs, &round, &room] {
        is_sound(block);
    }
}

#[test]
fn a_door_and_a_window_go_through_a_wall_and_leave_it_whole_round_them() {
    let wall = Block::a_box([6.0, 3.0, 0.25]);
    let door = moved(Block::a_box([1.0, 2.0, 1.0]), [-1.5, 0.0, 0.0]);
    let with_door = wall.cut(&door).unwrap();
    holds(&with_door, 6.0 * 3.0 * 0.25 - 2.0 * 0.25);
    // The foot's in two, and the way through has two sides and a top.
    assert_eq!(with_door.faces.len(), 6 + 1 + 3);
    let window = moved(Block::a_box([1.0, 1.0, 1.0]), [1.5, 1.0, 0.0]);
    let both = with_door.cut(&window).unwrap();
    assert_eq!(both.faces.len(), 6 + 1 + 3 + 4);
    assert_eq!(both.faces.iter().filter(|f| f.rings.len() == 2).count(), 2);
    is_sound(&both);
    // The front with both is one face still, and what's drawn covers just that.
    let front = (0..both.faces.len())
        .find(|n| both.out(*n)[2] < -0.9)
        .unwrap();
    let covers: f64 = both
        .pieces()
        .iter()
        .filter(|piece| piece.face as usize == front)
        .map(|piece| {
            let [a, b, c] = piece.corners.map(|n| both.corners[n as usize]);
            0.5 * long(cross(minus(b, a), minus(c, a)))
        })
        .sum();
    assert!((covers - (18.0 - 2.0 - 1.0)).abs() < 1.0e-6, "{covers}");
}

#[test]
fn what_only_touches_cuts_nothing_and_what_covers_it_leaves_nothing() {
    let block = Block::a_box([2.0; 3]);
    let beside = moved(Block::a_box([2.0; 3]), [2.0, 0.0, 0.0]);
    assert_eq!(block.cut(&beside).unwrap().faces.len(), 6);
    holds(&block.cut(&beside).unwrap(), 8.0);
    assert_eq!(
        block.cut(&Block::a_box([4.0, 5.0, 4.0])),
        Err(Trouble::Nothing)
    );
    assert_eq!(block.cut(&block), Err(Trouble::Nothing));
    let inside = moved(Block::a_box([1.0; 3]), [0.0, 0.5, 0.0]);
    let hollow = block.cut(&inside).unwrap();
    holds(&hollow, 7.0);
    assert_eq!(hollow.faces.len(), 12);
}

#[test]
fn joined_side_by_side_two_are_one_with_no_wall_between() {
    let block = Block::a_box([2.0; 3]);
    let beside = moved(Block::a_box([2.0; 3]), [2.0, 0.0, 0.0]);
    let joined = block.join(&beside).unwrap();
    holds(&joined, 16.0);
    is_sound(&joined);
    // As high, but its sides are in two yet: each keeps what it's made of.
    assert_eq!(joined.faces.len(), 10);
    let lower = moved(Block::a_box([2.0, 1.0, 1.0]), [2.0, 0.0, 0.0]);
    holds(&block.join(&lower).unwrap(), 10.0);
    let over = moved(Block::a_box([2.0; 3]), [1.0, 1.0, 1.0]);
    holds(&block.join(&over).unwrap(), 15.0);
    let apart = moved(Block::a_box([1.0; 3]), [5.0, 0.0, 0.0]);
    holds(&block.join(&apart).unwrap(), 9.0);
    holds(&block.join(&block).unwrap(), 8.0);
}

#[test]
fn a_face_is_pulled_out_pushed_in_and_moved() {
    let mut block = Block::a_box([2.0; 3]);
    let top = (0..6).find(|n| block.out(*n)[1] > 0.9).unwrap();
    block.pull(&[top], [0.0, 1.0, 0.0]).unwrap();
    holds(&block, 12.0);
    assert_eq!(block.faces.len(), 10);
    assert!(block.out(top)[1] > 0.9 && (block.middle(top)[1] - 3.0).abs() < 1.0e-9);
    block.smaller_in(top, 0.5).unwrap();
    block.pull(&[top], [0.0, -1.0, 0.0]).unwrap();
    holds(&block, 11.0);
    is_sound(&block);
    // So far in there's no room.
    let before = block.clone();
    assert_eq!(block.smaller_in(top, 0.6), Err(Trouble::Nothing));
    assert_eq!(block, before);

    let mut wedge = Block::a_box([2.0; 3]);
    let front: Vec<u32> = (0..8)
        .filter(|n| wedge.corners[*n as usize][1] > 1.0 && wedge.corners[*n as usize][2] < 0.0)
        .collect();
    wedge.move_corners(&front, [0.0, -2.0, 0.0]).unwrap();
    holds(&wedge, 4.0);
    assert_eq!(wedge.corners.len(), 6);
    is_sound(&wedge);
}

#[test]
fn two_faces_beside_each_other_are_pulled_as_one() {
    let mut block = Block::a_box([2.0; 3]);
    block
        .cut_across([0.5, 0.0, 0.0], [1.0, 0.0, 0.0], None)
        .unwrap();
    holds(&block, 8.0);
    assert_eq!(block.faces.len(), 10);
    let tops: Vec<usize> = (0..10).filter(|n| block.out(*n)[1] > 0.9).collect();
    assert_eq!(tops.len(), 2);
    let mut one = block.clone();
    one.pull(&tops, [0.0, 1.0, 0.0]).unwrap();
    holds(&one, 12.0);
    assert_eq!(one.faces.len(), 10 + 6);
    block.pull(&tops[..1], [0.0, 1.0, 0.0]).unwrap();
    is_sound(&block);
    let more = block.holds() - 8.0;
    assert!((more - 1.0).abs() < 1.0e-9 || (more - 3.0).abs() < 1.0e-9);
}

#[test]
fn a_picture_lies_straight_and_as_big_on_every_side() {
    let mut block = Block::a_box([2.0; 3]);
    for n in 0..6 {
        let ring = block.faces[n].rings[0].clone();
        let at = |n: usize| block.corners[ring[n] as usize];
        let [a, b, c] = [0, 1, 2].map(|k| block.lies(n, at(k)).map(f64::from));
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        assert!((area - 4.0).abs() < 1.0e-5, "never mirrored: {area}");
    }
    let at = block.middle(0);
    let was = block.lies(0, at);
    block.faces[0].laid = Laid {
        size: 2.0,
        turn: 0.0,
        moved: [0.25, 0.0],
    };
    assert_eq!(block.lies(0, at), [was[0] / 2.0 - 0.25, was[1] / 2.0]);
}

/// The next of a row of numbers from 0 to 1 that look like chance.
fn dice(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as f64 / f64::from(1_u32 << 31)
}

#[test]
fn hundreds_of_shapes_cut_and_joined_on_a_grid_and_off_it_come_out_whole() {
    let mut seed = 7;
    for round in 0..400 {
        let on_grid = round % 2 == 0;
        let mut number = |low: f64, high: f64| {
            let v = low + (high - low) * dice(&mut seed);
            if on_grid { (v * 2.0).round() / 2.0 } else { v }
        };
        let mut one = || {
            let size = [number(1.0, 4.0), number(1.0, 3.0), number(1.0, 4.0)];
            let made = match number(0.0, 4.4) as usize {
                0 => Block::a_box(size),
                1 => Block::ramp(size),
                2 => Block::stairs(size, 0.5),
                3 => Block::round(size, 9),
                _ => Block::room(size, 0.25),
            };
            moved(
                made,
                [number(-1.5, 1.5), number(-1.0, 1.0), number(-1.5, 1.5)],
            )
        };
        let (a, b, c) = (one(), one(), one());
        let joined = a.join(&b).unwrap_or_else(|why| panic!("{round}: {why:?}"));
        let empty = |made: Result<Block, Trouble>| match made {
            Ok(made) => made.holds(),
            Err(Trouble::Nothing) => 0.0,
            Err(why) => panic!("{round}: {why:?}"),
        };
        let (without, other) = (empty(a.cut(&b)), empty(b.cut(&a)));
        // What's in both is what's left of either.
        let both = a.holds() - without;
        assert!(
            (both - (b.holds() - other)).abs() < 2.0e-3,
            "{round}: {both}"
        );
        assert!(
            (joined.holds() - (a.holds() + b.holds() - both)).abs() < 2.0e-3,
            "{round}"
        );
        // And once more, of what's been cut already.
        let left = empty(joined.cut(&c));
        let back = empty(joined.join(&c));
        assert!(
            (back - left - c.holds()).abs() < 4.0e-3,
            "{round}: {back} {left}"
        );
    }
}

/// How much the solid wrapped round `corners` holds, that bends inwards nowhere.
fn wrapped(corners: &[V3]) -> f64 {
    let middle = corners.iter().fold([0.0; 3], |sum, at| plus(sum, *at, 1.0));
    let middle = middle.map(|v| v / corners.len() as f64);
    let mut all = 0.0;
    let mut had: Vec<V3> = Vec::new();
    for (n, a) in corners.iter().enumerate() {
        for (m, b) in corners.iter().enumerate().skip(n + 1) {
            for c in &corners[m + 1..] {
                let Some(out) = unit(cross(minus(*b, *a), minus(*c, *a))) else {
                    continue;
                };
                let off = dot(out, minus(middle, *a));
                let out = if off > 0.0 { out.map(|v| -v) } else { out };
                let is_side = corners.iter().all(|at| dot(out, minus(*at, *a)) < 1.0e-6);
                if !is_side || had.iter().any(|was| dot(*was, out) > 1.0 - 1.0e-9) {
                    continue;
                }
                had.push(out);
                let ways = crate::faces::along(out);
                let on = corners
                    .iter()
                    .filter(|at| dot(out, minus(**at, *a)) > -1.0e-6);
                let mut on: Vec<[f64; 2]> = on
                    .map(|at| ways.map(|way| dot(way, minus(*at, *a))))
                    .collect();
                let count = on.len() as f64;
                let mid = [0, 1].map(|k| on.iter().map(|p| p[k]).sum::<f64>() / count);
                let turn = |p: &[f64; 2]| (p[1] - mid[1]).atan2(p[0] - mid[0]);
                on.sort_by(|p, q| turn(p).total_cmp(&turn(q)));
                let next = on.iter().cycle().skip(1);
                let twice = on.iter().zip(next).map(|(p, q)| p[0] * q[1] - p[1] * q[0]);
                all += twice.sum::<f64>() / 2.0 * off.abs() / 3.0;
            }
        }
    }
    all
}

#[test]
fn a_shape_in_solids_holds_as_much_in_as_few_as_can_be() {
    let wall = Block::a_box([6.0, 3.0, 0.25]);
    assert_eq!(wall.solids().len(), 1);
    let door = moved(Block::a_box([1.0, 2.0, 1.0]), [-1.5, 0.0, 0.0]);
    let with_door = wall.cut(&door).unwrap();
    assert_eq!(with_door.solids().len(), 3);
    let window = moved(Block::a_box([1.0, 1.0, 1.0]), [1.5, 1.0, 0.0]);
    let both = with_door.cut(&window).unwrap();
    assert!(both.solids().len() <= 7, "{}", both.solids().len());
    let room = Block::room([5.0, 3.0, 4.0], 0.25);
    assert_eq!(room.solids().len(), 5);
    let round = Block::round([2.0, 3.0, 2.0], 32);
    assert_eq!(round.solids().len(), 1);
    let bitten = room.cut(&moved(round, [2.0, 0.0, 2.0])).unwrap();
    for block in [with_door, both, room, bitten, Block::stairs([2.0; 3], 0.25)] {
        let all: f64 = block.solids().iter().map(|corners| wrapped(corners)).sum();
        assert!(
            (all - block.holds()).abs() < 1.0e-3,
            "{all}, not {}",
            block.holds()
        );
    }
}

#[test]
fn what_isnt_a_shape_is_said_so() {
    let mut open = Block::a_box([1.0; 3]);
    open.faces.pop();
    assert_eq!(open.check(), Err(Trouble::Open));
    let mut broken = Block::a_box([1.0; 3]);
    broken.faces[0].rings[0][0] = 99;
    assert_eq!(broken.check(), Err(Trouble::Broken));
    let mut nowhere = Block::a_box([1.0; 3]);
    nowhere.corners[0][1] = f64::NAN;
    assert_eq!(nowhere.check(), Err(Trouble::Broken));
    assert_eq!(Block::default().check(), Err(Trouble::Nothing));
}

#[test]
fn walls_are_joined_by_a_piece_of_their_own_and_never_run_into_each_other() {
    let (thick, high) = (0.5, 2.0);
    let made = |line: &[[f64; 2]], closed, corners| {
        Block::walls(line, closed, [thick, high], corners).unwrap()
    };
    let bend = [[0.0, 0.0], [0.0, 4.0], [3.0, 4.0]];
    // Two walls a half shorter each, and a square between them.
    let square = made(&bend, false, Corners::Square);
    is_sound(&square);
    let walls = (4.0 - 0.25 + 3.0 - 0.25) * thick;
    holds(&square, (walls + thick * thick) * high);
    let of_corners = square.faces.iter().filter(|face| face.wears == 1);
    assert_eq!(of_corners.count(), 4, "its top, its foot and two sides");
    let quarter = made(&bend, false, Corners::Round);
    is_sound(&quarter);
    let round = std::f64::consts::PI * 0.25 * thick * thick;
    let much = quarter.holds();
    assert!((much - (walls + round) * high).abs() < 2.0e-3, "{much}");

    // At an angle: an angled piece, or one that comes to a point. Either way round.
    for turn in [30.0_f64, 45.0, 60.0, 120.0, -30.0, -45.0, -90.0, -135.0] {
        let (sin, cos) = turn.to_radians().sin_cos();
        let line = [[1.0, 1.0], [1.0, 5.0], [1.0 + 4.0 * sin, 5.0 + 4.0 * cos]];
        let takes = 0.5 * thick * (0.5 * turn.abs()).to_radians().tan();
        let walls = 2.0 * (4.0 - takes) * thick;
        let between = 0.5 * thick * thick * turn.abs().to_radians().sin();
        for corners in [Corners::Square, Corners::Pointed, Corners::Round] {
            let block = made(&line, false, corners);
            is_sound(&block);
            let much = block.holds() / high - walls;
            match corners {
                Corners::Square if turn.abs() != 90.0 => {
                    assert!((much - between).abs() < 1.0e-6, "{turn}: {much}");
                }
                _ => assert!(much > between, "{turn} {corners:?}: {much}"),
            }
        }
    }

    // All the way round, and straight on.
    let round = [[0.0, 0.0], [6.0, 0.0], [6.0, 2.0], [6.0, 5.0], [0.0, 5.0]];
    for corners in [Corners::Square, Corners::Pointed] {
        let ring = made(&round, true, corners);
        is_sound(&ring);
        holds(&ring, (6.5 * 5.5 - 5.5 * 4.5) * high);
    }
    let mut back = round;
    back.reverse();
    holds(
        &made(&back, true, Corners::Square),
        (6.5 * 5.5 - 5.5 * 4.5) * high,
    );

    let not = |line: &[[f64; 2]], closed| Block::walls(line, closed, [0.5, 2.0], Corners::Square);
    assert_eq!(not(&[[0.0, 0.0]], false), Err(Trouble::Nothing));
    let short = [[0.0, 0.0], [0.0, 3.0], [0.4, 3.0], [0.4, 0.0]];
    assert_eq!(not(&short, false), Err(Trouble::Short));
    let across = [[0.0, 0.0], [0.0, 4.0], [3.0, 4.0], [3.0, 2.0], [-3.0, 2.0]];
    assert_eq!(not(&across, false), Err(Trouble::Crosses));
}

#[test]
fn a_round_corner_is_lit_and_its_picture_lies_as_one_with_the_wall() {
    for x in [3.0, -3.0] {
        let line = [[0.0, 0.0], [0.0, 4.0], [x, 4.0]];
        let block = Block::walls(&line, false, [0.5, 2.0], Corners::Round).unwrap();
        let lighting = block.lighting();
        let bent: Vec<usize> = (0..block.faces.len())
            .filter(|n| block.faces[*n].bends)
            .collect();
        assert_eq!(bent.len(), 12);
        let mut goes_on = 0;
        for a in &bent {
            for b in 0..block.faces.len() {
                if b == *a || block.out(b)[1].abs() > 0.5 {
                    continue;
                }
                let shared = block.faces[*a].corners();
                for corner in shared.filter(|n| block.faces[b].corners().any(|o| o == *n)) {
                    let [one, other] = [*a, b].map(|n| block.lit(&lighting, n, corner));
                    assert!(dot(one, other) > 0.9999, "{one:?} {other:?}");
                    let at = block.corners[corner as usize];
                    let [one, other] = [*a, b].map(|n| block.lies(n, at));
                    goes_on += usize::from((one[0] - other[0]).abs() < 1.0e-4);
                }
            }
        }
        assert_eq!(goes_on, 11 * 4 + 2 + 2, "{x}");
    }
}

#[test]
fn a_shape_cut_right_through_is_two_apart_and_a_door_leaves_it_one() {
    let wall = Block::a_box([6.0, 3.0, 0.2]);
    let through = moved(Block::a_box([1.0, 9.0, 1.0]), [1.0, -1.0, 0.0]);
    let two = wall.cut(&through).unwrap().pieces_apart();
    assert_eq!(two.len(), 2);
    let mut much: Vec<f64> = two.iter().map(Block::holds).collect();
    much.sort_by(f64::total_cmp);
    assert!(
        (much[0] - 0.9).abs() < 1.0e-3 && (much[1] - 2.1).abs() < 1.0e-3,
        "{much:?}"
    );
    two.iter().for_each(is_sound);
    let door = moved(Block::a_box([1.0, 2.0, 1.0]), [1.0, 0.0, 0.0]);
    let whole = wall.cut(&door).unwrap();
    assert_eq!(whole.pieces_apart().len(), 1);
    assert!((whole.pieces_apart()[0].holds() - whole.holds()).abs() < 1.0e-6);
}
