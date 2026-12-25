use super::*;
use crate::editor::sounds::tests::{sounding, until, wav};
use crate::ui::test_window::{Window, press, release};

/// An editor with a sound made from three footsteps open on its page.
fn steps(name: &str) -> (Editor, std::path::PathBuf) {
    let (mut editor, inside) = sounding(
        name,
        &[
            ("sounds/step_01.wav", wav(0.2)),
            ("sounds/step_02.wav", wav(0.3)),
            ("sounds/step_03.wav", wav(0.1)),
            ("sounds/door.wav", wav(0.1)),
        ],
    );
    editor.sound_from("sounds/step_02.wav");
    (editor, inside)
}

/// Draws the sound page's middle in `window`, with `events`.
fn draw(editor: &mut Editor, window: &mut Window, events: Vec<egui::Event>) {
    editor.keep_sounds();
    window.frame(events, |ui| {
        let area = ui.max_rect();
        editor.sound_centre(ui, area);
    });
}

#[test]
fn numbered_recordings_become_one_sound() {
    assert_eq!(family("step_01"), ("Step".into(), "step_".into()));
    assert_eq!(family("sword hit"), ("SwordHit".into(), "sword hit".into()));
    assert_eq!(family("01").0, "Sound01");
    let (mut editor, inside) = steps("family");
    let open = editor.sound_page.front_mut().unwrap();
    assert_eq!(open.path, "sounds/Step.csound");
    assert_eq!(open.recipe.recordings.len(), 3, "the door isn't a step");
    let library = editor.library.as_ref().unwrap();
    let names = crate::editor::code_cards::sound_files(library);
    assert!(names.contains(&("Step".to_string(), "sounds/Step.csound".to_string())));
    assert!(names.iter().any(|(n, _)| n == "Door"));
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_recording_renamed_or_moved_stays_in_its_sound() {
    let (mut editor, inside) = steps("moved");
    editor
        .rename_file("sounds/step_01.wav", "left.wav")
        .unwrap();
    let library = editor.library.as_ref().unwrap();
    editor.sounds.follow(library);
    let recipe = &editor.sound_page.open[0].recipe;
    assert!(recipe.recordings.iter().any(|r| {
        AssetId::parse(&r.file)
            .and_then(|id| library.get(&id))
            .is_some_and(|e| e.name() == "left.wav")
    }));
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn trimming_by_an_edge_is_one_step_and_the_file_is_never_changed() {
    let (mut editor, inside) = steps("trim");
    let root = editor.library.as_ref().unwrap().root().to_path_buf();
    let file = std::fs::read(root.join("sounds/step_01.wav")).unwrap();
    until(&mut editor, |e| !e.sounds.busy());
    let mut window = Window::high(600.0);
    draw(&mut editor, &mut window, vec![]);
    until(&mut editor, |e| !e.sounds.busy());
    draw(&mut editor, &mut window, vec![]);
    let edge = window.find("Trim its start").center();
    draw(&mut editor, &mut window, press(edge));
    let along = edge + vec2(40.0, 0.0);
    draw(
        &mut editor,
        &mut window,
        vec![egui::Event::PointerMoved(along)],
    );
    draw(&mut editor, &mut window, release(along));
    let trimmed = |e: &Editor| {
        e.sound_page.open[0]
            .recipe
            .recordings
            .iter()
            .any(|r| r.part.is_some())
    };
    assert!(trimmed(&editor));
    assert!(editor.sound_page.open[0].unsaved);
    editor.step_sound(true);
    assert!(!trimmed(&editor));
    editor.step_sound(false);
    assert!(trimmed(&editor) && editor.save_sound());
    assert!(!editor.sound_page.open[0].unsaved);
    assert_eq!(
        std::fs::read(root.join("sounds/step_01.wav")).unwrap(),
        file
    );
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn silence_trimmed_and_loudness_evened_over_every_recording() {
    let (mut editor, inside) = steps("fix");
    editor.read_game_sounds();
    until(&mut editor, |e| !e.sounds.busy());
    editor.fix_recordings(0, false);
    let open = &editor.sound_page.open[0];
    assert!(open.said.contains("equally loud"), "{}", open.said);
    editor.fix_recordings(0, true);
    assert!(editor.sound_page.open[0].said.starts_with("Trimmed"));
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn the_game_hears_a_change_before_its_saved_and_the_file_once_its_closed() {
    let (mut editor, inside) = steps("live");
    editor.read_game_sounds();
    let mut changed = editor.sound_page.open[0].recipe.clone();
    changed.volume = 0.25;
    let library = editor.library.as_ref().unwrap();
    editor
        .sounds
        .hear("sounds/Step.csound", Some(&changed), library);
    assert_eq!(editor.sounds.recipe_of("Step").unwrap().volume, 0.25);
    editor.close_sound_at("sounds/Step.csound");
    editor.play_game_sounds();
    assert_eq!(editor.sounds.recipe_of("Step").unwrap().volume, 1.0);
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_made_sound_is_heard_and_goes_back_to_recordings_and_again() {
    let (mut editor, inside) = sounding("made", &[]);
    editor.new_sound_file("Laser");
    let open = &editor.sound_page.open[0];
    assert_eq!(open.recipe.made.unwrap().kind, MadeKind::Laser);
    editor.sound_page.open[0].hear = Some(Hear::Next);
    let mut window = Window::high(700.0);
    for _ in 0..200 {
        draw(&mut editor, &mut window, vec![]);
        std::thread::sleep(std::time::Duration::from_millis(2));
        if editor.sound_page.open[0].hear.is_none() {
            break;
        }
    }
    assert!(editor.sounds.device.as_ref().unwrap().trying());
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn an_unused_sound_page_asks_for_no_more_frames() {
    let (mut editor, inside) = steps("still");
    let mut window = Window::high(600.0);
    draw(&mut editor, &mut window, vec![]);
    until(&mut editor, |e| !e.sounds.busy());
    for _ in 0..3 {
        draw(&mut editor, &mut window, vec![]);
    }
    assert!(!window.ctx().has_requested_repaint());
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn what_uses_a_sound_is_found_by_its_whole_name() {
    let folder = std::env::temp_dir().join(format!("cas-sound-users-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = |name: &str, words: &str| {
        let full = folder.join(name);
        std::fs::write(&full, words).unwrap();
        (name.to_string(), full)
    };
    let files = [
        file("hero.cas", "Sound.play(SoundFile.Step);"),
        file("dog.cas", "Sound.play(SoundFile.StepSoft);"),
        file("cave.clevel", "[music]\nsound = \"Step\"\n"),
        file("item.centity", "name = \"Step\"\n"),
    ];
    let used: Vec<String> = super::super::used_by::users(&files, "SoundFile", "Step", "")
        .into_iter()
        .map(|u| u.0)
        .collect();
    assert_eq!(used, ["hero", "cave"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn music_is_marked_and_joined() {
    let (mut editor, inside) = sounding("marks", &[("Song.wav", wav(12.0))]);
    editor.sound_from("Song.wav");
    editor.sound_page.open[0].recipe.counts_as = CountsAs::Music;
    let mut window = Window::high(700.0);
    // Read once to play it, and once through for its picture.
    for _ in 0..3 {
        draw(&mut editor, &mut window, vec![]);
        until(&mut editor, |e| !e.sounds.busy());
    }
    let mark = window.find("Where it starts over").center();
    draw(&mut editor, &mut window, press(mark));
    let along = mark + vec2(100.0, 0.0);
    draw(
        &mut editor,
        &mut window,
        vec![egui::Event::PointerMoved(along)],
    );
    draw(&mut editor, &mut window, release(along));
    let marks = editor.sound_page.open[0].recipe.marks.unwrap();
    assert!(
        marks[0] > 1.0 && (marks[1] - 12.0).abs() < 0.01,
        "{marks:?}"
    );
    let full = editor.library.as_ref().unwrap().root().join("Song.wav");
    let end = clean_end(&full, 8_000, [2.0, 8.0], 12.0).unwrap();
    assert!((end - 8.0).abs() < 0.2, "{end}");
    let _ = std::fs::remove_dir_all(inside);
}
