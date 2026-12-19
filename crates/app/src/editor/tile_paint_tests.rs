use super::*;
use proptest::prelude::*;

#[test]
fn a_line_of_cells_leaves_no_gaps_and_has_both_ends() {
    assert_eq!(cells_between((0, 0), (0, 0)), vec![(0, 0)]);
    assert_eq!(
        cells_between((0, 0), (3, 0)),
        vec![(0, 0), (1, 0), (2, 0), (3, 0)]
    );
    assert_eq!(cells_between((2, 2), (0, 0)), vec![(2, 2), (1, 1), (0, 0)]);
    let long = cells_between((-5, 1), (7, -3));
    assert_eq!(long.first(), Some(&(-5, 1)));
    assert_eq!(long.last(), Some(&(7, -3)));
    for pair in long.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(
            (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1,
            "{a:?} to {b:?}"
        );
    }
}

#[test]
fn the_cell_under_a_point_counts_from_the_map_s_place_either_way() {
    let seen = Transform::at([10.0, 5.0]);
    let cell = [1.0, 1.0];
    assert_eq!(cell_at(&seen, cell, [10.5, 5.5]), (0, 0));
    assert_eq!(cell_at(&seen, cell, [9.5, 4.5]), (-1, -1));
    assert_eq!(cell_at(&seen, cell, [12.99, 5.0]), (2, 0));
    let mirrored = Transform {
        flip_x: true,
        ..seen
    };
    assert_eq!(
        cell_at(&mirrored, cell, [10.5, 5.5]),
        (-1, 0),
        "mirrored, cells run the other way"
    );
    let doubled = Transform { scale: 2.0, ..seen };
    assert_eq!(cell_at(&doubled, cell, [11.5, 5.5]), (0, 0));
    assert_eq!(
        cell_at(&seen, cell, [f32::MAX, 0.0]).0,
        game::tiles::FARTHEST + 1,
        "far off is held at the edge"
    );
}

#[test]
fn a_map_s_cell_is_its_tiles_size_in_world_units() {
    let map = TileMap::new("p", [16, 8]);
    assert_eq!(cell_units(&map, 16.0), [1.0, 0.5]);
    assert!(cell_units(&map, 0.0).iter().all(|v| v.is_finite()));
}

proptest! {
    #[test]
    fn a_cell_s_middle_is_inside_that_cell_however_the_map_stands(
        px in -50.0f32..50.0, py in -50.0f32..50.0, turn in -6.3f32..6.3,
        scale in 0.25f32..4.0, flip: bool, x in -30i32..30, y in -30i32..30,
    ) {
        let seen = Transform { rotation: turn, scale, flip_x: flip, ..Transform::at([px, py]) };
        let cell = [1.0, 0.75];
        let corners = cell_corners(&seen, cell, (x, y));
        let middle = [
            corners.iter().map(|c| c[0]).sum::<f32>() / 4.0,
            corners.iter().map(|c| c[1]).sum::<f32>() / 4.0,
        ];
        prop_assert_eq!(cell_at(&seen, cell, middle), (x, y));
    }

    #[test]
    fn a_line_is_joined_cell_to_cell(a in (-40i32..40, -40i32..40), b in (-40i32..40, -40i32..40)) {
        let line = cells_between(a, b);
        prop_assert_eq!(line.first(), Some(&a));
        prop_assert_eq!(line.last(), Some(&b));
        for pair in line.windows(2) {
            prop_assert!((pair[0].0 - pair[1].0).abs() <= 1 && (pair[0].1 - pair[1].1).abs() <= 1);
        }
    }
}

#[test]
fn a_rectangle_paints_every_cell_inside_it_either_way_it_is_drawn() {
    let cells = cells_in_rectangle((2, 1), (0, 0));
    assert_eq!(cells, vec![(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)]);
    assert_eq!(cells_in_rectangle((3, 3), (3, 3)), vec![(3, 3)]);
    // A huge drag stops at the most one stroke may paint.
    assert_eq!(
        cells_in_rectangle((0, 0), (5000, 5000)).len(),
        game::tiles::MOST_FILLED
    );
}

#[test]
fn a_line_paints_the_cells_between_its_ends() {
    assert_eq!(
        shape_cells(PaintTool::Line, (0, 0), (3, 0)),
        vec![(0, 0), (1, 0), (2, 0), (3, 0)]
    );
    assert_eq!(shape_cells(PaintTool::Rectangle, (0, 0), (1, 1)).len(), 4);
}

#[test]
fn erase_has_a_key_says_how_to_clear_a_patch_and_clears_a_rectangle() {
    let (_, _, name, key) = PaintTool::ALL
        .iter()
        .find(|(tool, ..)| *tool == PaintTool::Erase)
        .unwrap();
    assert_eq!(*key, Some(egui::Key::E));
    assert!(name.contains("Shift + drag"), "{name}");
    assert_eq!(shape_cells(PaintTool::Erase, (2, 2), (0, 0)).len(), 9);
    // No other tool, nor a transform tool, takes its key.
    let keys: Vec<_> = PaintTool::ALL.iter().filter_map(|(.., k)| *k).collect();
    let mut unique = keys.clone();
    unique.sort_by_key(|k| k.name());
    unique.dedup();
    assert_eq!(keys.len(), unique.len());
    assert!(
        super::super::transform_tools::Tool::ALL
            .iter()
            .all(|(.., k)| *k != egui::Key::E)
    );
}

#[test]
fn with_values_in_hand_painting_sets_the_value_and_erasing_unsets_it() {
    use game::tiles::CellValue;
    let mut editor = Editor::headless();
    editor.world = game::World::default();
    let id = editor.world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("", [16, 16]);
    map.set((0, 0), Some("Grass"));
    editor.world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    editor.painting.values = true;
    editor.painting.value = Some(("Days".into(), CellValue::Number(3.0)));
    assert!(editor.paint_cell(id, (0, 0), Some("")));
    assert!(
        editor.paint_cell(id, (4, 4), Some("")),
        "a cell with no tile keeps values too"
    );
    let map = editor.world.get(id).unwrap().tiles.as_deref().unwrap();
    assert_eq!(map.value((0, 0), "Days"), Some(&CellValue::Number(3.0)));
    assert_eq!(map.get((0, 0)), Some("Grass"), "its tile is left alone");
    assert!(editor.paint_cell(id, (0, 0), None), "erased");
    let map = editor.world.get(id).unwrap().tiles.as_deref().unwrap();
    assert_eq!(map.value((0, 0), "Days"), None);
    // Back to tiles: the tools paint tiles again.
    editor.painting.values = false;
    assert!(editor.paint_cell(id, (1, 0), Some("Soil")));
}

#[test]
fn a_new_layer_is_an_empty_copy_of_the_map_drawn_just_over_it() {
    let mut editor = crate::editor::Editor::headless();
    editor.world = game::World::default();
    let ground = editor
        .world
        .spawn("Ground", game::world::Transform::at([2.0, 1.0]));
    let mut map = game::tiles::TileMap::new("pic", [16, 16]);
    map.file = "a1b2c3d4e5f60718".into();
    map.paint((0, 0), Some("Grass"));
    {
        let entity = editor.world.get_mut(ground).unwrap();
        entity.tiles = Some(Box::new(map));
        entity.draw = Some(Box::new(game::drawing::Draw {
            layer: Some("Background".into()),
            order: 2,
            sort_point: 0.0,
        }));
    }
    editor.commit("Start");
    editor.new_tile_layer(ground);
    let [layer] = editor.selection.ids() else {
        panic!("the new layer is picked");
    };
    let layer = *layer;
    let made = editor.world.get(layer).unwrap();
    assert_eq!(made.name, "GroundLayer");
    let tiles = made.tiles.as_deref().unwrap();
    assert_eq!(tiles.file, "a1b2c3d4e5f60718", "the same file");
    assert_eq!(tiles.len(), 0, "its own cells, none yet");
    let draw = made.draw.as_deref().unwrap();
    assert_eq!(draw.layer.as_deref(), Some("Background"));
    assert_eq!(draw.order, 3, "just over it");
    assert_eq!(editor.world.local(layer).unwrap().position, [2.0, 1.0]);
    editor.carry_out(crate::editor::Command::Undo);
    assert!(editor.world.get(layer).is_none());
}
