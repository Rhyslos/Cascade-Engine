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

/// A model of one triangle hung on two bones, with an animation called `name`.
fn with_bones(name: &str) -> String {
    let numbers = |all: &[f32]| -> Vec<u8> { all.iter().flat_map(|v| v.to_le_bytes()).collect() };
    let mut bytes = numbers(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    bytes.extend(numbers(&[0.0, 1.0]));
    bytes.extend(numbers(&[0.0, 1.0, 0.0, 0.0, 1.0, 1.0]));
    let data = base64(&bytes);
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0,1]}}],
"nodes":[{{"name":"Hips","translation":[0,1,0]}},{{"mesh":0,"name":"Body"}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
"animations":[{{"name":"{name}","samplers":[{{"input":1,"output":2}}],
"channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}}]}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}},
{{"bufferView":1,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[1]}},
{{"bufferView":2,"componentType":5126,"count":2,"type":"VEC3"}}],
"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":8}},
{{"buffer":0,"byteOffset":44,"byteLength":24}}],
"buffers":[{{"byteLength":68,"uri":"data:application/octet-stream;base64,{data}"}}]}}"#
    )
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut made = String::new();
    for three in bytes.chunks(3) {
        let all = [0, 1, 2].map(|n| u32::from(*three.get(n).unwrap_or(&0)));
        let whole = all[0] << 16 | all[1] << 8 | all[2];
        for n in 0..4 {
            let letter = LETTERS[(whole >> (18 - 6 * n) & 63) as usize] as char;
            made.push(if n <= three.len() { letter } else { '=' });
        }
    }
    made
}

#[test]
fn it_has_another_files_animations_till_thats_gone() {
    let (mut editor, base) = page("others");
    let root = base.join("Yard");
    std::fs::write(root.join("hero.gltf"), with_bones("Walk")).unwrap();
    std::fs::write(root.join("moves.gltf"), with_bones("Climb")).unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.open_model("hero.gltf");
    let moves = dragged(&editor, "moves.gltf").id.unwrap();
    editor.model_borrows(vec![moves.as_str().to_string()]);
    let id = editor.model_page.seen().unwrap();
    let ctx = egui::Context::default();
    let names = |editor: &Editor| -> Vec<String> {
        let known = editor.models.known3(id);
        let owns = known.into_iter().flat_map(|known| known.owns());
        owns.map(|own| own.name.to_string()).collect()
    };
    for _ in 0..500 {
        editor.keep_models(&ctx);
        if names(&editor).len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(names(&editor), ["Walk", "Climb"]);
    assert!(editor.save_model());
    let library = editor.library.as_ref().unwrap();
    let of_code = editor.models.names(library).1.clips;
    assert_eq!(of_code, ["Climb", "Walk"]);
    let from = editor.models.with_animations(library, id);
    assert_eq!((from.len(), from[0].1.as_str()), (1, "moves"));
    assert!(from[0].3 > 0, "their bones are called alike");
    std::fs::remove_file(root.join("moves.gltf")).unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.keep_models(&ctx);
    assert_eq!(names(&editor), ["Walk"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_model_whose_file_is_gone_says_so_on_its_page() {
    let (mut editor, base) = page("gone");
    let ctx = egui::Context::default();
    let id = editor.model_page.seen().unwrap();
    assert_eq!(editor.why_unseen(id), "Being read…");
    let wait = |editor: &mut Editor, there: bool| {
        for _ in 0..500 {
            editor.keep_models(&ctx);
            if editor.models.about(id.as_str()).is_some() == there {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    };
    assert!(wait(&mut editor, true));
    std::fs::remove_file(base.join("Yard").join("two.obj")).unwrap();
    editor.library.as_mut().unwrap().rescan();
    assert!(wait(&mut editor, false));
    let said = editor.why_unseen(id);
    assert!(said.contains("gone from the project"), "{said}");
    let _ = std::fs::remove_dir_all(&base);
}
