//! Lamps in a 3D level: which of them each part of the picture's lit by, and the
//! pictures each has of what's round it, that its shadows are read from.

use crate::eye::{Eye, V3, Width, along, cross, dot, unit};
use bytemuck::{Pod, Zeroable};

/// How many lamps light one picture at most: the drawing program counts on it too,
/// as on the rest here.
pub const MOST_LAMPS: usize = 128;
/// The picture's cut into so many cells across, down and away, each knowing its
/// lamps.
const CELLS: [usize; 3] = [16, 9, 24];
/// Where the first cells end, and where the last begin, in metres from the eye.
const CELLS_FROM: f32 = 0.5;
const CELLS_TO: f32 = 200.0;
/// How many pictures of what's round lamps there are, each way.
const TILES: u32 = 8;
/// How many in all.
pub(crate) const MOST_TILES: usize = (TILES * TILES) as usize;
/// The nearest thing a lamp throws a shadow of, in metres.
const NEAR: f32 = 0.05;
/// The widest cone, in degrees all across.
pub(crate) const WIDEST: f32 = 170.0;
/// The ways a round lamp looks, and what's up in each.
const FACES: [(V3, V3); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
];

/// A lamp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    /// Its own number: a lamp of the same one keeps its shadows from picture to
    /// picture.
    pub name: u64,
    /// Where it is.
    pub at: V3,
    /// Its colour, as it's written.
    pub colour: [f32; 3],
    /// How bright it is a metre off, where the sun's about 2.
    pub bright: f32,
    /// How far its light goes, in metres.
    pub reach: f32,
    /// The way it shines, one unit long, how wide its cone is across, in degrees,
    /// and how much of that is its soft edge, from 0 to 1: none for all round.
    pub cone: Option<(V3, f32, f32)>,
    /// What's in its way throws a shadow.
    pub shades: bool,
}

/// A lamp as the drawing program has it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Lit {
    /// Where, and how far it reaches.
    at: [f32; 4],
    /// Its light, and its first picture: under 0 for none.
    light: [f32; 4],
    /// The way it shines, and the cosine of half its cone.
    way: [f32; 4],
    /// One over how much of that is the soft edge, 1 for a cone, and how wide a dot
    /// of its pictures is a metre off.
    more: [f32; 4],
}

/// All the drawing program knows of the lamps but which cells they're in.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Lamps {
    /// How many there are; how the cells away go; and 1 for a flat view, where
    /// each lamp's in every cell.
    head: [f32; 4],
    /// How wide and high the picture is, in dots, and a picture's share of all of
    /// them with a dot's.
    size: [f32; 4],
    all: [Lit; MOST_LAMPS],
    faces: [[[f32; 4]; 4]; MOST_TILES],
}

/// Which lamps each cell has, a bit each.
type Cells = [[u32; 4]; CELLS[0] * CELLS[1] * CELLS[2]];

/// One of a lamp's pictures to be drawn: which it is, and what it sees.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tile {
    pub(crate) n: usize,
    /// From the world to it, four columns.
    pub(crate) clip: [[f32; 4]; 4],
    /// Its sides, each a way in and how far along it.
    pub(crate) sides: Vec<(V3, f32)>,
}

/// Whose pictures are where, from one picture to the next.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The lamp each is of.
    whose: Vec<Option<u64>>,
    /// What each was drawn of.
    drawn: Vec<u64>,
}

/// What lights a picture.
pub(crate) struct Lighting {
    lamps: Box<Lamps>,
    cells: Box<Cells>,
    pub(crate) tiles: Vec<(Lamp, Vec<Tile>)>,
}

/// A number made from all that's added to it: another for anything else.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Print([u64; 2]);

impl Default for Print {
    fn default() -> Self {
        Self([0x9E37_79B9_7F4A_7C15, 0xC2B2_AE3D_27D4_EB4F])
    }
}

impl Print {
    /// Both halves of `a` times `b` together.
    fn mixed(a: u64, b: u64) -> u64 {
        let all = u128::from(a) * u128::from(b);
        (all as u64) ^ (all >> 64) as u64
    }

    /// `bytes` come next.
    pub(crate) fn add(&mut self, bytes: &[u8]) {
        let [a, b] = &mut self.0;
        for part in bytes.chunks(16) {
            let mut all = [0; 16];
            all[..part.len()].copy_from_slice(part);
            let all = u128::from_le_bytes(all);
            let mixed = Self::mixed(*a ^ all as u64, *b ^ (all >> 64) as u64);
            // Turned, so nothing that comes to 0 forgets what came before it.
            *b = b.rotate_left(23).wrapping_add(mixed);
            *a = mixed ^ a.rotate_left(29);
        }
        *b = b.wrapping_add(bytes.len() as u64);
    }

    /// The number: never 0, which is for none.
    pub(crate) fn done(self) -> u64 {
        let [a, b] = self.0;
        Self::mixed(a ^ 0xA076_1D64_78BD_642F, b ^ 0xE703_7ED1_A0B4_28DB).max(1)
    }
}

impl Lamp {
    /// Whether its light may get to a ball `round` at `at`.
    pub(crate) fn reaches(&self, at: V3, round: f32) -> bool {
        let by = along(at, self.at, -1.0);
        let far = self.reach + round;
        dot(by, by) < far * far
    }
}

impl Lighting {
    pub(crate) fn lamps(&self) -> &[u8] {
        bytemuck::bytes_of(&*self.lamps)
    }

    pub(crate) fn cells(&self) -> &[u8] {
        bytemuck::cast_slice(&*self.cells)
    }

    /// How big each of those is on the card.
    pub(crate) const SIZES: [u64; 2] = [
        std::mem::size_of::<Lamps>() as u64,
        std::mem::size_of::<Cells>() as u64,
    ];

    /// That of `lamps` seen from `eye` in a picture `size` big, the pictures each
    /// has being `dots` wide and kept as `kept` says.
    pub(crate) fn over(
        lamps: &[Lamp],
        eye: &Eye,
        sides: &[(V3, f32)],
        size: [u32; 2],
        dots: u32,
        kept: &mut Kept,
    ) -> Self {
        let mut seen: Vec<(&Lamp, f32)> = lamps
            .iter()
            .filter(|lamp| lamp.bright > 0.0 && lamp.reach > 0.0)
            .filter(|lamp| {
                let far = |(way, off): &(V3, f32)| dot(*way, lamp.at) + off;
                sides.iter().all(|side| far(side) >= -lamp.reach)
            })
            .map(|lamp| {
                let by = along(lamp.at, eye.at, -1.0);
                (lamp, dot(by, by).sqrt() / lamp.reach)
            })
            .collect();
        // Those that light most of what's near, first.
        seen.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.name.cmp(&b.0.name)));
        seen.truncate(MOST_LAMPS);
        let places = kept.places(seen.iter().map(|(lamp, _)| *lamp));
        let is_flat = matches!(eye.width, Width::Flat(_));
        let mut made = Self {
            lamps: Box::new(Lamps::zeroed()),
            cells: Box::new(Cells::zeroed()),
            tiles: Vec::new(),
        };
        let steps = CELLS[2] as f32 / (CELLS_TO / CELLS_FROM).ln();
        let flat = if is_flat { 1.0 } else { 0.0 };
        made.lamps.head = [seen.len() as f32, CELLS_FROM, steps, flat];
        let [w, h] = size.map(|n| n.max(1) as f32);
        made.lamps.size = [w, h, 1.0 / TILES as f32, 1.0 / (TILES * dots) as f32];
        for (n, ((lamp, _), first)) in seen.iter().zip(places).enumerate() {
            let [r, g, b, _] = crate::solid::light(lamp.colour, lamp.bright);
            let angle = lamp
                .cone
                .map_or(90.0, |(_, wide, _)| wide.clamp(1.0, WIDEST));
            let half = (angle.to_radians() / 2.0).tan();
            let (way, outer, soft) = match lamp.cone {
                Some((way, wide, soft)) => {
                    let outer = wide.clamp(1.0, WIDEST).to_radians() / 2.0;
                    let inner = outer * (1.0 - soft.clamp(0.02, 1.0));
                    let by = 1.0 / (inner.cos() - outer.cos()).max(1.0e-4);
                    (unit(way, [0.0, -1.0, 0.0]), outer.cos(), by)
                }
                None => ([0.0; 3], -2.0, 1.0),
            };
            let four = |[x, y, z]: V3, w: f32| [x, y, z, w];
            made.lamps.all[n] = Lit {
                at: four(lamp.at, lamp.reach),
                light: [r, g, b, first.map_or(-1.0, |n| n as f32)],
                way: four(way, outer),
                more: [
                    soft,
                    if lamp.cone.is_some() { 1.0 } else { 0.0 },
                    2.0 * half / dots as f32,
                    0.0,
                ],
            };
            if let Some(first) = first {
                let tiles = tiles_of(lamp, first, dots);
                for tile in &tiles {
                    made.lamps.faces[tile.n] = tile.clip;
                }
                made.tiles.push((**lamp, tiles));
            }
            if !is_flat {
                put_in_cells(&mut made.cells, n, lamp, eye, w / h);
            }
        }
        made
    }
}

/// The pictures `lamp` has of what's round it, from the `first`.
fn tiles_of(lamp: &Lamp, first: usize, dots: u32) -> Vec<Tile> {
    let look = |n: usize, way: V3, up: V3, half: f32| {
        let side = unit(cross(up, way), [1.0, 0.0, 0.0]);
        let up = cross(way, side);
        let clip = clip_of(lamp, [side, up, way], half);
        let mut sides = Vec::with_capacity(5);
        for (across, by) in [(side, 1.0), (side, -1.0), (up, 1.0), (up, -1.0)] {
            // In from an edge.
            let inward = along(way.map(|v| v * half), across, by);
            let inward = unit(inward, way);
            sides.push((inward, -dot(inward, lamp.at)));
        }
        sides.push((way, -dot(way, lamp.at)));
        Tile {
            n: first + n,
            clip,
            sides,
        }
    };
    match lamp.cone {
        Some((way, wide, _)) => {
            let way = unit(way, [0.0, -1.0, 0.0]);
            let up = if way[1].abs() > 0.99 {
                [0.0, 0.0, 1.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let half = (wide.clamp(1.0, WIDEST).to_radians() / 2.0).tan();
            vec![look(0, way, up, half * 1.02)]
        }
        None => {
            // A little wider than a sixth, for dots read over an edge.
            let half = 1.0 + 4.0 / dots as f32;
            let all = FACES.iter().enumerate();
            all.map(|(n, (way, up))| look(n, *way, *up, half)).collect()
        }
    }
}

/// From the world to what a lamp sees `half` to each side a metre off, four
/// columns: near it 1, and 0 as far as it reaches.
fn clip_of(lamp: &Lamp, [side, up, way]: [V3; 3], half: f32) -> [[f32; 4]; 4] {
    let far = lamp.reach.max(2.0 * NEAR);
    let row = |along: V3, by: f32, add: f32| {
        let [x, y, z] = along.map(|v| v * by);
        [x, y, z, add - dot(along, lamp.at) * by]
    };
    // near / far apart, so depth is 1 at the near side and 0 at the far.
    let scale = NEAR / (NEAR - far);
    let rows = [
        row(side, 1.0 / half, 0.0),
        row(up, 1.0 / half, 0.0),
        row(way, scale, -scale * far),
        row(way, 1.0, 0.0),
    ];
    [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| rows[r][c]))
}

/// Marks the lamp `n` in each cell its light may get to.
fn put_in_cells(cells: &mut Cells, n: usize, lamp: &Lamp, eye: &Eye, wide: f32) {
    let Width::Angle(degrees) = eye.width else {
        return;
    };
    let high = (degrees.clamp(1.0, 170.0).to_radians() / 2.0).tan();
    let by = along(lamp.at, eye.at, -1.0);
    let [x, y, z] = [0, 1, 2].map(|n| dot(eye.ways[n], by));
    let reach = lamp.reach;
    let steps = CELLS[2] as f32 / (CELLS_TO / CELLS_FROM).ln();
    let edge = |slice: usize| CELLS_FROM * (slice as f32 / steps).exp();
    for slice in 0..CELLS[2] {
        // The first goes to the eye, and the last on for ever.
        let near = if slice == 0 { 0.01 } else { edge(slice) };
        let far = if slice + 1 == CELLS[2] {
            f32::MAX
        } else {
            edge(slice + 1)
        };
        if z + reach < near || z - reach > far {
            continue;
        }
        // How wide its ball is where it's widest in here.
        let off = (near - z).max(z - far).max(0.0);
        let round = (reach * reach - off * off).max(0.0).sqrt();
        let far = far.min(z + reach);
        let span = |at: f32, half: f32, count: usize| {
            let low = ((at - round) / (near * half)).min((at - round) / (far * half));
            let high = ((at + round) / (near * half)).max((at + round) / (far * half));
            let cell = |v: f32| (v.clamp(-1.0, 1.0) * 0.5 + 0.5) * count as f32;
            if low > 1.0 || high < -1.0 {
                return 0..0;
            }
            let last = (cell(high).ceil() as usize).clamp(1, count);
            (cell(low).floor() as usize).min(count - 1)..last
        };
        // Down the picture, where up is up in the world.
        for down in span(-y, high, CELLS[1]) {
            for across in span(x, high * wide, CELLS[0]) {
                let cell = &mut cells[(slice * CELLS[1] + down) * CELLS[0] + across];
                cell[n / 32] |= 1 << (n % 32);
            }
        }
    }
}

impl Kept {
    /// Where the pictures of each of `lamps`, the most important first, are: where
    /// they were, for those that had some, and a lamp that isn't among them keeps its
    /// own till they're needed. None for one with no shadows, or no room.
    fn places<'a>(&mut self, lamps: impl Iterator<Item = &'a Lamp>) -> Vec<Option<usize>> {
        self.whose.resize(MOST_TILES, None);
        self.drawn.resize(MOST_TILES, 0);
        let mut left = MOST_TILES;
        let needs = |lamp: &Lamp| if lamp.cone.is_some() { 1 } else { 6 };
        // Who has some this time, before any's given away.
        let all: Vec<(&Lamp, bool)> = lamps
            .map(|lamp| {
                let fits = lamp.shades && needs(lamp) <= left;
                if fits {
                    left -= needs(lamp);
                }
                (lamp, fits)
            })
            .collect();
        all.iter()
            .map(|(lamp, fits)| {
                if !fits {
                    return None;
                }
                let count = needs(lamp);
                let first = self.whose.iter().position(|w| *w == Some(lamp.name));
                let has = self.whose.iter().filter(|w| **w == Some(lamp.name)).count();
                if first.is_some() && has == count {
                    return first;
                }
                for whose in &mut self.whose {
                    if *whose == Some(lamp.name) {
                        *whose = None;
                    }
                }
                let room = |whose: &[Option<u64>]| {
                    let mut all = 0..=MOST_TILES - count;
                    let is_free = |n: &usize| whose[*n..n + count].iter().all(Option::is_none);
                    // Single ones from the end, not in the way of six together.
                    if count == 1 {
                        all.rfind(is_free)
                    } else {
                        all.find(is_free)
                    }
                };
                let free = room(&self.whose).or_else(|| {
                    // Those out of sight had theirs kept till now.
                    let is_kept = |name| all.iter().any(|(l, fits)| *fits && l.name == name);
                    let gone = self.whose.iter_mut();
                    gone.filter(|w| w.is_some_and(|name| !is_kept(name)))
                        .for_each(|w| *w = None);
                    room(&self.whose)
                })?;
                self.whose[free..free + count].fill(Some(lamp.name));
                self.drawn[free..free + count].fill(0);
                Some(free)
            })
            .collect()
    }

    /// Whether the picture `n` has to be drawn again for it to be of what `now` was
    /// made from, which it's then taken to be.
    pub(crate) fn is_old(&mut self, n: usize, now: Print) -> bool {
        let now = now.done();
        std::mem::replace(&mut self.drawn[n], now) != now
    }

    /// Where the picture `n` is among all of them, `dots` wide each.
    pub(crate) fn corner(n: usize, dots: u32) -> [u32; 2] {
        [n as u32 % TILES * dots, n as u32 / TILES * dots]
    }

    /// How wide all of them are together.
    pub(crate) fn wide(dots: u32) -> u32 {
        TILES * dots
    }
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
mod tests;
