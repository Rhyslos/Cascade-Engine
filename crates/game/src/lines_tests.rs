use super::*;

fn lines(pairs: &[(&str, &str)]) -> Lines {
    Lines(
        pairs
            .iter()
            .map(|(k, w)| (k.to_string(), w.to_string()))
            .collect(),
    )
}

#[test]
fn a_lines_file_reads_back_as_written() {
    let written = lines(&[
        ("Shop.Welcome", "Welcome, {name}!"),
        ("Menu.Continue", "Continue"),
    ]);
    let text = write(&written);
    assert!(
        text.contains("\"Shop.Welcome\" = \"Welcome, {name}!\""),
        "{text}"
    );
    assert_eq!(read(&text).unwrap(), written);
}

#[test]
fn bad_lines_files_are_refused_in_plain_words() {
    for (bad, said) in [
        (
            "format = 1\n[lines]\n\"Shop.2Welcome\" = \"x\"\n",
            "can't be a line's key",
        ),
        (
            "format = 1\n[lines]\n\"Shop..Welcome\" = \"x\"\n",
            "can't be a line's key",
        ),
        (
            "format = 1\n[lines]\n\"end\" = \"x\"\n",
            "can't be a line's key",
        ),
        ("format = 9\n", "newer"),
        ("format = 1\n[lines\n", "damaged"),
        ("format = 1\nthings = 2\n", "damaged"),
    ] {
        let why = read(bad).unwrap_err().0;
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(read(&"x".repeat(MAX_BYTES + 1)).is_err());
}

#[test]
fn a_line_falls_back_on_the_main_language_then_its_key() {
    let translations = Translations {
        languages: vec![
            (
                "en".into(),
                lines(&[("Shop.Welcome", "Welcome!"), ("Shop.Bye", "Bye!")]),
            ),
            ("nb".into(), lines(&[("Shop.Welcome", "Velkommen!")])),
        ],
    };
    assert_eq!(translations.text("nb", "Shop.Welcome"), "Velkommen!");
    assert_eq!(translations.text("nb", "Shop.Bye"), "Bye!");
    assert_eq!(translations.text("de", "Shop.Bye"), "Bye!");
    assert_eq!(translations.text("nb", "Shop.Gone"), "Shop.Gone");
    assert_eq!(translations.missing("nb"), 1);
    assert_eq!(translations.missing("en"), 0);
    assert_eq!(translations.missing("de"), 2);
}

#[test]
fn a_line_s_values_fill_its_names() {
    let values = vec![
        ("name".to_string(), "Mira".to_string()),
        ("gold".to_string(), "5".to_string()),
    ];
    assert_eq!(
        fill("Hi, {name}! {gold} gold.", &values),
        "Hi, Mira! 5 gold."
    );
    assert_eq!(fill("{ name } and {other}", &values), "Mira and {other}");
    assert_eq!(fill("an open { brace", &values), "an open { brace");
    assert_eq!(fill("", &values), "");
}

#[test]
fn languages_codes_and_keys_game_code_can_use() {
    assert_eq!(option_name("en"), "En");
    assert_eq!(option_name("pt-BR"), "PtBr");
    assert!(usable_code("en") && usable_code("pt-BR") && usable_code("zh_Hant"));
    assert!(!usable_code("") && !usable_code("1en") && !usable_code("e n"));
    assert!(usable_key("Shop.Welcome") && usable_key("Hello"));
    assert!(!usable_key("Shop.") && !usable_key(".Shop") && !usable_key("A.B.C.D.E.F.G.H.I"));
    let keys = vec![
        "Shop".to_string(),
        "Shop.Welcome".to_string(),
        "Menu".to_string(),
    ];
    assert_eq!(clashing(&keys), ["Shop"]);
}

proptest::proptest! {
    #[test]
    fn any_text_reads_as_lines_or_says_why(text in ".{0,300}") {
        let _ = read(&text);
    }
}
