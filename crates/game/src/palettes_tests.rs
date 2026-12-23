use super::*;

#[test]
fn a_palette_changes_only_its_colours_and_keeps_see_through() {
    let mut frozen = Palette {
        name: "Frozen".into(),
        swaps: Vec::new(),
    };
    frozen.set([255, 0, 0], [0, 0, 255]);
    // A swap's result isn't swapped again, so two colours can trade places.
    frozen.set([0, 0, 255], [255, 0, 0]);
    let mut pixels = [255, 0, 0, 255, 0, 0, 255, 128, 254, 0, 0, 255, 255, 0, 0, 0];
    frozen.recolour(&mut pixels);
    assert_eq!(
        pixels,
        [0, 0, 255, 255, 255, 0, 0, 128, 254, 0, 0, 255, 0, 0, 255, 0]
    );
    // Put back, it changes nothing.
    frozen.set([255, 0, 0], [255, 0, 0]);
    assert_eq!(frozen.swaps.len(), 1);
    assert_eq!(frozen.becomes([255, 0, 0]), [255, 0, 0]);
}

#[test]
fn a_palette_is_written_as_hexes_and_a_wrong_one_is_refused() {
    let frozen = Palette {
        name: "Frozen".into(),
        swaps: vec![Swap {
            from: [255, 0, 0],
            to: [89, 161, 224],
        }],
    };
    let text = toml::to_string(&frozen).unwrap();
    assert!(text.contains("\"#FF0000\", \"#59A1E0\""), "{text}");
    assert_eq!(toml::from_str::<Palette>(&text).unwrap(), frozen);
    for wrong in ["#FF00", "FF0000", "#GG0000", "#é0000"] {
        let text = format!("name = \"A\"\nswaps = [[\"{wrong}\", \"#000000\"]]");
        assert!(toml::from_str::<Palette>(&text).is_err(), "{wrong}");
    }
}

#[test]
fn a_picture_s_colours_come_the_most_used_first() {
    let pixels = [
        1, 1, 1, 255, 2, 2, 2, 255, 2, 2, 2, 255, 9, 9, 9, 0, 0, 0, 0, 255,
    ];
    assert_eq!(colours_of(&pixels), [[2, 2, 2], [0, 0, 0], [1, 1, 1]]);
}
