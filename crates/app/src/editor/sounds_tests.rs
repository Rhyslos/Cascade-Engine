use super::*;

/// A quiet WAV file `seconds` long, as bytes.
pub(crate) fn wav(seconds: f32) -> Vec<u8> {
    let rate = 8_000_u32;
    let frames = (seconds * rate as f32) as u32;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + frames * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(16_u16.to_le_bytes());
    out.extend(b"data");
    out.extend((frames * 2).to_le_bytes());
    for n in 0..frames {
        let wave = (n as f32 * 0.3).sin() * 8_000.0;
        out.extend((wave as i16).to_le_bytes());
    }
    out
}

/// An editor on a new project holding `files`, playing to nowhere.
pub(crate) fn sounding(name: &str, files: &[(&str, Vec<u8>)]) -> (Editor, PathBuf) {
    let inside = std::env::temp_dir().join(format!("cas-sounds-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let project = crate::project::create(&inside, "Game").unwrap();
    for (path, bytes) in files {
        let full = project.root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, bytes).unwrap();
    }
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&project.root));
    editor.project = Some(project);
    editor.sounds.device = Some(SoundDevice::for_tests());
    (editor, inside)
}

/// Keeps the sounds until `done`, or a while has passed.
pub(crate) fn until(editor: &mut Editor, done: impl Fn(&Editor) -> bool) {
    let start = Instant::now();
    while !done(editor) {
        assert!(start.elapsed().as_secs() < 20, "it never happened");
        editor.keep_sounds();
        editor.play_game_sounds();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn play(sound: &str) -> SoundAsk {
    SoundAsk::Play {
        sound: sound.into(),
        volume: 1.0,
        at: None,
    }
}

fn music(sound: &str) -> SoundAsk {
    SoundAsk::Music {
        sound: sound.into(),
        volume: 1.0,
        fade: 0.0,
    }
}

#[test]
fn files_are_read_two_at_a_time_and_kept() {
    let files: Vec<(String, Vec<u8>)> = (0..7).map(|n| (format!("S{n}.wav"), wav(0.1))).collect();
    let files: Vec<(&str, Vec<u8>)> = files.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
    let (mut editor, inside) = sounding("two", &files);
    editor.read_game_sounds();
    assert_eq!(editor.sounds.reading.len(), READ_AT_ONCE);
    assert_eq!(editor.sounds.queue.len(), 5);
    until(&mut editor, |e| e.sounds.read.len() == 7);
    assert!(editor.sounds.held() > 0);
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn music_waits_for_its_file_however_long_and_a_sound_gives_up() {
    let (mut editor, inside) = sounding("late", &[("Song.wav", wav(0.2)), ("Shot.wav", wav(0.1))]);
    let long_ago = Instant::now() - Duration::from_secs(5);
    editor
        .sounds
        .ask(vec![music("Song"), play("Shot")], long_ago);
    editor.play_game_sounds();
    assert_eq!(editor.sounds.asked.len(), 1, "only the music still waits");
    until(&mut editor, |e| {
        e.sounds
            .device
            .as_ref()
            .is_some_and(|d| d.music() == Some("Song.wav"))
    });
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn music_stopped_while_its_file_is_read_never_starts() {
    let (mut editor, inside) = sounding("stopped", &[("Song.wav", wav(0.2))]);
    let now = Instant::now();
    editor.sounds.ask(vec![music("Song")], now);
    editor.play_game_sounds();
    editor.sounds.ask(vec![SoundAsk::StopMusic(0.0)], now);
    until(&mut editor, |e| !e.sounds.read.is_empty());
    editor.play_game_sounds();
    assert_eq!(editor.sounds.device.as_ref().unwrap().music(), None);
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_long_song_is_played_from_its_file_and_a_changed_file_is_read_again() {
    let (mut editor, inside) = sounding("long", &[("Song.wav", wav(30.0))]);
    editor.read_game_sounds();
    until(&mut editor, |e| e.sounds.read.len() == 1);
    assert_eq!(editor.sounds.held(), 0, "none of it is held");
    let root = editor.library.as_ref().unwrap().root().to_path_buf();
    std::fs::write(root.join("Song.wav"), wav(0.5)).unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.play_game_sounds();
    assert!(editor.sounds.read.is_empty(), "forgotten once it changed");
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn the_console_lists_sounds_and_why_one_was_left_out_only_while_asked_to() {
    let (mut editor, inside) = sounding("listed", &[("Shot.wav", wav(0.2))]);
    editor.read_game_sounds();
    until(&mut editor, |e| e.sounds.read.len() == 1);
    let shoot = |editor: &mut Editor, at: Option<[f32; 2]>| {
        let ask = SoundAsk::Play {
            sound: "Shot".into(),
            volume: 1.0,
            at,
        };
        editor.sounds.ask(vec![ask], Instant::now());
        editor.play_game_sounds();
    };
    shoot(&mut editor, None);
    let sounds = |e: &Editor| e.console.count(crate::editor::console::Level::Sound);
    assert_eq!(sounds(&editor), 0, "nothing kept while it's off");
    editor.console.shown[3] = true;
    shoot(&mut editor, None);
    shoot(&mut editor, Some([9_000.0, 0.0]));
    let said = editor.console.copied();
    assert!(said.contains("played    Shot"), "{said}");
    assert!(said.contains("left out  Shot: too far away"), "{said}");
    for _ in 0..500 {
        editor.console.add_sound("played    Shot");
    }
    assert_eq!(sounds(&editor), 200, "the oldest go first");
    let _ = std::fs::remove_dir_all(inside);
}

/// Plays `sound` once its file is read.
fn plays(editor: &mut Editor, sound: &str) {
    editor.read_game_sounds();
    until(editor, |e| !e.sounds.busy());
    editor.sounds.ask(vec![play(sound)], Instant::now());
    editor.play_game_sounds();
}

#[test]
fn another_project_s_sounds_are_known_as_it_s_opened() {
    let (mut editor, inside) = sounding("first", &[("Shot.wav", wav(0.2))]);
    plays(&mut editor, "Shot");
    let (other, beside) = sounding("second", &[("Bell.wav", wav(0.2))]);
    let root = other.library.as_ref().unwrap().root().to_path_buf();
    editor.show_library(Library::open(&root));
    editor.read_game_sounds();
    let mut known: Vec<&String> = editor.sounds.known.keys().collect();
    known.sort();
    assert_eq!(known, ["Bell"]);
    assert!(editor.sounds.device.is_some(), "the card stays");
    let _ = std::fs::remove_dir_all(inside);
    let _ = std::fs::remove_dir_all(beside);
}

#[test]
fn music_asked_for_before_the_sound_card_is_there_waits_for_it() {
    let (mut editor, inside) = sounding("card", &[("Song.wav", wav(0.2))]);
    editor.read_game_sounds();
    until(&mut editor, |e| !e.sounds.busy());
    let device = editor.sounds.device.take().unwrap();
    let (send, opened) = channel();
    editor.sounds.opening = Some(opened);
    editor.sounds.ask(vec![music("Song")], Instant::now());
    editor.play_game_sounds();
    assert_eq!(editor.sounds.asked.len(), 1);
    let _ = send.send(device);
    until(&mut editor, |e| {
        let device = e.sounds.device.as_ref();
        device.is_some_and(|d| d.music() == Some("Song.wav"))
    });
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn the_sounds_a_slider_goes_past_are_let_go() {
    let (mut editor, inside) = sounding("passed", &[]);
    for step in 0..40 {
        let mut made = Made::new(recipe::MadeKind::ALL[0]);
        *made.sliders()[0] = step as f32;
        let library = editor.library.as_ref().unwrap();
        editor.sounds.made(&made, library);
    }
    until(&mut editor, |e| !e.sounds.busy());
    assert!(
        editor.sounds.read.len() <= 3,
        "{}",
        editor.sounds.read.len()
    );
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_sound_placed_goes_on_from_where_it_would_be_after_its_beginning() {
    assert_eq!(
        gone_on((0.0, 4.0), None, 9.0),
        ((0.0, 4.0), (0.0, 4.0), 1.0)
    );
    let marks = Some([1.0, 3.0]);
    let at = |since| gone_on((0.0, 4.0), marks, since);
    assert_eq!(at(0.5), ((0.0, 3.0), (1.0, 3.0), 0.5));
    assert_eq!(at(3.5).2, 1.5);
}

#[test]
fn an_unsaved_sound_is_heard_as_it_is_though_its_file_is_renamed() {
    let (mut editor, inside) = sounding("renamed", &[("Shot.wav", wav(0.2))]);
    let library = editor.library.as_ref().unwrap();
    editor.sounds.follow(library);
    editor
        .sounds
        .hear("a/Coin.csound", Some(&Recipe::default()), library);
    editor.sounds.moved("a", "b");
    assert!(editor.sounds.edited.contains_key("b/Coin.csound"));
    let _ = std::fs::remove_dir_all(inside);
}

/// Makes the one sound go on until it's stopped, and plays it.
fn goes_on(editor: &mut Editor) {
    let key = editor.sound_choices()[0].0.clone();
    editor.read_game_sounds();
    let recipe = Recipe {
        recordings: vec![recipe::Recording::new(key)],
        over: true,
        ..Recipe::default()
    };
    let library = editor.library.as_ref().unwrap();
    editor.sounds.hear("Engine.wav", Some(&recipe), library);
    until(editor, |e| !e.sounds.busy());
    editor.sounds.ask(vec![play("Engine")], Instant::now());
    editor.play_game_sounds();
}

#[test]
fn a_sound_that_goes_on_ends_when_code_stops_it_or_its_level_is_left() {
    let (mut editor, inside) = sounding("goes-on", &[("Engine.wav", wav(0.2))]);
    let playing = |e: &mut Editor| e.sounds.device.as_mut().unwrap().game_sounds_playing();
    goes_on(&mut editor);
    assert_eq!(playing(&mut editor), 1);
    let stop = || SoundAsk::Stop {
        sound: "Engine".into(),
        fade: 0.0,
    };
    editor.sounds.ask(vec![stop()], Instant::now());
    editor.play_game_sounds();
    assert_eq!(playing(&mut editor), 0);
    goes_on(&mut editor);
    editor.sounds.leave_level();
    assert_eq!(playing(&mut editor), 0);
    // Asked for and stopped before it could start.
    editor
        .sounds
        .ask(vec![play("Engine"), stop()], Instant::now());
    editor.play_game_sounds();
    assert_eq!(playing(&mut editor), 0);
    let _ = std::fs::remove_dir_all(inside);
}
