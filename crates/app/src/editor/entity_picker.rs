//! Choosing another entity in a card: from a list, or by a click in the view.

use crate::ui::fields::{self};
use eframe::egui::{self};
use game::world::{EntityId, World};

/// A row named `label` whose dropdown picks one of `list`'s entities (by
/// name), or Nothing, into `chosen`: whether it changed.
/// A row picking one of `world`'s entities that `fits` (or Nothing), as
/// `pick_entity`, the list of them made only while it's open: closed, only
/// the chosen one's name is looked up, so a big level costs nothing a
/// frame.
pub(super) fn pick_from_world(
    ui: &mut egui::Ui,
    label: &str,
    chosen: &mut Option<EntityId>,
    world: &World,
    fits: impl Fn(EntityId, &game::world::Entity) -> bool,
) -> bool {
    let mut changed = false;
    fields::row(ui, label, |ui| {
        // The dropdown is the next thing drawn: its list is open if egui
        // says so for its id. Only then are the entities listed.
        let open = egui::Popup::is_id_open(ui.ctx(), ui.next_auto_id().with("list"));
        let list: Vec<(EntityId, String)> = if open {
            world
                .iter()
                .filter(|(id, e)| fits(*id, e))
                .map(|(id, e)| (id, e.name.clone()))
                .collect()
        } else {
            chosen
                .and_then(|c| Some((c, world.get(c)?)))
                .filter(|(c, e)| fits(*c, e))
                .map(|(c, e)| (c, e.name.clone()))
                .into_iter()
                .collect()
        };
        changed = entity_dropdown(ui, label, chosen, &list);
    });
    changed
}

/// The dropdown of `list` (with Nothing first) choosing `chosen`; whether
/// it changed.
pub(super) fn entity_dropdown(
    ui: &mut egui::Ui,
    label: &str,
    chosen: &mut Option<EntityId>,
    list: &[(EntityId, String)],
) -> bool {
    let mut names: Vec<&str> = vec!["Nothing"];
    names.extend(list.iter().map(|(_, n)| n.as_str()));
    let at = chosen
        .and_then(|c| list.iter().position(|(o, _)| *o == c))
        .map_or(0, |n| n + 1);
    let mut picked = at;
    if fields::dropdown(ui, label, &mut picked, &names, f32::INFINITY) && picked != at {
        *chosen = picked.checked_sub(1).map(|n| list[n].0);
        return true;
    }
    false
}
