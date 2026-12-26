use super::*;
use crate::turns::Turn;
use proptest::prelude::*;

fn map() -> TileMap {
    TileMap::new("0123456789abcdef", [16, 16])
}

#[test]
fn cells_are_painted_emptied_and_read_back() {
    let mut map = map();
    assert!(map.set((0, 0), Some("grass 1")));
    assert!(
        !map.set((0, 0), Some("grass 1")),
        "the same again changes nothing"
    );
    assert!(map.set((-3, 2), Some("stone 1")));
    assert_eq!(map.get((0, 0)), Some("grass 1"));
    assert_eq!(map.get((-3, 2)), Some("stone 1"));
    assert_eq!(map.get((1, 1)), None);
    assert_eq!(map.len(), 2);
    assert!(map.set((0, 0), None));
    assert!(!map.set((0, 0), None));
    assert_eq!(map.len(), 1);
    assert_eq!(map.bounds(), Some(((-3, 2), (-3, 2))));
    assert!(!map.set((FARTHEST + 1, 0), Some("x")), "too far");
}

#[test]
fn only_the_chunks_kept_are_walked() {
    let mut map = map();
    for at in [(0, 0), (15, 15), (16, 0), (-1, -1), (40, 40)] {
        map.set(at, Some("grass"));
    }
    let kept: Vec<(i32, i32)> = map
        .cells_in_chunks(|least, most| least == (0, 0) && most == (15, 15))
        .map(|(at, _)| at)
        .collect();
    assert_eq!(kept, vec![(0, 0), (15, 15)]);
    let all: Vec<(i32, i32)> = map.cells_in_chunks(|_, _| true).map(|(at, _)| at).collect();
    assert_eq!(all, map.cells().map(|(at, _)| at).collect::<Vec<_>>());
    assert_eq!(all.len(), 5);
}

#[test]
fn only_the_cells_painted_since_a_copy_are_told() {
    let mut before = map();
    for x in 0..40 {
        before.set((x, 0), Some("grass"));
    }
    let mut now = before.clone();
    assert!(now.cells_changed_since(&before).is_empty());
    now.set((3, 0), Some("soil"));
    now.set((39, 0), None);
    now.set((-5, 2), Some("stone"));
    now.set((7, 0), Some("soil"));
    now.set((7, 0), Some("grass"));
    let changed = now.cells_changed_since(&before);
    let named: Vec<_> = changed
        .iter()
        .map(|(at, look)| (*at, look.as_ref().map(|l| l.tile.as_str())))
        .collect();
    assert_eq!(
        named,
        [
            ((3, 0), Some("soil")),
            ((39, 0), None),
            ((-5, 2), Some("stone")),
        ],
        "by row then across; a cell painted back as it was isn't told"
    );
}

#[test]
fn a_fill_paints_what_is_joined_and_alike_and_no_further() {
    let mut map = map();
    for x in 0..4 {
        for y in 0..3 {
            map.set((x, y), Some("grass"));
        }
    }
    map.set((2, 0), Some("wall"));
    map.set((2, 1), Some("wall"));
    map.set((2, 2), Some("wall"));
    assert_eq!(map.fill((0, 0), Some("sand")), 6, "the wall stops it");
    assert_eq!(map.get((3, 0)), Some("grass"));
    assert_eq!(map.fill((0, 0), Some("sand")), 0);
    // Emptying by filling.
    assert_eq!(map.fill((3, 1), None), 3);
    // Filling an empty cell stays inside the painted cells' bounds: the
    // emptied column is outside them now, a hole inside isn't.
    assert_eq!(map.fill((3, 1), Some("water")), 0);
    map.set((1, 1), None);
    assert_eq!(map.fill((1, 1), Some("water")), 1);
    assert_eq!(map.fill((10, 10), Some("water")), 0, "outside: nothing");
    assert_eq!(
        TileMap::new("p", [16, 16]).fill((0, 0), Some("x")),
        0,
        "an empty map has no bounds"
    );
}

#[test]
fn a_map_packs_and_unpacks_whole() {
    let mut map = map();
    map.set((0, 0), Some("a"));
    map.set((1, 0), Some("b"));
    map.set((2, 0), Some("a"));
    map.set((3, 0), Some("c"));
    map.set((3, 0), None);
    let packed = map.packed();
    assert_eq!(
        packed.names,
        vec!["a".to_string(), "b".to_string()],
        "unused names left out"
    );
    assert_eq!(packed.cells.len(), 3);
    assert!(packed.turns.is_empty(), "all as drawn");
    let back = TileMap::unpacked(&map.picture, map.cell, &packed).unwrap();
    assert_eq!(
        back.cells().collect::<Vec<_>>(),
        map.cells().collect::<Vec<_>>()
    );
}

/// A map unpacked from `names` and `cells`, its cells `cell` pixels.
fn unpack<const N: usize>(
    cell: [u32; 2],
    names: Vec<String>,
    cells: [[i32; 3]; N],
) -> Result<TileMap, String> {
    let packed = Packed {
        names,
        turns: Vec::new(),
        cells: cells.to_vec(),
    };
    TileMap::unpacked("p", cell, &packed)
}

#[test]
fn turned_tiles_are_kept_and_filled_with_and_told_apart() {
    let quarter = Turn::default().then_turned();
    let mut map = map();
    assert!(map.set_turned((0, 0), Some("a"), quarter));
    assert!(!map.set_turned((0, 0), Some("a"), quarter), "the same");
    map.set((1, 0), Some("a"));
    let mut same = map.clone();
    assert_eq!(read(&write(&map)).unwrap(), map);
    assert!(same.set((0, 0), Some("a")), "as drawn again");
    assert_ne!(same, map);
    assert_eq!(map.cells_changed_since(&same).len(), 1);
    assert_eq!(map.fill_turned((1, 0), Some("a"), quarter), 1);
    assert_eq!(map.turn((1, 0)), quarter);
    let packed = Packed {
        names: vec!["a".into()],
        turns: vec![8],
        cells: vec![[0, 0, 0]],
    };
    assert!(TileMap::unpacked("p", [16, 16], &packed).is_err());
}

#[test]
fn a_damaged_map_is_refused_saying_why() {
    assert!(unpack([16, 16], vec![], [[0, 0, 0]]).is_err());
    assert!(unpack([16, 16], vec!["a".into()], [[0, 0, -1]]).is_err());
    assert!(unpack([0, 16], vec![], []).is_err());
    assert!(unpack([16, 16], vec!["a".into()], [[FARTHEST + 1, 0, 0]]).is_err());
    assert!(unpack([16, 16], vec!["a".into()], [[1, 2, 0]]).is_ok());
}

#[test]
fn a_tile_map_file_is_written_and_read_back_whole() {
    let mut map = map();
    map.set((0, 0), Some("grass 1"));
    map.set((-3, 7), Some("stone 2"));
    let text = write(&map);
    assert!(text.starts_with("format = 2"), "{text}");
    assert_eq!(read(&text).unwrap(), map);
    map.file = "0123456789abcdef".into();
    let back = read(&write(&map)).unwrap();
    assert_eq!(
        back.file, "",
        "the file's ID isn't written: the Library knows it"
    );
    assert!(back.cells().eq(map.cells()));
    assert_eq!(
        read(&write(&TileMap::new("p", [8, 8]))).unwrap(),
        TileMap::new("p", [8, 8])
    );
}

#[test]
fn a_damaged_tile_map_file_is_refused_saying_why() {
    let good = write(&map());
    assert!(
        read(&good.replace("format = 2", "format = 3"))
            .unwrap_err()
            .contains("newer")
    );
    assert!(read("format = 1\npicture = \"p\"").is_err(), "no cell size");
    assert!(read(&format!("{good}\nmore = 1")).is_err(), "unknown keys");
    assert!(read("format = 1\npicture = \"p\"\ncell = [0, 16]").is_err());
    assert!(
        read(&"#".repeat(MAX_BYTES + 1))
            .unwrap_err()
            .contains("too big")
    );
    assert!(
        read("format = 1\npicture = \"p\"\ncell = [16, 16]\nnames = [\"a\"]\ncells = [[0, 0, 1]]")
            .is_err()
    );
}

proptest! {
    #[test]
    fn any_text_is_read_or_refused_as_a_tile_map_never_a_crash(text in ".{0,400}") {
        let _ = read(&text);
    }

    #[test]
    fn a_damaged_real_tile_map_file_is_read_or_refused(
        cut in 0usize..400, junk in "[\\[\\]=\"a-z0-9., \n-]{0,20}"
    ) {
        let mut map = map();
        for n in 0..12 {
            map.set((n - 6, n % 3), Some(&format!("tile {}", n % 4)));
        }
        let text = write(&map);
        let at = text.char_indices().map(|(n, _)| n).nth(cut % text.len().max(1)).unwrap_or(0);
        let damaged = format!("{}{junk}{}", &text[..at], &text[at..]);
        if let Ok(back) = read(&damaged) {
            prop_assert!(back.len() <= MOST_CELLS);
        }
    }

    #[test]
    fn any_painting_written_to_a_file_reads_back_the_same(
        strokes in proptest::collection::vec((-50i32..50, -50i32..50, proptest::option::of(0u8..9)), 0..200)
    ) {
        let mut map = map();
        for (x, y, tile) in strokes {
            let name = tile.map(|t| format!("tile {t}"));
            map.set((x, y), name.as_deref());
        }
        prop_assert_eq!(read(&write(&map)).unwrap(), map);
    }

    #[test]
    fn any_painting_packs_and_unpacks_to_the_same_map(
        strokes in proptest::collection::vec((-20i32..20, -20i32..20, proptest::option::of(0u8..5)), 0..200)
    ) {
        let mut map = map();
        for (x, y, tile) in strokes {
            let name = tile.map(|t| format!("tile {t}"));
            map.set((x, y), name.as_deref());
        }
        let packed = map.packed();
        let back = TileMap::unpacked(&map.picture, map.cell, &packed).unwrap();
        prop_assert_eq!(back.cells().collect::<Vec<_>>(), map.cells().collect::<Vec<_>>());
    }

    #[test]
    fn a_fill_never_paints_outside_the_bounds(
        painted in proptest::collection::vec((-8i32..8, -8i32..8), 1..40), from in (-10i32..10, -10i32..10)
    ) {
        let mut map = map();
        for at in &painted {
            map.set(*at, Some("a"));
        }
        let (min, max) = map.bounds().unwrap();
        map.fill(from, Some("b"));
        for (at, _) in map.cells() {
            prop_assert!(at.0 >= min.0 && at.0 <= max.0 && at.1 >= min.1 && at.1 <= max.1);
        }
    }
}

/// How many of `a`'s chunks are the very same as `b`'s, not copies.
fn shared_chunks(a: &TileMap, b: &TileMap) -> usize {
    a.chunks
        .iter()
        .filter(|(at, chunk)| {
            b.chunks
                .get(at)
                .is_some_and(|other| Arc::ptr_eq(chunk, other))
        })
        .count()
}

fn big_map() -> TileMap {
    let mut big = map();
    for x in 0..200 {
        for y in 0..200 {
            big.set(
                (x, y),
                Some(if (x + y) % 2 == 0 { "grass" } else { "dirt" }),
            );
        }
    }
    big
}

#[test]
fn a_copy_shares_every_chunk_until_one_is_painted() {
    let big = big_map();
    assert_eq!(big.len(), 40_000);
    let mut copy = big.clone();
    let chunks = big.chunks.len();
    assert_eq!(shared_chunks(&big, &copy), chunks);
    // A short stroke across two chunks copies only those two.
    for x in 14..18 {
        copy.set((x, 3), Some("water"));
    }
    assert_eq!(shared_chunks(&big, &copy), chunks - 2);
    assert_ne!(big, copy);
    assert_eq!(
        big.get((15, 3)),
        Some(if 18 % 2 == 0 { "grass" } else { "dirt" })
    );
}

#[test]
fn emptying_a_whole_chunk_lets_it_go() {
    let mut small = map();
    small.set((-1, -1), Some("grass"));
    small.set((0, 0), Some("grass"));
    assert_eq!(small.chunks.len(), 2);
    small.set((-1, -1), None);
    assert_eq!(small.chunks.len(), 1);
    assert_eq!(small.len(), 1);
    assert_eq!(small.bounds(), Some(((0, 0), (0, 0))));
}

#[test]
fn maps_with_the_same_cells_are_the_same_however_they_were_painted() {
    let mut a = map();
    let mut b = map();
    a.set((0, 0), Some("grass"));
    a.set((1, 0), Some("dirt"));
    b.set((1, 0), Some("dirt"));
    b.set((0, 0), Some("grass"));
    assert_eq!(a, b, "palettes in different orders");
    b.set((40, 40), Some("grass"));
    b.set((40, 40), None);
    assert_eq!(a, b);
}

#[test]
fn chunk_bounds_hold_every_painted_cell() {
    let mut map = TileMap::new("tiles", [16, 16]);
    assert_eq!(map.chunk_bounds(), None);
    map.set((3, -1), Some("grass"));
    map.set((40, 5), Some("grass"));
    assert_eq!(map.chunk_bounds(), Some(((0, -16), (47, 15))));
    map.set((40, 5), None);
    assert_eq!(
        map.chunk_bounds(),
        Some(((0, -16), (15, -1))),
        "an emptied chunk goes"
    );
}

#[test]
fn painting_and_emptying_at_random_agrees_with_a_plain_list_in_order() {
    // Chunks go from a short list to a full block and back as cells are
    // painted and emptied; whatever they hold, every read, the count and
    // the order of the cells (which saved files keep) are as a plain
    // ordered list of cells says.
    let tiles = ["grass", "dirt", "stone"];
    for seed in 0..40u64 {
        let mut map = TileMap::new("tiles", [16, 16]);
        let mut model = std::collections::BTreeMap::new();
        let mut n = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let mut next = |below: u64| {
            n = n
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (n >> 33) % below
        };
        for _ in 0..3_000 {
            // Mostly in a few chunks, so some fill up; some scattered far.
            let spread = if next(10) == 0 { 4_000 } else { 40 };
            let at = (
                next(spread) as i32 - spread as i32 / 2,
                next(spread) as i32 - spread as i32 / 2,
            );
            if next(3) == 0 {
                assert_eq!(
                    map.set(at, None),
                    model.remove(&at).is_some(),
                    "seed {seed} empty {at:?}"
                );
            } else {
                let tile = tiles[next(3) as usize];
                let changed = model.get(&at) != Some(&tile);
                assert_eq!(map.set(at, Some(tile)), changed, "seed {seed} paint {at:?}");
                model.insert(at, tile);
            }
        }
        assert_eq!(map.len(), model.len(), "seed {seed}");
        for (at, tile) in &model {
            assert_eq!(map.get(*at), Some(*tile), "seed {seed} at {at:?}");
        }
        let chunk = |at: &(i32, i32)| (at.0.div_euclid(16), at.1.div_euclid(16));
        let mut ordered: Vec<_> = model.iter().map(|(at, t)| (*at, *t)).collect();
        ordered.sort_by_key(|(at, _)| (chunk(at), *at));
        let cells: Vec<_> = map.cells().collect();
        assert_eq!(cells, ordered, "seed {seed}: order");
        let read = read(&write(&map)).unwrap();
        assert_eq!(read, map, "seed {seed}: saved and read again");
    }
}

#[test]
fn a_file_s_pictures_and_tiles_are_written_and_read_back() {
    let mut map = TileMap::new("aaaaaaaaaaaaaaaa", [16, 8]);
    map.pictures = vec!["aaaaaaaaaaaaaaaa".into(), "bbbbbbbbbbbbbbbb".into()];
    map.tiles = std::sync::Arc::new(vec![
        Tile {
            plays: crate::tiles::Plays::Loop,
            random_start: false,
            folder: String::new(),
            pivot: None,
            one_way: false,
            others: Vec::new(),
            kept_off: false,
            stops_light: false,
            round: None,
            labels: Vec::new(),
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            stands: 0,
            frames: Vec::new(),
            speed: crate::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            material: String::new(),
            strength: 0.0,
            tag: String::new(),
            name: "Grass".into(),
            picture: "aaaaaaaaaaaaaaaa".into(),
            at: [2, 1],
        },
        Tile {
            plays: crate::tiles::Plays::Loop,
            random_start: false,
            folder: String::new(),
            pivot: None,
            one_way: false,
            others: Vec::new(),
            kept_off: false,
            stops_light: false,
            round: None,
            labels: Vec::new(),
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            stands: 0,
            frames: Vec::new(),
            speed: crate::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            material: String::new(),
            strength: 0.0,
            tag: String::new(),
            name: "Fence".into(),
            picture: "bbbbbbbbbbbbbbbb".into(),
            at: [0, 3],
        },
    ]);
    let text = write(&map);
    assert!(
        text.contains("[[tile]]") && !text.contains("cells"),
        "{text}"
    );
    let back = read(&text).unwrap();
    assert_eq!(back, map);
    let fence = back.tile("Fence").unwrap();
    assert_eq!(back.part_of(fence), [0, 24, 16, 8]);
    // An older file's cells are kept, for levels that haven't taken them.
    let mut older = map.clone();
    older.set((1, 1), Some("Grass"));
    assert_eq!(read(&write(&older)).unwrap().get((1, 1)), Some("Grass"));
    // Its first picture names the map, for a map without one.
    let unnamed = text.replacen("picture = \"aaaaaaaaaaaaaaaa\"\n", "", 1);
    assert_eq!(read(&unnamed).unwrap().picture, "aaaaaaaaaaaaaaaa");
}

#[test]
fn cell_values_are_kept_only_when_set_and_their_kinds_written_to_the_file() {
    let mut map = TileMap::new("p", [16, 16]);
    map.values = std::sync::Arc::new(vec![
        CellValueKind {
            name: "Tilled".into(),
            kind: ValueKind::YesNo,
        },
        CellValueKind {
            name: "Days".into(),
            kind: ValueKind::Number,
        },
    ]);
    assert!(map.set_value((1, 1), "Days", Some(CellValue::Number(3.0))));
    assert!(
        !map.set_value((1, 1), "Days", Some(CellValue::Number(3.0))),
        "the same again"
    );
    assert!(
        !map.set_value((2, 2), "Tilled", Some(CellValue::Yes(false))),
        "unset isn't kept"
    );
    assert_eq!(map.valued_cells().count(), 1);
    assert!(
        map.set_value((1, 1), "Days", Some(CellValue::Number(0.0))),
        "back to unset"
    );
    assert_eq!(map.valued_cells().count(), 0);
    let text = write(&map);
    assert!(
        text.contains("[[value]]") && text.contains("kind = \"yes-no\""),
        "{text}"
    );
    let back = read(&text).unwrap();
    assert_eq!(back.value_kind("Days"), Some(ValueKind::Number));
    assert!(CellValue::Words("Parsnip".into()).is(ValueKind::Words));
}

/// A map with a joining set of path tiles by their sides: an end piece
/// for each way, straight pieces, and a lone one.
fn path_map(corners: bool) -> TileMap {
    let tile = |name: &str, sides: u8| Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: Vec::new(),
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
        name: name.into(),
        picture: "p".into(),
        at: [0, 0],
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        joins: "Path".into(),
        sides,
    };
    let mut map = TileMap::new("p", [16, 16]);
    map.sets = std::sync::Arc::new(vec![JoinSet {
        name: "Path".into(),
        corners,
        also: Vec::new(),
    }]);
    map.tiles = std::sync::Arc::new(vec![
        tile("Lone", 0),
        tile("Across", LEFT | RIGHT),
        tile("EndLeft", RIGHT),
        tile("EndRight", LEFT),
        tile("Up", UP | DOWN),
        tile("Block", UP | RIGHT | DOWN | LEFT),
        tile("Full", 0xff),
    ]);
    map
}

#[test]
fn painting_a_joining_tile_picks_the_fitting_tile_for_it_and_its_neighbours() {
    let mut map = path_map(false);
    assert!(map.paint((0, 0), Some("Lone")));
    assert_eq!(map.get((0, 0)), Some("Lone"));
    map.paint((1, 0), Some("Lone"));
    assert_eq!(map.get((0, 0)), Some("EndLeft"));
    assert_eq!(map.get((1, 0)), Some("EndRight"));
    map.paint((2, 0), Some("Lone"));
    assert_eq!(
        map.get((1, 0)),
        Some("Across"),
        "the middle joins both ways"
    );
    // Emptying a cell rejoins what's around it.
    map.paint((2, 0), None);
    assert_eq!(map.get((1, 0)), Some("EndRight"));
    // A tile outside any set is painted as it is.
    let mut plain = TileMap::new("p", [16, 16]);
    assert!(plain.paint((0, 0), Some("Grass")));
    assert_eq!(plain.get((0, 0)), Some("Grass"));
}

#[test]
fn where_corners_count_a_corner_joins_only_when_both_its_sides_do() {
    let mut map = path_map(true);
    for x in 0..3 {
        for y in 0..3 {
            map.paint((x, y), Some("Lone"));
        }
    }
    let set = map.sets[0].clone();
    assert_eq!(
        map.sides_at((1, 1), &set),
        0xff,
        "the middle of a 3 by 3 block"
    );
    assert_eq!(map.get((1, 1)), Some("Full"));
    map.paint((1, 2), None);
    // Without the cell above, the corners above no longer count.
    assert_eq!(
        map.sides_at((1, 1), &set),
        RIGHT | DOWN | LEFT | DOWN_RIGHT | DOWN_LEFT
    );
    // A 16-tile set never counts corners.
    let mut sides = path_map(false);
    for x in 0..3 {
        for y in 0..3 {
            sides.paint((x, y), Some("Lone"));
        }
    }
    let set = sides.sets[0].clone();
    assert_eq!(sides.sides_at((1, 1), &set), 0x0f);
    assert_eq!(sides.get((1, 1)), Some("Block"));
}

#[test]
fn a_set_goes_on_into_another_it_also_joins_and_that_one_into_it() {
    let mut map = path_map(false);
    let mut tiles = map.tiles.to_vec();
    for mut tile in map.tiles.iter().cloned() {
        tile.name = format!("Wet{}", tile.name);
        tile.joins = "Wet".into();
        tiles.push(tile);
    }
    map.tiles = std::sync::Arc::new(tiles);
    let mut sets = map.sets.to_vec();
    sets.push(JoinSet {
        name: "Wet".into(),
        corners: false,
        also: Vec::new(),
    });
    map.sets = std::sync::Arc::new(sets.clone());
    let row = |map: &mut TileMap| -> Vec<String> {
        for (x, tile) in ["Lone", "WetLone", "Lone"].into_iter().enumerate() {
            map.paint((x as i32, 0), None);
            map.paint((x as i32, 0), Some(tile));
        }
        let cells = (0..3).filter_map(|x| map.get((x, 0)));
        cells.map(str::to_string).collect()
    };
    assert_eq!(row(&mut map), ["Lone", "WetLone", "Lone"]);
    // Said by one of the two, it's so for both.
    for (one, other) in [(0, "Wet"), (1, "Path")] {
        let mut sets = sets.clone();
        sets[one].also = vec![other.to_string()];
        map.sets = std::sync::Arc::new(sets);
        assert_eq!(row(&mut map), ["EndLeft", "WetAcross", "EndRight"]);
        assert_eq!(read(&write(&map)).unwrap().sets, map.sets);
    }
}

#[test]
fn a_file_s_sets_and_each_tile_s_joining_are_written_and_read_back() {
    let map = path_map(true);
    let back = read(&write(&map)).unwrap();
    assert_eq!(back.sets, map.sets);
    assert_eq!(back.tile("Across").map(|t| t.sides), Some(LEFT | RIGHT));
}

#[test]
fn an_animated_tile_shows_its_frames_in_turn_at_its_speed() {
    let mut water = Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: Vec::new(),
        random: Vec::new(),
        weight: 1,
        stands: 0,
        name: "Water1".into(),
        picture: "p".into(),
        at: [0, 0],
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        joins: String::new(),
        sides: 0,
        frames: vec!["Water2".into(), "Water3".into()],
        speed: 2.0,
    };
    let at = |t: f64| water.shown_at(t).to_string();
    assert_eq!(at(0.0), "Water1");
    assert_eq!(at(0.5), "Water2");
    assert_eq!(at(1.0), "Water3");
    assert_eq!(at(1.5), "Water1", "round again");
    assert_eq!(at(f64::NAN), "Water1");
    water.frames.clear();
    assert_eq!(water.shown_at(9.0), "Water1", "a still tile");
    let mut map = TileMap::new("p", [16, 16]);
    water.frames = vec!["Water2".into()];
    map.tiles = std::sync::Arc::new(vec![water]);
    let back = read(&write(&map)).unwrap();
    assert_eq!(back.tiles[0].frames, ["Water2"]);
    assert_eq!(back.tiles[0].speed, 2.0);
}

#[test]
fn a_tile_with_random_looks_picks_by_the_cells_place_as_its_weights_say() {
    use crate::tiles::RandomLook;
    let mut grass = Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: Vec::new(),
        random: vec![RandomLook {
            tile: "Flowers".into(),
            weight: 1,
        }],
        weight: 3,
        stands: 0,
        name: "Grass".into(),
        picture: "p".into(),
        at: [0, 0],
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        joins: String::new(),
        sides: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
    };
    // The same cell, the same look, every time.
    for x in -50..50 {
        assert_eq!(grass.chosen_for((x, 7)), grass.chosen_for((x, 7)));
    }
    // About one in four of many cells shows flowers.
    let flowers = (0..100)
        .flat_map(|x| (0..100).map(move |y| (x, y)))
        .filter(|at| grass.chosen_for(*at) == "Flowers")
        .count();
    assert!((2_000..3_000).contains(&flowers), "{flowers}");
    // Kept in the file, a weight of 1 left out.
    let mut map = TileMap::new("p", [16, 16]);
    map.tiles = std::sync::Arc::new(vec![grass.clone()]);
    let written = write(&map);
    let back = read(&written).unwrap();
    assert_eq!(back.tiles[0].random, grass.random);
    assert_eq!(back.tiles[0].weight, 3);
    grass.random.clear();
    assert_eq!(grass.chosen_for((3, 3)), "Grass", "none: always itself");
}

#[test]
fn an_outline_is_traced_round_the_seen_pixels_its_steps_smoothed_into_a_slope() {
    use crate::tiles::trace_outline;
    // A slope rising to the right, in a cell 16 pixels square: pixel (x,
    // y) is seen when it's under the line from the bottom left to the top
    // right.
    let alpha: Vec<u8> = (0..16)
        .flat_map(|y| (0..16).map(move |x| u8::from(x + y >= 15) * 255))
        .collect();
    let outline = trace_outline(&alpha, [16, 16]);
    assert!((3..=6).contains(&outline.len()), "{outline:?}");
    for corner in [[16.0, 16.0], [16.0, 0.0]] {
        assert!(outline.contains(&corner), "{outline:?}");
    }
    // A full cell, or an empty one: nothing to trace.
    assert!(trace_outline(&[255; 256], [16, 16]).is_empty());
    assert!(trace_outline(&[0; 256], [16, 16]).is_empty());
    assert!(
        trace_outline(&[255; 3], [16, 16]).is_empty(),
        "too few pixels"
    );
}

#[test]
fn an_outline_collides_as_a_body_below_its_slopes_and_its_tops_as_lines() {
    use crate::tiles::outline_collision;
    // A half block: the bottom half of the cell, a body, nothing more.
    let half = outline_collision(
        &[[0.0, 8.0], [16.0, 8.0], [16.0, 16.0], [0.0, 16.0]],
        [16, 16],
    );
    assert_eq!(half.body, Some([[0.0, 0.0], [1.0, 0.5]]));
    assert!(half.lines.is_empty(), "{:?}", half.lines);
    // A slope on a step: a body a quarter high, the slope over it a line.
    let slope = outline_collision(
        &[[0.0, 12.0], [16.0, 0.0], [16.0, 16.0], [0.0, 16.0]],
        [16, 16],
    );
    assert_eq!(slope.body, Some([[0.0, 0.0], [1.0, 0.25]]));
    assert_eq!(slope.lines.len(), 1);
    let [a, b] = slope.lines[0];
    let (low, high) = if a[0] < b[0] { (a, b) } else { (b, a) };
    assert_eq!((low, high), ([0.0, 0.25], [1.0, 1.0]));
    // Either way round, the same.
    let mut back = vec![[0.0, 12.0], [16.0, 0.0], [16.0, 16.0], [0.0, 16.0]];
    back.reverse();
    assert_eq!(outline_collision(&back, [16, 16]), slope);
    assert_eq!(
        outline_collision(&[[0.0, 0.0], [1.0, 1.0]], [16, 16]),
        Default::default()
    );
}

#[test]
fn a_map_painting_with_sheets_names_them_and_writes_none_of_their_tiles() {
    let mut map = TileMap::new("", [16, 16]);
    map.sheets = vec!["a1b2c3d4e5f60718".into()];
    map.tiles = Arc::new(vec![Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        name: "Grass".into(),
        picture: "pic".into(),
        at: [0, 0],
        part: Some([0, 0, 16, 16]),
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        joins: String::new(),
        sides: 0,
        frames: Vec::new(),
        speed: FRAME_SPEED,
        random: Vec::new(),
        weight: 1,
        stands: 0,
        outline: Vec::new(),
    }]);
    let text = write(&map);
    assert!(!text.contains("Grass"), "its sheets hold its tiles: {text}");
    let read = read(&text).unwrap();
    assert_eq!(read.sheets, map.sheets);
    assert!(read.tiles.is_empty());
    // A tile with a part of its own shows that part, not a cell.
    assert_eq!(map.part_of(&map.tiles[0]), [0, 0, 16, 16]);
}

/// A map with Grass (one cell) and House (2 × 2 cells), as the editor
/// fills one in from a sprite sheet.
fn map_with_a_house() -> TileMap {
    let tile = |name: &str, asset: Option<AssetPart>| Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        name: name.into(),
        picture: "pic".into(),
        at: [0, 0],
        part: None,
        asset,
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        joins: String::new(),
        sides: 0,
        frames: Vec::new(),
        speed: FRAME_SPEED,
        random: Vec::new(),
        weight: 1,
        stands: 0,
        outline: Vec::new(),
    };
    let part = |at: [u32; 2]| {
        Some(AssetPart {
            name: "House".into(),
            at,
            span: [2, 2],
        })
    };
    let mut map = TileMap::new("pic", [16, 16]);
    map.tiles = Arc::new(vec![
        tile("Grass", None),
        tile("House", part([0, 0])),
        tile(&asset_cell_name("House", [1, 0]), part([1, 0])),
        tile(&asset_cell_name("House", [0, 1]), part([0, 1])),
        tile(&asset_cell_name("House", [1, 1]), part([1, 1])),
    ]);
    map
}

#[test]
fn an_asset_takes_every_cell_it_covers_and_goes_whole() {
    let mut map = map_with_a_house();
    map.paint((0, 0), Some("Grass"));
    map.paint((1, 1), Some("Grass"));
    // Painted over grass, it replaces what was there.
    assert!(map.paint((0, 0), Some("House")));
    assert_eq!(map.len(), 4);
    assert_eq!(map.get((0, 0)), Some("House"));
    assert_eq!(map.get((1, 1)), Some("House#1_1"));
    assert_eq!(
        map.shown_name((1, 1)),
        Some("House"),
        "game code reads House"
    );
    // Erasing any of its cells erases it all.
    assert!(map.paint((1, 0), None));
    assert_eq!(map.len(), 0);
    // Painting a tile into one of its cells takes it all away first.
    map.paint((0, 0), Some("House"));
    map.paint((0, 1), Some("Grass"));
    assert_eq!(map.len(), 1);
    assert_eq!(map.get((0, 1)), Some("Grass"));
    // Two houses side by side: painting one over the other's half takes
    // that one away whole.
    map.paint((0, 0), Some("House"));
    map.paint((2, 0), Some("House"));
    assert_eq!(map.len(), 8);
    map.paint((1, 0), Some("House"));
    assert_eq!(map.len(), 4, "both under it went");
    assert_eq!(map.get((1, 0)), Some("House"));
}

#[test]
fn an_asset_renamed_is_renamed_in_all_its_cells() {
    let mut map = map_with_a_house();
    map.paint((0, 0), Some("House"));
    let renames = [("House".to_string(), "Home".to_string())]
        .into_iter()
        .collect();
    assert!(map.rename_tiles(&renames));
    assert_eq!(map.get((0, 0)), Some("Home"));
    assert_eq!(map.get((1, 1)), Some("Home#1_1"));
}

#[test]
fn a_round_shape_s_outline_is_round_and_its_size() {
    let circle = RoundShape::circle([8.0, 8.0], 16.0);
    let points = circle.outline();
    assert!(points.len() >= 16 && points.len() <= MOST_OUTLINE_POINTS);
    for [x, y] in &points {
        let d = ((x - 8.0).powi(2) + (y - 8.0).powi(2)).sqrt();
        assert!((d - 8.0).abs() < 1e-3, "{x}, {y} is {d} from the middle");
    }
    let bounds = |points: &[[f32; 2]]| {
        points
            .iter()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
                [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ]
            })
    };
    // An upright capsule 6 wide and 14 high round 8, 8.
    let upright = RoundShape {
        capsule: true,
        centre: [8.0, 8.0],
        size: [6.0, 14.0],
    };
    let [l, t, r, b] = bounds(&upright.outline());
    assert!((l - 5.0).abs() < 1e-3 && (r - 11.0).abs() < 1e-3, "{l} {r}");
    assert!((t - 1.0).abs() < 1e-3 && (b - 15.0).abs() < 1e-3, "{t} {b}");
    // Sideways, it's as long across.
    let sideways = RoundShape {
        size: [14.0, 6.0],
        ..upright
    };
    let [l, t, r, b] = bounds(&sideways.outline());
    assert!((l - 1.0).abs() < 1e-3 && (r - 15.0).abs() < 1e-3, "{l} {r}");
    assert!((t - 5.0).abs() < 1e-3 && (b - 11.0).abs() < 1e-3, "{t} {b}");
}

#[test]
fn a_round_shape_is_kept_inside_its_cell() {
    let big = RoundShape::circle([1.0, 15.0], 40.0).fitted([16.0, 16.0]);
    assert_eq!(big.size, [16.0, 16.0]);
    assert_eq!(big.centre, [8.0, 8.0]);
    let tiny = RoundShape {
        capsule: true,
        centre: [0.0, 0.0],
        size: [0.0, 4.0],
    }
    .fitted([16.0, 8.0]);
    assert_eq!(tiny.size, [1.0, 4.0]);
    assert_eq!(tiny.centre, [0.5, 2.0]);
}

#[test]
fn a_round_shape_is_kept_with_its_tile_and_read_back() {
    let mut tile = Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: Some(RoundShape::circle([8.0, 8.0], 10.0)),
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: Vec::new(),
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
        joins: String::new(),
        sides: 0,
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        name: "Ball".into(),
        picture: "aaaaaaaaaaaaaaaa".into(),
        at: [0, 0],
    };
    tile.outline = tile.round.unwrap().outline();
    let text = toml::to_string(&tile).unwrap();
    let back: Tile = toml::from_str(&text).unwrap();
    assert_eq!(back, tile);
    assert!(
        !text.contains("capsule"),
        "a circle writes no capsule flag:\n{text}"
    );
}

#[test]
fn a_pivot_moves_a_tile_from_standing_on_its_cell_s_bottom_middle() {
    let mut map = TileMap::new("aaaaaaaaaaaaaaaa", [16, 16]);
    let mut tiles = map.tiles.to_vec();
    tiles.push(Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        round: None,
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        labels: Vec::new(),
        asset: None,
        part: Some([16, 0, 16, 16]),
        outline: Vec::new(),
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
        joins: String::new(),
        sides: 0,
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        name: "Lamp".into(),
        picture: "aaaaaaaaaaaaaaaa".into(),
        at: [0, 0],
    });
    map.tiles = std::sync::Arc::new(tiles);
    let lamp = map.tile("Lamp").unwrap().clone();
    assert_eq!(map.nudge(&lamp), [0.0, 0.0], "none: its bottom middle");
    // Its art two pixels left of the middle and three up from the bottom.
    let moved = Tile {
        pivot: Some([6.0, 13.0]),
        ..lamp
    };
    assert_eq!(
        map.nudge(&moved),
        [2.0, 3.0],
        "moved right and down to line up"
    );
}

#[test]
fn frames_play_over_and_over_back_and_forth_or_once() {
    let steps = |plays: Plays| (0..9).map(|s| plays.frame(s, 4)).collect::<Vec<_>>();
    assert_eq!(steps(Plays::Loop), [0, 1, 2, 3, 0, 1, 2, 3, 0]);
    assert_eq!(steps(Plays::BackAndForth), [0, 1, 2, 3, 2, 1, 0, 1, 2]);
    assert_eq!(steps(Plays::Once), [0, 1, 2, 3, 3, 3, 3, 3, 3]);
    assert_eq!(Plays::BackAndForth.frame(5, 1), 0, "one frame stays");
}

#[test]
fn a_tile_starting_at_random_starts_each_cell_somewhere_of_its_own() {
    let mut map = TileMap::new("aaaaaaaaaaaaaaaa", [16, 16]);
    let water = |random_start| Tile {
        plays: Plays::Loop,
        random_start,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: Vec::new(),
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: vec!["Water2".into(), "Water3".into(), "Water4".into()],
        speed: 4.0,
        joins: String::new(),
        sides: 0,
        solid: false,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        name: "Water".into(),
        picture: "aaaaaaaaaaaaaaaa".into(),
        at: [0, 0],
    };
    map.tiles = std::sync::Arc::new(vec![water(false)]);
    let together = water(false);
    let cells: Vec<(i32, i32)> = (0..40).map(|n| (n, n * 3)).collect();
    assert!(cells.iter().all(|c| together.shown_in(0.0, *c) == "Water"));
    let apart = water(true);
    let shown: std::collections::HashSet<&str> =
        cells.iter().map(|c| apart.shown_in(0.0, *c)).collect();
    assert!(shown.len() >= 3, "cells start apart: {shown:?}");
    assert_eq!(
        apart.shown_in(1.0, (2, 6)),
        apart.shown_in(1.0, (2, 6)),
        "always the same"
    );
}

#[test]
fn a_mirrored_house_fills_the_same_cells_and_goes_whole() {
    let mirrored = Turn::default().then_mirrored();
    let mut map = map_with_a_house();
    map.paint_turned((0, 0), Some("House"), mirrored);
    assert_eq!(map.len(), 4);
    assert_eq!(map.get((1, 0)), Some("House"), "its first cell, mirrored");
    assert!((0..2).all(|x| (0..2).all(|y| map.shown_name((x, y)) == Some("House"))));
    // Another beside it, as drawn: each is taken whole, on its own.
    map.paint((2, 0), Some("House"));
    map.paint((0, 1), Some("Grass"));
    assert_eq!(map.len(), 5);
    assert_eq!(map.shown_name((2, 1)), Some("House"));
    // What stands up is mirrored, never laid on its side.
    let mut tiles = map.tiles.to_vec();
    for tile in tiles.iter_mut().filter(|t| t.name == "House") {
        tile.stands = 1;
    }
    map.tiles = Arc::new(tiles);
    map.paint_turned((8, 8), Some("House"), mirrored.then_turned());
    assert_eq!(map.turn((8, 8)), mirrored);
}

#[test]
fn an_area_painted_at_once_is_as_each_cell_painted() {
    let mut at_once = map_with_a_house();
    at_once.paint((2, 2), Some("House"));
    let mut each = at_once.clone();
    assert!(at_once.paint_area((3, 3), (0, 0), Some("Grass")));
    for (x, y) in (0..4).flat_map(|x| (0..4).map(move |y| (x, y))) {
        each.paint((x, y), Some("Grass"));
    }
    assert!(at_once.cells().eq(each.cells()));
    assert!(at_once.paint_area((0, 0), (4, 2), Some("House")));
    let houses = at_once.cells().filter(|(_, n)| *n == "House").count();
    assert_eq!(houses, 2, "side by side where they fit whole");
    assert!(at_once.paint_area((-9, -9), (9, 9), None));
    assert!(at_once.is_empty());
    assert!(!at_once.paint_area((-FARTHEST, 0), (FARTHEST, 9), Some("Grass")));
}
