//! The Looks card's rows, on a sprite sheet's page and a clips file's: each
//! look's name and picture, one removed, and one added.

use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::Ui;
use game::clips::{ClipLook, MOST_LOOKS};

/// The rows of `looks`, which stand in for `picture`, each picking its own
/// from `pictures` (their IDs and names), over what they're for (`says`).
pub(super) fn looks_rows(
    ui: &mut Ui,
    looks: &mut Vec<ClipLook>,
    picture: &str,
    pictures: &[(String, String)],
    says: &str,
) {
    let names: Vec<&str> = pictures.iter().map(|(_, n)| n.as_str()).collect();
    let mut remove = None;
    for (n, look) in looks.iter_mut().enumerate() {
        let of = format!("Look {}", n + 1);
        fields::row(ui, "Name", |ui| {
            let width = ui.available_width() - size::ICON_BUTTON - size::GAP;
            fields::text_box(ui, &format!("{of} name"), &mut look.name, "Winter", width);
            if fields::icon_button(ui, Icon::Trash, "Remove the look").clicked() {
                remove = Some(n);
            }
        });
        if !super::piece_names::usable(&look.name) {
            fields::tip_line_in(
                ui,
                "Game code can't use this name: a letter first, then letters and digits, and not one of Cas's own words (Spring is one: Springtime isn't).",
                colour::ERROR,
            );
        }
        fields::row(ui, "Picture", |ui| {
            let mut chosen = pictures.iter().position(|(key, _)| *key == look.picture);
            let mut at = chosen.take().unwrap_or(0);
            if fields::dropdown(ui, &format!("{of} picture"), &mut at, &names, f32::INFINITY)
                && let Some((key, _)) = pictures.get(at)
            {
                look.picture.clone_from(key);
            }
        });
        ui.add_space(size::GAP);
    }
    if let Some(n) = remove {
        looks.remove(n);
    }
    if looks.len() < MOST_LOOKS && widgets::dashed_button(ui, "+ Look").clicked() {
        let name = (1..)
            .map(|n| format!("Look{n}"))
            .find(|name| !looks.iter().any(|l| l.name == *name))
            .unwrap_or_default();
        looks.push(ClipLook {
            name,
            picture: picture.to_string(),
        });
    }
    fields::tip_line(ui, says);
}
