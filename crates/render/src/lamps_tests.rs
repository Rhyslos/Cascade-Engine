use super::*;
use crate::solid::tests::box_mesh;
use crate::solid::{Day, Scene, Solid, Solids, Stands};
use crate::tests::{gpu, read};
use crate::{FORMAT, Target};

fn lamp(at: V3) -> Lamp {
    Lamp {
        name: 1,
        at,
        colour: [1.0, 0.7, 0.4],
        bright: 4.0,
        reach: 8.0,
        cone: None,
        shades: true,
    }
}

const SIZE: [u32; 2] = [96, 96];

/// A floor and a post on it, at night, from above and behind.
struct Room {
    device: wgpu::Device,
    queue: wgpu::Queue,
    solids: Solids,
    target: Target,
    eye: Eye,
    all: Vec<Solid>,
}

impl Room {
    fn new() -> Option<Self> {
        let (device, queue) = gpu()?;
        let mut solids = Solids::new(&device, &queue, true);
        let mesh = solids.add_mesh(&device, &queue, &box_mesh([255; 4]))?;
        let block = |at: V3, [x, y, z]: V3| Solid {
            mesh,
            wears: None,
            stands: Stands {
                ways: [[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]],
                at,
            },
            tint: [1.0; 3],
            hooks: None,
            shades: true,
            picked: false,
            stays_out: false,
        };
        let all = vec![
            block([0.0, -1.0, 0.0], [40.0, 1.0, 40.0]),
            block([1.0, 0.0, 0.0], [0.4, 3.0, 0.4]),
        ];
        let target = Target::new(&device, SIZE);
        // Straight down on it.
        let eye = Eye::looking([0.0, 12.0, 0.0], 0.0, -89.9, Width::Angle(60.0));
        Some(Self {
            device,
            queue,
            solids,
            target,
            eye,
            all,
        })
    }

    fn draw(&mut self, lamps: Vec<Lamp>) -> Vec<u8> {
        let scene = Scene {
            eye: self.eye,
            day: Day {
                sun_bright: 0.0,
                top: [0.0; 3],
                foot: [0.0; 3],
                ground: [0.0; 3],
                fog: None,
                ..Day::default()
            },
            behind: None,
            grid: None,
            outline: ([0.0; 3], 0.0),
            plain: false,
            dry: [None; crate::solid::MOST_DRY],
            time: 0.0,
            under: None,
        };
        self.solids.light(lamps);
        let (device, queue) = (&self.device, &self.queue);
        self.solids
            .draw(device, queue, &self.target, &scene, &self.all, &[]);
        read(device, queue, &self.target)
    }

    /// How bright the floor is at `at`, seen from above.
    fn there(&self, pixels: &[u8], at: V3) -> [u8; 3] {
        let ([x, y], _) = self.eye.to_pixel(at, SIZE).unwrap();
        let n = 4 * (y as usize * SIZE[0] as usize + x as usize);
        [pixels[n], pixels[n + 1], pixels[n + 2]]
    }
}

#[test]
fn a_lamp_lights_whats_near_and_a_post_throws_a_shadow() {
    let Some(mut room) = Room::new() else {
        return;
    };
    let _ = FORMAT;
    let dark = room.draw(Vec::new());
    assert!(room.there(&dark, [-1.0, 0.0, 0.0])[0] < 8);
    let lit = room.draw(vec![lamp([0.0, 1.0, 0.0])]);
    let near = room.there(&lit, [-1.0, 0.0, 0.0]);
    assert!(near[0] > 150 && near[0] > near[2], "warm: {near:?}");
    let far = room.there(&lit, [-5.0, 0.0, 0.0]);
    assert!(far[0] < near[0], "{far:?}");
    let behind = room.there(&lit, [2.5, 0.0, 0.0]);
    let beside = room.there(&lit, [-2.5, 0.0, 0.0]);
    assert!(
        behind[0] < 20 && beside[0] > 80,
        "behind the post: {behind:?}, and as far off: {beside:?}"
    );
    // With no shadow it's as bright as anywhere.
    let through = room.draw(vec![Lamp {
        shades: false,
        ..lamp([0.0, 1.0, 0.0])
    }]);
    assert!(room.there(&through, [2.5, 0.0, 0.0])[0] > 80);
}

#[test]
fn a_cone_lights_only_whats_in_it() {
    let Some(mut room) = Room::new() else {
        return;
    };
    let cone = Lamp {
        cone: Some(([0.0, -1.0, 0.0], 60.0, 0.2)),
        ..lamp([-2.0, 3.0, 0.0])
    };
    let lit = room.draw(vec![cone]);
    assert!(room.there(&lit, [-2.0, 0.0, 0.0])[0] > 100);
    assert!(room.there(&lit, [-2.0, 0.0, 2.5])[0] < 8);
    let aside = Lamp {
        cone: Some(([0.0, -0.7, 0.7], 60.0, 0.2)),
        ..cone
    };
    let lit = room.draw(vec![aside]);
    assert!(room.there(&lit, [-2.0, 0.0, 3.0])[0] > 60);
    assert!(room.there(&lit, [-2.0, 0.0, 0.0])[0] < 8);
}

#[test]
fn many_lamps_each_light_their_own_place() {
    let Some(mut room) = Room::new() else {
        return;
    };
    let mut all = Vec::new();
    for x in 0..12 {
        for z in 0..12 {
            all.push(Lamp {
                name: x * 12 + z,
                reach: 0.8,
                bright: 1.0,
                ..lamp([x as f32 - 5.5, 0.5, z as f32 - 5.5])
            });
        }
    }
    let lit = room.draw(all);
    // The nearest of them, to where it's seen from: some of so many are left out.
    for x in [-3.5, -0.5, 2.5] {
        let under = room.there(&lit, [x, 0.0, 0.5])[0];
        assert!(under > 100, "{x}: {under}");
    }
}

#[test]
fn a_lamp_keeps_its_shadows_till_something_moves() {
    let mut kept = Kept::default();
    let of = |what: &str| {
        let mut print = Print::default();
        print.add(what.as_bytes());
        print
    };
    let (one, two) = (
        lamp([0.0; 3]),
        Lamp {
            name: 2,
            ..lamp([1.0; 3])
        },
    );
    let cone = Lamp {
        name: 3,
        cone: Some(([0.0, -1.0, 0.0], 60.0, 0.2)),
        ..one
    };
    let first = kept.places([&one, &two, &cone].into_iter());
    assert_eq!(first, [Some(0), Some(6), Some(63)]);
    assert!(kept.is_old(6, of("a post")));
    assert!(!kept.is_old(6, of("a post")));
    assert!(kept.is_old(6, of("a post that moved")));
    // Whichever's nearer now, and with one gone.
    assert_eq!(kept.places([&cone, &two].into_iter()), [Some(63), Some(6)]);
    assert!(!kept.is_old(6, of("a post that moved")));
    // One that was out of sight for a while.
    kept.places([&two].into_iter());
    assert_eq!(kept.places([&one, &two].into_iter()), [Some(0), Some(6)]);
    // More than there's room for.
    let many: Vec<Lamp> = (10..30).map(|name| Lamp { name, ..one }).collect();
    let places = kept.places(many.iter());
    assert_eq!(places.iter().flatten().count(), MOST_TILES / 6);
}

#[test]
fn a_shape_made_anew_throws_its_own_shadow() {
    let Some(mut room) = Room::new() else {
        return;
    };
    let post = {
        let (device, queue) = (&room.device, &room.queue);
        room.solids.add_mesh(device, queue, &box_mesh([255; 4]))
    };
    let post = post.unwrap();
    room.all[1].mesh = post;
    let one = vec![lamp([0.0, 1.0, 0.0])];
    let lit = room.draw(one.clone());
    let behind = [2.5, 0.0, 0.0];
    assert!(room.there(&lit, behind)[0] < 20);
    // As ground that's dug is: taken off the card, and another put there.
    room.solids.forget(post);
    let mut low = box_mesh([255; 4]);
    for corner in &mut low.corners {
        corner.at[1] *= 0.02;
    }
    let low = {
        let (device, queue) = (&room.device, &room.queue);
        room.solids.add_mesh(device, queue, &low)
    };
    room.all[1].mesh = low.unwrap();
    let lit = room.draw(one);
    let now = room.there(&lit, behind);
    assert!(now[0] > 80, "{now:?}");
}

#[test]
fn every_cell_a_lamps_ball_is_in_knows_it() {
    let eye = Eye::looking([1.0, 2.0, 3.0], 30.0, -10.0, Width::Angle(70.0));
    let own = Lamp {
        reach: 3.0,
        ..lamp([4.0, 1.0, 9.0])
    };
    let mut cells = Box::new(Cells::zeroed());
    put_in_cells(&mut cells, 40, &own, &eye, 16.0 / 9.0);
    let size = [1600, 900];
    let steps = CELLS[2] as f32 / (CELLS_TO / CELLS_FROM).ln();
    let mut seen = 0;
    for n in 0..4000 {
        let (a, b, c) = (n as f32 * 0.7, n as f32 * 1.3, (n % 100) as f32 / 100.0);
        let way = [a.sin() * b.cos(), b.sin(), a.cos() * b.cos()];
        let at = along(own.at, way, own.reach * c);
        let Some(([x, y], away)) = eye.to_pixel(at, size) else {
            continue;
        };
        if !(0.0..1600.0).contains(&x) || !(0.0..900.0).contains(&y) || away <= 0.0 {
            continue;
        }
        let away = dot(eye.ways[2], along(at, eye.at, -1.0));
        let slice = ((away / CELLS_FROM).ln() * steps).floor().clamp(0.0, 23.0) as usize;
        let cell = (slice * 9 + (y / 100.0) as usize) * 16 + (x / 100.0) as usize;
        assert!(cells[cell][1] & (1 << 8) != 0, "{at:?} in {cell}");
        seen += 1;
    }
    assert!(seen > 500, "{seen}");
    let has: usize = cells.iter().filter(|cell| cell[1] != 0).count();
    assert!(has < cells.len() / 4, "and few others: {has}");
}
