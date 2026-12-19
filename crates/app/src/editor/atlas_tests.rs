use super::*;
use crate::library::Library;

fn piece(x: u32, y: u32, w: u32, h: u32) -> Piece {
    Piece {
        name: BOX.to_string(),
        x,
        y,
        w,
        h,
    }
}

/// An editor with a project holding a 32 × 16 picture, and a sprite
/// showing it: the editor, the sprite and the folder (to take away).
fn sprite_editor(tag: &str) -> (Editor, EntityId, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("cas-atlas-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([10, 200, 40, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    let picture = editor
        .library
        .as_ref()
        .unwrap()
        .at("town.png")
        .and_then(|e| e.id)
        .unwrap();
    editor.world = super::super::library_panel::sprite_world("House", picture.as_str());
    let id = editor.world.iter().next().unwrap().0;
    (editor, id, folder)
}

#[test]
fn a_sprite_shows_one_shape_the_newest_box_drawn_taking_the_old_one_s_place() {
    let (mut editor, id, folder) = sprite_editor("one");
    editor.open_atlas(&egui::Context::default(), id);
    let cutting = &mut editor.atlas.as_mut().unwrap().cutting;
    assert!(cutting.boxes.is_empty(), "uncut, the whole picture");
    assert_eq!(cut_of(&cutting.boxes), None);
    cutting.boxes.push(piece(0, 0, 8, 8));
    cutting.boxes.push(piece(16, 4, 10, 12));
    one_box(cutting);
    assert_eq!(cut_of(&cutting.boxes), Some([16, 4, 10, 12]));
    assert_eq!(cutting.picked, Some(0));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_cut_kept_is_one_undo_step_and_opens_again_as_its_box() {
    let (mut editor, id, folder) = sprite_editor("keep");
    editor.commit("Start");
    editor.set_cut(id, Some([16, 4, 10, 12]));
    let look = editor.world.get(id).unwrap().look.clone().unwrap();
    assert_eq!(look.cut_part(), Some([16, 4, 10, 12]));
    assert_eq!(editor.message.as_deref(), Some("Cut House's picture"));
    // Its Atlas opens with the cut as its box.
    editor.open_atlas(&egui::Context::default(), id);
    let cutting = &editor.atlas.as_ref().unwrap().cutting;
    assert_eq!(cut_of(&cutting.boxes), Some([16, 4, 10, 12]));
    assert_eq!(
        cutting.grid.cell,
        [16, 16],
        "the grid snaps to a unit's pixels"
    );
    // Undone, the whole picture again.
    editor.carry_out(crate::editor::Command::Undo);
    assert_eq!(
        editor.world.get(id).unwrap().look.as_ref().unwrap().cut,
        None
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn whole_picture_takes_the_cut_away_and_a_look_without_a_picture_says_why() {
    let (mut editor, id, folder) = sprite_editor("whole");
    editor.set_cut(id, Some([0, 0, 4, 4]));
    editor.set_cut(id, None);
    assert_eq!(
        editor.world.get(id).unwrap().look.as_ref().unwrap().cut,
        None
    );
    assert_eq!(
        editor.message.as_deref(),
        Some("Show House's whole picture")
    );
    editor.world.get_mut(id).unwrap().look = Some(game::world::Look::new(game::world::NO_PICTURE));
    editor.open_atlas(&egui::Context::default(), id);
    assert!(editor.atlas.is_none());
    assert!(
        editor
            .message
            .as_deref()
            .is_some_and(|m| m.contains("choose its Picture first")),
        "{:?}",
        editor.message
    );
    let _ = std::fs::remove_dir_all(&folder);
}
