//! Water with waves in a 3D level's view: its surface laid out in cells, small
//! ones by the eye and wider ones far off, as high as the physics has it.

use super::view3d::WITHIN;
use eframe::egui_wgpu;
use game::areas::What;
use game::areas3::{Area3, Sea3};
use game::in3d::{Place3, V3, along, length};
use game::kinds::Kind;
use game::world::{EntityId, World};
use render::solid::{Corner, MOST_DRY, Mesh, MeshId, Shows, Skin, SkinId, Solids, Stands, Water};
use std::collections::BTreeMap;

/// How many lines a surface is laid out in, at most, each way.
const MOST_LINES: usize = 72;
/// How many cells the main waves are drawn in, from top to top, by the eye.
const FINE: f32 = 14.0;
/// How wide the cells of calm water that's stirred are, in metres.
const RIPPLED: f32 = 0.25;
/// How much wider each cell is than the one nearer the eye.
const WIDER: f32 = 1.07;

/// The surfaces of the level's water that has waves, on the graphics card.
#[derive(Debug, Default)]
pub(super) struct Waters {
    kept: BTreeMap<EntityId, Laid>,
    /// How each kind of water there is looks, by its numbers.
    skins: Vec<([f32; 3], SkinId)>,
}

/// One of them, and what it was laid out from.
#[derive(Debug)]
struct Laid {
    from: From3,
    mesh: Option<MeshId>,
}

/// What a surface is laid out from: its area, where it stands, the eye, and when.
type From3 = (Area3, Place3, V3, f64);

/// The dry rooms of the level nearest to `eye`: its tanks, that other water
/// doesn't come into.
pub(super) fn dry_rooms(
    world: &World,
    place_of: impl Fn(EntityId) -> Option<Place3>,
    eye: V3,
) -> [Option<Stands>; MOST_DRY] {
    let all = world.having(Kind::Area3).into_iter().filter_map(|id| {
        let area = world.in3d(id)?.area.as_deref()?;
        let place = place_of(id).filter(|_| area.full.is_some() && !world.hidden(id))?;
        area.tank(&place)?;
        let [w, h, d] = area.size.map(|v| 0.5 * v * place.size);
        let turn = &place.turn.0;
        let half = [w, h, d];
        Some(Stands {
            ways: [0, 1, 2].map(|n| turn[n].map(|v| v * half[n])),
            at: along(place.at, turn[1], h),
        })
    });
    let mut all: Vec<Stands> = all.collect();
    let far = |s: &Stands| length(along(s.at, eye, -1.0));
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let mut rooms = [None; MOST_DRY];
    for (room, stands) in rooms.iter_mut().zip(all) {
        *room = Some(stands);
    }
    rooms
}

impl Waters {
    /// Whether the level has any water.
    pub(super) fn is_any(&self) -> bool {
        !self.skins.is_empty()
    }

    /// How the water `area` looks.
    pub(super) fn skin(&self, area: &Area3) -> Option<SkinId> {
        let how = how(area);
        let same = |(own, _): &&([f32; 3], SkinId)| *own == how;
        self.skins.iter().find(same).map(|(_, skin)| *skin)
    }

    /// Has a skin for each kind of water in the level, and no others: whether any
    /// changed.
    fn keep_skins(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        world: &World,
    ) -> bool {
        let all = world.having(Kind::Area3).into_iter();
        let areas = all.filter_map(|id| world.in3d(id)?.area.as_deref());
        let wanted: Vec<[f32; 3]> = areas.filter(|a| a.does == What::Water).map(how).collect();
        let before = self.skins.len();
        self.skins.retain(|(how, skin)| {
            let stays = wanted.contains(how);
            if !stays {
                solids.forget_skin(*skin);
            }
            stays
        });
        let mut any = self.skins.len() != before;
        for how in wanted {
            if self.skins.iter().any(|(own, _)| *own == how) {
                continue;
            }
            let [clear, foam, ripples] = how;
            let water = Water {
                clear,
                foam,
                ripples,
            };
            let skin = Skin {
                both_sides: true,
                water: Some(water),
                ..Skin::default()
            };
            let skin = solids.add_skin(&gpu.device, &gpu.queue, &skin);
            self.skins.push((how, skin));
            any = true;
        }
        any
    }

    /// The surface of the water `id` is, for one with waves.
    pub(super) fn of(&self, id: EntityId) -> Option<MeshId> {
        self.kept.get(&id)?.mesh
    }

    /// Lays every surface with waves that `shows` out as it is now, `late` seconds
    /// ago, seen from `eye`, unless it is: whether any changed.
    pub(super) fn follow(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        world: &World,
        place_of: impl Fn(EntityId) -> Option<Place3>,
        (eye, late, shows): (V3, f32, &Shows<'_>),
    ) -> bool {
        let mut any = self.keep_skins(gpu, solids, world);
        let mut had = std::mem::take(&mut self.kept);
        for id in world.having(Kind::Area3) {
            let area = world.in3d(id).and_then(|is| is.area.as_deref());
            let Some((area, sea)) = area.zip(world.sea3(id, late)) else {
                continue;
            };
            let is_stirred = sea.is_stirred();
            let Some(place) = place_of(id).filter(|_| is_stirred || area.full.is_some()) else {
                continue;
            };
            let was = had.remove(&id);
            let half = area.size.map(|v| 0.5 * v * place.size);
            let middle = along(place.at, place.turn.0[1], half[1]);
            // Lying still, a tank's looks the same from anywhere, at any time.
            let (by, now) = if is_stirred {
                (eye, sea.now())
            } else {
                ([0.0; 3], 0.0)
            };
            let is_same = |was: &Laid| {
                let (of, stood, from, when) = &was.from;
                (*from, *when) == (by, now) && *stood == place && of == area
            };
            let is_seen = shows.may_show(middle, length(half) + sea.highest());
            if was.as_ref().is_some_and(is_same) || !is_seen {
                self.kept.extend(was.map(|was| (id, was)));
                continue;
            }
            any = true;
            let cell = if area.waves > 0.0 {
                (area.long * place.size / FINE).min(4.0 * RIPPLED)
            } else {
                RIPPLED
            };
            let is_upright = place.turn.0[1][1] > 0.999;
            let laid = if area.full.is_some() && !(is_upright && is_stirred) {
                in_tank(area, &place)
            } else {
                laid_out(&sea, &place, area.size, (eye, cell))
            };
            let mesh = match was.and_then(|was| was.mesh) {
                Some(old) => solids.change_mesh(&gpu.device, &gpu.queue, old, &laid),
                None => solids.add_mesh(&gpu.device, &gpu.queue, &laid),
            };
            let from = (area.clone(), place, by, now);
            self.kept.insert(id, Laid { from, mesh });
        }
        for mesh in had.into_values().filter_map(|gone| gone.mesh) {
            any = true;
            solids.forget(mesh);
        }
        any
    }
}

/// The numbers of how `area`'s water looks.
fn how(area: &Area3) -> [f32; 3] {
    [area.clear, area.foam, area.ripples]
}

/// Where the lines from `-half` to `half` go: `cell` apart by `eye`, and wider
/// farther off.
fn lines(half: f32, eye: f32, cell: f32) -> Vec<f32> {
    let from = eye.clamp(-half, half);
    // On the same places as the eye moves, or the waves would shiver.
    let from = ((from / cell).round() * cell).clamp(-half, half);
    let each = MOST_LINES / 2 - 2;
    let out = |far: f32| {
        // Wide enough to get there in as many as there may be.
        let mut wider = WIDER;
        let reaches = |wider: f32| cell * (wider.powi(each as i32) - 1.0) / (wider - 1.0);
        while reaches(wider) < far && wider < 4.0 {
            wider *= 1.02;
        }
        let (mut at, mut by) = (0.0, cell);
        let mut all = Vec::new();
        while at + by < far && all.len() < each {
            at += by;
            by *= wider;
            all.push(at);
        }
        if far > 0.0 {
            all.push(far);
        }
        all
    };
    let mut all: Vec<f32> = out(from + half)
        .into_iter()
        .rev()
        .map(|v| from - v)
        .collect();
    all.push(from);
    all.extend(out(half - from).into_iter().map(|v| from + v));
    all
}

/// The water of the tank `area` is at `place`, however that's turned.
fn in_tank(area: &Area3, place: &Place3) -> Mesh {
    let mut mesh = Mesh::default();
    for (corners, out) in area.water_skin(place, WITHIN) {
        let first = mesh.corners.len() as u32;
        mesh.corners.extend(corners.map(|at| Corner {
            at,
            out,
            colour: [255; 4],
            on: [0.0; 2],
        }));
        mesh.triangles.push([first, first + 1, first + 2]);
    }
    mesh
}

/// The water of `sea`, a room `size` big standing at `place`: its surface,
/// sides and foot, from that place.
fn laid_out(sea: &Sea3, place: &Place3, size: V3, (eye, cell): (V3, f32)) -> Mesh {
    let [w, h, d] = size.map(|v| v * place.size);
    let own = place.into_own(eye).map(|v| v * place.size);
    // A hair within its room, or it would flicker with the walls and the floor.
    let half = |v: f32| (0.5 * v - WITHIN).max(WITHIN);
    let across = lines(half(w), own[0], cell);
    let ahead = lines(half(d), own[2], cell);
    let flat = |x: f32, y: f32, z: f32| {
        let turn = &place.turn.0;
        along(along(turn[0].map(|v| v * x), turn[1], y), turn[2], z)
    };
    let mut mesh = Mesh::default();
    let mut add = |at: V3, out: V3| {
        mesh.corners.push(Corner {
            at,
            out,
            colour: [255; 4],
            on: [0.0; 2],
        });
        mesh.corners.len() as u32 - 1
    };
    let mut triangles = Vec::new();
    // The corners of its top, straight up from where they are when it's calm.
    let from = along(place.at, flat(0.0, h, 0.0), 1.0);
    let ways = [place.turn.0[0], place.turn.0[2]];
    let highs = sea.laid(from, ways, [&across, &ahead]);
    let mut tops = Vec::with_capacity(highs.len());
    let places = ahead
        .iter()
        .flat_map(|z| across.iter().map(move |x| (*x, *z)));
    for ((x, z), (high, out)) in places.zip(highs) {
        let calm = flat(x, h, z);
        let at = [calm[0], (high - place.at[1]).max(0.0), calm[2]];
        tops.push((add(at, out), at));
    }
    let wide = across.len();
    for z in 1..ahead.len() {
        for x in 1..wide {
            let at = |x: usize, z: usize| tops[z * wide + x].0;
            let [a, b, c, e] = [at(x - 1, z - 1), at(x, z - 1), at(x, z), at(x - 1, z)];
            triangles.extend([[a, e, c], [a, c, b]]);
        }
    }
    // Its four sides, down to its foot, and that.
    let (last_x, last_z) = (wide - 1, ahead.len() - 1);
    let top = |x: usize, z: usize| {
        (
            tops[z * wide + x].1,
            flat(across[x], 2.0 * WITHIN, ahead[z]),
        )
    };
    let mut side = |ends: Vec<(V3, V3)>, out: V3| {
        let mut was: Option<[u32; 2]> = None;
        for (high, low) in ends {
            let now = [add(high, out), add(low, out)];
            if let Some([a, b]) = was {
                triangles.extend([[a, now[0], now[1]], [a, now[1], b]]);
            }
            was = Some(now);
        }
    };
    let [right, _, forward] = place.turn.0;
    let back = |v: V3| v.map(|v| -v);
    side((0..wide).map(|x| top(x, 0)).collect(), back(forward));
    side((0..wide).rev().map(|x| top(x, last_z)).collect(), forward);
    side(
        (0..ahead.len()).rev().map(|z| top(0, z)).collect(),
        back(right),
    );
    side((0..ahead.len()).map(|z| top(last_x, z)).collect(), right);
    let foot = [(0, 0), (last_x, 0), (last_x, last_z), (0, last_z)];
    let down = back(place.turn.0[1]);
    let [a, b, c, e] = foot.map(|(x, z)| add(top(x, z).1, down));
    triangles.extend([[a, b, c], [a, c, e]]);
    mesh.triangles = triangles;
    mesh
}

#[cfg(test)]
#[path = "water3d_tests.rs"]
mod tests;
