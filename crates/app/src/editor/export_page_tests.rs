use super::*;
use crate::export::{MadeAs, Quality};
use crate::ui::test_window::{Window, click, key, press, release};
use std::path::PathBuf;

/// A project of its own, open in an editor with the Export page in front.
fn game(name: &str) -> (PathBuf, Editor) {
    let inside = std::env::temp_dir().join(format!("cas-exports-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Game").unwrap().root;
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    editor.show_exports();
    (root, editor)
}

fn kept(root: &std::path::Path) -> Vec<Settings> {
    crate::project::open(root).unwrap().file.exports
}

fn gone(root: &std::path::Path) {
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// Draws until the look at the export on its thread is done.
fn looked_at(editor: &mut Editor, window: &mut Window) {
    for _ in 0..2000 {
        window.frame(vec![], |ui| editor.look_at_export(ui.ctx()));
        if editor.export_page.looking.working.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it was never looked at");
}

#[test]
fn looking_at_the_page_changes_nothing_and_a_setting_is_kept_at_once() {
    let (root, mut editor) = game("page");
    let mut window = Window::high(6000.0);
    let mut draw = |ui: &mut Ui| {
        let room = ui.max_rect();
        editor.exports_page(ui, room);
        editor.keep_project_settled(ui);
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept(&root), []);
    for name in ["Made as: Zip", "Quality: Set…", "Locked pack"] {
        window.frame(vec![], &mut draw);
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
    }
    window.frame(vec![], &mut draw);
    let now = kept(&root);
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].made_as, MadeAs::Zip);
    assert!(now[0].locked);
    // Its own numbers start from those chosen before.
    let sound = &now[0].sound;
    assert_eq!(
        (sound.quality, sound.music, sound.sounds),
        (Quality::Own, 192, 160)
    );
    gone(&root);
}

#[test]
fn a_search_finds_settings_by_their_names_what_they_say_and_their_part() {
    let (root, mut editor) = game("search");
    let mut found = |typed: &str| {
        let (mut now, choices) = (
            Settings::default(),
            editor.export_choices(&Settings::default()),
        );
        let mut window = Window::high(6000.0);
        let mut draw = |ui: &mut Ui| {
            export_rows::rows(ui, &mut now, &choices, typed, None);
        };
        window.frame(vec![], &mut draw);
        [
            "Made as: Zip",
            "Locked pack",
            "Empty edges",
            "Packed together",
        ]
        .iter()
        .filter(|name| window.has(name))
        .copied()
        .collect::<Vec<_>>()
    };
    assert_eq!(found("").len(), 4);
    assert_eq!(found("see-through"), ["Empty edges"]);
    assert_eq!(
        found("PICTURES"),
        ["Locked pack", "Empty edges", "Packed together"]
    );
    assert_eq!(found("nothing like it"), [""; 0]);
    gone(&root);
}

#[test]
fn the_list_adds_renames_copies_deletes_and_moves_exports() {
    let (root, mut editor) = game("list");
    let names = |editor: &mut Editor, root: &std::path::Path| -> Vec<String> {
        editor.keep_project();
        kept(root).into_iter().map(|export| export.name).collect()
    };
    let mut window = Window::high(900.0);
    let draw = |editor: &mut Editor, ui: &mut Ui| {
        let room = ui.max_rect().with_max_x(ui.max_rect().left() + 250.0);
        editor.exports_list(ui, room);
    };
    window.frame(vec![], |ui| draw(&mut editor, ui));
    let add = window.find("Add an export").center();
    click(&mut window, add, &mut |ui| draw(&mut editor, ui));
    assert_eq!(names(&mut editor, &root), ["Windows", "Windows 2"]);
    // The new one is being renamed, its whole name picked.
    window.frame(vec![egui::Event::Text("Demo".into())], |ui| {
        draw(&mut editor, ui)
    });
    window.frame(key(egui::Key::Enter), |ui| draw(&mut editor, ui));
    assert_eq!(names(&mut editor, &root), ["Windows", "Demo"]);
    assert_eq!(editor.export_shown().name, "Demo");

    let ctx = window.ctx().clone();
    let ui = Ui::new(ctx, "a list".into(), egui::UiBuilder::new());
    let change = |editor: &mut Editor, n: usize, act: Act| {
        let mut exports = editor.exports();
        editor.change_exports(&ui, &mut exports, n, act, &[]);
        editor.set_exports(exports);
    };
    // A name that's taken, or no folder can have, is refused.
    change(&mut editor, 1, Act::Named("windows".into()));
    change(&mut editor, 1, Act::Named("Wh?t".into()));
    assert_eq!(names(&mut editor, &root), ["Windows", "Demo"]);
    // A copy never goes where the first one does.
    editor.change_shown(|export| export.into = "games/demo".into());
    change(&mut editor, 1, Act::Duplicate);
    assert_eq!(names(&mut editor, &root), ["Windows", "Demo", "Demo 2"]);
    assert_eq!(kept(&root)[2].into, "");
    editor.export_page.renaming = None;
    change(&mut editor, 0, Act::Delete);
    assert_eq!(names(&mut editor, &root), ["Demo", "Demo 2"]);

    // Dragged under the other, the one shown stays shown.
    editor.export_page.at = 0;
    window.frame(vec![], |ui| draw(&mut editor, ui));
    let (from, to) = (window.find("Demo").center(), window.find("Demo 2").center());
    window.frame(press(from), |ui| draw(&mut editor, ui));
    let to = to + egui::vec2(0.0, 8.0);
    for at in [from + egui::vec2(0.0, 12.0), to] {
        window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
            draw(&mut editor, ui)
        });
    }
    window.frame(release(to), |ui| draw(&mut editor, ui));
    assert_eq!(names(&mut editor, &root), ["Demo 2", "Demo"]);
    assert_eq!(editor.export_shown().name, "Demo");
    gone(&root);
}

#[test]
fn names_are_free_and_words_are_known() {
    let of = |names: &[&str]| -> Vec<Settings> {
        let one = |name: &&str| Settings {
            name: name.to_string(),
            ..Settings::default()
        };
        names.iter().map(one).collect()
    };
    assert_eq!(free_name(&of(&["Windows"]), "Windows"), "Windows 2");
    assert_eq!(free_name(&of(&["Demo", "Demo 2"]), "Demo 2"), "Demo 3");
    assert_eq!(free_name(&of(&["Demo 2"]), "Demo 2"), "Demo");
}

#[test]
fn the_guess_follows_the_settings_and_the_files() {
    let (root, mut editor) = game("guess");
    image::RgbaImage::from_pixel(40, 40, image::Rgba([9, 200, 40, 255]))
        .save(root.join("spare.png"))
        .unwrap();
    editor.library.as_mut().unwrap().rescan();
    let mut window = Window::new();
    looked_at(&mut editor, &mut window);
    let guess = editor.export_page.looking.guess.clone();
    assert_eq!(guess.trouble, None);
    assert_eq!(guess.unused, ["spare.png"]);
    assert_eq!(guess.room[0], ("Pictures", 0));
    // Kept whatever happens, it takes room.
    editor.change_shown(|export| export.always.push("spare.png".into()));
    looked_at(&mut editor, &mut window);
    let guess = editor.export_page.looking.guess.clone();
    assert!(guess.unused.is_empty());
    assert!(guess.room[0].1 > 0);
    // Without its first level there's no game.
    editor.change_shown(|export| export.levels = vec!["elsewhere".into()]);
    looked_at(&mut editor, &mut window);
    let why = editor.export_page.looking.guess.trouble.clone();
    assert!(why.unwrap().contains("first level"));
    gone(&root);
}

#[test]
fn a_folder_chosen_in_the_project_is_kept_from_its_folder() {
    let (root, mut editor) = game("folder");
    let kept = |editor: &mut Editor| {
        editor.keep_project();
        kept(&root)
    };
    editor.chosen_for_export(Purpose::ExportFolder, &root.join("games").join("one"));
    assert_eq!(kept(&mut editor)[0].into, "games/one");
    editor.chosen_for_export(Purpose::ExportFolder, &root);
    assert_eq!(
        kept(&mut editor)[0].into,
        "games/one",
        "never the project's own"
    );
    assert!(editor.message.as_ref().unwrap().contains("own folder"));
    let elsewhere = std::env::temp_dir().join("mine.pfx");
    editor.chosen_for_export(Purpose::Certificate, &elsewhere);
    let certificate = kept(&mut editor)[0].certificate.clone();
    assert_eq!(root.join(certificate), elsewhere);
    gone(&root);
}

#[test]
fn a_signed_export_asks_for_the_password_and_never_writes_it() {
    let (root, mut editor) = game("password");
    editor.change_shown(|export| export.certificate = "mine.pfx".into());
    let shown = editor.export_shown();
    editor.make_exports(vec![shown]);
    assert!(editor.export_page.going.is_none(), "it waits");
    let mut window = Window::new();
    let mut draw = |ui: &mut Ui| editor.password_dialog(ui.ctx());
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![egui::Event::Text("hush".into())], &mut draw);
    window.frame(key(egui::Key::Escape), &mut draw);
    window.frame(vec![], &mut draw);
    assert!(editor.export_page.asks_password.is_none());
    assert!(
        editor.export_page.password.is_empty(),
        "left, it's forgotten"
    );
    let text = std::fs::read_to_string(root.join("Game.cge")).unwrap();
    assert!(!text.contains("hush"));
    gone(&root);
}

#[test]
fn an_export_that_can_t_be_made_says_why_on_its_page() {
    let (root, mut editor) = game("fails");
    std::fs::write(root.join("bad.cas"), "print(nothing);\nend\n").unwrap();
    editor.library.as_mut().unwrap().rescan();
    let shown = editor.export_shown();
    editor.make_exports(vec![shown.clone()]);
    let ctx = egui::Context::default();
    for _ in 0..2000 {
        editor.keep_exporting(&ctx);
        if editor.export_page.going.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(editor.export_page.shows_made);
    let made = &editor.export_page.made[&shown.name];
    assert!(made.result.is_err());
    let mut window = Window::high(900.0);
    let mut draw = |ui: &mut Ui| {
        let room = ui.max_rect();
        editor.exports_page(ui, room);
        editor.keep_project_settled(ui);
    };
    window.frame(vec![], &mut draw);
    assert!(!window.has("Play it"));
    let back = window.find("Its settings").center();
    click(&mut window, back, &mut draw);
    assert!(!editor.export_page.shows_made);
    // The first export keeps the save folder's name from now on.
    let about = crate::project::open(&root).unwrap().file.about;
    assert_eq!(about.save_folder, "Game");
    gone(&root);
}
