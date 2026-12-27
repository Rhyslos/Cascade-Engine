use super::*;
use game::solid3::Collider3;

const TWO: &str = "mtllib two.mtl\nv 0 0 0\nv 1 0 0\nv 0 2 0\nv 0 0 1\no Top\nusemtl Red\nf 1 2 3\no Foot\nusemtl Blue\nf 1 2 4\nf 1 3 4\nf 2 3 4\n";

/// A 3D project with a model of two pieces, open on its page.
fn page(name: &str) -> (Editor, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!("cascade-page-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let root = crate::project::create_in(&base, "Yard", true).unwrap().root;
    std::fs::write(root.join("two.obj"), TWO).unwrap();
    std::fs::write(
        root.join("two.mtl"),
        "newmtl Red\nKd 1 0 0\nnewmtl Blue\nKd 0 0 1\n",
    )
    .unwrap();
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    editor.open_model("two.obj");
    (editor, base)
}

fn dragged(editor: &Editor, path: &str) -> Dragged {
    Dragged::of(editor.library.as_ref().unwrap().at(path).unwrap())
}

#[test]
fn every_one_of_a_model_is_as_its_page_has_it_before_its_saved_and_after() {
    let (mut editor, base) = page("is");
    assert_eq!(editor.front(), Front::Model);
    let two = dragged(&editor, "two.obj");
    editor.place_model(&two, [0.0; 3]);
    let id = editor.selection.ids()[0];
    let is = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    is.collider = Some(Collider3::default());
    editor.give_models_now();
    let high = |editor: &Editor| editor.world.own_box3(id).unwrap()[1][1];
    assert_eq!(high(&editor), 2.0);
    // Tried on, not saved: it's as big, wears it, and is solid so.
    let stone = dragged(&editor, "materials/Stone.cmaterial");
    editor.model_wears("Blue", &stone);
    let open = editor.model_page.files.front_mut().unwrap();
    assert!(open.unsaved);
    (open.file.size, open.file.pieces) = (3.0, Some(8));
    editor.see_model();
    let ctx = egui::Context::default();
    for _ in 0..500 {
        editor.keep_models(&ctx);
        if high(&editor) == 6.0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(high(&editor), 6.0);
    let key = stone.id.unwrap();
    assert_eq!(
        editor.world.worn3(id),
        Some(key.as_str()),
        "most of it is Blue"
    );
    assert_eq!(editor.world.cut_into3(id), Some(8));
    // One of them wears something else on its own.
    let wood = dragged(&editor, "materials/Wood.cmaterial").id.unwrap();
    let own = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    let own = own.model.as_mut().unwrap();
    own.materials.insert("Blue".into(), wood.as_str().into());
    assert_eq!(editor.world.worn3(id), Some(wood.as_str()));
    // Closed without being saved it's as it was; saved, it stays so.
    assert!(editor.save_model());
    editor.close_model_at("two.obj");
    let kept = editor
        .library
        .as_ref()
        .unwrap()
        .at("two.obj")
        .unwrap()
        .model
        .clone();
    let kept = kept.unwrap();
    assert_eq!((kept.size, kept.pieces), (3.0, Some(8)));
    let mut again = Editor::headless();
    again.open_project(&base.join("Yard")).unwrap();
    let read = again
        .library
        .as_ref()
        .unwrap()
        .at("two.obj")
        .unwrap()
        .model
        .clone();
    assert_eq!(read, Some(kept));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn its_pieces_have_their_names_and_materials_and_undo_takes_back_whats_worn() {
    let (mut editor, base) = page("pieces");
    let ctx = egui::Context::default();
    let id = editor.model_page.seen().unwrap();
    for _ in 0..500 {
        editor.keep_models(&ctx);
        if editor.models.about(id.as_str()).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let about = editor.models.about(id.as_str()).unwrap();
    let named = |n: usize| {
        let piece = &about.pieces[n];
        let own = &about.materials[piece.material];
        (piece.name.as_str(), own.name.as_str(), piece.triangles)
    };
    assert_eq!(about.pieces.len(), 2);
    assert_eq!(named(0), ("Top", "Red", [0, 1]));
    assert_eq!(named(1), ("Foot", "Blue", [1, 4]));
    assert_eq!(about.materials[0].colour, [255, 0, 0]);
    let stone = dragged(&editor, "materials/Stone.cmaterial");
    editor.model_wears("Red", &stone);
    assert_eq!(editor.model_page.worn().count(), 1);
    editor.step_model(true);
    assert_eq!(editor.model_page.worn().count(), 0);
    let _ = std::fs::remove_dir_all(&base);
}
