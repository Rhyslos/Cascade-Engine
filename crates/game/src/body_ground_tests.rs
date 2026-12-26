use super::*;
use crate::colliders::Shape;
use crate::tiles::Tile;
use std::sync::Arc;

/// A tile with nothing set.
pub(crate) fn plain_tile() -> Tile {
    toml::from_str("name = \"\"\npicture = \"\"\nat = [0, 0]").unwrap()
}

fn map(rows: &[&str]) -> TileMap {
    let mut map = TileMap::new("tiles", [16, 16]);
    let tile = |name: &str, outline: Vec<[f32; 2]>| Tile {
        name: name.to_string(),
        outline,
        ..plain_tile()
    };
    map.tiles = Arc::new(vec![
        tile("Grass", Vec::new()),
        // Rising to the right: its corner at the top right.
        tile("Up", vec![[0.0, 16.0], [16.0, 16.0], [16.0, 0.0]]),
        tile(
            "Half",
            vec![[0.0, 8.0], [16.0, 8.0], [16.0, 16.0], [0.0, 16.0]],
        ),
    ]);
    for (y, row) in rows.iter().rev().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let name = match c {
                '#' => "Grass",
                '/' => "Up",
                '_' => "Half",
                _ => continue,
            };
            map.set((x as i32, y as i32), Some(name));
        }
    }
    map
}

fn traced(map: &TileMap, square: Cell) -> Vec<GroundPiece> {
    let collider = Collider::solid(Shape::Tiles);
    let solid = Solid {
        map,
        collider: &collider,
    };
    solid.trace(square).into_iter().map(|(p, _)| p).collect()
}

#[test]
fn a_block_of_tiles_is_four_edges_joined_all_round() {
    let map = map(&["###", "###"]);
    let pieces = traced(&map, (0, 0));
    assert_eq!(pieces.len(), 4, "{pieces:?}");
    for piece in &pieces {
        // The next one starts where this ends, and knows where it came from.
        let next = pieces.iter().find(|p| p.from == piece.to).unwrap();
        let same_way = |a: V2, b: V2| a.direction().0 == b.direction().0;
        assert!(same_way(
            piece.after.unwrap() - piece.to,
            next.to - next.from
        ));
        assert!(same_way(
            next.from - next.before.unwrap(),
            piece.to - piece.from
        ));
    }
    // Its top runs from right to left, solid under it.
    assert!(
        pieces
            .iter()
            .any(|p| p.from == v2(3.0, 2.0) && p.to == v2(0.0, 2.0))
    );
}

#[test]
fn ground_goes_on_over_the_edge_of_a_square() {
    let row = "#".repeat(20);
    let map = map(&[&row]);
    let (left, right) = (traced(&map, (0, 0)), traced(&map, (1, 0)));
    let top = |pieces: &[GroundPiece]| {
        *pieces
            .iter()
            .find(|p| p.from.y == 1.0 && p.to.y == 1.0)
            .unwrap()
    };
    let (left, right) = (top(&left), top(&right));
    assert_eq!((left.from, left.to), (v2(16.0, 1.0), v2(0.0, 1.0)));
    assert_eq!(left.before, Some(v2(17.0, 1.0)), "seen from its own square");
    assert_eq!((right.from, right.to), (v2(4.0, 1.0), v2(0.0, 1.0)));
    assert_eq!(right.after, Some(v2(-1.0, 1.0)));
}

#[test]
fn a_slope_leads_onto_the_tile_after_it() {
    let map = map(&[" /#", "###"]);
    let pieces = traced(&map, (0, 0));
    let slope = pieces
        .iter()
        .find(|p| p.from == v2(2.0, 2.0) && p.to == v2(1.0, 1.0))
        .unwrap();
    assert_eq!(slope.before, Some(v2(3.0, 2.0)));
    assert_eq!(slope.after, Some(v2(0.0, 1.0)));
    // Nothing stands up between the slope and the tile it meets.
    assert!(!pieces.iter().any(|p| p.from.x == 2.0 && p.to.x == 2.0));
}

#[test]
fn half_a_neighbour_hides_half_an_edge() {
    let map = map(&["#_"]);
    let pieces = traced(&map, (0, 0));
    let side: Vec<_> = pieces
        .iter()
        .filter(|p| p.from.x == 1.0 && p.to.x == 1.0)
        .collect();
    assert_eq!(side.len(), 1);
    assert_eq!((side[0].from, side[0].to), (v2(1.0, 0.5), v2(1.0, 1.0)));
}

#[test]
fn corners_that_only_touch_go_round_the_gap() {
    let map = map(&[" #", "# "]);
    let pieces = traced(&map, (0, 0));
    assert_eq!(pieces.len(), 8);
    let side = pieces
        .iter()
        .find(|p| p.from == v2(1.0, 0.0) && p.to == v2(1.0, 1.0))
        .unwrap();
    assert_eq!(side.after, Some(v2(2.0, 1.0)));
}

#[test]
fn a_place_is_solid_only_inside_whats_painted() {
    let map = map(&["/_"]);
    let collider = Collider::solid(Shape::Tiles);
    let solid = Solid {
        map: &map,
        collider: &collider,
    };
    for (at, is) in [
        ([0.8, 0.5], true),
        ([0.3, 0.5], false),
        ([1.5, 0.4], true),
        ([1.5, 0.6], false),
        ([2.5, 0.4], false),
    ] {
        assert_eq!(solid.holds(V2::from(at)), is, "{at:?}");
    }
}
