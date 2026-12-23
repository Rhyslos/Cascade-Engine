use super::*;

/// The colours of `code`, as `word:colour` for the words asked about.
fn kinds(code: &str) -> Vec<(Tk, String)> {
    cas(code)
        .into_iter()
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(k, t)| (k, t.trim().to_string()))
        .collect()
}

fn of(code: &str, word: &str) -> Tk {
    kinds(code)
        .into_iter()
        .find(|(_, t)| t == word)
        .unwrap_or_else(|| panic!("no `{word}` in {:?}", kinds(code)))
        .0
}

#[test]
fn each_kind_of_word_has_its_colour() {
    let code = "module Walker {\n  state Mood = [Calm, Angry];\n  int hp: 3;\n  method hit(int by) {\n    mood: Angry;\n  }\n}\n-- done";
    assert_eq!(of(code, "module"), Tk::Struct);
    assert_eq!(of(code, "Walker"), Tk::Class);
    assert_eq!(of(code, "Mood"), Tk::State);
    assert_eq!(of(code, "Calm"), Tk::State);
    assert_eq!(of(code, "int"), Tk::Type);
    assert_eq!(of(code, "3"), Tk::Value);
    assert_eq!(of(code, "hit"), Tk::Name);
    assert_eq!(of(code, "-- done"), Tk::Comment);
    assert_eq!(of(code, "{"), Tk::Punct);
}

#[test]
fn values_inside_text_are_code_and_their_patterns_stand_out() {
    let code = "print(\"Gold: {gold:000}!\");";
    assert_eq!(of(code, "gold"), Tk::Plain);
    assert_eq!(of(code, "000"), Tk::Pattern);
    assert_eq!(of(code, "\"Gold:"), Tk::Value);
}

#[test]
fn a_word_kept_for_one_place_is_a_name_elsewhere() {
    assert_eq!(of("import Coin from \"Coin.cas\";", "from"), Tk::Struct);
    assert_eq!(of("print(from);", "from"), Tk::Plain);
}

#[test]
fn colouring_never_changes_the_code() {
    for code in [
        "",
        "\"open {x",
        "--[[ never closed",
        "é \u{1f600} state",
        "}}}]]))",
        "a..b??c",
    ] {
        assert_eq!(text_of(&super::code("cas", code)), code);
    }
}

/// Writes the colours of the file named in `CAS_COLOURS`, to compare them
/// with Ledger's own.
#[test]
#[ignore = "only for comparing with Ledger"]
fn write_the_colours_of_a_file() {
    let file = std::env::var("CAS_COLOURS").unwrap();
    for (tk, piece) in cas(&std::fs::read_to_string(file).unwrap()) {
        for c in piece.chars().filter(|c| !c.is_whitespace()) {
            println!("{c} {tk:?}");
        }
    }
}
