use super::*;
use crate::library::Library;
use game::palettes::Swap;
use game::world::{Look, Transform};

const RED: Rgb = [200, 30, 30];
const BLUE: Rgb = [40, 90, 220];

fn palette(name: &str) -> Palette {
    Palette {
        name: name.into(),
        swaps: vec![Swap {
            from: RED,
            to: BLUE,
        }],
    }
}

/// An editor with a project holding a picture, half red and half black, and
/// a slime showing it; the folder, to take away.
fn slime_editor(tag: &str) -> (Editor, EntityId, std::path::PathBuf) {
    let inside = std::env::temp_dir().join(format!("cas-palettes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let project = crate::project::create(&inside, "Meadow").unwrap();
    let picture = image::RgbaImage::from_fn(8, 4, |x, _| match x {
        0..=4 => image::Rgba([200, 30, 30, 255]),
        5 => image::Rgba([9, 9, 9, 0]),
        _ => image::Rgba([0, 0, 0, 255]),
    });
    picture.save(project.root.join("slime.png")).unwrap();
    let mut editor = Editor::headless();
    let library = Library::open(&project.root);
    let key = library.at("slime.png").and_then(|e| e.id).unwrap();
    editor.library = Some(library);
    editor.project = Some(project);
    editor.world = World::default();
    let id = editor.world.spawn("Slime", Transform::default());
    editor.world.get_mut(id).unwrap().look = Some(Look::new(key.as_str()));
    editor.commit("Start");
    (editor, id, inside)
}

fn drawn(editor: &Editor, id: EntityId) -> Option<&str> {
    let look = editor.world.get(id)?.look.as_ref()?;
    look.palette.as_deref()
}

#[test]
fn a_new_palette_starts_from_the_picture_s_colours_and_goes_on_the_look() {
    let (mut editor, id, folder) = slime_editor("new");
    editor.open_palette(&egui::Context::default(), Asked::New(vec![id]));
    let mut window = editor.palette_window.take().unwrap();
    assert_eq!(window.colours, [RED, [0, 0, 0]], "the see-through left out");
    window.palette.name = "Blue".into();
    window.palette.set(RED, BLUE);
    editor.keep_palette(window);
    assert_eq!(drawn(&editor, id), Some("Blue"));
    let kept = crate::project::open(&editor.project.as_ref().unwrap().root).unwrap();
    assert_eq!(kept.file.palettes, [palette("Blue")]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_palette_renamed_or_deleted_is_followed_by_the_open_level() {
    let (mut editor, id, folder) = slime_editor("follow");
    editor.set_palettes(vec![palette("Blue")]);
    editor.give_palette(&[id], Some("Blue"));
    editor.rename_palette("Blue", "Frozen");
    assert_eq!(drawn(&editor, id), Some("Frozen"));
    // Changed and renamed in the pop-up: the same.
    editor.open_palette(
        &egui::Context::default(),
        Asked::Edit("Frozen".into(), Some(id)),
    );
    let mut window = editor.palette_window.take().unwrap();
    window.palette.name = " Icy ".into();
    editor.keep_palette(window);
    assert_eq!(drawn(&editor, id), Some("Icy"));
    editor.duplicate_palette(&palette("Icy"));
    let names: Vec<&str> = editor.project_palettes().iter().map(|p| &*p.name).collect();
    assert_eq!(names, ["Icy", "Icy2"]);
    editor.delete_palette("Icy");
    assert_eq!(drawn(&editor, id), None);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn palette_names_are_ones_game_code_can_use_each_once() {
    let palettes = [palette("Blue")];
    assert_eq!(palette_name_trouble(&palettes, "Blue", "Blue"), None);
    assert_eq!(palette_name_trouble(&palettes, "", "Red"), None);
    for wrong in ["", "Blue", "2Red", "ice cold", "end"] {
        let why = palette_name_trouble(&palettes, "", wrong);
        assert!(why.is_some(), "{wrong}");
    }
}

#[test]
fn a_palette_the_project_lacks_is_a_warning_on_its_entity() {
    let (mut editor, id, folder) = slime_editor("lacks");
    editor.give_palette(&[id], Some("Gone"));
    let found = palette_problems(&editor.world, editor.project_palettes());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].cause, Cause::Entity(id));
    assert!(found[0].words.contains("Gone"), "{}", found[0].words);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn only_looks_in_a_palette_show_its_copy_of_their_picture() {
    let mut world = World::default();
    let own = world.spawn("Own", Transform::default());
    let blue = world.spawn("Blue", Transform::default());
    for id in [own, blue] {
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    world.get_mut(blue).unwrap().look.as_mut().unwrap().palette = Some("Blue".into());
    let (slime, copy, other) = (PictureId::nth(0), PictureId::nth(1), PictureId::nth(2));
    let made = Recoloured::from([("Blue".into(), HashMap::from([(slime, copy)]))]);
    let mut shown: Vec<_> = [(own, slime), (blue, slime), (blue, other)]
        .map(|(id, picture)| (id, render::Sprite::new(picture, [0.0, 0.0])))
        .to_vec();
    crate::level_sprites::recolour(&world, &mut shown, &made);
    let pictures: Vec<PictureId> = shown.iter().map(|(_, s)| s.picture).collect();
    assert_eq!(pictures, [slime, copy, other]);
}

#[test]
fn a_colour_picked_in_the_pop_up_changes_the_palette() {
    use crate::ui::test_window::{Window, click};
    let mut window = Window::high(900.0);
    let mut open = PaletteWindow {
        asked: Asked::New(Vec::new()),
        palette: Palette::default(),
        first: true,
        sample: None,
        colours: vec![RED],
        left_out: 0,
    };
    let mut draw = |ui: &mut Ui| {
        egui::Modal::new(egui::Id::new("palette")).show(ui.ctx(), |ui| {
            ui.set_width(size::DIALOG_W);
            open.contents(ui);
        });
    };
    for _ in 0..3 {
        window.frame(vec![], &mut draw);
    }
    let at = window.find("#C81E1E becomes");
    click(&mut window, at.center(), &mut draw);
    for _ in 0..3 {
        window.frame(vec![], &mut draw);
    }
    click(&mut window, at.left_bottom() + vec2(40.0, 60.0), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(open.palette.swaps.len(), 1, "{at:?}");
}
