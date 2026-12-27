//! A small picture of a model, for a list of files: drawn a dot at a time, with
//! no graphics card.

use crate::model::{Model, V3, cross, dot, less, unit};
use crate::shell::Shell;

/// The way it's looked: at its front, which looks forward, from its right and
/// from above.
const TOWARDS: V3 = [-0.55, -0.45, -0.8];
/// Where the light comes from.
const LIGHT: V3 = [0.7, 0.8, 0.2];
/// How many lines are looked along for each dot, each way.
const FINE: usize = 2;

/// `model`, whose triangles are `shell`'s, in a picture `side` dots each way:
/// red, green, blue and how solid.
pub fn portrait(model: &Model, shell: &Shell, side: usize) -> Vec<u8> {
    let ahead = unit(TOWARDS);
    let right = unit(cross([0.0, 1.0, 0.0], ahead));
    let up = cross(ahead, right);
    let light = unit(LIGHT);
    let [low, high] = shell.bounds();
    let middle = [0, 1, 2].map(|n| (low[n] + high[n]) / 2.0);
    // As big as its box looks from there.
    let half = less(high, low).map(|v| v / 2.0);
    let looks = |way: V3| (0..3).map(|n| (way[n] * half[n]).abs()).sum::<f32>();
    let reach = looks(right).max(looks(up)).max(1.0e-6) * 1.04;
    let far = looks(ahead) + reach;
    // Which part each triangle is of.
    let mut firsts = Vec::with_capacity(model.parts.len());
    let mut count = 0;
    for part in &model.parts {
        firsts.push(count);
        count += part.triangles.len() as u32;
    }
    let colour_of = |from: V3| -> Option<[f32; 3]> {
        let met = shell.meets(from, ahead)?;
        let part = firsts
            .partition_point(|first| *first <= met.which)
            .checked_sub(1)?;
        let triangle = (met.which - firsts[part]) as usize;
        let part = &model.parts[part];
        let three = part.triangles[triangle].map(|n| &part.corners[n as usize]);
        let at = [0, 1, 2].map(|n| from[n] + ahead[n] * met.far);
        // How much of each corner there is there.
        let area = dot(met.out, met.out).max(1.0e-30);
        let share = |a: usize, b: usize| {
            let (a, b) = (less(three[a].at, at), less(three[b].at, at));
            (dot(cross(a, b), met.out) / area).clamp(0.0, 1.0)
        };
        let shares = [share(1, 2), share(2, 0), share(0, 1)];
        let mix = |of: &dyn Fn(usize) -> f32| (0..3).map(|n| of(n) * shares[n]).sum::<f32>();
        let on = [0, 1].map(|m| mix(&|n| three[n].on[m]));
        let out = unit([0, 1, 2].map(|m| mix(&|n| three[n].out[m])));
        let own = [0, 1, 2].map(|m| mix(&|n| f32::from(three[n].colour[m]) / 255.0));
        let material = model.materials.get(part.material)?;
        let [r, g, b, _] = material.colour;
        let skin = colour_on(model, material.picture, [r, g, b], on);
        let glow = colour_on(model, material.glow_picture, material.glow, on);
        let lit = 0.45 + 0.65 * dot(out, light).max(0.0);
        Some([0, 1, 2].map(|n| (skin[n] * own[n] * lit + glow[n]).min(1.0)))
    };
    let mut picture = Vec::with_capacity(4 * side * side);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0.0; 3];
            let mut hits = 0;
            for fine in 0..FINE * FINE {
                let dots = (side * FINE) as f32;
                let across = ((x * FINE + fine % FINE) as f32 + 0.5) / dots * 2.0 - 1.0;
                let high = 1.0 - ((y * FINE + fine / FINE) as f32 + 0.5) / dots * 2.0;
                let from = [0, 1, 2].map(|n| {
                    middle[n] + (right[n] * across + up[n] * high) * reach - ahead[n] * far
                });
                if let Some(colour) = colour_of(from) {
                    hits += 1;
                    for (sum, v) in sum.iter_mut().zip(colour) {
                        *sum += v;
                    }
                }
            }
            let [r, g, b] = sum.map(|v| (v / hits.max(1) as f32 * 255.0).round() as u8);
            picture.extend([r, g, b, (hits * 255 / (FINE * FINE)) as u8]);
        }
    }
    picture
}

/// `[r, g, b]` as it is at a place on the picture numbered `which`.
fn colour_on(model: &Model, which: Option<usize>, [r, g, b]: V3, on: [f32; 2]) -> V3 {
    let Some(picture) = which.and_then(|n| model.pictures.get(n)) else {
        return [r, g, b];
    };
    let [x, y] = [0, 1].map(|n| {
        let side = picture.size[n] as f32;
        let at = (on[n] - on[n].floor()) * side;
        (at as u32).min(picture.size[n].saturating_sub(1)) as usize
    });
    let at = 4 * (y * picture.size[0] as usize + x);
    let dot = |n: usize| f32::from(picture.pixels.get(at + n).copied().unwrap_or(255)) / 255.0;
    [r * dot(0), g * dot(1), b * dot(2)]
}
