use super::*;

#[test]
fn a_layer_name_game_code_cannot_use_or_taken_already_says_so() {
    let names: Vec<String> = ["Ground", "", "Fire ants", "Ground", "Enemies"]
        .iter()
        .map(|n| n.to_string())
        .collect();
    assert_eq!(layer_name_trouble(&names, 0), None);
    assert_eq!(layer_name_trouble(&names, 1), None);
    assert!(
        layer_name_trouble(&names, 2)
            .unwrap()
            .contains("can't use this name")
    );
    assert_eq!(
        layer_name_trouble(&names, 3).as_deref(),
        Some("Layer 1 is called Ground already, so Layer.Ground is that one.")
    );
    assert_eq!(layer_name_trouble(&names, 4), None);
    assert_eq!(layer_name_trouble(&names, 9), None);
}

#[test]
fn every_page_is_in_one_category_once() {
    let all = [
        SettingsPage::Identity,
        SettingsPage::Picture,
        SettingsPage::Window,
        SettingsPage::Time,
        SettingsPage::Pictures,
        SettingsPage::Display,
        SettingsPage::Slopes,
        SettingsPage::Layers,
        SettingsPage::Actions,
        SettingsPage::Gamepad,
        SettingsPage::Tags,
        SettingsPage::Languages,
    ];
    for page in all {
        let homes = CATEGORIES
            .iter()
            .filter(|(_, pages)| pages.contains(&page))
            .count();
        assert_eq!(homes, 1, "{}", page.name());
        assert!(!page.category().is_empty());
    }
    assert_eq!(SettingsPage::Pictures.category(), "Rendering");
}

#[test]
fn the_search_finds_pages_by_their_settings_in_any_case() {
    assert!(SettingsPage::Time.found_by("random SEED"));
    assert!(SettingsPage::Picture.found_by("resolution"));
    assert!(!SettingsPage::Picture.found_by("seed"));
    assert!(SettingsPage::Slopes.found_by("moving"));
    // Nothing typed finds every page.
    assert!(SettingsPage::Tags.found_by("  "));
}

#[test]
fn a_version_must_be_short_plain_and_not_empty() {
    assert_eq!(version_trouble("1.0.0"), None);
    assert_eq!(version_trouble(" 1.2-beta+3 "), None);
    assert!(version_trouble("").is_some());
    assert!(version_trouble("1.0 final").is_some());
    assert!(version_trouble(&"9".repeat(40)).is_some());
}
