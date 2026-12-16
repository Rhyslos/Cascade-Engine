use super::*;
use proptest::prelude::*;

fn what(code: &str, part: &str) -> Piece {
    let at = code.find(part).unwrap();
    pieces(code)
        .into_iter()
        .find(|(range, _)| range.contains(&at))
        .unwrap()
        .1
}

#[test]
fn each_kind_of_word_gets_its_colour() {
    let code = "-- a slime\nmodule Slime {\n    int hp: 3;\n    is hp == 0? then { print(\"gone\"); }\n    bool kept: nothing;\n}\nend\n";
    assert_eq!(what(code, "-- a slime"), Piece::Comment);
    assert_eq!(what(code, "module"), Piece::Shape);
    assert_eq!(what(code, "Slime"), Piece::Named);
    assert_eq!(what(code, "int"), Piece::Type);
    assert_eq!(what(code, "3"), Piece::Value);
    assert_eq!(what(code, "is "), Piece::Steer);
    assert_eq!(
        what(code, "then"),
        Piece::Plain,
        "a word kept for one place"
    );
    assert_eq!(what(code, "\"gone\""), Piece::Value);
    assert_eq!(what(code, "nothing"), Piece::Value);
    assert_eq!(what(code, "{"), Piece::Punctuation);
    assert_eq!(what(code, "end"), Piece::Shape);
}

#[test]
fn a_long_comment_and_words_in_quotes_with_a_quote_inside_stay_whole() {
    let code = "--[[ one\ntwo ]] x \"a \\\" b\" y";
    assert_eq!(what(code, "two"), Piece::Comment);
    assert_eq!(what(code, "b\""), Piece::Value);
    assert_eq!(what(code, "y"), Piece::Plain);
}

proptest! {
    #[test]
    fn any_text_is_cut_into_pieces_covering_it_all_in_order(code in "\\PC{0,200}") {
        let mut at = 0;
        for (range, _) in pieces(&code) {
            prop_assert_eq!(range.start, at);
            prop_assert!(range.end > range.start);
            prop_assert!(code.is_char_boundary(range.end));
            at = range.end;
        }
        prop_assert_eq!(at, code.len());
    }
}
