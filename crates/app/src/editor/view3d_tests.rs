use super::*;
use game::in3d::{In3d, Shape3, first_level};

/// Whether two places are the same but for a hair.
fn near(a: V3, b: V3) -> bool {
    (0..3).all(|n| (a[n] - b[n]).abs() < 1.0e-3)
}

#[test]
fn flying_forward_goes_where_it_looks_and_faster_with_shift() {
    let mut look = Look3 {
        at: [0.0; 3],
        right: 90.0,
        up: 0.0,
        speed: 1,
        ..Look3::default()
    };
    look.fly([0.0, 0.0, 1.0], false, 1.0);
    assert!(near(look.at, [1.0, 0.0, 0.0]), "{:?}", look.at);
    look.fly([0.0, 1.0, 0.0], true, 1.0);
    assert!(near(look.at, [1.0, 3.0, 0.0]), "{:?}", look.at);
    look.speed = 3;
    look.fly([0.0, 0.0, -1.0], false, 1.0);
    assert!(near(look.at, [-3.0, 3.0, 0.0]), "{:?}", look.at);
}

#[test]
fn looking_up_stops_short_of_straight_up() {
    let mut look = Look3::default();
    look.turn(vec2(0.0, -10_000.0));
    assert_eq!(look.up, STEEPEST);
}

#[test]
fn going_round_something_keeps_it_as_far_and_in_its_place_in_the_picture() {
    let mut look = Look3::default();
    let round = [1.0, 0.5, 2.0];
    let seen = |look: &Look3| {
        let off = along(round, look.at, -1.0);
        look.eye().ways.map(|way| dot(way, off))
    };
    let before = seen(&look);
    look.go_round(round, vec2(140.0, 35.0));
    assert!(near(before, seen(&look)), "{before:?} {:?}", seen(&look));
}

#[test]
fn a_glide_takes_the_short_way_round_and_ends_where_it_was_sent() {
    let mut look = Look3 {
        right: 350.0,
        ..Look3::default()
    };
    look.go([1.0, 2.0, 3.0], 10.0, -20.0);
    look.glide(GLIDES / 2.0);
    let turned = look.right.rem_euclid(360.0);
    assert!(!(10.0..350.0).contains(&turned), "{turned}");
    while look.glide(0.1) {}
    assert!(near(look.at, [1.0, 2.0, 3.0]));
    assert!((look.right.rem_euclid(360.0) - 10.0).abs() < 1.0e-3);
    assert!((look.up + 20.0).abs() < 1.0e-3);
}

/// A view of `eye`, a pixel a point, not at the window's corner.
fn view(eye: Eye) -> View3 {
    let area = Rect::from_min_size(pos2(200.0, 60.0), vec2(800.0, 500.0));
    View3::over(area, eye, 1.5)
}

#[test]
fn a_window_point_and_the_place_under_it_agree() {
    let view = view(Look3::default().eye());
    let place = [2.0, 0.0, 3.0];
    let (at, ahead) = view.screen_of(place).expect("it's ahead");
    let (from, way) = view.line(at);
    assert!(near(
        along(from, way, length(along(place, from, -1.0))),
        place
    ));
    let beside = view
        .screen_of(along(place, view.eye.ways[0], 1.0))
        .unwrap()
        .0;
    let units = (beside - at).x * view.units_a_point(ahead);
    assert!((units - 1.0).abs() < 1.0e-3, "{units}");
}

/// An editor on a new 3D game's first level.
fn editor() -> Editor {
    let mut editor = Editor::headless();
    editor.world = first_level();
    editor
}

#[test]
fn a_new_level_s_floor_and_markers_are_found_under_the_mouse() {
    let editor = editor();
    let view = view(editor.look3.eye());
    let named = |at: Pos2| {
        let id = editor.under3(&view, at)?;
        Some(editor.world.get(id)?.name.clone())
    };
    assert_eq!(named(view.picture.center()).as_deref(), Some("Floor"));
    let sun = view.screen_of([-4.0, 6.0, -4.0]).unwrap().0;
    assert_eq!(named(sun).as_deref(), Some("Sun"));
    assert_eq!(named(view.picture.left_top() + vec2(4.0, 4.0)), None);
    assert_eq!(named(pos2(0.0, 0.0)), None, "outside the view");
}

#[test]
fn framing_something_brings_it_to_the_middle() {
    let mut editor = editor();
    let id = editor.world.spawn("Box", game::world::Transform::default());
    editor.world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3::default()),
        ..In3d::at([5.0, 2.0, 7.0])
    }));
    editor.selection.only(id);
    editor.frame3();
    while editor.look3.glide(0.1) {}
    let view = view(editor.look3.eye());
    let (at, _) = view.screen_of([5.0, 2.5, 7.0]).unwrap();
    assert!(at.distance(view.picture.center()) < 0.5, "{at:?}");
    assert_eq!(editor.under3(&view, at), Some(id));
}

#[test]
fn an_end_of_the_compass_looks_from_there() {
    let mut editor = editor();
    let floor = editor.world.having(Kind::Shape3)[0];
    editor.selection.only(floor);
    for (axis, plus) in (0..3).flat_map(|a| [(a, true), (a, false)]) {
        let view = view(editor.look3.eye());
        editor.look_from3(&view, axis, plus);
        while editor.look3.glide(0.1) {}
        let out = along(editor.look3.at, [0.0, -0.25, 0.0], -1.0);
        let most = if plus { out[axis] } else { -out[axis] };
        assert!(most > 0.99 * length(out), "{axis} {plus}: {out:?}");
        assert!(editor.looks_from3(axis, plus) && !editor.looks_from3(axis, !plus));
    }
}

#[test]
fn a_level_with_no_sun_is_dim_and_a_sun_shines_the_way_it_s_turned() {
    let mut world = World::default();
    assert_eq!(day_of(&world).sun_bright, 0.0);
    world = first_level();
    let day = day_of(&world);
    assert!(day.sun_bright > 0.0 && day.to_sun[1] > 0.5, "{day:?}");
    let sun = world.having(Kind::Sun3)[0];
    world.get_mut(sun).unwrap().hidden = true;
    assert_eq!(day_of(&world).sun_bright, 0.0);
}

/// Puts `is` in `world`.
fn add(world: &mut World, is: In3d) -> EntityId {
    let id = world.spawn("Thing", game::world::Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

/// A game's level of `count` things in rows two units apart, each of four
/// shapes in a few colours, seen by a camera over one end of it, its sun up.
fn big_level(count: usize) -> (Editor, Vec<EntityId>) {
    let mut editor = editor();
    let world = &mut editor.world;
    let side = (count as f32).sqrt().ceil() as usize;
    let all = (0..count).map(|n| {
        let (x, z) = (n % side, n / side);
        let shape = Shape3 {
            is: [Is3::Box, Is3::Ball, Is3::Cylinder, Is3::Ramp][n % 4],
            colour: [0.2 * (n % 5) as f32, 0.5, 0.7],
            ..Shape3::default()
        };
        let at = [(x as f32 - side as f32 / 2.0) * 2.0, 0.0, z as f32 * 2.0];
        let is = In3d {
            shape: Some(shape),
            turn: [0.0, (n % 7) as f32 * 13.0, 0.0],
            ..In3d::at(at)
        };
        add(world, is)
    });
    let all = all.collect();
    (editor, all)
}

/// The middle time of a frame of the game in `editor`, drawn `count` times,
/// `between` run before each and left out of it, said as `what`: all of it, and
/// how much of that was the drawing's own getting ready.
fn timed_frames(
    what: &str,
    (editor, gpu): (&mut Editor, &egui_wgpu::RenderState),
    count: usize,
    mut between: impl FnMut(&mut Editor, usize),
) {
    let ctx = egui::Context::default();
    let mut times = Vec::new();
    for n in 0..count + 5 {
        between(editor, n);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(480.0, 270.0))),
            time: Some(n as f64 / 60.0),
            ..Default::default()
        };
        let mut took = 0.0;
        let _ = ctx.run_ui(input, |ui| {
            let start = std::time::Instant::now();
            editor.game_view3(ui, gpu);
            took = start.elapsed().as_secs_f64() * 1.0e3;
        });
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        if n >= 5 {
            let ready = editor.drawn3.as_ref().unwrap().solids.ready_ms();
            times.push((took, ready));
        }
    }
    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (took, ready) = times[count / 2];
    println!("scale | {what} | {took:.2} ms, {ready:.2} of it getting ready");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale3_a_big_level_drawn() {
    let Some(gpu) = crate::scale_tests::hidden_gpu() else {
        return;
    };
    for count in [5_000, 20_000] {
        let (mut editor, all) = big_level(count);
        let with = |editor: &mut Editor, n: usize, moving: usize| {
            editor.between.note(&editor.world, &[], [0.0; 2]);
            for id in &all[..moving] {
                let is = editor.world.get_mut(*id).unwrap().in3d.as_mut().unwrap();
                is.position[1] = 0.1 * (n as f32 * 0.1).sin();
            }
            let camera = editor.world.camera3().unwrap();
            let is = editor.world.get_mut(camera).unwrap().in3d.as_mut().unwrap();
            is.position[0] = 0.01 * n as f32;
            editor.between.draw_at(0.5, [0.0; 2]);
        };
        for moving in [0, 100, count] {
            let what = format!("{count} things, {moving} moving, a frame");
            timed_frames(&what, (&mut editor, &gpu), 40, |editor, n| {
                with(editor, n, moving);
            });
        }
        let start = std::time::Instant::now();
        for n in 0..20 {
            with(&mut editor, n, 0);
        }
        println!(
            "scale | {count} things, noting where they are, a tick | {:.2} ms",
            start.elapsed().as_secs_f64() * 50.0
        );
        editor.let_go_of_view(&gpu);
    }
}

/// Plays the project in the folder `PROJECT` names for ten seconds: how long its
/// frames take before the graphics card, and a number made of all their dots, the
/// same for the same pictures. With `ALONE`, as the player plays it.
#[test]
#[ignore = "plays the project in the folder PROJECT names"]
fn scale3_a_project_played() {
    let (Some(gpu), Ok(folder)) = (crate::scale_tests::hidden_gpu(), std::env::var("PROJECT"))
    else {
        return;
    };
    let is_alone = std::env::var_os("ALONE").is_some();
    let since = std::time::Instant::now();
    let path = std::path::Path::new(&folder);
    let mut editor = if is_alone {
        Editor::alone(&gpu, path, None, None).unwrap()
    } else {
        let mut editor = Editor::new(&gpu).unwrap();
        editor.open_project(path).unwrap();
        editor
    };
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let (mut times, mut print) = (Vec::new(), 0xcbf2_9ce4_8422_2325_u64);
    for n in 0..620 {
        if n == 20 && !is_alone {
            editor.play_for_scale();
        }
        if n == 0 && is_alone {
            editor.alone_starts();
        }
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 700.0))),
            // Now and then between two ticks.
            time: Some(n as f64 / 60.0 + 0.004 * f64::from(n % 3)),
            focused: true,
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let _ = ctx.run_ui(input, |ui| {
            if is_alone {
                editor.alone_frame(ui, &gpu);
            } else {
                editor.ui(ui, &gpu);
            }
        });
        let took = start.elapsed().as_secs_f64() * 1.0e3;
        if n == 0 {
            println!(
                "scale | {folder}, till its first frame | {:.0} ms",
                since.elapsed().as_secs_f64() * 1.0e3
            );
        }
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        if n < 30 {
            continue;
        }
        times.push(took);
        if let Some(shown) = editor.shown.as_ref().filter(|_| n % 10 == 0) {
            let pixels = shown.target.pixels(&gpu.device, &gpu.queue);
            for byte in pixels.iter().flatten() {
                print = (print ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
            }
            println!("print {n} {print:x}");
        }
    }
    editor.heard().iter().for_each(|said| println!("{said:?}"));
    times.sort_by(f64::total_cmp);
    println!(
        "scale | {folder}, a frame | {:.2} ms, {:.2} the slowest",
        times[times.len() / 2],
        times[times.len() - 1]
    );
    editor.let_go_of_view(&gpu);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale3_water_and_hills_drawn() {
    use game::areas::What;
    use game::areas3::Area3;
    let Some(gpu) = crate::scale_tests::hidden_gpu() else {
        return;
    };
    let sea = |at: V3, size: V3, waves: f32| In3d {
        area: Some(Box::new(Area3 {
            size,
            waves,
            ..Area3::new(What::Water)
        })),
        ..In3d::at(at)
    };
    let mut editor = editor();
    add(
        &mut editor.world,
        sea([0.0, -4.0, 60.0], [200.0, 3.0, 200.0], 0.4),
    );
    let tick = |editor: &mut Editor, n: usize| {
        // As water looks a little earlier each time.
        editor.between.draw_at(1.0 - 0.01 * n as f64, [0.0; 2]);
    };
    timed_frames("a sea with waves, a frame", (&mut editor, &gpu), 40, tick);
    for n in 0..8 {
        let at = [n as f32 * 30.0 - 100.0, -4.0, -300.0];
        add(&mut editor.world, sea(at, [20.0, 3.0, 20.0], 0.2));
    }
    let what = "the same and 8 lakes out of sight, a frame";
    timed_frames(what, (&mut editor, &gpu), 40, tick);
    editor.let_go_of_view(&gpu);

    let mut editor = self::editor();
    let ground = game::hills::Ground3::flat([32, 32], 1.0);
    let is = In3d {
        ground: Some(Box::new(ground)),
        collider: Some(Default::default()),
        ..In3d::at([0.0; 3])
    };
    let id = add(&mut editor.world, is);
    timed_frames("wide ground, a frame", (&mut editor, &gpu), 20, |_, _| {});
    let dig = |editor: &mut Editor, n: usize| {
        let is = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
        let ground = is.ground.as_mut().unwrap();
        ground.brush([n as f32 * 0.3, 5.0], 3.0, game::hills::Brush::Raise(0.05));
    };
    timed_frames("wide ground dug, a frame", (&mut editor, &gpu), 40, dig);
    editor.let_go_of_view(&gpu);
}
