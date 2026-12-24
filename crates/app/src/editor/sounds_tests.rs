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
