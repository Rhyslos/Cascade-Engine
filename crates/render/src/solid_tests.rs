use super::*;
use crate::eye::cross;
use crate::finish::Finish;
use crate::tests::{gpu, read};

/// A box one unit each way, standing on its place, in one colour.
pub(crate) fn box_mesh(colour: [u8; 4]) -> Mesh {
    let mut mesh = Mesh::default();
    for axis in 0..3 {
        for sign in [-1.0_f32, 1.0] {
            let mut out = [0.0; 3];
            out[axis] = sign;
            let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
            a[(axis + 1) % 3] = 0.5;
            b[(axis + 2) % 3] = 0.5 * sign;
            let first = mesh.corners.len() as u32;
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut at = along(along(out.map(|n| n * 0.5), a, i), b, j);
                at[1] += 0.5;
                mesh.corners.push(Corner {
                    at,
                    out,
                    colour,
                    on: [(i + 1.0) / 2.0, (j + 1.0) / 2.0],
                });
            }
            mesh.triangles.push([first, first + 1, first + 2]);
            mesh.triangles.push([first, first + 2, first + 3]);
        }
    }
    mesh
}

fn stands(at: V3, size: V3) -> Stands {
    let [x, y, z] = size;
    Stands {
        ways: [[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]],
        at,
    }
}

fn solid(mesh: MeshId, at: V3, size: V3) -> Solid {
    Solid {
        mesh,
        wears: None,
        stands: stands(at, size),
        tint: [1.0; 3],
        hooks: None,
        shades: true,
        picked: false,
        stays_out: false,
    }
}

fn scene(eye: Eye) -> Scene {
    Scene {
        eye,
        day: Day {
            fog: None,
            ..Day::default()
        },
        behind: None,
        grid: None,
        outline: ([0.36, 0.61, 1.0], 2.0),
        plain: false,
        dry: [None; MOST_DRY],
        time: 0.0,
        under: None,
    }
}

const SIZE: [u32; 2] = [160, 120];

fn pixel(pixels: &[u8], [x, y]: [f32; 2]) -> [i32; 3] {
    let n = (y as usize * SIZE[0] as usize + x as usize) * 4;
    [0, 1, 2].map(|c| i32::from(pixels[n + c]))
}

#[test]
fn a_box_turns_its_sides_outwards() {
    for [a, b, c] in box_mesh([255; 4]).triangles {
        let mesh = box_mesh([255; 4]);
        let [a, b, c] = [a, b, c].map(|n| mesh.corners[n as usize]);
        let out = cross(along(b.at, a.at, -1.0), along(c.at, a.at, -1.0));
        assert!(dot(out, a.out) > 0.9, "{:?} for {:?}", out, a.out);
    }
}

#[test]
fn a_point_seen_is_found_again_under_its_pixel() {
    for width in [Width::Angle(48.0), Width::Flat(12.0)] {
        for (right, up) in [(0.0, 0.0), (35.0, -20.0), (190.0, 60.0), (0.0, -90.0)] {
            let eye = Eye::looking([1.0, 2.0, -3.0], right, up, width);
            let point = along(
                along(along(eye.at, eye.ways[2], 7.0), eye.ways[0], 1.5),
                eye.ways[1],
                -1.0,
            );
            let (at, ahead) = eye.to_pixel(point, SIZE).unwrap();
            assert!((ahead - 7.0).abs() < 1.0e-3);
            let (from, way) = eye.line(at, SIZE);
            let along_it = dot(along(point, from, -1.0), way);
            let nearest = along(from, way, along_it);
            let off = along(point, nearest, -1.0);
            assert!(
                dot(off, off).sqrt() < 2.0e-3,
                "{width:?} {right} {up}: {off:?}"
            );
            // As the graphics card has it.
            let c = eye.to_clip(SIZE);
            let put =
                |r: usize| c[0][r] * point[0] + c[1][r] * point[1] + c[2][r] * point[2] + c[3][r];
            let [x, y] = [
                (put(0) / put(3) + 1.0) * 80.0,
                (1.0 - put(1) / put(3)) * 60.0,
            ];
            assert!((x - at[0]).abs() < 0.05 && (y - at[1]).abs() < 0.05);
            assert!((0.0..=1.0).contains(&(put(2) / put(3))));
        }
    }
    let eye = Eye::looking([0.0; 3], 0.0, 0.0, Width::Angle(48.0));
    assert!(eye.to_pixel([0.0, 0.0, -2.0], SIZE).is_none(), "behind it");
}

#[test]
fn a_box_is_drawn_where_its_seen_and_throws_its_shadow_away_from_the_sun() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    for without_a_card in [false, true] {
        let mut solids = Solids::new(&device, &queue, without_a_card);
        let red = solids
            .add_mesh(&device, &queue, &box_mesh([230, 40, 40, 255]))
            .unwrap();
        let grey = solids
            .add_mesh(&device, &queue, &box_mesh([200, 200, 200, 255]))
            .unwrap();
        let target = Target::new(&device, SIZE);
        // Seen from above and before, the sun to the left.
        let eye = Eye::looking([0.0, 7.0, -8.0], 0.0, -40.0, Width::Angle(48.0));
        let mut scene = scene(eye);
        scene.day.to_sun = [-0.7, 0.7, 0.0];
        let floor = solid(grey, [0.0, -1.0, 0.0], [30.0, 1.0, 30.0]);
        let crate_ = solid(red, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        solids.draw(&device, &queue, &target, &scene, &[crate_, floor], &[]);
        let pixels = read(&device, &queue, &target);
        let at = |p: V3| pixel(&pixels, eye.to_pixel(p, SIZE).unwrap().0);
        let [r, g, _] = at([0.0, 1.0, 0.0]);
        assert!(r > 150 && g < 120, "its top is red and lit: {r} {g}");
        let (left, right) = (at([-1.2, 0.0, 0.0]), at([1.0, 0.0, 0.0]));
        assert!(
            left[0] > right[0] + 60,
            "lit {left:?}, in its shadow {right:?}"
        );
        let beyond = at([2.2, 0.0, 0.0]);
        assert!(
            (beyond[0] - left[0]).abs() < 12,
            "past it: {beyond:?} {left:?}"
        );
        // Something that throws none.
        let bright = Solid {
            hooks: None,
            shades: false,
            ..crate_
        };
        solids.draw(&device, &queue, &target, &scene, &[bright, floor], &[]);
        let pixels = read(&device, &queue, &target);
        let under = pixel(&pixels, eye.to_pixel([1.0, 0.0, 0.0], SIZE).unwrap().0);
        assert!((under[0] - left[0]).abs() < 12, "{under:?}");
    }
}

#[test]
fn whats_nearer_is_in_front_whatever_the_order() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, false);
    let red = solids
        .add_mesh(&device, &queue, &box_mesh([230, 30, 30, 255]))
        .unwrap();
    let blue = solids
        .add_mesh(&device, &queue, &box_mesh([30, 30, 230, 255]))
        .unwrap();
    let target = Target::new(&device, SIZE);
    for width in [Width::Angle(40.0), Width::Flat(4.0)] {
        let eye = Eye::looking([0.0, 0.5, -6.0], 0.0, 0.0, width);
        let near = solid(red, [0.0; 3], [1.0; 3]);
        let far = solid(blue, [0.0, 0.0, 3.0], [1.0; 3]);
        for list in [[near, far], [far, near]] {
            solids.draw(&device, &queue, &target, &scene(eye), &list, &[]);
            let [r, _, b] = pixel(&read(&device, &queue, &target), [80.0, 60.0]);
            assert!(r > b + 40, "{width:?}: {r} {b}");
        }
    }
    // Nothing to draw is only sky; one taken away isn't drawn.
    solids.forget(red);
    let eye = Eye::looking([0.0, 0.5, -6.0], 0.0, 0.0, Width::Angle(40.0));
    solids.draw(
        &device,
        &queue,
        &target,
        &scene(eye),
        &[solid(red, [0.0; 3], [1.0; 3])],
        &[],
    );
    let [r, g, b] = pixel(&read(&device, &queue, &target), [80.0, 60.0]);
    assert!(b >= r && g > 100);
}

#[test]
fn whats_picked_has_a_line_round_it_and_the_grid_lies_on_the_floor() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, false);
    let grey = solids
        .add_mesh(&device, &queue, &box_mesh([90, 90, 90, 255]))
        .unwrap();
    let target = Target::new(&device, SIZE);
    let eye = Eye::looking([0.0, 0.5, -6.0], 0.0, 0.0, Width::Flat(3.0));
    let mut picked = solid(grey, [0.0; 3], [1.0; 3]);
    picked.picked = true;
    solids.draw(&device, &queue, &target, &scene(eye), &[picked], &[]);
    let pixels = read(&device, &queue, &target);
    // Forty pixels a unit: its right edge is at 100.
    let [r, _, b] = pixel(&pixels, [100.0, 60.0]);
    assert!(b > 200 && r < 140, "the line: {r} {b}");
    let inside = pixel(&pixels, [97.0, 60.0]);
    assert!((inside[0] - inside[2]).abs() < 60, "not inside: {inside:?}");

    let floor = solid(grey, [0.0, -1.0, 0.0], [30.0, 1.0, 30.0]);
    let eye = Eye::looking([0.0, 5.0, 0.0], 0.0, -90.0, Width::Flat(6.0));
    let mut seen = scene(eye);
    seen.grid = Some(Grid {
        height: 0.02,
        cell: 1.0,
        axes: [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    });
    solids.draw(&device, &queue, &target, &seen, &[floor], &[]);
    let pixels = read(&device, &queue, &target);
    // Twenty pixels a unit: the line forward through the middle in its own
    // colour, one a unit beside it, and none between.
    let [middle, line, beside] = [80.0, 100.0, 90.0].map(|x| pixel(&pixels, [x, 50.0]));
    assert!(middle[2] > middle[0] + 40, "{middle:?}");
    assert!(line[0] > beside[0] + 3, "{line:?} {beside:?}");
}

#[test]
fn skins_show_their_pictures_and_holes_and_what_is_behind_them() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, false);
    // Left half green and solid, right half nothing at all.
    let pixels: Vec<u8> = (0..16)
        .flat_map(|n| {
            if n % 4 < 2 {
                [20, 220, 20, 255]
            } else {
                [0; 4]
            }
        })
        .collect();
    let picture = Picture {
        size: [4, 4],
        pixels: &pixels,
        is_sharp: true,
        repeats: [false; 2],
        smaller: &[],
    };
    let wears = |solids: &mut Solids, skin: &Skin<'_>| {
        let skin = solids.add_skin(&device, &queue, skin);
        let mesh = Mesh {
            skin: Some(skin),
            ..box_mesh([255; 4])
        };
        (solids.add_mesh(&device, &queue, &mesh).unwrap(), skin)
    };
    let (leaf, leaf_skin) = wears(
        &mut solids,
        &Skin {
            picture: Some(picture),
            cut: Some(0.5),
            ..Skin::default()
        },
    );
    let (glass, _) = wears(
        &mut solids,
        &Skin {
            colour: [0.1, 0.1, 1.0, 0.5],
            is_clear: true,
            ..Skin::default()
        },
    );
    let (lamp, _) = wears(
        &mut solids,
        &Skin {
            colour: [0.0, 0.0, 0.0, 1.0],
            glow: [1.0, 0.2, 0.0],
            ..Skin::default()
        },
    );
    let red = solids
        .add_mesh(&device, &queue, &box_mesh([230, 30, 30, 255]))
        .unwrap();
    let target = Target::new(&device, SIZE);
    let eye = Eye::looking([0.0, 0.5, -6.0], 0.0, 0.0, Width::Flat(3.0));
    let far = solid(red, [0.0, -1.0, 3.0], [3.0, 3.0, 1.0]);
    let look = |solids: &mut Solids, mesh| {
        let near = solid(mesh, [0.0; 3], [1.0; 3]);
        solids.draw(&device, &queue, &target, &scene(eye), &[near, far], &[]);
        let pixels = read(&device, &queue, &target);
        // Forty pixels a unit: well inside either half.
        [70.0, 90.0].map(|x| pixel(&pixels, [x, 60.0]))
    };
    let halves = look(&mut solids, leaf);
    let is_green = |[r, g, _]: [i32; 3]| g > r + 60;
    let is_red = |[r, g, _]: [i32; 3]| r > g + 60;
    assert!(
        halves.iter().any(|h| is_green(*h)) && halves.iter().any(|h| is_red(*h)),
        "one half is the picture and the other what's behind: {halves:?}"
    );
    let [through, _] = look(&mut solids, glass);
    assert!(
        through[0] > 60 && through[2] > 60,
        "red through blue: {through:?}"
    );
    // But not in a dry room, for what stays out of those.
    let near = Solid {
        stays_out: true,
        ..solid(glass, [0.0; 3], [1.0; 3])
    };
    let mut in_room = scene(eye);
    in_room.dry[0] = Some(Stands {
        ways: [[0.4, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 3.0]],
        at: [-0.4, 0.0, 0.0],
    });
    solids.draw(&device, &queue, &target, &in_room, &[near, far], &[]);
    let pixels = read(&device, &queue, &target);
    let [dry, wet] = [70.0, 90.0].map(|x| pixel(&pixels, [x, 60.0]));
    assert!(dry[2] < 60 && wet[2] > 60, "{dry:?} {wet:?}");
    let [glows, _] = look(&mut solids, lamp);
    assert!(glows[0] > 150 && glows[2] < 90, "{glows:?}");
    // With its skin gone it's plain.
    solids.forget_skin(leaf_skin);
    let [a, b] = look(&mut solids, leaf);
    assert!(
        (a[0] - a[1]).abs() < 40 && (a[0] - b[0]).abs() < 10,
        "{a:?} {b:?}"
    );
}

/// The colour in the middle of a box's top, seen from above turned `right`, in
/// `skin` and the light of `day`.
fn top_of(skin: &Skin<'_>, day: Day, right: f32) -> Option<[i32; 3]> {
    let (device, queue) = gpu()?;
    let mut solids = Solids::new(&device, &queue, true);
    let mesh = Mesh {
        skin: Some(solids.add_skin(&device, &queue, skin)),
        ..box_mesh([255; 4])
    };
    let mesh = solids.add_mesh(&device, &queue, &mesh)?;
    let target = Target::new(&device, SIZE);
    let eye = Eye::looking([0.0, 6.0, 0.0], right, -90.0, Width::Flat(3.0));
    let seen = Scene {
        day: Day { fog: None, ..day },
        ..scene(eye)
    };
    let all = [solid(mesh, [0.0; 3], [1.0; 3])];
    solids.draw(&device, &queue, &target, &seen, &all, &[]);
    Some(pixel(&read(&device, &queue, &target), [80.0, 60.0]))
}

#[test]
fn polished_metal_mirrors_whats_over_it_and_dull_metal_all_the_sky() {
    let day = Day {
        sun_bright: 0.0,
        top: [0.1, 0.2, 1.0],
        foot: [1.0, 0.2, 0.1],
        ground: [0.0; 3],
        ..Day::default()
    };
    let metal = |rough: f32| Skin {
        rough,
        metal: 1.0,
        ..Skin::default()
    };
    let (Some(clear), Some(dull)) = (
        top_of(&metal(0.05), day, 0.0),
        top_of(&metal(1.0), day, 0.0),
    ) else {
        return;
    };
    let bluer = |[r, _, b]: [i32; 3]| b - r;
    assert!(
        bluer(clear) > 60 && bluer(clear) > bluer(dull) + 30,
        "{clear:?} {dull:?}"
    );
}

#[test]
fn a_bump_is_lit_from_the_side_it_leans_to_however_its_looked_at() {
    // On a box's top the picture goes forward across it, and right down it.
    let lit = |lean: [u8; 2], to_sun: V3, right: f32| {
        let pixels = [lean[0], lean[1], 220, 255];
        let bumps = Picture {
            size: [1, 1],
            pixels: &pixels,
            is_sharp: false,
            repeats: [true; 2],
            smaller: &[],
        };
        let skin = Skin {
            colour: [0.6, 0.6, 0.6, 1.0],
            bump_picture: Some(bumps),
            ..Skin::default()
        };
        let day = Day {
            to_sun,
            ..Day::default()
        };
        top_of(&skin, day, right).map(|[r, g, b]| r + g + b)
    };
    let (right, forward) = ([0.8, 0.6, 0.0], [0.0, 0.6, 0.8]);
    for turned in [0.0, 90.0, 200.0] {
        for (to, from, sun) in [
            ([128, 40], [128, 216], right),
            ([216, 128], [40, 128], forward),
        ] {
            let (Some(to), Some(from)) = (lit(to, sun, turned), lit(from, sun, turned)) else {
                return;
            };
            assert!(to > from + 60, "turned {turned}: {to} {from}");
        }
    }
}

#[test]
fn a_picture_laid_in_units_keeps_its_size_and_isnt_mirrored_on_any_side() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    // Red on the left, blue on the right; dark along its foot.
    let mut pixels = Vec::new();
    for y in 0..16 {
        for x in 0..16 {
            let dark = if y >= 12 { 40 } else { 250 };
            pixels.extend(if x < 8 {
                [dark, 0, 0, 255]
            } else {
                [0, 0, dark, 255]
            });
        }
    }
    let picture = Picture {
        size: [16, 16],
        pixels: &pixels,
        is_sharp: true,
        repeats: [true; 2],
        smaller: &[],
    };
    let skin = Skin {
        picture: Some(picture),
        laid: Some(2.0),
        rough: 1.0,
        ..Skin::default()
    };
    let mesh = Mesh {
        skin: Some(solids.add_skin(&device, &queue, &skin)),
        ..box_mesh([255; 4])
    };
    let mesh = solids.add_mesh(&device, &queue, &mesh).unwrap();
    let target = Target::new(&device, SIZE);
    for right in [0.0, 90.0, 180.0, 270.0] {
        let (s, c) = f32::to_radians(right).sin_cos();
        let eye = Eye::looking([-20.0 * s, 1.0, -20.0 * c], right, 0.0, Width::Flat(6.0));
        let day = Day {
            to_sun: [-s, 0.5, -c],
            fog: None,
            ..Day::default()
        };
        let seen = Scene { day, ..scene(eye) };
        // Four units each way: two pictures across it, from its middle.
        let all = [solid(mesh, [0.0, -1.0, 0.0], [4.0, 4.0, 4.0])];
        solids.draw(&device, &queue, &target, &seen, &all, &[]);
        let pixels = read(&device, &queue, &target);
        // Twenty pixels a unit; the middle of each half in turn.
        let across = [50.0, 70.0, 90.0, 110.0].map(|x| pixel(&pixels, [x, 50.0]));
        let is_red = across.map(|[r, _, b]| r > b);
        assert_eq!(is_red, [true, false, true, false], "{right}: {across:?}");
        let [high, foot] = [77.0, 95.0].map(|y| pixel(&pixels, [50.0, y])[0]);
        assert!(high > foot + 60, "{right}: upright, {high} {foot}");
    }
    // Where it's turned as much every way, it's shared between all three.
    let share = 1.0 / 3.0_f32.sqrt();
    let mut mesh = box_mesh([255; 4]);
    for corner in &mut mesh.corners {
        corner.out = [-share, share, -share];
    }
    mesh.skin = Some(solids.add_skin(&device, &queue, &skin));
    let mesh = solids.add_mesh(&device, &queue, &mesh).unwrap();
    let seen = scene(Eye::looking([0.0, 1.0, -20.0], 0.0, 0.0, Width::Flat(6.0)));
    let all = [solid(mesh, [0.0, -1.0, 0.0], [4.0, 4.0, 4.0])];
    solids.draw(&device, &queue, &target, &seen, &all, &[]);
    let there = pixel(&read(&device, &queue, &target), [50.0, 60.0]);
    assert!(there.iter().sum::<i32>() > 30, "{there:?}");
}

#[test]
fn a_picture_made_smaller_keeps_its_colour_past_see_through_edges() {
    let pixels = [[200, 100, 0, 255], [0; 4], [200, 100, 0, 255], [0; 4]].concat();
    let made = smaller(&pixels, [2, 2]);
    assert_eq!(made.len(), 4);
    assert!(
        made[0] > 190 && made[1] > 90 && (120..135).contains(&made[3]),
        "{made:?}"
    );
    assert_eq!(smaller(&[9; 12], [3, 1]), [9; 4]);
}

/// `smaller`, a dot at a time.
fn smaller_plainly(pixels: &[u8], [w, h]: [usize; 2]) -> Vec<u8> {
    let mut made = Vec::new();
    for y in 0..(h / 2).max(1) {
        for x in 0..(w / 2).max(1) {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                let at = (2 * y + dy).min(h - 1) * w + (2 * x + dx).min(w - 1);
                [0, 1, 2, 3].map(|n| u32::from(pixels[4 * at + n]))
            });
            let solid: u32 = four.iter().map(|dot| dot[3]).sum();
            for n in 0..3 {
                let sum: u32 = four.iter().map(|dot| dot[n] * (dot[3] + 1)).sum();
                made.push((sum / (solid + 4)) as u8);
            }
            made.push((solid / 4) as u8);
        }
    }
    made
}

/// So many dots of any colour, some see-through.
fn dots(count: usize) -> Vec<u8> {
    let mut at = 7u32;
    let dots = (0..count).flat_map(|n| {
        at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [r, g, b, a] = at.to_be_bytes();
        [r, g, b, if n % 7 < 5 { 255 } else { a }]
    });
    dots.collect()
}

#[test]
fn a_picture_of_any_size_is_made_smaller_dot_for_dot() {
    for size in [[1, 1], [1, 6], [7, 1], [2, 2], [5, 9], [16, 8], [33, 12]] {
        let pixels = dots(size[0] * size[1]);
        let made = smaller(&pixels, size.map(|n| n as u32));
        assert_eq!(made, smaller_plainly(&pixels, size), "{size:?}");
    }
}

#[test]
fn every_smaller_copy_is_half_the_last_down_to_one_dot() {
    let made = smaller_copies(&dots(5 * 2), [5, 2]);
    assert_eq!(made.iter().map(Vec::len).collect::<Vec<_>>(), [8, 4]);
    assert_eq!(made[1], smaller(&made[0], [2, 1]));
    assert!(smaller_copies(&[255; 4], [1, 1]).is_empty());
    assert!(smaller_copies(&[255; 4], [2, 2]).is_empty(), "too few dots");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_big_picture_made_smaller() {
    let pixels = vec![200; 4 * 2048 * 2048];
    for (what, make) in [
        (
            "at once",
            &(|| smaller(&pixels, [2048; 2])) as &dyn Fn() -> Vec<u8>,
        ),
        ("a dot at a time", &|| smaller_plainly(&pixels, [2048; 2])),
    ] {
        let start = std::time::Instant::now();
        assert_eq!(make().len(), 1024 * 1024 * 4);
        let ms = start.elapsed().as_secs_f64() * 1.0e3;
        println!("scale | a picture of 2048 dots made smaller, {what} | {ms:.1} ms");
    }
}

#[test]
fn what_hangs_on_hooks_goes_where_they_go_with_its_shadow_and_its_line() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    // A box, all of it on its second hook.
    let mut mesh = box_mesh([255, 0, 0, 255]);
    let hold = Hold {
        hooks: [1, 0, 0, 0],
        shares: [255, 0, 0, 0],
    };
    mesh.holds = vec![hold; mesh.corners.len()];
    let bends = solids.add_mesh(&device, &queue, &mesh).unwrap();
    mesh.holds.pop();
    assert!(
        solids.add_mesh(&device, &queue, &mesh).is_none(),
        "one too few"
    );
    let target = Target::new(&device, SIZE);
    // Far out of sight, and two bodies' hooks bring it back: one to the left,
    // one as wide as two to the right.
    let away = |x: f32, wide: f32| {
        [
            [wide, 0.0, 0.0, 100.0 + x],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ]
    };
    let nothing = [[0.0; 4]; 3];
    let mut hooks = vec![nothing; 300];
    (hooks[7 + 1], hooks[290 + 1]) = (away(-1.5, 1.0), away(1.5, 2.0));
    let at = |hooks: u32, picked: bool| Solid {
        hooks: Some(hooks),
        picked,
        ..solid(bends, [-100.0, 0.0, 0.0], [1.0; 3])
    };
    let eye = Eye::looking([0.0, 0.0, -20.0], 0.0, 0.0, Width::Flat(8.0));
    let seen = Scene {
        outline: ([0.0, 1.0, 0.0], 2.0),
        ..scene(eye)
    };
    let all = [at(7, false), at(290, true)];
    solids.draw(&device, &queue, &target, &seen, &all, &hooks);
    let pixels = read(&device, &queue, &target);
    let per = SIZE[1] as f32 / 8.0;
    let middle = [SIZE[0] as f32 / 2.0, SIZE[1] as f32 / 2.0];
    let there = |x: f32, y: f32| pixel(&pixels, [middle[0] + x * per, middle[1] - y * per]);
    let is_red = |[r, g, b]: [i32; 3]| r > 100 && g < 80 && b < 80;
    assert!(is_red(there(-1.5, 0.5)) && is_red(there(1.5, 0.5)));
    assert!(is_red(there(2.3, 0.5)), "it's twice as wide");
    assert!(!is_red(there(-2.3, 0.5)) && !is_red(there(0.0, 0.5)));
    let [r, g, _] = pixel(
        &pixels,
        [middle[0] + 2.5 * per + 1.0, middle[1] - 0.5 * per],
    );
    assert!(g > 150 && r < 120, "the line round it: {r} {g}");
}

/// How long a crowd of figures takes, each with a skeleton of its own.
#[test]
#[ignore = "takes a while"]
fn scale_a_crowd_that_bends() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    let mut mesh = box_mesh([200, 180, 160, 255]);
    let hold = |n: usize| Hold {
        hooks: [n as u16 % 60, 0, 0, 0],
        shares: [255, 0, 0, 0],
    };
    mesh.holds = (0..mesh.corners.len()).map(hold).collect();
    let bends = solids.add_mesh(&device, &queue, &mesh).unwrap();
    let target = Target::new(&device, SIZE);
    let straight = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let hooks = vec![straight; 1_000 * 60];
    let all: Vec<Solid> = (0..1_000)
        .map(|n| Solid {
            hooks: Some(60 * n),
            ..solid(bends, [n as f32 % 32.0, 0.0, n as f32 / 32.0], [0.4; 3])
        })
        .collect();
    let seen = scene(Eye::looking(
        [16.0, 10.0, -10.0],
        0.0,
        -30.0,
        Width::Angle(60.0),
    ));
    for _ in 0..3 {
        solids.draw(&device, &queue, &target, &seen, &all, &hooks);
        println!(
            "1,000 with 60 hooks each, ready in {:.2} ms",
            solids.ready_ms()
        );
    }
}

#[test]
fn a_shape_thats_broken_isnt_taken() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    assert!(solids.add_mesh(&device, &queue, &Mesh::default()).is_none());
    let mut lost = box_mesh([255; 4]);
    lost.triangles.push([0, 1, 99]);
    assert!(solids.add_mesh(&device, &queue, &lost).is_none());
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_5000_boxes_in_3d() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, false);
    let mesh = solids
        .add_mesh(&device, &queue, &box_mesh([200; 4]))
        .unwrap();
    let target = Target::new(&device, [1280, 720]);
    let all: Vec<Solid> = (0..5_000)
        .map(|n| {
            solid(
                mesh,
                [(n % 71) as f32 * 1.4 - 50.0, 0.0, (n / 71) as f32 * 1.4],
                [1.0; 3],
            )
        })
        .collect();
    let eye = Eye::looking([0.0, 12.0, -20.0], 0.0, -20.0, Width::Angle(48.0));
    let mut took = Vec::new();
    for _ in 0..11 {
        solids.draw(&device, &queue, &target, &scene(eye), &all, &[]);
        took.push(solids.ready_ms());
    }
    took.sort_by(f64::total_cmp);
    println!(
        "scale | 5,000 boxes in 3D, a frame before the graphics card | {:.3} ms (budget 2 ms)",
        took[5]
    );
    assert!(took[5] < 2.0);
}

/// A lamp at `at`, called `name`, that throws shadows if it `shades`.
fn lamp(name: u64, at: V3, shades: bool) -> Lamp {
    Lamp {
        name,
        at,
        colour: [1.0, 0.9, 0.7],
        bright: 10.0,
        reach: 9.0,
        cone: None,
        shades,
    }
}

#[test]
fn a_shape_in_anothers_place_on_the_card_throws_its_own_shadow_from_a_lamp() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    let target = Target::new(&device, SIZE);
    let add = |solids: &mut Solids, wide: f32| {
        let mut mesh = box_mesh([200, 200, 200, 255]);
        mesh.corners.iter_mut().for_each(|c| c.at[0] *= wide);
        solids.add_mesh(&device, &queue, &mesh).unwrap()
    };
    let floor = add(&mut solids, 1.0);
    let post = add(&mut solids, 0.2);
    let eye = Eye::looking([0.0, 9.0, -8.0], 0.0, -45.0, Width::Angle(60.0));
    let scene = Scene {
        day: Day {
            sun_bright: 0.0,
            ..scene(eye).day
        },
        ..scene(eye)
    };
    let drawn = |solids: &mut Solids, post: MeshId| {
        solids.light(vec![lamp(1, [0.0, 2.5, -2.0], true)]);
        let all = [
            solid(floor, [0.0, -1.0, 0.0], [20.0, 1.0, 20.0]),
            solid(post, [0.0; 3], [1.0; 3]),
        ];
        solids.draw(&device, &queue, &target, &scene, &all, &[]);
        let pixels = read(&device, &queue, &target);
        let ([x, y], _) = eye.to_pixel([0.6, 0.0, 1.85], SIZE).unwrap();
        pixel(&pixels, [x, y])[0]
    };
    let beside = drawn(&mut solids, post);
    solids.forget(post);
    let wide = add(&mut solids, 2.0);
    assert_eq!(wide, post, "in the same place");
    let behind = drawn(&mut solids, wide);
    assert!(behind + 10 < beside, "{behind} {beside}");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_lamps_in_a_level_of_20000() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    let shapes: Vec<MeshId> = (0..4u8)
        .map(|n| {
            let mesh = box_mesh([100 + 30 * n, 200, 200, 255]);
            solids.add_mesh(&device, &queue, &mesh).unwrap()
        })
        .collect();
    let target = Target::new(&device, SIZE);
    let mut all: Vec<Solid> = (0..20_000)
        .map(|n| {
            let at = [(n % 142) as f32 * 2.0 - 142.0, 0.0, (n / 142) as f32 * 2.0];
            solid(shapes[n % 4], at, [1.0; 3])
        })
        .collect();
    for (count, shading) in [(0, 0), (128, 0), (128, 10)] {
        let lamps: Vec<Lamp> = (0..count)
            .map(|n| {
                let at = [(n % 8) as f32 * 7.0 - 24.0, 2.0, (n / 8) as f32 * 7.0 + 4.0];
                lamp(n, at, n < shading)
            })
            .collect();
        for how in ["the eye turning", "one thing moving", "a crowd moving"] {
            let (mut times, mut again) = (Vec::new(), 0);
            for frame in 0..40 {
                let right = if how == "the eye turning" {
                    frame as f32 * 5.0
                } else {
                    0.0
                };
                let eye = Eye::looking([0.0, 4.0, 0.0], right, -20.0, Width::Angle(60.0));
                let crowd = match how {
                    "the eye turning" => 0,
                    "one thing moving" => 1,
                    _ => 200,
                };
                for one in &mut all[..crowd * 71].iter_mut().step_by(71) {
                    one.stands.at[1] = 0.01 * frame as f32;
                }
                solids.light(lamps.clone());
                solids.draw(&device, &queue, &target, &scene(eye), &all, &[]);
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                if frame > 0 {
                    times.push(solids.ready_ms());
                    again += solids.lamps_again();
                }
            }
            times.sort_by(f64::total_cmp);
            println!(
                "scale | {count} lamps, {shading} with shadows, {how} | {:.2} ms, {:.1} pictures drawn again",
                times[times.len() / 2],
                again as f64 / 39.0
            );
        }
    }
}

#[test]
fn what_may_show_is_all_thats_seen_or_throws_a_shadow_that_is() {
    let size = [160, 120];
    let eye = Eye::looking([0.0, 2.0, 0.0], 0.0, 0.0, Width::Angle(60.0));
    let scene = scene(eye);
    let lamps = [lamp(1, [0.0, 2.0, -300.0], true)];
    let shows = Shows::over(&scene, size, &lamps);
    assert!(shows.may_show([0.0, 1.0, 900.0], 1.0), "far ahead");
    assert!(shows.may_show([5.0, 1.0, -6.0], 1.0), "its shadow may be");
    assert!(shows.may_show([0.0, 1.0, -305.0], 1.0), "by a lamp");
    assert!(!shows.may_show([0.0, 1.0, -330.0], 1.0), "far behind");
    assert!(shows.may_show([0.0, 1.0, -330.0], 340.0), "but big");
    assert!(shows.may_show([0.0, 1.0, -330.0], f32::INFINITY));
}

#[test]
fn a_shape_changed_in_its_place_is_drawn_as_a_new_one_would_be() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let target = Target::new(&device, SIZE);
    let drawn = |solids: &mut Solids, mesh: MeshId| {
        let eye = Eye::looking([0.0, 3.0, -5.0], 0.0, -25.0, Width::Angle(60.0));
        let all = [solid(mesh, [0.0; 3], [1.0; 3])];
        solids.draw(&device, &queue, &target, &scene(eye), &all, &[]);
        read(&device, &queue, &target)
    };
    let first = box_mesh([200, 60, 60, 255]);
    let mut tall = box_mesh([60, 200, 60, 255]);
    tall.corners.iter_mut().for_each(|c| c.at[1] *= 2.0);
    // Fewer triangles, then more than there's room for.
    let mut open = tall.clone();
    open.triangles.truncate(9);
    let mut two = tall.clone();
    let more = first.corners.len() as u32;
    two.corners.extend(&first.corners);
    let again = first.triangles.iter().map(|t| t.map(|n| n + more));
    two.triangles.extend(again);
    let nothing = Mesh::default();
    let mut solids = Solids::new(&device, &queue, true);
    let mut mesh = solids.add_mesh(&device, &queue, &first).unwrap();
    for shape in [&tall, &open, &two, &first] {
        mesh = solids.change_mesh(&device, &queue, mesh, shape).unwrap();
        let mut anew = Solids::new(&device, &queue, true);
        let new = anew.add_mesh(&device, &queue, shape).unwrap();
        assert!(drawn(&mut solids, mesh) == drawn(&mut anew, new));
    }
    assert_eq!(solids.change_mesh(&device, &queue, mesh, &nothing), None);
}

#[test]
fn where_things_meet_its_darker_and_the_open_floor_is_as_it_was() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, false);
    let mesh = solids
        .add_mesh(&device, &queue, &box_mesh([140, 140, 140, 255]))
        .unwrap();
    let size = SIZE.map(|n| n * 3);
    let target = Target::new(&device, size);
    let all = [
        solid(mesh, [0.0, -1.0, 0.0], [60.0, 1.0, 60.0]),
        solid(mesh, [0.0; 3], [2.0, 2.0, 2.0]),
    ];
    for width in [Width::Angle(60.0), Width::Flat(8.0)] {
        let mut scene = scene(Eye::looking([0.0, 5.0, -7.0], 0.0, -30.0, width));
        scene.day.sun_bright = 0.0;
        let mut seen = |corners| {
            scene.day.corners = corners;
            solids.draw(&device, &queue, &target, &scene, &all, &[]);
            let pixels = read(&device, &queue, &target);
            [[0.0, 0.0, -1.15], [3.2, 0.0, -1.0]].map(|at| {
                let (on, _) = scene.eye.to_pixel(at, size).unwrap();
                i32::from(pixels[(on[1] as usize * size[0] as usize + on[0] as usize) * 4])
            })
        };
        let (without, with) = (seen(0.0), seen(1.0));
        assert!(
            with[0] < without[0] - 12,
            "at its foot: {without:?}, {with:?}"
        );
        assert!(
            with[1] > without[1] - 4,
            "well off it: {without:?}, {with:?}"
        );
    }
}

#[test]
fn the_sun_throws_shadows_near_and_far_and_keeps_them_till_something_moves() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    for without_a_card in [false, true] {
        let mut solids = Solids::new(&device, &queue, without_a_card);
        let mesh = solids
            .add_mesh(&device, &queue, &box_mesh([140, 140, 140, 255]))
            .unwrap();
        let target = Target::new(&device, SIZE);
        let far: &[f32] = if without_a_card {
            &[4.0, 20.0]
        } else {
            &[4.0, 20.0, 60.0, 150.0]
        };
        for ahead in far {
            let mut scene = scene(Eye::looking(
                [0.0, 0.8 * ahead, -0.6 * ahead],
                0.0,
                -53.13,
                Width::Angle(60.0),
            ));
            scene.day.to_sun = [-0.6, 0.8, 0.0];
            scene.day.corners = 0.0;
            // As big to the eye wherever it is.
            let big = ahead / 10.0;
            let mut all = [
                solid(mesh, [0.0, -1.0, 0.0], [900.0, 1.0, 900.0]),
                solid(mesh, [0.0; 3], [big; 3]),
            ];
            let mut draws = |all: &[Solid]| {
                solids.draw(&device, &queue, &target, &scene, all, &[]);
                let pixels = read(&device, &queue, &target);
                let there = [-1.0, 1.0].map(|side| {
                    let (on, _) = scene
                        .eye
                        .to_pixel([side * 0.8 * big, 0.0, 0.0], SIZE)
                        .unwrap();
                    pixel(&pixels, on)[1]
                });
                (there, solids.suns_again())
            };
            let ([lit, shaded], _) = draws(&all);
            assert!(
                shaded < lit - 25,
                "{ahead} off: lit {lit}, in its shadow {shaded}"
            );
            // Once more to find out what each is of, and then nothing's drawn again.
            draws(&all);
            assert_eq!(draws(&all).1, 0);
            all[1].stands.at[0] += 0.1;
            assert!(draws(&all).1 > 0);
        }
    }
}

/// A dim room, a white floor in it and a box that shines in its middle, finished as
/// `how` says: the picture's middle, a dot beside the box, the floor in a corner.
fn finished(
    solids: &mut Solids,
    card: (&wgpu::Device, &wgpu::Queue),
    how: Option<Finishing>,
    sun: f32,
) -> [[i32; 3]; 3] {
    let (device, queue) = card;
    let mesh = solids
        .add_mesh(device, queue, &box_mesh([150, 150, 150, 255]))
        .unwrap();
    let glows = Skin {
        glow: [6.0, 5.0, 3.0],
        ..Skin::default()
    };
    let skin = solids.add_skin(device, queue, &glows);
    let target = Target::new(device, SIZE);
    let mut lit = solid(mesh, [0.0; 3], [1.0, 1.0, 1.0]);
    lit.wears = Some(skin);
    let all = [solid(mesh, [0.0, -1.0, 0.0], [90.0, 1.0, 90.0]), lit];
    let mut scene = scene(Eye::looking(
        [0.0, 9.0, 0.0],
        0.0,
        -89.9,
        Width::Angle(60.0),
    ));
    scene.day.sun_bright = sun;
    scene.day.corners = 0.0;
    for part in [
        &mut scene.day.top,
        &mut scene.day.foot,
        &mut scene.day.ground,
    ] {
        *part = part.map(|c| c * sun.min(1.0));
    }
    solids.finish(how);
    solids.draw(device, queue, &target, &scene, &all, &[]);
    let pixels = read(device, queue, &target);
    [[80.0, 60.0], [94.0, 60.0], [4.0, 4.0]].map(|at| pixel(&pixels, at))
}

#[test]
fn a_finished_picture_glows_settles_and_is_graded_and_one_with_nothing_done_is_plain() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let card = (&device, &queue);
    let how = |how: Finish| {
        Some(Finishing {
            how,
            passed: None,
            plain_to: 0.0,
        })
    };
    for without_a_card in [false, true] {
        let mut solids = Solids::new(&device, &queue, without_a_card);
        let mut look =
            |finish: Option<Finishing>, sun: f32| finished(&mut solids, card, finish, sun);
        let plain = look(None, 0.6);
        let same = look(how(Finish::default()), 0.6);
        for (a, b) in plain.iter().flatten().zip(same.iter().flatten()) {
            assert!((a - b).abs() <= 1, "{plain:?} {same:?}");
        }
        let glows = look(
            how(Finish {
                glow: 1.0,
                ..Finish::default()
            }),
            0.1,
        );
        let dim = look(how(Finish::default()), 0.1);
        assert!(
            glows[1][0] > dim[1][0] + 10 && glows[1][0] > glows[1][2],
            "{dim:?} {glows:?}"
        );
        // Dark is let in more of, and what's bright less, but dark stays darker.
        let settles = Finish {
            settles: true,
            ..Finish::default()
        };
        let (night, day) = (look(how(settles), 0.1), look(how(settles), 3.0));
        let bright = look(None, 3.0);
        assert!(
            night[2][1] > dim[2][1] + 5 && day[2][1] < bright[2][1],
            "{night:?} {day:?}"
        );
        assert!(night[2][1] < day[2][1]);
        let warm = look(
            how(Finish {
                warmth: 1.0,
                edges: 1.0,
                ..Finish::default()
            }),
            0.6,
        );
        assert!(
            warm[1][0] - warm[1][2] > plain[1][0] - plain[1][2] + 5,
            "{warm:?}"
        );
        assert!(
            warm[2][1] < plain[2][1] - 10,
            "its edges are darker: {warm:?} {plain:?}"
        );
        // Left of the line it's as it was.
        let half = Some(Finishing {
            how: Finish {
                colourful: 0.0,
                warmth: 1.0,
                ..Finish::default()
            },
            passed: None,
            plain_to: 0.55,
        });
        let half = look(half, 0.6);
        assert!(
            (half[2][1] - plain[2][1]).abs() <= 1 && half[1][0] > plain[1][0],
            "{half:?}"
        );
    }
}

#[test]
fn the_brightness_settles_a_little_at_a_time() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut solids = Solids::new(&device, &queue, true);
    let mut look = |passed: Option<f32>, sun: f32| {
        let how = Finish {
            settles: true,
            ..Finish::default()
        };
        let how = Finishing {
            how,
            passed,
            plain_to: 0.0,
        };
        finished(&mut solids, (&device, &queue), Some(how), sun)[2][1]
    };
    look(None, 0.1);
    let first = look(Some(0.02), 3.0);
    let soon = look(Some(0.3), 3.0);
    let after = look(Some(20.0), 3.0);
    assert!(first > soon && soon > after, "{first} {soon} {after}");
    assert_eq!(after, look(None, 3.0));
}

#[test]
fn water_hides_what_lies_deep_foams_at_its_edge_and_is_all_round_an_eye_in_it() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    for without_a_card in [false, true] {
        let mut solids = Solids::new(&device, &queue, without_a_card);
        let mesh = solids
            .add_mesh(&device, &queue, &box_mesh([255; 4]))
            .unwrap();
        let target = Target::new(&device, SIZE);
        let mut look = |water: Water, under: bool| {
            let skin = Skin {
                colour: [0.1, 0.3, 0.5, 1.0],
                both_sides: true,
                water: Some(water),
                ..Skin::default()
            };
            let skin = solids.add_skin(&device, &queue, &skin);
            // Red lying deep on the left, and just under it on the right.
            let mut all = [
                solid(mesh, [-5.0, -9.0, 0.0], [10.0, 1.0, 40.0]),
                solid(mesh, [5.0, -1.1, 0.0], [10.0, 1.0, 40.0]),
                solid(mesh, [0.0, -10.0, 0.0], [40.0, 10.0, 40.0]),
            ];
            all[0].tint = [1.0, 0.0, 0.0];
            all[1].tint = [1.0, 0.0, 0.0];
            all[2].wears = Some(skin);
            all[2].shades = false;
            let high = if under { -0.5 } else { 9.0 };
            let mut scene = scene(Eye::looking(
                [-1.0, high, 0.0],
                0.0,
                -89.9,
                Width::Angle(60.0),
            ));
            scene.under = under.then_some(([0.1, 0.3, 0.5], water.clear));
            solids.draw(&device, &queue, &target, &scene, &all, &[]);
            let pixels = read(&device, &queue, &target);
            solids.forget_skin(skin);
            [[50.0, 60.0], [130.0, 60.0]].map(|at| pixel(&pixels, at))
        };
        let murky = Water {
            clear: 2.0,
            foam: 0.0,
            ripples: 0.0,
        };
        let clear = Water {
            clear: 60.0,
            ..murky
        };
        let [deep, seen] = [look(murky, true), look(clear, true)].map(|all| all[0]);
        assert!(
            deep[2] > deep[0] && seen[0] > seen[2],
            "in it: {deep:?} {seen:?}"
        );
        // How far off what's behind it is isn't worked out without a card.
        if !without_a_card {
            let [seen, _] = look(clear, false);
            let [deep, shallow] = look(murky, false);
            assert!(seen[0] > deep[0] + 20, "{seen:?} {deep:?}");
            assert!(shallow[0] > deep[0] + 60, "{shallow:?} {deep:?}");
            let foamy = Water { foam: 1.0, ..murky };
            let [_, foams] = look(foamy, false);
            assert!(foams[1] > shallow[1] + 20, "{foams:?} {shallow:?}");
        }
    }
}
