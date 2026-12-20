use super::*;

#[test]
fn a_click_paints_with_one_tile_and_ctrl_clicks_make_a_mix() {
    let mut editor = Editor::headless();
    editor.pick_to_paint("Grass", false);
    assert_eq!(editor.painting.with.as_deref(), Some("Grass"));
    assert!(!editor.painting.random);
    assert_eq!(editor.painting.tool, Some(PaintTool::Brush));
    editor.pick_to_paint("Flowers", true);
    editor.pick_to_paint("Stones", true);
    assert!(editor.painting.random);
    let names: Vec<&str> = editor
        .painting
        .mix
        .iter()
        .map(|(n, _)| n.as_str())
        .collect();
    assert_eq!(names, vec!["Grass", "Flowers", "Stones"]);
    // Ctrl + click on one in the mix takes it out; the last one stays.
    editor.pick_to_paint("Stones", true);
    editor.pick_to_paint("Flowers", true);
    assert!(!editor.painting.random);
    editor.pick_to_paint("Grass", true);
    assert_eq!(editor.painting.mix.len(), 1, "never an empty brush");
    // A plain click starts again with one.
    editor.pick_to_paint("Flowers", true);
    editor.pick_to_paint("Path", false);
    assert_eq!(editor.painting.mix, vec![("Path".to_string(), 1)]);
    assert!(!editor.painting.random);
}

#[test]
fn the_drawer_s_tags_are_its_tiles_sheet_tags_each_once() {
    let tile = |name: &str, labels: &[&str]| {
        let mut t = crate::editor::sheet_page::plain_tile(name, "pic", None);
        t.labels = labels.iter().map(|l| (*l).to_string()).collect();
        t
    };
    let tiles = vec![
        tile("Grass", &["Ground"]),
        tile("Path", &["Ground", "Roads"]),
        tile("Rock", &[]),
    ];
    assert_eq!(
        labels_of(&tiles),
        vec!["Ground".to_string(), "Roads".to_string()]
    );
}
