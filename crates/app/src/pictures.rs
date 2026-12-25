//! Pictures as a finished game keeps them: their pixels as they are, ready
//! for the graphics card, without the see-through edges, alone or many on one
//! sheet. An export writes them (`export/pictures.rs`).

use render::{InSheet, SheetPixels};
use std::path::{Path, PathBuf};

/// What a picture kept alone, one on a sheet, and a sheet each start with. A
/// file that starts with none of them is a PNG.
const ALONE: &[u8; 8] = b"CASCPICT";
const ON_SHEET: &[u8; 8] = b"CASCPICS";
const SHEET: &[u8; 8] = b"CASCSHEE";

/// The largest sheet's file.
const MOST_SHEET: usize = 2 << 30;
/// The most a picture or a sheet has a side.
const MOST_SIDE: u32 = 16_384;

/// Where the sheet numbered `n` is, in a finished game whose files are as if
/// in `root`.
pub(crate) fn sheet_path(root: &Path, n: u32) -> PathBuf {
    root.join(sheet_name(n))
}

/// Its place in the pack.
pub(crate) fn sheet_name(n: u32) -> String {
    format!(".sheets/{n}")
}

/// A picture's file, read.
pub(crate) enum Picture {
    /// A PNG, as in a project.
    Png,
    /// Its pixels, but for see-through edges.
    Alone {
        size: [u32; 2],
        kept: [u32; 4],
        pixels: Vec<u8>,
    },
    /// The `at`th on a sheet.
    OnSheet { sheet: u32, at: u32 },
}

/// A sheet of pictures, read.
pub(crate) struct Sheet {
    pub(crate) size: [u32; 2],
    pub(crate) pictures: Vec<OnSheet>,
    pub(crate) pixels: Pixels,
}

/// A picture on a sheet, by its file's ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OnSheet {
    pub(crate) id: String,
    pub(crate) place: InSheet,
}

/// Pixels as they're kept.
pub(crate) enum Pixels {
    /// Four bytes each.
    Exact(Vec<u8>),
    /// Blocks of 4 by 4 (BC3), a quarter as big.
    Smaller(Vec<u8>),
}

impl Pixels {
    /// As the renderer takes them.
    pub(crate) fn as_sheet(&self) -> SheetPixels<'_> {
        match self {
            Self::Exact(pixels) => SheetPixels::Exact(pixels),
            Self::Smaller(blocks) => SheetPixels::Smaller(blocks),
        }
    }

    /// Four bytes each, of a picture `size` pixels.
    pub(crate) fn exact(self, [w, h]: [u32; 2]) -> Vec<u8> {
        match self {
            Self::Exact(pixels) => pixels,
            Self::Smaller(blocks) => {
                let mut pixels = vec![0; w as usize * h as usize * 4];
                texpresso::Format::Bc3.decompress(&blocks, w as usize, h as usize, &mut pixels);
                pixels
            }
        }
    }
}

/// A picture alone as it's kept: `pixels` are those of its part `kept`.
pub(crate) fn alone(size: [u32; 2], kept: [u32; 4], mut pixels: Vec<u8>) -> Vec<u8> {
    let mut out = ALONE.to_vec();
    for number in size.into_iter().chain(kept) {
        out.extend(number.to_le_bytes());
    }
    let row = kept[2] as usize * 4;
    out.push(u8::from(less_to_say(row, &mut pixels)));
    out.append(&mut pixels);
    out
}

/// A picture that's the `at`th on `sheet`, as it's kept.
pub(crate) fn on_sheet(sheet: u32, at: u32) -> Vec<u8> {
    let mut out = ON_SHEET.to_vec();
    out.extend(sheet.to_le_bytes());
    out.extend(at.to_le_bytes());
    out
}

impl Sheet {
    /// It as it's kept.
    pub(crate) fn write(self) -> Vec<u8> {
        let mut out = SHEET.to_vec();
        let mut number = |n: u32| out.extend(n.to_le_bytes());
        number(self.size[0]);
        number(self.size[1]);
        number(self.pictures.len() as u32);
        for picture in &self.pictures {
            let place = picture.place;
            for n in place.size.into_iter().chain(place.kept).chain(place.at) {
                number(n);
            }
        }
        for picture in &self.pictures {
            out.push(picture.id.len() as u8);
            out.extend(picture.id.as_bytes());
        }
        match self.pixels {
            Pixels::Exact(mut pixels) => {
                let row = self.size[0] as usize * 4;
                out.push(u8::from(less_to_say(row, &mut pixels)));
                out.append(&mut pixels);
            }
            Pixels::Smaller(mut blocks) => {
                out.push(2);
                out.append(&mut blocks);
            }
        }
        out
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader(bytes.strip_prefix(SHEET)?);
        let size = [from.side()?, from.side()?];
        let many = from.number()?;
        let mut places = Vec::new();
        for _ in 0..many {
            let mut numbers = [0; 8];
            for n in &mut numbers {
                *n = from.number()?;
            }
            let [w, h, left, top, wide, high, x, y] = numbers;
            places.push(InSheet {
                size: [w, h],
                kept: [left, top, wide, high],
                at: [x, y],
            });
        }
        let mut pictures = Vec::new();
        for place in places {
            let long = from.byte()? as usize;
            let id = std::str::from_utf8(from.take(long)?).ok()?.to_string();
            pictures.push(OnSheet { id, place });
        }
        let row = size[0] as usize * 4;
        let pixels = match from.byte()? {
            2 => {
                let blocks = size.map(|side| side.div_ceil(4) as usize);
                let whole = from.0.len() == blocks[0] * blocks[1] * 16;
                whole.then(|| Pixels::Smaller(from.0.to_vec()))?
            }
            how => Pixels::Exact(as_said(row, size[1] as usize, how == 1, from.0)?),
        };
        Some(Self {
            size,
            pictures,
            pixels,
        })
    }

    /// Opens the sheet numbered `n` of the finished game at `root`.
    pub(crate) fn open(root: &Path, n: u32) -> Result<Self, String> {
        let bytes = crate::files::read_bytes(&sheet_path(root, n), MOST_SHEET)?;
        Self::read(&bytes).ok_or_else(|| "its sheet of pictures is damaged".to_string())
    }
}

/// What the picture's file `bytes` hold: none when it's damaged.
pub(crate) fn read(bytes: &[u8]) -> Option<Picture> {
    if let Some(rest) = bytes.strip_prefix(ON_SHEET) {
        let mut from = Reader(rest);
        return Some(Picture::OnSheet {
            sheet: from.number()?,
            at: from.number()?,
        });
    }
    let Some(rest) = bytes.strip_prefix(ALONE) else {
        return Some(Picture::Png);
    };
    let mut from = Reader(rest);
    let size = [from.side()?, from.side()?];
    let kept = [from.number()?, from.number()?, from.side()?, from.side()?];
    let is_changed = from.byte()? == 1;
    let pixels = as_said(kept[2] as usize * 4, kept[3] as usize, is_changed, from.0)?;
    Some(Picture::Alone { size, kept, pixels })
}

/// A whole picture `size` pixels, from the `pixels` of its part `kept`.
pub(crate) fn whole(size: [u32; 2], kept: [u32; 4], pixels: &[u8]) -> Option<image::RgbaImage> {
    let part = image::RgbaImage::from_raw(kept[2], kept[3], pixels.to_vec())?;
    let mut all = image::RgbaImage::new(size[0], size[1]);
    image::imageops::replace(&mut all, &part, i64::from(kept[0]), i64::from(kept[1]));
    Some(all)
}

/// A finished game's sheet opened for the pictures on it, one by one.
struct Opened {
    root: PathBuf,
    n: u32,
    places: Vec<render::InSheet>,
    pixels: image::RgbaImage,
}

impl Opened {
    fn of(root: &Path, n: u32, sheet: Sheet) -> Option<Self> {
        let [w, h] = sheet.size;
        Some(Self {
            root: root.to_path_buf(),
            n,
            places: sheet.pictures.iter().map(|p| p.place).collect(),
            pixels: image::RgbaImage::from_raw(w, h, sheet.pixels.exact(sheet.size))?,
        })
    }

    /// The `at`th picture on it, whole.
    fn picture(&self, at: u32) -> Option<image::RgbaImage> {
        let place = self.places.get(at as usize)?;
        let [x, y] = place.at;
        let [_, _, wide, high] = place.kept;
        let part = image::imageops::crop_imm(&self.pixels, x, y, wide, high).to_image();
        whole(place.size, place.kept, part.as_raw())
    }
}

/// The sheets last opened for single pictures of a finished game, so those
/// wanted together don't each unpack a whole one: let go with
/// [`OpenSheets::let_go`] once they're made.
#[derive(Default)]
pub(crate) struct OpenSheets(Vec<Opened>);

impl OpenSheets {
    /// The most kept at once: each may take hundreds of megabytes.
    const MOST: usize = 2;

    /// The `at`th picture on the sheet `n` of the game in `root`, whole.
    pub(crate) fn picture(
        &mut self,
        root: &Path,
        n: u32,
        at: u32,
    ) -> Result<image::RgbaImage, String> {
        let damaged = || "it's damaged".to_string();
        let is_it = |open: &&Opened| open.n == n && open.root == root;
        if !self.0.iter().any(|open| is_it(&open)) {
            let opened = Opened::of(root, n, Sheet::open(root, n)?).ok_or_else(damaged)?;
            if self.0.len() >= Self::MOST {
                self.0.remove(0);
            }
            self.0.push(opened);
        }
        let open = self.0.iter().find(is_it);
        open.and_then(|open| open.picture(at)).ok_or_else(damaged)
    }

    /// Lets go of them all.
    pub(crate) fn let_go(&mut self) {
        self.0.clear();
    }
}

/// Has each row of `pixels`, `row` bytes long, say only how it differs from
/// the one above, where that leaves less to say: whether it did. Painted
/// pictures then squeeze smaller, and pixel art mostly doesn't.
fn less_to_say(row: usize, pixels: &mut [u8]) -> bool {
    if row == 0 || pixels.len() <= row {
        return false;
    }
    // As a quick look at every few rows tells: the fewest changes from one
    // byte to the next.
    let rows = pixels
        .chunks_exact(row)
        .zip(pixels.chunks_exact(row).skip(1));
    let (mut plain, mut changed) = (0u64, 0u64);
    for (above, here) in rows.step_by(7) {
        for n in 4..row {
            plain += u64::from(here[n] != here[n - 4]);
            let (now, before) = (
                here[n].wrapping_sub(above[n]),
                here[n - 4].wrapping_sub(above[n - 4]),
            );
            changed += u64::from(now != before);
        }
    }
    if changed + changed / 16 >= plain {
        return false;
    }
    for n in (row..pixels.len()).rev() {
        pixels[n] = pixels[n].wrapping_sub(pixels[n - row]);
    }
    true
}

/// The pixels [`less_to_say`] left as `kept`, `high` rows `row` bytes long:
/// none when there aren't as many.
fn as_said(row: usize, high: usize, is_changed: bool, kept: &[u8]) -> Option<Vec<u8>> {
    if kept.len() != row.checked_mul(high)? {
        return None;
    }
    let mut pixels = kept.to_vec();
    if is_changed {
        for n in 1..high {
            let (before, rest) = pixels.split_at_mut(n * row);
            let above = &before[(n - 1) * row..];
            for (here, above) in rest[..row].iter_mut().zip(above) {
                *here = here.wrapping_add(*above);
            }
        }
    }
    Some(pixels)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, long: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(long)?;
        self.0 = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// A side of a picture or a sheet: something, and not too long.
    fn side(&mut self) -> Option<u32> {
        self.number().filter(|side| (1..=MOST_SIDE).contains(side))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(w: u32, h: u32) -> Vec<u8> {
        (0..w * h)
            .flat_map(|n| {
                let (x, y) = (n % w, n / w);
                [(x * 7 + y * 3) as u8, (y * 5) as u8, (x + y) as u8, 255]
            })
            .collect()
    }

    #[test]
    fn a_picture_alone_comes_back_with_its_edges() {
        let pixels = painted(9, 7);
        let bytes = alone([20, 10], [4, 2, 9, 7], pixels.clone());
        let Some(Picture::Alone {
            size,
            kept,
            pixels: back,
        }) = read(&bytes)
        else {
            panic!("it's one alone");
        };
        assert_eq!((size, kept), ([20, 10], [4, 2, 9, 7]));
        assert_eq!(back, pixels);
        let all = whole(size, kept, &back).unwrap();
        assert_eq!(all.dimensions(), (20, 10));
        assert_eq!(all.get_pixel(0, 0).0, [0; 4]);
        assert_eq!(all.get_pixel(5, 2).0[..], pixels[4..8]);
        assert!(read(&bytes[..bytes.len() - 1]).is_none(), "cut short");
        assert!(matches!(read(b"\x89PNG and the rest"), Some(Picture::Png)));
    }

    #[test]
    fn rows_that_differ_little_say_only_that() {
        let mut painted = painted(64, 64);
        let was = painted.clone();
        assert!(less_to_say(256, &mut painted));
        assert_ne!(painted, was);
        assert_eq!(as_said(256, 64, true, &painted).unwrap(), was);
        let mut flat = vec![9; 64 * 64 * 4];
        assert!(!less_to_say(256, &mut flat), "nothing's gained");
    }

    #[test]
    fn a_sheet_comes_back_whole_and_each_picture_from_it() {
        let place = InSheet {
            size: [10, 8],
            kept: [3, 2, 4, 5],
            at: [2, 2],
        };
        let sheet = || Sheet {
            size: [8, 12],
            pictures: vec![OnSheet {
                id: "00ff00ff00ff00ff".into(),
                place,
            }],
            pixels: Pixels::Exact(painted(8, 12)),
        };
        let bytes = sheet().write();
        let back = Sheet::read(&bytes).unwrap();
        assert_eq!(back.pictures, sheet().pictures);
        assert_eq!(back.pixels.exact([8, 12]), painted(8, 12));
        let from_sheet = |at| Opened::of(Path::new(""), 0, sheet())?.picture(at);
        let picture = from_sheet(0).unwrap();
        assert_eq!(picture.dimensions(), (10, 8));
        let there = (2 * 8 + 2) as usize * 4;
        assert_eq!(
            picture.get_pixel(3, 2).0[..],
            painted(8, 12)[there..there + 4]
        );
        assert!(from_sheet(1).is_none());
        for cut in 0..bytes.len() {
            assert!(Sheet::read(&bytes[..cut]).is_none(), "cut at {cut}");
        }
    }

    #[test]
    fn smaller_pixels_come_back_close_to_what_they_were() {
        let size = [8, 8];
        let pixels: Vec<u8> = (0..64)
            .flat_map(|n| [200, 100, 50, (n * 4) as u8])
            .collect();
        let format = texpresso::Format::Bc3;
        let mut blocks = vec![0; format.compressed_size(8, 8)];
        format.compress(&pixels, 8, 8, texpresso::Params::default(), &mut blocks);
        assert_eq!(blocks.len() * 4, pixels.len(), "a quarter");
        let sheet = Sheet {
            size,
            pictures: Vec::new(),
            pixels: Pixels::Smaller(blocks),
        };
        let back = Sheet::read(&sheet.write()).unwrap().pixels.exact(size);
        let far = back.iter().zip(&pixels).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(far < Some(12), "{far:?}");
    }
}
