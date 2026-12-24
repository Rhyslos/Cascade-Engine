use super::*;
use proptest::prelude::*;

const TEXT: &str = r#"{
  "kind": "ripped sheet", "version": 2, "image": "world.png", "made_by": "someone",
  "width": 194, "height": 237,
  "view": { "width": 221, "height": 309, "label": 13 },
  "parts": [
    { "name": "Trees", "x": 0, "y": 0, "w": 146, "h": 113, "view_x": 9, "view_y": 21, "more": 1 },
    { "name": "Blåbær", "x": 146, "y": 0, "w": 48, "h": 60, "view_x": 164, "view_y": 21 }
  ]
}"#;
const SIZE: [u32; 2] = [194, 237];

#[test]
fn a_file_is_read_and_fields_not_known_are_passed_over() {
    let rip = read(TEXT, SIZE).unwrap();
    assert_eq!((rip.size, rip.label), ([221, 309], 13));
    assert_eq!(rip.parts[0].area, [0, 0, 146, 113]);
    assert_eq!(rip.parts[0].at, [9, 21]);
    assert_eq!(rip.parts[1].name, "Blåbær");
}

#[test]
fn a_file_that_doesnt_fit_says_why() {
    for (from, to, why) in [
        ("ripped sheet", "shopping list", "shopping list"),
        ("\"version\": 2", "\"version\": 9", "version 9"),
        ("\"width\": 194", "\"width\": 195", "195 × 237"),
        ("\"w\": 146", "\"w\": 0", "Trees"),
        ("\"w\": 146", "\"w\": 4294967295", "Trees"),
        ("\"y\": 0, \"w\": 146", "\"y\": 200, \"w\": 146", "Trees"),
        ("\"x\": 0", "\"x\": -1", "written"),
        ("\"view_x\": 9", "\"view_x\": 4294967295", "too far"),
        ("\"parts\"", "\"bits\"", "written"),
    ] {
        assert!(TEXT.contains(from), "{from}");
        let said = read(&TEXT.replacen(from, to, 1), SIZE).unwrap_err();
        assert!(said.contains(why), "{to}: {said}");
    }
    assert!(read("", SIZE).is_err());
}

#[test]
fn a_view_too_small_for_its_parts_grows() {
    let small = TEXT.replace("\"width\": 221", "\"width\": 1");
    assert_eq!(read(&small, SIZE).unwrap().size[0], 164 + 48);
}

proptest! {
    #[test]
    fn any_text_is_read_or_refused(text in ".{0,200}", cut in 0usize..400, n in any::<i64>()) {
        let _ = read(&text, SIZE);
        let _ = read(TEXT.get(..cut).unwrap_or(TEXT), SIZE);
        for field in ["146", "113", "\"view_x\": 9", "309", "13 }"] {
            let changed = TEXT.replacen(field, &field.replace(|c: char| c.is_ascii_digit(), "")
                .replace("\"view_x\": ", &format!("\"view_x\": {n}")).replace(" }", &format!("{n} }}")), 1);
            if let Ok(rip) = read(&changed, SIZE) {
                for p in &rip.parts {
                    prop_assert!(p.area[0] + p.area[2] <= SIZE[0] && p.area[1] + p.area[3] <= SIZE[1]);
                    prop_assert!(p.at[0] + p.area[2] <= rip.size[0]);
                }
            }
        }
    }
}
