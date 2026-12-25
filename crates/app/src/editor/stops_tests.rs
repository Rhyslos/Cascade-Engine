use super::*;
use game::world::{Transform, World};

const SLIME: &str = "module Slime {
    int hp: 3;
    int ticks: 0;
    update {
        ticks +: 1;
        hurt(1);
        print(\"tick {ticks} hp {hp}\");
    }
    method hurt(int much) {
        int left: hp - much;
        hp: left;
        entity.position.x +: 1;
    }
}
end
";

/// A project with `code` in `slime.cas` on an entity, `lines` of it set to
/// stop at.
fn ready(name: &str, code: &str, lines: &[usize]) -> (Editor, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("cas-stops-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("slime.cas"), code).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.world = World::default();
    let id = editor.world.spawn("Slime 2", Transform::default());
    let component = game::code::Component::new("Slime");
    editor.world.get_mut(id).unwrap().code.push(component);
    editor.console.echo();
    for line in lines {
        editor.toggle_stop("slime.cas", *line, "");
    }
    (editor, folder)
}

/// Runs `ticks` ticks as a frame of the editor does.
fn frame(editor: &mut Editor, ticks: u32) {
    for _ in 0..ticks {
        editor.clock.paused = true;
        editor.clock.step();
    }
    editor.clock.paused = false;
    editor.run_ticks(ticks);
}

fn heard(editor: &mut Editor) -> Vec<String> {
    let heard = editor.console.take_heard().into_iter();
    heard
        .map(|(_, words)| words)
        .filter(|w| w.starts_with("tick"))
        .collect()
}

fn line(editor: &Editor) -> Option<usize> {
    let now = editor.stops.now.as_ref()?;
    Some(now.place().pause.frames[0].line)
}

fn at(editor: &Editor) -> f32 {
    let id = editor.world.iter().next().unwrap().0;
    editor.world.world_transform(id).unwrap().position[0]
}

#[test]
fn the_game_stops_at_a_line_shows_its_code_and_goes_on_with_the_ticks_still_due() {
    let (mut editor, folder) = ready("line", SLIME, &[12]);
    editor.play();
    assert!(editor.game.as_ref().unwrap().can_stop());
    frame(&mut editor, 3);
    assert_eq!(line(&editor), Some(12));
    assert!(editor.running() && editor.clock.paused);
    let page = editor.code_page.as_ref().unwrap();
    assert_eq!(page.file, "slime.cas");
    assert!(
        editor
            .message
            .as_ref()
            .unwrap()
            .contains("slime.cas, line 12")
    );
    // The level is there to see, half way: moved by none yet.
    assert_eq!(at(&editor), 0.0);
    let call = &editor.stops.now.as_ref().unwrap().place().calls[0];
    assert_eq!(
        editor.world.get(call.entity.unwrap()).unwrap().name,
        "Slime 2"
    );
    // Nothing runs meanwhile, and the editor's frames do no harm.
    editor.run_ticks(2);
    editor.reload_while_playing();
    editor.take_printed();
    assert_eq!(line(&editor), Some(12));
    // A line on, then on through the ticks that were due, each stopping.
    editor.step_once();
    assert_eq!((line(&editor), at(&editor)), (Some(7), 1.0));
    editor.pause();
    assert_eq!(line(&editor), Some(12), "the second tick due");
    editor.go_on(Go::Continue);
    editor.go_on(Go::Continue);
    assert_eq!(line(&editor), None);
    assert!(!editor.clock.paused, "it plays on");
    assert_eq!(at(&editor), 3.0);
    assert_eq!(
        heard(&mut editor),
        ["tick 1 hp 2", "tick 2 hp 1", "tick 3 hp 0"]
    );
    editor.stop();
    assert_eq!(at(&editor), 0.0);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_change_made_while_stopped_stays_and_stop_puts_the_level_back() {
    let (mut editor, folder) = ready("change", SLIME, &[10]);
    editor.play();
    frame(&mut editor, 1);
    let id = editor.world.iter().next().unwrap().0;
    editor.world.place_mut(id).unwrap().position = [40.0, 0.0];
    let hp = Ask::Set(0, "hp".into(), game::bridge::CodeValue::Int(9));
    assert!(matches!(editor.ask_stopped(hp), Some(Answer::Stopped(_))));
    editor.stops.looked.push(("hp".into(), Ok(String::new())));
    editor.stops.looked.push(("hat".into(), Ok(String::new())));
    editor.look_again();
    assert_eq!(editor.stops.looked[0].1.as_deref(), Ok("9"));
    assert!(editor.stops.looked[1].1.is_err());
    editor.go_on(Go::Continue);
    assert_eq!(
        (at(&editor), heard(&mut editor)),
        (41.0, vec!["tick 1 hp 8".to_string()])
    );
    // Stopped half way through a tick, Stop still puts it all back.
    frame(&mut editor, 1);
    assert!(editor.stops.now.is_some());
    editor.stop();
    assert!(editor.stops.now.is_none() && editor.game.is_none());
    assert_eq!((editor.world.iter().count(), at(&editor)), (1, 0.0));
    // And it plays again.
    editor.play();
    frame(&mut editor, 1);
    assert_eq!(line(&editor), Some(10));
    editor.stop();
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn stops_change_while_it_plays_and_a_game_with_none_runs_as_before() {
    let (mut editor, folder) = ready("none", SLIME, &[]);
    editor.play();
    assert!(!editor.game.as_ref().unwrap().can_stop());
    editor.toggle_stop("slime.cas", 11, "hp: left;");
    assert!(editor.message.as_ref().unwrap().contains("the next Play"));
    frame(&mut editor, 1);
    assert_eq!(line(&editor), None);
    editor.stop();
    editor.play();
    frame(&mut editor, 1);
    assert_eq!(line(&editor), Some(11));
    // Taken away while stopped, it's gone once the tick ends; one on an
    // empty line goes to the next with code.
    editor.toggle_stop("slime.cas", 11, "");
    editor.go_on(Go::Continue);
    frame(&mut editor, 1);
    assert_eq!(line(&editor), None);
    editor.toggle_stop("slime.cas", 9, "");
    assert_eq!(editor.stops.lines[0].stop.line, 10);
    // Only when it's so.
    editor.stops.lines[0].only_when = true;
    editor.stops.lines[0].stop.when = "hp < -1".into();
    editor.give_stops();
    frame(&mut editor, 6);
    assert_eq!(line(&editor), Some(10));
    let call = editor.stops.now.as_ref().unwrap().place().calls[0].clone();
    assert_eq!(
        call.module.unwrap().fields[0].value,
        game::bridge::CodeValue::Int(-2)
    );
    editor.stop();
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_mistake_stops_there_when_asked_and_goes_on_as_it_would_have() {
    let code = SLIME.replace("hp: left;", "Array(int) none: []; hp: none[2];");
    let (mut editor, folder) = ready("mistake", &code, &[]);
    editor.stops.mistakes = true;
    editor.play();
    frame(&mut editor, 1);
    assert_eq!(line(&editor), Some(11), "{:?}", editor.console.take_heard());
    assert!(editor.message.as_ref().unwrap().contains("has no key"));
    editor.go_on(Go::Continue);
    assert_eq!(line(&editor), None);
    editor.stop();
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn stops_go_with_their_lines_as_the_code_changes() {
    let mut stops = Stops::default();
    let mut put = |line: usize| {
        stops.lines.push(Line {
            on: true,
            stop: Stop {
                file: "a.cas".into(),
                line,
                when: String::new(),
            },
            only_when: false,
            code: String::new(),
        });
    };
    put(1);
    put(4);
    let lines = |s: &Stops| s.lines.iter().map(|l| l.stop.line).collect::<Vec<_>>();
    stops.follow("a.cas", "a\nb\nc\nd\ne", "a\nb\nnew\nnewer\nc\nd\ne");
    assert_eq!(lines(&stops), [1, 6]);
    assert_eq!(stops.lines[1].code, "d");
    stops.follow("b.cas", "a\nb", "b");
    assert_eq!(lines(&stops), [1, 6], "another file's");
    stops.follow("a.cas", "a\nb\nnew\nnewer\nc\nd\ne", "a\nd\ne");
    assert_eq!(lines(&stops), [1, 2]);
    stops.follow("a.cas", "a\nd\ne", "");
    assert_eq!(lines(&stops), [1], "never past the end, nor two on a line");
}

#[test]
fn stops_follow_a_file_that_s_renamed_or_whose_folder_moves() {
    let (mut editor, folder) = ready("moved", SLIME, &[12]);
    let mut asked = |from: &str, to: &str| {
        editor.stops.moved(from, to);
        editor.stops.lines[0].stop.file.clone()
    };
    assert_eq!(asked("other.cas", "more.cas"), "slime.cas");
    assert_eq!(asked("slime.cas", "code/slime.cas"), "code/slime.cas");
    assert_eq!(asked("code", "beings"), "beings/slime.cas");
    let _ = std::fs::remove_dir_all(&folder);
}
