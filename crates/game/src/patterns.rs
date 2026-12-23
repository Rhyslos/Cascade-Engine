//! A painted area of a tile map copied, to stamp elsewhere as one: a
//! field's rows, a flower bed, a house's yard.

use crate::tiles::TileMap;
use crate::turns::Turn;

/// The most cells an area copied has.
pub const MOST_CELLS: usize = 10_000;

/// A tile of a pattern: an Asset is one, over every cell it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    /// Its bottom left cell, across and up from the pattern's.
    pub at: (i32, i32),
    /// The tile, by name.
    pub tile: String,
    /// How it's turned.
    pub turn: Turn,
    /// How many cells it covers as it's turned, across and up.
    pub span: [u32; 2],
}

/// An area of a tile map, its empty cells left out: stamping it leaves
/// what's under those as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// How many cells it is, across and up.
    pub size: [u32; 2],
    /// Its tiles, by row from the bottom, then across.
    pub stamps: Vec<Stamp>,
}

impl Pattern {
    /// The area of `map` with corner cells `a` and `b`. An Asset only
    /// partly in it is left out. None for an area with nothing painted, or
    /// of more than [`MOST_CELLS`].
    pub fn of(map: &TileMap, a: (i32, i32), b: (i32, i32)) -> Option<Self> {
        let least = (a.0.min(b.0), a.1.min(b.1));
        let size = [a.0.abs_diff(b.0) + 1, a.1.abs_diff(b.1) + 1];
        if u64::from(size[0]) * u64::from(size[1]) > MOST_CELLS as u64 {
            return None;
        }
        let mut stamps = Vec::new();
        for y in 0..size[1] as i32 {
            for x in 0..size[0] as i32 {
                let Some(look) = map.look((least.0 + x, least.1 + y)) else {
                    continue;
                };
                let asset = map.tile(&look.tile).and_then(|t| t.asset.as_ref());
                let (tile, span) = match asset {
                    None => (look.tile.clone(), [1, 1]),
                    Some(part) => {
                        if look.turn.cell(part.at, part.span) != [0, 0] {
                            continue;
                        }
                        (part.name.clone(), look.turn.span(part.span))
                    }
                };
                let stamp = Stamp {
                    at: (x, y),
                    tile,
                    turn: look.turn,
                    span,
                };
                if stamp.within(size) {
                    stamps.push(stamp);
                }
            }
        }
        (!stamps.is_empty()).then_some(Self { size, stamps })
    }

    /// It mirrored left to right, its tiles too.
    #[must_use]
    pub fn mirrored(mut self) -> Self {
        for stamp in &mut self.stamps {
            stamp.at.0 = (self.size[0] as i32) - stamp.at.0 - (stamp.span[0] as i32);
            stamp.turn = stamp.turn.then_mirrored();
        }
        self
    }

    /// It turned a quarter clockwise, its tiles too.
    #[must_use]
    pub fn turned(mut self) -> Self {
        let [across, up] = self.size;
        for stamp in &mut self.stamps {
            let (x, y) = stamp.at;
            stamp.at = (y, across as i32 - x - stamp.span[0] as i32);
            stamp.span.reverse();
            stamp.turn = stamp.turn.then_turned();
        }
        self.size = [up, across];
        self
    }

    /// Paints it on `map`, its bottom left cell at `at`: whether anything
    /// changed.
    pub fn stamp(&self, map: &mut TileMap, at: (i32, i32)) -> bool {
        self.stamp_all(map, at, self.stamps.iter())
    }

    /// Fills the area of `map` with corner cells `a` and `b` with it, over
    /// and over from the bottom left, tiles that don't fit whole left out:
    /// whether anything changed.
    pub fn fill_area(&self, map: &mut TileMap, a: (i32, i32), b: (i32, i32)) -> bool {
        let least = (a.0.min(b.0), a.1.min(b.1));
        let most = (a.0.max(b.0), a.1.max(b.1));
        let mut changed = false;
        for y in (least.1..=most.1).step_by(self.size[1].max(1) as usize) {
            for x in (least.0..=most.0).step_by(self.size[0].max(1) as usize) {
                let room = [
                    (most.0 - x + 1).unsigned_abs(),
                    (most.1 - y + 1).unsigned_abs(),
                ];
                let fits = self.stamps.iter().filter(|s| s.within(room));
                changed |= self.stamp_all(map, (x, y), fits);
            }
        }
        changed
    }

    fn stamp_all<'a>(
        &self,
        map: &mut TileMap,
        at: (i32, i32),
        stamps: impl Iterator<Item = &'a Stamp>,
    ) -> bool {
        stamps.fold(false, |changed, stamp| {
            let cell = (at.0 + stamp.at.0, at.1 + stamp.at.1);
            map.paint_turned(cell, Some(&stamp.tile), stamp.turn) | changed
        })
    }
}

impl Stamp {
    /// Whether every cell it covers is within `size` cells.
    fn within(&self, size: [u32; 2]) -> bool {
        self.at.0 as u32 + self.span[0] <= size[0] && self.at.1 as u32 + self.span[1] <= size[1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map with `a` and `b` side by side, and `c` over `a`.
    fn map() -> TileMap {
        let mut map = TileMap::new("p", [16, 16]);
        map.set((5, 5), Some("a"));
        map.set((6, 5), Some("b"));
        map.set((5, 6), Some("c"));
        map
    }

    #[test]
    fn an_area_is_stamped_elsewhere_leaving_what_its_empty_cells_cover() {
        let mut map = map();
        let pattern = Pattern::of(&map, (6, 6), (5, 5)).unwrap();
        assert_eq!(pattern.size, [2, 2]);
        map.set((1, 1), Some("d"));
        assert!(pattern.stamp(&mut map, (0, 0)));
        assert!(!pattern.stamp(&mut map, (0, 0)), "the same again");
        let row = |y| [map.get((0, y)), map.get((1, y))];
        assert_eq!(row(0), [Some("a"), Some("b")]);
        assert_eq!(row(1), [Some("c"), Some("d")]);
        assert_eq!(Pattern::of(&map, (20, 20), (25, 25)), None, "nothing there");
        assert_eq!(Pattern::of(&map, (0, 0), (500, 500)), None, "too big");
    }

    #[test]
    fn turned_and_mirrored_its_tiles_go_with_it() {
        let pattern = Pattern::of(&map(), (5, 5), (6, 6)).unwrap();
        let mut map = TileMap::new("p", [16, 16]);
        pattern.clone().turned().stamp(&mut map, (0, 0));
        // The bottom left goes to the top left, the bottom right below it.
        assert_eq!(map.get((0, 1)), Some("a"));
        assert_eq!(map.get((0, 0)), Some("b"));
        assert_eq!(map.get((1, 1)), Some("c"));
        assert_eq!(map.turn((0, 0)), Turn::default().then_turned());
        let same = (0..4).fold(pattern.clone(), |p, _| p.turned());
        assert_eq!(same, pattern);
        assert_eq!(pattern.clone().mirrored().mirrored(), pattern);
        assert_eq!(pattern.mirrored().stamps[0].at, (1, 0));
    }

    #[test]
    fn an_area_is_filled_over_and_over_and_no_further() {
        let pattern = Pattern::of(&map(), (5, 5), (6, 5)).unwrap();
        let mut map = TileMap::new("p", [16, 16]);
        assert!(pattern.fill_area(&mut map, (4, 1), (0, 0)));
        assert_eq!(map.len(), 10);
        assert_eq!(map.get((4, 1)), Some("a"));
        assert_eq!(map.get((3, 0)), Some("b"));
    }
}
