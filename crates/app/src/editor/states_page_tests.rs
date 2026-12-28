use super::*;
use crate::editor::model_animation::tests::known;
use game::model_is::ModelIs;

fn done(states: &mut States, asked: &[Asked]) -> Picked {
    let known = known(&ModelIs::default());
    let mut picked = Picked::Nothing;
    for asked in asked {
        change(states, &mut picked, Some(&known), 0, *asked);
    }
    picked
}

fn names(states: &States) -> Vec<&str> {
    let all = states.parts[0].states.iter();
    all.map(|state| state.name.as_str()).collect()
}

#[test]
fn a_new_page_starts_moving_and_a_state_pulled_out_of_it_is_joined() {
    let model = known(&ModelIs::default());
    let mut states = new_page("hero", Some(&model));
    assert_eq!(names(&states), ["Walk"]);
    assert_eq!(states.model, "hero");
    states.asks.push("Jump".into());
    let picked = done(
        &mut states,
        &[
            Asked::Adds(Some(0), pos2(400.0, 80.0)),
            Asked::Joins(1, 0),
            Asked::StartsAt(1),
        ],
    );
    assert_eq!(names(&states), ["Walk", "State"]);
    assert_eq!(picked, Picked::Arrow(0, 1));
    let part = &states.parts[0];
    assert_eq!(part.starts, "State");
    assert_eq!(
        (part.arrows[0].from.as_str(), part.arrows[0].to.as_str()),
        ("Walk", "State")
    );
    assert_eq!(part.arrows[1].when, [When::Asked("Jump".into())]);
    // Without anything to ask for, it's by how fast it goes.
    states.asks.clear();
    done(&mut states, &[Asked::Joins(0, 1)]);
    assert!(matches!(
        states.parts[0].arrows[2].when[..],
        [When::Over(Number::Speed, _)]
    ));
}

#[test]
fn arrows_are_put_in_order_and_go_with_their_states() {
    let mut states = new_page("hero", Some(&known(&ModelIs::default())));
    done(
        &mut states,
        &[
            Asked::Adds(Some(0), pos2(0.0, 0.0)),
            Asked::CopiesNode(1),
            Asked::Joins(1, 2),
            Asked::Joins(2, 0),
        ],
    );
    assert_eq!(names(&states), ["Walk", "State", "State2"]);
    let to = |states: &States| -> Vec<String> {
        states.parts[0]
            .arrows
            .iter()
            .map(|a| a.to.clone())
            .collect()
    };
    assert_eq!(to(&states), ["State", "State2", "Walk"]);
    assert_eq!(done(&mut states, &[Asked::Sooner(2)]), Picked::Arrow(0, 1));
    assert_eq!(to(&states), ["State", "Walk", "State2"]);
    done(&mut states, &[Asked::Later(2), Asked::Sooner(0)]);
    assert_eq!(
        to(&states),
        ["State", "Walk", "State2"],
        "past the ends it stays"
    );
    done(&mut states, &[Asked::DeletesNode(2)]);
    assert_eq!(to(&states), ["State"]);
    done(
        &mut states,
        &[Asked::DeletesArrow(0), Asked::Moves(1, pos2(48.0, 16.0))],
    );
    assert!(states.parts[0].arrows.is_empty());
    assert_eq!(states.parts[0].states[1].at, [48.0, 16.0]);
}

#[test]
fn it_knows_what_its_arrows_and_mixes_go_by() {
    let mut is = ModelIs::default();
    let mix = |by| game::mixes::Mix {
        by,
        ..game::mixes::Mix::default()
    };
    is.mixes
        .insert("Aiming".into(), mix(Number::Own("Hero.aims".into())));
    let model = known(&is);
    let mut states = new_page("hero", Some(&model));
    assert_eq!(names(&states), ["Aiming"], "a mix first");
    let (numbers, facts) = goes_by(&states, Some(&model));
    let own = Number::Own("Hero.aims".into());
    assert_eq!(numbers, [Number::Speed, Number::Up, own.clone()]);
    assert_eq!(facts, [Fact::Ground]);
    states.parts[0].arrows.push(Arrow {
        when: vec![
            When::Over(Number::Side, 1.0),
            When::Is(Fact::Own("Hero.armed".into()), true),
        ],
        ..Arrow::default()
    });
    let (numbers, facts) = goes_by(&states, Some(&model));
    assert_eq!(numbers, [Number::Ahead, Number::Side, Number::Up, own]);
    assert_eq!(facts.len(), 2);
    let mut knows = Knows::default();
    set_number(&mut knows, &Number::Side, 3.0);
    set_fact(&mut knows, &facts[1], true);
    assert!(knows.number(&Number::Side) == 3.0 && knows.is(&facts[1]));
}

#[test]
fn an_arrow_says_in_words_when_its_taken() {
    let words = |when: Vec<When>, lasting: f32| {
        arrow_words(&Arrow {
            from: "Walk".into(),
            when,
            lasting,
            ..Arrow::default()
        })
    };
    assert_eq!(
        words(vec![When::Asked("Jump".into())], 0.0),
        "Jump is asked for"
    );
    let off = When::Is(Fact::Ground, false);
    assert_eq!(words(vec![off.clone()], 0.1), "Not on ground, for 0.1 s");
    let both = words(vec![When::Under(Number::Speed, 1.5), off], 0.0);
    assert_eq!(both, "Speed under 1.5 and Not on ground");
    assert_eq!(words(vec![], 0.0), "Never: say when");
}

/// A 3D project with a page of states open.
fn page(name: &str) -> (Editor, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!("cascade-states-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let root = crate::project::create_in(&base, "Yard", true).unwrap().root;
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    editor.new_states_file("HeroMoves");
    (editor, base)
}

#[test]
fn whats_changed_on_its_page_moves_the_level_at_once_and_its_saved_and_undone() {
    let (mut editor, base) = page("kept");
    assert_eq!(editor.front(), Front::States);
    let id = editor.states_page.files.front().unwrap().id.unwrap();
    let key = id.as_str().to_string();
    let open = editor.states_page.files.front_mut().unwrap();
    let was = open.file.clone();
    open.steps.note(was);
    open.file.asks.push("Jump".into());
    open.unsaved = true;
    editor.see_states();
    assert_eq!(editor.world.pages3()[&key].asks, ["Jump"], "not saved yet");
    assert_eq!(editor.all_asks(), ["Jump"], "and code can ask for it");
    assert!(editor.save_states());
    editor.close_states_at("HeroMoves.cstates");
    editor.keep_pages();
    assert_eq!(editor.world.pages3()[&key].asks, ["Jump"]);
    assert_ne!(editor.front(), Front::States);
    editor.open_states_file("HeroMoves.cstates");
    let open = editor.states_page.files.front_mut().unwrap();
    let was = open.file.clone();
    open.steps.note(was);
    open.file.asks.clear();
    editor.step_states(true);
    assert_eq!(
        editor.states_page.files.front().unwrap().file.asks,
        ["Jump"]
    );
    // Made with no model yet, it says so.
    let said = editor.states_troubles();
    assert!(
        said.len() == 1 && said[0].2.contains("a model that's gone"),
        "{said:?}"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_animation_renamed_is_followed_open_or_not() {
    let (mut editor, base) = page("follow");
    let state = |plays: &str| State {
        name: "One".into(),
        plays: plays.into(),
        ..State::default()
    };
    let made = |plays: &str| States {
        model: "hero".into(),
        parts: vec![Part {
            states: vec![state(plays)],
            ..Part::default()
        }],
        ..States::default()
    };
    let root = base.join("Yard");
    std::fs::write(root.join("Other.cstates"), states3::write(&made("Walk"))).unwrap();
    editor.states_page.files.front_mut().unwrap().file = made("Walk");
    editor.library.as_mut().unwrap().rescan();
    let renames = [("Walk".to_string(), "Stroll".to_string())].into();
    editor.follow_in_pages("hero", &renames);
    let open = editor.states_page.files.front().unwrap();
    assert!(open.unsaved && open.file == made("Stroll"));
    let text = std::fs::read_to_string(root.join("Other.cstates")).unwrap();
    assert_eq!(states3::read(&text), Ok(made("Stroll")));
    editor.follow_in_pages("fox", &[("Stroll".to_string(), "X".to_string())].into());
    assert_eq!(
        editor.states_page.files.front().unwrap().file,
        made("Stroll")
    );
    let _ = std::fs::remove_dir_all(&base);
}
