//! Pictures made ready for a finished game: their see-through edges cut, and
//! those seen together put on shared sheets.

use super::settings::{KeptAs, Pictures};
use crate::library::{Entry, Library};
use crate::pictures::{self, OnSheet, Pixels, Sheet};
use pack::{Squeeze, Stored};
use render::{BORDER, InSheet};
use std::collections::HashMap;

/// The widest and tallest a picture is that shares a sheet: a bigger one has
/// its own.
const SHARES: u32 = 1024;
/// How big a sheet is, in pixels, before pictures of other levels start
/// another: they'd be loaded for nothing.
const ENOUGH: u64 = 2048 * 2048;

/// A picture, and what's known of it before it's put anywhere.
struct Waiting<'a> {
    entry: &'a Entry,
    id: &'a str,
    size: [u32; 2],
    kept: [u32; 4],
    is_smaller: bool,
    seen_with: u64,
}

/// What came of making the pictures ready.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Made {
    pub(crate) pictures: usize,
    pub(crate) sheets: usize,
}

/// Where a sheet's pictures go: its size, and the numbers of those on it, each
/// with its corner.
struct Plan {
    size: [u32; 2],
    is_smaller: bool,
    places: Vec<(usize, [u32; 2])>,
}

/// The pictures `entries` (each with a number the same for those seen
/// together) ready for the pack, one after another to `take`.
pub(crate) fn make(
    library: &Library,
    entries: &[(&Entry, u64)],
    settings: &Pictures,
    palettes: &[game::palettes::Palette],
    squeeze: Squeeze,
    take: &mut dyn FnMut(Stored) -> Result<(), String>,
) -> Result<Made, String> {
    let read = |entry: &Entry| {
        crate::editor::read_picture(&library.full_path(entry))
            .map_err(|why| format!("{} can't go in: {why}", entry.path))
    };
    let look = |(entry, seen_with): &(&'_ Entry, u64)| -> Result<_, String> {
        let picture = read(entry)?;
        let size = [picture.width(), picture.height()];
        let kept = if settings.trim {
            seen(&picture)
        } else {
            [0, 0, size[0], size[1]]
        };
        // A palette changes only its very colours, which a smaller picture
        // hasn't kept.
        let is_smaller = settings.is_smaller(&entry.path) && !changes(palettes, &picture);
        Ok((size, kept, is_smaller, *seen_with))
    };
    let mut waiting = Vec::new();
    for (made, (entry, _)) in super::in_order(entries, look).zip(entries) {
        let (size, kept, is_smaller, seen_with) = made?;
        waiting.push(Waiting {
            entry,
            id: entry.id.as_ref().map(|id| id.as_str()).unwrap_or_default(),
            size,
            kept,
            is_smaller,
            seen_with,
        });
    }
    let (plans, alone) = plan(&waiting, settings);
    let mut made = Made {
        pictures: waiting.len(),
        sheets: plans.len(),
    };
    let one = |n: &usize| -> Result<Stored, String> {
        let picture = &waiting[*n];
        let pixels = part(&read(picture.entry)?, picture.kept);
        let bytes = pictures::alone(picture.size, picture.kept, pixels);
        Ok(Stored::new(&picture.entry.path, bytes, Some(squeeze)))
    };
    for stored in super::in_order(&alone, one) {
        take(stored?)?;
    }
    for (n, plan) in plans.iter().enumerate() {
        let sheet = draw(plan, &waiting, &read)?;
        let name = pictures::sheet_name(n as u32);
        take(Stored::new(&name, sheet.write(), Some(squeeze)))?;
        for (at, (of, _)) in plan.places.iter().enumerate() {
            let bytes = pictures::on_sheet(n as u32, at as u32);
            take(Stored::new(&waiting[*of].entry.path, bytes, None))?;
        }
    }
    made.sheets = plans.len();
    Ok(made)
}

/// Whether one of `palettes` changes a colour of `picture`.
pub(super) fn changes(palettes: &[game::palettes::Palette], picture: &image::RgbaImage) -> bool {
    let from: std::collections::HashSet<[u8; 3]> = palettes
        .iter()
        .flat_map(|palette| palette.swaps.iter().map(|swap| swap.from))
        .collect();
    let is_one = |p: &image::Rgba<u8>| p[3] > 0 && from.contains(&[p[0], p[1], p[2]]);
    !from.is_empty() && picture.pixels().any(is_one)
}

/// About how many bytes the picture at `path` takes in a pack.
pub(super) fn room_of(
    path: &std::path::Path,
    trim: bool,
    is_smaller: bool,
    squeeze: Squeeze,
) -> Option<u64> {
    let picture = crate::editor::read_picture(path).ok()?;
    let kept = if trim {
        seen(&picture)
    } else {
        [0, 0, picture.width(), picture.height()]
    };
    if is_smaller {
        // Blocks squeeze to a little over half, whatever they show.
        return Some(u64::from(kept[2]) * u64::from(kept[3]) * 6 / 10);
    }
    Some(Stored::new("", part(&picture, kept), Some(squeeze)).long())
}

/// The part of `picture` that isn't see-through, and a pixel around it where
/// there is one, so a smooth picture's edge fades as it did: one pixel of a
/// picture with nothing in it.
fn seen(picture: &image::RgbaImage) -> [u32; 4] {
    let (w, h) = picture.dimensions();
    let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
    let row = w as usize * 4;
    for (y, line) in picture.as_raw().chunks_exact(row).enumerate() {
        let is_seen = |pixel: &[u8]| pixel[3] > 0;
        let Some(first) = line.chunks_exact(4).position(is_seen) else {
            continue;
        };
        let last = line.chunks_exact(4).rposition(is_seen).unwrap_or(first);
        left = left.min(first as u32);
        right = right.max(last as u32 + 1);
        top = top.min(y as u32);
        bottom = y as u32 + 1;
    }
    if right == 0 {
        return [0, 0, 1, 1];
    }
    let (left, top) = (left.saturating_sub(1), top.saturating_sub(1));
    let (right, bottom) = ((right + 1).min(w), (bottom + 1).min(h));
    [left, top, right - left, bottom - top]
}

/// The pixels of the part `kept` of `picture`.
fn part(picture: &image::RgbaImage, [left, top, wide, high]: [u32; 4]) -> Vec<u8> {
    image::imageops::crop_imm(picture, left, top, wide, high)
        .to_image()
        .into_raw()
}

/// The room a picture takes on a sheet, with its border: in blocks of 4, so
/// one kept smaller never shares a block with another.
fn room(picture: &Waiting<'_>) -> [u32; 2] {
    [picture.kept[2], picture.kept[3]].map(|side| (side + 2 * BORDER).next_multiple_of(4))
}

/// Which pictures go on which sheets, and which stay alone.
fn plan(waiting: &[Waiting<'_>], settings: &Pictures) -> (Vec<Plan>, Vec<usize>) {
    let mut plans = Vec::new();
    let mut alone = Vec::new();
    let mut shared: Vec<usize> = Vec::new();
    for (n, picture) in waiting.iter().enumerate() {
        let need = room(picture);
        let is_big = need[0].max(need[1]) > SHARES.min(settings.sheet);
        if settings.together && !is_big {
            shared.push(n);
        } else if picture.is_smaller || settings.together {
            // On a sheet of its own.
            plans.push(Plan {
                size: need,
                is_smaller: picture.is_smaller,
                places: vec![(n, [BORDER, BORDER])],
            });
        } else {
            alone.push(n);
        }
    }
    // Those seen in the same levels one after another, the levels with most
    // first; their paths keep it the same from one export to the next.
    let mut many: HashMap<u64, u64> = HashMap::new();
    let area = |n: &usize| {
        let [w, h] = room(&waiting[*n]);
        u64::from(w) * u64::from(h)
    };
    for n in &shared {
        *many.entry(waiting[*n].seen_with).or_default() += area(n);
    }
    shared.sort_by_key(|n| {
        let picture = &waiting[*n];
        let most_first = std::cmp::Reverse(many.get(&picture.seen_with).copied());
        (
            picture.is_smaller,
            most_first,
            picture.seen_with,
            &picture.entry.path,
        )
    });
    let mut start = 0;
    while start < shared.len() {
        let (is_smaller, first) = (
            waiting[shared[start]].is_smaller,
            waiting[shared[start]].seen_with,
        );
        let most = u64::from(settings.sheet) * u64::from(settings.sheet);
        let (mut end, mut taken) = (start, 0);
        while let Some(n) = shared.get(end) {
            let picture = &waiting[*n];
            let is_other = picture.seen_with != first && taken > ENOUGH;
            if picture.is_smaller != is_smaller || is_other || taken + area(n) > most {
                break;
            }
            taken += area(n);
            end += 1;
        }
        // Fewer, until they fit.
        let end = end.max(start + 1);
        let (mut many, packed) = {
            let mut many = end - start;
            loop {
                let rooms: Vec<[u32; 2]> = shared[start..start + many]
                    .iter()
                    .map(|n| room(&waiting[*n]))
                    .collect();
                if let Some(packed) = packed(&rooms, settings.sheet) {
                    break (many, Some(packed));
                }
                if many == 1 {
                    break (1, None);
                }
                many -= many.div_ceil(16);
            }
        };
        many = many.max(1);
        match packed {
            Some((size, corners)) => plans.push(Plan {
                size,
                is_smaller,
                places: shared[start..start + many]
                    .iter()
                    .zip(corners)
                    .map(|(n, [x, y])| (*n, [x + BORDER, y + BORDER]))
                    .collect(),
            }),
            None => alone.push(shared[start]),
        }
        start += many;
    }
    (plans, alone)
}

/// The smallest sheet no side longer than `most` that boxes of these `rooms`
/// fit on in rows, and each one's corner: none if they don't.
fn packed(rooms: &[[u32; 2]], most: u32) -> Option<([u32; 2], Vec<[u32; 2]>)> {
    let mut by_height: Vec<usize> = (0..rooms.len()).collect();
    by_height.sort_by_key(|n| (std::cmp::Reverse(rooms[*n]), *n));
    by_height.sort_by_key(|n| std::cmp::Reverse(rooms[*n][1]));
    let widest = rooms.iter().map(|r| r[0]).max()?;
    let area: u64 = rooms
        .iter()
        .map(|[w, h]| u64::from(*w) * u64::from(*h))
        .sum();
    let square = (area as f64).sqrt() as u32;
    // A little wider than square leaves room for rows that aren't full; one
    // of these is the smallest.
    let widths = [100, 105, 110, 120, 135, 150, 200]
        .map(|share| (square / 100 * share + square % 100).next_multiple_of(4));
    let mut best: Option<([u32; 2], Vec<[u32; 2]>)> = None;
    for width in widths.into_iter().chain([widest, most]) {
        let width = width.clamp(widest, most.max(widest));
        let mut corners = vec![[0, 0]; rooms.len()];
        let (mut x, mut y, mut tall, mut wide) = (0, 0, 0, 0);
        for n in &by_height {
            let [w, h] = rooms[*n];
            if x + w > width {
                (x, y, tall) = (0, y + tall, 0);
            }
            corners[*n] = [x, y];
            x += w;
            tall = tall.max(h);
            wide = wide.max(x);
        }
        let size = [wide, y + tall];
        let is_less = best.as_ref().is_none_or(|(best, _)| {
            u64::from(size[0]) * u64::from(size[1]) < u64::from(best[0]) * u64::from(best[1])
        });
        if size[0] <= most && size[1] <= most && is_less {
            best = Some((size, corners));
        }
    }
    best
}

/// Draws the sheet `plan` says.
fn draw(
    plan: &Plan,
    waiting: &[Waiting<'_>],
    read: &(impl Fn(&Entry) -> Result<image::RgbaImage, String> + Sync),
) -> Result<Sheet, String> {
    let [w, h] = plan.size;
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    let with_border = |(n, at): &(usize, [u32; 2])| -> Result<_, String> {
        let picture = &waiting[*n];
        let size = [picture.kept[2], picture.kept[3]];
        let pixels = render::with_border(size, &part(&read(picture.entry)?, picture.kept));
        Ok((size.map(|side| side + 2 * BORDER), *at, pixels))
    };
    for made in super::in_order(&plan.places, with_border) {
        let (size, at, padded) = made?;
        let row = size[0] as usize * 4;
        for (n, line) in padded.chunks_exact(row).enumerate() {
            let y = (at[1] - BORDER) as usize + n;
            let from = (y * w as usize + (at[0] - BORDER) as usize) * 4;
            pixels[from..from + row].copy_from_slice(line);
        }
    }
    let pictures = plan
        .places
        .iter()
        .map(|(n, at)| OnSheet {
            id: waiting[*n].id.to_string(),
            place: InSheet {
                size: waiting[*n].size,
                kept: waiting[*n].kept,
                at: *at,
            },
        })
        .collect();
    let pixels = if plan.is_smaller {
        Pixels::Smaller(smaller(&pixels, plan.size))
    } else {
        Pixels::Exact(pixels)
    };
    Ok(Sheet {
        size: plan.size,
        pictures,
        pixels,
    })
}

/// `pixels` in blocks a quarter as big, rows of them made on as many threads
/// as the computer has.
fn smaller(pixels: &[u8], [w, h]: [u32; 2]) -> Vec<u8> {
    let format = texpresso::Format::Bc3;
    let how = texpresso::Params {
        // A see-through pixel's colour isn't seen, so it counts for nothing.
        weigh_colour_by_alpha: true,
        ..texpresso::Params::default()
    };
    let rows: Vec<&[u8]> = pixels.chunks(w as usize * 4 * 64).collect();
    debug_assert_eq!(h % 4, 0);
    let made = |rows: &&[u8]| {
        let high = rows.len() / (w as usize * 4);
        let mut out = vec![0; format.compressed_size(w as usize, high)];
        format.compress(rows, w as usize, high, how, &mut out);
        out
    };
    super::in_order(&rows, made).flatten().collect()
}

impl Pictures {
    /// Whether the picture at `path` is kept smaller.
    pub(super) fn is_smaller(&self, path: &str) -> bool {
        match self.kept_as {
            KeptAs::Exact => false,
            KeptAs::Smaller => true,
            KeptAs::ByFolder => self.smaller_in.iter().any(|folder| {
                path.strip_prefix(folder.trim_end_matches('/'))
                    .is_some_and(|rest| rest.starts_with('/'))
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_cut_but_for_a_pixel() {
        let mut picture = image::RgbaImage::new(20, 10);
        assert_eq!(seen(&picture), [0, 0, 1, 1], "nothing's in it");
        picture.put_pixel(5, 3, image::Rgba([1, 2, 3, 4]));
        picture.put_pixel(8, 6, image::Rgba([1, 2, 3, 4]));
        assert_eq!(seen(&picture), [4, 2, 6, 6]);
        picture.put_pixel(0, 0, image::Rgba([0, 0, 0, 1]));
        picture.put_pixel(19, 9, image::Rgba([0, 0, 0, 1]));
        assert_eq!(seen(&picture), [0, 0, 20, 10]);
    }

    #[test]
    fn boxes_are_packed_close_and_never_over_each_other() {
        let mut x = 7u32;
        let rooms: Vec<[u32; 2]> = (0..300)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                [(x >> 16) % 30 * 4 + 8, (x >> 8) % 30 * 4 + 8]
            })
            .collect();
        let (size, corners) = packed(&rooms, 2048).unwrap();
        let mut taken = vec![false; (size[0] * size[1]) as usize];
        for ([w, h], [left, top]) in rooms.iter().zip(&corners) {
            assert!(left + w <= size[0] && top + h <= size[1]);
            for y in *top..top + h {
                for x in *left..left + w {
                    let place = &mut taken[(y * size[0] + x) as usize];
                    assert!(!std::mem::replace(place, true), "{x} {y} twice");
                }
            }
        }
        let full = taken.iter().filter(|t| **t).count() as f64 / taken.len() as f64;
        assert!(full > 0.85, "{full} of it is used");
        assert!(packed(&rooms, 256).is_none(), "too many for a small one");
        assert_eq!(packed(&[[12, 8]], 512), Some(([12, 8], vec![[0, 0]])));
    }
}
