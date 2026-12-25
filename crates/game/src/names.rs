//! Names not taken yet, for everything the editor makes: `Coin`, then
//! `Coin2`, `Coin3`.

/// `base`, or the first of `base2`, `base3` and on that isn't `taken`.
pub fn free(base: &str, taken: impl Fn(&str) -> bool) -> String {
    free_with(base, "", taken)
}

/// As [`free`], with `gap` before the number: a space for a name only people
/// read (`Slime 2`).
pub fn free_with(base: &str, gap: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    numbered_from(2, &format!("{base}{gap}"), taken)
}

/// The first of `base1`, `base2` and on that isn't `taken`.
pub fn numbered(base: &str, taken: impl Fn(&str) -> bool) -> String {
    numbered_from(1, base, taken)
}

/// The first of `base` and a number, from `first` on, that isn't `taken`.
pub fn numbered_from(first: u32, base: &str, taken: impl Fn(&str) -> bool) -> String {
    (first..)
        .map(|n| format!("{base}{n}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| base.to_string())
}

/// `name` without the number it ends in.
pub fn stem(name: &str) -> &str {
    name.trim_end_matches(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_free_name_is_the_first_not_taken() {
        let there = ["Coin", "Coin2", "Slime", "Tag1"];
        let taken = |name: &str| there.contains(&name);
        assert_eq!(free("Gem", taken), "Gem");
        assert_eq!(free("Coin", taken), "Coin3");
        assert_eq!(free_with("Slime", " ", taken), "Slime 2");
        assert_eq!(numbered("Tag", taken), "Tag2");
        assert_eq!(stem("Coin12"), "Coin");
    }
}
