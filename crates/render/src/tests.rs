use super::*;

#[test]
fn the_camera_puts_its_centre_in_the_middle() {
    let camera = Camera {
        centre: [3.0, -2.0],
        pixels_per_unit: 16.0,
        zoom: 1.0,
    };
    assert_eq!(camera.to_pixel([3.0, -2.0], [320, 180]), [160.0, 90.0]);
    // One unit right and up is 16 pixels right and 16 up (y grows down
    // in a picture).
    assert_eq!(camera.to_pixel([4.0, -1.0], [320, 180]), [176.0, 74.0]);
}

#[test]
fn zoom_makes_everything_bigger() {
    let camera = Camera {
        zoom: 2.0,
        ..Camera::default()
    };
    assert_eq!(camera.to_pixel([1.0, 0.0], [100, 100]), [82.0, 50.0]);
}

#[test]
fn the_clip_numbers_agree_with_pixels() {
    let camera = Camera {
        centre: [1.0, 1.0],
        pixels_per_unit: 10.0,
        zoom: 1.0,
    };
    let [sx, sy, ox, oy] = camera.to_clip([200, 100]);
    // The centre lands on 0, 0; the right edge, 10 units over, on 1.
    assert_eq!((1.0 * sx + ox, 1.0 * sy + oy), (0.0, 0.0));
    assert_eq!(11.0 * sx + ox, 1.0);
}

#[test]
fn layers_come_before_depth() {
    let picture = PictureId(0);
    let front_layer = Sprite {
        layer: 1,
        depth: -5.0,
        ..Sprite::new(picture, [0.0, 0.0])
    };
    let deep = Sprite {
        depth: 9.0,
        ..Sprite::new(picture, [0.0, 0.0])
    };
    let shallow = Sprite::new(picture, [0.0, 0.0]);
    let mut sprites = [front_layer, deep, shallow];
    sprites.sort_by(Sprite::order);
    assert_eq!(sprites, [shallow, deep, front_layer]);
}

#[test]
fn within_a_layer_the_lower_feet_are_in_front() {
    let picture = PictureId(0);
    let near = Sprite::new(picture, [0.0, -1.0]);
    let far = Sprite::new(picture, [0.0, 2.0]);
    let mut sprites = [near, far];
    sprites.sort_by(Sprite::order);
    assert_eq!(sprites, [far, near], "the one further up is drawn first");
    // Depth wins over feet.
    let lifted = Sprite { depth: 1.0, ..far };
    let mut sprites = [lifted, near];
    sprites.sort_by(Sprite::order);
    assert_eq!(sprites, [near, lifted]);
}

/// A GPU, or none on a machine without one (the test then passes,
/// saying so).
///
/// The same one for every test: some drivers crash when many are made at once.
pub(crate) fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    static ONE: std::sync::OnceLock<Option<(wgpu::Device, wgpu::Queue)>> =
        std::sync::OnceLock::new();
    ONE.get_or_init(own_gpu).clone()
}

/// A GPU no other test has, to break.
fn own_gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

/// `target`'s pixels, four bytes each, row by row.
pub(crate) fn read(device: &wgpu::Device, queue: &wgpu::Queue, target: &Target) -> Vec<u8> {
    target.pixels(device, queue).unwrap()
}

#[test]
fn a_sprite_stands_on_its_feet_where_it_is_placed() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // A 2 by 2 red picture.
    let red = [255, 0, 0, 255].repeat(4);
    let picture = renderer.add_picture(&device, &queue, [2, 2], &red).unwrap();
    // Eight pixels square, one pixel a unit, looking at 0, 0: the sprite's
    // feet at 0, 0 put it in the four pixels just above the middle.
    let target = Target::new(&device, [8, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let sprite = Sprite::new(picture, [0.0, 0.0]);
    renderer.draw(
        &device,
        &queue,
        &target,
        &camera,
        &[sprite],
        [0.0, 0.0, 0.0, 1.0],
    );
    let pixels = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &pixels[((y * 8 + x) * 4) as usize..((y * 8 + x) * 4 + 3) as usize];
    for (x, y) in [(3, 2), (4, 2), (3, 3), (4, 3)] {
        assert_eq!(at(x, y), [255, 0, 0], "inside, at {x}, {y}");
    }
    for (x, y) in [(2, 3), (5, 3), (3, 4), (4, 1)] {
        assert_eq!(at(x, y), [0, 0, 0], "outside, at {x}, {y}");
    }
}

#[test]
fn a_turned_sprite_turns_about_its_feet() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let red = [255, 0, 0, 255].repeat(4);
    let picture = renderer.add_picture(&device, &queue, [2, 2], &red).unwrap();
    let target = Target::new(&device, [8, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    // A quarter turn anticlockwise: standing up from 0, 0 it lies to the
    // left of it instead, across the middle row.
    let sprite = Sprite {
        rotation: std::f32::consts::FRAC_PI_2,
        ..Sprite::new(picture, [0.0, 0.0])
    };
    renderer.draw(
        &device,
        &queue,
        &target,
        &camera,
        &[sprite],
        [0.0, 0.0, 0.0, 1.0],
    );
    let pixels = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &pixels[((y * 8 + x) * 4) as usize..((y * 8 + x) * 4 + 3) as usize];
    for (x, y) in [(2, 3), (3, 3), (2, 4), (3, 4)] {
        assert_eq!(at(x, y), [255, 0, 0], "inside, at {x}, {y}");
    }
    for (x, y) in [(4, 2), (4, 3), (1, 3), (3, 2)] {
        assert_eq!(at(x, y), [0, 0, 0], "outside, at {x}, {y}");
    }
}

#[test]
fn where_two_sprites_overlap_the_lower_one_shows() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let red = renderer
        .add_picture(&device, &queue, [4, 4], &[255, 0, 0, 255].repeat(16))
        .unwrap();
    let blue = renderer
        .add_picture(&device, &queue, [4, 4], &[0, 0, 255, 255].repeat(16))
        .unwrap();
    let target = Target::new(&device, [8, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    // Blue stands one unit lower and one to the right; given first, but it
    // must still come out in front.
    let sprites = [Sprite::new(blue, [1.0, -1.0]), Sprite::new(red, [0.0, 0.0])];
    renderer.draw(&device, &queue, &target, &camera, &sprites, [0.0; 4]);
    let pixels = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &pixels[((y * 8 + x) * 4) as usize..((y * 8 + x) * 4 + 3) as usize];
    assert_eq!(
        at(3, 3),
        [0, 0, 255],
        "where they overlap, blue is in front"
    );
    assert_eq!(at(2, 1), [255, 0, 0], "red's own corner is still red");
    // Put red on a higher layer and it wins instead.
    let sprites = [
        Sprite::new(blue, [1.0, -1.0]),
        Sprite {
            layer: 1,
            ..Sprite::new(red, [0.0, 0.0])
        },
    ];
    renderer.draw(&device, &queue, &target, &camera, &sprites, [0.0; 4]);
    let pixels = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &pixels[((y * 8 + x) * 4) as usize..((y * 8 + x) * 4 + 3) as usize];
    assert_eq!(at(3, 3), [255, 0, 0], "a higher layer is always in front");
}

#[test]
fn a_picture_of_the_wrong_size_is_refused() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut renderer = Renderer::new(&device);
    assert_eq!(
        renderer.add_picture(&device, &queue, [2, 2], &[0; 15]),
        None
    );
    assert_eq!(renderer.add_picture(&device, &queue, [0, 2], &[]), None);
}

#[test]
fn pixel_perfect_takes_the_largest_whole_scale_that_fits() {
    let settings = PixelSettings::default();
    // 320 by 180 in a space 1100 by 650: 3× (960 by 540), centred.
    let fit = settings.fit([1100.0, 650.0]);
    assert_eq!(fit.scale, 3.0);
    assert_eq!(fit.size, [960.0, 540.0]);
    assert_eq!(fit.offset, [70.0, 55.0]);
}

#[test]
fn smooth_fills_as_much_as_it_can_keeping_its_shape() {
    let settings = PixelSettings {
        scaling: Scaling::Smooth,
        ..PixelSettings::default()
    };
    let fit = settings.fit([1100.0, 650.0]);
    // Limited by the width: 1100 / 320 is less than 650 / 180.
    assert_eq!(fit.scale, 1100.0 / 320.0);
    assert_eq!(fit.size, [1100.0, 618.75]);
    assert_eq!(fit.offset, [0.0, 16.0]);
}

#[test]
fn pixel_perfect_shrinks_to_fit_a_space_too_small_for_it() {
    // 960 by 540 in a Game tab 800 by 500: shrunk by the width, whole.
    let settings = PixelSettings {
        resolution: [960, 540],
        ..PixelSettings::default()
    };
    let fit = settings.fit([800.0, 500.0]);
    assert_eq!(fit.scale, 800.0 / 960.0);
    assert_eq!(fit.size, [800.0, 450.0]);
    assert_eq!(fit.offset, [0.0, 25.0], "all of it shows, centred");
    // With room for it, it's never shrunk.
    assert_eq!(settings.fit([1000.0, 600.0]).scale, 1.0);
}

#[test]
fn a_space_of_nothing_doesnt_break_it() {
    let smooth = PixelSettings {
        scaling: Scaling::Smooth,
        resolution: [0, 0],
        ..PixelSettings::default()
    };
    let fit = smooth.fit([0.0, 0.0]);
    assert_eq!(fit.size, [0.0, 0.0]);
}

#[test]
fn to_world_undoes_to_pixel() {
    let camera = Camera {
        centre: [2.5, -1.0],
        pixels_per_unit: 16.0,
        zoom: 3.0,
    };
    let pixel = camera.to_pixel([4.0, 1.5], [320, 180]);
    assert_eq!(camera.to_world(pixel, [320, 180]), [4.0, 1.5]);
}

#[test]
fn dragging_moves_the_world_with_the_hand() {
    let mut camera = Camera::default();
    // Dragging right by 16 pixels at 16 a unit shows what was 1 unit left.
    camera.drag([16.0, 0.0]);
    assert_eq!(camera.centre, [-1.0, 0.0]);
    // Dragging down shows what's above.
    camera.drag([0.0, 32.0]);
    assert_eq!(camera.centre, [-1.0, 2.0]);
}

#[test]
fn zooming_keeps_the_point_under_the_pointer() {
    let mut camera = Camera::default();
    let size = [320, 180];
    let pointer = [250.0, 40.0];
    let under = camera.to_world(pointer, size);
    camera.zoom_at(2, pointer, size);
    assert_eq!(camera.zoom, 3.0);
    let after = camera.to_world(pointer, size);
    assert!((after[0] - under[0]).abs() < 1e-4 && (after[1] - under[1]).abs() < 1e-4);
    // It stops at the ends of the steps.
    camera.zoom_at(99, pointer, size);
    assert_eq!(camera.zoom, 8.0);
    camera.zoom_at(-99, pointer, size);
    assert_eq!(camera.zoom, 0.25);
}

#[test]
fn a_snapped_camera_sits_on_a_whole_pixel() {
    let camera = Camera {
        centre: [0.51, -0.27],
        pixels_per_unit: 16.0,
        zoom: 2.0,
    };
    // 32 pixels a unit: 0.51 is 16.32 pixels, so 16; -0.27 is -8.64, so -9.
    assert_eq!(camera.snapped().centre, [0.5, -9.0 / 32.0]);
}

#[test]
fn a_part_is_kept_inside_its_picture() {
    assert_eq!(shown_part(None, [32, 16]), [0, 0, 32, 16]);
    assert_eq!(shown_part(Some([16, 0, 16, 16]), [32, 16]), [16, 0, 16, 16]);
    assert_eq!(
        shown_part(Some([24, 8, 16, 16]), [32, 16]),
        [24, 8, 8, 8],
        "cut at the edges"
    );
    assert_eq!(
        shown_part(Some([40, 0, 8, 8]), [32, 16]),
        [0, 0, 32, 16],
        "outside: the whole"
    );
    assert_eq!(
        shown_part(Some([0, 0, 0, 5]), [32, 16]),
        [0, 0, 32, 16],
        "nothing: the whole"
    );
    assert_eq!(
        shown_part(Some([u32::MAX, u32::MAX, u32::MAX, u32::MAX]), [4, 4]),
        [0, 0, 4, 4]
    );
}

#[test]
fn a_sprite_showing_a_part_draws_only_that_part_at_its_size() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // A 4 by 2 picture: its left half red, its right half blue.
    let mut bytes = Vec::new();
    for _ in 0..2 {
        bytes.extend([255, 0, 0, 255].repeat(2));
        bytes.extend([0, 0, 255, 255].repeat(2));
    }
    let picture = renderer
        .add_picture(&device, &queue, [4, 2], &bytes)
        .unwrap();
    let target = Target::new(&device, [8, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    // Its right half alone: 2 by 2, blue, standing on the middle.
    let sprite = Sprite {
        part: Some([2, 0, 2, 2]),
        ..Sprite::new(picture, [0.0, 0.0])
    };
    renderer.draw(
        &device,
        &queue,
        &target,
        &camera,
        &[sprite],
        [0.0, 0.0, 0.0, 1.0],
    );
    let pixels = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &pixels[((y * 8 + x) * 4) as usize..((y * 8 + x) * 4 + 3) as usize];
    for (x, y) in [(3, 2), (4, 2), (3, 3), (4, 3)] {
        assert_eq!(at(x, y), [0, 0, 255], "the part, at {x}, {y}");
    }
    for (x, y) in [(2, 3), (5, 3), (3, 4)] {
        assert_eq!(at(x, y), [0, 0, 0], "nothing beyond it, at {x}, {y}");
    }
}

#[test]
fn smooth_pictures_blend_between_pixels_and_sharp_ones_dont() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // A 2 by 1 picture, black then white, drawn 8 times bigger.
    let pixels = [0, 0, 0, 255, 255, 255, 255, 255];
    let picture = renderer
        .add_picture(&device, &queue, [2, 1], &pixels)
        .unwrap();
    let target = Target::new(&device, [16, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let sprite = Sprite {
        scale: 8.0,
        ..Sprite::new(picture, [0.0, -4.0])
    };
    let middle_row = |renderer: &mut Renderer| {
        renderer.draw(
            &device,
            &queue,
            &target,
            &camera,
            &[sprite],
            [0.0, 0.0, 0.0, 1.0],
        );
        let all = read(&device, &queue, &target);
        (0..16)
            .map(|x| all[((4 * 16 + x) * 4) as usize])
            .collect::<Vec<u8>>()
    };
    let sharp = middle_row(&mut renderer);
    assert!(
        sharp.iter().all(|v| *v == 0 || *v == 255),
        "sharp: {sharp:?}"
    );
    renderer.set_smooth_pictures(true);
    let smooth = middle_row(&mut renderer);
    assert!(
        smooth.iter().any(|v| *v > 20 && *v < 235),
        "smooth: {smooth:?}"
    );
}

#[test]
fn a_flash_lays_its_colour_over_the_picture_by_its_see_through() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // A 2 by 2 red picture whose top right pixel is see-through.
    let mut pixels = [255, 0, 0, 255].repeat(4);
    pixels[4..8].copy_from_slice(&[0, 0, 0, 0]);
    let picture = renderer
        .add_picture(&device, &queue, [2, 2], &pixels)
        .unwrap();
    let target = Target::new(&device, [8, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let sprite = Sprite {
        flash: [1.0, 1.0, 1.0, 1.0],
        ..Sprite::new(picture, [0.0, 0.0])
    };
    renderer.draw(
        &device,
        &queue,
        &target,
        &camera,
        &[sprite],
        [0.0, 0.0, 0.0, 1.0],
    );
    let shown = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &shown[((y * 8 + x) * 4) as usize..((y * 8 + x) * 4 + 3) as usize];
    for (x, y) in [(3, 2), (3, 3), (4, 3)] {
        assert_eq!(at(x, y), [255, 255, 255], "flashed white, at {x}, {y}");
    }
    // The see-through pixel stays see-through: the background shows.
    assert_eq!(at(4, 2), [0, 0, 0]);
}

#[test]
fn a_sprite_that_adds_its_light_brightens_what_s_behind_and_one_that_covers_hides_it() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let white = [255; 4].repeat(4);
    let picture = renderer
        .add_picture(&device, &queue, [2, 2], &white)
        .unwrap();
    let target = Target::new(&device, [8, 8]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let mut middle = |adds| {
        let sprite = Sprite {
            tint: [1.0, 0.4, 0.0, 0.5],
            adds,
            ..Sprite::new(picture, [0.0, 0.0])
        };
        let behind = [0.0, 0.4, 0.2, 1.0];
        renderer.draw(&device, &queue, &target, &camera, &[sprite], behind);
        let shown = read(&device, &queue, &target);
        let at = ((3 * 8 + 3) * 4) as usize;
        [shown[at], shown[at + 1], shown[at + 2], shown[at + 3]]
    };
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    let (covers, adds) = (middle(false), middle(true));
    assert!(near(covers, [128, 102, 26, 255]), "{covers:?}");
    assert!(near(adds, [128, 153, 51, 255]), "{adds:?}");
}

#[test]
fn a_piece_of_ribbon_fills_between_its_corners_and_fades_along() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let picture = renderer
        .add_picture(&device, &queue, [1, 1], &[255; 4])
        .unwrap();
    let target = Target::new(&device, [16, 16]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    // From a tall end at the left, see-through, to a point at the right.
    let ribbon = Ribbon {
        to: [[-8.0, 8.0], [8.0, 0.0], [8.0, 0.0]],
        solid: [0.0, 1.0],
    };
    let sprite = Sprite::ribbon(picture, [-8.0, -8.0], ribbon);
    assert_eq!(sprite.as_ribbon(), Some(ribbon));
    // Every sprite drawn is copied many times a frame.
    assert!(std::mem::size_of::<Sprite>() <= 112);
    let black = [0.0, 0.0, 0.0, 1.0];
    renderer.draw(&device, &queue, &target, &camera, &[sprite], black);
    let shown = read(&device, &queue, &target);
    let red = |x: usize, y: usize| shown[(y * 16 + x) * 4];
    assert!(red(1, 8) < 40, "see-through where it began: {}", red(1, 8));
    assert!((90..170).contains(&red(8, 8)), "half way: {}", red(8, 8));
    assert!(red(14, 8) > 200, "solid at the end: {}", red(14, 8));
    assert_eq!(red(14, 2), 0, "nothing past its corners");
    assert!(red(3, 2) > 0, "tall where it began");
}

#[test]
fn a_shard_shows_only_its_piece_of_the_picture_where_it_was() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // Red on its left half and green on its right, with a see-through edge
    // that's trimmed in the sheet.
    let pixel = |x: u32, y: u32| match x {
        _ if y < 2 => [0, 0, 0, 0],
        0..=7 => [255, 0, 0, 255],
        _ => [0, 255, 0, 255],
    };
    let pixels: Vec<u8> = (0..16)
        .flat_map(|y| (0..16).flat_map(move |x| pixel(x, y)))
        .collect();
    let picture = renderer
        .add_picture(&device, &queue, [16, 16], &pixels)
        .unwrap();
    let target = Target::new(&device, [16, 16]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let black = [0.0, 0.0, 0.0, 1.0];
    for flip_x in [false, true] {
        let whole = Sprite {
            flip_x,
            ..Sprite::new(picture, [0.0, -8.0])
        };
        // The triangle below the line from its bottom left to its top right.
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [1.0, 1.0]];
        let shards = [whole.shard(corners)];
        renderer.draw(&device, &queue, &target, &camera, &[whole], black);
        let all = read(&device, &queue, &target);
        renderer.draw(&device, &queue, &target, &camera, &shards, black);
        let shown = read(&device, &queue, &target);
        for y in 0..16_usize {
            for x in 0..16_usize {
                let at = (y * 16 + x) * 4;
                let up = 15 - y;
                if x > up + 1 {
                    assert_eq!(shown[at..at + 3], all[at..at + 3], "{x} {up} {flip_x}");
                } else if x + 1 < up {
                    assert_eq!(shown[at..at + 3], [0, 0, 0], "{x} {up} {flip_x}");
                }
            }
        }
    }
}

#[test]
fn a_picture_spread_over_ribbons_is_the_picture_whole() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // Every pixel its own colour, but for see-through edges trimmed away.
    let pixels: Vec<u8> = (0..16_u8)
        .flat_map(|y| {
            (0..16_u8).flat_map(move |x| {
                let is_edge = x < 3 || y > 12;
                [x * 16, y * 16, 128, if is_edge { 0 } else { 255 }]
            })
        })
        .collect();
    let picture = renderer
        .add_picture(&device, &queue, [16, 16], &pixels)
        .unwrap();
    let target = Target::new(&device, [16, 16]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let black = [0.0, 0.0, 0.0, 1.0];
    let mut shown = |sprites: &[Sprite]| {
        renderer.draw(&device, &queue, &target, &camera, sprites, black);
        read(&device, &queue, &target)
    };
    let want = shown(&[Sprite::new(picture, [0.0, -8.0])]);
    for across in [false, true] {
        for count in [1, 3, 4, 8, 16] {
            let sprites: Vec<Sprite> = (0..count)
                .map(|n| {
                    let [from, to] = [n, n + 1].map(|n| n as f32 / count as f32);
                    let [a, b] = [from, to].map(|v| v * 16.0 - 8.0);
                    let (at, to_corners) = if across {
                        ([a, -8.0], [[b, -8.0], [a, 8.0], [b, 8.0]])
                    } else {
                        ([-8.0, a], [[8.0, a], [-8.0, b], [8.0, b]])
                    };
                    let ribbon = Ribbon {
                        to: to_corners,
                        solid: [1.0, 1.0],
                    };
                    Sprite::ribbon(picture, at, ribbon).sliced(across, from, to)
                })
                .collect();
            let got = shown(&sprites);
            let off = want.iter().zip(&got).filter(|(a, b)| a.abs_diff(**b) > 17);
            assert_eq!(off.count(), 0, "across: {across}, {count} pieces");
        }
    }
}

#[test]
fn a_shard_flashes_turned_as_its_whole_picture_does() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let pixels: Vec<u8> = [30, 90, 200, 255].repeat(256);
    let picture = renderer
        .add_picture(&device, &queue, [16, 16], &pixels)
        .unwrap();
    let target = Target::new(&device, [16, 16]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let black = [0.0, 0.0, 0.0, 1.0];
    let all = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for (rotation, flash) in [
        (0.0, [1.0, 1.0, 1.0, 0.8]),
        (0.7, [1.0, 0.2, 0.0, 0.5]),
        (-2.9, [0.0; 4]),
    ] {
        let whole = Sprite {
            rotation,
            flash,
            ..Sprite::new(picture, [0.0, -4.0])
        };
        let mut shard = Sprite {
            flash: [0.0; 4],
            ..whole
        }
        .shard(all);
        shard.set_flash(flash);
        let [want, got] = [whole, shard].map(|sprite| {
            renderer.draw(&device, &queue, &target, &camera, &[sprite], black);
            read(&device, &queue, &target)
        });
        let far = want.iter().zip(&got).filter(|(a, b)| a.abs_diff(**b) > 3);
        assert!(far.count() < 24, "{rotation}: only at its edges");
        assert_eq!(whole.shard(all).flashed(), shard.flashed());
    }
}

#[test]
fn the_speed_tests_drawing_times_frames_on_a_gpu() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the speed test's drawing isn't timed");
        return;
    };
    let mixed = time_drawing(&device, &queue, 2_000, 4, 3).expect("timed");
    assert!(mixed.frame_ms > 0.0 && mixed.ready_ms > 0.0, "{mixed:?}");
    // Four pictures scattered in drawing order, all in one shared sheet:
    // one command for them all, as for one picture.
    assert_eq!(mixed.commands, 1, "{mixed:?}");
    let one = time_drawing(&device, &queue, 2_000, 1, 3).expect("timed");
    assert_eq!(one.commands, 1, "{one:?}");
}

#[test]
#[ignore = "the speed test's drawing compared, run by hand"]
fn drawing_one_picture_against_four() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    for (count, pictures) in [(10_000, 4), (10_000, 1), (50_000, 4), (50_000, 1)] {
        let d = time_drawing(&device, &queue, count, pictures, 10).expect("timed");
        println!(
            "drawing | {count} sprites, {pictures} pictures | frame {:.2} ms | ready {:.2} ms | {} commands",
            d.frame_ms, d.ready_ms, d.commands
        );
    }
}

#[test]
fn a_picture_gets_its_own_edge_copied_around_it() {
    // A 2 by 1 picture, red then green: two pixels of border all round.
    let red = [255, 0, 0, 255];
    let green = [0, 255, 0, 255];
    let out = with_border([2, 1], &[red, green].concat());
    let wide = 2 + 2 * BORDER as usize;
    assert_eq!(out.len(), wide * (1 + 2 * BORDER as usize) * 4);
    let at = |x: usize, y: usize| &out[(y * wide + x) * 4..(y * wide + x) * 4 + 4];
    for y in 0..5 {
        assert_eq!(at(0, y), red, "left border, row {y}");
        assert_eq!(at(2, y), red, "the red pixel's column, row {y}");
        assert_eq!(at(3, y), green, "the green pixel's column, row {y}");
        assert_eq!(at(5, y), green, "right border, row {y}");
    }
}

#[test]
fn many_pictures_fill_sheets_that_grow_and_each_draws_its_own_colour() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // 700 pictures of 30 by 30, each its own colour: more than a first
    // sheet holds, so it doubles; and one picture too wide for any sheet.
    let colour = |n: u32| [(n % 256) as u8, (n / 256 * 80) as u8, 200, 255];
    let pictures: Vec<PictureId> = (0..700)
        .map(|n| {
            let pixels: Vec<u8> = (0..30 * 30).flat_map(|_| colour(n)).collect();
            renderer
                .add_picture(&device, &queue, [30, 30], &pixels)
                .unwrap()
        })
        .collect();
    let wide = vec![255u8; 9_000 * 4];
    assert_eq!(
        renderer.add_picture(&device, &queue, [9_000, 1], &wide),
        None
    );
    let big = vec![90u8; 1_000 * 600 * 4];
    let big_picture = renderer.add_picture(&device, &queue, [1_000, 600], &big);
    assert!(
        big_picture.is_some(),
        "a picture bigger than a first sheet fits"
    );
    assert_eq!(renderer.picture_size(pictures[699]), Some([30, 30]));
    // Each picture drawn at a pixel of its own, one a pixel: each shows its
    // own colour, wherever in which sheet it went.
    let target = Target::new(&device, [100, 8]);
    let camera = Camera {
        pixels_per_unit: 30.0,
        ..Camera::default()
    };
    for chunk in pictures.chunks(100) {
        let sprites: Vec<Sprite> = chunk
            .iter()
            .enumerate()
            .map(|(x, id)| Sprite {
                scale: 1.0 / 30.0,
                ..Sprite::new(*id, [(x as f32 - 50.0 + 0.5) / 30.0, 0.0])
            })
            .collect();
        renderer.draw(
            &device,
            &queue,
            &target,
            &camera,
            &sprites,
            [0.0, 0.0, 0.0, 1.0],
        );
        let all = read(&device, &queue, &target);
        let row = 3;
        for (x, id) in chunk.iter().enumerate() {
            let n = pictures.iter().position(|p| p == id).unwrap() as u32;
            let got = &all[(row * 100 + x) * 4..(row * 100 + x) * 4 + 3];
            assert_eq!(got, &colour(n)[..3], "picture {n} at column {x}");
        }
    }
    assert_eq!(renderer.sheets(), 1);
    assert_eq!(renderer.last().commands, 1);
}

#[test]
fn a_sheet_grows_no_more_than_it_must_and_as_big_as_it_may() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    renderer.set_most_sheet(1024);
    let pixels = vec![9; 100 * 100 * 4];
    let mut sizes = Vec::new();
    let mut all = Vec::new();
    for _ in 0..180 {
        let id = renderer.add_picture(&device, &queue, [100, 100], &pixels);
        all.push(renderer.pictures[id.unwrap().0]);
        let now: Vec<_> = renderer.sheets.iter().map(|s| s.size).collect();
        if sizes.last() != Some(&now) {
            sizes.push(now);
        }
    }
    // Twice as big each time, never four times, and then another. The first
    // holds nearly all it could: the room beside its first rows too.
    assert_eq!(sizes[..3], [[[512, 512]], [[512, 1024]], [[1024, 1024]]]);
    assert!(all.iter().filter(|p| p.sheet == 0).count() >= 72);
    assert_eq!(
        renderer.memory(),
        sizes
            .last()
            .unwrap()
            .iter()
            .map(|[w, h]| u64::from(w * h * 4))
            .sum::<u64>()
    );
    // None over another.
    for (n, a) in all.iter().enumerate() {
        for b in &all[n + 1..] {
            let apart = (0..2).any(|v| a.at[v].abs_diff(b.at[v]) >= 100 + 2 * BORDER);
            assert!(a.sheet != b.sheet || apart, "{a:?} {b:?}");
        }
    }
    // No card is asked for more than it takes.
    renderer.set_most_sheet(u32::MAX);
    assert_eq!(
        renderer.most_sheet,
        device.limits().max_texture_dimension_2d
    );
}

#[test]
fn a_picture_given_back_leaves_its_room_to_the_next() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let add = |renderer: &mut Renderer, side: u32, shade: u8| {
        let pixels = vec![shade; (side * side * 4) as usize];
        renderer
            .add_picture(&device, &queue, [side, side], &pixels)
            .unwrap()
    };
    let still = add(&mut renderer, 40, 1);
    let mut changing = add(&mut renderer, 500, 2);
    let sheets: Vec<_> = renderer.sheets.iter().map(|s| s.size).collect();
    // Changed again and again, smaller each time, it takes no more room.
    for n in 0..200 {
        renderer.forget(changing);
        changing = add(&mut renderer, 500 - n, 3);
        let (a, b) = (renderer.pictures[still.0], renderer.pictures[changing.0]);
        let apart = |axis: usize| {
            a.at[axis] + a.size[axis] + BORDER <= b.at[axis] - BORDER
                || b.at[axis] + b.size[axis] + BORDER <= a.at[axis] - BORDER
        };
        assert!(a.sheet != b.sheet || apart(0) || apart(1));
    }
    let now: Vec<_> = renderer.sheets.iter().map(|s| s.size).collect();
    assert_eq!(now, sheets);
}

#[test]
fn smooth_pictures_never_take_colour_from_their_neighbours_in_the_sheet() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // Red then green, side by side in the sheet; red drawn 16 times bigger,
    // smooth, turned a little so its edges are sampled at odd places.
    let red: Vec<u8> = (0..4 * 4).flat_map(|_| [255, 0, 0, 255]).collect();
    let green: Vec<u8> = (0..4 * 4).flat_map(|_| [0, 255, 0, 255]).collect();
    let picture = renderer.add_picture(&device, &queue, [4, 4], &red).unwrap();
    renderer
        .add_picture(&device, &queue, [4, 4], &green)
        .unwrap();
    renderer.set_smooth_pictures(true);
    let target = Target::new(&device, [96, 96]);
    let camera = Camera {
        pixels_per_unit: 1.0,
        ..Camera::default()
    };
    let sprite = Sprite {
        scale: 16.0,
        rotation: 0.3,
        ..Sprite::new(picture, [0.0, -32.0])
    };
    renderer.draw(
        &device,
        &queue,
        &target,
        &camera,
        &[sprite],
        [0.0, 0.0, 0.0, 1.0],
    );
    let all = read(&device, &queue, &target);
    let greenest = all.chunks(4).map(|p| p[1]).max().unwrap();
    assert!(greenest < 8, "green bled into red: {greenest}");
    assert!(all.chunks(4).any(|p| p[0] > 200), "red was drawn");
}

#[test]
fn order_counts_before_depth_and_a_layer_kept_in_order_ignores_feet() {
    let picture = PictureId(0);
    let ahead = Sprite {
        order: 2,
        depth: -9.0,
        ..Sprite::new(picture, [0.0, 5.0])
    };
    let low = Sprite::new(picture, [0.0, -5.0]);
    let mut sprites = [ahead, low];
    sprites.sort_by(Sprite::order);
    assert_eq!(sprites, [low, ahead], "a higher order is in front");
    // Kept in order: equal sprites stay as given, wherever their feet are.
    let first = Sprite {
        by_feet: false,
        ..Sprite::new(picture, [0.0, -5.0])
    };
    let second = Sprite {
        by_feet: false,
        ..Sprite::new(picture, [0.0, 5.0])
    };
    let mut sprites = [first, second];
    sprites.sort_by(Sprite::order);
    assert_eq!(sprites, [first, second]);
}

#[test]
fn each_way_of_fitting_another_shape_of_screen() {
    let settings = PixelSettings::default(); // 320 × 180, pixel-perfect
    let ultrawide = [3440.0, 1440.0];
    // Bars: 8× (2560 × 1440), bars at the sides.
    let bars = settings.fit_shape(ultrawide, Shapes::Bars);
    assert_eq!(bars.size, [2560.0, 1440.0]);
    assert_eq!(bars.offset, [440.0, 0.0]);
    assert_eq!(bars.resolution, [320, 180]);
    // Show more: the same 8×, drawn wider to fill.
    let more = settings.fit_shape(ultrawide, Shapes::ShowMore);
    assert_eq!(more.scale, [8.0, 8.0]);
    assert_eq!(more.resolution, [430, 180]);
    assert_eq!(more.size, [3440.0, 1440.0]);
    // Crop: whole steps up to cover it all, the top and bottom cut.
    let crop = settings.fit_shape(ultrawide, Shapes::Crop);
    assert_eq!(crop.scale, [11.0, 11.0]);
    assert_eq!(crop.size, [3520.0, 1980.0]);
    assert!(
        crop.offset[0] < 0.0 && crop.offset[1] < 0.0,
        "cut at the edges"
    );
    // Stretch: the screen exactly, wider than tall.
    let stretch = settings.fit_shape(ultrawide, Shapes::Stretch);
    assert_eq!(stretch.size, ultrawide);
    assert!(stretch.scale[0] > stretch.scale[1]);
    // On a screen the game's own shape, every way is the same picture.
    let screen = [1920.0, 1080.0];
    for shapes in [
        Shapes::Bars,
        Shapes::ShowMore,
        Shapes::Crop,
        Shapes::Stretch,
    ] {
        let fit = settings.fit_shape(screen, shapes);
        assert_eq!(fit.size, screen, "{shapes:?}");
        assert_eq!(fit.resolution, [320, 180], "{shapes:?}");
    }
}

#[test]
fn drawn_finer_a_sprite_keeps_its_size_in_the_world() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let red = [255, 0, 0, 255].repeat(4);
    let picture = renderer.add_picture(&device, &queue, [2, 2], &red).unwrap();
    // The same view as one pixel a unit in 8 by 8, drawn twice as fine.
    let target = Target::new(&device, [16, 16]);
    let camera = Camera {
        pixels_per_unit: 2.0,
        ..Camera::default()
    };
    renderer.set_detail(2.0);
    let sprite = Sprite::new(picture, [0.0, 0.0]);
    renderer.draw(
        &device,
        &queue,
        &target,
        &camera,
        &[sprite],
        [0.0, 0.0, 0.0, 1.0],
    );
    let pixels = read(&device, &queue, &target);
    let at = |x: u32, y: u32| &pixels[((y * 16 + x) * 4) as usize..((y * 16 + x) * 4 + 3) as usize];
    // Two units wide and high: four of the finer pixels each way.
    for (x, y) in [(6, 4), (9, 4), (6, 7), (9, 7)] {
        assert_eq!(at(x, y), [255, 0, 0], "inside, at {x}, {y}");
    }
    for (x, y) in [(5, 6), (10, 6), (7, 8), (7, 3)] {
        assert_eq!(at(x, y), [0, 0, 0], "outside, at {x}, {y}");
    }
}

#[test]
fn a_tile_never_shows_its_neighbour_in_the_set_at_any_zoom() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    // A set of three 16-pixel tiles side by side: black, red, black.
    let row = |_| {
        [[0, 0, 0, 255], [255, 0, 0, 255], [0, 0, 0, 255]]
            .iter()
            .flat_map(|colour| colour.repeat(16))
            .collect::<Vec<u8>>()
    };
    let pixels: Vec<u8> = (0..16).flat_map(row).collect();
    let picture = renderer
        .add_picture(&device, &queue, [48, 16], &pixels)
        .unwrap();
    let target = Target::new(&device, [320, 180]);
    // Red tiles over the whole view, every other one flipped.
    let tiles: Vec<Sprite> = (-14..14)
        .flat_map(|x| (-9..9).map(move |y| [x, y]))
        .map(|[x, y]| Sprite {
            part: Some([16, 0, 16, 16]),
            flip_x: x % 2 == 0,
            ..Sprite::new(picture, [x as f32 + 0.5, y as f32])
        })
        .collect();
    for step in 0..120 {
        let camera = Camera {
            centre: [step as f32 * 0.0137, step as f32 * 0.0071],
            zoom: 1.0 + step as f32 * 0.0031,
            ..Camera::default()
        };
        renderer.draw(
            &device,
            &queue,
            &target,
            &camera,
            &tiles,
            [0.0, 0.0, 1.0, 1.0],
        );
        let shown = read(&device, &queue, &target);
        let wrong = shown.chunks(4).filter(|p| p[..3] != [255, 0, 0]).count();
        assert_eq!(wrong, 0, "pixels that aren't red at zoom {}", camera.zoom);
    }
}

#[test]
fn a_card_that_draws_is_known_to() {
    let Some((device, queue)) = own_gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    assert!(draws(&device, &queue));
    // One that's gone draws nothing, and says nothing worse.
    device.on_uncaptured_error(std::sync::Arc::new(|_| ()));
    device.destroy();
    assert!(!draws(&device, &queue));
}

#[test]
fn a_light_shines_through_the_dark_and_only_where_its_edge_goes() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let target = Target::new(&device, [16, 16]);
    let camera = Camera {
        centre: [0.0, 0.0],
        pixels_per_unit: 1.0,
        zoom: 1.0,
    };
    renderer.draw(&device, &queue, &target, &camera, &[], [1.0; 4]);
    // The right half of a square round the middle, red.
    let light = LightShape {
        at: [0.0, 0.0],
        reach: 8.0,
        colour: [1.0, 0.0, 0.0],
        edge: vec![[0.0, -8.0], [8.0, -8.0], [8.0, 8.0], [0.0, 8.0]],
    };
    let dark = [0.2, 0.2, 0.4];
    renderer.shade(&device, &queue, &target, &camera, dark, &[light]);
    let pixels = read(&device, &queue, &target);
    let at = |x: usize, y: usize| <[u8; 4]>::try_from(&pixels[(y * 16 + x) * 4..][..4]).unwrap();
    assert_eq!(
        at(2, 8),
        [51, 51, 102, 255],
        "the dark, where nothing shines"
    );
    let [near, g, b, _] = at(9, 8);
    assert!(
        near == 255 && (g, b) == (51, 102),
        "red over the dark: {near} {g} {b}"
    );
    let [far, ..] = at(13, 8);
    assert!(far > 51 && far < near, "fading out: {far}");
    // Shaded again without lights, all of it is darker by as much.
    renderer.shade(&device, &queue, &target, &camera, [0.5; 3], &[]);
    let pixels = read(&device, &queue, &target);
    assert!((25..=26).contains(&pixels[(8 * 16 + 2) * 4]));
}

/// A picture with a mark near one corner and nothing round it, and the part
/// of it that isn't see-through, a pixel round it.
fn marked() -> ([u32; 2], Vec<u8>, [u32; 4], Vec<u8>) {
    let (w, h) = (24u32, 16u32);
    let mut all = vec![0u8; (w * h * 4) as usize];
    for y in 3..9 {
        for x in 14..21 {
            let at = ((y * w + x) * 4) as usize;
            all[at..at + 4].copy_from_slice(&[(x * 12) as u8, (y * 25) as u8, 90, 255]);
        }
    }
    let kept = [13, 2, 9, 8];
    let part = (kept[1]..kept[1] + kept[3])
        .flat_map(|y| {
            let from = ((y * w + kept[0]) * 4) as usize;
            all[from..from + kept[2] as usize * 4].to_vec()
        })
        .collect();
    ([w, h], all, kept, part)
}

/// Sprites of `picture` in every way they're drawn, one at a time.
fn every_way(picture: PictureId) -> Vec<Sprite> {
    let plain = Sprite::new(picture, [0.3, -1.2]);
    vec![
        plain,
        Sprite {
            flip_x: true,
            ..plain
        },
        Sprite {
            scale: 2.5,
            stretch: [1.4, 0.7],
            ..plain
        },
        Sprite {
            rotation: 0.7,
            flip_x: true,
            stretch: [0.8, 1.3],
            ..plain
        },
        Sprite {
            part: Some([12, 0, 12, 16]),
            ..plain
        },
        Sprite {
            part: Some([10, 4, 8, 12]),
            flip_x: true,
            ..plain
        },
        // Where there's nothing of it.
        Sprite {
            part: Some([0, 0, 8, 8]),
            ..plain
        },
        Sprite::ribbon(
            picture,
            [-1.5, -1.5],
            Ribbon {
                to: [[1.5, -1.5], [-1.5, 1.5], [1.5, 1.5]],
                solid: [1.0, 0.4],
            },
        ),
    ]
}

#[test]
fn a_trimmed_picture_is_drawn_where_the_whole_one_is_alone_or_on_a_sheet() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: skipped");
        return;
    };
    let (size, all, kept, part) = marked();
    for smooth in [false, true] {
        let mut renderer = Renderer::new(&device);
        renderer.set_smooth_pictures(smooth);
        let whole = renderer.add_picture(&device, &queue, size, &all).unwrap();
        let trimmed = renderer
            .add_trimmed(&device, &queue, size, kept, &part)
            .unwrap();
        // On a sheet, with another beside it.
        let padded = with_border([kept[2], kept[3]], &part);
        let row = (kept[2] + 2 * BORDER) as usize * 4;
        let sheet_size = [40, 20];
        let mut sheet = vec![255u8; 40 * 20 * 4];
        for (y, line) in padded.chunks_exact(row).enumerate() {
            let from = ((y + 4) * 40 + 8) * 4;
            sheet[from..from + row].copy_from_slice(line);
        }
        let place = InSheet {
            size,
            kept,
            at: [8 + BORDER, 4 + BORDER],
        };
        let ready = ReadySheet {
            size: sheet_size,
            pixels: SheetPixels::Exact(&sheet),
            pictures: &[place],
        };
        let on_sheet = renderer.add_sheet(&device, &queue, &ready).unwrap()[0];
        let target = Target::new(&device, [96, 96]);
        let camera = Camera {
            pixels_per_unit: 16.0,
            ..Camera::default()
        };
        let mut drawn = |sprite: Sprite| {
            let blue = [0.1, 0.2, 0.6, 1.0];
            renderer.draw(&device, &queue, &target, &camera, &[sprite], blue);
            read(&device, &queue, &target)
        };
        let ways = every_way(whole).len();
        for n in 0..ways {
            let expected = drawn(every_way(whole)[n]);
            for picture in [trimmed, on_sheet] {
                let shown = drawn(every_way(picture)[n]);
                let off = expected
                    .iter()
                    .zip(&shown)
                    .filter(|(a, b)| a.abs_diff(**b) > 6)
                    .count();
                // A pixel at an edge that falls between two may go either way.
                assert!(off <= 8, "way {n}, smooth {smooth}: {off} are off");
            }
        }
    }
}

#[test]
fn a_ready_sheet_that_isn_t_as_it_says_is_refused_and_one_let_go_makes_room() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: skipped");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let pixels = vec![200u8; 16 * 8 * 4];
    let place = InSheet {
        size: [4, 4],
        kept: [0, 0, 4, 4],
        at: [2, 2],
    };
    fn sheet<'a>(pixels: &'a [u8], pictures: &'a [InSheet]) -> ReadySheet<'a> {
        ReadySheet {
            size: [16, 8],
            pixels: SheetPixels::Exact(pixels),
            pictures,
        }
    }
    let out = InSheet {
        at: [13, 2],
        ..place
    };
    let more = InSheet {
        kept: [1, 0, 4, 4],
        ..place
    };
    for wrong in [out, more] {
        let refused = renderer.add_sheet(&device, &queue, &sheet(&pixels, &[wrong]));
        assert!(refused.is_none(), "{wrong:?}");
    }
    let two = [
        place,
        InSheet {
            at: [8, 2],
            ..place
        },
    ];
    let ids = renderer
        .add_sheet(&device, &queue, &sheet(&pixels, &two))
        .unwrap();
    assert_eq!(renderer.memory(), 16 * 8 * 4);
    // A picture put in as they come has a sheet of its own.
    let loose = renderer
        .add_picture(&device, &queue, [4, 4], &[9; 64])
        .unwrap();
    assert_eq!(renderer.sheets(), 2);
    renderer.forget(ids[0]);
    assert!(renderer.memory() > 16 * 8 * 4, "one is still in use");
    renderer.forget(ids[1]);
    let left = renderer.memory();
    renderer
        .add_sheet(&device, &queue, &sheet(&pixels, &two))
        .unwrap();
    assert_eq!(renderer.sheets(), 2, "in the place of the one gone");
    assert_eq!(renderer.memory(), left + 16 * 8 * 4);
    assert_eq!(renderer.picture_size(loose), Some([4, 4]));
}

/// Between two pixels at its own size, a sharp picture shows its own colours
/// and no others.
#[test]
fn a_sharp_picture_between_two_pixels_is_never_blended() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: skipped");
        return;
    };
    let mut renderer = Renderer::new(&device);
    let colours = [[250u8, 0, 0, 255], [0, 250, 0, 255]];
    let pixels: Vec<u8> = (0..64).flat_map(|n| colours[(n / 8 + n) % 2]).collect();
    let picture = renderer
        .add_picture(&device, &queue, [8, 8], &pixels)
        .unwrap();
    let target = Target::new(&device, [32, 32]);
    let camera = Camera {
        pixels_per_unit: 16.0,
        ..Camera::default()
    };
    for off in [0.0, 0.2, 0.31, 0.77] {
        let sprite = Sprite::new(picture, [off / 16.0, -off / 16.0]);
        renderer.draw(&device, &queue, &target, &camera, &[sprite], [0.0; 4]);
        for pixel in read(&device, &queue, &target).chunks(4) {
            let is_its_own = pixel == [0; 4] || colours.iter().any(|c| c == pixel);
            assert!(is_its_own, "{off} off: {pixel:?}");
        }
    }
}

#[test]
fn without_a_card_everything_is_drawn_the_same() {
    let Some((device, queue)) = gpu() else {
        eprintln!("no GPU here: the drawing test didn't run");
        return;
    };
    let mut x = 5u32;
    let mut pixels = Vec::new();
    for _ in 0..24 * 16 {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let solid = if x >> 28 == 0 { 0 } else { 255 };
        pixels.extend([(x >> 8) as u8, (x >> 16) as u8, (x >> 22) as u8, solid]);
    }
    let camera = Camera {
        pixels_per_unit: 16.0,
        ..Camera::default()
    };
    let drawn = |mut renderer: Renderer, smooth: bool| {
        let picture = renderer
            .add_picture(&device, &queue, [24, 16], &pixels)
            .unwrap();
        renderer.set_smooth_pictures(smooth);
        let place = |at: [f32; 2], scale: f32, rotation: f32| Sprite {
            scale,
            rotation,
            ..Sprite::new(picture, at)
        };
        // At its size, bigger, shrunk, turned, cut and coloured.
        let mut sprites = vec![
            place([-3.02, 1.01], 1.0, 0.0),
            place([1.0, 0.52], 2.7, 0.0),
            place([-3.0, -1.3], 0.37, 0.0),
            place([2.1, -3.1], 1.9, 0.6),
            place([-1.4, -3.02], 1.0, 0.0),
        ];
        sprites[4].part = Some([3, 2, 9, 11]);
        sprites[4].tint = [0.5, 0.9, 1.0, 0.6];
        let target = Target::new(&device, [160, 120]);
        let sky = [0.1, 0.3, 0.6, 1.0];
        renderer.draw(&device, &queue, &target, &camera, &sprites, sky);
        read(&device, &queue, &target)
    };
    for smooth in [false, true] {
        let with = drawn(Renderer::new(&device), smooth);
        let without = drawn(Renderer::without_a_card(&device), smooth);
        let far = with.iter().zip(&without).map(|(a, b)| a.abs_diff(*b));
        assert!(with.iter().any(|v| *v != with[0]), "something's drawn");
        // A card blends in steps of a part in 256.
        let most = far.max().unwrap_or(0);
        assert!(most <= 3, "{most} apart, smooth: {smooth}");
    }
}
