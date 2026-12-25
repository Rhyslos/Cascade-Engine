use super::*;
use game::world::{Look, Transform, World};

#[test]
fn past_the_limit_pictures_the_level_doesn_t_show_are_let_go_and_read_again() {
    let Some(gpu) = crate::scale_tests::hidden_gpu() else {
        eprintln!("no GPU here: the test didn't run");
        return;
    };
    let inside = std::env::temp_dir().join(format!("cas-loading-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Game").unwrap().root;
    // Each 512 pixels a side: a megabyte.
    for n in 0..3 {
        image::RgbaImage::from_pixel(512, 512, image::Rgba([n * 80, 0, 0, 255]))
            .save(root.join(format!("p{n}.png")))
            .unwrap();
    }
    let mut editor = Editor::new(&gpu).unwrap();
    editor.open_project(&root).unwrap();
    let library = editor.library.as_ref().unwrap();
    let keys: Vec<String> = library
        .pictures()
        .map(|e| e.id.unwrap().as_str().to_string())
        .collect();
    let level = |shown: &[usize]| {
        let mut world = World::default();
        for n in shown {
            let id = world.spawn("Thing", Transform::default());
            world.get_mut(id).unwrap().look = Some(Look::new(&keys[*n]));
        }
        world
    };
    let loaded = |editor: &mut Editor, shown: &[usize]| -> Vec<bool> {
        editor.world = level(shown);
        editor.load_pictures(&gpu);
        keys.iter()
            .map(|k| editor.pictures.contains_key(k))
            .collect()
    };
    assert_eq!(loaded(&mut editor, &[0, 1]), [true, true, false]);
    // With no limit, all are kept.
    assert_eq!(loaded(&mut editor, &[2]), [true, true, true]);
    editor.pictures.remove(&keys[2]);
    let project = editor.project.as_mut().unwrap();
    project.file.graphics.pictures_kept = 2;
    // One of the others made room.
    let now = loaded(&mut editor, &[2]);
    assert!(now[2] && now[0] != now[1], "{now:?}");
    assert_eq!(loaded(&mut editor, &[0, 2]), [true, false, true]);
    // What the level shows is never let go, however much it takes.
    assert_eq!(loaded(&mut editor, &[0, 1, 2]), [true, true, true]);
    let _ = std::fs::remove_dir_all(inside);
}
